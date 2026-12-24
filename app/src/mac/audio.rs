//! Plays the mixer on the default output, with as little sound queued ahead as the device allows.

use crate::mixer::{Mixer, Settings};
use objc2_audio_toolbox::*;
use objc2_core_audio::*;
use objc2_core_audio_types::*;
use std::ffi::c_void;
use std::ptr::{NonNull, null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

const REST: u32 = 60; // Seconds of silence before the output stops, so an idle HeyKeys never keeps the Mac awake.
const FRAMES: u32 = 128; // Less than 3 ms at 48 kHz.

/// What the audio thread is woken for.
#[derive(Default)]
struct News {
    played: bool,
    changed: bool,
}

pub struct Audio {
    mixer: Mutex<Mixer>,
    /// Whether the output is playing, silence included.
    running: AtomicBool,
    /// Frames of silence since the last sound.
    quiet: AtomicU32,
    /// The output's frames in a second.
    rate: AtomicU32,
    news: Mutex<News>,
    wake: Condvar,
}

impl Audio {
    /// Starts the audio thread, which opens the output for the first sound. It runs until the program ends.
    pub fn start(settings: Settings) -> &'static Audio {
        let audio: &'static Audio = Box::leak(Box::new(Audio {
            mixer: Mutex::new(Mixer::new(settings)), running: AtomicBool::new(false), quiet: AtomicU32::new(0), rate: AtomicU32::new(48_000), news: Mutex::default(), wake: Condvar::new(),
        }));
        let address = global(kAudioHardwarePropertyDefaultOutputDevice);
        // SAFETY: `audio` is never freed, and `changed` treats it as shared.
        unsafe { AudioObjectAddPropertyListener(kAudioObjectSystemObject as u32, NonNull::from(&address), Some(changed), std::ptr::from_ref(audio).cast_mut().cast()) };
        thread::Builder::new().name("HeyKeys audio".into()).spawn(|| audio.run()).expect("macOS is out of threads");
        audio
    }

    pub fn mixer(&self) -> MutexGuard<'_, Mixer> {
        self.mixer.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    pub fn play(&self, key: u16, release: bool) {
        if self.mixer().play(key, release) {
            self.sound();
        }
    }

    pub fn tick(&self) {
        self.mixer().tick();
        self.sound();
    }

    /// Makes sure that the output is playing. The audio thread stops it only after saying so, and then looks for a new sound.
    fn sound(&self) {
        if !self.running.load(SeqCst) {
            self.tell(|news| news.played = true);
        }
    }

    fn tell(&self, what: impl FnOnce(&mut News)) {
        what(&mut self.news.lock().unwrap_or_else(|broken| broken.into_inner()));
        self.wake.notify_one();
    }

    fn hear(&self, most: Option<Duration>) -> News {
        let news = self.news.lock().unwrap_or_else(|broken| broken.into_inner());
        let idle = |news: &mut News| !news.played && !news.changed;
        let mut news = match most {
            Some(most) => self.wake.wait_timeout_while(news, most, idle).map_or_else(|broken| broken.into_inner().0, |waited| waited.0),
            None => self.wake.wait_while(news, idle).unwrap_or_else(|broken| broken.into_inner()),
        };
        std::mem::take(&mut news)
    }

    fn run(&'static self) {
        let mut output: Option<Output> = None;
        loop {
            let news = self.hear(output.is_some().then_some(Duration::from_secs(5)));
            if news.changed {
                // The default output is another one now, with its own rate and shortest buffer.
                self.running.store(false, SeqCst);
                output = None;
            }
            if output.is_some() && !news.played && self.quiet.load(SeqCst) > REST * self.rate.load(SeqCst) {
                self.running.store(false, SeqCst);
                output = None;
            }
            // A key may have been played just before that.
            if output.is_none() && !self.mixer().silent() {
                self.quiet.store(0, SeqCst);
                output = Output::open(self);
                self.running.store(output.is_some(), SeqCst);
                if output.is_none() {
                    // There is nothing to play on. Keys pressed until there is must not all sound at once.
                    self.mixer().hush();
                }
            }
        }
    }
}

fn global(selector: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress { mSelector: selector, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain }
}

unsafe extern "C-unwind" fn changed(_: AudioObjectID, _: u32, _: NonNull<AudioObjectPropertyAddress>, audio: *mut c_void) -> i32 {
    // SAFETY: this is the pointer that `start` gave.
    unsafe { &*audio.cast::<Audio>() }.tell(|news| news.changed = true);
    0
}

/// Asks an audio device or the system for a value.
fn read<T: Default>(object: AudioObjectID, selector: AudioObjectPropertySelector) -> Option<T> {
    let (address, mut value, mut size) = (global(selector), T::default(), size_of::<T>() as u32);
    // SAFETY: the value has the size that is passed with it.
    let status = unsafe { AudioObjectGetPropertyData(object, NonNull::from(&address), 0, null(), NonNull::from(&mut size), NonNull::from(&mut value).cast()) };
    (status == 0).then_some(value)
}

/// The system's default output, playing.
struct Output(AudioUnit);

impl Output {
    fn open(audio: &'static Audio) -> Option<Output> {
        let device: AudioObjectID = read(kAudioObjectSystemObject as u32, kAudioHardwarePropertyDefaultOutputDevice).filter(|device| *device != 0)?;
        let rate: f64 = read(device, kAudioDevicePropertyNominalSampleRate).filter(|rate| *rate > 0.0)?;
        // This is HeyKeys' own buffer. Other apps keep theirs.
        let [least, most]: [f64; 2] = read(device, kAudioDevicePropertyBufferFrameSizeRange).unwrap_or([0.0, 4096.0]);
        let frames = FRAMES.max(least as u32).min(most as u32);
        let address = global(kAudioDevicePropertyBufferFrameSize);
        // SAFETY: the property is a u32.
        unsafe { AudioObjectSetPropertyData(device, NonNull::from(&address), 0, null(), size_of::<u32>() as u32, NonNull::from(&frames).cast()) };
        audio.rate.store(rate as u32, SeqCst);

        let kind = AudioComponentDescription {
            componentType: kAudioUnitType_Output, componentSubType: kAudioUnitSubType_DefaultOutput, componentManufacturer: kAudioUnitManufacturer_Apple, componentFlags: 0, componentFlagsMask: 0,
        };
        let format = AudioStreamBasicDescription {
            mSampleRate: rate, mFormatID: kAudioFormatLinearPCM, mFormatFlags: kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked,
            mBytesPerPacket: 8, mFramesPerPacket: 1, mBytesPerFrame: 8, mChannelsPerFrame: 2, mBitsPerChannel: 32, mReserved: 0,
        };
        let callback = AURenderCallbackStruct { inputProc: Some(fill), inputProcRefCon: std::ptr::from_ref(audio).cast_mut().cast() };
        // SAFETY: every pointer is to a value above, whose size goes with it, and `audio` is never freed.
        unsafe {
            let component = AudioComponentFindNext(null_mut(), NonNull::from(&kind));
            let mut unit: AudioUnit = null_mut();
            if component.is_null() || AudioComponentInstanceNew(component, NonNull::from(&mut unit)) != 0 {
                return None;
            }
            let output = Output(unit); // Closes the unit if anything below fails.
            let set = |property: u32, value: *const c_void, size: usize| AudioUnitSetProperty(unit, property, kAudioUnitScope_Input, 0, value, size as u32) == 0;
            let ready = set(kAudioUnitProperty_StreamFormat, (&raw const format).cast(), size_of_val(&format))
                && set(kAudioUnitProperty_SetRenderCallback, (&raw const callback).cast(), size_of_val(&callback))
                && AudioUnitInitialize(unit) == 0 && AudioOutputUnitStart(unit) == 0;
            ready.then_some(output)
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        unsafe {
            AudioOutputUnitStop(self.0);
            AudioUnitUninitialize(self.0);
            AudioComponentInstanceDispose(self.0);
        }
    }
}

/// Runs on the system's audio thread whenever it wants more sound.
unsafe extern "C-unwind" fn fill(audio: NonNull<c_void>, flags: NonNull<AudioUnitRenderActionFlags>, _: NonNull<AudioTimeStamp>, _: u32, frames: u32, data: *mut AudioBufferList) -> i32 {
    // SAFETY: `open` passed the audio, and asked for one buffer of two interleaved 32-bit floats a frame.
    let (audio, output) = unsafe {
        let buffer = &(*data).mBuffers[0];
        let count = (frames as usize * 2).min(buffer.mDataByteSize as usize / 4);
        (audio.cast::<Audio>().as_ref(), std::slice::from_raw_parts_mut(buffer.mData.cast::<f32>(), count))
    };
    let mut mixer = audio.mixer();
    if mixer.silent() {
        output.fill(0.0);
        audio.quiet.fetch_add(frames, SeqCst);
        // SAFETY: the flags are the system's own, for this call to change.
        unsafe { *flags.as_ptr() |= AudioUnitRenderActionFlags::UnitRenderAction_OutputIsSilence };
    } else {
        mixer.fill(output, f64::from(audio.rate.load(SeqCst)));
        audio.quiet.store(0, SeqCst);
    }
    0
}

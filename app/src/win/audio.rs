//! Plays the mixer on the default output through shared WASAPI, with as little sound queued ahead as the device allows.

use crate::mixer::{Mixer, Settings};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::core::{GUID, Interface, PCWSTR, Result, implement, w};

const WAVE_FORMAT_IEEE_FLOAT: u32 = 3;
const WAVE_FORMAT_EXTENSIBLE: u32 = 0xfffe;

const FLOAT: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
const REST: u32 = 60; // Seconds of silence before the stream stops, so an idle HeyKeys never keeps the PC awake.

/// An event that outlives every thread using it.
#[derive(Clone, Copy)]
struct Signal(HANDLE);

// SAFETY: event handles may be used from any thread, and these are never closed.
unsafe impl Send for Signal {}
unsafe impl Sync for Signal {}

impl Signal {
    fn new() -> Self {
        Signal(unsafe { CreateEventW(None, false, false, None) }.expect("Windows is out of event handles"))
    }

    fn set(self) {
        let _ = unsafe { SetEvent(self.0) };
    }

    fn clear(self) {
        let _ = unsafe { ResetEvent(self.0) };
    }
}

/// Waits for one of these and returns its place in the list, or None when the time runs out.
fn wait(signals: &[Signal], milliseconds: u32) -> Option<usize> {
    let handles: Vec<HANDLE> = signals.iter().map(|signal| signal.0).collect();
    let at = unsafe { WaitForMultipleObjects(&handles, false, milliseconds) }.0 as usize;
    (at < handles.len()).then_some(at)
}

pub struct Audio {
    mixer: Mutex<Mixer>,
    played: Signal,
}

impl Audio {
    /// Starts the output. It runs until the program ends.
    pub fn start(settings: Settings) -> &'static Audio {
        let audio = Box::leak(Box::new(Audio { mixer: Mutex::new(Mixer::new(settings)), played: Signal::new() }));
        thread::Builder::new().name("HeyKeys audio".into()).spawn(|| audio.render()).expect("Windows is out of threads");
        audio
    }

    pub fn mixer(&self) -> MutexGuard<'_, Mixer> {
        self.mixer.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    pub fn play(&self, key: u16, release: bool) {
        if self.mixer().play(key, release) {
            self.played.set();
        }
    }

    pub fn tick(&self) {
        self.mixer().tick();
        self.played.set();
    }

    fn render(&self) {
        let changed = Signal::new();
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut task = 0;
        let _ = unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task) };
        let Ok(devices) = (unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) }) else {
            return eprintln!("Windows audio is unavailable.");
        };
        let watcher: IMMNotificationClient = Watcher { changed }.into();
        let _ = unsafe { devices.RegisterEndpointNotificationCallback(&watcher) };
        loop {
            // A closed stream means the device was changed, unplugged, or reset: open whatever is the default now.
            match Output::open(&devices).and_then(|output| output.run(self, changed)) {
                Ok(()) => {}
                Err(_) => { wait(&[changed], 1000); }
            }
            self.mixer().hush();
        }
    }
}

struct Output {
    client: IAudioClient,
    render: IAudioRenderClient,
    ready: Ready,
    channels: usize,
    rate: u32,
    queued: u32,
}

impl Output {
    fn open(devices: &IMMDeviceEnumerator) -> Result<Self> {
        unsafe {
            let device = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let mut client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let format = Format(client.GetMixFormat()?);
            if !format.floats() {
                return Err(AUDCLNT_E_UNSUPPORTED_FORMAT.into());
            }
            let quick = client.cast::<IAudioClient3>().ok().and_then(|client| shortest_period(&client, &format));
            let period = match quick {
                Some(period) => period,
                None => {
                    // Another stream can hold the engine at its own period. A new client can still use the default one.
                    client = device.Activate(CLSCTX_ALL, None)?;
                    client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK, 0, 0, format.0, None)?;
                    let mut period = 0;
                    client.GetDevicePeriod(Some(&mut period), None)?;
                    (period as u64 * u64::from(format.rate()) / 10_000_000) as u32
                }
            };
            // Keep about one period queued, with a little headroom for waking late. A full buffer would put old silence in
            // front of every key.
            let queued = client.GetBufferSize()?.min(period + (period / 2).max(format.rate() / 1000));
            let ready = Ready(Signal::new());
            client.SetEventHandle(ready.0.0)?;
            let render = client.GetService()?;
            Ok(Output { client, render, ready, channels: format.channels(), rate: format.rate(), queued })
        }
    }

    /// Returns when the default device changes.
    fn run(&self, audio: &Audio, changed: Signal) -> Result<()> {
        let mut mix = vec![0.0f32; self.queued as usize * 2];
        let mut quiet = 0;
        self.write(audio, &mut mix, self.queued)?;
        unsafe { self.client.Start()? };
        loop {
            match wait(&[changed, self.ready.0], 2000) {
                Some(0) => return Ok(()),
                Some(_) => {}
                None => return Err(AUDCLNT_E_DEVICE_INVALIDATED.into()),
            }
            let free = self.queued.saturating_sub(unsafe { self.client.GetCurrentPadding()? });
            if free == 0 {
                continue;
            }
            if self.write(audio, &mut mix, free)? {
                quiet = 0;
                continue;
            }
            quiet += free;
            if quiet < REST * self.rate {
                continue;
            }
            quiet = 0;
            unsafe { self.client.Stop()? };
            audio.played.clear();
            // A key may have been played just before the signal was cleared.
            if audio.mixer().silent() && wait(&[changed, audio.played], INFINITE) == Some(0) {
                return Ok(());
            }
            unsafe { self.client.Reset()? };
            self.write(audio, &mut mix, self.queued)?;
            unsafe { self.client.Start()? };
        }
    }

    /// Mixes `frames` more frames into the device's buffer. Returns whether there was anything to hear.
    fn write(&self, audio: &Audio, mix: &mut [f32], frames: u32) -> Result<bool> {
        let mix = &mut mix[..frames as usize * 2];
        let heard = {
            let mut mixer = audio.mixer();
            let heard = !mixer.silent();
            mixer.fill(mix, f64::from(self.rate));
            heard
        };
        unsafe {
            let data = self.render.GetBuffer(frames)?.cast::<f32>();
            // SAFETY: the device gave room for `frames` frames of 32-bit floats, which `open` made sure of.
            let output = std::slice::from_raw_parts_mut(data, frames as usize * self.channels);
            output.fill(0.0);
            for (frame, pair) in output.chunks_exact_mut(self.channels).zip(mix.as_chunks::<2>().0) {
                match frame {
                    [only] => *only = (pair[0] + pair[1]) / 2.0,
                    [left, right, ..] => (*left, *right) = (pair[0], pair[1]),
                    [] => {}
                }
            }
            self.render.ReleaseBuffer(frames, 0)?;
        }
        Ok(heard)
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

/// The event a stream sets when it wants more sound. It is closed after the stream, which is why it comes later in Output.
struct Ready(Signal);

impl Drop for Ready {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0.0) };
    }
}

/// The device's own format, which shared streams always play in.
struct Format(*mut WAVEFORMATEX);

impl Format {
    fn rate(&self) -> u32 {
        unsafe { (*self.0).nSamplesPerSec }
    }

    fn channels(&self) -> usize {
        usize::from(unsafe { (*self.0).nChannels })
    }

    fn floats(&self) -> bool {
        unsafe {
            let format = *self.0;
            let kind = u32::from(format.wFormatTag);
            let extended = kind == WAVE_FORMAT_EXTENSIBLE && usize::from(format.cbSize) >= size_of::<WAVEFORMATEXTENSIBLE>() - size_of::<WAVEFORMATEX>();
            format.wBitsPerSample == 32 && format.nChannels > 0
                && (kind == WAVE_FORMAT_IEEE_FLOAT || extended && (&raw const (*self.0.cast::<WAVEFORMATEXTENSIBLE>()).SubFormat).read_unaligned() == FLOAT)
        }
    }
}

impl Drop for Format {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast())) };
    }
}

fn shortest_period(client: &IAudioClient3, format: &Format) -> Option<u32> {
    let (mut standard, mut step, mut shortest, mut longest) = (0, 0, 0, 0);
    unsafe {
        client.GetSharedModeEnginePeriod(format.0, &mut standard, &mut step, &mut shortest, &mut longest).ok()?;
        client.InitializeSharedAudioStream(AUDCLNT_STREAMFLAGS_EVENTCALLBACK, shortest, format.0, None).ok()?;
    }
    Some(shortest)
}

#[implement(IMMNotificationClient)]
struct Watcher {
    changed: Signal,
}

#[allow(non_snake_case)]
impl IMMNotificationClient_Impl for Watcher_Impl {
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if flow == eRender && role == eMultimedia {
            self.changed.set();
        }
        Ok(())
    }

    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> { Ok(()) }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> { Ok(()) }
}

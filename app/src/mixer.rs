//! Mixes up to 16 voices. The rules match AudioMixer in windows/Audio.cs and Player in web/engine.js.

use crate::keys;
use crate::pack::{Mode, Sound};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub const RATE: f64 = 48_000.0;
const VOICES: usize = 16;
const TICK: usize = 240;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub volume: f32,
    pub tone: f32,
    pub release: bool,
    pub stereo: bool,
    pub muted: bool,
}

struct Voice {
    sound: Arc<Sound>,
    clip: usize,
    position: f64,
    rate: f64,
    tone: f32,
    left: f32,
    right: f32,
    low: f32,
}

pub struct Mixer {
    pub settings: Settings,
    sound: Option<Arc<Sound>>,
    voices: [Option<Voice>; VOICES],
    next: usize,
    last: [usize; 12],
    seed: u64,
    pitches: [f64; 61],
    tick: Arc<Sound>,
}

impl Mixer {
    pub fn new(settings: Settings) -> Self {
        let mut seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |time| time.as_nanos() as u64) | 1;
        // The faint click of the volume knob's detents.
        let grain = (0..TICK).map(|at| ((random(&mut seed) * 2.0 - 1.0) * (-(at as f32) / 28.0).exp() * 32_767.0) as i16).collect();
        Mixer {
            settings, sound: None, voices: Default::default(), next: 0, last: [0; 12], seed, pitches: keys::pitches(),
            tick: Arc::new(Sound { mode: Mode::TypingDemo, clips: vec![grain] }),
        }
    }

    /// Returns the sound it replaces, and what still held on to older ones, so that the caller frees them after letting go
    /// of the mixer.
    pub fn load(&mut self, sound: Option<Arc<Sound>>) -> impl Sized + use<> {
        let ended: [Option<Voice>; VOICES] = std::array::from_fn(|slot| if self.done(slot) { self.voices[slot].take() } else { None });
        (std::mem::replace(&mut self.sound, sound), ended)
    }

    /// Plays one key, and returns whether there is anything to hear.
    pub fn play(&mut self, key: u16, release: bool) -> bool {
        let Some(sound) = self.sound.clone() else { return false };
        let Settings { volume, tone, stereo, muted, .. } = self.settings;
        if muted || volume <= 0.0 || release && (!self.settings.release || sound.mode == Mode::TypingDemo) {
            return false;
        }
        // Never play the same take twice in a row for one kind of key.
        let category = keys::category(key);
        let takes = sound.mode.takes();
        let group = if release { 6 } else { 0 } + category;
        let mut take = (random(&mut self.seed) * takes as f32) as usize % takes;
        if take == self.last[group] {
            take = (take + 1) % takes;
        }
        self.last[group] = take;
        let clip = sound.mode.clip(category, release, take);
        let (mut rate, mut gain) = (1.0, volume);
        if sound.mode == Mode::Modelled {
            // Each physical key keeps its own slight pitch, and each press varies a little.
            rate = self.pitches[usize::from(key & 0xff) % 61] + (f64::from(random(&mut self.seed)) - 0.5) * 0.04;
            gain *= 1.0 - 0.12 * random(&mut self.seed);
        }
        let pan = if stereo { keys::pan(key) } else { 0.0 };
        self.start(Voice { sound, clip, position: 0.0, rate, tone, left: gain * (1.0 - pan.max(0.0)), right: gain * (1.0 + pan.min(0.0)), low: 0.0 });
        true
    }

    pub fn tick(&mut self) {
        if !self.settings.muted {
            let gain = 0.03 + 0.12 * self.settings.volume;
            let sound = self.tick.clone();
            self.start(Voice { sound, clip: 0, position: 0.0, rate: 1.0, tone: 0.0, left: gain, right: gain, low: 0.0 });
        }
    }

    fn start(&mut self, voice: Voice) {
        let slot = (0..VOICES).map(|at| (self.next + at) % VOICES).find(|slot| self.done(*slot)).unwrap_or(self.next);
        self.next = (slot + 1) % VOICES;
        self.voices[slot] = Some(voice);
    }

    fn done(&self, slot: usize) -> bool {
        self.voices[slot].as_ref().is_none_or(|voice| voice.position >= voice.sound.clips[voice.clip].len() as f64)
    }

    /// Drops every voice, so keys pressed while there was no speaker don't all sound when one appears.
    pub fn hush(&mut self) {
        self.voices = Default::default();
    }

    /// How loud the newest voice's sound is in each fiftieth of a second, for the bars in the notch.
    #[cfg(any(target_os = "macos", test))]
    pub fn bars(&self) -> [f32; 5] {
        let clip = self.voices[(self.next + VOICES - 1) % VOICES].as_ref().map_or(&[][..], |voice| &voice.sound.clips[voice.clip]);
        std::array::from_fn(|bar| clip.iter().skip(bar * 480).take(480).map(|sample| level(*sample).abs()).fold(0.0, f32::max))
    }

    pub fn silent(&self) -> bool {
        (0..VOICES).all(|slot| self.done(slot))
    }

    /// Adds every voice to `output`, which is interleaved stereo. This runs on the audio thread: finished voices stay in
    /// their slots until the next press replaces them, so nothing is allocated or freed here.
    pub fn fill(&mut self, output: &mut [f32], rate: f64) {
        output.fill(0.0);
        let step = RATE / rate;
        let filter = if step == 1.0 { 0.18 } else { 1.0 - 0.82f64.powf(step) as f32 };
        for voice in self.voices.iter_mut().flatten() {
            let clip = &voice.sound.clips[voice.clip];
            let advance = step * voice.rate;
            for frame in output.as_chunks_mut::<2>().0 {
                let at = voice.position as usize;
                let Some(&current) = clip.get(at) else { break };
                let (current, next) = (level(current), level(clip.get(at + 1).copied().unwrap_or(current)));
                let mut sample = current + (next - current) * (voice.position - at as f64) as f32;
                if voice.tone != 0.0 {
                    voice.low += filter * (sample - voice.low);
                    sample += voice.tone * 0.45 * (sample - voice.low);
                }
                frame[0] += sample * voice.left;
                frame[1] += sample * voice.right;
                voice.position += advance;
            }
        }
    }
}

fn level(sample: i16) -> f32 {
    f32::from(sample) / 32_768.0
}

/// xorshift64: quick, and random enough to choose a take.
fn random(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 40) as f32 / (1u64 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOUD: Settings = Settings { volume: 1.0, tone: 0.0, release: true, stereo: false, muted: false };

    fn mixer(mode: Mode, settings: Settings) -> Mixer {
        let mut mixer = Mixer::new(settings);
        let clips = (0..60).map(|clip| vec![(clip + 1) * 320; 100]).collect();
        mixer.load(Some(Arc::new(Sound { mode, clips })));
        mixer
    }

    #[test]
    fn a_key_plays_once_and_ends() {
        let mut mixer = mixer(Mode::Full, LOUD);
        assert!(mixer.silent());
        assert!(mixer.play(0x20, false));
        assert!(!mixer.silent());
        let mut output = [1.0; 300];
        mixer.fill(&mut output, RATE);
        assert!((level(4 * 320)..=level(6 * 320)).contains(&output[0]));
        assert_eq!(output[199], output[0]);
        assert_eq!(output[200], 0.0);
        assert!(mixer.silent());
    }

    #[test]
    fn old_sounds_are_let_go() {
        let mut mixer = mixer(Mode::Full, LOUD);
        let old = Arc::downgrade(mixer.sound.as_ref().unwrap());
        mixer.play(0x20, false);
        mixer.fill(&mut [0.0; 100], RATE);
        drop(mixer.load(None));
        assert!(old.upgrade().is_some() && !mixer.silent(), "a key that still sounds was cut off");
        mixer.fill(&mut [0.0; 300], RATE);
        drop(mixer.load(None));
        assert!(old.upgrade().is_none());
    }

    #[test]
    fn bars_follow_the_newest_sound() {
        let mut mixer = mixer(Mode::Full, LOUD);
        assert_eq!(mixer.bars(), [0.0; 5]);
        mixer.play(0x20, false);
        let bars = mixer.bars();
        assert!((level(4 * 320)..=level(6 * 320)).contains(&bars[0]) && bars[1..] == [0.0; 4]);
    }

    #[test]
    fn takes_never_repeat() {
        let mut mixer = mixer(Mode::Full, LOUD);
        let mut before = 0.0;
        for _ in 0..200 {
            mixer.hush();
            mixer.play(0x41, false);
            let mut output = [0.0; 2];
            mixer.fill(&mut output, RATE);
            let now = output[0];
            assert_ne!(now, before);
            before = now;
        }
    }

    #[test]
    fn keys_keep_a_pitch_until_the_next_start() {
        let steps = |mixer: &Mixer| mixer.pitches.map(|pitch| (pitch * 1000.0).round() as i32);
        let (mut one, other) = (mixer(Mode::Modelled, LOUD), mixer(Mode::Modelled, LOUD));
        let (dealt, mut sorted) = (steps(&one), steps(&one));
        sorted.sort();
        assert!(sorted.into_iter().eq(970..=1030), "a pitch is missing or there twice");
        assert_ne!(dealt, steps(&other));
        for key in (0..=0x1ff).cycle().take(5000) {
            one.hush();
            one.play(key, false);
            let rate = one.voices.iter().flatten().next().unwrap().rate;
            assert!((rate - f64::from(dealt[usize::from(key & 0xff) % 61]) / 1000.0).abs() <= 0.02);
        }
    }

    #[test]
    fn settings_are_respected() {
        assert!(!mixer(Mode::Full, Settings { muted: true, ..LOUD }).play(0x41, false));
        assert!(!mixer(Mode::Full, Settings { release: false, ..LOUD }).play(0x41, true));
        assert!(!mixer(Mode::TypingDemo, LOUD).play(0x41, true));
        let mut stereo = mixer(Mode::Full, Settings { stereo: true, ..LOUD });
        stereo.play(0x41, false);
        let mut output = [0.0; 2];
        stereo.fill(&mut output, RATE);
        assert!(output[0] > output[1]);
    }

    #[test]
    fn other_output_rates_keep_the_length() {
        let mut mixer = mixer(Mode::Full, LOUD);
        mixer.play(0x41, false);
        let mut output = [0.0; 600];
        mixer.fill(&mut output, RATE * 2.0);
        assert!(output[398] != 0.0 && output[400] == 0.0);
    }

    #[test]
    fn more_keys_than_voices_is_fine() {
        let mut mixer = mixer(Mode::Modelled, Settings { tone: 1.0, ..LOUD });
        for key in 0..100 {
            mixer.play(key, key % 2 == 1);
        }
        let mut output = [0.0; 512];
        mixer.fill(&mut output, 44_100.0);
        assert!(output.iter().all(|sample| sample.is_finite()));
    }

    /// Every built-in switch, every key, at the rates that devices have: always something to hear, and never a broken sample.
    #[test]
    fn every_switch_sounds_at_every_rate() {
        for (at, pack) in crate::assets::PACKS.iter().enumerate() {
            let mut mixer = Mixer::new(Settings { stereo: at.is_multiple_of(2), tone: (at % 3) as f32 - 1.0, ..LOUD });
            mixer.load(Some(Arc::new(crate::pack::load(pack).unwrap())));
            let rate = [8_000.0, 16_000.0, 24_000.0, 44_100.0, 48_000.0, 96_000.0, 192_000.0][at % 7];
            for key in [0x41, 0x20, 0x0d, 0x08, 0x10, 0x25] {
                for release in [false, true] {
                    mixer.hush();
                    assert!(mixer.play(key, release));
                    let (mut most, mut output) = (0.0f32, [0.0; 256]);
                    while !mixer.silent() {
                        mixer.fill(&mut output, rate);
                        most = output.iter().fold(most, |most, sample| { assert!(sample.is_finite()); most.max(sample.abs()) });
                    }
                    assert!((0.001..2.0).contains(&most), "{} plays key {key} at {most}", pack.id);
                }
            }
        }
    }
}

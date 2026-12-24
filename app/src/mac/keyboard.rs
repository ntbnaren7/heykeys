//! Hears every key through an event tap that can only listen, on a thread of its own so that nothing the window does can
//! delay a sound. Keys are turned into sound and forgotten: nothing is stored. macOS itself keeps password fields from it.

use super::audio::Audio;
use crate::keys::{self, CAPS_LOCK, Held};
use objc2_core_foundation::{CFMachPort, CFRetained, CFRunLoop, kCFRunLoopCommonModes};
use objc2_core_graphics::*;
use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::{NonNull, null_mut};
use std::sync::mpsc;
use std::thread;

/// A key that was pressed or let go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub id: u16,
    pub release: bool,
}

/// Turns what macOS says about keys into presses and releases.
pub struct Reader(Held<u16>);

pub enum Kind {
    Down,
    Up,
    Flags,
}

impl Reader {
    pub fn new() -> Reader {
        Reader(Held::new())
    }

    pub fn read(&mut self, kind: Kind, code: u16, flags: u64, repeat: bool) -> Option<Key> {
        let id = keys::from_mac(code);
        let release = match kind {
            Kind::Down if repeat => return None,
            Kind::Down => {
                // A real press of a key that seems to be held: its release got lost, as happens around password fields.
                self.0.change(code, id, true);
                false
            }
            Kind::Up => true,
            // Caps Lock says when it changes, and not when it is pressed and let go.
            Kind::Flags if id == CAPS_LOCK => return Some(Key { id, release: false }),
            Kind::Flags => flags & keys::mac_modifier(code)? == 0,
        };
        Some(Key { id: self.0.change(code, id, release)?, release })
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// Whether macOS lets HeyKeys hear keys in other apps.
pub fn allowed() -> bool {
    CGPreflightListenEventAccess()
}

struct State {
    audio: &'static Audio,
    reader: Reader,
    tap: Option<CFRetained<CFMachPort>>,
    heard: fn(Key),
}

/// What stops a listener from another thread.
struct Line {
    tap: CFRetained<CFMachPort>,
    lane: CFRetained<CFRunLoop>,
}

// SAFETY: a port can be invalidated, and a run loop stopped, from any thread.
unsafe impl Send for Line {}

pub struct Keyboard {
    audio: &'static Audio,
    heard: fn(Key),
    line: RefCell<Option<Line>>,
}

impl Keyboard {
    /// Every key heard is played, and then passed to `heard` on the listener's thread.
    pub fn new(audio: &'static Audio, heard: fn(Key)) -> Keyboard {
        Keyboard { audio, heard, line: RefCell::new(None) }
    }

    pub fn listening(&self) -> bool {
        self.line.borrow().is_some()
    }

    /// Returns whether it listens now. While it doesn't, macOS sends HeyKeys nothing.
    pub fn listen(&self, on: bool) -> bool {
        let mut line = self.line.borrow_mut();
        if !on {
            if let Some(Line { tap, lane }) = line.take() {
                tap.invalidate();
                lane.stop();
            }
        } else if line.is_none() && allowed() {
            *line = self.start();
        }
        line.is_some()
    }

    fn start(&self) -> Option<Line> {
        let (audio, heard) = (self.audio, self.heard);
        let (send, receive) = mpsc::channel();
        thread::Builder::new().name("HeyKeys keyboard".into()).spawn(move || {
            unsafe { pthread_set_qos_class_self_np(0x21, 0) }; // User interactive.
            let state = Box::into_raw(Box::new(RefCell::new(State { audio, reader: Reader::new(), tap: None, heard })));
            let events = [CGEventType::KeyDown, CGEventType::KeyUp, CGEventType::FlagsChanged].iter().fold(0, |mask, kind| mask | 1 << kind.0);
            // SAFETY: `state` is freed only after the tap, which is what uses it.
            let tap = unsafe { CGEvent::tap_create(CGEventTapLocation::SessionEventTap, CGEventTapPlacement::TailAppendEventTap, CGEventTapOptions::ListenOnly, events, Some(tapped), state.cast()) };
            let source = tap.as_ref().and_then(|tap| CFMachPort::new_run_loop_source(None, Some(tap), 0));
            if let (Some(tap), Some(source), Some(lane)) = (tap, source, CFRunLoop::current()) {
                unsafe { &*state }.borrow_mut().tap = Some(tap.clone());
                lane.add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
                let _ = send.send(Line { tap: tap.clone(), lane });
                // Returns when the tap is invalidated, even if that was before it began.
                CFRunLoop::run();
                tap.invalidate();
            }
            drop(unsafe { Box::from_raw(state) });
        }).ok()?;
        receive.recv().ok()
    }
}

unsafe extern "C" {
    fn pthread_set_qos_class_self_np(class: u32, priority: i32) -> i32;
}

unsafe extern "C-unwind" fn tapped(_: CGEventTapProxy, kind: CGEventType, event: NonNull<CGEvent>, state: *mut c_void) -> *mut CGEvent {
    // SAFETY: the listener's thread made this, and it is the only one that uses it.
    let mut state = unsafe { &*state.cast::<RefCell<State>>() }.borrow_mut();
    // SAFETY: macOS keeps the event until this returns.
    let event = Some(unsafe { event.as_ref() });
    let read = match kind {
        CGEventType::KeyDown => Kind::Down,
        CGEventType::KeyUp => Kind::Up,
        CGEventType::FlagsChanged => Kind::Flags,
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
            state.reader.clear();
            if let Some(tap) = &state.tap {
                CGEvent::tap_enable(tap, true);
            }
            return null_mut();
        }
        _ => return null_mut(),
    };
    let code = CGEvent::integer_value_field(event, CGEventField::KeyboardEventKeycode) as u16;
    let repeat = CGEvent::integer_value_field(event, CGEventField::KeyboardEventAutorepeat) != 0;
    if let Some(key) = state.reader.read(read, code, CGEvent::flags(event).0, repeat) {
        state.audio.play(key.id, key.release);
        (state.heard)(key);
    }
    null_mut() // Whatever a tap that only listens returns is ignored.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presses_and_releases_come_in_pairs() {
        let mut reader = Reader::new();
        let key = |id, release| Some(Key { id, release });
        assert_eq!(reader.read(Kind::Down, 0, 0, false), key(65, false));
        assert_eq!(reader.read(Kind::Down, 0, 0, true), None);
        assert_eq!(reader.read(Kind::Up, 0, 0, false), key(65, true));
        assert_eq!(reader.read(Kind::Up, 0, 0, false), None);
        // A password field swallowed the release.
        assert_eq!(reader.read(Kind::Down, 0, 0, false), key(65, false));
        assert_eq!(reader.read(Kind::Down, 0, 0, false), key(65, false));
        // The right Shift goes down while the left one is held.
        assert_eq!(reader.read(Kind::Flags, 56, 0x2_0002, false), key(0x10, false));
        assert_eq!(reader.read(Kind::Flags, 60, 0x2_0006, false), key(0x110, false));
        assert_eq!(reader.read(Kind::Flags, 56, 0x2_0004, false), key(0x10, true));
        assert_eq!(reader.read(Kind::Flags, 57, 0x1_0000, false), key(CAPS_LOCK, false));
        assert_eq!(reader.read(Kind::Flags, 57, 0, false), key(CAPS_LOCK, false));
    }
}

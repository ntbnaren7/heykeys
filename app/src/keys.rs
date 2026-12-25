//! Key rules shared with the Windows app and web/engine.js. Every key has a Windows virtual-key code, so a key keeps
//! the same category and side on every system. `RIGHT` marks the right Shift, Control, and Option.

use std::hash::{BuildHasher, RandomState};
use std::time::Instant;
#[cfg(any(windows, test))]
use std::time::Duration;

pub const RIGHT: u16 = 0x100;
pub const FN: u16 = 0xff;
pub const CAPS_LOCK: u16 = 0x14;

/// 0 regular, 1 space, 2 enter, 3 backspace, 4 modifier, 5 navigation.
pub fn category(id: u16) -> usize {
    match id & 0xff {
        0x20 => 1,
        0x0d => 2,
        0x08 => 3,
        0x10..=0x12 | CAPS_LOCK | 0x5b | 0x5c | FN => 4,
        0x21..=0x28 | 0x2d | 0x2e => 5,
        _ => 0,
    }
}

pub fn pan(id: u16) -> f32 {
    let key = (id & 0xff) as u8;
    if b"12345QWERTASDFGZXCVB".contains(&key) || matches!(key, 0x5b | 0x09 | 0x14) {
        -0.38
    } else if b"67890YUIOPHJKLNM".contains(&key) || matches!(key, 0x5c | 0x0d | 0x08 | 0x21..=0x2e) {
        0.38
    } else {
        0.0
    }
}

/// The slight pitches, up to 3% either way, that keys keep while HeyKeys runs: key `id` has the one at `id % 61`. They are
/// dealt out anew at each start, so that nobody who hears them, in a call for instance, can look up which key it was.
pub fn pitches() -> [f64; 61] {
    let deal = RandomState::new();
    let mut steps: [i8; 61] = std::array::from_fn(|at| at as i8 - 30);
    steps.sort_by_cached_key(|step| deal.hash_one(step));
    steps.map(|step| 1.0 + f64::from(step) / 1000.0)
}

/// The Mac's key codes name positions on the keyboard, in this order.
#[cfg(any(target_os = "macos", test))]
const MAC: [u8; 54] = [
    b'A', b'S', b'D', b'F', b'H', b'G', b'Z', b'X', b'C', b'V', 0xc0, b'B', b'Q', b'W', b'E', b'R', b'Y', b'T',
    b'1', b'2', b'3', b'4', b'6', b'5', 0xbb, b'9', b'7', 0xbd, b'8', b'0', 0xdd, b'O', b'U', 0xdb, b'I', b'P',
    0x0d, b'L', b'J', 0xde, b'K', 0xba, 0xdc, 0xbc, 0xbf, b'N', b'M', 0xbe, 0x09, 0x20, 0xc0, 0x08, 0x0d, 0x1b,
];

#[cfg(any(target_os = "macos", test))]
pub fn from_mac(code: u16) -> u16 {
    match code {
        0..=53 => u16::from(MAC[code as usize]),
        54 => 0x5c,
        55 => 0x5b,
        56 => 0x10,
        57 => CAPS_LOCK,
        58 => 0x12,
        59 => 0x11,
        60 => 0x10 | RIGHT,
        61 => 0x12 | RIGHT,
        62 => 0x11 | RIGHT,
        63 => FN,
        65 => 0x6e,
        67 => 0x6a,
        69 => 0x6b,
        71 => 0x90,
        75 => 0x6f,
        76 => 0x0d,
        78 => 0x6d,
        82..=89 => 0x60 + code - 82,
        91 | 92 => 0x68 + code - 91,
        96 => 0x74,
        97 => 0x75,
        98 => 0x76,
        99 => 0x72,
        100 => 0x77,
        101 => 0x78,
        103 => 0x7a,
        109 => 0x79,
        111 => 0x7b,
        114 => 0x2d,
        115 => 0x24,
        116 => 0x21,
        117 => 0x2e,
        118 => 0x73,
        119 => 0x23,
        120 => 0x71,
        121 => 0x22,
        122 => 0x70,
        123 => 0x25,
        124 => 0x27,
        125 => 0x28,
        126 => 0x26,
        _ => 0xe8, // A key HeyKeys has no name for still makes a sound.
    }
}

/// The device-specific flag that is set while each Mac modifier is held. It tells left from right.
#[cfg(any(target_os = "macos", test))]
pub fn mac_modifier(code: u16) -> Option<u64> {
    Some(match code {
        55 => 0x08,
        54 => 0x10,
        56 => 0x02,
        60 => 0x04,
        58 => 0x20,
        61 => 0x40,
        59 => 0x01,
        62 => 0x2000,
        63 => 0x80_0000,
        _ => return None,
    })
}

/// Pairs every release with its press, so holding a key makes one sound. `C` tells physical keys apart.
pub struct Held<C>(Vec<(C, u16, Instant)>);

/// Longer than Windows ever waits before it repeats a key that is held down.
#[cfg(any(windows, test))]
const LOST: Duration = Duration::from_millis(2500);

impl<C: PartialEq> Held<C> {
    pub fn new() -> Self {
        Held(Vec::new())
    }

    /// Returns the key to play. A release gives the ID its press had, even if Num Lock or Shift has since changed it.
    pub fn change(&mut self, code: C, id: u16, release: bool) -> Option<u16> {
        let at = self.0.iter().position(|(held, ..)| *held == code);
        match (at, release) {
            (Some(at), true) => Some(self.0.swap_remove(at).1),
            (None, false) => { self.0.push((code, id, Instant::now())); Some(id) }
            _ => None,
        }
    }

    /// Call this before `change` where the system doesn't say whether a press is a repeat. A held key repeats all the time, so
    /// one that was quiet for long came up unheard, as happens when the PC is locked or an administrator's window is in front.
    #[cfg(any(windows, test))]
    pub fn repeats(&mut self, code: C, now: Instant) {
        if let Some(at) = self.0.iter().position(|(held, ..)| *held == code) {
            if now.saturating_duration_since(self.0[at].2) > LOST {
                self.0.swap_remove(at);
            } else {
                self.0[at].2 = now;
            }
        }
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// The ID of a key Windows reports, which gives both Shift keys, both Ctrl keys, and both Alt keys one code each.
#[cfg(windows)]
pub fn from_windows(key: u16, scan: u16, extended: bool) -> u16 {
    match key {
        0x10 if scan == 0x36 => key | RIGHT,
        0x11 | 0x12 if extended => key | RIGHT,
        _ => key,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_keys_reach_their_categories() {
        for (code, expected) in [(0, 0), (49, 1), (36, 2), (76, 2), (51, 3), (55, 4), (57, 4), (62, 4), (63, 4), (117, 5), (126, 5), (200, 0)] {
            assert_eq!(category(from_mac(code)), expected, "key code {code}");
        }
        for code in 0..=130 {
            assert_eq!(mac_modifier(code).is_some() || code == 57, category(from_mac(code)) == 4, "key code {code}");
        }
    }

    #[test]
    fn letters_land_on_themselves() {
        // Positions from Apple's Events.h.
        for (code, letter) in [(0, 'A'), (12, 'Q'), (17, 'T'), (16, 'Y'), (31, 'O'), (35, 'P'), (37, 'L'), (45, 'N'), (46, 'M'), (29, '0'), (22, '6'), (23, '5')] {
            assert_eq!(from_mac(code), letter as u16);
        }
    }

    #[test]
    fn repeats_and_strays_are_silent() {
        let mut held = Held::new();
        assert_eq!(held.change(1, 0x61, false), Some(0x61));
        assert_eq!(held.change(1, 0x61, false), None);
        assert_eq!(held.change(1, 0x23, true), Some(0x61));
        assert_eq!(held.change(1, 0x23, true), None);
    }

    #[test]
    fn a_lost_release_silences_nothing() {
        let (mut held, start) = (Held::new(), Instant::now());
        let after = |seconds: f32| start + Duration::from_secs_f32(seconds);
        assert_eq!(held.change(1, 0x4c, false), Some(0x4c));
        for step in 1..20 {
            held.repeats(1, after(step as f32 * 2.0));
            assert_eq!(held.change(1, 0x4c, false), None, "a held key sounded again");
        }
        held.repeats(1, after(60.0));
        assert_eq!(held.change(1, 0x4c, false), Some(0x4c));
    }
}

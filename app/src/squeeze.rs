//! Packs the built-in sounds into about a third of the space without changing a sample. build.rs squeezes them, and the
//! program opens the one that is chosen. This is only for sounds inside the program: files stay `.heykeys`.

const BLOCK: usize = 64;
const TAPS: usize = 16;
const LONG: u32 = 20; // Quotients from here on are written as a plain number instead.

/// Guesses each sample from the ones before it, and learns from every miss.
struct Guess {
    past: [i32; 2],
    taps: [i32; TAPS],
    seen: [i32; TAPS],
}

impl Guess {
    fn new() -> Self {
        Guess { past: [0; 2], taps: [0; TAPS], seen: [0; TAPS] }
    }

    /// `step` receives the guess and returns the true sample and how far off the guess was.
    fn next(&mut self, step: impl FnOnce(i32) -> (i32, i32)) {
        let slope = 2 * self.past[0] - self.past[1];
        let sum: i64 = self.taps.iter().zip(&self.seen).map(|(tap, seen)| i64::from(*tap) * i64::from(*seen)).sum();
        let (sample, miss) = step((i64::from(slope) + (sum >> 12)).clamp(-32_768, 32_767) as i32);
        if miss != 0 {
            for (tap, seen) in self.taps.iter_mut().zip(&self.seen) {
                *tap += 4 * miss.signum() * seen.signum();
            }
        }
        self.seen.copy_within(..TAPS - 1, 1);
        self.seen[0] = sample - slope;
        self.past = [sample, self.past[0]];
    }
}

pub fn open(data: &[u8], clips: usize) -> Vec<Vec<i16>> {
    let mut at = 0;
    let mut bit = || {
        let bit = data[at / 8] >> (at % 8) & 1;
        at += 1;
        u32::from(bit)
    };
    let mut number = |bits: u32| (0..bits).fold(0, |number, place| number | bit() << place);
    (0..clips).map(|_| {
        let length = number(16) as usize;
        let mut clip = Vec::with_capacity(length);
        let mut guess = Guess::new();
        let mut low = 0;
        for place in 0..length {
            if place % BLOCK == 0 {
                low = number(4);
            }
            let mut high = 0;
            while high < LONG && number(1) == 1 {
                high += 1;
            }
            let code = if high == LONG { number(18) } else { high << low | number(low) };
            let miss = (code >> 1) as i32 ^ -((code & 1) as i32);
            guess.next(|guess| {
                clip.push((guess + miss) as i16);
                (guess + miss, miss)
            });
        }
        clip
    }).collect()
}

#[cfg_attr(not(test), allow(dead_code))] // Only build.rs and the tests squeeze.
pub fn squeeze(clips: &[Vec<i16>]) -> Vec<u8> {
    let (mut data, mut at) = (Vec::new(), 0);
    let mut write = |number: u32, bits: u32| {
        for place in 0..bits {
            if at % 8 == 0 {
                data.push(0u8);
            }
            *data.last_mut().unwrap() |= ((number >> place & 1) as u8) << (at % 8);
            at += 1;
        }
    };
    for clip in clips {
        write(clip.len() as u32, 16);
        let mut guess = Guess::new();
        let codes: Vec<u32> = clip.iter().map(|sample| {
            let mut code = 0;
            guess.next(|guess| {
                let miss = i32::from(*sample) - guess;
                code = (miss << 1 ^ miss >> 31) as u32;
                (i32::from(*sample), miss)
            });
            code
        }).collect();
        for block in codes.chunks(BLOCK) {
            let size = |low: u32| block.iter().map(|code| if code >> low >= LONG { LONG + 18 } else { (code >> low) + 1 + low }).sum::<u32>();
            let low = (0..16).min_by_key(|low| size(*low)).unwrap();
            write(low, 4);
            for code in block {
                let high = (code >> low).min(LONG);
                write((1 << high) - 1, high);
                if high == LONG {
                    write(*code, 18);
                } else {
                    write(0, 1);
                    write(*code, low);
                }
            }
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_come_back_unchanged() {
        let mut noise = 1u32;
        let hiss = (0..5000).map(|_| { noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (noise >> 16) as i16 }).collect();
        let tone = (0..5000).map(|at| ((at as f32 / 9.0).sin() * 32_767.0) as i16).collect();
        let clips = vec![hiss, tone, vec![], vec![i16::MIN; 100], vec![i16::MAX, i16::MIN, i16::MAX, 0], vec![0; 700]];
        assert_eq!(open(&squeeze(&clips), clips.len()), clips);
    }
}

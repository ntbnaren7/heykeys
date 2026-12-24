//! Red Hat Display, baked by tools/font.py at two weights. Any weight between them is a mix of the two.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

static DATA: &[u8] = include_bytes!("../../font.bin");
const HEAD: usize = 10;
const GLYPH: usize = 16;
const PAIR: usize = 8;

#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub size: f32,
    pub weight: f32,
    /// Extra room after each letter, in parts of the size.
    pub spacing: f32,
    /// Whether every digit is as wide as a zero, so that numbers don't jump as they change.
    pub steady: bool,
}

pub const fn style(size: f32, weight: f32) -> Style {
    Style { size, weight, spacing: 0.0, steady: false }
}

pub const fn tight(size: f32, weight: f32, spacing: f32) -> Style {
    Style { size, weight, spacing, steady: false }
}

pub const fn steady(size: f32, weight: f32, spacing: f32) -> Style {
    Style { size, weight, spacing, steady: true }
}

/// A character from one of the system's typefaces. Its size is 1, and each point tells whether it is on the curve.
pub struct Foreign {
    pub advance: f32,
    pub contours: Vec<Vec<(bool, f32, f32)>>,
}

#[derive(Clone)]
pub enum Glyph {
    Own(usize),
    Foreign(Rc<Foreign>),
}

type Lookup = fn(char) -> Option<Foreign>;

thread_local! {
    static OTHERS: RefCell<(Option<Lookup>, HashMap<char, Glyph>)> = RefCell::default();
}

/// Sets where to look for characters that the typeface doesn't have, such as those in the name of an added recording.
pub fn look_elsewhere(lookup: Lookup) {
    OTHERS.with_borrow_mut(|others| others.0 = Some(lookup));
}

fn u16_at(at: usize) -> u16 {
    u16::from_le_bytes([DATA[at], DATA[at + 1]])
}

fn i16_at(at: usize) -> f32 {
    f32::from(u16_at(at) as i16)
}

fn u32_at(at: usize) -> u32 {
    u32::from(u16_at(at)) | u32::from(u16_at(at + 2)) << 16
}

fn units() -> f32 {
    f32::from(u16_at(0))
}

fn glyphs() -> usize {
    usize::from(u16_at(6))
}

fn pairs() -> usize {
    usize::from(u16_at(8))
}

/// How much of the heavy outline to mix in. The typeface doesn't grow evenly between its weights.
fn heaviness(weight: f32) -> f32 {
    const STEPS: [(f32, f32); 6] = [(400.0, 0.0), (547.0, 0.2), (652.0, 0.4), (758.0, 0.6), (829.0, 0.8), (900.0, 1.0)];
    let spread = |weight: f32| {
        let at = STEPS.iter().position(|step| step.0 >= weight).unwrap_or(5).max(1);
        let ((a, b), (c, d)) = (STEPS[at - 1], STEPS[at]);
        b + (d - b) * (weight - a) / (c - a)
    };
    let least = spread(500.0);
    ((spread(weight) - least) / (1.0 - least)).clamp(0.0, 1.0)
}

fn find(character: char) -> Glyph {
    let (mut low, mut high) = (0, glyphs());
    while low < high {
        let middle = (low + high) / 2;
        match u32_at(HEAD + middle * GLYPH).cmp(&(character as u32)) {
            std::cmp::Ordering::Equal => return Glyph::Own(middle),
            std::cmp::Ordering::Less => low = middle + 1,
            std::cmp::Ordering::Greater => high = middle,
        }
    }
    OTHERS.with_borrow_mut(|(lookup, known)| {
        known.entry(character).or_insert_with(|| {
            let found = lookup.and_then(|lookup| lookup(character));
            found.map_or_else(|| if character == '?' { Glyph::Foreign(Rc::new(Foreign { advance: 0.5, contours: Vec::new() })) } else { find('?') }, |found| Glyph::Foreign(Rc::new(found)))
        }).clone()
    })
}

fn kerning(left: usize, right: usize, heavy: f32) -> f32 {
    let start = HEAD + glyphs() * GLYPH;
    let wanted = (left as u16, right as u16);
    let (mut low, mut high) = (0, pairs());
    while low < high {
        let middle = (low + high) / 2;
        let at = start + middle * PAIR;
        match (u16_at(at), u16_at(at + 2)).cmp(&wanted) {
            std::cmp::Ordering::Equal => return i16_at(at + 4) + (i16_at(at + 6) - i16_at(at + 4)) * heavy,
            std::cmp::Ordering::Less => low = middle + 1,
            std::cmp::Ordering::Greater => high = middle,
        }
    }
    0.0
}

/// Places every character of `text` from 0 on, and returns where the line ends.
pub fn lay(text: &str, style: &Style, mut place: impl FnMut(&Glyph, f32)) -> f32 {
    let heavy = heaviness(style.weight);
    let em = style.size / units();
    let own = |glyph: usize| {
        let at = HEAD + glyph * GLYPH;
        f32::from(u16_at(at + 4)) + (f32::from(u16_at(at + 6)) - f32::from(u16_at(at + 4))) * heavy
    };
    let (mut x, mut before) = (0.0, None);
    for character in text.chars() {
        let glyph = find(character);
        let steady = style.steady && character.is_ascii_digit();
        match &glyph {
            Glyph::Own(at) => {
                if let Some(before) = before.filter(|_| !steady) {
                    x += kerning(before, *at, heavy) * em;
                }
                let advance = own(*at) * em;
                let room = if let (true, Glyph::Own(zero)) = (steady, find('0')) { own(zero) * em } else { advance };
                place(&glyph, x + (room - advance) / 2.0);
                x += room;
                before = (!steady).then_some(*at);
            }
            Glyph::Foreign(other) => {
                place(&glyph, x);
                x += other.advance * style.size;
                before = None;
            }
        }
        x += style.spacing * style.size;
    }
    x
}

pub fn width(text: &str, style: &Style) -> f32 {
    lay(text, style, |_, _| {})
}

/// Where letters stand in a line of height `height` that starts at `top`.
pub fn baseline(top: f32, height: f32, size: f32) -> f32 {
    let (above, below) = (i16_at(2) / units() * size, -i16_at(4) / units() * size);
    top + (height - above - below) / 2.0 + above
}

/// Adds a character's outline to `lines`, in screen pixels.
pub fn outline(glyph: &Glyph, style: &Style, x: f32, baseline: f32, scale: f32, lines: &mut Vec<[f32; 4]>) {
    match glyph {
        Glyph::Own(at) => {
            let heavy = heaviness(style.weight);
            let em = style.size / units() * scale;
            let at = HEAD + at * GLYPH;
            let mut from = HEAD + glyphs() * GLYPH + pairs() * PAIR + u32_at(at + 8) as usize;
            let mut points = Vec::new();
            for _ in 0..u32_at(at + 12) {
                let count = usize::from(u16_at(from));
                points.clear();
                points.extend((0..count).map(|at| {
                    let at = from + 2 + at * 10;
                    let mix = |light: usize| i16_at(at + light) + (i16_at(at + light + 4) - i16_at(at + light)) * heavy;
                    (u16_at(at) == 1, x + mix(2) * em, baseline - mix(4) * em)
                }));
                contour(&points, lines);
                from += 2 + count * 10;
            }
        }
        Glyph::Foreign(other) => {
            let em = style.size * scale;
            for points in &other.contours {
                let points: Vec<_> = points.iter().map(|(on, px, py)| (*on, x + px * em, baseline - py * em)).collect();
                contour(&points, lines);
            }
        }
    }
}

/// Turns one loop of a TrueType outline into straight lines.
fn contour(points: &[(bool, f32, f32)], lines: &mut Vec<[f32; 4]>) {
    let count = points.len();
    if count < 2 {
        return;
    }
    let half = |a: (bool, f32, f32), b: (bool, f32, f32)| ((a.1 + b.1) / 2.0, (a.2 + b.2) / 2.0);
    let first = points.iter().position(|point| point.0);
    let start = first.map_or_else(|| half(points[0], points[count - 1]), |at| (points[at].1, points[at].2));
    let offset = first.map_or(0, |at| at + 1);
    let mut from = start;
    let mut bend: Option<(bool, f32, f32)> = None;
    let mut to = |from: &mut (f32, f32), bend: Option<(bool, f32, f32)>, end: (f32, f32)| {
        if let Some((_, bx, by)) = bend {
            let size = (from.0 - 2.0 * bx + end.0).abs() + (from.1 - 2.0 * by + end.1).abs();
            let steps = (size * 1.5).sqrt().ceil().clamp(1.0, 24.0) as usize;
            let origin = *from;
            for step in 1..=steps {
                let t = step as f32 / steps as f32;
                let mix = |a: f32, b: f32, c: f32| (1.0 - t) * (1.0 - t) * a + 2.0 * t * (1.0 - t) * b + t * t * c;
                let next = (mix(origin.0, bx, end.0), mix(origin.1, by, end.1));
                lines.push([from.0, from.1, next.0, next.1]);
                *from = next;
            }
        } else {
            lines.push([from.0, from.1, end.0, end.1]);
            *from = end;
        }
    };
    for at in 0..count {
        let point = points[(offset + at) % count];
        if point.0 {
            to(&mut from, bend.take(), (point.1, point.2));
        } else {
            if let Some(before) = bend {
                to(&mut from, bend, half(before, point));
            }
            bend = Some(point);
        }
    }
    to(&mut from, bend, start);
}

/// Breaks `text` into lines no wider than `room`.
pub fn wrap<'a>(text: &'a str, style: &Style, room: f32) -> Vec<&'a str> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let (mut start, mut end) = (0, 0);
        for (at, word) in paragraph.split(' ').scan(0, |at, word| { let from = *at; *at += word.len() + 1; Some((from, word)) }) {
            let next = at + word.len();
            if end > start && width(&paragraph[start..next], style) > room {
                lines.push(&paragraph[start..end]);
                start = at;
            }
            end = next;
        }
        lines.push(&paragraph[start..end]);
    }
    lines
}

/// Breaks `text` into as few lines as fit, all about the same width.
pub fn balance<'a>(text: &'a str, style: &Style, room: f32) -> Vec<&'a str> {
    let least = wrap(text, style, room);
    if least.len() < 2 {
        return least;
    }
    let (mut low, mut high) = (0.0, room);
    for _ in 0..8 {
        let middle = (low + high) / 2.0;
        let lines = wrap(text, style, middle);
        if lines.len() == least.len() && lines.iter().all(|line| width(line, style) <= room) { high = middle } else { low = middle }
    }
    wrap(text, style, high)
}

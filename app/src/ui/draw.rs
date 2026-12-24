//! Draws the window. The same pass finds out where everything is, so what can be seen and what can be pressed never differ.

use super::font::{Style, balance, baseline, steady, style, tight, width, wrap};
use super::paint::{BLACK, Canvas, Cap, Color, Rect, WHITE, hex, rect};
use super::view::{Act, Filter, LENGTHS, Page, Sheet, Theme, View, links};
use super::SIZE;
use crate::pack::{Pack, known};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Button,
    Switch,
    Choice,
    Field,
    Slider,
    Text,
}

/// Something in the window that can be pressed, or read out.
pub struct Hit {
    pub act: Act,
    pub area: Rect,
    pub role: Role,
    pub name: Cow<'static, str>,
    pub on: bool,
}

const LOGO: Rect = rect(24.0, 12.0, 46.0, 32.0);
pub const LIBRARY: Rect = rect(322.0, 48.0, 758.0, 526.0);
pub const DECK: Rect = rect(331.0, 583.0, 728.0, 102.0);
pub const METERS: Rect = rect(322.0, 54.0, 520.0, 54.0);
pub const TEXT: Rect = rect(322.0, 116.0, 750.0, 304.0);
const PANE: f32 = 310.0;
const LEFT: f32 = 332.0;
const RIGHT: f32 = 1058.0;
const BOTTOM: f32 = 684.0;
const LINE: f32 = 1.45;
const BODY: Style = style(15.0, 500.0);

const TILE: Cap = Cap { radius: (11.0, 9.0), inset: (2.0, 5.0, 9.0), skirt: (0.07, 0.2), from: 0.55, side: (0.12, 8.0), shine: 0.2, rim: 0.55, shadow: 0.4 };
const TILE_DOWN: Cap = Cap { inset: (6.0, 5.0, 5.0), shadow: 0.0, ..TILE };
const BUTTON: Cap = Cap { radius: (13.0, 9.0), inset: (2.0, 6.0, 10.0), skirt: (0.06, 0.2), from: 0.55, side: (0.12, 8.0), shine: 0.26, rim: 0.6, shadow: 0.35 };
const DOME: Cap = Cap { radius: (23.0, 18.0), inset: (2.0, 5.0, 9.0), ..BUTTON };

pub fn whole() -> Rect {
    rect(0.0, 0.0, SIZE.0, SIZE.1)
}

/* The drawn keyboard: 65%, 16 key widths across */

const U: f32 = 42.0;
const BOARD: Rect = rect(344.9, 428.4, 700.14, 243.6);

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Plain,
    Mod,
    Accent,
    Knob,
}

type Key = (u16, &'static str, f32, Kind);
use Kind::{Accent, Knob, Mod, Plain};

const KEYS: [&[Key]; 5] = [
    &[(27, "esc", 1.0, Accent), (49, "! 1", 1.0, Plain), (50, "@ 2", 1.0, Plain), (51, "# 3", 1.0, Plain), (52, "$ 4", 1.0, Plain), (53, "% 5", 1.0, Plain), (54, "^ 6", 1.0, Plain),
        (55, "& 7", 1.0, Plain), (56, "* 8", 1.0, Plain), (57, "( 9", 1.0, Plain), (48, ") 0", 1.0, Plain), (189, "_ -", 1.0, Plain), (187, "+ =", 1.0, Plain), (8, "back", 2.0, Mod), (0, "", 1.0, Knob)],
    &[(9, "tab", 1.5, Mod), (81, "Q", 1.0, Plain), (87, "W", 1.0, Plain), (69, "E", 1.0, Plain), (82, "R", 1.0, Plain), (84, "T", 1.0, Plain), (89, "Y", 1.0, Plain), (85, "U", 1.0, Plain),
        (73, "I", 1.0, Plain), (79, "O", 1.0, Plain), (80, "P", 1.0, Plain), (219, "{ [", 1.0, Plain), (221, "} ]", 1.0, Plain), (220, "| \\", 1.5, Mod), (33, "pgup", 1.0, Mod)],
    &[(20, "caps", 1.75, Mod), (65, "A", 1.0, Plain), (83, "S", 1.0, Plain), (68, "D", 1.0, Plain), (70, "F", 1.0, Plain), (71, "G", 1.0, Plain), (72, "H", 1.0, Plain), (74, "J", 1.0, Plain),
        (75, "K", 1.0, Plain), (76, "L", 1.0, Plain), (186, ": ;", 1.0, Plain), (222, "\" '", 1.0, Plain), (13, "enter", 2.25, Accent), (34, "pgdn", 1.0, Mod)],
    &[(16, "shift", 2.25, Mod), (90, "Z", 1.0, Plain), (88, "X", 1.0, Plain), (67, "C", 1.0, Plain), (86, "V", 1.0, Plain), (66, "B", 1.0, Plain), (78, "N", 1.0, Plain), (77, "M", 1.0, Plain),
        (188, "< ,", 1.0, Plain), (190, "> .", 1.0, Plain), (191, "? /", 1.0, Plain), (0x110, "shift", 1.75, Mod), (38, "↑", 1.0, Accent), (35, "end", 1.0, Mod)],
    &[(17, "ctrl", 1.25, Mod), (91, "win", 1.25, Mod), (18, "alt", 1.25, Mod), (32, "", 6.25, Plain), (0x112, "alt", 1.5, Mod), (0x111, "ctrl", 1.5, Mod), (37, "←", 1.0, Accent), (40, "↓", 1.0, Accent), (39, "→", 1.0, Accent)],
];

/* Pieces */

struct Pen<'a> {
    v: &'a View,
    c: &'a mut Canvas,
    hits: Vec<Hit>,
}

fn top(area_top: f32, height: f32, look: &Style) -> f32 {
    baseline(area_top, height, look.size)
}

impl Pen<'_> {
    fn hit(&mut self, act: Act, area: Rect, role: Role, name: impl Into<Cow<'static, str>>, on: bool) {
        self.hits.push(Hit { act, area, role, name: name.into(), on });
    }

    fn hot(&self, act: Act) -> bool {
        self.v.hover == Some(act) && self.v.pressed.is_none_or(|pressed| pressed == act)
    }

    /// The ring around whatever the Tab key has reached.
    fn ring(&mut self, act: Act, area: Rect, radius: f32, color: Color) {
        if self.v.focus == Some(act) {
            self.c.outline(area.grow(4.0), radius + 4.0, 2.5, color);
        }
    }

    fn slide(&mut self, x: f32, y: f32, at: usize) {
        let t = &self.v.theme;
        let part = self.v.slides[at];
        self.c.fill(rect(x, y, 40.0, 23.0), 11.5, t.ink.fade(0.24).mix(t.on, part));
        let dot = rect(x + 3.0 + 17.0 * part, y + 3.0, 17.0, 17.0);
        self.c.shadow(dot.moved(0.0, 1.0), 8.5, 2.0, BLACK.fade(0.4));
        self.c.fill(dot, 8.5, WHITE);
    }

    /// A row of choices. Returns its left edge when `right` is given, and its right edge otherwise.
    fn tabs(&mut self, x: f32, y: f32, height: f32, items: &[(Act, &'static str, bool)], from_right: bool) -> f32 {
        const LOOK: Style = style(14.0, 650.0);
        let room = |name: &str| if name.is_empty() { 16.0 } else { width(name, &LOOK) } + 22.0;
        let full = items.iter().map(|item| room(item.1)).sum::<f32>() + 2.0 * (items.len() - 1) as f32 + 6.0;
        let x = if from_right { x - full } else { x };
        let (ink, page, quiet) = (self.v.theme.ink, self.v.theme.page, self.v.theme.quiet);
        self.c.fill(rect(x, y, full, height), 11.0, quiet);
        let mut at = x + 3.0;
        for (act, name, on) in items {
            let area = rect(at, y + 3.0, room(name), height - 6.0);
            if *on {
                self.c.fill(area, 8.0, ink);
            } else if self.hot(*act) {
                self.c.fill(area, 8.0, ink.fade(0.07));
            }
            let color = if *on { page } else { ink };
            if name.is_empty() {
                heart(self.c, area.middle(), 16.0, color, false);
            } else {
                self.c.label(area, name, &LOOK, color, 0.5);
            }
            self.ring(*act, area, 8.0, ink);
            self.hit(*act, area, Role::Choice, if name.is_empty() { "Favourites" } else { name }, *on);
            at += area.w + 2.0;
        }
        if from_right { x } else { x + full }
    }

    fn button(&mut self, area: Rect, act: Act, name: &'static str) {
        let t = &self.v.theme;
        let sink = if self.v.pressed == Some(act) { 6.0 } else { 0.0 };
        let color = if self.hot(act) { t.accent.brighter(1.05) } else { t.accent };
        let face = self.c.cap(area, &BUTTON, color, sink);
        self.c.label(face, name, &style(15.0, 780.0), t.on_accent, 0.5);
        self.hit(act, area, Role::Button, name, false);
    }

    /// A plain button. Returns its left edge.
    fn plain(&mut self, right: f32, y: f32, act: Act, name: &'static str) -> f32 {
        const LOOK: Style = style(14.0, 700.0);
        let wide = width(name, &LOOK) + 28.0;
        let area = rect(right - wide, y, wide, 34.3);
        let (quiet, ink) = (self.v.theme.quiet, self.v.theme.ink);
        self.c.fill(area, 10.0, if self.hot(act) { quiet.mix(ink, 0.08) } else { quiet });
        self.c.label(area, name, &LOOK, ink, 0.5);
        self.ring(act, area, 10.0, ink);
        self.hit(act, area, Role::Button, name, false);
        area.x
    }

    fn round(&mut self, area: Rect, act: Act, color: Color) {
        if self.hot(act) {
            self.c.fill(area, area.w / 2.0, color.fade(0.16));
        }
        self.ring(act, area.grow(-4.0), 16.0, color);
    }
}

fn arc(points: &mut Vec<(f32, f32)>, (cx, cy): (f32, f32), radius: f32, from: f32, to: f32, steps: usize) {
    points.extend((0..=steps).map(|step| {
        let angle = (from + (to - from) * step as f32 / steps as f32).to_radians();
        (cx + radius * angle.cos(), cy + radius * angle.sin())
    }));
}

fn heart(c: &mut Canvas, (cx, cy): (f32, f32), size: f32, color: Color, full: bool) {
    if !c.sees(rect(cx - size, cy - size, size * 2.0, size * 2.0)) {
        return;
    }
    let mut points = Vec::new();
    let mut side = |a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32)| {
        points.extend((0..=8).map(|step| {
            let t = step as f32 / 8.0;
            let u = 1.0 - t;
            let mix = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
            (mix(a.0, b.0, c.0, d.0), mix(a.1, b.1, c.1, d.1))
        }));
    };
    side((12.0, 20.0), (12.0, 20.0), (4.0, 15.0), (4.0, 9.3));
    arc(&mut points, (8.3, 9.19), 4.3, 178.5, 329.4, 9);
    arc(&mut points, (15.7, 9.19), 4.3, 210.6, 361.5, 9);
    points.extend((0..=8).map(|step| {
        let (t, u) = (step as f32 / 8.0, 1.0 - step as f32 / 8.0);
        let mix = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
        (mix(20.0, 20.0, 12.0, 12.0), mix(9.3, 15.0, 20.0, 20.0))
    }));
    let scale = size / 24.0;
    for point in &mut points {
        *point = (cx + (point.0 - 12.0) * scale, cy + (point.1 - 12.0) * scale);
    }
    if full {
        c.polygon(&points, color);
    }
    c.stroke(&points, 1.9 * scale, color);
}

/// HeyKeys' own keycap, with "hey" on it. Returns the line that "hey" stands on.
pub fn logo(c: &mut Canvas, area: Rect, color: Color, ink: Color, sunk: f32) -> f32 {
    let unit = area.h / 32.0;
    let cap = Cap {
        radius: (9.0 * unit, 7.0 * unit), inset: ((1.5 + 4.0 * sunk) * unit, 3.5 * unit, (7.0 - 4.0 * sunk) * unit), skirt: (0.09, 0.22), from: 0.5, side: (0.12, 6.0 * unit),
        shine: 0.24, rim: 0.6, shadow: 0.0,
    };
    let face = c.cap(area, &cap, color, 0.0);
    let look = tight(1.0, 900.0, -0.035);
    let size = (face.w - 5.0 * unit) / (width("hey", &look) + 0.035);
    let look = Style { size, ..look };
    // "hey" has a tail and a tall h, so its middle is not the middle of a line.
    let baseline = face.y + face.h / 2.0 + size * 0.285;
    c.text(face.x + 2.5 * unit, baseline, "hey", &look, ink);
    baseline
}

/* The left side */

fn aside(p: &mut Pen) {
    let (v, t) = (p.v, &p.v.theme);
    let pack = v.pack;
    p.c.fill(rect(0.0, 0.0, PANE, SIZE.1), 0.0, t.pane);
    let (accent, on_accent, on) = (t.accent, t.on_accent, t.on_switch);
    logo(p.c, LOGO, accent, on_accent, 0.0);

    let long = pack.title.split(' ').map(|word| word.chars().count()).max().unwrap_or(1) as f32;
    let name = tight((222.0 / (long * 0.56)).min(38.0), 880.0, -0.04);
    let lines = wrap(&pack.title, &name, 224.0);
    for (at, line) in lines.iter().enumerate() {
        p.c.text(24.0, top(62.0 + at as f32 * name.size, name.size, &name), line, &name, on);
    }
    let keep = rect(255.0, 61.0, 40.0, 40.0);
    p.round(keep, Act::Keep, on);
    heart(p.c, keep.middle(), 19.0, on, v.kept(pack));
    p.hit(Act::Keep, keep, Role::Switch, "Favourite", v.kept(pack));

    let blurb = style(16.0, 500.0);
    let y = 62.0 + (lines.len() as f32 * name.size).max(39.0) + 9.0;
    let mut said = wrap(&pack.blurb, &blurb, 262.0);
    if said.last().is_some_and(|line| !line.contains(' ')) {
        said = balance(&pack.blurb, &blurb, 262.0);
    }
    for (at, line) in said.iter().enumerate() {
        p.c.text(24.0, top(y + at as f32 * 21.6, 21.6, &blurb), line, &blurb, on);
    }

    for (shape, middle) in layers(v) {
        drawing(p.c, t, shape, pack, middle, v.sunk);
        let (label, value, note): (_, &str, &str) = match shape {
            Shape::Cap => ("Keycaps", &pack.keycaps, ""),
            Shape::Switch => ("Switch", if known(&pack.feel) { &pack.feel } else { &pack.model }, if known(&pack.mods) { &pack.mods } else { "" }),
            Shape::Plate => ("Plate", &pack.plate, ""),
            Shape::Case => ("Case", &pack.case, ""),
        };
        let (small, strong) = (style(13.0, 500.0), style(16.0, 780.0));
        let values = wrap(value, &strong, 130.0);
        let notes = if note.is_empty() { Vec::new() } else { wrap(note, &small, 130.0) };
        let mut y = middle - (15.9 + 19.5 * values.len() as f32 + 15.9 * notes.len() as f32) / 2.0;
        for (line, look, tall) in std::iter::once((label, &small, 15.9)).chain(values.into_iter().map(|line| (line, &strong, 19.5))).chain(notes.into_iter().map(|line| (line, &small, 15.9))) {
            p.c.text(156.0, top(y, tall, look), line, look, on);
            y += tall;
        }
    }

    let wide = width("Listen", &style(15.0, 780.0)) + 48.0;
    p.button(rect(24.0, 632.25, wide, 49.75), Act::Listen, "Listen");
    p.ring(Act::Listen, rect(24.0, 632.25, wide, 49.75), 13.0, on);
    let (cap, leg) = (t.tint(0.97, 0.018), t.tint(0.33, 0.07));
    for (x, by, name) in [(145.0, -1, "Previous switch"), (200.0, 1, "Next switch")] {
        let act = Act::Step(by);
        let area = rect(x, 634.0, 46.0, 46.0);
        let face = p.c.cap(area, &DOME, if p.hot(act) { cap.brighter(1.05) } else { cap }, if v.pressed == Some(act) { 6.0 } else { 0.0 });
        let (cx, cy) = face.middle();
        let tip = by as f32 * 2.6;
        p.c.stroke(&[(cx - tip, cy - 5.1), (cx + tip, cy), (cx - tip, cy + 5.1)], 1.6, leg);
        p.ring(act, area, 23.0, on);
        p.hit(act, area, Role::Button, name, false);
    }
    let about = rect(255.0, 637.0, 40.0, 40.0);
    p.round(about, Act::About, on);
    let (cx, cy) = about.middle();
    p.c.outline(rect(cx - 7.9, cy - 7.9, 15.8, 15.8), 7.9, 1.5, on);
    p.c.stroke(&[(cx, cy - 0.7), (cx, cy + 3.9)], 1.5, on);
    p.c.stroke(&[(cx, cy - 3.7), (cx, cy - 3.6)], 1.7, on);
    p.hit(Act::About, about, Role::Button, "About this switch", false);
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Cap,
    Switch,
    Plate,
    Case,
}

/// The parts of the build that are known, and the height each is drawn at.
fn layers(v: &View) -> Vec<(Shape, f32)> {
    let pack = v.pack;
    let mut shapes = vec![Shape::Switch];
    if known(&pack.keycaps) {
        shapes.insert(0, Shape::Cap);
    }
    if known(&pack.plate) {
        shapes.push(Shape::Plate);
    }
    if known(&pack.case) {
        shapes.push(Shape::Case);
    }
    let count = shapes.len() as f32;
    shapes.into_iter().enumerate().map(|(at, shape)| (shape, 403.0 + (at as f32 - (count - 1.0) / 2.0) * 90.0)).collect()
}

/// The parts of the drawing that move with a key.
pub fn moving(v: &View) -> Vec<Rect> {
    layers(v).into_iter().filter(|(shape, _)| matches!(shape, Shape::Cap | Shape::Switch)).map(|(_, middle)| rect(48.0, middle - 32.0, 70.0, 66.0)).collect()
}

/// The first word found in a material's name decides its colour.
fn material(name: &str) -> Option<Color> {
    const MATERIALS: [(&str, u32); 11] = [("hardwood", 0xa9713f), ("fr4", 0x46a877), ("steel", 0xa9b2bd), ("aluminium", 0xd5dae1), ("copper", 0xd9814f), ("polycarbonate", 0xe3f3fa),
        ("polypropylene", 0xf3efe5), ("brass", 0xe6bb50), ("plastic", 0x45434f), ("ceramic", 0xffffff), ("metal", 0xb9c0c9)];
    let name = name.to_lowercase();
    MATERIALS.iter().find(|(word, _)| name.contains(word)).map(|(_, color)| hex(*color))
}

fn drawing(c: &mut Canvas, t: &Theme, shape: Shape, pack: &Pack, middle: f32, sunk: f32) {
    if !c.sees(rect(20.0, middle - 40.0, 126.0, 80.0)) {
        return;
    }
    let default = t.tint(0.97, 0.018);
    let fall = 7.0 * sunk;
    let place = move |x: f32, y: f32| (24.0 + x * 0.983, middle - 31.5 + y * 0.983);
    let shadow = |c: &mut Canvas, half: f32, low: f32, high: f32, upper: f32| {
        for drop in [1.0, 2.4, 3.8, 5.2] {
            let points = [(60.0 - half, low), (60.0, low + half / 2.0), (60.0 + half, low), (60.0 + upper, high), (60.0, high - upper / 2.0), (60.0 - upper, high)].map(|(x, y)| place(x, y + drop));
            c.polygon(&points, BLACK.fade(0.055));
        }
    };
    // A box seen from above one corner. `foot` and `head` are half widths, so a smaller head slopes the sides.
    let solid = |c: &mut Canvas, y: f32, height: f32, foot: f32, head: f32, color: Color| {
        let at = |half: f32, level: f32| [place(60.0 - half, level), place(60.0, level + half / 2.0), place(60.0 + half, level), place(60.0, level - half / 2.0)];
        let (low, high) = (at(foot, y), at(head, y - height));
        c.polygon(&[low[0], low[1], high[1], high[0]], color.shaded(0.84));
        c.polygon(&[low[1], low[2], high[2], high[1]], color.shaded(0.66));
        c.polygon(&high, color);
    };
    match shape {
        Shape::Cap => {
            shadow(c, 32.0, 44.0 + fall, 23.0 + fall, 22.0);
            solid(c, 44.0 + fall, 21.0, 32.0, 22.0, material(&pack.keycaps).unwrap_or(default));
            c.polygon(&[(43.0, 24.0), (60.0, 32.5), (77.0, 24.0), (60.0, 15.5)].map(|(x, y)| place(x, y + fall)), BLACK.fade(0.06));
        }
        Shape::Switch => {
            shadow(c, 24.0, 48.0, 25.0, 15.0);
            solid(c, 24.0 + fall, 9.0, 9.0, 9.0, t.pop);
            solid(c, 48.0, 10.0, 24.0, 24.0, hex(0x393744));
            solid(c, 38.0, 13.0, 23.0, 15.0, hex(0x56535f));
            solid(c, 26.0 + fall, 9.0, 8.0, 8.0, t.pop);
        }
        Shape::Plate => {
            let color = material(&pack.plate).unwrap_or(default);
            shadow(c, 50.0, 37.0, 33.0, 50.0);
            solid(c, 37.0, 4.0, 50.0, 50.0, color);
            c.polygon(&[place(43.0, 33.0), place(60.0, 41.5), place(77.0, 33.0), place(60.0, 24.5)], color.shaded(0.42));
        }
        Shape::Case => {
            let color = material(&pack.case).unwrap_or(default);
            shadow(c, 52.0, 40.0, 26.0, 52.0);
            solid(c, 40.0, 14.0, 52.0, 52.0, color);
            c.polygon(&[(16.0, 26.0), (60.0, 48.0), (104.0, 26.0), (60.0, 4.0)].map(|(x, y)| place(x, y)), color.shaded(0.42));
            c.polygon(&[(24.0, 27.0), (60.0, 45.0), (96.0, 27.0), (60.0, 9.0)].map(|(x, y)| place(x, y)), color.shaded(0.58));
        }
    }
}

/* The title bar */

fn bar(p: &mut Pen) {
    let (v, ink, soft, quiet) = (p.v, p.v.theme.ink, p.v.theme.soft, p.v.theme.quiet);
    let look = style(15.0, 700.0);
    let mut x = 322.0;
    for (page, name) in [(Page::Switches, "Switches"), (Page::Typing, "Typing test"), (Page::Settings, "Settings")] {
        let act = Act::Page(page);
        let area = rect(x, 9.1, width(name, &look) + 24.0, 33.8);
        if v.page == page {
            p.c.fill(area, 9.0, quiet);
        }
        p.c.label(area, name, &look, if v.page == page || p.hot(act) { ink } else { soft }, 0.5);
        p.ring(act, area.grow(-3.0), 7.0, ink);
        p.hit(act, area, Role::Choice, name, v.page == page);
        x = area.right() + 2.0;
    }
    for (act, x, name) in [(Act::Minimise, 988.0, "Minimise"), (Act::Close, 1034.0, "Close")] {
        let area = rect(x, 0.0, 46.0, 36.0);
        let hot = p.hot(act);
        if hot {
            p.c.fill(area, 0.0, if act == Act::Close { hex(0xc42b1c) } else { quiet });
        }
        let (cx, cy) = (x + 23.0, 18.0);
        if act == Act::Minimise {
            p.c.fill(rect(cx - 5.0, cy, 10.0, 1.0), 0.0, ink);
        } else {
            let color = if hot { WHITE } else { ink };
            p.c.stroke(&[(cx - 4.8, cy - 4.8), (cx + 4.8, cy + 4.8)], 1.05, color);
            p.c.stroke(&[(cx - 4.8, cy + 4.8), (cx + 4.8, cy - 4.8)], 1.05, color);
        }
        p.ring(act, area.grow(-7.0), 5.0, ink);
        p.hit(act, area, Role::Button, name, false);
    }
    const NAME: &str = "Play across Windows";
    let look = style(14.0, 700.0);
    let wide = width(NAME, &look) + 50.0;
    let area = rect(974.0 - wide, 14.5, wide, 23.0);
    p.c.label(area, NAME, &look, ink, 0.0);
    p.slide(934.0, 14.5, 0);
    p.ring(Act::Power, area, 9.0, ink);
    p.hit(Act::Power, area, Role::Switch, NAME, v.on);
}

/* The switches */

const ROOM: f32 = 425.25; // Between the tray's inner edges.

fn rows(count: usize) -> (usize, f32) {
    let rows = count.div_ceil(8).max(1);
    (rows, ((ROOM - 4.0 * (rows - 1) as f32) / rows as f32).clamp(46.0, ROOM / 6.0))
}

/// How far the library can scroll.
pub fn overflow(count: usize) -> f32 {
    let (rows, tall) = rows(count);
    (rows as f32 * (tall + 4.0) - 4.0 - ROOM).max(0.0)
}

fn switches(p: &mut Pen) {
    let v = p.v;
    let (ink, card, edge, soft) = (v.theme.ink, v.theme.card, v.theme.edge, v.theme.soft);
    let filters = [(Filter::All, "All"), (Filter::Linear, "Linear"), (Filter::Tactile, "Tactile"), (Filter::Clicky, "Clicky"), (Filter::Recorded, "Recorded"), (Filter::Favourites, "")]
        .map(|(filter, name)| (Act::Filter(filter), name, v.filter == filter));
    let end = p.tabs(RIGHT, 52.0, 39.75, &filters, true) - 10.0;

    let field = rect(LEFT, 52.0, end - LEFT, 39.75);
    p.c.fill(field, 11.0, card);
    if v.searching { p.c.outline(field, 11.0, 2.5, v.theme.on) } else { p.c.outline(field, 11.0, 1.0, edge) }
    let write = top(field.y, field.h, &BODY);
    p.c.inside(field.grow(-9.0).join(rect(field.x + 9.0, field.y + 2.0, 1.0, field.h - 4.0)), |c| {
        let long = width(&v.query, &BODY);
        let x = field.x + 15.0 - (long - field.w + 32.0).max(0.0);
        let end = if v.query.is_empty() {
            c.text(x, write, "Search a name or a sound, like deep", &BODY, soft);
            x
        } else {
            c.text(x, write, &v.query, &BODY, ink)
        };
        if v.searching {
            c.fill(rect(end + 0.5, field.y + 11.0, 1.4, field.h - 22.0), 0.0, ink);
        }
    });
    p.hit(Act::Search, field, Role::Field, "Search switches", false);

    let tray = rect(LEFT, 105.75, RIGHT - LEFT, 455.25);
    p.c.fill(tray.moved(0.0, 8.0), 20.0, v.theme.pane.shift(-0.14));
    p.c.fill(tray, 20.0, v.theme.pane);
    let well = tray.grow(-9.0);
    p.c.fill(well, 11.0, if v.theme.night { v.theme.tint(0.17, 0.03) } else { v.theme.tint(0.29, 0.045) });
    let (_, tall) = rows(v.packs.len());
    let scroll = v.scroll.min(overflow(v.packs.len()));
    let place = |at: usize| rect(well.x + 6.0 + (at % 8) as f32 * 87.5, well.y + 6.0 + (at / 8) as f32 * (tall + 4.0) - scroll, 83.5, tall);
    let chosen = v.packs.iter().position(|pack| pack.id == v.pack.id);
    let mut shown = 0;
    let seen: Vec<bool> = v.packs.iter().map(|pack| v.shows(pack)).collect();
    p.c.inside(well.grow(-2.0), |c| {
        for at in (0..v.packs.len()).filter(|at| Some(*at) != chosen).chain(chosen) {
            tile(c, v, at, place(at), seen[at], Some(at) == chosen);
        }
    });
    for (at, pack) in v.packs.iter().enumerate().filter(|(at, _)| seen[*at]) {
        shown += 1;
        let area = place(at).overlap(well);
        if area.h > 0.0 {
            p.hit(Act::Tile(at), area, Role::Choice, pack.title.clone(), Some(at) == chosen);
        }
    }
    if shown == 0 {
        let words = if v.filter == Filter::Favourites && v.favourites.is_empty() { "No favourites yet. Press the heart beside a switch’s name to keep it here." } else { "No switches match. Try a word like deep, bright, or quiet." };
        let wide = width(words, &BODY) + 40.0;
        let (cx, cy) = tray.middle();
        let note = rect(cx - wide / 2.0, cy - 25.0, wide, 50.0);
        p.c.fill(note, 13.0, card);
        p.c.label(note, words, &BODY, ink, 0.5);
    }
    deck(p);
}

fn tile(c: &mut Canvas, v: &View, at: usize, area: Rect, shown: bool, chosen: bool) {
    if !c.sees(area.grow(4.0)) {
        return;
    }
    let (pack, act) = (v.packs[at], Act::Tile(at));
    let color = hex(pack.color);
    if !shown {
        // The socket under the cap, with the switch's stem.
        let (cx, cy) = area.middle();
        c.fill(rect(cx - 18.0, cy - 18.0, 36.0, 36.0), 7.0, WHITE.fade(0.09));
        c.outline(rect(cx - 18.0, cy - 18.0, 36.0, 36.0), 7.0, 1.5, WHITE.fade(0.1));
        c.fill(rect(cx - 8.0, cy - 2.4, 16.0, 4.8), 0.0, color);
        c.fill(rect(cx - 2.4, cy - 8.0, 4.8, 16.0), 0.0, color);
        return;
    }
    if chosen || v.focus == Some(act) {
        c.fill(area.grow(3.0), 14.0, if chosen { WHITE } else { v.theme.pane });
    }
    let down = v.pressed == Some(act) || chosen && v.down;
    let face = c.cap(area, if down { &TILE_DOWN } else { &TILE }, if v.hover == Some(act) { color.brighter(1.07) } else { color }, 0.0);
    let long = pack.label.split(' ').map(|word| word.chars().count()).max().unwrap_or(1) as f32;
    let look = tight(((area.w - 11.0) / (long * 0.56)).min(13.5), 780.0, -0.02);
    let lines = balance(&pack.label, &look, face.w);
    let line = look.size * 1.08;
    let start = face.y + (face.h - line * lines.len() as f32) / 2.0;
    let ink = color.text_on();
    for (at, text) in lines.iter().enumerate() {
        c.label(rect(face.x, start + at as f32 * line, face.w, line), text, &look, ink, 0.5);
    }
    if v.kept(pack) {
        c.fill(rect(area.right() - 16.0, area.y + 6.0, 6.0, 6.0), 3.0, ink);
    }
}

/* Volume, tone, and the rest */

fn deck(p: &mut Pen) {
    let v = p.v;
    let (ink, soft) = (v.theme.ink, v.theme.soft);
    let deck = rect(LEFT, 584.0, RIGHT - LEFT, BOTTOM - 584.0);
    p.c.fill(deck, 18.0, v.theme.card);
    p.c.outline(deck.grow(1.0), 19.0, 1.0, v.theme.edge);
    let dial = rect(344.0, 593.0, 82.0, 82.0);
    knob(p, dial, 0.13, true);
    let level = if v.settings.muted { "Muted".to_string() } else { v.volume().to_string() };
    let look = if v.settings.muted { tight(20.0, 850.0, -0.03) } else { steady(23.0, 850.0, -0.03) };
    p.c.text(440.0, top(613.3, 26.45, &look), &level, &look, ink);
    let small = style(13.0, 650.0);
    p.c.text(440.0, top(639.75, 14.95, &small), "Volume", &small, soft);
    p.c.text(525.0, top(603.4, 18.85, &small), "Tone", &small, soft);
    let tone = v.settings.tone;
    p.tabs(522.0, 626.3, 38.3, &[(Act::Tone(-1), "Warm", tone < -0.5), (Act::Tone(0), "Original", tone.abs() <= 0.5), (Act::Tone(1), "Bright", tone > 0.5)], false);
    let look = style(14.0, 650.0);
    let x = 984.0 - width("Left and right in stereo", &look);
    for (at, act, name, on) in [(1, Act::Release, "Sound on release", v.settings.release), (2, Act::Stereo, "Left and right in stereo", v.settings.stereo)] {
        let area = rect(x, 607.5 + (at - 1) as f32 * 30.0, 1038.0 - x, 23.0);
        p.c.label(area, name, &look, ink, 0.0);
        p.slide(998.0, area.y, at);
        p.ring(act, area, 9.0, ink);
        p.hit(act, area, Role::Switch, name, on);
    }
}

fn knob(p: &mut Pen, area: Rect, rim: f32, lamps: bool) {
    let v = p.v;
    p.hit(Act::Volume, area, Role::Slider, "Volume", !v.settings.muted);
    if !p.c.sees(area.grow(9.0)) {
        return;
    }
    let t = &v.theme;
    let (off, level) = (v.settings.muted, v.volume() / 100.0);
    let (cx, cy) = area.middle();
    let half = area.w / 2.0;
    let scale = p.c.scale;
    let lit = if lamps { t.lit } else { t.accent };
    if lamps {
        let rest = t.ink.fade(0.2);
        p.c.shade(area, |x, y| {
            let (dx, dy) = (x - cx, y - cy);
            let far = dx.hypot(dy);
            let ring = ((far - half * 0.875) * scale + 0.5).clamp(0.0, 1.0) * ((half - far) * scale + 0.5).clamp(0.0, 1.0);
            let turn = (dx.atan2(-dy).to_degrees() - 223.6).rem_euclid(360.0);
            if ring == 0.0 || turn >= 275.0 {
                return rest.fade(0.0);
            }
            // Each lamp is 2.8 degrees wide, and they are 9 degrees apart.
            let away = (turn.rem_euclid(9.0) - 1.4).abs().min(9.0 - turn.rem_euclid(9.0) + 1.4) - 1.4;
            let cover = (0.5 - away.to_radians() * far * scale).clamp(0.0, 1.0);
            if off { rest.fade(0.0) } else if turn < level * 270.0 + 2.4 { lit.fade(cover * ring) } else { rest.fade(cover * ring) }
        });
    }
    let outer = area.grow(-area.w * rim);
    let radius = outer.w / 2.0;
    if lamps {
        p.c.shadow(outer.moved(0.0, 8.0).grow(1.0), radius, 9.0, BLACK.fade(0.4));
        p.c.fill(outer.moved(0.0, 4.0), radius, hex(0x4b5059));
    } else {
        p.c.fill(outer.moved(0.0, 2.5), radius, hex(0x3b4048));
    }
    let turned = level * 270.0 - 135.0;
    let metal = [(0.0, 0x5d636c), (2.0, 0x5d636c), (3.0, 0xc9ced6), (5.0, 0x8b919b), (6.0, 0x5d636c)].map(|(at, color)| (at, hex(color)));
    let face = outer.grow(-area.w * 0.06);
    let sheen = [(0.0, 0xeef1f5), (38.0, 0xa9afb9), (74.0, 0xdfe3e9), (118.0, 0x8f96a1), (164.0, 0xe9ecf1), (188.0, 0xfbfcfd), (232.0, 0xa4abb5), (272.0, 0xdde1e7), (316.0, 0x9299a4), (360.0, 0xeef1f5)].map(|(at, color)| (at, hex(color)));
    let inner = face.w / 2.0;
    p.c.shade(outer, |x, y| {
        let (dx, dy) = (x - cx, y - cy);
        let far = dx.hypot(dy);
        let cover = ((radius - far) * scale + 0.5).clamp(0.0, 1.0);
        if cover == 0.0 {
            return BLACK.fade(0.0);
        }
        let angle = dx.atan2(-dy).to_degrees();
        let grip = blend(&metal, (angle - turned).rem_euclid(6.0));
        let on_face = ((inner - far) * scale + 0.5).clamp(0.0, 1.0);
        let edge = ((inner + 1.0 - far) * scale + 0.5).clamp(0.0, 1.0);
        let mut color = grip.mix(BLACK, 0.3 * edge);
        if on_face > 0.0 {
            let mut metal = blend(&sheen, (angle - 20.0).rem_euclid(360.0));
            let ring = (1.0 - ((far / inner - 0.905) / 0.035).abs()).clamp(0.0, 1.0);
            metal = metal.mix(WHITE, 0.75 * ring);
            // Light from above catches the upper edge, and the lower edge falls away.
            let low = (dy / inner * ((far / inner - 0.86) / 0.14)).clamp(0.0, 1.0);
            color = color.mix(metal.mix(BLACK, 0.28 * low), on_face);
        }
        color.fade(cover)
    });
    let (sin, cos) = turned.to_radians().sin_cos();
    let at = |far: f32| (cx + sin * far, cy - cos * far);
    let line = if off { hex(0x5a606a) } else { lit };
    let wide = 5.0 * (inner / 25.4).max(0.72);
    p.c.stroke(&[at(inner * 0.74), at(inner * 0.5)].map(|(x, y)| (x, y + 0.7)), wide, WHITE.fade(0.7));
    p.c.stroke(&[at(inner * 0.74), at(inner * 0.5)], wide, line);
    p.ring(Act::Volume, area.grow(-3.0), half, t.ink);
}

fn blend(stops: &[(f32, Color)], at: f32) -> Color {
    let next = stops.iter().position(|stop| stop.0 >= at).unwrap_or(stops.len() - 1).max(1);
    let ((a, from), (b, to)) = (stops[next - 1], stops[next]);
    from.mix(to, ((at - a) / (b - a)).clamp(0.0, 1.0))
}

/* The typing test */

fn typing(p: &mut Pen) {
    let v = p.v;
    let ink = v.theme.ink;
    let big = steady(32.0, 850.0, -0.03);
    let line = top(58.0, 46.4, &big);
    let mut x = LEFT;
    for (number, unit) in [(v.test.pace(), " wpm"), (v.test.accuracy(), "% accurate"), (v.test.left(), " seconds left")] {
        let end = p.c.text(x, line, &number.to_string(), &big, ink);
        x = p.c.text(end, line, unit, &BODY, ink) + 24.0;
    }
    let lengths = [(Act::Length(0), "15 s", v.test.length == 0), (Act::Length(1), "30 s", v.test.length == 1), (Act::Length(2), "60 s", v.test.length == 2)];
    p.tabs(RIGHT, 62.0, 38.3, &lengths, true);
    if let Some((speed, before)) = v.test.result {
        let huge = tight(120.0, 880.0, -0.06);
        let y = 185.0;
        let end = p.c.text(LEFT - 4.0, y + 88.0, &speed.to_string(), &huge, ink);
        p.c.text(end + 8.0, y + 88.0, "wpm", &style(26.0, 800.0), ink);
        let rest = match (speed > before, before) {
            (true, 0) => "That’s the one to beat.".to_string(),
            (true, _) => format!("Your best was {before}."),
            _ => format!("Your best is {before}."),
        };
        let verdict = format!("{}% accurate over {} seconds. {rest}", v.test.accuracy(), LENGTHS[v.test.length]);
        p.c.text(LEFT, y + 128.0, &verdict, &BODY, ink);
        let again = rect(LEFT, y + 151.0, width("Go again", &style(15.0, 780.0)) + 48.0, 49.75);
        p.button(again, Act::Again, "Go again");
        p.ring(Act::Again, again, 13.0, ink);
    } else {
        words(p);
    }
    board(p);
}

fn words(p: &mut Pen) {
    let v = p.v;
    if !p.c.sees(TEXT) {
        return;
    }
    let look = tight(27.0, 600.0, -0.01);
    let ink = v.theme.ink;
    let (waiting, missed) = (ink.mix(v.theme.page, 0.42), if v.theme.night { hex(0xff9a86) } else { hex(0xd3321d) });
    let (l, c, _) = v.theme.switch.oklch();
    let caret = v.theme.tint(l.min(0.7), c);
    let text: String = v.test.words.iter().collect();
    let lines = wrap(&text, &look, RIGHT - LEFT);
    let mut y = 266.4 - lines.len() as f32 * 41.85 / 2.0;
    let mut at = 0;
    for line in lines {
        let write = top(y, 41.85, &look);
        let mut x = LEFT;
        // Runs of letters that look the same are written together, so that they keep their spacing.
        let letters: Vec<char> = line.chars().collect();
        let state = |at: usize| match v.test.typed.get(at) {
            None => 0,
            Some(typed) if *typed == v.test.words[at] => 1,
            Some(_) => 2,
        };
        let mut start = 0;
        while start < letters.len() {
            let kind = state(at + start);
            let end = (start..letters.len()).find(|next| state(at + next) != kind || *next > start && at + next == v.test.typed.len()).unwrap_or(letters.len());
            if at + start == v.test.typed.len() {
                p.c.fill(rect(x - 3.0, y + 3.0, 3.0, 35.0), 1.0, caret);
            }
            let run: String = letters[start..end].iter().collect();
            let after = p.c.text(x, write, &run, &look, [waiting, ink, missed][kind]);
            if kind == 2 {
                p.c.fill(rect(x, write + 6.0, after - x, 3.0), 0.0, missed);
            }
            x = after;
            start = end;
        }
        at += letters.len() + 1;
        // The caret can stand on the space at the end of a line.
        if at - 1 == v.test.typed.len() {
            p.c.fill(rect(x + 1.0, y + 3.0, 3.0, 35.0), 1.0, caret);
        }
        y += 41.85;
    }
}

fn board(p: &mut Pen) {
    let (v, t) = (p.v, &p.v.theme);
    let (shell, side) = if t.night { (t.tint(0.42, 0.06), t.tint(0.33, 0.06)) } else { (t.tint(0.975, 0.02), t.tint(0.82, 0.06)) };
    if p.c.sees(BOARD.grow(26.0)) {
        if !t.night {
            p.c.shadow(BOARD.moved(0.0, 23.0).grow(-10.0), U * 0.42, 26.0, BLACK.fade(0.4));
        }
        p.c.fill(BOARD.moved(0.0, U * 0.2), U * 0.42, side);
        p.c.fill(BOARD, U * 0.42, shell);
        p.c.fill(BOARD.grow(-U * 0.25), U * 0.17, t.tint(0.29, 0.045));
    }
    let build = Cap { radius: (U * 0.125, U * 0.11), inset: (U * 0.03, U * 0.095, U * 0.17), skirt: (0.05, 0.17), from: 0.6, side: (0.09, U * 0.14), shine: 0.3, rim: 0.7, shadow: 0.35 };
    let sunk = Cap { inset: (U * 0.1, U * 0.095, U * 0.05), shadow: 0.0, ..build };
    let plain = (t.tint(0.97, 0.018), t.tint(0.33, 0.05));
    let origin = (BOARD.x + U * 0.335, BOARD.y + U * 0.335);
    for (row, keys) in KEYS.iter().enumerate() {
        let mut x = origin.0;
        for (id, legends, wide, kind) in *keys {
            let area = rect(x + U * 0.028, origin.1 + row as f32 * U * 1.026 + U * 0.028, wide * U - U * 0.056, U * 0.97);
            x += wide * U;
            if *kind == Knob {
                let size = U * 0.93;
                knob(p, rect(area.x + (area.w - size) / 2.0, area.y - 1.0, size, size), 0.03, false);
                continue;
            }
            let (color, ink) = match kind { Mod => (t.switch, t.on_switch), Accent => (t.accent, t.on_accent), _ => plain };
            if p.c.sees(area.grow(4.0)) {
                let down = v.held.contains(id);
                let face = p.c.cap(area, if down { &sunk } else { &build }, if down { color.brighter(0.92) } else { color }, 0.0);
                legend(p.c, face, legends, *kind, ink);
            }
            let name = match *legends { "" => "space", "↑" => "up", "↓" => "down", "←" => "left", "→" => "right", other => other.rsplit(' ').next().unwrap_or(other) };
            p.hit(Act::Key(*id), area, Role::Button, name, false);
        }
    }
}

fn legend(c: &mut Canvas, face: Rect, legends: &str, kind: Kind, ink: Color) {
    let area = rect(face.x + U * 0.11, face.y + U * 0.08, face.w - U * 0.22, face.h - U * 0.16);
    let point = match legends { "↑" => Some((0.0, -1.0)), "↓" => Some((0.0, 1.0)), "←" => Some((-1.0, 0.0)), "→" => Some((1.0, 0.0)), _ => None };
    if let Some((dx, dy)) = point {
        let (cx, cy, size) = (area.x + 4.0, area.bottom() - 5.0, 3.4);
        let tip = (cx + dx * size, cy + dy * size);
        c.stroke(&[(cx - dx * size, cy - dy * size), tip], 1.2, ink);
        c.stroke(&[(tip.0 - (dx + dy) * 2.5, tip.1 - (dy + dx) * 2.5), tip, (tip.0 - (dx - dy) * 2.5, tip.1 - (dy - dx) * 2.5)], 1.2, ink);
        return;
    }
    if let Some((upper, lower)) = legends.split_once(' ') {
        let look = style(U * if kind == Plain { 0.27 } else { 0.235 } * 0.84, 700.0);
        c.text(area.x, top(area.y, look.size, &look), upper, &look, ink);
        c.text(area.x, top(area.bottom() - look.size, look.size, &look), lower, &look, ink);
    } else {
        let look = style(U * if kind == Plain { 0.27 } else { 0.235 }, 700.0);
        let y = if kind == Plain { area.y } else { area.bottom() - look.size };
        c.text(area.x, top(y, look.size, &look), legends, &look, ink);
    }
}

/* Settings */

fn settings(p: &mut Pen) {
    let v = p.v;
    let (ink, soft, card, edge) = (v.theme.ink, v.theme.soft, v.theme.card, v.theme.edge);
    let mut y = 56.0;
    type Line = (&'static str, &'static str, Option<Act>);
    let sections: [(&str, [Line; 2]); 2] = [
        ("On this PC", [("Start with Windows", "Starts quietly in the tray, without this window.", Some(Act::Login)), ("Closing the window", "HeyKeys keeps playing from the tray. To quit it, right-click its icon there.", None)]),
        ("Switches", [("Add a recording", "Open a .heykeys file to add a real keyboard to the tester.", Some(Act::Import)), ("What you type stays yours", "Keys are turned into sound and forgotten. Nothing is stored or sent.", None)]),
    ];
    for (heading, lines) in sections {
        let look = tight(19.0, 820.0, -0.02);
        p.c.text(LEFT, top(y, 27.55, &look), heading, &look, ink);
        y += 36.55;
        let rows = rect(LEFT, y, RIGHT - LEFT - 2.0, 2.0 * 62.6 + 1.0);
        p.c.fill(rows, 16.0, card);
        p.c.outline(rows.grow(1.0), 17.0, 1.0, edge);
        for (at, (name, note, act)) in lines.into_iter().enumerate() {
            let row = rect(rows.x, y + at as f32 * 63.6, rows.w, 62.6);
            if at > 0 {
                p.c.fill(rect(row.x, row.y - 1.0, row.w, 1.0), 0.0, edge);
            }
            let (strong, small) = (style(15.0, 680.0), style(13.0, 500.0));
            p.c.text(row.x + 18.0, top(row.y + 11.0, 21.75, &strong), name, &strong, ink);
            p.c.text(row.x + 18.0, top(row.y + 32.75, 18.85, &small), note, &small, soft);
            match act {
                Some(Act::Login) => {
                    let area = rect(row.right() - 58.0, row.y + 19.8, 40.0, 23.0);
                    p.slide(area.x, area.y, 3);
                    p.ring(Act::Login, area, 11.0, ink);
                    p.hit(Act::Login, area, Role::Switch, name, v.login);
                }
                Some(act) => { p.plain(row.right() - 18.0, row.y + 14.15, act, "Choose a file"); }
                None => {}
            }
        }
        y += rows.h + 20.0;
    }
}

/* Sheets */

fn sheet(p: &mut Pen, sheet: &Sheet) {
    p.hits.clear();
    p.c.fill(whole(), 0.0, hex(0x0f0c14).fade(0.5));
    // Once to find out how tall it is and where its buttons are, and once to draw it.
    let nowhere = &mut Canvas::new(p.c.scale, [0; 4]);
    let mut plan = Pen { v: p.v, c: nowhere, hits: Vec::new() };
    let tall = plan.sheet(sheet, 0.0);
    let hits = plan.hits;
    let shown = tall.min(SIZE.1 * 0.88);
    let card = rect((SIZE.0 - 500.0) / 2.0, ((SIZE.1 - shown) / 2.0).round(), 500.0, shown);
    p.c.shadow(card.moved(0.0, 30.0), 20.0, 60.0, BLACK.fade(0.45));
    p.c.fill(card, 20.0, if matches!(sheet, Sheet::Welcome) { p.v.theme.pane } else { p.v.theme.card });
    p.hits.push(Hit { act: Act::Card, area: card, role: Role::Text, name: title(p.v, sheet).into(), on: false });
    p.v.sheet_room.set(tall - shown);
    let scroll = p.v.sheet_scroll.clamp(0.0, tall - shown);
    p.hits.extend(hits.into_iter().map(|hit| Hit { area: hit.area.moved(0.0, card.y - scroll).overlap(card), ..hit }).filter(|hit| hit.area.h > 0.0));
    let v = p.v;
    p.c.inside(card, |c| { Pen { v, c, hits: Vec::new() }.sheet(sheet, card.y - scroll); });
}

fn title(v: &View, sheet: &Sheet) -> String {
    match sheet {
        Sheet::About { .. } => v.pack.title.to_string(),
        Sheet::Problem(_) => "That didn’t work".to_string(),
        Sheet::Welcome => "hey, welcome to HeyKeys".to_string(),
    }
}

impl Pen<'_> {
    fn paragraph(&mut self, y: &mut f32, text: &str, look: &Style, color: Color, line: f32) {
        for text in wrap(text, look, 444.0) {
            self.c.text(318.0, top(*y, line, look), text, look, color);
            *y += line;
        }
    }

    /// The first thing anyone sees: the switch's colour, HeyKeys' own keycap, and a space bar to press.
    fn welcome(&mut self, from: f32) -> f32 {
        let (v, t) = (self.v, &self.v.theme);
        let on = t.on_switch;
        // The logo is the first word of the title.
        let baseline = logo(self.c, rect(318.0, from + 30.0, 92.0, 64.0), t.accent, t.on_accent, 0.0);
        self.c.text(422.0, baseline, "welcome to HeyKeys", &tight(36.0, 880.0, -0.04), on);
        let mut y = from + 112.0;
        self.paragraph(&mut y, "Your keyboard now sounds like a mechanical one, in every app. Go on, press a few keys.", &style(16.0, 500.0), on, 23.0);
        y += 8.0;
        let (cap, leg) = (t.tint(0.97, 0.018), t.tint(0.33, 0.07));
        for (at, (name, text)) in [
            ("Pick your switch", "Every key on the board is one. Click it to hear it."),
            ("Close the window, keep the sound", "HeyKeys stays by the clock. Right-click it to quit."),
            ("What you type stays yours", "Keys become sound and are forgotten."),
        ].into_iter().enumerate() {
            y += 12.0;
            let face = self.c.cap(rect(318.0, y, 44.0, 44.0), &TILE, cap, 0.0);
            let (cx, cy) = face.middle();
            match at {
                0 => self.c.label(face, "A", &style(17.0, 780.0), leg, 0.5),
                1 => {
                    self.c.stroke(&[(cx - 5.0, cy - 5.0), (cx + 5.0, cy + 5.0)], 2.0, leg);
                    self.c.stroke(&[(cx + 5.0, cy - 5.0), (cx - 5.0, cy + 5.0)], 2.0, leg);
                }
                _ => {
                    let mut shackle = vec![(cx - 4.0, cy + 1.0)];
                    arc(&mut shackle, (cx, cy - 3.5), 4.0, 180.0, 360.0, 10);
                    shackle.push((cx + 4.0, cy + 1.0));
                    self.c.stroke(&shackle, 2.0, leg);
                    self.c.fill(rect(cx - 6.5, cy - 1.0, 13.0, 9.5), 2.5, leg);
                }
            }
            let (strong, small) = (style(16.0, 780.0), style(14.0, 500.0));
            self.c.text(376.0, top(y + 1.0, 21.0, &strong), name, &strong, on);
            self.c.text(376.0, top(y + 22.0, 20.0, &small), text, &small, on);
            y += 44.0;
        }
        y += 24.0;
        let area = rect(318.0, y, 444.0, 62.0);
        let sink = if v.pressed == Some(Act::Done) { 6.0 } else { 0.0 };
        let face = self.c.cap(area, &BUTTON, if self.hot(Act::Done) { t.accent.brighter(1.05) } else { t.accent }, sink);
        self.c.label(face, "Let’s type", &tight(19.0, 820.0, -0.01), t.on_accent, 0.5);
        self.ring(Act::Done, area, 13.0, on);
        self.hit(Act::Done, area, Role::Button, "Let’s type", false);
        y + 62.0 + 28.0 - from
    }

    /// Draws a sheet that starts at `from`, and returns how tall it is.
    fn sheet(&mut self, sheet: &Sheet, from: f32) -> f32 {
        if matches!(sheet, Sheet::Welcome) {
            return self.welcome(from);
        }
        let (v, ink, soft) = (self.v, self.v.theme.ink, self.v.theme.soft);
        let pack = v.pack;
        let mut y = from + 26.0;
        self.paragraph(&mut y, &title(v, sheet), &tight(30.0, 880.0, -0.035), ink, 31.5);
        y += 9.0;
        match sheet {
            Sheet::Problem(text) => self.paragraph(&mut y, text, &BODY, ink, 15.0 * LINE),
            Sheet::Welcome => {} // It has a look of its own.
            Sheet::About { notice } => {
                let made = format!("{} HeyKeys works this sound out from a model of the build. There’s no recording behind it.", pack.blurb);
                self.paragraph(&mut y, if pack.modelled() { &made } else if pack.edits.is_empty() { &pack.blurb } else { &pack.edits }, &BODY, ink, 15.0 * LINE);
                y += 18.0;
                let author = if pack.modelled() { "" } else { &pack.author };
                let facts = [("Mechanism", &*pack.mechanism), ("Keycaps", &pack.keycaps), ("Mount", &pack.mount), ("Plate", &pack.plate), ("Case", &pack.case), ("Mods", &pack.mods), ("Recorded by", author), ("License", &pack.license)];
                let facts: Vec<_> = facts.into_iter().filter(|fact| known(fact.1)).collect();
                let (small, strong) = (style(13.0, 500.0), style(15.0, 750.0));
                for pair in facts.chunks(2) {
                    let mut tall = 0f32;
                    for (at, (name, value)) in pair.iter().enumerate() {
                        let x = 318.0 + at as f32 * 232.0;
                        self.c.text(x, top(y, 18.85, &small), name, &small, soft);
                        let lines = wrap(value, &strong, 212.0);
                        for (at, line) in lines.iter().enumerate() {
                            self.c.text(x, top(y + 18.85 + at as f32 * 21.75, 21.75, &strong), line, &strong, ink);
                        }
                        tall = tall.max(18.85 + lines.len() as f32 * 21.75);
                    }
                    y += tall + 12.0;
                }
                y -= 12.0;
                if !pack.modelled() {
                    for (at, link) in links(pack).enumerate() {
                        y += 9.0;
                        let x = self.c.text(318.0, top(y, 21.75, &BODY), "Source: ", &BODY, ink);
                        let path = link.trim_start_matches("https://").split('/').skip(1).take(2).collect::<Vec<_>>().join("/");
                        let name = if path.is_empty() { link.trim_start_matches("https://").to_string() } else { path };
                        let write = top(y, 21.75, &BODY);
                        let end = self.c.text(x, write, &name, &BODY, ink);
                        self.c.fill(rect(x, write + 2.5, end - x, 1.0), 0.0, ink);
                        self.ring(Act::Link(at), rect(x, y, end - x, 21.75), 4.0, ink);
                        self.hit(Act::Link(at), rect(x, y, end - x, 21.75), Role::Button, name, false);
                        y += 21.75;
                    }
                    if !pack.notice.is_empty() {
                        y += 14.0;
                        let middle = y + 11.0;
                        let tip = if *notice { [(319.0, middle - 2.0), (322.5, middle + 2.0), (326.0, middle - 2.0)] } else { [(320.5, middle - 3.5), (324.5, middle), (320.5, middle + 3.5)] };
                        self.c.stroke(&tip, 1.6, ink);
                        let end = self.c.text(332.0, top(y, 21.75, &BODY), "License text", &BODY, ink);
                        self.ring(Act::Notice, rect(318.0, y, end - 318.0, 21.75), 4.0, ink);
                        self.hit(Act::Notice, rect(318.0, y, end - 318.0, 21.75), Role::Switch, "License text", *notice);
                        y += 21.75;
                        if *notice {
                            y += 8.0;
                            self.paragraph(&mut y, &pack.notice, &style(13.0, 500.0), soft, 19.5);
                        }
                    }
                }
            }
        }
        y += 22.0;
        self.plain(762.0, y, Act::Done, "Done");
        y + 34.3 + 26.0 - from
    }
}

/// Draws the parts of the window that `c` sees. Whatever is in the others stays where `before` says it is.
pub fn window(v: &View, c: &mut Canvas, before: Vec<Hit>) -> Vec<Hit> {
    let mut p = Pen { v, c, hits: Vec::with_capacity(96) };
    p.c.fill(rect(PANE, 0.0, SIZE.0 - PANE, SIZE.1), 0.0, v.theme.page);
    let page = match v.page {
        Page::Switches => switches,
        Page::Typing => typing,
        Page::Settings => settings,
    };
    type Section = (Rect, fn(&mut Pen));
    let sections: [Section; 3] = [(rect(0.0, 0.0, PANE, SIZE.1), aside), (rect(PANE, 0.0, SIZE.0 - PANE, 44.0), bar), (rect(PANE, 44.0, SIZE.0 - PANE, SIZE.1 - 44.0), page)];
    let covered = v.sheet.is_some() || before.iter().any(|hit| hit.act == Act::Card);
    let mut before = before.into_iter().peekable();
    for (area, section) in sections {
        // Everything in a section comes after the sections before it.
        let theirs = std::iter::from_fn(|| before.next_if(|hit| { let (x, y) = hit.area.middle(); area.holds(x, y) }));
        if covered || p.c.sees(area) {
            theirs.for_each(drop);
            section(&mut p);
        } else {
            p.hits.extend(theirs);
        }
    }
    if let Some(open) = &v.sheet {
        sheet(&mut p, open);
    }
    p.hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{Press, View};
    use crate::mixer::Settings;

    fn view(night: bool, name: &str) -> View {
        let packs: Vec<_> = crate::assets::PACKS.iter().collect();
        let pack = packs.iter().find(|pack| pack.id.ends_with(name)).unwrap();
        let mut view = View::new(packs.clone(), pack, Settings { volume: 0.8, tone: 0.0, release: true, stereo: false, muted: false }, night);
        view.arrive();
        view
    }

    fn picture(view: &mut View, scale: f32, area: Rect) -> Canvas {
        let mut canvas = Canvas::new(scale, Canvas::cells(scale, area));
        view.draw(&mut canvas);
        // Whatever part was drawn, everything is still known to be where a full drawing puts it.
        let whole = window(view, &mut Canvas::new(scale, Canvas::cells(scale, whole())), Vec::new());
        assert_eq!(view.hits.iter().map(|hit| (hit.act, hit.area)).collect::<Vec<_>>(), whole.iter().map(|hit| (hit.act, hit.area)).collect::<Vec<_>>());
        canvas
    }

    #[test]
    fn a_part_looks_the_same_as_in_the_whole() {
        let mut view = view(true, "inkwell");
        for page in [Page::Switches, Page::Typing, Page::Settings] {
            view.act(Act::Page(page));
            let whole = picture(&mut view, 1.5, super::whole());
            for area in [rect(300.0, 40.0, 333.0, 250.0), rect(611.0, 433.0, 57.0, 91.0), rect(20.0, 560.0, 700.0, 120.0)] {
                let part = picture(&mut view, 1.5, area);
                for y in 0..part.height {
                    for x in 0..part.width {
                        let at = (y + part.top) * whole.width + x + part.left;
                        assert_eq!(part.pixels[(y * part.width + x) as usize], whole.pixels[at as usize], "{page:?} differs at {x}, {y} of {area:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_pixel_is_painted_and_everything_is_inside() {
        for pack in crate::assets::PACKS.iter().step_by(5) {
            let mut view = view(false, &pack.id);
            view.act(Act::About);
            for sheet in [true, false] {
                if !sheet {
                    view.act(Act::Done);
                }
                let picture = picture(&mut view, 1.0, whole());
                assert!(picture.pixels.iter().all(|pixel| pixel >> 24 == 255));
                for hit in &view.hits {
                    let inside = hit.area.x >= 0.0 && hit.area.y >= 0.0 && hit.area.right() <= SIZE.0 + 0.01 && hit.area.bottom() <= SIZE.1 + 0.01;
                    assert!(inside && !hit.name.is_empty(), "{:?} is at {:?} and called {}", hit.act, hit.area, hit.name);
                }
            }
        }
    }

    #[test]
    fn the_welcome_key_goes_down_and_comes_up() {
        let mut v = view(true, "butterscotch");
        v.welcome();
        // The Enter that started HeyKeys from a terminal comes up here, and typing goes on in other apps.
        v.heard(13, true);
        v.heard(32, false);
        v.heard(32, true);
        assert!(v.sheet.is_some());
        assert!(v.press(Press::Go));
        assert!(v.pressed == Some(Act::Done) && v.sheet.is_some());
        v.heard(13, true);
        assert!(v.pressed.is_none() && v.sheet.is_none());

        v.welcome();
        picture(&mut v, 1.5, whole());
        v.press_down(540.0, 514.0);
        assert!(v.pressed == Some(Act::Done));
        // Repainting a part that the card is not in has to leave its key where it is.
        picture(&mut v, 1.5, rect(900.0, 120.0, 60.0, 40.0));
        v.let_go(540.0, 514.0);
        assert!(v.sheet.is_none());
    }

    /// Writes pictures of the window: HEYKEYS_PICTURES=folder cargo test pictures
    #[test]
    fn pictures() {
        let Some(folder) = std::env::var_os("HEYKEYS_PICTURES").map(std::path::PathBuf::from) else { return };
        let save = |name: &str, canvas: &Canvas| {
            let size = (canvas.pixels.len() * 4) as u32;
            let mut file = Vec::from(b"BM".as_slice());
            for number in [size + 54, 0, 54, 40, canvas.width as u32, (-canvas.height) as u32, 1 | 32 << 16, 0, size, 0, 0, 0, 0] {
                file.extend(number.to_le_bytes());
            }
            file.extend(canvas.pixels.iter().flat_map(|pixel| pixel.to_le_bytes()));
            std::fs::write(folder.join(name).with_extension("bmp"), file).unwrap();
        };
        let mut night = view(true, "butterscotch");
        save("night", &picture(&mut night, 1.5, whole()));
        night.act(Act::Page(Page::Typing));
        night.character('x');
        night.held = vec![65, 13];
        save("typing", &picture(&mut night, 1.5, whole()));
        let mut day = view(false, "inkwell");
        day.favourites.push("modelled-lagoon".into());
        save("day", &picture(&mut day, 1.5, whole()));
        day.act(Act::Filter(Filter::Clicky));
        save("filter", &picture(&mut day, 1.0, whole()));
        day.act(Act::Page(Page::Settings));
        save("settings", &picture(&mut day, 1.5, whole()));
        let mut new = view(true, "butterscotch");
        new.welcome();
        save("welcome", &picture(&mut new, 1.5, whole()));
        new.press(Press::Go);
        save("welcome-pressed", &picture(&mut new, 1.5, whole()));
        let mut about = view(false, "mx-blue-abs");
        about.act(Act::About);
        about.act(Act::Notice);
        save("about", &picture(&mut about, 1.5, whole()));
        let mut icons = Canvas::new(1.0, [0, 0, 400, 80]);
        icons.fill(rect(0.0, 0.0, 400.0, 80.0), 0.0, hex(0x202020));
        let mut x = 4.0;
        for size in [16.0, 20.0, 24.0, 32.0, 48.0, 64.0] {
            logo(&mut icons, rect(x, 4.0, size, size), hex(0xffb62e), hex(0x1d1a16), 0.0);
            logo(&mut icons, rect(x + 200.0, 4.0, size, size), hex(0x6654ee), WHITE, 0.0);
            x += size + 4.0;
        }
        save("icons", &icons);
        let time = std::time::Instant::now();
        for _ in 0..20 {
            night.draw(&mut Canvas::new(1.5, Canvas::cells(1.5, whole())));
        }
        eprintln!("a whole window takes {:?}", time.elapsed() / 20);
        let time = std::time::Instant::now();
        for _ in 0..200 {
            for area in moving(&night) {
                night.draw(&mut Canvas::new(1.5, Canvas::cells(1.5, area)));
            }
        }
        eprintln!("a frame of a key press takes {:?}", time.elapsed() / 200);
    }
}

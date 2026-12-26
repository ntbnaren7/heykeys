//! What the Mac's notch shows: a player, a keyboard, or a tester that grows out of it. Nothing here depends on the system.
//!
//! The middle of the notch is x 0, and the top of the screen is y 0. The camera's own hole is never drawn on.

use super::draw::{Board, DOME, DOT, Pen, Role, TILE, TILE_DOWN, arc, arrow, board, tile, top};
use super::font::{style, tight, width};
use super::paint::{BLACK, Canvas, Color, Rect, WHITE, distance, hex, rect};
use super::view::{Act, Filter, Page, Theme, View};
use crate::mixer::Settings;
use crate::pack::{Pack, known};
use std::time::{Duration, Instant};

const GROW: f32 = 0.42; // Seconds to change shape.
const LINGER: Duration = Duration::from_millis(1500); // How long it stays grown after the last key.
const EAR: f32 = 9.0; // The rounded corners that join it to the edge of the screen.
const GREY: u32 = 0x8b8792;
const QUIET: f32 = 0.2; // The height of a bar with nothing to show.
const PLAYER: usize = 0;
const KEYBOARD: usize = 1;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Rest,
    Typing,
    Open,
}

/// A shape, and how much of what each state shows can be seen.
#[derive(Clone, Copy, PartialEq)]
struct Pose {
    w: f32,
    h: f32,
    radius: f32,
    open: f32,
    shown: f32,
}

impl Pose {
    fn mix(self, to: Pose, part: f32) -> Pose {
        let mix = |a: f32, b: f32| a + (b - a) * part;
        Pose { w: mix(self.w, to.w), h: mix(self.h, to.h), radius: mix(self.radius, to.radius), open: mix(self.open, to.open).clamp(0.0, 1.0), shown: mix(self.shown, to.shown).clamp(0.0, 1.0) }
    }
}

pub struct Notch {
    /// It is a small window of its own, so it works like one.
    pub view: View,
    /// Whether it may move at all. Reduced motion makes it jump from shape to shape.
    pub still: bool,
    /// The size of the camera's hole.
    hole: (f32, f32),
    state: State,
    pose: Pose,
    from: Pose,
    start: Option<Instant>,
    bars: [f32; 5],
    goals: [(f32, Option<Instant>); 5],
    /// When it shrinks again after typing.
    rest: Option<Instant>,
    /// When it opens or closes for the pointer.
    turn: Option<(Instant, bool)>,
    sliding: bool,
    dressed: &'static str,
}

/// The preview's cubic-bezier(.3, 1.35, .45, 1), which goes a little too far and comes back.
fn spring(part: f32) -> f32 {
    let curve = |t: f32, a: f32, b: f32| 3.0 * (1.0 - t).powi(2) * t * a + 3.0 * (1.0 - t) * t * t * b + t.powi(3);
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..12 {
        let middle = (low + high) / 2.0;
        if curve(middle, 0.3, 0.45) < part { low = middle } else { high = middle }
    }
    curve(high, 1.35, 1.0)
}

fn soon(at: Instant) -> Duration {
    at.saturating_duration_since(Instant::now())
}

/// `word` with a capital, whatever letter it starts with.
fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// What a switch feels and sounds like, in as many words as fit.
fn words(pack: &Pack, room: f32) -> String {
    let feel = if known(&pack.feel) { &*pack.feel } else { "" };
    let mut text = String::new();
    for word in std::iter::once(feel).chain(pack.tags.split(' ')).filter(|word| !word.is_empty()) {
        let longer = if text.is_empty() { capital(word) } else { format!("{text}, {}", word.to_lowercase()) };
        if width(&longer, &style(13.0, 500.0)) > room {
            break;
        }
        text = longer;
    }
    text
}

impl Notch {
    pub fn new(mut view: View, look: usize, hole: (f32, f32)) -> Notch {
        // Each look shows what one of the window's pages does, so the page decides which keys and tiles are redrawn.
        view.page = [Page::Settings, Page::Typing, Page::Switches][look.min(2)];
        view.look = look;
        let rest = Pose { w: 0.0, h: 0.0, radius: 0.0, open: 0.0, shown: 0.0 };
        let mut notch = Notch {
            view, still: false, hole, state: State::Rest, pose: rest, from: rest, start: None, bars: [QUIET; 5], goals: [(QUIET, None); 5], rest: None, turn: None, sliding: false, dressed: "",
        };
        notch.pose = notch.goal(State::Rest);
        notch.dress();
        notch.view.arrive();
        notch
    }

    fn dress(&mut self) {
        if self.dressed != &*self.view.pack.id {
            self.dressed = &self.view.pack.id;
            self.view.theme = Theme::notch(self.view.pack.color);
        }
    }

    fn goal(&self, state: State) -> Pose {
        let (w, h) = self.hole;
        let (w, h, radius) = match (self.view.look, state) {
            (PLAYER, State::Rest) => (w + 92.0, h, 11.0),
            (PLAYER, State::Typing) => (w + 108.0, h, 11.0),
            (PLAYER, State::Open) => (w.max(178.0) + 252.0, h + 144.0, 28.0),
            (_, State::Rest) => (w, h, 11.0),
            (KEYBOARD, State::Typing) => (432.0, h + 156.0, 20.0),
            (KEYBOARD, State::Open) => (560.0, h + 244.0, 28.0),
            (_, State::Typing) => (w, h + 56.0, 20.0),
            (_, State::Open) => (660.0, h + 294.0, 28.0),
        };
        Pose { w, h, radius, open: f32::from(u8::from(state == State::Open)), shown: f32::from(u8::from(state != State::Rest)) }
    }

    fn go(&mut self, state: State) {
        if self.state != state {
            self.state = state;
            self.from = self.pose;
            if self.still { self.pose = self.goal(state) } else { self.start = Some(Instant::now()) }
            self.all();
        }
    }

    pub fn open(&self) -> bool {
        self.state == State::Open
    }

    /// Whether it is changing shape.
    pub fn moves(&self) -> bool {
        self.start.is_some()
    }

    /// The room it needs until it comes to rest: half its width, and its height.
    pub fn room(&self) -> (f32, f32) {
        let goal = self.goal(self.state);
        let most = |from: f32, to: f32| if self.moves() { from.max(to) + (to - from).abs() * 0.05 } else { to };
        ((most(self.from.w, goal.w) / 2.0 + EAR).ceil(), most(self.from.h, goal.h).ceil())
    }

    pub fn all(&mut self) {
        let (half, tall) = self.room();
        self.view.dirty = vec![rect(-half, 0.0, half * 2.0, tall)];
    }

    /* What happens to it */

    /// A key was pressed or let go. `away` is whether it was in another app: HeyKeys' own window shows its keys itself.
    pub fn heard(&mut self, id: u16, release: bool, bars: [f32; 5], away: bool) {
        self.view.heard(id, release);
        self.sounds(release, bars);
        if !release && away && self.view.grow {
            self.rest = Some(Instant::now() + LINGER);
            if self.state == State::Rest {
                self.go(State::Typing);
            }
        }
        if self.moves() {
            self.all(); // Two pictures of the key are fading into each other.
        }
    }

    /// Lets the bars jump, each to its own part of the sound.
    pub fn sounds(&mut self, release: bool, bars: [f32; 5]) {
        if self.view.look != PLAYER {
            return;
        }
        self.caps();
        if !release && self.view.grow {
            let now = Instant::now();
            for (at, (goal, peak)) in self.goals.iter_mut().zip(bars).enumerate() {
                *goal = ((peak.sqrt() * 1.5).clamp(QUIET, 1.0), Some(now + Duration::from_millis(110 + 25 * at as u64)));
            }
        }
    }

    /// Has the player's keycaps drawn again.
    fn caps(&mut self) {
        let dot = self.ear(-1.0);
        self.view.dirty.push(dot);
        if self.pose.open > 0.0 {
            self.view.dirty.push(large(self.hole.1).grow(6.0)); // With its shadow.
        }
    }

    pub fn entered(&mut self) {
        self.turn = Some((Instant::now() + Duration::from_millis(90), true));
    }

    pub fn left(&mut self) {
        self.react(View::left);
        if !self.sliding {
            self.turn = Some((Instant::now() + Duration::from_millis(320), false));
        }
    }

    /// Lets the view react to the mouse. Its idea of what to redraw fits the window, so the notch redraws all of itself.
    fn react(&mut self, change: impl FnOnce(&mut View)) {
        change(&mut self.view);
        self.dress();
        if !self.view.dirty.is_empty() {
            self.all();
        }
    }

    /// The view was changed without the mouse.
    #[cfg(target_os = "macos")]
    pub fn changed(&mut self) {
        self.react(|_| {});
    }

    /// Takes on what was changed in the window.
    pub fn follow(&mut self, pack: &'static Pack, settings: Settings) {
        self.react(|view| view.follow(pack, settings));
    }

    /// A recording was added to the library.
    pub fn added(&mut self, pack: &'static Pack) {
        self.view.packs.push(pack);
        self.all();
    }

    pub fn moved(&mut self, x: f32, y: f32) {
        if self.sliding { self.slide(x) } else { self.react(|view| view.moved(x, y)) }
    }

    fn slide(&mut self, x: f32) {
        if let Some(area) = self.view.area(Act::Volume) {
            self.react(|view| view.volume_to(((x - area.x - 9.0) / (area.w - 18.0) * 100.0).clamp(0.0, 100.0)));
            self.all();
        }
    }

    pub fn press_down(&mut self, x: f32, y: f32) {
        if self.view.look == PLAYER && self.view.at(x, y) == Some(Act::Volume) {
            self.sliding = true;
            self.slide(x);
        } else {
            self.react(|view| view.press_down(x, y));
        }
    }

    /// Returns whether this was a click on nothing in particular, which opens HeyKeys' window.
    pub fn let_go(&mut self, x: f32, y: f32) -> bool {
        if std::mem::take(&mut self.sliding) {
            self.react(|view| view.click(70));
            if !self.holds(x, y) {
                self.left();
            }
            return false;
        }
        let plain = self.view.pressed.is_none() && self.view.at(x, y).is_none() && self.holds(x, y);
        self.react(|view| view.let_go(x, y));
        plain
    }

    pub fn holds(&self, x: f32, y: f32) -> bool {
        x.abs() < self.pose.w / 2.0 && y < self.pose.h
    }

    pub fn wheel(&mut self, x: f32, y: f32, by: f32) {
        if self.view.at(x, y) == Some(Act::Volume) {
            self.react(|view| view.wheel(x, y, by));
        } else if self.view.look > KEYBOARD && self.open() {
            let most = (self.shown().len().div_ceil(8) as f32 * 52.0 + 30.0 - 242.0).max(0.0);
            self.view.scroll = (self.view.scroll + by * 54.0).clamp(0.0, most);
            self.all();
        }
    }

    /* Time */

    pub fn tick(&mut self) {
        let now = Instant::now();
        if let Some((_, open)) = self.turn.take_if(|turn| turn.0 <= now) {
            self.go(if open { State::Open } else if self.rest.is_some() { State::Typing } else { State::Rest });
        }
        if self.rest.take_if(|rest| *rest <= now).is_some() && self.state == State::Typing {
            self.go(State::Rest);
        }
        if let Some(start) = self.start {
            let part = (start.elapsed().as_secs_f32() / GROW).min(1.0);
            // The room changes when it comes to rest, so what it needed until now is still what is redrawn.
            self.all();
            self.pose = self.from.mix(self.goal(self.state), if part < 1.0 { spring(part) } else { 1.0 });
            if part >= 1.0 {
                self.start = None;
            }
        }
        let mut jumped = false;
        for (bar, goal) in self.bars.iter_mut().zip(&mut self.goals) {
            if goal.1.take_if(|until| *until <= now).is_some() {
                goal.0 = QUIET;
            }
            if *bar != goal.0 {
                *bar = if (goal.0 - *bar).abs() < 0.03 { goal.0 } else { *bar + (goal.0 - *bar) * 0.5 };
                jumped = true;
            }
        }
        if jumped {
            let ear = self.ear(1.0);
            self.view.dirty.push(ear);
        }
        let down = self.view.down;
        self.view.tick();
        if self.view.down != down && self.view.look == PLAYER {
            self.caps(); // Caps Lock comes up by itself.
        }
        self.dress();
    }

    /// How long until `tick` has something to do.
    pub fn wait(&mut self) -> Option<Duration> {
        if self.start.is_some() {
            return Some(Duration::from_millis(12));
        }
        // Its keycaps are either up or down, with nothing in between to draw.
        self.view.sunk = f32::from(u8::from(self.view.down));
        let bars = self.bars.iter().zip(&self.goals).any(|(bar, goal)| *bar != goal.0).then_some(Duration::from_millis(28));
        let ends = self.goals.iter().filter_map(|goal| goal.1).chain(self.rest).chain(self.turn.map(|turn| turn.0)).map(soon).min();
        [bars, ends, self.view.wait()].into_iter().flatten().min()
    }

    /* Drawing */

    /// The room beside the hole: -1 is left, and 1 is right.
    fn ear(&self, side: f32) -> Rect {
        let wide = 46.0 + 18.0 * self.pose.open;
        let middle = side * (self.pose.w - wide) / 2.0;
        rect(middle - 14.0, 0.0, 28.0, self.hole.1)
    }

    fn shown(&self) -> Vec<usize> {
        (0..self.view.packs.len()).filter(|at| self.view.shows(self.view.packs[*at])).collect()
    }

    pub fn draw(&mut self, c: &mut Canvas) {
        let Pose { w, h, radius, open, shown } = self.pose;
        // The top corners are off the screen.
        let shape = rect(-w / 2.0, -60.0, w, h + 60.0);
        c.fill(shape, radius, BLACK);
        for side in [-1.0, 1.0] {
            let corner = if side < 0.0 { rect(-w / 2.0 - EAR, 0.0, EAR, EAR) } else { rect(w / 2.0, 0.0, EAR, EAR) };
            let (cx, scale) = (side * (w / 2.0 + EAR), c.scale);
            c.shade(corner, |x, y| BLACK.fade((((x - cx).hypot(y - EAR) - EAR) * scale + 0.5).clamp(0.0, 1.0)));
        }
        let mut pen = Pen { v: &self.view, c, hits: Vec::new() };
        let edge = rect(-w / 2.0, 0.0, w, h);
        match self.view.look {
            PLAYER => {
                if open > 0.0 {
                    let mut hits = Vec::new();
                    pen.c.inside(edge, |c| {
                        let mut inner = Pen { v: &self.view, c, hits: Vec::new() };
                        player(&mut inner, self.hole.1);
                        hits = inner.hits;
                    });
                    pen.hits = hits;
                    pen.c.fill(rect(shape.x, self.hole.1, w, h - self.hole.1).overlap(edge), radius.min((h - self.hole.1) / 2.0), BLACK.fade(1.0 - open));
                }
                self.ears(pen.c);
            }
            KEYBOARD if shown > 0.0 => {
                let mut hits = Vec::new();
                pen.c.inside(edge, |c| {
                    let mut inner = Pen { v: &self.view, c, hits: Vec::new() };
                    keyboard(&mut inner, self.hole.1, open);
                    hits = inner.hits;
                });
                pen.hits = hits;
                pen.c.fill(shape, radius, BLACK.fade(1.0 - shown));
            }
            _ if shown > 0.0 => {
                if open < 1.0 {
                    lone(&mut pen, self.hole.1);
                    pen.c.fill(shape, radius, BLACK.fade(1.0 - shown * (1.0 - open)));
                }
                if open > 0.0 {
                    let list = self.shown();
                    let mut hits = Vec::new();
                    pen.c.inside(rect(edge.x, 0.0, w, h - 6.0), |c| {
                        let mut inner = Pen { v: &self.view, c, hits: Vec::new() };
                        tester(&mut inner, self.hole.1, h, &list, open);
                        hits = inner.hits;
                    });
                    pen.hits = hits;
                }
            }
            _ => {}
        }
        // Until it is open, these only say which part to draw again when a key moves.
        let hits = pen.hits;
        (self.view.hits, self.view.asleep) = (hits, !self.open());
    }

    /// The player's tiny keycap on the left, and the bars on the right.
    fn ears(&self, c: &mut Canvas) {
        let (v, t) = (&self.view, &self.view.theme);
        let (cx, cy) = self.ear(-1.0).middle();
        c.cap(rect(cx - 9.0, cy - 9.0 + if v.down { 1.5 } else { 0.0 }, 18.0, if v.down { 16.5 } else { 18.0 }), &DOT, if v.on { t.switch } else { hex(GREY) }, 0.0);
        let (cx, cy) = self.ear(1.0).middle();
        let (l, chroma, _) = t.switch.oklch();
        let color = if v.on { t.tint(l.max(0.72), chroma) } else { hex(GREY) };
        for (at, bar) in self.bars.iter().enumerate() {
            let tall = 16.0 * bar;
            c.stroke(&[(cx + (at as f32 - 2.0) * 5.5, cy - tall / 2.0 + 1.5), (cx + (at as f32 - 2.0) * 5.5, (cy + tall / 2.0 - 1.5).max(cy - tall / 2.0 + 1.5))], 3.0, color);
        }
    }
}

fn power(p: &mut Pen, x: f32, y: f32) {
    let area = rect(x, y, 40.0, 23.0);
    p.slide(x, y, 0);
    p.hit(Act::Power, area, Role::Switch, "Play across macOS", p.v.on);
}

/// The switch's keycap with its first letter.
fn cap(c: &mut Canvas, v: &View, area: Rect, size: f32) {
    let color = hex(v.pack.color);
    let face = c.cap(area, if v.down { &TILE_DOWN } else { &TILE }, color, 0.0);
    let letter: String = v.pack.title.chars().take(1).collect();
    c.label(face, &letter, &style(size, 800.0), color.text_on(), 0.5);
}

fn name(p: &mut Pen, x: f32, y: f32, height: f32, room: f32) -> f32 {
    let look = tight(21.0, 850.0, -0.03);
    let look = tight((21.0 * room / width(&p.v.pack.title, &look)).min(21.0), 850.0, -0.03);
    p.c.text(x, top(y, height, &look), &p.v.pack.title, &look, WHITE)
}

/// Where the player's large keycap is.
fn large(from: f32) -> Rect {
    rect(-193.0, from + 23.5, 62.0, 58.0)
}

fn player(p: &mut Pen, from: f32) {
    let (v, soft) = (p.v, p.v.theme.soft);
    let half = 193.0;
    let y = from + 23.5;
    cap(p.c, v, large(from), 20.0);
    let room = 194.0;
    name(p, -half + 74.0, y + 8.6, 25.2, room);
    let small = style(13.0, 500.0);
    p.c.text(-half + 74.0, top(y + 33.8, 15.6, &small), &words(v.pack, room), &small, soft);
    let (light, leg) = (v.theme.tint(0.97, 0.018), v.theme.tint(0.33, 0.07));
    for (x, by, name) in [(half - 104.0, -1, "Previous switch"), (half - 46.0, 1, "Next switch")] {
        let act = Act::Step(by);
        let area = rect(x, y + 6.0, 46.0, 46.0);
        let face = p.c.cap(area, &DOME, if p.hot(act) { light.brighter(1.05) } else { light }, if v.pressed == Some(act) { 6.0 } else { 0.0 });
        arrow(p.c, face.middle(), by, 2.6, leg);
        p.hit(act, area, Role::Button, name, false);
    }
    let y = y + 68.0;
    speaker(p.c, (-half, y + 2.0), WHITE);
    // The hit is taller than the line, and the knob stays inside it.
    let slider = rect(-half + 24.0, y, 2.0 * half - 24.0 - 58.0 + 9.0, 23.0);
    let line = rect(slider.x + 9.0, y + 8.5, slider.w - 18.0, 6.0);
    let level = if v.settings.muted { 0.0 } else { v.volume() / 100.0 };
    p.c.fill(line, 3.0, hex(0x3b3843));
    p.c.fill(rect(line.x, line.y, line.w * level, line.h), 3.0, v.theme.lit);
    p.c.fill(rect(line.x + line.w * level - 9.0, y + 2.5, 18.0, 18.0), 9.0, WHITE);
    p.hit(Act::Volume, slider, Role::Slider, "Volume", !v.settings.muted);
    power(p, half - 40.0, y);
}

fn speaker(c: &mut Canvas, (x, y): (f32, f32), color: Color) {
    let part = 19.0 / 24.0;
    let at = |(px, py): (f32, f32)| (x + px * part, y + py * part);
    let body = [(4.0, 9.5), (4.0, 14.5), (7.5, 14.5), (12.0, 18.5), (12.0, 5.5), (7.5, 9.5), (4.0, 9.5)].map(at);
    c.stroke(&body, 1.5, color);
    for (cx, radius, turn) in [(12.85, 4.0, 48.6), (12.19, 8.0, 43.4)] {
        let mut wave = Vec::new();
        arc(&mut wave, (cx, 12.0), radius, -turn, turn, 8);
        let wave: Vec<_> = wave.into_iter().map(at).collect();
        c.stroke(&wave, 1.5, color);
    }
}

/// Small while typing, and larger under a line of controls when open.
fn keyboard(p: &mut Pen, from: f32, open: f32) {
    let v = p.v;
    let u = 24.0 + 6.0 * open;
    if open > 0.0 {
        let y = from + 4.0;
        for (x, by, name) in [(-258.0, -1, "Previous switch"), (-214.0, 1, "Next switch")] {
            let act = Act::Step(by);
            let area = rect(x, y + 5.0, 34.0, 34.0);
            p.c.fill(area, 17.0, if p.hot(act) { hex(0x3b3843) } else { v.theme.quiet });
            arrow(p.c, area.middle(), by, 2.6, WHITE);
            p.hit(act, area, Role::Button, name, false);
        }
        let end = name(p, -166.0, y, 44.0, 220.0);
        let small = style(13.0, 500.0);
        p.c.text(end + 9.0, top(y + 2.0, 44.0, &small), &words(v.pack, 208.0 - end - 9.0), &small, v.theme.soft);
        power(p, 218.0, y + 10.5);
        p.c.fill(rect(-262.0, y, 524.0, 44.0), 0.0, BLACK.fade(1.0 - open));
    }
    board(p, Board { x: -16.67 * u / 2.0, y: from + 5.0 + 49.0 * open, u, notch: true });
}

/// The tester's one keycap, which drops down while typing.
fn lone(p: &mut Pen, from: f32) {
    let area = rect(-25.0, from + 5.0, 50.0, 44.0);
    cap(p.c, p.v, area, 18.0);
    if let Some(at) = p.v.packs.iter().position(|pack| pack.id == p.v.pack.id) {
        p.hit(Act::Tile(at), area, Role::Choice, "", true);
    }
}

fn tester(p: &mut Pen, from: f32, bottom: f32, list: &[usize], open: f32) {
    let v = p.v;
    let y = from + 4.0;
    let filters = [(Filter::All, "All"), (Filter::Linear, "Linear"), (Filter::Tactile, "Tactile"), (Filter::Clicky, "Clicky"), (Filter::Recorded, "Recorded"), (Filter::Favourites, "")]
        .map(|(filter, name)| (Act::Filter(filter), name, v.filter == filter));
    p.tabs(-312.0, y + 2.85, 38.3, &filters, false);
    power(p, 272.0, y + 10.5);
    let well = rect(-318.0, from + 52.0, 636.0, bottom - from - 58.0);
    let mut hits = Vec::new();
    p.c.inside(well, |c| {
        let chosen = |at: usize| v.packs[at].id == v.pack.id;
        let place = |slot: usize| rect(-314.0 + (slot % 8) as f32 * 79.0, well.y + 4.0 + (slot / 8) as f32 * 52.0 - v.scroll, 75.0, 48.0);
        for (slot, at) in list.iter().enumerate().filter(|(_, at)| !chosen(**at)).chain(list.iter().enumerate().filter(|(_, at)| chosen(**at))) {
            tile(c, v, *at, place(slot), true, chosen(*at));
        }
        hits.extend(list.iter().enumerate().map(|(slot, at)| (*at, place(slot).overlap(well))).filter(|(_, area)| area.h > 0.0));
        if list.is_empty() {
            c.label(rect(well.x, well.y + 60.0, well.w, 30.0), "No favourites yet. Keep one with the heart in HeyKeys’ window.", &style(15.0, 500.0), WHITE, 0.5);
        }
        let fade = rect(well.x, well.bottom() - 44.0, well.w, 44.0);
        c.shade(fade, |_, y| BLACK.fade((y - fade.y) / fade.h));
    });
    for (at, area) in hits {
        p.hit(Act::Tile(at), area, Role::Choice, v.packs[at].title.clone(), v.packs[at].id == v.pack.id);
    }
    // Black over black is black, so this fades everything but the shape.
    let all = rect(-318.0, y, 636.0, (bottom - y - 6.0).max(0.0));
    let (edge, scale) = (distance(all.grow(12.0), 28.0), p.c.scale);
    p.c.shade(all, |x, y| BLACK.fade((1.0 - open) * (0.5 - edge(x, y) * scale).clamp(0.0, 1.0)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::draw::tests::{alike, monkeys, strange};
    use crate::ui::view::Do;

    fn notch(look: usize) -> Notch {
        let packs: Vec<_> = crate::assets::PACKS.iter().collect();
        let pack = packs.iter().find(|pack| pack.id.ends_with("butterscotch")).unwrap();
        let settings = Settings { volume: 0.8, tone: 0.0, release: true, stereo: false, muted: false };
        let mut notch = Notch::new(View::new(packs.clone(), pack, settings, true), look, (179.0, 32.0));
        notch.still = true;
        notch
    }

    fn picture(notch: &mut Notch, scale: f32) -> Canvas {
        let (half, tall) = notch.room();
        let mut canvas = Canvas::new(scale, Canvas::cells(scale, rect(-half, 0.0, half * 2.0, tall)));
        notch.draw(&mut canvas);
        canvas
    }

    #[test]
    fn it_opens_for_the_pointer_and_grows_for_typing() {
        for look in 0..3 {
            let mut notch = notch(look);
            let rest = notch.room();
            notch.heard(65, false, [0.5; 5], false);
            assert!(notch.room() == rest, "it moved for typing in HeyKeys itself");
            notch.view.grow = false;
            notch.heard(65, true, [0.0; 5], true);
            notch.heard(65, false, [0.5; 5], true);
            assert!(notch.room() == rest, "it moved although it was told not to");
            notch.view.grow = true;
            notch.heard(66, false, [0.5; 5], true);
            assert!(notch.room() != rest && !notch.open());
            notch.rest = Some(Instant::now());
            notch.tick();
            assert!(notch.room() == rest);
            notch.turn = Some((Instant::now(), true));
            notch.tick();
            assert!(notch.open());
            picture(&mut notch, 2.0);
            let (half, tall) = notch.room();
            assert!(!notch.view.hits.is_empty());
            for hit in &notch.view.hits {
                assert!(hit.area.x >= -half && hit.area.right() <= half && hit.area.y >= 32.0 && hit.area.bottom() <= tall, "{} is at {:?}", hit.name, hit.area);
            }
            notch.turn = Some((Instant::now(), false));
            notch.tick();
            assert!(notch.room() == rest);
        }
    }

    #[test]
    fn a_part_looks_the_same_as_in_the_whole() {
        for look in 0..3 {
            let mut notch = notch(look);
            notch.go(State::Open);
            let whole = picture(&mut notch, 2.0);
            for area in [rect(-120.0, 0.0, 61.0, 90.0), rect(13.0, 60.0, 90.0, 70.0)] {
                let mut part = Canvas::new(2.0, Canvas::cells(2.0, area));
                notch.draw(&mut part);
                for y in 0..part.height {
                    for x in 0..part.width {
                        let at = (y + part.top - whole.top) * whole.width + x + part.left - whole.left;
                        assert_eq!(part.pixels[(y * part.width + x) as usize], whole.pixels[at as usize], "look {look} differs at {x}, {y} of {area:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_volume_slides_and_a_plain_click_opens_the_window() {
        let mut notch = notch(PLAYER);
        notch.go(State::Open);
        picture(&mut notch, 1.0);
        let area = notch.view.area(Act::Volume).unwrap();
        notch.press_down(area.x + 9.0 + (area.w - 18.0) / 4.0, area.middle().1);
        assert_eq!(notch.view.volume(), 25.0);
        notch.moved(area.right() + 50.0, 400.0);
        assert_eq!(notch.view.volume(), 100.0);
        assert!(!notch.let_go(area.right() + 50.0, 400.0));
        assert!(notch.turn.is_some_and(|turn| !turn.1), "it stays open although the pointer is gone");
        assert!(notch.view.out.iter().any(|wish| matches!(wish, Do::Sound(_))));
        notch.press_down(0.0, 20.0);
        assert!(notch.let_go(0.0, 20.0));
        let next = notch.view.area(Act::Step(1)).unwrap().middle();
        let before = notch.view.pack.id.clone();
        notch.press_down(next.0, next.1);
        assert!(!notch.let_go(next.0, next.1));
        assert!(notch.view.pack.id != before && notch.view.theme.page == BLACK);
    }

    #[test]
    fn the_edge_is_outside() {
        for look in 0..3 {
            let mut notch = notch(look);
            notch.go(State::Open);
            picture(&mut notch, 2.0);
            let (half, tall) = (notch.pose.w / 2.0, notch.pose.h);
            assert!(notch.holds(half - 0.5, tall - 0.5));
            // macOS says that the pointer left when it is exactly here, and says it only once.
            assert!(!notch.holds(0.0, tall) && !notch.holds(half, 50.0) && !notch.holds(-half, 50.0));
        }
    }

    /// Does anything at all to the notch, in any order, and lets time jump. Whatever happens, what was redrawn has to leave
    /// the same picture as drawing all of it.
    #[test]
    fn monkeys_leave_no_stale_pixels() {
        monkeys(6, monkey);
    }

    fn monkey(seed: u64) {
        let mut now = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut any = |below: usize| {
            now ^= now << 13;
            now ^= now >> 7;
            now ^= now << 17;
            (now >> 24) as usize % below
        };
        let look = seed as usize % 3;
        let mut n = notch(look);
        n.still = seed.is_multiple_of(2);
        let packs = n.view.packs.clone();
        let mut shown = picture(&mut n, 1.0);
        n.view.dirty.clear();
        let mut room = n.room();
        let mut story = Vec::new();
        for step in 0..150 {
            let (x, y) = (any(700) as f32 - 350.0, any(340) as f32);
            let near = if n.view.hits.is_empty() { (x, y) } else { n.view.hits[any(n.view.hits.len())].area.middle() };
            let id = [65, 13, 32, 0x14, 0x110, 0xe8, 8, 0x25][any(8)];
            let what = any(22);
            story.push((what, near, (x, y), id));
            match what {
                0..=2 => { n.press_down(near.0, near.1); n.let_go(near.0, near.1); }
                3 => n.press_down(near.0, near.1),
                4 => { n.let_go(x, y); }
                5 => n.moved(x, y),
                6 => n.moved(near.0, near.1),
                7 => n.wheel(near.0, near.1, any(9) as f32 - 4.0),
                8 | 9 => n.entered(),
                10 => n.left(),
                11 | 12 => n.heard(id, false, [any(100) as f32 / 100.0; 5], true),
                13 => n.heard(id, true, [0.0; 5], true),
                14 => { let on = any(2) == 0; n.view.turned(on); n.all(); }
                15 => { let pack = packs[any(packs.len())]; let settings = n.view.settings; n.follow(pack, settings); }
                16 => { let pack = strange(any(18)); if n.view.packs.iter().all(|other| other.id != pack.id) { n.added(pack); } let settings = n.view.settings; n.follow(pack, settings); }
                _ => {
                    let jump = Duration::from_millis([5, 40, 400, 2000][any(4)]);
                    for at in n.goals.iter_mut().filter_map(|goal| goal.1.as_mut()).chain(&mut n.rest).chain(&mut n.start).chain(n.turn.as_mut().map(|turn| &mut turn.0)) {
                        *at = at.checked_sub(jump).unwrap();
                    }
                    n.tick();
                }
            }
            for wish in std::mem::take(&mut n.view.out) {
                if let Do::Play(_, release) = wish {
                    n.sounds(release, [0.4; 5]); // As the app does.
                }
            }
            let wide = n.room();
            if wide != room {
                room = wide;
                n.all();
                let (half, tall) = room;
                shown = Canvas::new(1.0, Canvas::cells(1.0, rect(-half, 0.0, half * 2.0, tall)));
            }
            let areas = std::mem::take(&mut n.view.dirty);
            let _ = n.wait();
            for area in areas {
                let cells = Canvas::cells(1.0, area);
                let cells = [cells[0].max(shown.left), cells[1].max(shown.top), cells[2].min(shown.left + shown.width), cells[3].min(shown.top + shown.height)];
                if cells[0] >= cells[2] || cells[1] >= cells[3] {
                    continue;
                }
                let mut part = Canvas::new(1.0, cells);
                n.draw(&mut part);
                for (row, line) in part.pixels.chunks_exact(part.width as usize).enumerate() {
                    let at = (part.top as usize + row) * shown.width as usize + (part.left - shown.left) as usize;
                    shown.pixels[at..at + line.len()].copy_from_slice(line);
                }
            }
            let full = picture(&mut n, 1.0);
            let wrong: Vec<usize> = (0..full.pixels.len()).filter(|at| !alike(shown.pixels[*at], full.pixels[*at])).collect();
            if let (Some(first), Some(last)) = (wrong.first(), wrong.last()) {
                let place = |at: &usize| (*at as i32 % shown.width + shown.left, *at as i32 / shown.width);
                panic!("look {look}, seed {seed}, step {step}: {} stale pixels from {:?} ({:08x} for {:08x}) to {:?} after {:?}", wrong.len(), place(first), shown.pixels[*first], full.pixels[*first], place(last), &story[story.len().saturating_sub(3)..]);
            }
        }
    }

    /// Writes pictures of the notch: HEYKEYS_PICTURES=folder cargo test pictures
    #[test]
    fn pictures() {
        let Some(folder) = std::env::var_os("HEYKEYS_PICTURES").map(std::path::PathBuf::from) else { return };
        for (look, name) in ["player", "keyboard", "tester"].into_iter().enumerate() {
            let mut notch = notch(look);
            let mut sheet = Canvas::new(2.0, [0, 0, 1400, 1300]);
            sheet.fill(rect(0.0, 0.0, 700.0, 650.0), 0.0, hex(0x9a86d8));
            let mut from = 0;
            for state in [State::Rest, State::Typing, State::Open] {
                notch.go(state);
                notch.view.held = vec![65];
                notch.view.down = state == State::Typing;
                notch.bars = [0.9, 0.7, 0.5, 0.35, 0.2];
                let part = picture(&mut notch, 2.0);
                for y in 0..part.height {
                    for x in 0..part.width {
                        let pixel = part.pixels[(y * part.width + x) as usize];
                        let cover = (pixel >> 24) as f32 / 255.0;
                        let color = |shift: u32| (pixel >> shift & 255) as f32 / 255.0;
                        let place = rect((700 + x + part.left) as f32 / 2.0, (from + y) as f32 / 2.0, 0.5, 0.5);
                        if cover > 0.0 {
                            sheet.fill(place, 0.0, Color { r: color(16) / cover, g: color(8) / cover, b: color(0) / cover, a: cover });
                        }
                    }
                }
                from += part.height + 24;
            }
            sheet.save(&folder.join(name));
        }
        let mut open = notch(2);
        open.go(State::Open);
        let time = Instant::now();
        for _ in 0..50 {
            picture(&mut open, 2.0);
        }
        eprintln!("a frame of the open tester takes {:?}", time.elapsed() / 50);
    }
}

//! What the window knows, and what it does with the mouse, the keyboard, and the passing of time.

use super::draw::{self, Hit};
use super::paint::{Canvas, Color, Rect, hex, rect};
use super::SIZE;
use crate::keys::CAPS_LOCK;
use crate::mixer::Settings;
use crate::pack::{Mode, Pack};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    Switches,
    Typing,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filter {
    All,
    Linear,
    Tactile,
    Clicky,
    Recorded,
    Favourites,
}

/// Everything that can be pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Minimise,
    Close,
    Page(Page),
    Power,
    Search,
    Filter(Filter),
    Tile(usize),
    Keep,
    Listen,
    Step(i32),
    About,
    Volume,
    Tone(i32),
    Release,
    Stereo,
    Length(usize),
    Again,
    Key(u16),
    Login,
    Import,
    Notice,
    Link(usize),
    Card,
    Done,
    /// Where HeyKeys lives on a Mac, by its place in store::LOOKS.
    Look(usize),
    Grow,
    Ask,
    Grant,
    Later,
}

impl Act {
    /// A number of its own, by which screen readers know it.
    pub fn number(self) -> i32 {
        let (kind, which) = match self {
            Act::Minimise => (1, 0),
            Act::Close => (2, 0),
            Act::Page(page) => (3, page as i32),
            Act::Power => (4, 0),
            Act::Search => (5, 0),
            Act::Filter(filter) => (6, filter as i32),
            Act::Tile(at) => (7, at as i32),
            Act::Keep => (8, 0),
            Act::Listen => (9, 0),
            Act::Step(by) => (10, by + 1),
            Act::About => (11, 0),
            Act::Volume => (12, 0),
            Act::Tone(tone) => (13, tone + 1),
            Act::Release => (14, 0),
            Act::Stereo => (15, 0),
            Act::Length(length) => (16, length as i32),
            Act::Again => (17, 0),
            Act::Key(id) => (18, id.into()),
            Act::Login => (19, 0),
            Act::Import => (20, 0),
            Act::Notice => (21, 0),
            Act::Link(at) => (22, at as i32),
            Act::Card => (23, 0),
            Act::Done => (24, 0),
            Act::Look(look) => (25, look as i32),
            Act::Grow => (26, 0),
            Act::Ask => (27, 0),
            Act::Grant => (28, 0),
            Act::Later => (29, 0),
        };
        kind << 16 | which
    }
}

/// What the program has to do for the window.
pub enum Do {
    Play(u16, bool),
    Tick,
    Choose(&'static Pack),
    Sound(Settings),
    Favourites,
    Best,
    On(bool),
    Login(bool),
    Import,
    Link(String),
    Minimise,
    Close,
    #[cfg_attr(windows, allow(dead_code))]
    Look(usize),
    #[cfg_attr(windows, allow(dead_code))]
    Grow(bool),
    /// Ask macOS to let HeyKeys hear keys in other apps.
    Grant,
}

/// Keys that work the window instead of writing.
#[derive(Clone, Copy, PartialEq)]
pub enum Press {
    Next,
    Back,
    Go,
    Escape,
    Less,
    More,
}

pub enum Sheet {
    About { notice: bool },
    Problem(String),
    Welcome,
    /// macOS lets an app hear keys in other apps only after the user has said so.
    Ask,
}

/// The colours, all taken from the switch's own.
pub struct Theme {
    pub switch: Color,
    pub on_switch: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub pop: Color,
    pub ink: Color,
    pub page: Color,
    pub card: Color,
    pub edge: Color,
    pub quiet: Color,
    pub soft: Color,
    pub pane: Color,
    pub lit: Color,
    pub on: Color,
    pub hue: f32,
    pub night: bool,
}

impl Theme {
    fn new(color: u32, night: bool) -> Theme {
        let switch = hex(color);
        let (l, c, hue) = switch.oklch();
        let turn = 150f32.to_radians();
        let tint = |light: f32, chroma: f32| Color::from_oklch(light, chroma, hue);
        let base = Theme {
            switch, on_switch: switch.text_on(), hue, night,
            accent: Color::from_oklch(0.74, 0.16, hue + turn), on_accent: Color::from_oklch(0.24, 0.07, hue + turn), pop: Color::from_oklch(0.84, 0.13, hue + turn),
            ink: hex(0x1d1a16), page: tint(0.975, 0.02), card: hex(0xffffff), edge: tint(0.9, 0.03), quiet: tint(0.935, 0.03), soft: hex(0x5d5850),
            pane: switch, lit: tint(l.min(0.66), c.max(0.13)), on: tint(l.min(0.62), c.max(0.13)),
        };
        if !night {
            return base;
        }
        Theme { ink: hex(0xf5f1ea), page: tint(0.215, 0.03), card: tint(0.28, 0.04), edge: tint(0.36, 0.045), quiet: tint(0.33, 0.045), soft: tint(0.79, 0.03), pane: tint(l.min(0.76), c), ..base }
    }

    /// The notch is always black, like the hole around the camera.
    #[cfg(any(target_os = "macos", test))]
    pub(super) fn notch(color: u32) -> Theme {
        let base = Theme::new(color, true);
        let (l, c, _) = base.switch.oklch();
        Theme { ink: hex(0xffffff), page: hex(0), quiet: hex(0x27252c), soft: hex(0xb9b4c1), pane: hex(0x4a4753), on: base.tint(l.clamp(0.55, 0.7), c), lit: base.tint(l.max(0.68), c), ..base }
    }

    pub fn tint(&self, light: f32, chroma: f32) -> Color {
        Color::from_oklch(light, chroma, self.hue)
    }
}

pub const LENGTHS: [u32; 3] = [15, 30, 60];
const WORDS: &str = "about after again always around because before between board bright brown call change city close could every field first found garden gentle great green hand heavy house light little long make might morning never night often open paper people place quiet quick river round small sound still stone table their there thing think under until water where which white window world write young";

/// The typing test. What is typed here lives only until the next line of words.
pub struct Test {
    pub length: usize,
    pub words: Vec<char>,
    pub typed: Vec<char>,
    start: Option<Instant>,
    hits: u32,
    keys: u32,
    done: usize,
    /// The final speed, and the best one before it.
    pub result: Option<(u32, u32)>,
}

impl Test {
    fn correct(&self) -> usize {
        self.typed.iter().zip(&self.words).filter(|(a, b)| a == b).count()
    }

    fn spent(&self) -> f32 {
        self.start.map_or(0.0, |start| start.elapsed().as_secs_f32()).min(LENGTHS[self.length] as f32)
    }

    pub fn left(&self) -> u32 {
        (LENGTHS[self.length] as f32 - self.spent()).ceil() as u32
    }

    fn speed(&self, seconds: f32) -> u32 {
        ((self.done + self.correct()) as f32 / 5.0 / (seconds / 60.0)).round() as u32
    }

    pub fn pace(&self) -> u32 {
        if self.spent() > 1.0 { self.speed(self.spent()) } else { 0 }
    }

    pub fn accuracy(&self) -> u32 {
        (self.hits * 100 + self.keys / 2).checked_div(self.keys).unwrap_or(100)
    }
}

struct Turn {
    angle: f32,
    level: f32,
    from: (f32, f32),
    moved: bool,
}

pub struct View {
    pub packs: Vec<&'static Pack>,
    pub pack: &'static Pack,
    pub theme: Theme,
    pub page: Page,
    pub filter: Filter,
    pub query: String,
    pub searching: bool,
    pub scroll: f32,
    pub settings: Settings,
    pub favourites: Vec<String>,
    pub best: [u32; 3],
    pub on: bool,
    pub login: bool,
    /// Where HeyKeys lives on a Mac, and whether it moves there with the typing.
    pub look: usize,
    pub grow: bool,
    /// Whether the system lets HeyKeys hear keys in other apps.
    pub allowed: bool,
    pub test: Test,
    pub sheet: Option<Sheet>,
    pub sheet_scroll: f32,
    /// The welcome's key was pressed with a real one, and comes up with it.
    keyed: bool,
    /// How far the open sheet can scroll. Drawing it finds out.
    pub sheet_room: std::cell::Cell<f32>,
    pub hits: Vec<Hit>,
    /// Whether what is drawn is only a picture, where nothing can be pressed: the notch until it opens.
    pub asleep: bool,
    pub hover: Option<Act>,
    pub pressed: Option<Act>,
    pub focus: Option<Act>,
    /// Keys that are down now, for the pictures of keys.
    pub held: Vec<u16>,
    pub down: bool,
    /// How far the drawing's stem has moved, and how fast it is moving.
    pub sunk: f32,
    speed: f32,
    /// Where each switch on the screen stands on its way between off and on: power, release, stereo, login, grow.
    pub slides: [f32; 5],
    pub out: Vec<Do>,
    /// Where a new switch's colour spreads from.
    pub spread: Option<(f32, f32)>,
    pub dirty: Vec<Rect>,
    script: VecDeque<(Instant, u16, bool)>,
    settle: Option<Instant>,
    /// A key that only says when it goes down, and when to show it come up.
    lift: Option<(Instant, u16)>,
    turn: Option<Turn>,
    rolled: Option<f32>,
    pointer: (f32, f32),
    seed: u64,
}

pub fn feel(pack: &Pack) -> Filter {
    match &*pack.feel {
        _ if pack.mode == Mode::TypingDemo => Filter::All,
        "Linear" => Filter::Linear,
        "Tactile" => Filter::Tactile,
        "Clicky" => Filter::Clicky,
        _ => Filter::All,
    }
}

/// Modelled switches by feel, then the recordings.
fn order(packs: &mut [&'static Pack]) {
    packs.sort_by_key(|pack| if pack.modelled() { feel(pack) as usize } else { usize::MAX });
}

impl View {
    pub fn new(mut packs: Vec<&'static Pack>, pack: &'static Pack, settings: Settings, night: bool) -> View {
        order(&mut packs);
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |time| time.as_nanos() as u64) | 1;
        let mut view = View {
            packs, pack, theme: Theme::new(pack.color, night), page: Page::Switches, filter: Filter::All, query: String::new(), searching: false, scroll: 0.0,
            settings, favourites: Vec::new(), best: [0; 3], on: true, login: false, look: 0, grow: true, allowed: true,
            test: Test { length: 1, words: Vec::new(), typed: Vec::new(), start: None, hits: 0, keys: 0, done: 0, result: None },
            sheet: None, sheet_scroll: 0.0, keyed: false, sheet_room: Default::default(), hits: Vec::new(), asleep: false, hover: None, pressed: None, focus: None, held: Vec::new(), down: false, sunk: 0.0, speed: 0.0,
            slides: [0.0; 5], out: Vec::new(), spread: None, dirty: Vec::new(), script: VecDeque::new(), settle: None, lift: None, turn: None, rolled: None, pointer: (0.0, 0.0), seed,
        };
        view.reset();
        view
    }

    /// Puts every switch on the screen where it belongs, without sliding there.
    pub fn arrive(&mut self) {
        self.slides = self.stands();
        self.all();
    }

    pub fn draw(&mut self, canvas: &mut Canvas) {
        let before = std::mem::take(&mut self.hits);
        self.hits = draw::window(self, canvas, before);
    }

    fn all(&mut self) {
        self.dirty.clear();
        self.dirty.push(rect(0.0, 0.0, SIZE.0, SIZE.1));
    }

    fn touch(&mut self, area: Rect) {
        self.dirty.push(area);
    }

    fn touch_act(&mut self, act: Option<Act>) {
        match act.map(|act| self.area(act)) {
            Some(Some(area)) => self.touch(area.grow(6.0)),
            // Nobody knows where the things under a sheet are.
            Some(None) if self.sheet.is_some() => self.touch(draw::whole()),
            _ => {}
        }
    }

    pub fn area(&self, act: Act) -> Option<Rect> {
        self.hits.iter().find(|hit| hit.act == act).map(|hit| hit.area)
    }

    pub fn at(&self, x: f32, y: f32) -> Option<Act> {
        self.hits.iter().rev().find(|hit| !self.asleep && hit.area.holds(x, y)).map(|hit| hit.act)
    }

    /// Whether this part of the window moves it.
    pub fn handle(&self, x: f32, y: f32) -> bool {
        y < 52.0 && self.sheet.is_none() && self.at(x, y).is_none()
    }

    fn random(&mut self, below: usize) -> usize {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 24) as usize % below
    }

    /* The library */

    pub fn kept(&self, pack: &Pack) -> bool {
        self.favourites.iter().any(|id| *id == pack.id)
    }

    pub fn shows(&self, pack: &Pack) -> bool {
        let fits = match self.filter {
            Filter::All => true,
            Filter::Favourites => self.kept(pack),
            Filter::Recorded => !pack.modelled(),
            wanted => feel(pack) == wanted,
        };
        let query = self.query.trim().to_lowercase();
        fits && (query.is_empty() || [&pack.title, &pack.feel, &pack.mechanism, &pack.blurb, &pack.tags].iter().any(|text| text.to_lowercase().contains(&query)))
    }

    fn choose(&mut self, pack: &'static Pack) {
        self.quiet();
        if self.pack.id != pack.id {
            self.pack = pack;
            self.theme = Theme::new(pack.color, self.theme.night);
            self.spread = Some(self.pointer);
        }
        self.out.push(Do::Choose(pack));
        self.tap();
        self.all();
    }

    fn step(&mut self, by: i32) {
        let mut list: Vec<_> = self.packs.iter().copied().filter(|pack| self.shows(pack)).collect();
        if list.is_empty() {
            list.clone_from(&self.packs);
        }
        let next = list.iter().position(|pack| pack.id == self.pack.id).map_or(0, |at| (at as i32 + by).rem_euclid(list.len() as i32) as usize);
        self.choose(list[next]);
    }

    /// A recording was added, so show it and play it.
    pub fn added(&mut self, pack: &'static Pack) {
        self.packs.push(pack);
        order(&mut self.packs);
        (self.page, self.filter) = (Page::Switches, Filter::All);
        self.query.clear();
        self.scroll = f32::MAX;
        self.choose(pack);
    }

    pub fn welcome(&mut self) {
        self.open(Some(Sheet::Welcome));
    }

    pub fn problem(&mut self, text: String) {
        self.open(Some(Sheet::Problem(text)));
    }

    pub fn ask(&mut self) {
        self.open(Some(Sheet::Ask));
    }

    /// HeyKeys may now hear every key, or no longer may.
    #[cfg_attr(windows, allow(dead_code))]
    pub fn allow(&mut self, allowed: bool) {
        self.allowed = allowed;
        if allowed && matches!(self.sheet, Some(Sheet::Ask)) {
            self.open(None);
        }
        self.all();
    }

    fn open(&mut self, sheet: Option<Sheet>) {
        // The welcome promises sound in every app, which a Mac has to be asked for.
        let ask = sheet.is_none() && self.new_here() && self.on && !self.allowed;
        self.sheet = if ask { Some(Sheet::Ask) } else { sheet };
        self.sheet_scroll = 0.0;
        // Whatever was under the pointer is covered now, or uncovered.
        (self.focus, self.hover) = (None, None);
        self.all();
    }

    pub fn night(&mut self, night: bool) {
        if self.theme.night != night {
            self.theme = Theme::new(self.pack.color, night);
            self.all();
        }
    }

    pub fn turned(&mut self, on: bool) {
        self.on = on;
        self.touch_act(Some(Act::Power));
    }

    /// Takes on what was changed somewhere else.
    pub fn follow(&mut self, pack: &'static Pack, settings: Settings) {
        if self.pack.id != pack.id {
            self.pack = pack;
            self.theme = Theme::new(pack.color, self.theme.night);
        }
        self.settings = settings;
        self.slides = self.stands();
        self.all();
    }

    /// Lets go of every key, because nobody said what happened to them while the window was out of sight.
    pub fn wake(&mut self) {
        self.held.clear();
        (self.down, self.sunk, self.speed, self.lift) = (false, 0.0, 0.0, None);
        self.arrive();
    }

    /* Keys and sound */

    /// A key was pressed or let go anywhere. Its sound has already been played.
    pub fn heard(&mut self, id: u16, release: bool) {
        if !release {
            self.quiet();
        }
        self.show(id, release);
        if cfg!(target_os = "macos") && id == CAPS_LOCK {
            // A Mac never says when Caps Lock comes up.
            self.lift = Some((Instant::now() + Duration::from_millis(90), id));
        }
        if release && std::mem::take(&mut self.keyed) {
            self.pressed = None;
            self.open(None);
        }
    }

    /// Whether the welcome is open. Its key sounds like one.
    fn new_here(&self) -> bool {
        matches!(self.sheet, Some(Sheet::Welcome))
    }

    fn show(&mut self, id: u16, release: bool) {
        self.down = !release;
        self.held.retain(|held| *held != id);
        if !release {
            self.held.push(id);
        }
        if self.sheet.is_some() {
            if self.page != Page::Settings {
                self.touch(draw::whole());
            }
        } else if self.page == Page::Switches {
            let tile = self.packs.iter().position(|pack| pack.id == self.pack.id).and_then(|at| self.area(Act::Tile(at)));
            self.dirty.extend(tile.map(|area| area.grow(6.0))); // With its shadow.
        } else if self.page == Page::Typing {
            self.dirty.extend(self.area(Act::Key(id)).map(|area| area.grow(6.0)));
        }
    }

    fn play(&mut self, id: u16, release: bool) {
        self.out.push(Do::Play(id, release));
        self.show(id, release);
    }

    fn tap(&mut self) {
        self.click(70);
    }

    /// Presses one key of the drawn keyboard for a moment.
    pub fn click(&mut self, id: u16) {
        self.play(id, false);
        self.script.push_back((Instant::now() + Duration::from_millis(75), id, true));
    }

    pub fn look_for(&mut self, words: String) {
        (self.query, self.scroll) = (words, 0.0);
        self.touch(draw::LIBRARY);
    }

    /// Stops the text that HeyKeys is typing by itself.
    fn quiet(&mut self) {
        if self.script.is_empty() {
            return;
        }
        self.script.clear();
        for id in std::mem::take(&mut self.held) {
            self.show(id, true);
        }
    }

    fn listen(&mut self) {
        self.quiet();
        let mut at = Instant::now();
        let mut keys = Vec::new();
        for letter in "the quick brown fox jumps over".chars() {
            let id = letter.to_ascii_uppercase() as u16;
            let hold = Duration::from_millis(55 + self.random(35) as u64);
            keys.extend([(at, id, false), (at + hold, id, true)]);
            at += Duration::from_millis(75 + self.random(65) as u64 + if letter == ' ' { 25 } else { 0 });
        }
        keys.sort_by_key(|key| key.0);
        self.script.extend(keys);
    }

    fn sound(&mut self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings);
        self.out.push(Do::Sound(self.settings));
        self.touch(draw::DECK);
        if self.page == Page::Typing {
            self.touch_act(Some(Act::Volume));
        }
    }

    pub fn volume(&self) -> f32 {
        (self.settings.volume * 100.0).round()
    }

    pub fn volume_to(&mut self, level: f32) {
        const NOTCH: f32 = 4.0;
        let before = self.volume();
        if level.is_nan() || level.round() == before {
            return;
        }
        self.sound(|settings| (settings.muted, settings.volume) = (false, level.round() / 100.0));
        if (level / NOTCH).floor() != (before / NOTCH).floor() {
            self.out.push(Do::Tick);
        }
    }

    /* The typing test */

    fn pick(&mut self) -> Vec<char> {
        let words: Vec<&str> = WORDS.split(' ').collect();
        (0..21).map(|_| words[self.random(words.len())]).collect::<Vec<_>>().join(" ").chars().collect()
    }

    fn reset(&mut self) {
        let words = self.pick();
        self.test = Test { length: self.test.length, words, typed: Vec::new(), start: None, hits: 0, keys: 0, done: 0, result: None };
    }

    fn finish(&mut self) {
        let speed = self.test.speed(LENGTHS[self.test.length] as f32);
        let before = self.best[self.test.length];
        if speed > before {
            self.best[self.test.length] = speed;
            self.out.push(Do::Best);
        }
        self.test.result = Some((speed, before));
        self.all();
    }

    fn typed(&mut self, character: char) {
        match character {
            '\u{8}' => { self.test.typed.pop(); }
            '\u{7f}' => erase_word(&mut self.test.typed),
            _ => {
                self.test.start.get_or_insert_with(Instant::now);
                self.test.keys += 1;
                self.test.hits += u32::from(self.test.words.get(self.test.typed.len()) == Some(&character));
                self.test.typed.push(character);
                if self.test.typed.len() >= self.test.words.len() {
                    self.test.done += self.test.correct();
                    self.test.words = self.pick();
                    self.test.typed.clear();
                }
            }
        }
        self.touch(draw::METERS);
        self.touch(draw::TEXT);
    }

    /* The keyboard */

    pub fn character(&mut self, character: char) {
        if self.sheet.is_some() || character.is_control() && !matches!(character, '\u{8}' | '\u{7f}') {
            return;
        }
        if self.searching {
            match character {
                '\u{8}' => { self.query.pop(); }
                '\u{7f}' => {
                    let mut letters: Vec<char> = self.query.chars().collect();
                    erase_word(&mut letters);
                    self.query = letters.into_iter().collect();
                }
                _ if self.query.chars().count() < 60 => self.query.push(character),
                _ => {}
            }
            self.scroll = 0.0;
            self.touch(draw::LIBRARY);
        } else if self.page == Page::Typing && self.test.result.is_none() && !(character == ' ' && self.focus.is_some()) {
            self.focus_on(None);
            self.typed(character);
        }
    }

    /// Returns whether the key did something here.
    pub fn press(&mut self, press: Press) -> bool {
        match press {
            Press::Next | Press::Back => {
                let stops: Vec<Act> = self.hits.iter().map(|hit| hit.act).filter(|act| !matches!(act, Act::Key(_) | Act::Card)).collect();
                if stops.is_empty() {
                    return false;
                }
                let now = self.focus.and_then(|focus| stops.iter().position(|act| *act == focus));
                let step = if press == Press::Next { 1 } else { stops.len() - 1 };
                let next = now.map_or(if press == Press::Next { 0 } else { stops.len() - 1 }, |at| (at + step) % stops.len());
                self.focus_on(Some(stops[next]));
                self.search(stops[next] == Act::Search);
            }
            Press::Go if self.new_here() => {
                self.keyed = true;
                self.pressed = Some(Act::Done);
                self.touch_act(self.pressed);
            }
            Press::Go => {
                let Some(focus) = self.focus.filter(|focus| *focus != Act::Search) else { return false };
                self.pointer = self.area(focus).map_or((0.0, 0.0), Rect::middle);
                self.act(focus);
            }
            Press::Escape => {
                if matches!(self.sheet, Some(Sheet::Ask)) {
                    self.act(Act::Later);
                } else if self.sheet.is_some() {
                    self.open(None);
                } else if self.searching && !self.query.is_empty() {
                    self.query.clear();
                    self.touch(draw::LIBRARY);
                } else {
                    self.search(false);
                    self.focus_on(None);
                }
            }
            Press::Less | Press::More => {
                if self.focus != Some(Act::Volume) {
                    return false;
                }
                let by = if press == Press::More { 5.0 } else { -5.0 };
                self.volume_to((self.volume() + by).clamp(0.0, 100.0));
            }
        }
        true
    }

    pub fn focus_on(&mut self, act: Option<Act>) {
        let before = std::mem::replace(&mut self.focus, act);
        if before != act {
            self.touch_act(before);
            self.touch_act(act);
        }
    }

    fn search(&mut self, on: bool) {
        if self.searching != on {
            self.searching = on;
            self.touch_act(Some(Act::Search));
        }
    }

    /* The mouse */

    pub fn moved(&mut self, x: f32, y: f32) {
        self.pointer = (x, y);
        if let Some(turn) = &mut self.turn {
            // A small wobble while pressing is not a turn.
            if !turn.moved && (x - turn.from.0).hypot(y - turn.from.1) < 4.0 {
                return;
            }
            turn.moved = true;
            let area = self.hits.iter().find(|hit| hit.act == Act::Volume).map(|hit| hit.area).unwrap_or_default();
            let angle = angle(area, x, y);
            let by = (angle - turn.angle + 540.0).rem_euclid(360.0) - 180.0;
            turn.angle = angle;
            // Past either end the knob stops, and turning back takes hold at once.
            turn.level = (turn.level + by * 100.0 / 270.0).clamp(0.0, 100.0);
            let level = turn.level;
            return self.volume_to(level);
        }
        let hover = self.at(x, y);
        if hover != self.hover {
            let before = std::mem::replace(&mut self.hover, hover);
            self.touch_act(before);
            self.touch_act(hover);
        }
    }

    pub fn left(&mut self) {
        let before = self.hover.take();
        self.touch_act(before);
    }

    pub fn press_down(&mut self, x: f32, y: f32) {
        self.moved(x, y);
        self.focus_on(None);
        let act = self.at(x, y);
        self.search(act == Some(Act::Search));
        // The button may have come up where nobody heard it, such as over a dialog.
        let before = std::mem::replace(&mut self.pressed, act);
        self.touch_act(before);
        self.touch_act(self.hover);
        if let Some(Act::Key(id)) = before {
            self.play(id, true);
        }
        self.turn = None;
        match act {
            Some(Act::Volume) => {
                let area = self.area(Act::Volume).unwrap_or_default();
                self.turn = Some(Turn { angle: angle(area, x, y), level: self.volume(), from: (x, y), moved: false });
            }
            Some(Act::Key(id)) => self.play(id, false),
            Some(Act::Done) if self.new_here() => self.play(13, false),
            _ => {}
        }
        self.touch_act(act);
    }

    pub fn let_go(&mut self, x: f32, y: f32) {
        let Some(pressed) = self.pressed.take() else {
            // A click beside a sheet puts it away, unless it asks something.
            if self.sheet.is_some() && !matches!(self.sheet, Some(Sheet::Ask)) {
                self.open(None);
            }
            return;
        };
        self.touch_act(Some(pressed));
        self.touch_act(self.hover); // Only what is pressed is lit during a press.
        if let Act::Key(id) = pressed {
            return self.play(id, true);
        }
        if pressed == Act::Done && self.new_here() {
            self.play(13, true);
        }
        if let Some(turn) = self.turn.take() {
            return if turn.moved { self.tap() } else { self.sound(|settings| settings.muted = !settings.muted) };
        }
        if self.at(x, y) == Some(pressed) {
            self.act(pressed);
        }
    }

    /// The mouse was taken away in the middle of a press.
    pub fn cancel(&mut self) {
        self.turn = None;
        if let Some(Act::Key(id)) = self.pressed.take() {
            self.play(id, true);
        }
        self.all();
    }

    /// `by` is how far the wheel turned: 1 is one notch towards the user.
    pub fn wheel(&mut self, x: f32, y: f32, by: f32) {
        if self.sheet.is_some() {
            self.sheet_scroll = (self.sheet_scroll + by * 60.0).clamp(0.0, self.sheet_room.get());
            return self.touch(draw::whole());
        }
        if self.at(x, y) == Some(Act::Volume) {
            let level = (self.rolled.unwrap_or(self.volume()) - by.signum() * (by.abs() * 4.0).clamp(1.0, 4.0)).clamp(0.0, 100.0);
            self.rolled = Some(level);
            self.settle = Some(Instant::now() + Duration::from_millis(260));
            self.volume_to(level);
        } else if self.page == Page::Switches && draw::LIBRARY.holds(x, y) {
            let before = self.scroll;
            self.scroll = (self.scroll.min(draw::overflow(self.packs.len())) + by * 54.0).clamp(0.0, draw::overflow(self.packs.len()));
            if before != self.scroll {
                self.touch(draw::LIBRARY);
            }
        }
    }

    pub fn act(&mut self, act: Act) {
        match act {
            Act::Minimise => self.out.push(Do::Minimise),
            Act::Close => self.out.push(Do::Close),
            Act::Page(page) => {
                self.page = page;
                self.search(false);
                if page == Page::Typing {
                    self.reset();
                }
                self.all();
            }
            Act::Power => {
                self.on = !self.on;
                self.out.push(Do::On(self.on));
            }
            Act::Search => self.search(true),
            Act::Filter(filter) => {
                (self.filter, self.scroll) = (filter, 0.0);
                self.touch(draw::LIBRARY);
            }
            Act::Tile(at) => self.choose(self.packs[at]),
            Act::Keep => {
                let id = self.pack.id.to_string();
                match self.favourites.iter().position(|kept| *kept == id) {
                    Some(at) => { self.favourites.remove(at); }
                    None => self.favourites.push(id),
                }
                self.out.push(Do::Favourites);
                self.all();
            }
            Act::Listen => self.listen(),
            Act::Step(by) => self.step(by),
            Act::About => self.open(Some(Sheet::About { notice: false })),
            Act::Volume => self.sound(|settings| settings.muted = !settings.muted),
            Act::Tone(tone) => {
                self.sound(|settings| settings.tone = tone as f32);
                self.tap();
            }
            Act::Release => self.sound(|settings| settings.release = !settings.release),
            Act::Stereo => self.sound(|settings| settings.stereo = !settings.stereo),
            Act::Length(length) => {
                self.test.length = length;
                self.reset();
                self.all();
            }
            Act::Again => {
                self.reset();
                self.all();
            }
            Act::Login => {
                self.login = !self.login;
                self.out.push(Do::Login(self.login));
            }
            Act::Import => self.out.push(Do::Import),
            Act::Notice => {
                if let Some(Sheet::About { notice }) = &mut self.sheet {
                    *notice = !*notice;
                }
                self.all();
            }
            Act::Link(at) => self.out.extend(links(self.pack).nth(at).map(|(link, _)| Do::Link(link.into()))),
            Act::Done => self.open(None),
            Act::Look(look) => {
                self.look = look;
                self.out.push(Do::Look(look));
                self.all();
            }
            Act::Grow => {
                self.grow = !self.grow;
                self.out.push(Do::Grow(self.grow));
            }
            Act::Ask => self.ask(),
            Act::Grant => {
                self.open(None);
                self.out.push(Do::Grant);
            }
            Act::Later => {
                self.open(None);
                self.on = false;
                self.out.push(Do::On(false));
            }
            Act::Card | Act::Key(_) => {}
        }
    }

    /* Time */

    fn stands(&self) -> [f32; 5] {
        [self.on, self.settings.release, self.settings.stereo, self.login, self.grow].map(|on| f32::from(u8::from(on)))
    }

    /// Moves everything that moves. Call it again after `wait`.
    pub fn tick(&mut self) {
        let now = Instant::now();
        while self.script.front().is_some_and(|key| key.0 <= now) {
            if let Some((_, id, release)) = self.script.pop_front() {
                self.play(id, release);
            }
        }
        if let Some((_, id)) = self.lift.take_if(|lift| lift.0 <= now) {
            self.show(id, true);
        }
        if self.settle.is_some_and(|settle| settle <= now) {
            (self.settle, self.rolled) = (None, None);
            self.tap();
        }
        let goal = f32::from(u8::from(self.down));
        if self.sinks(goal) {
            self.speed = self.speed * 0.5 + (goal - self.sunk) * 0.42;
            self.sunk += self.speed;
            if !self.sinks(goal) {
                (self.sunk, self.speed) = (goal, 0.0);
            }
            self.dirty.extend(draw::moving(self));
        }
        let stands = self.stands();
        for (at, act) in [Act::Power, Act::Release, Act::Stereo, Act::Login, Act::Grow].into_iter().enumerate() {
            let away = stands[at] - self.slides[at];
            if away != 0.0 {
                self.slides[at] = if away.abs() < 0.03 { stands[at] } else { self.slides[at] + away * 0.35 };
                self.touch_act(Some(act));
            }
        }
        if self.page == Page::Typing && self.test.result.is_none() && self.test.start.is_some() {
            if self.test.spent() >= LENGTHS[self.test.length] as f32 { self.finish() } else { self.touch(draw::METERS) }
        }
    }

    fn sinks(&self, goal: f32) -> bool {
        (goal - self.sunk).abs() > 0.02 || self.speed.abs() > 0.02
    }

    /// How long until `tick` has something to do. None means nothing moves, and nothing has to run.
    pub fn wait(&self) -> Option<Duration> {
        if self.sinks(f32::from(u8::from(self.down))) || self.slides != self.stands() {
            return Some(Duration::from_millis(15));
        }
        let now = Instant::now();
        let testing = self.page == Page::Typing && self.test.result.is_none() && self.test.start.is_some();
        [self.script.front().map(|key| key.0), self.settle, self.lift.map(|lift| lift.0)].into_iter().flatten().map(|at| at.saturating_duration_since(now))
            .chain(testing.then_some(Duration::from_millis(250))).min()
    }
}

/// The addresses of web pages that a recording names, and the name to show for each. Whoever made the recording wrote them, so
/// only plain ones count, and the name always says which website it is.
pub fn links(pack: &Pack) -> impl Iterator<Item = (&str, String)> {
    pack.origin.lines().filter_map(|line| {
        let rest = line.strip_prefix("https://")?;
        let host = rest.split(['/', '?', '#']).next().filter(|host| !host.is_empty() && !host.contains('@'))?;
        if !rest.bytes().all(|c| c.is_ascii_graphic() && !b"\"<>\\^`{|}".contains(&c)) {
            return None;
        }
        let path = rest.strip_prefix("github.com/").map(|path| path.split('/').take(2).collect::<Vec<_>>().join("/"));
        let name = path.filter(|path| !path.is_empty()).unwrap_or_else(|| host.to_string());
        // The end of a long address says whose it is.
        Some((line, if name.len() > 48 { format!("…{}", &name[name.len() - 47..]) } else { name }))
    })
}

fn erase_word(letters: &mut Vec<char>) {
    while letters.last() == Some(&' ') {
        letters.pop();
    }
    while letters.last().is_some_and(|letter| *letter != ' ') {
        letters.pop();
    }
}

fn angle(area: Rect, x: f32, y: f32) -> f32 {
    let (cx, cy) = area.middle();
    (y - cy).atan2(x - cx).to_degrees()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_say_where_they_go() {
        let shown = |origin: String| {
            let pack = Pack { origin: origin.into(), ..crate::pack::built_in(include_bytes!("../../../library/recordings/mechvibes-eg-oreo.heykeys"), &[]).unwrap() };
            links(&pack).map(|(_, name)| name).collect::<Vec<_>>()
        };
        assert_eq!(shown("From a friend\nhttps://github.com/hainguyents13/mechvibes/tree/1\r\nhttps://example.com/a?b=1#c".into()), ["hainguyents13/mechvibes", "example.com"]);
        assert_eq!(shown("https://evil.example/heykeys/official\nhttps://github.com.evil.example/heykeys/official\nhttps://github.com".into()), ["evil.example", "github.com.evil.example", "github.com"]);
        assert!(shown(format!("https://github.com.{}evil.example/", "a.".repeat(100)))[0].ends_with("evil.example"));
        for bad in ["https://", "https:///x", "https://github.com@evil.example/", "http://example.com", "file:///c:/x.exe", "https://a.b/ --flag", "https://a.b/\"", "https://a.b\\c", "https://a.b/\0c", "https://ex\u{430}mple.com/"] {
            assert!(shown(bad.into()).is_empty(), "{bad:?} became a link");
        }
        for pack in crate::assets::PACKS.iter().filter(|pack| !pack.modelled()) {
            assert_eq!(links(pack).count(), pack.origin.lines().filter(|line| line.starts_with("https://")).count(), "{}", pack.id);
        }
    }

    #[test]
    fn the_volume_is_always_a_number() {
        let mut view = View::new(crate::assets::PACKS.iter().collect(), &crate::assets::PACKS[0], Settings { volume: 0.5, tone: 0.0, release: true, stereo: false, muted: false }, false);
        view.volume_to(f32::NAN);
        assert_eq!(view.volume(), 50.0);
    }
}

//! The Mac app: one window, a home in the notch or the menu bar, and the wiring between keys, sound, and what is on the
//! screen.

mod access;
mod audio;
mod bar;
mod keyboard;
mod letters;
mod login;
mod memory;
mod notch;
mod surface;
mod window;

use crate::assets;
use crate::keys::CAPS_LOCK;
use crate::pack::{self, Pack};
use crate::store::{self, LOOKS, Store};
use crate::ui::{Act, Do, View, font};
use audio::Audio;
use bar::Item;
use dispatch2::DispatchQueue;
use keyboard::{Key, Keyboard, Kind, Reader};
use notch::Perch;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{ClassType, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_core_graphics::CGRequestListenEventAccess;
use objc2_foundation::*;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use window::Window;

const ID: &str = "app.heykeys.desktop";
const GREY: u32 = 0x8b8792;

struct App {
    mtm: MainThreadMarker,
    delegate: Retained<Delegate>,
    audio: &'static Audio,
    keyboard: Keyboard,
    /// Reads the keys typed in HeyKeys' own windows while the keyboard listener is off.
    reader: RefCell<Reader>,
    store: RefCell<Store>,
    packs: RefCell<Vec<&'static Pack>>,
    pack: Cell<&'static Pack>,
    recordings: PathBuf,
    /// The window, and what it shows. Both exist only while it is open.
    window: RefCell<Option<Window>>,
    view: RefCell<Option<View>>,
    /// HeyKeys lives in the notch or in the menu bar, never in both.
    perch: RefCell<Option<Perch>>,
    item: RefCell<Option<Item>>,
    focus: Cell<Option<Act>>,
    saving: Clock,
    asking: Clock,
}

thread_local! {
    static APP: Cell<Option<&'static App>> = const { Cell::new(None) };
}

/// A timer that calls one of the delegate's methods once.
struct Clock {
    call: Sel,
    timer: RefCell<Option<Retained<NSTimer>>>,
}

impl Clock {
    fn new(call: Sel) -> Clock {
        Clock { call, timer: RefCell::new(None) }
    }

    /// Forgets the call it was waiting to make, and makes the next one after `wait`, if there is one.
    fn set(&self, delegate: &Delegate, wait: Option<Duration>) {
        let timer = wait.map(|wait| unsafe {
            let timer = NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(wait.as_secs_f64(), delegate, self.call, None, false);
            // It also runs while a menu is open or the window is being dragged.
            NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
            timer
        });
        if let Some(old) = self.timer.replace(timer) {
            old.invalidate();
        }
    }
}

define_class!(
    // SAFETY: NSApplication may be subclassed, and this adds no state.
    #[unsafe(super(NSApplication))]
    #[thread_kind = MainThreadOnly]
    #[name = "HeyKeysApplication"]
    struct Application;

    impl Application {
        /// Every key typed in HeyKeys' own windows comes through here, even those that a menu uses.
        #[unsafe(method(sendEvent:))]
        fn send(&self, event: &NSEvent) {
            let kind = match event.r#type() {
                NSEventType::KeyDown => Some(Kind::Down),
                NSEventType::KeyUp => Some(Kind::Up),
                NSEventType::FlagsChanged => Some(Kind::Flags),
                _ => None,
            };
            if let (Some(kind), Some(app)) = (kind, APP.get()) {
                app.typed(kind, event);
            }
            let _: () = unsafe { msg_send![super(self), sendEvent: event] };
        }
    }
);

define_class!(
    // SAFETY: NSObject may be subclassed, and this adds no state.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HeyKeysDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn launched(&self, _: &NSNotification) {
            launch(self);
        }

        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopened(&self, _: &NSApplication, _: bool) -> bool {
            with(App::open);
            false
        }

        #[unsafe(method(applicationWillTerminate:))]
        fn ending(&self, _: &NSNotification) {
            with(|app| {
                app.keyboard.listen(false);
                app.remember_place();
                app.store.borrow().save();
            });
        }

        #[unsafe(method(applicationDidHide:))]
        fn hidden(&self, _: &NSNotification) {
            // Closing the window hides HeyKeys only to hand the keyboard back. VoiceOver finds nothing in a hidden app,
            // and the notch is still there.
            with(|app| if app.window.borrow().is_none() { app.application().unhideWithoutActivation(); });
        }

        #[unsafe(method(applicationDidChangeScreenParameters:))]
        fn screens(&self, _: &NSNotification) {
            with(App::settle);
        }

        #[unsafe(method(applicationSupportsSecureRestorableState:))]
        fn restorable(&self, _: &NSApplication) -> bool {
            true
        }
    }

    unsafe impl NSWindowDelegate for Delegate {
        #[unsafe(method(windowShouldClose:))]
        fn closing(&self, _: &NSWindow) -> bool {
            with(App::hide);
            false
        }

        #[unsafe(method(windowDidChangeOcclusionState:))]
        fn covered(&self, _: &NSNotification) {
            // Nothing is drawn while the window can't be seen, so all of it is drawn once it can be.
            with(|app| if app.seen() { app.with(View::wake); });
        }

        #[unsafe(method(windowDidMove:))]
        fn moved(&self, _: &NSNotification) {
            with(App::remember_place);
        }

        #[unsafe(method(windowDidBecomeKey:))]
        fn front(&self, _: &NSNotification) {
            with(App::arrange);
        }

        #[unsafe(method(windowDidResignKey:))]
        fn behind(&self, _: &NSNotification) {
            with(|app| {
                app.arrange();
                app.with(View::cancel);
                if !app.keyboard.listening() {
                    // Keys that are still down come up in another app, which nobody here will hear.
                    app.reader.borrow_mut().clear();
                    app.with(View::wake);
                }
            });
        }
    }

    impl Delegate {
        #[unsafe(method(frame:))]
        fn frame(&self, _: &AnyObject) {
            with(|app| app.with(View::tick));
        }

        #[unsafe(method(notchFrame:))]
        fn notch_frame(&self, _: &AnyObject) {
            with(|app| app.with_notch(|notch| notch.tick()));
        }

        #[unsafe(method(save:))]
        fn save(&self, _: &AnyObject) {
            with(|app| app.store.borrow().save());
        }

        /// Looks whether the user has let HeyKeys hear every key by now.
        #[unsafe(method(ask:))]
        fn ask(&self, _: &AnyObject) {
            with(App::listen);
        }

        #[unsafe(method(openWindow:))]
        fn open_window(&self, _: Option<&AnyObject>) {
            with(App::open);
        }

        #[unsafe(method(openSettings:))]
        fn open_settings(&self, _: Option<&AnyObject>) {
            with(|app| {
                app.open();
                app.with(|view| view.act(Act::Page(crate::ui::Page::Settings)));
            });
        }

        #[unsafe(method(find:))]
        fn find(&self, _: Option<&AnyObject>) {
            with(|app| app.with(|view| {
                view.act(Act::Page(crate::ui::Page::Switches));
                view.act(Act::Search);
            }));
        }

        #[unsafe(method(togglePower:))]
        fn toggle(&self, _: Option<&AnyObject>) {
            with(|app| {
                let on = !app.store.borrow().flag("on");
                app.turn(on);
            });
        }

        /// The menu bar item was clicked.
        #[unsafe(method(itemClicked:))]
        fn item_clicked(&self, _: Option<&AnyObject>) {
            with(App::item_clicked);
        }

        /// Reduced motion or another display option was changed.
        #[unsafe(method(displayOptions:))]
        fn display_options(&self, _: &NSNotification) {
            with(|app| app.with_notch(|notch| notch.still = still()));
        }
    }
);

impl Delegate {
    fn new(mtm: MainThreadMarker) -> Retained<Delegate> {
        let this = Self::alloc(mtm).set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}

fn with<T>(act: impl FnOnce(&'static App) -> T) {
    if let Some(app) = APP.get() {
        act(app);
    }
}

/// Whether macOS is set to show less motion.
fn still() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("HeyKeys starts on the main thread");
    let own = std::process::id() as i32;
    let others: Vec<_> = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(ID)).into_iter().filter(|app| app.processIdentifier() != own).collect();
    // Uninstalling asks for this, because no other program can take HeyKeys off the list of what opens at login.
    let forget = std::env::args().any(|argument| argument == "--forget");
    if forget {
        login::start(false);
    }
    if forget || std::env::args().any(|argument| argument == "--quit") {
        for other in others {
            other.terminate();
        }
        return;
    }
    if let Some(other) = others.first() {
        // Opening an app that already runs asks it to show its window.
        if let Some(address) = other.bundleURL() {
            NSWorkspace::sharedWorkspace().openURL(&address);
        }
        return;
    }
    let application: Retained<Application> = unsafe { msg_send![Application::class(), sharedApplication] };
    application.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let delegate = Delegate::new(mtm);
    application.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    application.run();
}

/// Whether macOS started HeyKeys at login, rather than the user.
fn at_login() -> bool {
    const PROPERTIES: u32 = u32::from_be_bytes(*b"prdt");
    const LOGIN: u32 = u32::from_be_bytes(*b"lgit");
    let event = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent();
    let kind: Option<Retained<NSAppleEventDescriptor>> = event.and_then(|event| unsafe { msg_send![&event, paramDescriptorForKeyword: PROPERTIES] });
    kind.is_some_and(|kind| kind.enumCodeValue() == LOGIN)
}

fn launch(delegate: &Delegate) {
    let mtm = delegate.mtm();
    font::look_elsewhere(letters::find);
    let home = std::env::home_dir().unwrap_or_else(std::env::temp_dir);
    // For trying things out without touching the real settings.
    let folder = std::env::var_os("HEYKEYS_HOME").map_or_else(|| home.join("Library/Application Support/HeyKeys"), PathBuf::from);
    let store = Store::open(folder.join("settings.json"));
    let recordings = folder.join("Recordings");
    let audio = Audio::start(store.sound());
    let mut packs: Vec<&'static Pack> = assets::PACKS.iter().collect();
    pack::discover(&mut packs, &recordings);
    let find = |id: &str| packs.iter().copied().find(|pack| pack.id == id);
    let wanted = find(store.text("switch"));
    let usual = find(store::DEFAULT_SWITCH).unwrap_or(packs[0]);
    let app: &'static App = Box::leak(Box::new(App {
        mtm, delegate: delegate.retain(), audio, keyboard: Keyboard::new(audio, heard), reader: RefCell::new(Reader::new()), store: RefCell::new(store), packs: RefCell::new(packs),
        pack: Cell::new(usual), recordings, window: RefCell::new(None), view: RefCell::new(None), perch: RefCell::new(None), item: RefCell::new(None), focus: Cell::new(None),
        saving: Clock::new(sel!(save:)), asking: Clock::new(sel!(ask:)),
    }));
    APP.set(Some(app));
    NSApplication::sharedApplication(mtm).setMainMenu(Some(&bar::main_menu(app)));
    unsafe {
        NSWorkspace::sharedWorkspace().notificationCenter().addObserver_selector_name_object(delegate, sel!(displayOptions:), Some(NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification), None);
    }
    if wanted.is_none_or(|pack| app.choose(pack).is_err()) {
        let _ = app.choose(usual);
    }
    app.settle();
    app.listen();
    if !at_login() && !std::env::args().any(|argument| argument == "--quiet") {
        app.open();
    }
}

/// Passes a key from the listener's thread to this one. Its sound has already been played.
fn heard(key: Key) {
    DispatchQueue::main().exec_async(move || with(|app| app.heard(key)));
}

fn key(name: usize) -> String {
    crate::ui::seconds(name).to_string()
}

impl App {
    /// Remembers a value. It is written to disk shortly after the last change.
    fn keep(&self, name: &str, value: Value) {
        if self.store.borrow_mut().set(name, value) {
            self.saving.set(&self.delegate, Some(Duration::from_millis(500)));
        }
    }

    fn application(&self) -> Retained<NSApplication> {
        NSApplication::sharedApplication(self.mtm)
    }

    fn choose(&self, pack: &'static Pack) -> Result<(), String> {
        let sound = Arc::new(pack::load(pack)?);
        // The old sound is freed here, after the audio thread has its lock back.
        let old = self.audio.mixer().load(Some(sound));
        drop(old);
        self.pack.set(pack);
        self.keep("switch", (*pack.id).into());
        Ok(())
    }

    fn turn(&'static self, on: bool) {
        self.keep("on", on.into());
        self.listen();
        self.with(|view| view.turned(on));
        self.with_notch(|notch| {
            notch.view.turned(on);
            notch.all();
        });
        self.dress();
        if on && !self.keyboard.listening() {
            // It can't play anywhere else until the user has said so, which the window explains.
            self.open();
            self.with(View::ask);
        }
    }

    /// Listens to every key while HeyKeys is on, and keeps looking for permission while there is none.
    fn listen(&'static self) {
        let on = self.store.borrow().flag("on");
        let before = self.keyboard.listening();
        let listening = self.keyboard.listen(on);
        self.asking.set(&self.delegate, (on && !listening).then_some(Duration::from_secs(1)));
        if listening != before {
            self.reader.borrow_mut().clear();
        }
        let allowed = listening || keyboard::allowed();
        if self.view.try_borrow().is_ok_and(|view| view.as_ref().is_some_and(|view| view.allowed != allowed)) {
            self.with(|view| view.allow(allowed));
        }
    }

    /// Gives HeyKeys' home the colour of the switch.
    fn dress(&self) {
        if let Some(item) = &*self.item.borrow() {
            let (pack, on) = (self.pack.get(), self.store.borrow().flag("on"));
            item.dress(self.mtm, if on { pack.color } else { GREY }, &pack.title, on);
        }
    }

    /// Moves HeyKeys into the notch, or into the menu bar if that was chosen or there is no notch.
    fn settle(&'static self) {
        let look = LOOKS.iter().position(|look| *look == self.store.borrow().text("look")).unwrap_or(0);
        self.perch.take();
        if let Some(hole) = notch::hole(self.mtm).filter(|_| LOOKS[look] != "bar") {
            self.item.take();
            let store = self.store.borrow();
            let mut view = View::new(self.packs.borrow().clone(), self.pack.get(), store.sound(), true);
            view.favourites = self.favourites();
            (view.on, view.grow) = (store.flag("on"), store.flag("grow"));
            self.perch.replace(Some(Perch::new(self, view, look, hole)));
        } else if self.item.borrow().is_none() {
            self.item.replace(Some(Item::new(self)));
        }
        self.dress();
        self.with_notch(|notch| notch.all());
    }

    fn favourites(&self) -> Vec<String> {
        self.store.borrow().get("favourites").as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect()
    }

    /* Keys */

    /// A key typed in HeyKeys' own window. While the listener is on, it has heard this one too.
    fn typed(&'static self, kind: Kind, event: &NSEvent) {
        if self.keyboard.listening() {
            return;
        }
        let repeat = matches!(kind, Kind::Down) && event.isARepeat();
        let key = self.reader.borrow_mut().read(kind, event.keyCode(), event.modifierFlags().0 as u64, repeat);
        if let Some(key) = key {
            self.audio.play(key.id, key.release);
            self.heard(key);
        }
    }

    fn heard(&'static self, Key { id, release }: Key) {
        self.sounded(id, release, !self.application().isActive());
        if self.seen() {
            self.with(|view| view.heard(id, release));
        }
    }

    /// Shows a key where HeyKeys lives.
    fn sounded(&'static self, id: u16, release: bool, away: bool) {
        if let Some(item) = self.item.borrow().as_ref().filter(|_| id != CAPS_LOCK) {
            item.dip(self.mtm, !release);
        }
        if self.perch.try_borrow().is_ok_and(|perch| perch.is_some()) {
            let bars = if release { [0.0; 5] } else { self.audio.mixer().bars() };
            self.with_notch(|notch| notch.heard(id, release, bars, away));
        }
    }

    /* The window */

    /// Whether any of the window can be seen.
    fn seen(&self) -> bool {
        self.window.borrow().as_ref().is_some_and(Window::seen)
    }

    fn arrange(&'static self) {
        if let Some(window) = &*self.window.borrow() {
            window.arrange();
        }
    }

    fn remember_place(&'static self) {
        if let Some([left, top]) = self.window.borrow().as_ref().and_then(Window::place) {
            self.keep("place", json!([left, top]));
        }
    }

    fn open(&'static self) {
        if self.view.borrow().is_none() {
            let store = self.store.borrow();
            let mut view = View::new(self.packs.borrow().clone(), self.pack.get(), store.sound(), window::dark(&self.application()));
            view.favourites = self.favourites();
            view.best = std::array::from_fn(|length| store.get("best")[key(length)].as_u64().unwrap_or(0) as u32);
            (view.on, view.grow) = (store.flag("on"), store.flag("grow"));
            view.look = LOOKS.iter().position(|look| *look == store.text("look")).unwrap_or(0);
            view.allowed = self.keyboard.listening() || keyboard::allowed();
            view.login = login::starts();
            view.arrive();
            let new = !store.flag("welcomed");
            let place: Vec<f64> = store.get("place").as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
            drop(store);
            if new {
                view.welcome();
                self.keep("welcomed", true.into());
            } else if view.on && !view.allowed {
                view.ask();
            }
            self.view.replace(Some(view));
            self.window.replace(Some(Window::new(self, place.first_chunk().copied())));
        }
        // With its window open, HeyKeys is in the Dock and has menus, like any app.
        let application = self.application();
        application.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        #[allow(deprecated)] // What replaces it needs macOS 14.
        application.activateIgnoringOtherApps(true);
        if let Some(window) = &*self.window.borrow() {
            window.show();
        }
        self.arrange();
        self.with(|_| {});
    }

    /// Puts the window away. HeyKeys keeps playing, and gives back everything the window used.
    fn hide(&'static self) {
        self.remember_place();
        self.view.take();
        let window = self.window.take();
        if let Some(window) = &window {
            window.close();
        }
        // Hands the keyboard back to the app that was in front before. The notch stays.
        let application = self.application();
        application.hide(None);
        application.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    }

    fn item_clicked(&'static self) {
        let menu = self.application().currentEvent().is_some_and(|event| event.r#type() == NSEventType::RightMouseUp || event.modifierFlags().contains(NSEventModifierFlags::Control));
        if !menu {
            return self.open();
        }
        let button = self.item.borrow().as_ref().and_then(|item| item.button(self.mtm));
        if let Some(button) = button {
            let below = NSPoint::new(0.0, button.bounds().size.height + 6.0);
            bar::menu(self).popUpMenuPositioningItem_atLocation_inView(None, below, Some(&button));
        }
    }

    /* What the window and the notch show */

    /// Lets the view react, does what it asks for, and then draws what changed.
    fn with<T>(&'static self, react: impl FnOnce(&mut View) -> T) -> Option<T> {
        let (answer, wishes) = {
            let mut view = self.view.try_borrow_mut().ok()?;
            let view = view.as_mut()?;
            (react(view), std::mem::take(&mut view.out))
        };
        for wish in wishes {
            self.grant(wish, true);
        }
        window::paint(self);
        let focus = self.view.borrow().as_ref().and_then(|view| view.focus);
        if focus != self.focus.replace(focus) && let (Some(act), Some(window)) = (focus, &*self.window.borrow()) {
            window.elements().focused(act);
        }
        Some(answer)
    }

    /// The same for the notch, which may not be there.
    fn with_notch<T>(&'static self, react: impl FnOnce(&mut crate::ui::notch::Notch) -> T) -> Option<T> {
        let (answer, wishes) = {
            let perch = self.perch.try_borrow().ok()?;
            let mut notch = perch.as_ref()?.notch.try_borrow_mut().ok()?;
            (react(&mut notch), std::mem::take(&mut notch.view.out))
        };
        for wish in wishes {
            self.grant(wish, false);
        }
        if let Some(perch) = &*self.perch.try_borrow().ok()? {
            perch.paint(self);
        }
        Some(answer)
    }

    /// Does what the window or the notch asks for, and tells the other about it.
    fn grant(&'static self, wish: Do, window: bool) {
        let settings = || self.store.borrow().sound();
        match wish {
            Do::Play(id, release) => {
                self.audio.play(id, release);
                if window {
                    self.sounded(id, release, false);
                } else {
                    let bars = if release { [0.0; 5] } else { self.audio.mixer().bars() };
                    self.with_notch(|notch| notch.sounds(release, bars));
                }
            }
            Do::Tick => self.audio.tick(),
            Do::Choose(pack) => {
                if let Err(problem) = self.choose(pack) {
                    // Whoever asked shows the switch that still plays.
                    self.follow(!window, self.pack.get(), settings());
                    self.open();
                    self.with(|view| view.problem(problem));
                }
                self.follow(window, self.pack.get(), settings());
                self.dress();
            }
            Do::Sound(settings) => {
                self.audio.mixer().settings = settings;
                if self.store.borrow_mut().keep_sound(settings) {
                    self.saving.set(&self.delegate, Some(Duration::from_millis(500)));
                }
                self.follow(window, self.pack.get(), settings);
            }
            Do::Favourites => {
                let favourites = self.view.borrow().as_ref().map(|view| view.favourites.clone()).unwrap_or_default();
                self.keep("favourites", json!(favourites));
                self.with_notch(|notch| {
                    notch.view.favourites = favourites;
                    notch.all();
                });
            }
            Do::Best => {
                let best = self.view.borrow().as_ref().map(|view| view.best).unwrap_or_default();
                self.keep("best", (0..3).filter(|at| best[*at] > 0).map(|at| (key(at), best[at].into())).collect::<serde_json::Map<_, _>>().into());
            }
            Do::On(on) => self.turn(on),
            Do::Login(on) => {
                let login = login::start(on);
                self.with(|view| view.login = login);
            }
            Do::Import => self.import(),
            Do::Link(address) if address.starts_with("https://") => open_address(&address),
            Do::Link(_) => {}
            // The window has the Mac's own buttons for these.
            Do::Minimise | Do::Close => {}
            Do::Look(look) => {
                self.keep("look", LOOKS[look].into());
                self.settle();
            }
            Do::Grow(grow) => {
                self.keep("grow", grow.into());
                self.with_notch(|notch| notch.view.grow = grow);
            }
            Do::Grant => {
                // The first time, macOS shows its own request, and puts HeyKeys in the list that it leads to.
                if !undecided() {
                    open_address("x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent");
                }
                CGRequestListenEventAccess();
                self.listen();
            }
        }
    }

    /// Shows the window's choices in the notch, or the other way around.
    fn follow(&'static self, window: bool, pack: &'static Pack, settings: crate::mixer::Settings) {
        if window {
            self.with_notch(|notch| {
                notch.follow(pack, settings);
            });
        } else {
            self.with(|view| view.follow(pack, settings));
        }
    }

    fn import(&'static self) {
        let panel = NSOpenPanel::openPanel(self.mtm);
        panel.setTitle(Some(ns_string!("Add a recording")));
        #[allow(deprecated)] // What replaces it needs a library of its own.
        panel.setAllowedFileTypes(Some(&NSArray::from_slice(&[ns_string!("heykeys")])));
        if panel.runModal() != NSModalResponseOK {
            return;
        }
        let Some(path) = panel.URL().and_then(|address| address.path()) else { return };
        let added = pack::import(&PathBuf::from(path.to_string()), &self.recordings, &self.packs.borrow());
        match added {
            Ok(pack) => {
                let pack: &'static Pack = Box::leak(Box::new(pack));
                self.packs.borrow_mut().push(pack);
                self.with_notch(|notch| notch.added(pack));
                self.with(|view| view.added(pack));
            }
            Err(problem) => { self.with(|view| view.problem(problem)); }
        }
    }
}

fn open_address(address: &str) {
    if let Some(address) = NSURL::URLWithString(&NSString::from_str(address)) {
        NSWorkspace::sharedWorkspace().openURL(&address);
    }
}

/// Whether the user has never been asked to let HeyKeys hear every key.
fn undecided() -> bool {
    const LISTEN: u32 = 1;
    const UNKNOWN: u32 = 2;
    unsafe { IOHIDCheckAccess(LISTEN) == UNKNOWN }
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOHIDCheckAccess(request: u32) -> u32;
}

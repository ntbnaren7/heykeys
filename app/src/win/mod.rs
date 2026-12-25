//! The Windows app: one window, a tray icon, and the wiring between keys, sound, and what is on the screen.

mod access;
mod audio;
mod keyboard;
mod letters;
mod registry;
mod tray;

use crate::assets;
use crate::pack::{self, Pack};
use crate::store::{self, Store};
use crate::ui::paint::{Canvas, Rect, rect};
use crate::ui::{Act, Do, Press, SIZE, View, font};
use audio::Audio;
use keyboard::Keyboard;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use tray::{CLICKED, Icon, Tray, keycap};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, SetProcessWorkingSetSize};
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, w};

const CLASS: PCWSTR = w!("HeyKeys.Window");
const HEARD: u32 = WM_APP + 1; // A key: its ID, and whether it was released.
const IMPORT: u32 = WM_APP + 2;
const OPEN: u32 = WM_APP + 3; // From a second copy of HeyKeys, which then ends.
const QUIT: u32 = WM_APP + 4; // From the heykeys command.
const SAVE: usize = 1; // Timers.
const FRAME: usize = 2;
const GREY: u32 = 0x8b8792;
const SPREAD: f32 = 0.42; // Seconds for a new colour to cover the window.

/// A picture of the window in its new colour, on its way over the old one.
struct Spread {
    picture: Canvas,
    from: (i32, i32),
    start: Instant,
}

struct App {
    window: HWND,
    audio: &'static Audio,
    keyboard: Keyboard,
    store: RefCell<Store>,
    packs: RefCell<Vec<&'static Pack>>,
    pack: Cell<&'static Pack>,
    recordings: PathBuf,
    /// What the window shows. It exists only while the window is open.
    view: RefCell<Option<View>>,
    spread: RefCell<Option<Spread>>,
    scale: Cell<f32>,
    active: Cell<bool>,
    focus: Cell<Option<Act>>,
    tray: Tray,
    icons: RefCell<Vec<Icon>>,
    taskbar: u32,
}

thread_local! {
    static APP: Cell<Option<&'static App>> = const { Cell::new(None) };
}

/// Before 0.3.2 the heykeys command found PowerShell by its name alone, so it could run one that somebody had put in the
/// current folder. An update is done by the old script, which writes the old command again, so the new app corrects it.
fn mend() {
    let Some(command) = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("bin").join("heykeys.cmd"))) else { return };
    let Ok(before) = std::fs::read_to_string(&command) else { return };
    let after = mended(&before);
    if after != before {
        let _ = std::fs::write(command, after);
    }
}

fn mended(command: &str) -> String {
    command.replace("2>nul & powershell -NoProfile", r#"2>nul & "%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile"#)
}

pub fn run() {
    unsafe {
        // Libraries come only from Windows itself, never from the folder that HeyKeys was downloaded to.
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
        if std::env::args().any(|argument| argument == "--quit") {
            // How the heykeys command closes the copy that is running.
            if let Ok(window) = FindWindowW(CLASS, None) {
                let _ = PostMessageW(Some(window), QUIT, WPARAM(0), LPARAM(0));
            }
            return;
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // The name the earlier app used, so the two never play over each other.
        let instance = CreateMutexW(None, true, w!("Local\\HeyKeys.Desktop"));
        if instance.is_err() {
            return tell("HeyKeys is already running as an administrator. Quit it from its tray icon, then start this one.");
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            match FindWindowW(CLASS, None) {
                Ok(window) => {
                    let mut process = 0;
                    GetWindowThreadProcessId(window, Some(&mut process));
                    let _ = AllowSetForegroundWindow(process);
                    let _ = PostMessageW(Some(window), OPEN, WPARAM(0), LPARAM(0));
                }
                Err(_) => tell("An earlier version of HeyKeys is running. Quit it from its tray icon, then start this one."),
            }
            return;
        }
        mend();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        font::look_elsewhere(letters::find);

        let module = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: module.into(), lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&class);
        // A title bar it never shows is what gives the window its shadow, its round corners, and its place in the taskbar.
        let looks = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let window = CreateWindowExW(Default::default(), CLASS, w!("HeyKeys"), looks, CW_USEDEFAULT, CW_USEDEFAULT, 0, 0, None, None, Some(module.into()), None);
        let Ok(window) = window else { return tell("Windows could not make a window for HeyKeys.") };

        let folder = std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from).join("HeyKeys");
        let store = Store::open(folder.join("settings.json"));
        let recordings = folder.join("Recordings");
        let audio = Audio::start(store.sound());
        let on = store.flag("on");
        let mut packs: Vec<&'static Pack> = assets::PACKS.iter().collect();
        pack::discover(&mut packs, &recordings);
        let find = |id: &str| packs.iter().copied().find(|pack| pack.id == id);
        let wanted = find(store.text("switch"));
        let usual = find(store::DEFAULT_SWITCH).unwrap_or(packs[0]);
        let app: &'static App = Box::leak(Box::new(App {
            window, audio, keyboard: Keyboard::start(audio, window), store: RefCell::new(store), packs: RefCell::new(packs), pack: Cell::new(usual), recordings,
            view: RefCell::new(None), spread: RefCell::new(None), scale: Cell::new(1.0), active: Cell::new(false), focus: Cell::new(None), tray: Tray::new(window), icons: RefCell::default(),
            taskbar: RegisterWindowMessageW(w!("TaskbarCreated")),
        }));
        APP.set(Some(app));
        if wanted.is_none_or(|pack| app.choose(pack).is_err()) {
            let _ = app.choose(usual);
        }
        app.keyboard.listen(on);
        app.dress();
        if std::env::args().any(|argument| argument == "--quiet") { app.settle() } else { app.open() }

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        app.tray.remove();
        app.store.borrow().save();
        drop(instance);
    }
}

fn tell(text: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("HeyKeys"), MB_OK | MB_ICONINFORMATION) };
}

fn key(name: usize) -> String {
    crate::ui::seconds(name).to_string()
}

impl App {
    /// Remembers a value. It is written to disk shortly after the last change.
    fn keep(&self, name: &str, value: Value) {
        if self.store.borrow_mut().set(name, value) {
            unsafe { SetTimer(Some(self.window), SAVE, 500, None) };
        }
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

    fn turn(&self, on: bool) {
        self.keep("on", on.into());
        self.listen();
        self.dress();
    }

    /// While paused, HeyKeys hears keys only in its own window.
    fn listen(&self) {
        self.keyboard.listen(self.store.borrow().flag("on") || self.active.get());
    }

    /// Gives the tray icon and the window's icon the colour of the switch.
    fn dress(&self) {
        let (pack, on) = (self.pack.get(), self.store.borrow().flag("on"));
        let tip = if on { format!("HeyKeys, {}", pack.title) } else { "HeyKeys, paused".to_string() };
        self.tray.dress(if on { pack.color } else { GREY }, &tip);
        let icons = unsafe {
            let dpi = GetDpiForWindow(self.window);
            [(SM_CXSMICON, ICON_SMALL), (SM_CXICON, ICON_BIG)].map(|(metric, kind)| {
                let icon = keycap(GetSystemMetricsForDpi(metric, dpi), pack.color, false);
                SendMessageW(self.window, WM_SETICON, Some(WPARAM(kind as usize)), Some(LPARAM(icon.0.0 as isize)));
                icon
            })
        };
        self.icons.replace(icons.into());
    }

    /* The window */

    fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.window).as_bool() && !IsIconic(self.window).as_bool() }
    }

    /// The window's size on this screen. Where the design wouldn't fit, all of it shrinks.
    fn measure(&self, screen: HMONITOR) -> (RECT, i32, i32) {
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let (mut dpi, mut same) = (96, 96);
        unsafe {
            let _ = GetMonitorInfoW(screen, &mut info);
            let _ = GetDpiForMonitor(screen, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
        }
        let work = info.rcWork;
        let fit = |room: i32, size: f32| room as f32 * 0.96 / size;
        let scale = (dpi as f32 / 96.0).min(fit(work.right - work.left, SIZE.0)).min(fit(work.bottom - work.top, SIZE.1));
        self.scale.set(scale);
        (work, (SIZE.0 * scale).round() as i32, (SIZE.1 * scale).round() as i32)
    }

    /// Puts the window where it was last time, or in the middle of the screen.
    fn place(&self) {
        let place: Vec<i32> = self.store.borrow().get("place").as_array().into_iter().flatten().filter_map(|side| Some(side.as_i64()? as i32)).collect();
        unsafe {
            let corner = place.first_chunk::<2>().map(|[left, top]| POINT { x: *left, y: *top });
            let screen = MonitorFromPoint(corner.map_or(POINT::default(), |at| POINT { x: at.x.saturating_add(60), y: at.y.saturating_add(30) }), MONITOR_DEFAULTTOPRIMARY);
            let (work, width, height) = self.measure(screen);
            let (left, top) = corner.map_or(((work.left + work.right - width) / 2, (work.top + work.bottom - height) / 2), |at| {
                (at.x.min(work.right - width).max(work.left), at.y.min(work.bottom - height).max(work.top))
            });
            let _ = SetWindowPos(self.window, None, left, top, width, height, SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
    }

    fn remember_place(&self) {
        let mut area = RECT::default();
        if self.visible() && unsafe { GetWindowRect(self.window, &mut area) }.is_ok() {
            self.keep("place", json!([area.left, area.top]));
        }
    }

    fn open(&'static self) {
        if self.view.borrow().is_none() {
            let store = self.store.borrow();
            let mut view = View::new(self.packs.borrow().clone(), self.pack.get(), store.sound(), registry::dark());
            view.favourites = store.get("favourites").as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
            view.best = std::array::from_fn(|length| store.get("best")[key(length)].as_u64().unwrap_or(0) as u32);
            view.on = store.flag("on");
            view.login = registry::starts_with_windows();
            view.arrive();
            let new = !store.flag("welcomed");
            drop(store);
            if new {
                view.welcome();
                self.keep("welcomed", true.into());
            }
            self.view.replace(Some(view));
        }
        unsafe {
            if !IsWindowVisible(self.window).as_bool() {
                // A minimised window already knows its place.
                if !IsIconic(self.window).as_bool() {
                    self.place();
                }
                self.shade();
            }
            let _ = ShowWindow(self.window, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(self.window);
        }
        self.paint();
    }

    /// Puts the window away. HeyKeys keeps playing from the tray, and gives back everything the window used.
    fn hide(&self) {
        self.remember_place();
        let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
        self.spread.take();
        self.view.take();
        let _ = unsafe { KillTimer(Some(self.window), FRAME) };
        self.settle();
        if !self.store.borrow().flag("told") {
            self.keep("told", true.into());
            self.tray.say("HeyKeys is still playing", "Click its keycap by the clock to open it again, or right-click it to quit.");
        }
    }

    /// Hands memory that was only needed for a moment back to Windows.
    fn settle(&self) {
        let _ = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
    }

    /// The window's edge follows the light or dark setting.
    fn shade(&self) {
        let dark = BOOL::from(registry::dark());
        let round = DWMWCP_ROUND;
        unsafe {
            let _ = DwmSetWindowAttribute(self.window, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), size_of::<BOOL>() as u32);
            let _ = DwmSetWindowAttribute(self.window, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), size_of_val(&round) as u32);
            let _ = DwmExtendFrameIntoClientArea(self.window, &MARGINS { cyBottomHeight: 1, ..Default::default() });
        }
    }

    /* What the window shows */

    /// Lets the view react, does what it asks for, and then draws what changed.
    fn with<T>(&'static self, react: impl FnOnce(&mut View) -> T) -> Option<T> {
        let (answer, wishes) = {
            let mut view = self.view.try_borrow_mut().ok()?;
            let view = view.as_mut()?;
            (react(view), std::mem::take(&mut view.out))
        };
        for wish in wishes {
            self.grant(wish);
        }
        self.paint();
        let focus = self.view.borrow().as_ref().and_then(|view| view.focus);
        if focus != self.focus.replace(focus) && let Some(act) = focus {
            access::focused(self, act);
        }
        Some(answer)
    }

    fn grant(&'static self, wish: Do) {
        let view = |read: &dyn Fn(&View) -> Value| self.view.borrow().as_ref().map(read).unwrap_or_default();
        match wish {
            Do::Play(id, release) => {
                self.audio.play(id, release);
                self.tray.dip(!release);
            }
            Do::Tick => self.audio.tick(),
            Do::Choose(pack) => {
                if let Err(problem) = self.choose(pack) {
                    let (still, settings) = (self.pack.get(), self.store.borrow().sound());
                    self.with(|view| {
                        view.follow(still, settings);
                        view.problem(problem);
                    });
                }
                self.dress();
            }
            Do::Sound(settings) => {
                self.audio.mixer().settings = settings;
                if self.store.borrow_mut().keep_sound(settings) {
                    unsafe { SetTimer(Some(self.window), SAVE, 500, None) };
                }
            }
            Do::Favourites => self.keep("favourites", view(&|view| json!(view.favourites))),
            Do::Best => self.keep("best", view(&|view| (0..3).filter(|at| view.best[*at] > 0).map(|at| (key(at), view.best[at].into())).collect::<serde_json::Map<_, _>>().into())),
            Do::On(on) => self.turn(on),
            Do::Login(login) => {
                let login = registry::start_with_windows(login);
                self.with(|view| view.login = login);
            }
            // A dialog runs its own message loop, so it waits until this message is done.
            Do::Import => { let _ = unsafe { PostMessageW(Some(self.window), IMPORT, WPARAM(0), LPARAM(0)) }; }
            Do::Link(address) if address.starts_with("https://") => unsafe {
                ShellExecuteW(Some(self.window), w!("open"), &HSTRING::from(address), None, None, SW_SHOWNORMAL);
            },
            Do::Link(_) => {}
            Do::Minimise => { let _ = unsafe { PostMessageW(Some(self.window), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0)) }; }
            Do::Close => self.hide(),
            Do::Look(_) | Do::Grow(_) | Do::Grant => {} // Only a Mac has these.
        }
    }

    fn import(&'static self) {
        let mut path = vec![0u16; 32_768];
        let mut dialog = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32, hwndOwner: self.window, lpstrFilter: w!("HeyKeys recordings\0*.heykeys\0"),
            lpstrTitle: w!("Add a recording"), lpstrFile: PWSTR(path.as_mut_ptr()), nMaxFile: path.len() as u32,
            Flags: OFN_FILEMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR | OFN_EXPLORER, ..Default::default()
        };
        if !unsafe { GetOpenFileNameW(&mut dialog) }.as_bool() {
            return;
        }
        let length = path.iter().position(|unit| *unit == 0).unwrap_or(path.len());
        let path = PathBuf::from(OsString::from_wide(&path[..length]));
        let added = pack::import(&path, &self.recordings, &self.packs.borrow());
        match added {
            Ok(pack) => {
                let pack: &'static Pack = Box::leak(Box::new(pack));
                self.packs.borrow_mut().push(pack);
                self.with(|view| view.added(pack));
            }
            Err(problem) => { self.with(|view| view.problem(problem)); }
        }
    }

    /* Painting */

    /// Draws whatever changed, and sets the clock for the next time something moves.
    fn paint(&self) {
        let Ok(mut view) = self.view.try_borrow_mut() else { return };
        let Some(view) = view.as_mut() else { return };
        let scale = self.scale.get();
        let whole = [0, 0, (SIZE.0 * scale).round() as i32, (SIZE.1 * scale).round() as i32];
        if !self.visible() {
            // Windows asks for the whole window again when it comes back.
            view.dirty.clear();
            view.spread = None;
            return;
        }
        let canvas = unsafe { GetDC(Some(self.window)) };
        if let Some((x, y)) = view.spread.take().filter(|_| moves()) {
            let mut picture = Canvas::new(scale, whole);
            view.draw(&mut picture);
            self.spread.replace(Some(Spread { picture, from: ((x * scale) as i32, (y * scale) as i32), start: Instant::now() }));
            view.dirty.clear();
        }
        let mut wait = view.wait();
        if self.spread.borrow().is_some() {
            wait = Some(std::time::Duration::from_millis(12));
            if self.grow(canvas) {
                self.spread.take();
                view.arrive();
            }
        }
        if self.spread.borrow().is_none() {
            for area in parts(std::mem::take(&mut view.dirty), scale, whole) {
                let mut part = Canvas::new(scale, area);
                view.draw(&mut part);
                copy(canvas, &part);
            }
        }
        unsafe {
            ReleaseDC(Some(self.window), canvas);
            match wait {
                Some(wait) => { SetTimer(Some(self.window), FRAME, wait.as_millis().max(1) as u32, None); }
                None => { let _ = KillTimer(Some(self.window), FRAME); }
            }
        }
    }

    /// Lets the new colour cover a little more of the window. Returns whether it covers all of it.
    fn grow(&self, canvas: HDC) -> bool {
        let spread = self.spread.borrow();
        let Some(Spread { picture, from: (x, y), start }) = spread.as_ref() else { return true };
        let part = (start.elapsed().as_secs_f32() / SPREAD).min(1.0);
        let eased = if part < 0.5 { 4.0 * part.powi(3) } else { 1.0 - (2.0 - 2.0 * part).powi(3) / 2.0 };
        let far = (*x.max(&(picture.width - x)) as f32).hypot(*y.max(&(picture.height - y)) as f32);
        let reach = (far * eased) as i32;
        unsafe {
            let circle = CreateEllipticRgn(x - reach, y - reach, x + reach, y + reach);
            SelectClipRgn(canvas, Some(circle));
            copy(canvas, picture);
            SelectClipRgn(canvas, None);
            let _ = DeleteObject(circle.into());
        }
        part >= 1.0
    }

    /* Messages */

    fn handle(&'static self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        let scale = self.scale.get();
        let point = || (f32::from(lparam.0 as i16) / scale, f32::from((lparam.0 >> 16) as i16) / scale);
        let on_screen = || {
            let mut at = POINT { x: i32::from(lparam.0 as i16), y: i32::from((lparam.0 >> 16) as i16) };
            let _ = unsafe { ScreenToClient(self.window, &mut at) };
            (at.x as f32 / scale, at.y as f32 / scale)
        };
        match message {
            HEARD => {
                let (id, release) = (wparam.0 as u16, wparam.0 >> 16 != 0);
                self.tray.dip(!release);
                self.with(|view| view.heard(id, release));
            }
            IMPORT => self.import(),
            OPEN => self.open(),
            CLICKED => match lparam.0 as u32 {
                WM_LBUTTONUP => self.open(),
                WM_RBUTTONUP => {
                    let on = self.store.borrow().flag("on");
                    match tray::menu(self.window, on) {
                        1 => self.open(),
                        2 => {
                            self.turn(!on);
                            self.with(|view| view.turned(!on));
                        }
                        3 => { let _ = unsafe { DestroyWindow(self.window) }; }
                        _ => {}
                    }
                }
                _ => {}
            },
            WM_TIMER if wparam.0 == FRAME => { self.with(View::tick); }
            WM_TIMER => {
                let _ = unsafe { KillTimer(Some(self.window), wparam.0) };
                self.store.borrow().save();
            }
            WM_NCHITTEST => {
                let (x, y) = on_screen();
                let handle = self.view.try_borrow().is_ok_and(|view| view.as_ref().is_some_and(|view| view.handle(x, y)));
                return Some(LRESULT(if handle { HTCAPTION } else { HTCLIENT } as isize));
            }
            WM_MOUSEMOVE => {
                let (x, y) = point();
                let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.window, dwHoverTime: 0 };
                let _ = unsafe { TrackMouseEvent(&mut track) };
                self.with(|view| view.moved(x, y));
            }
            WM_MOUSELEAVE => { self.with(View::left); }
            WM_LBUTTONDOWN => {
                let (x, y) = point();
                unsafe { SetCapture(self.window) };
                self.with(|view| view.press_down(x, y));
            }
            WM_LBUTTONUP => {
                let (x, y) = point();
                self.with(|view| view.let_go(x, y));
                let _ = unsafe { ReleaseCapture() };
            }
            WM_CAPTURECHANGED => {
                if self.view.try_borrow().is_ok_and(|view| view.as_ref().is_some_and(|view| view.pressed.is_some())) {
                    self.with(View::cancel);
                }
            }
            WM_MOUSEWHEEL => {
                let (x, y) = on_screen();
                let by = -f32::from((wparam.0 >> 16) as i16) / 120.0;
                self.with(|view| view.wheel(x, y, by));
            }
            WM_SETCURSOR if lparam.0 as u32 & 0xffff == HTCLIENT => {
                let hover = self.view.try_borrow().ok().and_then(|view| view.as_ref()?.hover);
                let cursor = match hover {
                    Some(Act::Search) => IDC_IBEAM,
                    None | Some(Act::Minimise | Act::Close | Act::Card) => IDC_ARROW,
                    Some(_) => IDC_HAND,
                };
                unsafe { SetCursor(LoadCursorW(None, cursor).ok()) };
                return Some(LRESULT(1));
            }
            // A key that is only being held doesn't press anything again.
            WM_KEYDOWN if lparam.0 >> 30 & 1 == 1 && matches!(VIRTUAL_KEY(wparam.0 as u16), VK_RETURN | VK_SPACE) => {}
            WM_KEYDOWN => {
                let back = unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0;
                let press = match VIRTUAL_KEY(wparam.0 as u16) {
                    VK_TAB => if back { Press::Back } else { Press::Next },
                    VK_RETURN | VK_SPACE => Press::Go,
                    VK_ESCAPE => Press::Escape,
                    VK_LEFT | VK_DOWN => Press::Less,
                    VK_RIGHT | VK_UP => Press::More,
                    _ => return None,
                };
                self.with(|view| view.press(press));
            }
            WM_CHAR => {
                if let Some(character) = char::from_u32(wparam.0 as u32) {
                    self.with(|view| view.character(character));
                }
            }
            WM_SYSCOMMAND => match wparam.0 as u32 & 0xfff0 {
                SC_MINIMIZE => {
                    self.remember_place();
                    return None;
                }
                SC_KEYMENU => {} // Alt and F10 are keys to hear, not a menu to open.
                _ => return None,
            },
            WM_ACTIVATE => {
                self.active.set(wparam.0 & 0xffff != 0);
                self.listen();
                // Nobody may hear the keys that are still down come up.
                if !self.active.get() && self.view.try_borrow().is_ok_and(|view| view.as_ref().is_some_and(|view| !view.held.is_empty())) {
                    self.with(View::wake);
                }
                return None;
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let RECT { left, top, right, bottom } = unsafe { BeginPaint(self.window, &mut paint); paint.rcPaint };
                let _ = unsafe { EndPaint(self.window, &paint) };
                let area = rect(left as f32 / scale, top as f32 / scale, (right - left) as f32 / scale, (bottom - top) as f32 / scale);
                self.with(|view| view.dirty.push(area));
            }
            WM_DPICHANGED => {
                // SAFETY: Windows passes the rectangle it suggests for the new scale.
                let area = unsafe { *(lparam.0 as *const RECT) };
                let (_, width, height) = self.measure(unsafe { MonitorFromRect(&area, MONITOR_DEFAULTTONEAREST) });
                self.spread.take();
                let _ = unsafe { SetWindowPos(self.window, None, area.left, area.top, width, height, SWP_NOZORDER | SWP_NOACTIVATE) };
                self.dress();
                self.with(View::arrive);
            }
            WM_SETTINGCHANGE => {
                self.shade();
                self.with(|view| view.night(registry::dark()));
            }
            WM_GETOBJECT => return access::answer(self, wparam, lparam),
            WM_SIZE if wparam.0 as u32 == SIZE_MINIMIZED => {
                self.spread.take();
                let _ = unsafe { KillTimer(Some(self.window), FRAME) };
                self.settle();
            }
            WM_CLOSE => self.hide(),
            QUIT => { let _ = unsafe { DestroyWindow(self.window) }; }
            WM_ENDSESSION if wparam.0 != 0 => {
                self.remember_place();
                self.store.borrow().save();
            }
            WM_DESTROY => unsafe { PostQuitMessage(0) },
            // Explorer restarted, and lost every tray icon.
            message if message == self.taskbar => self.dress(),
            _ => return None,
        }
        Some(LRESULT(0))
    }
}

/// Turns areas of the design into areas of the screen. Those that overlap become one.
fn parts(areas: Vec<Rect>, scale: f32, whole: [i32; 4]) -> Vec<[i32; 4]> {
    let mut parts: Vec<[i32; 4]> = Vec::new();
    for area in areas {
        let [left, top, right, bottom] = Canvas::cells(scale, area);
        let mut part = [left.max(0), top.max(0), right.min(whole[2]), bottom.min(whole[3])];
        if part[0] >= part[2] || part[1] >= part[3] {
            continue;
        }
        while let Some(at) = parts.iter().position(|other| part[0] < other[2] && other[0] < part[2] && part[1] < other[3] && other[1] < part[3]) {
            let other = parts.swap_remove(at);
            part = [part[0].min(other[0]), part[1].min(other[1]), part[2].max(other[2]), part[3].max(other[3])];
        }
        parts.push(part);
    }
    parts
}

fn copy(canvas: HDC, part: &Canvas) {
    let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: part.width, biHeight: -part.height, biPlanes: 1, biBitCount: 32, ..Default::default() };
    let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
    unsafe {
        SetDIBitsToDevice(canvas, part.left, part.top, part.width as u32, part.height as u32, 0, 0, 0, part.height as u32, part.pixels.as_ptr().cast(), &info, DIB_RGB_COLORS);
    }
}

/// Whether Windows is set to show animations.
fn moves() -> bool {
    let mut on = BOOL::from(true);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut on).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    on.as_bool()
}

unsafe extern "system" fn proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        // The window draws all of itself, title bar included.
        WM_NCCALCSIZE if wparam.0 != 0 => return LRESULT(0),
        // Without the last argument, Windows would draw its own title bar when the window becomes active.
        WM_NCACTIVATE => return unsafe { DefWindowProcW(window, message, wparam, LPARAM(-1)) },
        WM_ERASEBKGND => return LRESULT(1),
        _ => {}
    }
    if message == WM_DESTROY && let Some(app) = APP.get() {
        app.remember_place();
    }
    APP.get().and_then(|app| app.handle(message, wparam, lparam)).unwrap_or_else(|| unsafe { DefWindowProcW(window, message, wparam, lparam) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_command_becomes_the_new_one() {
        let old = "@(goto) 2>nul & powershell -NoProfile -ExecutionPolicy Bypass -File \"%~dp0..\\heykeys.ps1\" %*";
        let new = mended(old);
        assert!(include_str!("../../../install.ps1").replace("`\"", "\"").contains(&new), "install.ps1 writes something else");
        assert_eq!(mended(&new), new);
    }

    #[test]
    fn changes_that_overlap_are_drawn_once() {
        let areas = vec![rect(0.0, 0.0, 10.0, 10.0), rect(50.0, 50.0, 10.0, 10.0), rect(8.0, 8.0, 10.0, 10.0), rect(-9.0, -9.0, 3.0, 3.0)];
        let mut found = parts(areas, 2.0, [0, 0, 110, 400]);
        found.sort();
        assert_eq!(found, [[0, 0, 36, 36], [100, 100, 110, 120]]);
    }
}

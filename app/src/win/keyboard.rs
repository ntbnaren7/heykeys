//! Hears every key through Raw Input, on a thread of its own so that nothing the window does can delay a sound.
//! Keys are turned into sound and forgotten: nothing is stored.

use super::audio::Audio;
use crate::keys::{self, Held};
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::mpsc;
use std::thread;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

const LISTEN: u32 = WM_APP;

struct State {
    audio: &'static Audio,
    window: HWND,
    held: Held<(isize, u32)>,
    on: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy)]
pub struct Keyboard(HWND);

/// A window handle on its way to another thread.
struct Handle(HWND);
// SAFETY: messages can be posted to a window from any thread, and nothing else is done with it there.
unsafe impl Send for Handle {}

impl Keyboard {
    /// Every key heard is played, then posted to `window` as super::HEARD.
    pub fn start(audio: &'static Audio, window: HWND) -> Self {
        let (send, receive) = mpsc::channel();
        let window = Handle(window);
        thread::Builder::new().name("HeyKeys keyboard".into()).spawn(move || {
            let Handle(window) = { window };
            STATE.set(Some(State { audio, window, held: Held::new(), on: false }));
            unsafe {
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
                let instance = GetModuleHandleW(None).unwrap_or_default().into();
                let class = WNDCLASSW { lpfnWndProc: Some(heard), hInstance: instance, lpszClassName: w!("HeyKeys.Keyboard"), ..Default::default() };
                RegisterClassW(&class);
                let own = CreateWindowExW(Default::default(), class.lpszClassName, None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(instance), None);
                let _ = send.send(Handle(own.expect("Windows could not make the keyboard listener")));
                let mut message = MSG::default();
                while GetMessageW(&mut message, None, 0, 0).as_bool() {
                    DispatchMessageW(&message);
                }
            }
        }).expect("Windows is out of threads");
        Keyboard(receive.recv().expect("The keyboard listener did not start").0)
    }

    pub fn listen(self, on: bool) {
        let _ = unsafe { PostMessageW(Some(self.0), LISTEN, WPARAM(on.into()), LPARAM(0)) };
    }
}

unsafe extern "system" fn heard(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        LISTEN => {
            let on = wparam.0 != 0;
            // Nothing changes when HeyKeys' own window comes to the front, and the keys held right then still come up.
            if STATE.with_borrow_mut(|state| state.as_mut().is_none_or(|state| std::mem::replace(&mut state.on, on) == on)) {
                return LRESULT(0);
            }
            let device = RAWINPUTDEVICE {
                usUsagePage: 1, usUsage: 6, dwFlags: if on { RIDEV_INPUTSINK | RIDEV_DEVNOTIFY } else { RIDEV_REMOVE },
                hwndTarget: if on { window } else { HWND::default() },
            };
            // Removing a listener that was never added fails, which is fine.
            let _ = unsafe { RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32) };
            forget();
        }
        WM_INPUT => {
            if let Some((source, keyboard)) = unsafe { read(lparam) } {
                key(source, keyboard);
            }
        }
        // A keyboard that was unplugged never sends its releases.
        WM_INPUT_DEVICE_CHANGE if wparam.0 as u32 == GIDC_REMOVAL => forget(),
        _ => {}
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

fn forget() {
    STATE.with_borrow_mut(|state| if let Some(state) = state { state.held.clear() });
}

unsafe fn read(lparam: LPARAM) -> Option<(isize, RAWKEYBOARD)> {
    let mut input = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    let read = unsafe { GetRawInputData(HRAWINPUT(lparam.0 as *mut c_void), RID_INPUT, Some((&raw mut input).cast()), &mut size, size_of::<RAWINPUTHEADER>() as u32) };
    if read == u32::MAX || read == 0 || input.header.dwType != RIM_TYPEKEYBOARD.0 {
        return None;
    }
    // SAFETY: the union holds a keyboard when the header says so.
    Some((input.header.hDevice.0 as isize, unsafe { input.data.keyboard }))
}

fn key(source: isize, input: RAWKEYBOARD) {
    // Windows sends 255 for the made-up halves of some keys, and for too many keys at once.
    if input.VKey >= 255 || input.MakeCode == 255 {
        return;
    }
    let flags = u32::from(input.Flags);
    let release = flags & RI_KEY_BREAK != 0;
    let id = keys::from_windows(input.VKey, input.MakeCode, flags & RI_KEY_E0 != 0);
    let place = match input.MakeCode {
        0 => u32::from(input.VKey) << 20,
        scan => u32::from(scan) | (flags & (RI_KEY_E0 | RI_KEY_E1)) << 16,
    };
    STATE.with_borrow_mut(|state| {
        let Some(State { audio, window, held, .. }) = state else { return };
        if !release {
            held.repeats((source, place), Instant::now());
        }
        let Some(id) = held.change((source, place), id, release) else { return };
        audio.play(id, release);
        let _ = unsafe { PostMessageW(Some(*window), super::HEARD, WPARAM(usize::from(id) | usize::from(release) << 16), LPARAM(0)) };
    });
}

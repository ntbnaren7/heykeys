//! The tray icon: HeyKeys' keycap in the switch's colour. It dips with every key.

use crate::ui::logo;
use crate::ui::paint::{Canvas, hex, rect};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, w};

pub const CLICKED: u32 = WM_APP + 20;
const ID: u32 = 1;

pub struct Icon(pub HICON);

impl Drop for Icon {
    fn drop(&mut self) {
        let _ = unsafe { DestroyIcon(self.0) };
    }
}

/// HeyKeys' keycap as an icon.
pub fn keycap(size: i32, color: u32, down: bool) -> Icon {
    let mut canvas = Canvas::new(1.0, [0, 0, size, size]);
    let color = hex(color);
    logo(&mut canvas, rect(0.0, 0.0, size as f32, size as f32), color, color.text_on(), f32::from(u8::from(down)));
    let pixels = &canvas.pixels;
    unsafe {
        let color = CreateBitmap(size, size, 1, 32, Some(pixels.as_ptr().cast::<c_void>()));
        let mask = CreateBitmap(size, size, 1, 1, Some(vec![0u8; ((size + 15) / 16 * 2 * size) as usize].as_ptr().cast()));
        let icon = CreateIconIndirect(&ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color }).unwrap_or_default();
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        Icon(icon)
    }
}

/// Windows may hand this thread another message while it changes the icon, and that can come back here. So nothing in it
/// stays borrowed during those calls.
pub struct Tray {
    window: HWND,
    icons: RefCell<[Icon; 2]>,
    down: Cell<bool>,
}

impl Tray {
    pub fn new(window: HWND) -> Self {
        let blank = || Icon(HICON::default());
        Tray { window, icons: RefCell::new([blank(), blank()]), down: Cell::new(false) }
    }

    fn data(&self, flags: NOTIFY_ICON_DATA_FLAGS) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.window, uID: ID, uFlags: flags, uCallbackMessage: CLICKED, hIcon: self.icons.borrow()[usize::from(self.down.get())].0, ..Default::default() }
    }

    pub fn dress(&self, color: u32, tip: &str) {
        let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForWindow(self.window)) };
        let old = self.icons.replace([keycap(size, color, false), keycap(size, color, true)]);
        let mut data = self.data(NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP);
        write(&mut data.szTip, tip);
        unsafe {
            if !Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() {
                let _ = Shell_NotifyIconW(NIM_ADD, &data);
            }
        }
        drop(old);
    }

    pub fn dip(&self, down: bool) {
        if self.down.replace(down) != down {
            let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.data(NIF_ICON)) };
        }
    }

    pub fn say(&self, title: &str, text: &str) {
        let mut data = self.data(NIF_INFO);
        write(&mut data.szInfoTitle, title);
        write(&mut data.szInfo, text);
        data.dwInfoFlags = NIIF_USER | NIIF_NOSOUND | NIIF_RESPECT_QUIET_TIME;
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    }

    pub fn remove(&self) {
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &self.data(NOTIFY_ICON_DATA_FLAGS(0))) };
    }
}

fn write(slot: &mut [u16], text: &str) {
    let last = slot.len() - 1;
    for (slot, unit) in slot[..last].iter_mut().zip(text.encode_utf16()) {
        *slot = unit;
    }
}

/// Shows the tray menu at the pointer and returns the choice: 1 to open, 2 to pause or resume, 3 to quit.
pub fn menu(window: HWND, on: bool) -> i32 {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return 0 };
        let _ = AppendMenuW(menu, MF_STRING, 1, w!("Open HeyKeys"));
        let _ = AppendMenuW(menu, MF_STRING, 2, &HSTRING::from(if on { "Pause sounds" } else { "Resume sounds" }));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, 3, w!("Quit HeyKeys"));
        let _ = SetMenuDefaultItem(menu, 1, 0);
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        // Without these two calls the menu stays open when the user clicks elsewhere.
        let _ = SetForegroundWindow(window);
        let choice = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, at.x, at.y, None, window, None);
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        choice.0
    }
}

//! The few registry values HeyKeys needs: whether Windows starts it, and whether apps should be dark.

use std::os::windows::ffi::OsStringExt;
use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, PCWSTR, w};

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const APPROVED: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const THEME: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
const NAME: PCWSTR = w!("HeyKeys");

fn text(key: PCWSTR, name: PCWSTR) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut size = size_of_val(&buffer) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr().cast()), Some(&mut size)) }.ok().ok()?;
    let length = buffer.iter().position(|unit| *unit == 0)?;
    std::ffi::OsString::from_wide(&buffer[..length]).into_string().ok()
}

fn command() -> Option<String> {
    Some(format!("\"{}\" --quiet", std::env::current_exe().ok()?.to_str()?))
}

/// Whether Windows starts this copy of HeyKeys. Task Manager can switch an entry off without removing it.
pub fn starts_with_windows() -> bool {
    let mut state = [0u8; 12];
    let mut size = state.len() as u32;
    let known = unsafe { RegGetValueW(HKEY_CURRENT_USER, APPROVED, NAME, RRF_RT_REG_BINARY, None, Some(state.as_mut_ptr().cast()), Some(&mut size)) }.is_ok();
    let refused = known && state[0] & 1 == 1;
    !refused && text(RUN, NAME).is_some_and(|found| Some(found) == command())
}

pub fn start_with_windows(on: bool) -> bool {
    unsafe {
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED, NAME);
        if on {
            if let Some(command) = command() {
                let command = HSTRING::from(command);
                let size = (command.len() + 1) * 2;
                let _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, Some(command.as_ptr().cast()), size as u32);
            }
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME);
        }
    }
    starts_with_windows()
}

pub fn dark() -> bool {
    let (mut light, mut size) = (1u32, 4u32);
    let read = unsafe { RegGetValueW(HKEY_CURRENT_USER, THEME, w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some((&raw mut light).cast()), Some(&mut size)) };
    read.is_ok() && light == 0
}

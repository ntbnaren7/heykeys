#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod keys;
#[cfg(target_os = "macos")]
mod mac;
mod mixer;
mod pack;
mod squeeze;
mod store;
mod ui;
#[cfg(windows)]
mod win;

/// The built-in switches, put together by build.rs.
mod assets {
    include!(concat!(env!("OUT_DIR"), "/assets.rs"));
}

fn main() {
    #[cfg(windows)]
    win::run();
    #[cfg(target_os = "macos")]
    mac::run();
}

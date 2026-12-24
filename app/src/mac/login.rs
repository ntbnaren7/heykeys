//! Whether macOS starts HeyKeys at login. This needs macOS 13; before that, the setting stays off.

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use std::ptr::null_mut;

#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}

const ENABLED: isize = 1;

fn service() -> Option<Retained<AnyObject>> {
    let class = AnyClass::get(c"SMAppService")?;
    unsafe { msg_send![class, mainAppService] }
}

pub fn starts() -> bool {
    service().is_some_and(|service| { let status: isize = unsafe { msg_send![&service, status] }; status == ENABLED })
}

/// Returns whether macOS starts it now, which may not be what was asked for.
pub fn start(on: bool) -> bool {
    if let Some(service) = service() {
        let error = null_mut::<*mut AnyObject>();
        let _: Bool = unsafe { if on { msg_send![&service, registerAndReturnError: error] } else { msg_send![&service, unregisterAndReturnError: error] } };
    }
    starts()
}

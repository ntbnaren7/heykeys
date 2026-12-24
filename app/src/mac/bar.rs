//! HeyKeys in the menu bar: its item there when it doesn't live in the notch, and its menus.

use super::App;
use super::window::keycap;
use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::{Cell, RefCell};

const SIZE: f64 = 18.0;

/// HeyKeys' keycap and the name of the switch. The keycap dips with every key.
pub struct Item {
    item: Retained<NSStatusItem>,
    caps: RefCell<[Option<Retained<NSImage>>; 2]>,
    down: Cell<bool>,
}

impl Item {
    pub fn new(app: &'static App) -> Item {
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        if let Some(button) = item.button(app.mtm) {
            button.setImagePosition(NSCellImagePosition::ImageLeft);
            unsafe {
                button.setTarget(Some(&app.delegate));
                button.setAction(Some(sel!(itemClicked:)));
            }
            button.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
        }
        Item { item, caps: RefCell::default(), down: Cell::new(false) }
    }

    pub fn button(&self, mtm: MainThreadMarker) -> Option<Retained<NSStatusBarButton>> {
        self.item.button(mtm)
    }

    pub fn dress(&self, mtm: MainThreadMarker, color: u32, name: &str, on: bool) {
        self.caps.replace([keycap(SIZE, color, false), keycap(SIZE, color, true)]);
        if let Some(button) = self.button(mtm) {
            // macOS hides an item that is too wide, and an added recording can have any name.
            button.setTitle(&NSString::from_str(&format!(" {}", name.chars().take(40).collect::<String>())));
            button.setToolTip(Some(&NSString::from_str(if on { "HeyKeys" } else { "HeyKeys, paused" })));
        }
        self.show(mtm);
    }

    pub fn dip(&self, mtm: MainThreadMarker, down: bool) {
        if self.down.replace(down) != down {
            self.show(mtm);
        }
    }

    fn show(&self, mtm: MainThreadMarker) {
        if let Some(button) = self.button(mtm) {
            button.setImage(self.caps.borrow()[usize::from(self.down.get())].as_deref());
        }
    }
}

impl Drop for Item {
    fn drop(&mut self) {
        NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
    }
}

fn add(app: &App, menu: &NSMenu, name: &str, call: Sel, key: &str) {
    // SAFETY: the delegate has these methods, and so does the application, which gets those without a target.
    unsafe {
        let item = menu.addItemWithTitle_action_keyEquivalent(&NSString::from_str(name), Some(call), &NSString::from_str(key));
        if [sel!(openWindow:), sel!(openSettings:), sel!(togglePower:), sel!(find:)].contains(&call) {
            item.setTarget(Some(&app.delegate));
        }
    }
}

/// What a right click on HeyKeys' home shows.
pub fn menu(app: &'static App) -> Retained<NSMenu> {
    let menu = NSMenu::new(app.mtm);
    add(app, &menu, "Open HeyKeys", sel!(openWindow:), "");
    add(app, &menu, if app.store.borrow().flag("on") { "Pause sounds" } else { "Resume sounds" }, sel!(togglePower:), "");
    menu.addItem(&NSMenuItem::separatorItem(app.mtm));
    add(app, &menu, "Quit HeyKeys", sel!(terminate:), "");
    menu
}

/// The menus at the top of the screen while the window is open.
pub fn main_menu(app: &'static App) -> Retained<NSMenu> {
    let bar = NSMenu::new(app.mtm);
    let under = |name: &str| {
        let menu = NSMenu::initWithTitle(NSMenu::alloc(app.mtm), &NSString::from_str(name));
        let item = NSMenuItem::new(app.mtm);
        item.setSubmenu(Some(&menu));
        bar.addItem(&item);
        menu
    };
    let own = under("HeyKeys");
    add(app, &own, "Settings…", sel!(openSettings:), ",");
    own.addItem(&NSMenuItem::separatorItem(app.mtm));
    add(app, &own, "Hide HeyKeys", sel!(hide:), "h");
    own.addItem(&NSMenuItem::separatorItem(app.mtm));
    add(app, &own, "Quit HeyKeys", sel!(terminate:), "q");
    let edit = under("Edit");
    add(app, &edit, "Find a switch", sel!(find:), "f");
    let window = under("Window");
    add(app, &window, "Minimise", sel!(performMiniaturize:), "m");
    add(app, &window, "Close", sel!(performClose:), "w");
    bar
}

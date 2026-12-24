//! Puts what `ui/notch.rs` draws around the camera, above the menu bar and on every desktop.

use super::access::Elements;
use super::surface::Surface;
use super::window::{notches, track};
use super::{APP, App, Clock, bar, still, with};
use crate::ui::View;
use crate::ui::notch::Notch;
use crate::ui::paint::{Canvas, rect};
use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::{Cell, RefCell};

/// The camera's hole: the middle of its upper edge on the screen, and its size.
#[derive(Clone, Copy)]
pub struct Hole {
    middle: NSPoint,
    size: (f32, f32),
}

/// Finds the first screen with a notch.
pub fn hole(mtm: MainThreadMarker) -> Option<Hole> {
    NSScreen::screens(mtm).iter().find_map(|screen| {
        let tall = screen.safeAreaInsets().top;
        let (left, right, frame) = (screen.auxiliaryTopLeftArea(), screen.auxiliaryTopRightArea(), screen.frame());
        let (from, to) = (left.origin.x + left.size.width, right.origin.x);
        (tall > 0.0 && left.size.width > 0.0 && to > from).then_some(Hole { middle: NSPoint::new((from + to) / 2.0, frame.origin.y + frame.size.height), size: ((to - from) as f32, tall as f32) })
    })
}

define_class!(
    // SAFETY: NSPanel may be subclassed, and this overrides only what it is meant to.
    #[unsafe(super(NSPanel, NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "HeyKeysPanel"]
    struct Panel;

    impl Panel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn key(&self) -> bool {
            false
        }

        /// Windows are otherwise kept below the menu bar.
        #[unsafe(method(constrainFrameRect:toScreen:))]
        fn constrain(&self, frame: NSRect, _: Option<&NSScreen>) -> NSRect {
            frame
        }
    }
);

define_class!(
    // SAFETY: NSView may be subclassed, and this overrides only what it is meant to.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "HeyKeysNotch"]
    #[ivars = Elements]
    struct Mark;

    impl Mark {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn first_mouse(&self, _: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(updateTrackingAreas))]
        fn track(&self) {
            let _: () = unsafe { msg_send![super(self), updateTrackingAreas] };
            track(self, NSTrackingAreaOptions::ActiveAlways);
        }

        #[unsafe(method(mouseEntered:))]
        fn entered(&self, _: &NSEvent) {
            with(|app| app.with_notch(Notch::entered));
        }

        #[unsafe(method(mouseExited:))]
        fn left(&self, _: &NSEvent) {
            // The panel changes its size under the pointer, and macOS then says that the pointer left.
            let (x, y) = self.pointer();
            with(|app| app.with_notch(|notch| if !notch.holds(x, y) { notch.left() }));
        }

        #[unsafe(method(mouseMoved:))]
        fn moved(&self, event: &NSEvent) {
            let (x, y) = self.at(event);
            with(|app| app.with_notch(|notch| notch.moved(x, y)));
        }

        #[unsafe(method(mouseDragged:))]
        fn dragged(&self, event: &NSEvent) {
            let (x, y) = self.at(event);
            with(|app| app.with_notch(|notch| notch.moved(x, y)));
        }

        #[unsafe(method(mouseDown:))]
        fn down(&self, event: &NSEvent) {
            if event.modifierFlags().contains(NSEventModifierFlags::Control) {
                return self.offer(event);
            }
            let (x, y) = self.at(event);
            with(|app| app.with_notch(|notch| notch.press_down(x, y)));
        }

        #[unsafe(method(mouseUp:))]
        fn up(&self, event: &NSEvent) {
            let (x, y) = self.at(event);
            with(|app| if app.with_notch(|notch| notch.let_go(x, y)) == Some(true) { app.open() });
        }

        #[unsafe(method(rightMouseDown:))]
        fn menu(&self, event: &NSEvent) {
            self.offer(event);
        }

        #[unsafe(method(scrollWheel:))]
        fn wheel(&self, event: &NSEvent) {
            let (x, y) = self.at(event);
            with(|app| app.with_notch(|notch| notch.wheel(x, y, notches(event))));
        }

        #[unsafe(method_id(accessibilityChildren))]
        fn children(&self) -> Option<Retained<NSArray>> {
            self.list()
        }

        #[unsafe(method(isAccessibilityElement))]
        fn accessible(&self) -> bool {
            true
        }

        #[unsafe(method_id(accessibilityRole))]
        fn role(&self) -> Retained<NSString> {
            unsafe { NSAccessibilityButtonRole }.copy()
        }

        #[unsafe(method_id(accessibilityLabel))]
        fn label(&self) -> Retained<NSString> {
            ns_string!("Open HeyKeys").copy()
        }

        #[unsafe(method(accessibilityPerformPress))]
        fn press(&self) -> bool {
            with(App::open);
            true
        }
    }
);

impl Mark {
    fn list(&self) -> Option<Retained<NSArray>> {
        let perch = APP.get()?.perch.try_borrow().ok()?;
        let notch = perch.as_ref()?.notch.try_borrow().ok()?;
        Some(self.ivars().list(self, Some(&notch.view)))
    }

    fn offer(&self, event: &NSEvent) {
        with(|app| NSMenu::popUpContextMenu_withEvent_forView(&bar::menu(app), event, self));
    }

    fn at(&self, event: &NSEvent) -> (f32, f32) {
        let at = self.convertPoint_fromView(event.locationInWindow(), None);
        (at.x as f32, at.y as f32)
    }

    fn pointer(&self) -> (f32, f32) {
        let at = self.window().map_or(NSPoint::ZERO, |window| self.convertPoint_fromView(window.convertPointFromScreen(NSEvent::mouseLocation()), None));
        (at.x as f32, at.y as f32)
    }
}

pub struct Perch {
    pub notch: RefCell<Notch>,
    panel: Retained<Panel>,
    mark: Retained<Mark>,
    surface: Surface,
    hole: Hole,
    room: Cell<(f32, f32)>,
    clock: Clock,
}

impl Perch {
    pub fn new(app: &'static App, view: View, look: usize, hole: Hole) -> Perch {
        let mtm = app.mtm;
        let mut notch = Notch::new(view, look, hole.size);
        notch.still = still();
        let mark = Mark::alloc(mtm).set_ivars(Elements::default());
        let mark: Retained<Mark> = unsafe { msg_send![super(mark), initWithFrame: NSRect::ZERO] };
        let surface = Surface::new(&mark);
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let panel: Retained<Panel> = unsafe { msg_send![Panel::alloc(mtm), initWithContentRect: NSRect::ZERO, styleMask: style, backing: NSBackingStoreType::Buffered, defer: false] };
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setLevel(NSStatusWindowLevel + 2);
        panel.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::IgnoresCycle);
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(false);
        panel.setHidesOnDeactivate(false);
        panel.setCanHide(false);
        panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
        panel.setColorSpace(Some(&NSColorSpace::sRGBColorSpace()));
        panel.setContentView(Some(&mark));
        Perch { notch: RefCell::new(notch), panel, mark, surface, hole, room: Cell::new((0.0, 0.0)), clock: Clock::new(sel!(notchFrame:)) }
    }

    /// Gives the panel the room it needs, and has macOS draw whatever changed.
    pub fn paint(&self, app: &'static App) {
        let Ok(mut notch) = self.notch.try_borrow_mut() else { return };
        let room = notch.room();
        if self.room.replace(room) != room {
            let (half, tall) = (f64::from(room.0), f64::from(room.1));
            let NSPoint { x, y } = self.hole.middle;
            // The middle can be between two points, and so can the panel, because it is on a screen with twice as many pixels.
            self.panel.setFrame_display(NSRect::new(NSPoint::new(x - half, y - tall), NSSize::new(half * 2.0, tall)), false);
            self.mark.setBoundsOrigin(NSPoint::new(-half, 0.0));
            notch.all();
            if !self.panel.isVisible() {
                self.panel.orderFrontRegardless();
            }
        }
        let areas = std::mem::take(&mut notch.view.dirty);
        let wait = notch.wait();
        let shadow = notch.open() && !notch.moves();
        if self.panel.hasShadow() != shadow {
            self.panel.setHasShadow(shadow);
        }
        let scale = self.panel.backingScaleFactor() as f32;
        self.surface.show(scale, Canvas::cells(scale, rect(-room.0, 0.0, room.0 * 2.0, room.1)), &areas, |part| notch.draw(part));
        self.clock.set(&app.delegate, wait);
    }
}

impl Drop for Perch {
    fn drop(&mut self) {
        if let Some(app) = APP.get() {
            self.clock.set(&app.delegate, None);
        }
        self.panel.orderOut(None);
        self.panel.close();
    }
}

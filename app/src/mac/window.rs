//! The window: the Mac's own frame and buttons around what `ui` draws.

use super::access::Elements;
use super::surface::Surface;
use super::{APP, App, Clock, still, with};
use crate::ui::paint::{Canvas, rect};
use crate::ui::{Act, LIGHTS, Press, SIZE, View};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::*;
use objc2_foundation::*;
use objc2_quartz_core::{CABasicAnimation, CALayer, CAMediaTiming, CAMediaTimingFunction, CAShapeLayer, CATransaction, kCAMediaTimingFunctionEaseInEaseOut};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::{NonNull, null};
use std::time::{Duration, Instant};

const SPREAD: f64 = 0.42; // Seconds for a new colour to cover the window.
const BAR: f64 = 52.0; // The height of the part that moves the window.

/// Whether apps should be dark.
pub fn dark(application: &NSApplication) -> bool {
    let names = unsafe { [NSAppearanceNameAqua, NSAppearanceNameDarkAqua] };
    application.effectiveAppearance().bestMatchFromAppearancesWithNames(&NSArray::from_slice(&names)).is_some_and(|name| &*name == names[1])
}

/// Turns what was drawn into a picture that macOS can show. It takes the pixels over without a copy.
pub fn image(canvas: Canvas) -> Option<CFRetained<CGImage>> {
    unsafe extern "C-unwind" fn free(pixels: *mut c_void, _: NonNull<c_void>, _: usize) {
        // SAFETY: this is the box made below, and macOS calls this once.
        drop(unsafe { Box::from_raw(pixels.cast::<Vec<u32>>()) });
    }
    let (width, height) = (canvas.width as usize, canvas.height as usize);
    if width == 0 || height == 0 {
        return None;
    }
    let pixels = Box::new(canvas.pixels);
    let data: *const c_void = pixels.as_ptr().cast();
    let info = CGBitmapInfo(CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0);
    // SAFETY: the pixels stay where they are until `free`.
    unsafe {
        let provider = CGDataProvider::with_data(Box::into_raw(pixels).cast(), data, width * height * 4, Some(free));
        let space = CGColorSpace::with_name(Some(kCGColorSpaceSRGB));
        CGImage::new(width, height, 8, 32, width * 4, space.as_deref(), info, provider.as_deref(), null(), false, CGColorRenderingIntent::RenderingIntentDefault)
    }
}

pub struct Hold {
    pub elements: Elements,
    /// The mouse is moving the window, so what is under it isn't told.
    dragging: Cell<bool>,
}

define_class!(
    // SAFETY: NSView may be subclassed, and this overrides only what it is meant to.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "HeyKeysView"]
    #[ivars = Hold]
    pub struct Face;

    impl Face {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool {
            true
        }

        #[unsafe(method(isOpaque))]
        fn opaque(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn first(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn first_mouse(&self, _: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDownCanMoveWindow))]
        fn movable(&self) -> bool {
            false
        }

        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance(&self) {
            with(|app| {
                let night = dark(&app.application());
                app.with(|view| view.night(night));
                app.arrange();
            });
        }

        #[unsafe(method(viewDidChangeBackingProperties))]
        fn backing(&self) {
            with(|app| app.with(View::arrive));
        }

        #[unsafe(method(updateTrackingAreas))]
        fn track(&self) {
            let _: () = unsafe { msg_send![super(self), updateTrackingAreas] };
            track(self, NSTrackingAreaOptions::ActiveInKeyWindow);
        }

        #[unsafe(method(mouseMoved:))]
        fn moved(&self, event: &NSEvent) {
            let (x, y) = self.at(event);
            with(|app| {
                app.with(|view| view.moved(x, y));
                let hover = app.view.try_borrow().ok().and_then(|view| view.as_ref()?.hover);
                if hover == Some(Act::Search) { NSCursor::IBeamCursor().set() } else { NSCursor::arrowCursor().set() }
            });
        }

        #[unsafe(method(mouseDragged:))]
        fn dragged(&self, event: &NSEvent) {
            if !self.ivars().dragging.get() {
                let (x, y) = self.at(event);
                with(|app| app.with(|view| view.moved(x, y)));
            }
        }

        #[unsafe(method(mouseEntered:))]
        fn entered(&self, _: &NSEvent) {}

        #[unsafe(method(mouseExited:))]
        fn left(&self, _: &NSEvent) {
            with(|app| app.with(View::left));
        }

        #[unsafe(method(mouseDown:))]
        fn down(&self, event: &NSEvent) {
            let (x, y) = self.at(event);
            with(|app| {
                let handle = app.view.try_borrow().is_ok_and(|view| view.as_ref().is_some_and(|view| view.handle(x, y)));
                self.ivars().dragging.set(handle);
                match self.window() {
                    Some(window) if handle => window.performWindowDragWithEvent(event),
                    _ => { app.with(|view| view.press_down(x, y)); }
                }
            });
        }

        #[unsafe(method(mouseUp:))]
        fn up(&self, event: &NSEvent) {
            if !self.ivars().dragging.replace(false) {
                let (x, y) = self.at(event);
                with(|app| app.with(|view| view.let_go(x, y)));
            }
        }

        #[unsafe(method(scrollWheel:))]
        fn wheel(&self, event: &NSEvent) {
            let (x, y) = self.at(event);
            with(|app| app.with(|view| view.wheel(x, y, notches(event))));
        }

        #[unsafe(method(keyDown:))]
        fn key(&self, event: &NSEvent) {
            let flags = event.modifierFlags();
            if flags.contains(NSEventModifierFlags::Command) || flags.contains(NSEventModifierFlags::Control) {
                return;
            }
            let press = match event.keyCode() {
                48 if flags.contains(NSEventModifierFlags::Shift) => Some(Press::Back),
                48 => Some(Press::Next),
                36 | 76 | 49 => Some(Press::Go),
                53 => Some(Press::Escape),
                123 | 125 => Some(Press::Less),
                124 | 126 => Some(Press::More),
                _ => None,
            };
            with(|app| {
                if let Some(press) = press {
                    // A key that is only being held doesn't press anything again.
                    if press == Press::Go && event.isARepeat() {
                        return;
                    }
                    app.with(|view| view.press(press));
                }
                for character in event.characters().map(|text| text.to_string()).unwrap_or_default().chars() {
                    let character = match character {
                        '\u{7f}' if flags.contains(NSEventModifierFlags::Option) => '\u{7f}',
                        '\u{7f}' => '\u{8}',
                        // Arrows and function keys, which macOS gives characters of its own.
                        '\u{f700}'..='\u{f8ff}' | '\u{8}' => continue,
                        other => other,
                    };
                    app.with(|view| view.character(character));
                }
            });
        }

        #[unsafe(method_id(accessibilityChildren))]
        fn children(&self) -> Option<Retained<NSArray>> {
            APP.get().map(|app| {
                let view = app.view.try_borrow().ok();
                self.ivars().elements.list(self, view.as_ref().and_then(|view| view.as_ref()))
            })
        }

        #[unsafe(method_id(accessibilityHitTest:))]
        fn hit(&self, point: NSPoint) -> Option<Retained<AnyObject>> {
            self.under(point)
        }

        #[unsafe(method_id(accessibilityFocusedUIElement))]
        fn focused(&self) -> Option<Retained<AnyObject>> {
            self.chosen()
        }

        #[unsafe(method(isAccessibilityElement))]
        fn accessible(&self) -> bool {
            true
        }

        #[unsafe(method_id(accessibilityRole))]
        fn role(&self) -> Retained<NSString> {
            unsafe { NSAccessibilityGroupRole }.copy()
        }
    }
);

impl Face {
    fn new(mtm: MainThreadMarker, size: NSSize) -> Retained<Face> {
        let this = Self::alloc(mtm).set_ivars(Hold { elements: Elements::default(), dragging: Cell::new(false) });
        unsafe { msg_send![super(this), initWithFrame: NSRect::new(NSPoint::ZERO, size)] }
    }

    /// How many pixels of the screen a point has.
    fn scale(&self) -> f64 {
        self.window().map_or(2.0, |window| window.backingScaleFactor())
    }

    /// How many points a pixel of the design has. It is less than one only where the window would not fit.
    pub fn fit(&self) -> f32 {
        self.bounds().size.width as f32 / SIZE.0
    }

    /// What VoiceOver finds at a point of the screen.
    fn under(&self, point: NSPoint) -> Option<Retained<AnyObject>> {
        let at = self.convertPoint_fromView(self.window()?.convertPointFromScreen(point), None);
        let fit = f64::from(self.fit());
        let act = APP.get()?.view.try_borrow().ok()?.as_ref()?.at((at.x / fit) as f32, (at.y / fit) as f32)?;
        Some(self.ivars().elements.of(self, act).into())
    }

    /// What the Tab key has reached.
    fn chosen(&self) -> Option<Retained<AnyObject>> {
        let act = APP.get()?.view.try_borrow().ok()?.as_ref()?.focus?;
        Some(self.ivars().elements.of(self, act).into())
    }

    fn at(&self, event: &NSEvent) -> (f32, f32) {
        let at = self.convertPoint_fromView(event.locationInWindow(), None);
        let fit = f64::from(self.fit());
        ((at.x / fit) as f32, (at.y / fit) as f32)
    }
}

/// Follows the pointer over all of a view.
pub fn track(view: &NSView, when: NSTrackingAreaOptions) {
    for old in view.trackingAreas() {
        view.removeTrackingArea(&old);
    }
    let options = NSTrackingAreaOptions::MouseMoved | NSTrackingAreaOptions::MouseEnteredAndExited | NSTrackingAreaOptions::InVisibleRect | when;
    let area = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), NSRect::ZERO, options, Some(view), None) };
    view.addTrackingArea(&area);
}

/// How far the wheel or two fingers moved, in notches of a wheel towards the user.
pub fn notches(event: &NSEvent) -> f32 {
    let by = -event.scrollingDeltaY() as f32;
    if event.hasPreciseScrollingDeltas() { by / 54.0 } else { by.clamp(-3.0, 3.0) }
}

pub struct Window {
    window: Retained<NSWindow>,
    face: Retained<Face>,
    surface: Surface,
    clock: Clock,
    /// The new colour on its way over the old one, and when it gets there.
    spread: RefCell<Option<(Retained<CALayer>, Instant)>>,
}

impl Window {
    /// Makes the window where it was last time, or in the middle of the screen.
    pub fn new(app: &'static App, place: Option<[f64; 2]>) -> Window {
        let mtm = app.mtm;
        let screens = NSScreen::screens(mtm);
        let corner = place.map(|[left, top]| NSPoint::new(left, top));
        let known = corner.and_then(|corner| {
            screens.iter().find(|screen| { let NSRect { origin, size } = screen.frame(); corner.x + 60.0 >= origin.x && corner.x + 60.0 < origin.x + size.width && corner.y - 30.0 >= origin.y && corner.y - 30.0 <= origin.y + size.height })
        });
        let (corner, screen) = if known.is_some() { (corner, known) } else { (None, NSScreen::mainScreen(mtm)) };
        let NSRect { origin, size: room } = screen.map_or(NSRect::new(NSPoint::ZERO, NSSize::new(1280.0, 800.0)), |screen| screen.visibleFrame());
        // Where the design wouldn't fit, all of it shrinks.
        let fit = (room.width * 0.98 / f64::from(SIZE.0)).min(room.height * 0.98 / f64::from(SIZE.1)).min(1.0);
        let size = NSSize::new((f64::from(SIZE.0) * fit).round(), (f64::from(SIZE.1) * fit).round());
        let corner = corner.unwrap_or(NSPoint::new(origin.x + ((room.width - size.width) / 2.0).round(), origin.y + ((room.height + size.height) / 2.0).round()));
        let left = corner.x.min(origin.x + room.width - size.width).max(origin.x);
        let bottom = (corner.y - size.height).max(origin.y).min(origin.y + room.height - size.height);

        let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable | NSWindowStyleMask::FullSizeContentView;
        let face = Face::new(mtm, size);
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm), NSRect::new(NSPoint::new(left, bottom), size), style, NSBackingStoreType::Buffered, false);
            window.setReleasedWhenClosed(false);
            window
        };
        window.setTitle(ns_string!("HeyKeys"));
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window.setTitlebarAppearsTransparent(true);
        window.setMovable(true);
        window.setColorSpace(Some(&NSColorSpace::sRGBColorSpace()));
        window.setCollectionBehavior(NSWindowCollectionBehavior::FullScreenNone);
        window.setTabbingMode(NSWindowTabbingMode::Disallowed);
        window.setContentView(Some(&face));
        window.setFrame_display(NSRect::new(NSPoint::new(left, bottom), size), false);
        window.makeFirstResponder(Some(&face));
        window.setDelegate(Some(ProtocolObject::from_ref(&*app.delegate)));
        let surface = Surface::new(&face);
        Window { window, face, surface, clock: Clock::new(sel!(frame:)), spread: RefCell::new(None) }
    }

    pub fn show(&self) {
        self.window.makeKeyAndOrderFront(None);
    }

    pub fn close(&self) {
        self.window.setDelegate(None);
        self.window.orderOut(None);
        self.window.close();
    }

    pub fn seen(&self) -> bool {
        self.window.occlusionState().contains(NSWindowOcclusionState::Visible)
    }

    /// The window's upper left corner.
    pub fn place(&self) -> Option<[i32; 2]> {
        let NSRect { origin, size } = self.window.frame();
        (self.window.isVisible() && !self.window.isMiniaturized()).then_some([origin.x.round() as i32, (origin.y + size.height).round() as i32])
    }

    pub fn elements(&self) -> &Elements {
        &self.face.ivars().elements
    }

    /// Puts the Mac's own buttons on their patch. macOS moves them back whenever it draws the frame differently.
    pub fn arrange(&self) {
        let fit = f64::from(self.face.fit());
        let buttons: Vec<_> = [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton].into_iter().filter_map(|kind| self.window.standardWindowButton(kind)).collect();
        // The buttons are in the title bar, which is in a box at the top of the window.
        let Some(bar) = buttons.first().and_then(|button| unsafe { button.superview() }).and_then(|bar| unsafe { bar.superview() }) else { return };
        let (width, height) = (self.window.frame().size.width, self.window.frame().size.height);
        bar.setFrame(NSRect::new(NSPoint::new(0.0, height - BAR * fit), NSSize::new(width, BAR * fit)));
        let size = buttons[0].frame().size;
        let gap = 8.0;
        let all = size.width * 3.0 + gap * 2.0;
        let middle = LIGHTS.middle();
        let from = f64::from(middle.0) * fit - all / 2.0;
        for (at, button) in buttons.iter().enumerate() {
            button.setFrameOrigin(NSPoint::new(from + at as f64 * (size.width + gap), (BAR - f64::from(middle.1)) * fit - size.height / 2.0));
        }
    }
}

/// Has macOS draw whatever changed, and sets the clock for the next time something moves.
pub fn paint(app: &'static App) {
    let window = app.window.borrow();
    let Some(Window { window, face, surface, clock, spread }) = &*window else { return };
    let Ok(mut view) = app.view.try_borrow_mut() else { return };
    let Some(view) = view.as_mut() else { return };
    let (areas, wait, from) = (std::mem::take(&mut view.dirty), view.wait(), view.spread.take());
    let scale = face.fit() * face.scale() as f32;
    let whole = Canvas::cells(scale, rect(0.0, 0.0, SIZE.0, SIZE.1));
    let seen = window.occlusionState().contains(NSWindowOcclusionState::Visible);
    if let Some(from) = from.filter(|_| seen && !still()) {
        if let Some((old, _)) = spread.take() {
            old.removeFromSuperlayer();
        }
        let layer = cover(view, face, surface, from);
        spread.replace(layer.map(|layer| (layer, Instant::now() + Duration::from_secs_f64(SPREAD))));
    }
    let left = spread.borrow().as_ref().map(|spread| spread.1.saturating_duration_since(Instant::now()));
    match left {
        // The new colour covers what is under it, so nothing else is drawn until it is all there.
        Some(left) if !left.is_zero() => return clock.set(&app.delegate, Some(wait.map_or(left, |wait| wait.min(left)))),
        Some(_) => {
            surface.show(scale, whole, &[rect(0.0, 0.0, SIZE.0, SIZE.1)], |part| view.draw(part));
            if let Some((layer, _)) = spread.take() {
                layer.removeFromSuperlayer();
            }
        }
        None if seen => surface.show(scale, whole, &areas, |part| view.draw(part)),
        None => {}
    }
    clock.set(&app.delegate, wait);
}

/// Draws the window in its new colour on a layer of its own, and lets that grow over the old one from where the mouse is.
fn cover(view: &mut View, face: &Face, surface: &Surface, (x, y): (f32, f32)) -> Option<Retained<CALayer>> {
    let (fit, scale) = (face.fit(), face.scale());
    let picture = {
        let mut picture = Canvas::new(fit * scale as f32, Canvas::cells(fit * scale as f32, rect(0.0, 0.0, SIZE.0, SIZE.1)));
        view.draw(&mut picture);
        image(picture)?
    };
    let bounds = face.bounds();
    let (x, y) = (f64::from(x * fit), f64::from(y * fit));
    let far = x.max(bounds.size.width - x).hypot(y.max(bounds.size.height - y));
    // SAFETY: the transform may be null, and the values are what these properties take.
    unsafe {
        let circle = |radius: f64| CGPath::with_ellipse_in_rect(NSRect::new(NSPoint::new(x - radius, y - radius), NSSize::new(radius * 2.0, radius * 2.0)), null());
        let (small, large) = (circle(0.5), circle(far));
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let mask = CAShapeLayer::new();
        mask.setFrame(bounds);
        mask.setPath(Some(&large));
        let grow = CABasicAnimation::animationWithKeyPath(Some(ns_string!("path")));
        grow.setFromValue(Some(&*(CFRetained::as_ptr(&small).as_ptr().cast::<AnyObject>())));
        grow.setToValue(Some(&*(CFRetained::as_ptr(&large).as_ptr().cast::<AnyObject>())));
        grow.setDuration(SPREAD);
        grow.setTimingFunction(Some(&CAMediaTimingFunction::functionWithName(kCAMediaTimingFunctionEaseInEaseOut)));
        mask.addAnimation_forKey(&grow, None);
        let layer = CALayer::new();
        layer.setFrame(bounds);
        layer.setContents(Some(&*(CFRetained::as_ptr(&picture).as_ptr().cast::<AnyObject>())));
        layer.setMask(Some(&mask));
        surface.layer().addSublayer(&layer);
        CATransaction::commit();
        Some(layer)
    }
}

/// HeyKeys' keycap as a picture, `size` points large.
pub fn keycap(size: f64, color: u32, down: bool) -> Option<Retained<NSImage>> {
    let pixels = (size * 2.0) as i32;
    let mut canvas = Canvas::new(1.0, [0, 0, pixels, pixels]);
    let color = crate::ui::paint::hex(color);
    crate::ui::logo(&mut canvas, rect(0.0, 0.0, pixels as f32, pixels as f32), color, color.text_on(), f32::from(u8::from(down)));
    Some(NSImage::initWithCGImage_size(NSImage::alloc(), &*image(canvas)?, NSSize::new(size, size)))
}

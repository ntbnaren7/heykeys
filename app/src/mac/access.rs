//! Tells VoiceOver what is in the window and in the notch. Nothing is made until it asks.

use super::window::Face;
use super::{APP, App, with};
use crate::ui::paint::Rect;
use crate::ui::{Act, Role, View};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::RefCell;
use std::collections::HashMap;

/// One thing that can be pressed or read out.
pub struct Part {
    act: Act,
    parent: Weak<NSView>,
}

define_class!(
    // SAFETY: NSAccessibilityElement is made to be subclassed.
    #[unsafe(super(NSAccessibilityElement, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HeyKeysElement"]
    #[ivars = Part]
    pub struct Element;

    impl Element {
        #[unsafe(method_id(accessibilityParent))]
        fn parent(&self) -> Option<Retained<AnyObject>> {
            self.ivars().parent.load().map(Into::into)
        }

        #[unsafe(method_id(accessibilityRole))]
        fn role(&self) -> Option<Retained<NSString>> {
            self.look(|_, role, _, _| {
                let role = unsafe {
                    match role {
                        Role::Button => NSAccessibilityButtonRole,
                        Role::Switch => NSAccessibilityCheckBoxRole,
                        Role::Choice => NSAccessibilityRadioButtonRole,
                        Role::Field => NSAccessibilityTextFieldRole,
                        Role::Slider => NSAccessibilitySliderRole,
                        Role::Text => NSAccessibilityStaticTextRole,
                    }
                };
                role.copy()
            })
        }

        #[unsafe(method_id(accessibilityLabel))]
        fn label(&self) -> Option<Retained<NSString>> {
            self.look(|name, _, _, _| NSString::from_str(name))
        }

        #[unsafe(method_id(accessibilityValue))]
        fn value(&self) -> Option<Retained<AnyObject>> {
            self.look(|name, role, on, view| match role {
                Role::Button => None,
                Role::Switch | Role::Choice => Some(NSNumber::new_i32(on.into()).into()),
                Role::Field => Some(NSString::from_str(&view.query).into()),
                Role::Slider => Some(NSNumber::new_f32(view.volume()).into()),
                Role::Text => Some(NSString::from_str(name).into()),
            }).flatten()
        }

        #[unsafe(method(setAccessibilityValue:))]
        fn set_value(&self, value: Option<&AnyObject>) {
            let Some(value) = value else { return };
            if let Some(words) = value.downcast_ref::<NSString>() {
                let words = words.to_string();
                self.change(|view| view.look_for(words));
            } else if let Some(level) = value.downcast_ref::<NSNumber>().map(|level| level.as_f32()) {
                self.change(|view| view.volume_to(level.clamp(0.0, 100.0)));
            }
        }

        #[unsafe(method_id(accessibilityMinValue))]
        fn least(&self) -> Option<Retained<AnyObject>> {
            Some(NSNumber::new_i32(0).into())
        }

        #[unsafe(method_id(accessibilityMaxValue))]
        fn most(&self) -> Option<Retained<AnyObject>> {
            Some(NSNumber::new_i32(100).into())
        }

        #[unsafe(method(accessibilityPerformIncrement))]
        fn more(&self) -> bool {
            self.change(|view| view.volume_to((view.volume() + 5.0).min(100.0)))
        }

        #[unsafe(method(accessibilityPerformDecrement))]
        fn less(&self) -> bool {
            self.change(|view| view.volume_to((view.volume() - 5.0).max(0.0)))
        }

        #[unsafe(method(accessibilityPerformPress))]
        fn press(&self) -> bool {
            let act = self.ivars().act;
            self.change(|view| if let Act::Key(id) = act { view.click(id) } else { view.act(act) })
        }

        #[unsafe(method(isAccessibilityFocused))]
        fn is_focused(&self) -> bool {
            self.look(|_, _, _, view| view.focus == Some(self.ivars().act)).unwrap_or(false)
        }

        #[unsafe(method(setAccessibilityFocused:))]
        fn set_focused(&self, focused: bool) {
            let act = self.ivars().act;
            self.change(|view| if focused { view.focus_on(Some(act)) });
        }

        /// Only the volume goes up and down.
        #[unsafe(method(isAccessibilitySelectorAllowed:))]
        fn allowed(&self, call: Sel) -> bool {
            let slider = self.look(|_, role, _, _| role == Role::Slider).unwrap_or(false);
            let steps = call == sel!(accessibilityPerformIncrement) || call == sel!(accessibilityPerformDecrement);
            if steps { slider } else { unsafe { msg_send![super(self), isAccessibilitySelectorAllowed: call] } }
        }

        #[unsafe(method(isAccessibilityElement))]
        fn accessible(&self) -> bool {
            true
        }

        #[unsafe(method(isAccessibilityEnabled))]
        fn enabled(&self) -> bool {
            true
        }

        #[unsafe(method(accessibilityFrame))]
        fn frame(&self) -> NSRect {
            let act = self.ivars().act;
            let (Some(parent), Some(area)) = (self.ivars().parent.load(), self.view(|view| view.area(act)).flatten()) else { return NSRect::ZERO };
            let fit = parent.downcast_ref::<Face>().map_or(1.0, Face::fit);
            let Rect { x, y, w, h } = area;
            let area = NSRect::new(NSPoint::new(f64::from(x * fit), f64::from(y * fit)), NSSize::new(f64::from(w * fit), f64::from(h * fit)));
            parent.window().map_or(NSRect::ZERO, |window| window.convertRectToScreen(parent.convertRect_toView(area, None)))
        }
    }
);

impl Element {
    fn window(&self) -> bool {
        self.ivars().parent.load().is_some_and(|parent| parent.downcast_ref::<Face>().is_some())
    }

    /// Reads from the view that this is a part of.
    fn view<T>(&self, read: impl FnOnce(&View) -> T) -> Option<T> {
        let app = APP.get()?;
        if self.window() {
            app.view.try_borrow().ok()?.as_ref().map(read)
        } else {
            let perch = app.perch.try_borrow().ok()?;
            let notch = perch.as_ref()?.notch.try_borrow().ok()?;
            Some(read(&notch.view))
        }
    }

    fn look<T>(&self, read: impl FnOnce(&str, Role, bool, &View) -> T) -> Option<T> {
        let act = self.ivars().act;
        self.view(|view| view.hits.iter().find(|hit| hit.act == act).map(|hit| read(&hit.name, hit.role, hit.on, view)))?
    }

    fn change(&self, change: impl FnOnce(&mut View)) -> bool {
        let window = self.window();
        let mut done = false;
        with(|app: &'static App| {
            done = if window { app.with(change).is_some() } else { app.with_notch(|notch| { change(&mut notch.view); notch.changed(); }).is_some() };
        });
        done
    }
}

/// The parts of one view that VoiceOver has asked for. Each stays the same object for as long as the view is there.
#[derive(Default)]
pub struct Elements(RefCell<HashMap<i32, Retained<Element>>>);

impl Elements {
    pub fn of(&self, parent: &NSView, act: Act) -> Retained<Element> {
        self.0.borrow_mut().entry(act.number()).or_insert_with(|| {
            let mtm = MainThreadMarker::from(parent);
            let element = Element::alloc(mtm).set_ivars(Part { act, parent: Weak::new(parent) });
            unsafe { msg_send![super(element), init] }
        }).clone()
    }

    pub fn list(&self, parent: &NSView, view: Option<&View>) -> Retained<NSArray> {
        let list: Vec<Retained<AnyObject>> = view.into_iter().filter(|view| !view.asleep).flat_map(|view| &view.hits).map(|hit| self.of(parent, hit.act).into()).collect();
        NSArray::from_retained_slice(&list)
    }

    /// Says that the Tab key reached something, if anyone has asked about it before.
    pub fn focused(&self, act: Act) {
        if let Some(element) = self.0.borrow().get(&act.number()) {
            unsafe { NSAccessibilityPostNotification(element, NSAccessibilityFocusedUIElementChangedNotification) };
        }
    }
}

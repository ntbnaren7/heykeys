//! Tells screen readers what is in the window. Windows' accessibility library is loaded only when one asks.

#![allow(non_upper_case_globals)] // Windows names its constants this way.

use super::App;
use crate::ui::{Act, Role};
use std::sync::OnceLock;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::*;
use windows::core::*;

/// The functions HeyKeys uses from UIAutomationCore.dll.
struct Library {
    answer: unsafe extern "system" fn(HWND, WPARAM, LPARAM, *mut core::ffi::c_void) -> LRESULT,
    host: unsafe extern "system" fn(HWND, *mut *mut core::ffi::c_void) -> HRESULT,
    raise: unsafe extern "system" fn(*mut core::ffi::c_void, UIA_EVENT_ID) -> HRESULT,
}

static LIBRARY: OnceLock<Option<Library>> = OnceLock::new();

fn library() -> Option<&'static Library> {
    LIBRARY.get_or_init(|| unsafe {
        let library = LoadLibraryExW(w!("UIAutomationCore.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let find = |name| GetProcAddress(library, name);
        // SAFETY: these are the functions' own signatures.
        Some(Library {
            answer: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(HWND, WPARAM, LPARAM, *mut core::ffi::c_void) -> LRESULT>(find(s!("UiaReturnRawElementProvider"))?),
            host: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(HWND, *mut *mut core::ffi::c_void) -> HRESULT>(find(s!("UiaHostProviderFromHwnd"))?),
            raise: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(*mut core::ffi::c_void, UIA_EVENT_ID) -> HRESULT>(find(s!("UiaRaiseAutomationEvent"))?),
        })
    }).as_ref()
}

/// Answers WM_GETOBJECT.
pub fn answer(app: &'static App, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    if lparam.0 as i32 != UiaRootObjectId {
        return None;
    }
    let root: IRawElementProviderSimple = Element { app, act: None }.into();
    Some(unsafe { (library()?.answer)(app.window, wparam, lparam, root.as_raw()) })
}

/// Tells screen readers, if any have asked before, that the Tab key reached something.
pub fn focused(app: &'static App, act: Act) {
    if let Some(library) = LIBRARY.get().and_then(Option::as_ref) {
        let element: IRawElementProviderSimple = Element { app, act: Some(act) }.into();
        let _ = unsafe { (library.raise)(element.as_raw(), UIA_AutomationFocusChangedEventId) };
    }
}

/// The window itself, or one thing in it. COM calls these on the window's own thread.
#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot, IInvokeProvider, IToggleProvider, ISelectionItemProvider, IRangeValueProvider, IValueProvider)]
struct Element {
    app: &'static App,
    act: Option<Act>,
}

struct Seen {
    area: crate::ui::paint::Rect,
    role: Role,
    name: String,
    on: bool,
}

fn gone() -> Error {
    HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32).into()
}

fn nothing<T>() -> Result<T> {
    Err(Error::empty())
}

impl Element {
    fn other(&self, act: Option<Act>) -> Element {
        Element { app: self.app, act }
    }

    fn acts(&self) -> Vec<Act> {
        self.app.view.try_borrow().ok().and_then(|view| Some(view.as_ref()?.hits.iter().map(|hit| hit.act).collect())).unwrap_or_default()
    }

    fn seen(&self) -> Result<Seen> {
        let view = self.app.view.try_borrow().map_err(|_| gone())?;
        let hit = view.as_ref().and_then(|view| view.hits.iter().find(|hit| Some(hit.act) == self.act)).ok_or_else(gone)?;
        Ok(Seen { area: hit.area, role: hit.role, name: hit.name.to_string(), on: hit.on })
    }

    fn press(&self) -> Result<()> {
        let act = self.act.ok_or_else(gone)?;
        self.app.with(|view| if let Act::Key(id) = act { view.click(id) } else { view.act(act) }).ok_or_else(gone)
    }

    fn volume(&self) -> f64 {
        self.app.view.try_borrow().ok().and_then(|view| Some(f64::from(view.as_ref()?.volume()))).unwrap_or_default()
    }
}

#[allow(non_snake_case)]
impl IRawElementProviderSimple_Impl for Element_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading)
    }

    fn GetPatternProvider(&self, pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
        let role = if self.act.is_some() { self.seen()?.role } else { Role::Text };
        match (pattern, role) {
            (UIA_InvokePatternId, Role::Button | Role::Choice) | (UIA_TogglePatternId, Role::Switch) | (UIA_SelectionItemPatternId, Role::Choice)
            | (UIA_RangeValuePatternId, Role::Slider) | (UIA_ValuePatternId, Role::Field) => Ok(self.to_interface::<IRawElementProviderSimple>().cast()?),
            _ => nothing(),
        }
    }

    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
        if self.act.is_none() {
            return Ok(if property == UIA_NamePropertyId { BSTR::from("HeyKeys").into() } else { VARIANT::default() });
        }
        let seen = self.seen()?;
        Ok(match property {
            UIA_NamePropertyId => BSTR::from(seen.name).into(),
            UIA_ControlTypePropertyId => match seen.role {
                Role::Button => UIA_ButtonControlTypeId,
                Role::Switch => UIA_CheckBoxControlTypeId,
                Role::Choice => UIA_RadioButtonControlTypeId,
                Role::Field => UIA_EditControlTypeId,
                Role::Slider => UIA_SliderControlTypeId,
                Role::Text => UIA_TextControlTypeId,
            }.0.into(),
            UIA_IsKeyboardFocusablePropertyId => (seen.role != Role::Text).into(),
            UIA_IsEnabledPropertyId => true.into(),
            UIA_HasKeyboardFocusPropertyId => self.app.view.try_borrow().is_ok_and(|view| view.as_ref().is_some_and(|view| view.focus == self.act)).into(),
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        if self.act.is_some() {
            return nothing();
        }
        let mut host = std::ptr::null_mut();
        unsafe {
            (library().ok_or_else(gone)?.host)(self.app.window, &mut host).ok()?;
            Ok(IRawElementProviderSimple::from_raw(host))
        }
    }
}

#[allow(non_snake_case)]
impl IRawElementProviderFragment_Impl for Element_Impl {
    fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let acts = self.acts();
        let at = self.act.and_then(|act| acts.iter().position(|other| *other == act));
        let next = match (direction, self.act) {
            (NavigateDirection_FirstChild, None) => acts.first(),
            (NavigateDirection_LastChild, None) => acts.last(),
            (NavigateDirection_Parent, Some(_)) => return Ok(self.other(None).into()),
            (NavigateDirection_NextSibling, Some(_)) => at.and_then(|at| acts.get(at + 1)),
            (NavigateDirection_PreviousSibling, Some(_)) => at.and_then(|at| acts.get(at.checked_sub(1)?)),
            _ => None,
        };
        next.map_or_else(nothing, |act| Ok(self.other(Some(*act)).into()))
    }

    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        let Some(act) = self.act else { return Ok(std::ptr::null_mut()) };
        unsafe {
            let id = SafeArrayCreateVector(VT_I4, 0, 2);
            for (at, part) in [UiaAppendRuntimeId as i32, act.number()].iter().enumerate() {
                SafeArrayPutElement(id, &(at as i32), std::ptr::from_ref(part).cast())?;
            }
            Ok(id)
        }
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        if self.act.is_none() {
            return Ok(UiaRect::default());
        }
        let area = self.seen()?.area;
        let scale = f64::from(self.app.scale.get());
        let mut corner = POINT::default();
        let _ = unsafe { ClientToScreen(self.app.window, &mut corner) };
        Ok(UiaRect { left: f64::from(corner.x) + f64::from(area.x) * scale, top: f64::from(corner.y) + f64::from(area.y) * scale, width: f64::from(area.w) * scale, height: f64::from(area.h) * scale })
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    fn SetFocus(&self) -> Result<()> {
        let act = self.act;
        self.app.with(|view| view.focus_on(act)).ok_or_else(gone)
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(self.other(None).into())
    }
}

#[allow(non_snake_case)]
impl IRawElementProviderFragmentRoot_Impl for Element_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let mut corner = POINT::default();
        let _ = unsafe { ClientToScreen(self.app.window, &mut corner) };
        let scale = f64::from(self.app.scale.get());
        let at = (((x - f64::from(corner.x)) / scale) as f32, ((y - f64::from(corner.y)) / scale) as f32);
        let act = self.app.view.try_borrow().ok().and_then(|view| view.as_ref()?.at(at.0, at.1));
        Ok(self.other(act).into())
    }

    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        let focus = self.app.view.try_borrow().ok().and_then(|view| view.as_ref()?.focus);
        focus.map_or_else(nothing, |act| Ok(self.other(Some(act)).into()))
    }
}

#[allow(non_snake_case)]
impl IInvokeProvider_Impl for Element_Impl {
    fn Invoke(&self) -> Result<()> {
        self.press()
    }
}

#[allow(non_snake_case)]
impl IToggleProvider_Impl for Element_Impl {
    fn Toggle(&self) -> Result<()> {
        self.press()
    }

    fn ToggleState(&self) -> Result<ToggleState> {
        Ok(if self.seen()?.on { ToggleState_On } else { ToggleState_Off })
    }
}

#[allow(non_snake_case)]
impl ISelectionItemProvider_Impl for Element_Impl {
    fn Select(&self) -> Result<()> {
        self.press()
    }

    fn AddToSelection(&self) -> Result<()> {
        self.press()
    }

    fn RemoveFromSelection(&self) -> Result<()> {
        Err(HRESULT(UIA_E_INVALIDOPERATION as i32).into())
    }

    fn IsSelected(&self) -> Result<BOOL> {
        Ok(self.seen()?.on.into())
    }

    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        nothing()
    }
}

#[allow(non_snake_case)]
impl IRangeValueProvider_Impl for Element_Impl {
    fn SetValue(&self, value: f64) -> Result<()> {
        self.app.with(|view| view.volume_to(value.clamp(0.0, 100.0) as f32)).ok_or_else(gone)
    }

    fn Value(&self) -> Result<f64> { Ok(self.volume()) }
    fn IsReadOnly(&self) -> Result<BOOL> { Ok(false.into()) }
    fn Maximum(&self) -> Result<f64> { Ok(100.0) }
    fn Minimum(&self) -> Result<f64> { Ok(0.0) }
    fn LargeChange(&self) -> Result<f64> { Ok(10.0) }
    fn SmallChange(&self) -> Result<f64> { Ok(1.0) }
}

#[allow(non_snake_case)]
impl IValueProvider_Impl for Element_Impl {
    fn SetValue(&self, value: &PCWSTR) -> Result<()> {
        let value = unsafe { value.to_string() }?;
        self.app.with(|view| view.look_for(value)).ok_or_else(gone)
    }

    fn Value(&self) -> Result<BSTR> {
        Ok(self.app.view.try_borrow().ok().and_then(|view| Some(BSTR::from(&view.as_ref()?.query))).unwrap_or_default())
    }

    fn IsReadOnly(&self) -> Result<BOOL> { Ok(false.into()) }
}

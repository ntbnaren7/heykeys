//! Pixels that HeyKeys and macOS share. A part that changed is copied into them, and macOS shows it without drawing
//! anything itself, which takes far less memory and time than `drawRect:`.

use crate::ui::paint::{Canvas, Rect};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::NSView;
use objc2_core_foundation::{CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_graphics::kCGColorSpaceSRGB;
use objc2_io_surface::*;
use objc2_quartz_core::{CALayer, CATransaction};
use std::cell::RefCell;
use std::ptr::null_mut;

pub struct Surface {
    layer: Retained<CALayer>,
    pixels: RefCell<Option<CFRetained<IOSurfaceRef>>>,
}

impl Surface {
    /// Takes over everything that a view shows.
    pub fn new(view: &NSView) -> Surface {
        let layer = CALayer::new();
        layer.setGeometryFlipped(true); // Everything in it is measured from the top, as in the view.
        view.setLayer(Some(&layer));
        view.setWantsLayer(true);
        Surface { layer, pixels: RefCell::new(None) }
    }

    pub fn layer(&self) -> &CALayer {
        &self.layer
    }

    /// Draws `areas` again. `whole` is every pixel of the view, and `scale` is how many of them a design pixel has.
    pub fn show(&self, scale: f32, whole: [i32; 4], areas: &[Rect], mut draw: impl FnMut(&mut Canvas)) {
        let [left, top, right, bottom] = whole;
        let (width, height) = ((right - left).max(1) as usize, (bottom - top).max(1) as usize);
        let mut pixels = self.pixels.borrow_mut();
        let fits = pixels.as_ref().is_some_and(|pixels| pixels.width() == width && pixels.height() == height);
        if !fits {
            *pixels = make(width, height);
        } else if areas.is_empty() {
            return;
        }
        let Some(pixels) = pixels.as_ref() else { return };
        let parts = if fits { areas.iter().map(|area| Canvas::cells(scale, *area)).collect() } else { vec![whole] };
        for [from_x, from_y, to_x, to_y] in parts {
            let cells = [from_x.max(left), from_y.max(top), to_x.min(right), to_y.min(bottom)];
            if cells[0] >= cells[2] || cells[1] >= cells[3] {
                continue;
            }
            let mut part = Canvas::new(scale, cells);
            draw(&mut part);
            copy(&part, pixels, (left, top));
        }
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        // The layer looks at its pixels again only when it is given different ones.
        // SAFETY: a layer takes a surface as its contents.
        unsafe {
            self.layer.setContents(None);
            self.layer.setContents(Some(&*CFRetained::as_ptr(pixels).as_ptr().cast::<AnyObject>()));
        }
        CATransaction::commit();
    }
}

fn copy(part: &Canvas, pixels: &IOSurfaceRef, (left, top): (i32, i32)) {
    // SAFETY: the surface is locked while it is written to, and `show` keeps the part inside it.
    unsafe {
        if pixels.lock(IOSurfaceLockOptions::empty(), null_mut()) != 0 {
            return;
        }
        let first = pixels.base_address().as_ptr().cast::<u8>();
        for (row, line) in part.pixels.chunks_exact(part.width as usize).enumerate() {
            let place = ((part.top - top) as usize + row) * pixels.bytes_per_row() + (part.left - left) as usize * 4;
            first.add(place).cast::<u32>().copy_from_nonoverlapping(line.as_ptr(), line.len());
        }
        pixels.unlock(IOSurfaceLockOptions::empty(), null_mut());
    }
}

fn make(width: usize, height: usize) -> Option<CFRetained<IOSurfaceRef>> {
    const BGRA: i32 = i32::from_be_bytes(*b"BGRA");
    let number = |value: i32| CFNumber::new_i32(value);
    let (wide, high, bytes, format) = (number(width as i32), number(height as i32), number(4), number(BGRA));
    // SAFETY: these are the types that the names stand for.
    unsafe {
        let names: [&CFString; 4] = [kIOSurfaceWidth, kIOSurfaceHeight, kIOSurfaceBytesPerElement, kIOSurfacePixelFormat];
        let values: [&CFType; 4] = [&wide, &high, &bytes, &format];
        let pixels = IOSurfaceRef::new(CFDictionary::from_slices(&names, &values).as_opaque())?;
        pixels.set_value(kIOSurfaceColorSpace, kCGColorSpaceSRGB);
        Some(pixels)
    }
}

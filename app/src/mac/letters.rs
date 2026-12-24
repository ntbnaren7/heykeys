//! Finds the outlines of characters that HeyKeys' own typeface doesn't have in the typefaces that come with macOS.

use crate::ui::font::Foreign;
use objc2_core_foundation::{CFRange, CFString, CGPoint, CGSize};
use objc2_core_graphics::{CGPath, CGPathElement, CGPathElementType};
use objc2_core_text::{CTFont, CTFontOrientation, CTFontUIFontType};
use std::ffi::c_void;
use std::ptr::{NonNull, null};

const EM: f64 = 1000.0;

type Point = (bool, f32, f32);

pub fn find(character: char) -> Option<Foreign> {
    let mut units = [0u16; 2];
    let count = character.encode_utf16(&mut units).len() as isize;
    let text = CFString::from_str(character.encode_utf8(&mut [0; 4]));
    let mut contours: Vec<Vec<Point>> = Vec::new();
    // SAFETY: the pointers are to arrays of the size given, and `gather` gets the list it expects.
    unsafe {
        let font = CTFont::new_ui_font_for_language(CTFontUIFontType::EmphasizedSystem, EM, None)?;
        let font = font.for_string(&text, CFRange { location: 0, length: count });
        let mut glyphs = [0u16; 2];
        // The font of last resort has a box for everything, which says less than a question mark.
        if font.post_script_name().to_string() == "LastResort" || !font.glyphs_for_characters(NonNull::from(&mut units).cast(), NonNull::from(&mut glyphs).cast(), count) {
            return None;
        }
        let mut advance = CGSize::default();
        font.advances_for_glyphs(CTFontOrientation::Default, NonNull::from(&mut glyphs[0]), &mut advance, 1);
        // A space, and a character that is only a picture, have no outline.
        if let Some(path) = font.path_for_glyph(glyphs[0], null()) {
            CGPath::apply(Some(&path), (&raw mut contours).cast(), Some(gather));
        }
        Some(Foreign { advance: (advance.width / EM) as f32, contours })
    }
}

unsafe extern "C-unwind" fn gather(contours: *mut c_void, element: NonNull<CGPathElement>) {
    // SAFETY: `find` passed its list, and the element has as many points as its kind says.
    let (contours, element) = unsafe { (&mut *contours.cast::<Vec<Vec<Point>>>(), element.as_ref()) };
    let at = |index: usize| {
        let CGPoint { x, y } = unsafe { *element.points.as_ptr().add(index) };
        ((x / EM) as f32, (y / EM) as f32)
    };
    let on = |(x, y): (f32, f32)| (true, x, y);
    if element.r#type == CGPathElementType::MoveToPoint {
        return contours.push(vec![on(at(0))]);
    }
    let Some(points) = contours.last_mut() else { return };
    match element.r#type {
        CGPathElementType::AddLineToPoint => points.push(on(at(0))),
        CGPathElementType::AddQuadCurveToPoint => {
            let bend = at(0);
            points.extend([(false, bend.0, bend.1), on(at(1))]);
        }
        CGPathElementType::AddCurveToPoint => {
            // The painter knows only the simpler curves, so this kind becomes short lines.
            let from = points.last().map_or((0.0, 0.0), |point| (point.1, point.2));
            let (a, b, to) = (at(0), at(1), at(2));
            points.extend((1..=10).map(|step| {
                let t = step as f32 / 10.0;
                let u = 1.0 - t;
                let mix = |from: f32, a: f32, b: f32, to: f32| u * u * u * from + 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t * to;
                (true, mix(from.0, a.0, b.0, to.0), mix(from.1, a.1, b.1, to.1))
            }));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_lends_missing_letters() {
        for (character, least) in [('ễ', 3), ('漢', 2), ('Ж', 1)] {
            let letter = find(character).unwrap();
            assert!(letter.contours.len() >= least && (0.3..1.3).contains(&letter.advance), "{character} has {} loops and is {} wide", letter.contours.len(), letter.advance);
            assert!(letter.contours.iter().flatten().all(|(_, x, y)| (-0.5..1.5).contains(x) && (-0.5..1.5).contains(y)));
        }
        assert!(find('\u{10fffd}').is_none());
    }
}

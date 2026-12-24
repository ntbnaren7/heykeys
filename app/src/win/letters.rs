//! Finds the outlines of characters that HeyKeys' own typeface doesn't have in the typefaces that come with Windows.

use crate::ui::font::Foreign;
use windows::Win32::Graphics::Gdi::*;
use windows::core::{PCWSTR, w};

const FACES: [PCWSTR; 7] = [w!("Segoe UI"), w!("Microsoft YaHei UI"), w!("Yu Gothic UI"), w!("Malgun Gothic"), w!("Nirmala UI"), w!("Leelawadee UI"), w!("Segoe UI Symbol")];
const EM: i32 = 1000;

pub fn find(character: char) -> Option<Foreign> {
    let mut units = [0u16; 2];
    let [unit] = *character.encode_utf16(&mut units) else { return None };
    unsafe {
        let canvas = CreateCompatibleDC(None);
        let found = FACES.iter().find_map(|face| {
            let font = CreateFontW(-EM, 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, OUT_TT_ONLY_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_QUALITY, 0, *face);
            let before = SelectObject(canvas, font.into());
            let found = outline(canvas, unit);
            SelectObject(canvas, before);
            let _ = DeleteObject(font.into());
            found
        });
        let _ = DeleteDC(canvas);
        found
    }
}

unsafe fn outline(canvas: HDC, unit: u16) -> Option<Foreign> {
    let mut place = 0u16;
    let text = [unit, 0];
    let one = FIXED { fract: 0, value: 1 };
    let matrix = MAT2 { eM11: one, eM22: one, ..Default::default() };
    let format = GET_GLYPH_OUTLINE_FORMAT(GGO_NATIVE.0 | GGO_GLYPH_INDEX.0 | GGO_UNHINTED.0);
    let mut metrics = GLYPHMETRICS::default();
    let data = unsafe {
        if GetGlyphIndicesW(canvas, PCWSTR(text.as_ptr()), 1, &mut place, GGI_MARK_NONEXISTING_GLYPHS) != 1 || place == 0xffff {
            return None;
        }
        let size = GetGlyphOutlineW(canvas, place.into(), format, &mut metrics, 0, None, &matrix);
        if size == u32::MAX {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        if size > 0 && GetGlyphOutlineW(canvas, place.into(), format, &mut metrics, size, Some(data.as_mut_ptr().cast()), &matrix) == u32::MAX {
            return None;
        }
        data
    };
    let em = EM as f32;
    let word = |at: usize| data.get(at..at + 2).map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]));
    let long = |at: usize| Some(usize::from(word(at)?) | usize::from(word(at + 2)?) << 16);
    let number = |at: usize| Some((f32::from(word(at + 2)? as i16) + f32::from(word(at)?) / 65_536.0) / em);
    let mut contours = Vec::new();
    let mut at = 0;
    while at < data.len() {
        // A loop's size, its kind, and where it starts, then its pieces.
        let end = at + long(at)?.max(16);
        let mut points = vec![(true, number(at + 8)?, number(at + 12)?)];
        at += 16;
        while at < end {
            let (kind, count) = (u32::from(word(at)?), usize::from(word(at + 2)?));
            for point in 0..count {
                let from = at + 4 + point * 8;
                points.push((kind == TT_PRIM_LINE || point + 1 == count, number(from)?, number(from + 4)?));
            }
            at += 4 + count * 8;
        }
        contours.push(points);
    }
    Some(Foreign { advance: f32::from(metrics.gmCellIncX) / em, contours })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_lends_missing_letters() {
        let letter = find('ễ').unwrap();
        assert!(letter.contours.len() >= 3 && (0.3..0.8).contains(&letter.advance));
        assert!(letter.contours.iter().flatten().all(|(_, x, y)| (-0.5..1.5).contains(x) && (-0.5..1.5).contains(y)));
        assert!(find('\u{10fffd}').is_none());
    }
}

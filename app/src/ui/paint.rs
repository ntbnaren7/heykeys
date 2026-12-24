//! A small painter that runs on the processor. It draws straight into the pixels of whatever part of the window needs
//! them, so HeyKeys never loads a graphics driver or keeps a picture of its window in memory.
//!
//! Everything is measured in the design's own pixels. `scale` turns them into the screen's.

use super::font::{self, Style};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

pub const fn hex(value: u32) -> Color {
    Color { r: (value >> 16 & 255) as f32 / 255.0, g: (value >> 8 & 255) as f32 / 255.0, b: (value & 255) as f32 / 255.0, a: 1.0 }
}

pub const BLACK: Color = hex(0);
pub const WHITE: Color = hex(0xffffff);
const DARK: Color = hex(0x1d1a16);
const LIGHT: Color = hex(0xfffaf2);

impl Color {
    pub fn fade(self, alpha: f32) -> Color {
        Color { a: self.a * alpha, ..self }
    }

    pub fn mix(self, other: Color, part: f32) -> Color {
        let mix = |a: f32, b: f32| a + (b - a) * part;
        Color { r: mix(self.r, other.r), g: mix(self.g, other.g), b: mix(self.b, other.b), a: mix(self.a, other.a) }
    }

    pub fn brighter(self, by: f32) -> Color {
        Color { r: (self.r * by).min(1.0), g: (self.g * by).min(1.0), b: (self.b * by).min(1.0), a: self.a }
    }

    /// Lightness, colourfulness, and hue in OKLCH, the space the design picks its colours in.
    pub fn oklch(self) -> (f32, f32, f32) {
        let [r, g, b] = [self.r, self.g, self.b].map(linear);
        let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
        let b = 0.025_904_038 * l + 0.782_771_77 * m - 0.808_675_77 * s;
        (0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, a.hypot(b), b.atan2(a))
    }

    pub fn from_oklch(light: f32, chroma: f32, hue: f32) -> Color {
        let (a, b) = (chroma * hue.cos(), chroma * hue.sin());
        let l = (light + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let m = (light - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let s = (light - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        let [r, g, b] = [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ].map(gamma);
        Color { r, g, b, a: 1.0 }
    }

    /// The same colour, lighter or darker.
    pub fn shift(self, by: f32) -> Color {
        let (l, c, h) = self.oklch();
        Color::from_oklch(l + by, c, h)
    }

    /// Mixed with black, as the exploded drawing's sides are.
    pub fn shaded(self, part: f32) -> Color {
        let (l, c, h) = self.oklch();
        Color::from_oklch(l * part, c * part, h)
    }

    /// Light or dark text, whichever reads better on this colour.
    pub fn text_on(self) -> Color {
        let [r, g, b] = [self.r, self.g, self.b].map(linear);
        if 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.2 { DARK } else { LIGHT }
    }
}

fn linear(value: f32) -> f32 {
    if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
}

fn gamma(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.003_130_8 { value * 12.92 } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn middle(self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn holds(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    pub fn grow(self, by: f32) -> Rect {
        rect(self.x - by, self.y - by, self.w + 2.0 * by, self.h + 2.0 * by)
    }

    pub fn moved(self, x: f32, y: f32) -> Rect {
        rect(self.x + x, self.y + y, self.w, self.h)
    }

    pub fn overlap(self, other: Rect) -> Rect {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        rect(x, y, (self.right().min(other.right()) - x).max(0.0), (self.bottom().min(other.bottom()) - y).max(0.0))
    }

    pub fn join(self, other: Rect) -> Rect {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        rect(x, y, self.right().max(other.right()) - x, self.bottom().max(other.bottom()) - y)
    }
}

/// How a keycap is built: the sizes of its skirt and top, and how strongly the light falls on it.
#[derive(Clone, Copy)]
pub struct Cap {
    pub radius: (f32, f32),
    /// From the skirt's edge to the top's: above, at the sides, and below.
    pub inset: (f32, f32, f32),
    /// How much darker the skirt is, at its upper part and at its lower edge.
    pub skirt: (f32, f32),
    /// Where on the skirt it begins to darken.
    pub from: f32,
    /// Shade at the skirt's sides, and how far it reaches.
    pub side: (f32, f32),
    pub shine: f32,
    pub rim: f32,
    pub shadow: f32,
}

/// Part of the window: `width` by `height` screen pixels whose corner is at (`left`, `top`) in the window.
pub struct Canvas {
    pub scale: f32,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    /// Blue, green, red, and coverage, from the top row down.
    pub pixels: Vec<u32>,
    clip: [i32; 4],
    cells: Vec<f32>,
}

fn pack(color: Color) -> u32 {
    let part = |value: f32| (value * 255.0 + 0.5) as u32;
    part(color.r) << 16 | part(color.g) << 8 | part(color.b)
}

fn over(pixel: &mut u32, color: u32, cover: f32) {
    let part = (cover * 256.0) as u32;
    if part == 0 {
        return;
    }
    if part >= 255 {
        *pixel = 0xff00_0000 | color;
        return;
    }
    // Two channels at a time.
    let (under, rest) = (*pixel, 256 - part);
    let odd = ((color >> 8 & 0xff | 0xff_0000) * part + (under >> 8 & 0xff_00ff) * rest) & 0xff00_ff00;
    let even = ((color & 0xff_00ff) * part + (under & 0xff_00ff) * rest) >> 8 & 0xff_00ff;
    *pixel = odd | even;
}

impl Canvas {
    /// `area` is in screen pixels: left, top, right, bottom.
    pub fn new(scale: f32, [left, top, right, bottom]: [i32; 4]) -> Canvas {
        let (width, height) = ((right - left).max(0), (bottom - top).max(0));
        Canvas { scale, left, top, width, height, pixels: vec![0; (width * height) as usize], clip: [left, top, left + width, top + height], cells: Vec::new() }
    }

    /// Screen pixels touched by an area of the design.
    pub fn cells(scale: f32, area: Rect) -> [i32; 4] {
        [(area.x * scale).floor() as i32, (area.y * scale).floor() as i32, (area.right() * scale).ceil() as i32, (area.bottom() * scale).ceil() as i32]
    }

    /// Writes a picture that the tests can be judged by.
    #[cfg(test)]
    pub fn save(&self, path: &std::path::Path) {
        let size = (self.pixels.len() * 4) as u32;
        let mut file = Vec::from(b"BM".as_slice());
        for number in [size + 54, 0, 54, 40, self.width as u32, (-self.height) as u32, 1 | 32 << 16, 0, size, 0, 0, 0, 0] {
            file.extend(number.to_le_bytes());
        }
        file.extend(self.pixels.iter().flat_map(|pixel| pixel.to_le_bytes()));
        std::fs::write(path.with_extension("bmp"), file).unwrap();
    }

    fn within(&self, [left, top, right, bottom]: [i32; 4]) -> Option<[i32; 4]> {
        let [a, b, c, d] = self.clip;
        let area = [left.max(a), top.max(b), right.min(c), bottom.min(d)];
        (area[0] < area[2] && area[1] < area[3]).then_some(area)
    }

    pub fn sees(&self, area: Rect) -> bool {
        self.within(Self::cells(self.scale, area)).is_some()
    }

    /// Draws only inside `area` while `paint` runs.
    pub fn inside(&mut self, area: Rect, paint: impl FnOnce(&mut Canvas)) {
        let before = self.clip;
        if let Some(clip) = self.within(self.snap(area)) {
            self.clip = clip;
            paint(self);
            self.clip = before;
        }
    }

    fn row(&mut self, y: i32, from: i32, to: i32) -> &mut [u32] {
        let start = ((y - self.top) * self.width - self.left) as isize;
        &mut self.pixels[(start + from as isize) as usize..(start + to as isize) as usize]
    }

    fn snap(&self, area: Rect) -> [i32; 4] {
        let at = |value: f32| (value * self.scale).round() as i32;
        [at(area.x), at(area.y), at(area.right()), at(area.bottom())]
    }

    /// Asks `color` for every pixel in `area`, at the pixel's middle.
    pub fn shade(&mut self, area: Rect, color: impl Fn(f32, f32) -> Color) {
        let Some([left, top, right, bottom]) = self.within(Self::cells(self.scale, area)) else { return };
        let step = 1.0 / self.scale;
        for y in top..bottom {
            let down = (y as f32 + 0.5) * step;
            for (at, pixel) in self.row(y, left, right).iter_mut().enumerate() {
                let color = color(((left + at as i32) as f32 + 0.5) * step, down);
                if color.a > 0.0 {
                    over(pixel, pack(color), color.a.min(1.0));
                }
            }
        }
    }

    /// Runs `paint` over each row of a rounded box with the row, its first column, its pixels, and how much of each is covered.
    fn rounded(&mut self, area: Rect, radius: f32, mut paint: impl FnMut(i32, i32, &mut u32, f32)) {
        let shape = self.snap(area);
        let Some([left, top, right, bottom]) = self.within(shape) else { return };
        let [x0, y0, x1, y1] = shape.map(|edge| edge as f32);
        let radius = (radius * self.scale).min((x1 - x0) / 2.0).min((y1 - y0) / 2.0);
        for y in top..bottom {
            let middle = y as f32 + 0.5;
            let dy = (y0 + radius - middle).max(middle - (y1 - radius));
            for (at, pixel) in self.row(y, left, right).iter_mut().enumerate() {
                let x = left + at as i32;
                let mut cover = 1.0;
                if dy > 0.0 {
                    let middle = x as f32 + 0.5;
                    let dx = (x0 + radius - middle).max(middle - (x1 - radius));
                    if dx > 0.0 {
                        cover = (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
                    }
                }
                if cover > 0.0 {
                    paint(x, y, pixel, cover);
                }
            }
        }
    }

    pub fn fill(&mut self, area: Rect, radius: f32, color: Color) {
        let flat = pack(color);
        if radius == 0.0 && color.a >= 1.0 {
            if let Some([left, top, right, bottom]) = self.within(self.snap(area)) {
                for y in top..bottom {
                    self.row(y, left, right).fill(0xff00_0000 | flat);
                }
            }
            return;
        }
        self.rounded(area, radius, |_, _, pixel, cover| over(pixel, flat, cover * color.a));
    }

    /// A line just inside the edge of a rounded box.
    pub fn outline(&mut self, area: Rect, radius: f32, width: f32, color: Color) {
        let edge = distance(area, radius);
        let scale = self.scale;
        let hollow = area.grow(-radius.max(width) - 1.0);
        self.shade(area.grow(1.0), |x, y| {
            if hollow.holds(x, y) {
                return color.fade(0.0);
            }
            let away = edge(x, y);
            color.fade((0.5 - away * scale).clamp(0.0, 1.0) * (0.5 + (away + width) * scale).clamp(0.0, 1.0))
        });
    }

    /// A soft shadow. `area` is where the shadow falls, before it blurs.
    pub fn shadow(&mut self, area: Rect, radius: f32, blur: f32, color: Color) {
        let edge = distance(area, radius);
        self.shade(area.grow(blur), |x, y| {
            let part = (0.5 - edge(x, y) / (2.0 * blur)).clamp(0.0, 1.0);
            color.fade(part * part * (3.0 - 2.0 * part))
        });
    }

    /// A rounded line through `points`.
    pub fn stroke(&mut self, points: &[(f32, f32)], width: f32, color: Color) {
        let first = points.first().copied().unwrap_or_default();
        let area = points.iter().fold(rect(first.0, first.1, 0.0, 0.0), |area, point| area.join(rect(point.0, point.1, 0.0, 0.0)));
        let scale = self.scale;
        if !self.sees(area.grow(width)) {
            return;
        }
        self.shade(area.grow(width), |x, y| {
            let away = points.windows(2).map(|line| to_line((x, y), line[0], line[1])).fold(f32::MAX, f32::min);
            color.fade((0.5 + (width / 2.0 - away) * scale).clamp(0.0, 1.0))
        });
    }

    /// Fills the outline made by `lines`, which are in screen pixels and form closed loops.
    pub fn path(&mut self, lines: &[[f32; 4]], color: Color) {
        let Some(first) = lines.first() else { return };
        let mut area = [first[0], first[1], first[0], first[1]];
        for [x, y, _, _] in lines {
            area = [area[0].min(*x), area[1].min(*y), area[2].max(*x), area[3].max(*y)];
        }
        let shape = [area[0].floor() as i32, area[1].floor() as i32, area[2].ceil() as i32 + 1, area[3].ceil() as i32 + 1];
        let Some([left, top, right, bottom]) = self.within(shape) else { return };
        let (width, height) = ((shape[2] - shape[0]) as usize + 1, (shape[3] - shape[1]) as usize);
        let mut cells = std::mem::take(&mut self.cells);
        cells.clear();
        cells.resize(width * height, 0.0);
        for [x0, y0, x1, y1] in lines {
            cross(&mut cells, width, [x0 - shape[0] as f32, y0 - shape[1] as f32, x1 - shape[0] as f32, y1 - shape[1] as f32]);
        }
        let flat = pack(color);
        for y in top..bottom {
            let row = &cells[(y - shape[1]) as usize * width..];
            let skipped = (left - shape[0]) as usize;
            let mut sum: f32 = row[..skipped].iter().sum();
            for (pixel, cell) in self.row(y, left, right).iter_mut().zip(&row[skipped..]) {
                sum += cell;
                over(pixel, flat, sum.abs().min(1.0) * color.a);
            }
        }
        self.cells = cells;
    }

    pub fn polygon(&mut self, points: &[(f32, f32)], color: Color) {
        let scale = self.scale;
        let lines: Vec<[f32; 4]> = (0..points.len()).map(|at| {
            let (a, b) = (points[at], points[(at + 1) % points.len()]);
            [a.0 * scale, a.1 * scale, b.0 * scale, b.1 * scale]
        }).collect();
        self.path(&lines, color);
    }

    /// Writes one line and returns where it ends.
    pub fn text(&mut self, x: f32, baseline: f32, text: &str, style: &Style, color: Color) -> f32 {
        let scale = self.scale;
        let baseline = (baseline * scale).round();
        let mut lines = Vec::new();
        let seen = baseline + style.size * scale >= self.clip[1] as f32 && baseline - style.size * 1.2 * scale <= self.clip[3] as f32;
        font::lay(text, style, |glyph, at| {
            let left = (x + at) * scale;
            if seen && left < self.clip[2] as f32 && left + style.size * 2.0 * scale > self.clip[0] as f32 {
                lines.clear();
                font::outline(glyph, style, left, baseline, scale, &mut lines);
                self.path(&lines, color);
            }
        }) + x
    }

    /// A line of text inside a box, placed by `along`: 0 is left, 0.5 is centred, and 1 is right.
    pub fn label(&mut self, area: Rect, text: &str, style: &Style, color: Color, along: f32) {
        let x = area.x + (area.w - font::width(text, style)) * along;
        self.text(x, font::baseline(area.y, area.h, style.size), text, style, color);
    }

    /// A keycap, and where its top is.
    pub fn cap(&mut self, area: Rect, build: &Cap, color: Color, sink: f32) -> Rect {
        let (above, side, below) = build.inset;
        let top = rect(area.x + side, area.y + above + sink, area.w - 2.0 * side, area.h - above - below);
        if !self.sees(area.grow(5.0)) {
            return top;
        }
        if build.shadow > 0.0 {
            let (drop, blur) = if sink > 0.0 { (0.0, 1.0) } else { (2.0, 3.0) };
            self.shadow(area.moved(0.0, drop), build.radius.0, blur, BLACK.fade(build.shadow));
        }
        let (upper, lower) = (color.shift(-build.skirt.0), color.shift(-build.skirt.1));
        let step = 1.0 / self.scale;
        let (depth, reach) = build.side;
        self.rounded(area, build.radius.0, |x, y, pixel, cover| {
            let part = (((y as f32 + 0.5) * step - area.y) / area.h - build.from) / (1.0 - build.from);
            let x = (x as f32 + 0.5) * step;
            let edge = (x - area.x).min(area.right() - x);
            let shade = depth * (1.0 - edge / reach).max(0.0);
            over(pixel, pack(upper.mix(lower, part.clamp(0.0, 1.0)).mix(BLACK, shade)), cover);
        });
        let shine = build.shine;
        self.rounded(top, build.radius.1, |x, _, pixel, cover| {
            let part = 1.0 - (((x as f32 + 0.5) * step - top.x) / top.w * 2.0 - 1.0).abs();
            let hidden = 0.05 + (shine - 0.05) * part;
            let light = |channel: f32| channel * (1.0 - hidden) + shine * part;
            over(pixel, pack(Color { r: light(color.r), g: light(color.g), b: light(color.b), a: 1.0 }), cover);
        });
        self.rim(top, build.radius.1, WHITE.fade(build.rim));
        top
    }

    /// The light along the upper edge of a rounded box.
    pub fn rim(&mut self, area: Rect, radius: f32, color: Color) {
        let scale = self.scale;
        // One design pixel, and never thinner than one on the screen.
        let thick = scale.round().max(1.0) / scale;
        let (edge, inner) = (distance(area, radius), distance(area.moved(0.0, thick), radius));
        self.shade(rect(area.x, area.y, area.w, radius + thick), |x, y| {
            let cover = |away: f32| (0.5 - away * scale).clamp(0.0, 1.0);
            color.fade(cover(edge(x, y)) * (1.0 - cover(inner(x, y))))
        });
    }
}

/// How far a point is outside a rounded box. Inside, it is negative.
pub fn distance(area: Rect, radius: f32) -> impl Fn(f32, f32) -> f32 {
    let (cx, cy) = area.middle();
    let radius = radius.min(area.w / 2.0).min(area.h / 2.0);
    let (w, h) = (area.w / 2.0 - radius, area.h / 2.0 - radius);
    move |x, y| {
        let (dx, dy) = ((x - cx).abs() - w, (y - cy).abs() - h);
        dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
    }
}

pub fn to_line(point: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let along = if length == 0.0 { 0.0 } else { (((point.0 - a.0) * dx + (point.1 - a.1) * dy) / length).clamp(0.0, 1.0) };
    (point.0 - a.0 - along * dx).hypot(point.1 - a.1 - along * dy)
}

/// Adds the area to the right of a line to `cells`, so that summing a row gives how much of each pixel is covered.
fn cross(cells: &mut [f32], width: usize, [x0, y0, x1, y1]: [f32; 4]) {
    if y0 == y1 {
        return;
    }
    let (turn, x0, y0, x1, y1) = if y0 < y1 { (1.0, x0, y0, x1, y1) } else { (-1.0, x1, y1, x0, y0) };
    let slope = (x1 - x0) / (y1 - y0);
    let mut x = x0;
    for y in y0 as usize..(y1.ceil() as usize).min(cells.len() / width) {
        let row = y * width;
        let tall = ((y + 1) as f32).min(y1) - (y as f32).max(y0);
        let next = x + slope * tall;
        let whole = tall * turn;
        let (low, high) = if x < next { (x, next) } else { (next, x) };
        let (first, last) = (low.floor(), high.ceil());
        let at = row + first as usize;
        if last <= first + 1.0 {
            let part = 0.5 * (low + high) - first;
            cells[at] += whole * (1.0 - part);
            cells[at + 1] += whole * part;
        } else {
            let per = 1.0 / (high - low);
            let near = 1.0 - (low - first);
            let a0 = 0.5 * per * near * near;
            let far = high - last + 1.0;
            let am = 0.5 * per * far * far;
            let cells = &mut cells[at..];
            cells[0] += whole * a0;
            let count = (last - first) as usize;
            if count == 2 {
                cells[1] += whole * (1.0 - a0 - am);
            } else {
                let a1 = per * (1.5 - (low - first));
                cells[1] += whole * (a1 - a0);
                for cell in &mut cells[2..count - 1] {
                    *cell += whole * per;
                }
                cells[count - 1] += whole * (1.0 - a1 - (count - 3) as f32 * per - am);
            }
            cells[count] += whole * am;
        }
        x = next;
    }
}

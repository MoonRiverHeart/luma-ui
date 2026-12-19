use crate::text::Fonts;
use crate::typography::{
    self, Align, FontMetrics, GlyphMetrics, LayoutOptions, LineMetrics, TextLayout,
};
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

/// Opaque sRGB, written as 0xRRGGBB.
pub type Color = u32;

pub(crate) fn rgb(c: Color) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255)
}

fn solid(color: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(rgb(color));
    p
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            x,
            y,
            w: w.max(0.),
            h: h.max(0.),
        }
    }

    pub fn inset(self, n: f32) -> Self {
        Self::new(self.x + n, self.y + n, self.w - 2. * n, self.h - 2. * n)
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn cx(self) -> f32 {
        self.x + self.w * 0.5
    }
    pub fn cy(self) -> f32 {
        self.y + self.h * 0.5
    }

    pub fn contains(self, [x, y]: [f32; 2]) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }

    pub fn rounded_path(self, radius: f32) -> Option<Path> {
        let r = radius.min(self.w * 0.5).min(self.h * 0.5);
        let (x, y, w, h) = (self.x, self.y, self.right(), self.bottom());
        if r <= 0. {
            return Some(PathBuilder::from_rect(tiny_skia::Rect::from_xywh(
                x, y, self.w, self.h,
            )?));
        }
        let k = r * 0.447715;
        let mut p = PathBuilder::new();
        p.move_to(x + r, y);
        p.line_to(w - r, y);
        p.cubic_to(w - k, y, w, y + k, w, y + r);
        p.line_to(w, h - r);
        p.cubic_to(w, h - k, w - k, h, w - r, h);
        p.line_to(x + r, h);
        p.cubic_to(x + k, h, x, h - k, x, h - r);
        p.line_to(x, y + r);
        p.cubic_to(x, y + k, x + k, y, x + r, y);
        p.close();
        p.finish()
    }
}

#[derive(Clone, Copy)]
pub struct Text {
    pub size: f32,
    pub color: Color,
    bold: bool,
    serif: bool,
    align: Align,
}

impl Text {
    pub fn new(size: f32, color: Color) -> Self {
        Self {
            size,
            color,
            bold: false,
            serif: false,
            align: Align::Start,
        }
    }
    pub fn serif(mut self) -> Self {
        self.serif = true;
        self
    }
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
    pub fn center(mut self) -> Self {
        self.align = Align::Center;
        self
    }
    pub fn right(mut self) -> Self {
        self.align = Align::End;
        self
    }
}

// Four 8-bit channels in 16-bit lanes. Convex interpolation cannot carry
// into the next lane, even with the bias for rounding to the nearest byte.
fn expand(px: [u8; 4]) -> u64 {
    let n = u32::from_le_bytes(px) as u64;
    (n | (n << 24)) & 0x00ff00ff00ff00ff
}

fn lerp(a: u64, b: u64, t: u64) -> u64 {
    ((a * (256 - t) + b * t + 0x0080008000800080) >> 8) & 0x00ff00ff00ff00ff
}

fn blend(src: [u8; 4], dst: &mut [u8; 4]) {
    match src[3] {
        255 => *dst = src,
        0 => (),
        alpha => {
            for i in 0..3 {
                dst[i] = (src[i] as u16 + (dst[i] as u16 * (255 - alpha) as u16 + 127) / 255) as u8;
            }
        }
    }
}

struct BitmapMetrics<'a> {
    fonts: &'a mut Fonts,
    px: f32,
    bold: bool,
    serif: bool,
}

impl FontMetrics for BitmapMetrics<'_> {
    fn line_metrics(&self) -> LineMetrics {
        let (ascent, line_height) = self.fonts.line_metrics(self.px, self.bold, self.serif);
        LineMetrics {
            ascent,
            line_height,
        }
    }

    fn glyph(&mut self, character: char) -> GlyphMetrics {
        let g = self.fonts.glyph(character, self.px, self.bold, self.serif);
        GlyphMetrics {
            advance_x: g.advance,
            bearing_x: g.left as f32,
            bearing_y: -g.top as f32,
            width: g.width as f32,
            height: g.mask.len().checked_div(g.width).unwrap_or(0) as f32,
            ..Default::default()
        }
    }
}

pub struct Painter<'a> {
    pub(crate) style: crate::Style,
    pub(crate) target: &'a mut Pixmap,
    pub(crate) fonts: &'a mut Fonts,
    pub(crate) scale: f32,
    pub(crate) resizing: bool,
    pub(crate) bounds: Rect,
}

impl Painter<'_> {
    pub fn style(&self) -> crate::Style {
        self.style
    }
    /// Draw a button, chip or input using the active geometry.
    pub fn control(&mut self, r: Rect, classic_radius: f32, c: Color) {
        self.rounded(r, self.style.radius(r, classic_radius), c)
    }
    pub fn panel(&mut self, r: Rect, t: crate::Theme) {
        let radius = self.style.panel_radius.unwrap_or(18.);
        self.rounded(r, radius, t.border);
        self.rounded(r.inset(1.), (radius - 1.).max(0.), t.surface);
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    fn transform(&self) -> Transform {
        Transform::from_scale(self.scale, self.scale)
    }

    pub fn path(&mut self, path: &Path, color: Color) {
        self.target.fill_path(
            path,
            &solid(color),
            FillRule::Winding,
            self.transform(),
            None,
        );
    }

    pub fn rounded(&mut self, r: Rect, radius: f32, color: Color) {
        if let Some(path) = r.rounded_path(radius) {
            self.path(&path, color);
        }
    }

    pub fn circle(&mut self, x: f32, y: f32, radius: f32, color: Color) {
        if let Some(path) = PathBuilder::from_circle(x, y, radius) {
            self.path(&path, color);
        }
    }

    pub fn stroke(&mut self, path: &Path, width: f32, color: Color) {
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        self.target
            .stroke_path(path, &solid(color), &stroke, self.transform(), None);
    }

    pub fn line(&mut self, points: &[(f32, f32)], width: f32, color: Color) {
        let Some((&(x, y), rest)) = points.split_first() else {
            return;
        };
        let mut p = PathBuilder::new();
        p.move_to(x, y);
        for &(x, y) in rest {
            p.line_to(x, y);
        }
        if let Some(path) = p.finish() {
            self.stroke(&path, width, color);
        }
    }

    /// While the surface is changing size, keep expensive layers cached.
    /// One final frame is requested at the settled resolution.
    pub fn is_resizing(&self) -> bool {
        self.resizing
    }

    /// Stretch an existing layer to a logical rectangle without allocating an image.
    pub fn image_fit(&mut self, area: Rect, pixels: &Pixmap) {
        self.image_region(area, pixels, Rect::new(0., 0., 1., 1.));
    }

    pub(crate) fn image_region(&mut self, area: Rect, pixels: &Pixmap, uv: Rect) {
        let s = self.scale;
        let (w, h) = ((area.w * s).round(), (area.h * s).round());
        if w <= 0. || h <= 0. {
            return;
        }
        if w == pixels.width() as f32
            && h == pixels.height() as f32
            && uv == Rect::new(0., 0., 1., 1.)
        {
            return self.image(area.x, area.y, pixels);
        }
        let (x, y) = ((area.x * s).round() as i64, (area.y * s).round() as i64);
        let stride = self.target.width() as i64;
        let cols = x.max(0)..x.saturating_add(w as i64).min(stride);
        let rows = y.max(0)..y.saturating_add(h as i64).min(self.target.height() as i64);
        if cols.is_empty() || rows.is_empty() {
            return;
        }

        // Bilinear sampling at pixel centers. Precompute only the visible columns.
        let sample = |pos: i64, len: f32, count: usize, start: f32, span: f32| {
            let u = (start * count as f32 + (pos as f32 + 0.5) * count as f32 * span / len - 0.5)
                .clamp(0., (count - 1) as f32);
            let i = u as usize;
            (
                i,
                (i + 1).min(count - 1),
                ((u - i as f32) * 256.).round() as u64,
            )
        };
        let sw = pixels.width() as usize;
        let offset = cols.start as usize;
        let xs: Vec<_> = cols.map(|i| sample(i - x, w, sw, uv.x, uv.w)).collect();
        let src = pixels.data().as_chunks::<4>().0;
        let dst = self.target.data_mut().as_chunks_mut::<4>().0;
        for row in rows {
            let (a, b, t) = sample(row - y, h, pixels.height() as usize, uv.y, uv.h);
            let upper = &src[a * sw..(a + 1) * sw];
            let lower = &src[b * sw..(b + 1) * sw];
            let start = row as usize * stride as usize + offset;
            for (pixel, &(i, j, u)) in dst[start..start + xs.len()].iter_mut().zip(&xs) {
                let top = lerp(expand(upper[i]), expand(upper[j]), u);
                let bot = lerp(expand(lower[i]), expand(lower[j]), u);
                let rgba = lerp(top, bot, t);
                blend(((rgba | (rgba >> 24)) as u32).to_le_bytes(), pixel);
            }
        }
    }

    /// Fill a surface from an opaque image. Reuses the same gradient during resize.
    pub fn background(&mut self, pixels: &Pixmap) {
        if self.target.width() == pixels.width() && self.target.height() == pixels.height() {
            self.target.data_mut().copy_from_slice(pixels.data());
            return;
        }
        let (sw, sh) = (pixels.width() as usize, pixels.height() as usize);
        let (w, h) = (self.target.width() as usize, self.target.height() as usize);
        let xs: Vec<_> = (0..w).map(|x| x * sw / w).collect();
        for (y, row) in self.target.pixels_mut().chunks_exact_mut(w).enumerate() {
            let start = (y * sh / h) * sw;
            let src = &pixels.pixels()[start..start + sw];
            for (dst, &x) in row.iter_mut().zip(&xs) {
                *dst = src[x];
            }
        }
    }

    /// Blit a cached, physical-resolution layer.
    pub fn image(&mut self, x: f32, y: f32, pixels: &Pixmap) {
        // Native-size images need no sampling. Copy opaque pixels directly
        // and blend only translucent edges, using premultiplied RGBA.
        let (x, y) = (
            (x * self.scale).round() as i64,
            (y * self.scale).round() as i64,
        );
        let (w, h) = (self.target.width() as i64, self.target.height() as i64);
        let (sw, sh) = (pixels.width() as i64, pixels.height() as i64);
        let left = x.max(0);
        let width = (x.saturating_add(sw).min(w) - left).max(0) as usize;
        if width == 0 {
            return;
        }
        for row in y.max(0)..y.saturating_add(sh).min(h) {
            let src = ((row - y) * sw + left - x) as usize * 4;
            let dst = (row * w + left) as usize * 4;
            let source = &pixels.data()[src..src + width * 4];
            let target = &mut self.target.data_mut()[dst..dst + width * 4];
            for (src, dst) in source
                .as_chunks::<4>()
                .0
                .iter()
                .zip(target.as_chunks_mut::<4>().0)
            {
                blend(*src, dst);
            }
        }
    }

    fn metrics(&mut self, style: Text) -> BitmapMetrics<'_> {
        BitmapMetrics {
            fonts: self.fonts,
            px: style.size * self.scale,
            bold: style.bold,
            serif: style.serif,
        }
    }

    /// Measure in logical pixels, preserving explicit line breaks.
    pub fn measure_size(&mut self, text: &str, style: Text) -> (f32, f32) {
        let (w, h) = typography::measure(text, &mut self.metrics(style));
        (w / self.scale, h / self.scale)
    }

    pub fn measure(&mut self, text: &str, style: Text) -> f32 {
        self.measure_size(text, style).0
    }

    /// Byte boundary nearest the given horizontal offset in a single line.
    pub fn hit_test_text(&mut self, text: &str, style: Text, x: f32) -> usize {
        let layout = TextLayout::new(text, &mut self.metrics(style), Default::default());
        layout.byte_at(layout.hit_test(x * self.scale, layout.line_height * 0.5))
    }

    pub fn text(&mut self, rect: Rect, text: &str, style: Text) {
        self.text_at(rect, text, style, 0.);
    }

    pub(crate) fn text_at(&mut self, clip: Rect, text: &str, style: Text, offset: f32) {
        if text.is_empty() || clip.w <= 0. || clip.h <= 0. {
            return;
        }
        let s = self.scale;
        let options = LayoutOptions {
            bounds: Rect::new((clip.x + offset) * s, clip.y * s, clip.w * s, clip.h * s),
            horizontal: style.align,
            vertical: Align::Center,
            ..Default::default()
        };
        let layout = TextLayout::new(text, &mut self.metrics(style), options);
        let stride = self.target.width() as i32;
        let end_x = ((clip.right() * s).round() as i32).min(stride);
        let end_y = ((clip.bottom() * s).round() as i32).min(self.target.height() as i32);
        let start_x = ((clip.x * s).round() as i32).max(0);
        let start_y = ((clip.y * s).round() as i32).max(0);
        let pixels = self.target.data_mut();
        let [_, r, g, b] = style.color.to_be_bytes();
        for positioned in &layout.glyphs {
            let x = positioned.x.round() as i32;
            let y = positioned.y.round() as i32;
            let width = positioned.width as i32;
            let height = positioned.height as i32;
            if x >= end_x || x + width <= start_x || y >= end_y || y + height <= start_y {
                continue;
            }
            let glyph = self.fonts.glyph(
                positioned.character,
                style.size * s,
                style.bold,
                style.serif,
            );
            for py in y.max(start_y)..(y + height).min(end_y) {
                for px in x.max(start_x)..(x + width).min(end_x) {
                    let a = glyph.mask[((py - y) * width + px - x) as usize] as u16;
                    if a == 0 {
                        continue;
                    }
                    let i = (py as usize * stride as usize + px as usize) * 4;
                    for (dst, src) in pixels[i..i + 3].iter_mut().zip([r, g, b]) {
                        *dst = ((src as u16 * a + *dst as u16 * (255 - a) + 127) / 255) as u8;
                    }
                }
            }
        }
    }
}

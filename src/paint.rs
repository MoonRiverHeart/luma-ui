mod glass;
mod layers;
pub use layers::CircularSprite;
mod retained;
mod spans;
use crate::text::Fonts;
use crate::typography::{
    self, Align, FontMetrics, GlyphMetrics, LayoutOptions, LineMetrics, TextLayout,
};
use retained::Op;
pub(crate) use retained::Patch;
pub use retained::RetainedFrame;
pub(crate) use retained::Scene;
pub(crate) use spans::{Corners, Discs};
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

#[derive(Clone, Copy, PartialEq)]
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
    pub(crate) offset: [f32; 2],
    pub(crate) target: &'a mut Pixmap,
    pub(crate) fonts: &'a mut Fonts,
    pub(crate) clear: Option<Color>,
    pub(crate) scene: Option<&'a mut Scene>,
    pub(crate) discs: &'a mut Discs,
    pub(crate) corners: &'a mut Corners,
    pub(crate) layouts: &'a mut crate::TextCache,
    pub(crate) scale: f32,
    pub(crate) resizing: bool,
    pub(crate) bounds: Rect,
}

impl Painter<'_> {
    // dark_mode or a custom background can replace the default clear.
    pub(crate) fn flush_clear(&mut self) {
        if let Some(c) = self.clear.take() {
            self.target.fill(rgb(c));
        }
    }

    fn positioned(&self, r: Rect) -> Rect {
        Rect {
            x: r.x + self.offset[0],
            y: r.y + self.offset[1],
            ..r
        }
    }
    fn translated_path(&self, path: &Path) -> Option<Path> {
        path.clone()
            .transform(Transform::from_translate(self.offset[0], self.offset[1]))
    }
    pub fn style(&self) -> crate::Style {
        self.style
    }
    /// Draw a button, chip or input using the active geometry.
    pub fn control(&mut self, r: Rect, classic_radius: f32, c: Color) {
        self.rounded(r, self.style.radius(r, classic_radius), c)
    }
    pub fn panel(&mut self, r: Rect, t: crate::Theme) {
        self.framed(
            r,
            self.style.panel_radius.unwrap_or(18.),
            t.border,
            t.surface,
        );
    }

    pub fn framed(&mut self, r: Rect, radius: f32, edge: Color, face: Color) {
        let r = self.positioned(r);
        if let Some(scene) = &mut self.scene {
            scene.ops.push(Op::Panel(r, radius, edge, face));
            return;
        }
        self.flush_clear();
        // The opaque inner fill covers the entire middle of a panel.
        if !self
            .corners
            .fill(self.target, r, self.scale, radius, edge, true)
        {
            self.rounded_at(r, radius, edge);
        }
        self.rounded_at(r.inset(1.), (radius - 1.).max(0.), face);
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
        if self.offset == [0.; 2] {
            self.path_at(path, color);
        } else if let Some(path) = self.translated_path(path) {
            self.path_at(&path, color);
        }
    }
    fn path_at(&mut self, path: &Path, color: Color) {
        if let Some(scene) = &mut self.scene {
            scene
                .ops
                .push(Op::Path(Box::new(path.clone()), None, color, 255));
            return;
        }
        self.flush_clear();
        self.target.fill_path(
            path,
            &solid(color),
            FillRule::Winding,
            self.transform(),
            None,
        );
    }

    pub fn rounded(&mut self, r: Rect, radius: f32, color: Color) {
        self.rounded_at(self.positioned(r), radius, color)
    }
    fn rounded_at(&mut self, r: Rect, radius: f32, color: Color) {
        if let Some(scene) = &mut self.scene {
            if self.clear == Some(color)
                && radius == 0.
                && r.w * r.h >= 16384.
                && [r.x, r.y, r.right(), r.bottom()]
                    .iter()
                    .all(|n| (n * self.scale).fract() == 0.)
                && scene.untouched(r, self.scale)
            {
                return;
            }
            scene.ops.push(Op::Fill(r, radius, color));
            return;
        }
        self.flush_clear();
        if self
            .corners
            .fill(self.target, r, self.scale, radius, color, false)
        {
            return;
        }
        // tiny-skia's AA rectangle blitter requires a non-empty interior.
        // Keep hairlines and clipped geometry on the general path.
        let s = self.scale;
        if radius <= 0.
            && r.x >= 0.
            && r.y >= 0.
            && r.w * s >= 2.
            && r.h * s >= 2.
            && r.right() * s <= self.target.width() as f32
            && r.bottom() * s <= self.target.height() as f32
            && let Some(physical) =
                tiny_skia::Rect::from_ltrb(r.x * s, r.y * s, r.right() * s, r.bottom() * s)
        {
            self.target
                .fill_rect(physical, &solid(color), Transform::identity(), None);
            return;
        }
        if let Some(path) = r.rounded_path(radius) {
            self.path_at(&path, color);
        }
    }

    pub fn circle(&mut self, x: f32, y: f32, radius: f32, color: Color) {
        let (x, y) = (x + self.offset[0], y + self.offset[1]);
        if let Some(scene) = &mut self.scene {
            scene.ops.push(Op::Disc(x, y, radius, color));
            return;
        }
        self.flush_clear();
        let s = self.scale;
        if self
            .discs
            .fill(self.target, x * s, y * s, radius * s, color)
        {
            return;
        }
        if let Some(path) = PathBuilder::from_circle(x, y, radius) {
            self.path_at(&path, color);
        }
    }

    pub fn stroke(&mut self, path: &Path, width: f32, color: Color) {
        if self.offset == [0.; 2] {
            self.stroke_alpha(path, width, color, 255);
        } else if let Some(path) = self.translated_path(path) {
            self.stroke_alpha(&path, width, color, 255);
        }
    }
    pub(crate) fn stroke_alpha(&mut self, path: &Path, width: f32, color: Color, alpha: u8) {
        if alpha == 0 {
            return;
        }
        if let Some(scene) = &mut self.scene {
            scene
                .ops
                .push(Op::Path(Box::new(path.clone()), Some(width), color, alpha));
            return;
        }
        self.flush_clear();
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        let mut ink = solid(color);
        ink.set_color_rgba8((color >> 16) as u8, (color >> 8) as u8, color as u8, alpha);
        self.target
            .stroke_path(path, &ink, &stroke, self.transform(), None);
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

    /// Draw a normalized region of an image using bilinear filtering.
    pub fn image_region(&mut self, area: Rect, pixels: &Pixmap, uv: Rect) {
        self.immediate();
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
        Self::resample(self.target, self.positioned(area), s, pixels, uv, None);
    }

    pub(crate) fn resample(
        target: &mut Pixmap,
        area: Rect,
        s: f32,
        pixels: &Pixmap,
        uv: Rect,
        opaque_patch: Option<Patch>,
    ) {
        Self::resample_alpha(target, area, s, pixels, uv, opaque_patch, 256)
    }
    fn resample_alpha(
        target: &mut Pixmap,
        area: Rect,
        s: f32,
        pixels: &Pixmap,
        uv: Rect,
        opaque_patch: Option<Patch>,
        alpha: u64,
    ) {
        let (w, h) = ((area.w * s).round(), (area.h * s).round());
        let (x, y) = ((area.x * s).round() as i64, (area.y * s).round() as i64);
        let stride = target.width() as i64;
        // Cached viewports composite the original over opaque black, even
        // at fractional edges. Other callers blend over the current target.
        let put = |pixel: &mut [u8; 4], value: u64| {
            let value = if alpha == 256 {
                value
            } else {
                lerp(0, value, alpha)
            };
            let mut rgba = ((value | (value >> 24)) as u32).to_le_bytes();
            if opaque_patch.is_some() {
                rgba[3] = 255;
                *pixel = rgba;
            } else {
                blend(rgba, pixel);
            }
        };
        let clip = opaque_patch.unwrap_or(Patch {
            x: 0,
            y: 0,
            w: stride as usize,
            h: target.height() as usize,
        });
        let cols = x.max(clip.x as i64)..x.saturating_add(w as i64).min((clip.x + clip.w) as i64);
        let rows = y.max(clip.y as i64)..y.saturating_add(h as i64).min((clip.y + clip.h) as i64);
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
        let dst = target.data_mut().as_chunks_mut::<4>().0;
        // Upscaling reuses adjacent source scanlines. Keep two horizontally
        // filtered rows instead of resampling the same pair for every output row.
        if h > pixels.height() as f32 {
            let mut filtered = [vec![0u64; xs.len()], vec![0u64; xs.len()]];
            let mut indices = [usize::MAX; 2];
            for row in rows {
                let (a, b, t) = sample(row - y, h, pixels.height() as usize, uv.y, uv.h);
                for index in [a, b] {
                    let slot = index % 2;
                    if indices[slot] != index {
                        let source = &src[index * sw..(index + 1) * sw];
                        for (value, &(i, j, u)) in filtered[slot].iter_mut().zip(&xs) {
                            *value = lerp(expand(source[i]), expand(source[j]), u);
                        }
                        indices[slot] = index;
                    }
                }
                let start = row as usize * stride as usize + offset;
                for ((pixel, &top), &bot) in dst[start..start + xs.len()]
                    .iter_mut()
                    .zip(&filtered[a % 2])
                    .zip(&filtered[b % 2])
                {
                    let rgba = lerp(top, bot, t);
                    put(pixel, rgba);
                }
            }
            return;
        }
        for row in rows {
            let (a, b, t) = sample(row - y, h, pixels.height() as usize, uv.y, uv.h);
            let upper = &src[a * sw..(a + 1) * sw];
            let lower = &src[b * sw..(b + 1) * sw];
            let start = row as usize * stride as usize + offset;
            for (pixel, &(i, j, u)) in dst[start..start + xs.len()].iter_mut().zip(&xs) {
                let top = lerp(expand(upper[i]), expand(upper[j]), u);
                let bot = lerp(expand(lower[i]), expand(lower[j]), u);
                let rgba = lerp(top, bot, t);
                put(pixel, rgba);
            }
        }
    }

    /// Fill a surface from an opaque image. Reuses the same gradient during resize.
    pub fn background(&mut self, pixels: &Pixmap) {
        // The background replaces every pixel. Avoid a full-surface clear
        // and replay of drawing commands that would be overwritten.
        self.clear = None;
        if let Some(scene) = self.scene.take() {
            scene.replace_background();
        }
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
        self.blit(x, y, pixels, false);
    }

    pub(crate) fn blit(&mut self, x: f32, y: f32, pixels: &Pixmap, opaque: bool) {
        let (x, y) = (x + self.offset[0], y + self.offset[1]);
        self.immediate();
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
            if opaque {
                target.copy_from_slice(source);
                continue;
            }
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

    /// Draw a line with a horizontal offset in logical pixels. The clip
    /// stays fixed as the text scrolls through it.
    pub fn text_at(&mut self, clip: Rect, text: &str, style: Text, offset: f32) {
        self.text_clipped(
            Rect {
                x: clip.x + offset,
                ..clip
            },
            clip,
            text,
            style,
        );
    }

    /// Lay out a line in `rect` and reveal only the portion inside `clip`.
    /// Moving the line never changes its alignment or the clipping edge.
    pub fn text_clipped(&mut self, rect: Rect, clip: Rect, text: &str, style: Text) {
        let clip = self.positioned(clip);
        let rect = self.positioned(rect);
        if text.is_empty() || clip.w <= 0. || clip.h <= 0. {
            return;
        }
        let s = self.scale;
        let options = LayoutOptions {
            bounds: Rect::new(rect.x * s, rect.y * s, rect.w * s, rect.h * s),
            horizontal: style.align,
            vertical: Align::Center,
            ..Default::default()
        };
        let face = usize::from(style.bold) + 2 * usize::from(style.serif);
        let mut metrics = BitmapMetrics {
            fonts: self.fonts,
            px: style.size * s,
            bold: style.bold,
            serif: style.serif,
        };
        let layout = self
            .layouts
            .layout(face, metrics.px, text, options, &mut metrics);
        if let Some(scene) = &mut self.scene {
            scene
                .ops
                .push(Op::Label(clip, retained::Label(layout), style));
        } else {
            self.draw_layout(clip, style, &layout);
        }
    }
    fn draw_layout(&mut self, clip: Rect, style: Text, layout: &TextLayout) {
        self.flush_clear();
        let s = self.scale;
        let stride = self.target.width() as i32;
        let end_x = ((clip.right() * s).round() as i32).min(stride);
        let end_y = ((clip.bottom() * s).round() as i32).min(self.target.height() as i32);
        let start_x = ((clip.x * s).round() as i32).max(0);
        let start_y = ((clip.y * s).round() as i32).max(0);
        if start_x >= end_x || start_y >= end_y {
            return;
        }
        let pixels = self.target.data_mut();
        let [_, r, g, b] = style.color.to_be_bytes();
        let ink = [r, g, b, 255];
        let lanes = expand(ink);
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
            let left = x.max(start_x);
            let len = ((x + width).min(end_x) - left) as usize;
            for py in y.max(start_y)..(y + height).min(end_y) {
                let mask = ((py - y) * width + (left - x)) as usize;
                let dst = (py as usize * stride as usize + left as usize) * 4;
                let row = pixels[dst..dst + len * 4].as_chunks_mut::<4>().0;
                for (pixel, &a) in row.iter_mut().zip(&glyph.mask[mask..mask + len]) {
                    match a {
                        0 => {}
                        255 => *pixel = ink,
                        a => {
                            // Exact rounded division by 255 in four 16-bit lanes.
                            let a = u64::from(a);
                            let sum = lanes * a + expand(*pixel) * (255 - a) + 0x0080008000800080;
                            let bias = (sum >> 8) & 0x00ff00ff00ff00ff;
                            let v = ((sum + bias) >> 8) & 0x00ff00ff00ff00ff;
                            *pixel = ((v | (v >> 24)) as u32).to_le_bytes();
                        }
                    }
                }
            }
        }
    }
}

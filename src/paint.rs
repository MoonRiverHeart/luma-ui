use crate::text::Fonts;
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
    align: f32,
}

impl Text {
    pub fn new(size: f32, color: Color) -> Self {
        Self {
            size,
            color,
            bold: false,
            align: 0.,
        }
    }
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
    pub fn center(mut self) -> Self {
        self.align = 0.5;
        self
    }
    pub fn right(mut self) -> Self {
        self.align = 1.;
        self
    }
}

pub struct Painter<'a> {
    pub(crate) target: &'a mut Pixmap,
    pub(crate) fonts: &'a mut Fonts,
    pub(crate) scale: f32,
}

impl Painter<'_> {
    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(
            0.,
            0.,
            self.target.width() as f32 / self.scale,
            self.target.height() as f32 / self.scale,
        )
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
                match src[3] {
                    255 => *dst = *src,
                    0 => (),
                    alpha => {
                        for i in 0..3 {
                            dst[i] = (src[i] as u16
                                + (dst[i] as u16 * (255 - alpha) as u16 + 127) / 255)
                                as u8;
                        }
                    }
                }
            }
        }
    }

    pub fn measure(&mut self, text: &str, style: Text) -> f32 {
        text.chars()
            .map(|ch| {
                self.fonts
                    .glyph(ch, style.size * self.scale, style.bold)
                    .advance
            })
            .sum::<f32>()
            / self.scale
    }

    pub fn text(&mut self, rect: Rect, text: &str, style: Text) {
        let offset = if style.align == 0. {
            0.
        } else {
            (rect.w - self.measure(text, style)) * style.align
        };
        self.text_at(rect, text, style, offset);
    }

    pub(crate) fn text_at(&mut self, clip: Rect, text: &str, style: Text, offset: f32) {
        let s = self.scale;
        let stride = self.target.width() as i32;
        let end_x = ((clip.right() * s).round() as i32).min(stride);
        let end_y = ((clip.bottom() * s).round() as i32).min(self.target.height() as i32);
        let start_x = ((clip.x * s).round() as i32).max(0);
        let start_y = ((clip.y * s).round() as i32).max(0);
        let pixels = self.target.data_mut();
        let [_, r, g, b] = style.color.to_be_bytes();
        let mut pen = (clip.x + offset) * s;
        let baseline = ((clip.cy() + style.size * 0.36) * s).round() as i32;
        for ch in text.chars() {
            if pen >= end_x as f32 {
                break;
            }
            let glyph = self.fonts.glyph(ch, style.size * s, style.bold);
            let x = pen.round() as i32 + glyph.left;
            pen += glyph.advance;
            let width = glyph.width as i32;
            if width == 0 || x + width <= start_x {
                continue;
            }
            let y = baseline + glyph.top;
            let height = (glyph.mask.len() / glyph.width) as i32;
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

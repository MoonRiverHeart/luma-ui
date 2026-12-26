//! A single persistent pixel surface. Compare drawing operations, not image
//! hashes. Each dirty component is re-painted in its original stacking order.
use super::{Color, Painter, Rect, Text};
use crate::{Context, Style, Ui};
use std::sync::Arc;
use tiny_skia::{Path, Pixmap};

/// Reuse one of these per offscreen view for incremental painting. Its pixels
/// are read-only between frames, so external writes cannot invalidate the diff.
pub struct RetainedFrame {
    pixels: Pixmap,
    scene: Scene,
}

impl RetainedFrame {
    pub fn new(width: u32, height: u32) -> Option<Self> {
        let mut pixels = None;
        crate::resize_buffer(&mut pixels, width, height)?;
        Some(Self {
            pixels: pixels?,
            scene: Scene::default(),
        })
    }

    pub fn pixels(&self) -> &Pixmap {
        &self.pixels
    }

    /// Runs all interaction, layout and animation code on every frame.
    /// Only raster work is retained. Returns the same redraw hint as Context::render.
    pub fn render(&mut self, ctx: &mut Context, scale: f32, view: impl FnOnce(&mut Ui)) -> bool {
        ctx.render_scene(&mut self.pixels, scale, Some(&mut self.scene), view)
    }
}

#[derive(Clone)]
pub(super) struct Image(pub Arc<Pixmap>);

impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

pub(super) struct Label(pub Arc<crate::typography::TextLayout>);

impl PartialEq for Label {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0.glyphs == other.0.glyphs
    }
}

impl Label {
    fn bounds(&self, scale: f32) -> Rect {
        let (mut left, mut top, mut right, mut bottom) = (
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        );
        for g in &self.0.glyphs {
            left = left.min(g.x);
            top = top.min(g.y);
            right = right.max(g.x + g.width);
            bottom = bottom.max(g.y + g.height);
        }
        if !left.is_finite() {
            return Rect::default();
        }
        Rect::new(
            left / scale,
            top / scale,
            (right - left) / scale,
            (bottom - top) / scale,
        )
    }
}

#[derive(PartialEq)]
pub(super) enum Op {
    Fill(Rect, f32, Color),
    Panel(Rect, f32, Color, Color),
    Disc(f32, f32, f32, Color),
    Path(Box<Path>, Option<f32>, Color, u8),
    Label(Rect, Label, Text),
    Image(Rect, Rect, Image),
}

impl Op {
    fn paint(&self, p: &mut Painter) {
        match self {
            Self::Fill(r, d, c) => p.rounded(*r, *d, *c),
            Self::Panel(r, d, edge, face) => p.framed(*r, *d, *edge, *face),
            Self::Disc(x, y, r, c) => p.circle(*x, *y, *r, *c),
            Self::Path(path, Some(w), c, a) => p.stroke_alpha(path, *w, *c, *a),
            Self::Path(path, None, c, _) => p.path(path, *c),
            Self::Label(r, value, t) => p.draw_layout(*r, *t, &value.0),
            Self::Image(area, uv, image) => {
                let full = Patch {
                    x: 0,
                    y: 0,
                    w: p.target.width() as usize,
                    h: p.target.height() as usize,
                };
                Painter::resample(p.target, *area, p.scale, &image.0, *uv, Some(full));
            }
        }
    }

    // A static image and the flat interior of a panel can be restored
    // directly underneath a moving overlay, without invalidating the rest.
    fn clipped(&self, b: Tiles, dirty: &Damage, p: &Painter) -> bool {
        match self {
            Self::Image(..) => true,
            Self::Fill(r, radius, _) if *radius <= 0. && r.w * r.h >= 1024. => {
                [r.x, r.y, r.right(), r.bottom()]
                    .iter()
                    .all(|n| (n * p.scale()).fract() == 0.)
            }
            Self::Panel(r, radius, ..) => {
                let s = p.scale();
                // The inscribed square of a circular corner starts at
                // (1 - 1/sqrt(2)) times its radius. Leave an extra AA pixel.
                let inside = r.inset(1. + radius.max(1.) * 0.32 + 1. / s);
                if inside.w <= 0. || inside.h <= 0. {
                    return false;
                }
                let inner = Tiles {
                    x: (inside.x * s).ceil().max(0.) as usize,
                    y: (inside.y * s).ceil().max(0.) as usize,
                    end_x: (inside.right() * s) as usize,
                    end_y: (inside.bottom() * s) as usize,
                };
                let safe = Tiles {
                    x: inner.x.div_ceil(TILE),
                    y: inner.y.div_ceil(TILE),
                    end_x: inner.end_x / TILE,
                    end_y: inner.end_y / TILE,
                };
                !dirty.touches(Tiles {
                    end_x: safe.x.min(b.end_x),
                    ..b
                }) && !dirty.touches(Tiles {
                    x: safe.end_x.max(b.x),
                    ..b
                }) && !dirty.touches(Tiles {
                    end_y: safe.y.min(b.end_y),
                    ..b
                }) && !dirty.touches(Tiles {
                    y: safe.end_y.max(b.y),
                    ..b
                })
            }
            _ => false,
        }
    }

    fn restore(&self, p: &mut Painter, patches: &[Patch]) {
        let (r, color) = match self {
            Self::Image(area, uv, image) => {
                for &patch in patches {
                    Painter::resample(p.target, *area, p.scale, &image.0, *uv, Some(patch));
                }
                return;
            }
            Self::Panel(r, _, _, color) | Self::Fill(r, _, color) => (*r, *color),
            _ => unreachable!(),
        };
        let x = (r.x * p.scale()).round() as i64;
        let y = (r.y * p.scale()).round() as i64;
        let right_edge = (r.right() * p.scale()).round() as i64;
        let bottom = (r.bottom() * p.scale()).round() as i64;
        let fill = super::rgb(color).premultiply().to_color_u8();
        let stride = p.target.width() as usize;
        let pixels = p.target.pixels_mut();
        for patch in patches {
            let left = x.max(patch.x as i64);
            let right = right_edge.min((patch.x + patch.w) as i64);
            if left >= right {
                continue;
            }
            let len = (right - left) as usize;
            for row in y.max(patch.y as i64)..bottom.min((patch.y + patch.h) as i64) {
                let dst = row as usize * stride + left as usize;
                let span = &mut pixels[dst..dst + len];
                span.fill(fill);
            }
        }
    }

    fn bounds(&self, s: f32) -> Rect {
        match self {
            Self::Fill(r, ..) | Self::Panel(r, ..) => *r,
            Self::Label(_, value, _) => value.bounds(s),
            Self::Disc(x, y, r, _) => Rect::new(x - r, y - r, 2. * r, 2. * r),
            Self::Path(path, width, _, _) => {
                let b = path.bounds();
                Rect::new(b.left(), b.top(), b.width(), b.height())
                    .inset(-width.unwrap_or(0.).abs() * 0.5)
            }
            Self::Image(area, ..) => *area,
        }
    }
}

const TILE: usize = 8;
#[derive(Clone, Copy)]
struct Tiles {
    x: usize,
    y: usize,
    end_x: usize,
    end_y: usize,
}

impl Tiles {
    fn new(r: Rect, scale: f32, w: usize, h: usize) -> Self {
        // Include a physical pixel on all sides for antialiasing and rounding.
        let start = |n: f32, limit: usize| (((n * scale - 1.) as usize) / TILE).min(limit);
        let end =
            |n: f32, limit: usize| ((n * scale + 1.).ceil() as usize).div_ceil(TILE).min(limit);
        Self {
            x: start(r.x, w),
            y: start(r.y, h),
            end_x: end(r.right(), w),
            end_y: end(r.bottom(), h),
        }
    }
}

#[derive(Default)]
struct Damage {
    stride: usize,
    bits: Vec<u8>,
}

impl Damage {
    fn reset(&mut self, w: usize, h: usize) {
        self.stride = w;
        self.bits.resize(w * h, 0);
        self.bits.fill(0);
    }

    fn mark(&mut self, b: Tiles) -> bool {
        if b.x >= b.end_x {
            return false;
        }
        let mut added = false;
        for y in b.y..b.end_y {
            let start = y * self.stride;
            let row = &mut self.bits[start + b.x..start + b.end_x];
            if row.contains(&0) {
                row.fill(1);
                added = true;
            }
        }
        added
    }

    fn touches(&self, b: Tiles) -> bool {
        b.x < b.end_x
            && (b.y..b.end_y).any(|y| {
                let start = y * self.stride;
                self.bits[start + b.x..start + b.end_x].contains(&1)
            })
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Patch {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

#[derive(Default)]
pub(crate) struct Scene {
    pub(super) ops: Vec<Op>,
    previous: Vec<Op>,
    owner: Option<Arc<()>>,
    key: Option<(u32, u32, f32, Style, Color)>,
    tiles: Vec<Tiles>,
    dirty: Damage,
    pub patches: Vec<Patch>,
}

impl Scene {
    // Avoid a second large background fill for a fresh, empty dock pane.
    pub(super) fn untouched(&self, r: Rect, scale: f32) -> bool {
        self.ops.iter().rev().all(|op| {
            let mut b = op.bounds(scale);
            if !matches!(op, Op::Fill(_, 0., _)) {
                b = b.inset(-1. / scale);
            }
            b.right() <= r.x || r.right() <= b.x || b.bottom() <= r.y || r.bottom() <= b.y
        })
    }

    pub(super) fn replace_background(&mut self) {
        self.ops.clear();
        self.previous.clear();
        self.key = None;
    }
    pub fn discard(&mut self) {
        self.ops.clear();
    }
    pub fn begin(&mut self, owner: &Arc<()>) {
        if !self
            .owner
            .as_ref()
            .is_some_and(|old| Arc::ptr_eq(old, owner))
        {
            self.key = None;
            self.owner = Some(owner.clone());
        }
        self.ops.clear();
        self.patches.clear();
    }

    // Short insertions (e.g. selection highlights) must not invalidate the
    // remainder of the scene. A failed match only enlarges the dirty region.
    fn compare(&mut self, s: f32, w: usize, h: usize) {
        let mut old = self.previous.as_slice();
        let mut new = self.ops.as_slice();
        while !old.is_empty() && old.last() == new.last() {
            old = &old[..old.len() - 1];
            new = &new[..new.len() - 1];
        }
        let (mut i, mut j) = (0, 0);
        while i < old.len() || j < new.len() {
            if old.get(i) == new.get(j) {
                i += 1;
                j += 1;
                continue;
            }
            let mut remove = usize::from(i < old.len());
            let mut add = usize::from(j < new.len());
            if i < old.len() && j < new.len() && new.len() - j != old.len() - i {
                let skip = |ops: &[Op], next: &Op| ops.iter().take(16).position(|op| op == next);
                if let Some(n) = skip(&old[i..], &new[j]) {
                    remove = n;
                    add = 0;
                } else if let Some(n) = skip(&new[j..], &old[i]) {
                    add = n;
                    remove = 0;
                }
            }
            for op in &old[i..i + remove] {
                self.dirty.mark(Tiles::new(op.bounds(s), s, w, h));
            }
            for &tiles in &self.tiles[j..j + add] {
                self.dirty.mark(tiles);
            }
            i += remove;
            j += add;
        }
    }

    fn regions(&mut self, p: &Painter) -> bool {
        let s = p.scale();
        let width = p.target.width() as usize;
        let height = p.target.height() as usize;
        let (w, h) = (width.div_ceil(TILE), height.div_ceil(TILE));
        self.dirty.reset(w, h);
        self.tiles.clear();
        self.tiles
            .extend(self.ops.iter().map(|op| Tiles::new(op.bounds(s), s, w, h)));
        self.compare(s, w, h);
        // Grow damage until no primitive straddles a dirty/clean boundary.
        // A long chain of overlapping primitives is cheaper to draw in full.
        for _ in 0..4 {
            let mut grew = false;
            let pairs = self.ops.iter().zip(&self.tiles);
            for (op, &b) in pairs.clone().chain(pairs.rev()) {
                if self.dirty.touches(b) && !op.clipped(b, &self.dirty, p) {
                    grew |= self.dirty.mark(b);
                }
            }
            if grew {
                continue;
            }
            for (y, row) in self.dirty.bits.chunks_exact(w).enumerate() {
                let mut x = 0;
                while x < w {
                    if row[x] == 0 {
                        x += 1;
                        continue;
                    }
                    let start = x;
                    while x < w && row[x] == 1 {
                        x += 1;
                    }
                    let patch = Patch {
                        x: start * TILE,
                        y: y * TILE,
                        w: (x * TILE).min(width) - start * TILE,
                        h: TILE.min(height - y * TILE),
                    };
                    if let Some(last) = self
                        .patches
                        .iter_mut()
                        .rev()
                        .take(16)
                        .find(|p| p.x == patch.x && p.w == patch.w && p.y + p.h == patch.y)
                    {
                        last.h += patch.h;
                    } else {
                        self.patches.push(patch);
                    }
                }
            }
            return true;
        }
        false
    }

    fn paint(&mut self, p: &mut Painter, retain: bool) {
        let clear = p.clear.unwrap();
        let key = (
            p.target.width(),
            p.target.height(),
            p.scale(),
            p.style(),
            clear,
        );
        let same = self.key.take() == Some(key);
        if retain && same && self.regions(p) {
            p.clear = None;
            let stride = p.target.width() as usize;
            let ink = super::rgb(clear).premultiply().to_color_u8();
            let pixels = p.target.pixels_mut();
            for r in &self.patches {
                for row in pixels[r.y * stride..(r.y + r.h) * stride].chunks_exact_mut(stride) {
                    row[r.x..r.x + r.w].fill(ink);
                }
            }
            for (op, &b) in self.ops.iter().zip(&self.tiles) {
                if self.dirty.touches(b) {
                    if op.clipped(b, &self.dirty, p) {
                        op.restore(p, &self.patches);
                    } else {
                        op.paint(p);
                    }
                }
            }
        } else {
            p.flush_clear();
            for op in &self.ops {
                op.paint(p);
            }
        }
        self.previous.clear();
        if retain {
            self.key = Some(key);
            std::mem::swap(&mut self.ops, &mut self.previous);
        }
        self.ops.clear();
    }
}

impl Painter<'_> {
    pub(crate) fn finish(&mut self, retain: bool) {
        if let Some(scene) = self.scene.take() {
            scene.paint(self, retain);
        }
        self.flush_clear();
    }

    /// Borrowed images can be changed between frames. Flush the recorded
    /// prefix and use immediate painting for the remainder of this frame.
    pub(super) fn immediate(&mut self) {
        if let Some(scene) = self.scene.take() {
            let offset = std::mem::take(&mut self.offset);
            scene.paint(self, false);
            self.offset = offset;
        }
        self.flush_clear();
    }

    pub(crate) fn record_image(&mut self, area: Rect, uv: Rect, pixels: &Arc<Pixmap>) {
        let area = self.positioned(area);
        self.scene
            .as_mut()
            .unwrap()
            .ops
            .push(Op::Image(area, uv, Image(pixels.clone())));
    }
}

//! Small reusable transparent layers for canvases and curved labels.
use super::*;
use unicode_segmentation::UnicodeSegmentation;
fn raster_rows(
    dst: &mut [[u8; 4]],
    stride: usize,
    parallel: bool,
    draw: impl Fn(usize, &mut [[u8; 4]]) + Sync,
) {
    #[cfg(not(feature = "parallel-raster"))]
    let _ = (stride, parallel);
    #[cfg(feature = "parallel-raster")]
    if parallel && dst.len() >= 1_500_000 {
        // One shared pool for all windows. The calling thread also draws
        // a band, and the workers sleep between batches. Fall back to a
        // single thread on constrained targets.
        static POOL: std::sync::LazyLock<Option<rayon_core::ThreadPool>> =
            std::sync::LazyLock::new(|| {
                let workers = std::thread::available_parallelism().ok()?.get().min(4) - 1;
                if workers == 0 {
                    return None;
                }
                rayon_core::ThreadPoolBuilder::new()
                    .num_threads(workers)
                    .thread_name(|i| format!("Luma raster {i}"))
                    .build()
                    .ok()
            });
        if let Some(pool) = POOL.as_ref() {
            let rows = (dst.len() / stride).div_ceil(1 + pool.current_num_threads());
            pool.in_place_scope(|scope| {
                let mut chunks = dst.chunks_mut(stride * rows);
                let first = chunks.next().unwrap();
                for (i, chunk) in chunks.enumerate() {
                    let draw = &draw;
                    scope.spawn(move |_| draw((i + 1) * rows, chunk));
                }
                draw(0, first);
            });
            return;
        }
    }
    draw(0, dst);
}

impl Painter<'_> {
    /// Stretch an opaque, low-resolution texture into a clipped background.
    /// Bilinear filtering at pixel centers, with only two scanlines of scratch per worker.
    pub fn backdrop(&mut self, area: Rect, pixels: &Pixmap) {
        let r = self.positioned(area);
        let s = self.scale;
        let width = self.target.width() as usize;
        let height = self.target.height() as usize;
        let l = (r.x * s).round() as usize;
        let t = (r.y * s).round() as usize;
        let right = ((r.right() * s).round() as usize).min(width);
        let bottom = ((r.bottom() * s).round() as usize).min(height);
        if l >= right || t >= bottom {
            return;
        }
        // A full-width field completely replaces the deferred clear.
        if l == 0
            && right == width
            && self.scene.is_none()
            && let Some(bg) = self.clear.take()
        {
            let [_, r, g, b] = bg.to_be_bytes();
            let data = self.target.data_mut().as_chunks_mut::<4>().0;
            data[..t * width].fill([r, g, b, 255]);
            data[bottom * width..].fill([r, g, b, 255]);
        } else {
            self.immediate();
        }
        let cols = pixels.width() as usize;
        let rows = pixels.height() as usize;
        let sx = cols as f32 / (r.w * s);
        let sy = rows as f32 / (r.h * s);
        let sample: Vec<_> = (l..right)
            .map(|i| {
                let x = ((i as f32 + 0.5 - r.x * s) * sx - 0.5).clamp(0., (cols - 1) as f32);
                (
                    x as usize,
                    (x as usize + 1).min(cols - 1),
                    (x.fract() * 256.).round() as u64,
                )
            })
            .collect();
        let data = self.target.data_mut().as_chunks_mut::<4>().0;
        let src = pixels.data().as_chunks::<4>().0;
        raster_rows(
            &mut data[t * width..bottom * width],
            width,
            true,
            |first, dst| {
                let mut filtered = [vec![[0u8; 4]; right - l], vec![[0u8; 4]; right - l]];
                let mut keys = [rows; 2];
                for (j, out) in dst.chunks_exact_mut(width).enumerate() {
                    let y = (((t + first + j) as f32 + 0.5 - r.y * s) * sy - 0.5)
                        .clamp(0., (rows - 1) as f32);
                    let a = y as usize;
                    let b = (a + 1).min(rows - 1);
                    for k in [a, b] {
                        let slot = k & 1;
                        if keys[slot] == k {
                            continue;
                        }
                        let row = &src[k * cols..(k + 1) * cols];
                        for (dst, &(i, j, u)) in filtered[slot].iter_mut().zip(&sample) {
                            let value = lerp(expand(row[i]), expand(row[j]), u);
                            *dst = ((value | (value >> 24)) as u32).to_le_bytes();
                        }
                        keys[slot] = k;
                    }
                    let upper = filtered[a & 1].as_flattened();
                    let lower = filtered[b & 1].as_flattened();
                    let v = (y.fract() * 256.).round() as u16;
                    // Keep channel interpolation contiguous for SIMD. All
                    // intermediate values fit in 16 bits, including rounding.
                    for ((px, &a), &b) in out[l..right]
                        .as_flattened_mut()
                        .iter_mut()
                        .zip(upper)
                        .zip(lower)
                    {
                        *px = ((u16::from(a) * (256 - v) + u16::from(b) * v + 128) >> 8) as u8;
                    }
                }
            },
        );
    }
    /// Make a hole for a native surface below this RGBA layer.
    pub fn transparent_rect(&mut self, rect: Rect) {
        self.immediate();
        let r = self.positioned(rect);
        let stride = self.target.width() as usize;
        let x = |x: f32| ((x * self.scale).round() as usize).min(stride);
        let (l, h) = (x(r.x), x(r.right()));
        if h <= l {
            return;
        }
        let top = (r.y * self.scale).round() as usize;
        let end = (r.bottom() * self.scale).round() as usize;
        for row in self
            .target
            .data_mut()
            .chunks_exact_mut(stride * 4)
            .take(end)
            .skip(top)
        {
            row[l * 4..h * 4].fill(0);
        }
    }
    /// Freeze the current frame for a short transition, including pending draws.
    pub fn snapshot(&mut self) -> Pixmap {
        self.immediate();
        self.target.clone()
    }

    /// Reveal the current drawing inside a circle, restoring the previous
    /// snapshot outside it. Pixels beyond the clip are left untouched.
    pub fn reveal_circle(&mut self, clip: Rect, center: [f32; 2], radius: f32, previous: &Pixmap) {
        if previous.width() != self.target.width() || previous.height() != self.target.height() {
            return;
        }
        let s = self.scale;
        let r = self.positioned(clip);
        let stride = previous.width() as usize;
        let left = (r.x * s).round() as usize;
        let right = ((r.right() * s).round() as usize).min(stride);
        let top = (r.y * s).round() as usize;
        let bottom = ((r.bottom() * s).round() as usize).min(previous.height() as usize);
        if left >= right || top >= bottom {
            return;
        }
        self.immediate();
        let cx = (center[0] + self.offset[0]) * s - 0.5;
        let cy = (center[1] + self.offset[1]) * s - 0.5;
        let radius = radius.max(0.) * s;
        let outer = (radius + 0.5).powi(2);
        let inner = (radius - 0.5).max(0.).powi(2);
        let src = previous.data().as_chunks::<4>().0;
        let dst = self.target.data_mut().as_chunks_mut::<4>().0;
        // Copy spans directly. Only the one-pixel antialias band needs
        // per-pixel distance and coverage, including near the poles.
        raster_rows(
            &mut dst[top * stride..bottom * stride],
            stride,
            true,
            |first, rows| {
                for (i, row) in rows.chunks_exact_mut(stride).enumerate() {
                    let y = top + first + i;
                    let old = &src[y * stride..(y + 1) * stride];
                    let dy2 = (y as f32 - cy).powi(2);
                    if radius == 0. || dy2 >= outer {
                        row[left..right].copy_from_slice(&old[left..right]);
                        continue;
                    }
                    let a = (outer - dy2).sqrt();
                    let b = (inner - dy2).max(0.).sqrt();
                    let x = |v: f32| (v.ceil() as usize).clamp(left, right);
                    let (lo, hi) = (x(cx - a), x(cx + a));
                    row[left..lo].copy_from_slice(&old[left..lo]);
                    row[hi..right].copy_from_slice(&old[hi..right]);
                    for j in (lo..x(cx - b)).chain(x(cx + b)..hi) {
                        let d = ((j as f32 - cx).powi(2) + dy2).sqrt();
                        let alpha = ((radius + 0.5 - d).clamp(0., 1.) * 256.).round() as u64;
                        let v = lerp(expand(old[j]), expand(row[j]), alpha);
                        row[j] = ((v | (v >> 24)) as u32).to_le_bytes();
                    }
                }
            },
        );
    }

    /// Draw into a transparent layer with the same fonts, caches and style.
    /// This does not touch the window until the layer is composited.
    pub fn layer(&mut self, target: &mut Pixmap, scale: f32, draw: impl FnOnce(&mut Painter)) {
        assert!(scale.is_finite() && scale > 0.);
        let bounds = Rect::new(
            0.,
            0.,
            target.width() as f32 / scale,
            target.height() as f32 / scale,
        );
        target.data_mut().fill(0);
        draw(&mut Painter {
            style: self.style,
            offset: [0.; 2],
            target,
            fonts: self.fonts,
            clear: None,
            scene: None,
            discs: self.discs,
            corners: self.corners,
            layouts: self.layouts,
            scale,
            resizing: false,
            bounds,
        });
    }

    /// Composite an isolated layer with fractional positioning and scaling.
    /// Rounded destination edges only limit the rasterized pixels. Sampling
    /// stays locked to the continuous transform of the entire layer.
    pub fn animated_layer(&mut self, rect: Rect, image: &Pixmap, opacity: f32) {
        let alpha = (opacity.clamp(0., 1.) * 256.).round() as u64;
        if alpha == 0 || rect.w <= 0. || rect.h <= 0. {
            return;
        }
        let s = self.scale;
        let b = self.positioned(rect);
        let [x, y, w, h] = [b.x, b.y, b.w, b.h].map(|a| a * s);
        let uv = Rect::new(
            (x.round() - x) / w,
            (y.round() - y) / h,
            w.round() / w,
            h.round() / h,
        );
        self.immediate();
        Self::resample_alpha(self.target, b, s, image, uv, None, alpha);
    }

    /// Clip a scaled transparent image to a canvas. Fast sampling is intended
    /// for moving layers. Resting layers use bilinear filtering.
    pub fn sprite(&mut self, r: Rect, clip: Rect, image: &Pixmap, fast: bool) {
        self.sprite_alpha(r, clip, image, fast, 1.);
    }

    /// A clipped image with a uniform opacity, useful between detail levels.
    pub fn sprite_alpha(&mut self, r: Rect, clip: Rect, image: &Pixmap, fast: bool, opacity: f32) {
        self.composite_sprite(r, clip, image, fast, opacity, 0.);
    }
    /// Composite the center of a circular layer just once while fading its
    /// outer band. The radius is relative to the inscribed circle.
    pub fn sprite_rim(&mut self, r: Rect, clip: Rect, image: &Pixmap, inner: f32, opacity: f32) {
        self.composite_sprite(r, clip, image, true, opacity, inner.clamp(0., 1.));
    }
    fn composite_sprite(
        &mut self,
        r: Rect,
        clip: Rect,
        image: &Pixmap,
        fast: bool,
        opacity: f32,
        inner: f32,
    ) {
        let alpha = (opacity.clamp(0., 1.) * 256.).round() as u64;
        if alpha == 0 && inner == 0. {
            return;
        }
        let s = self.scale;
        let r = self.positioned(r);
        let clip = self.positioned(clip);
        let w = (r.w * s).round() as i32;
        let h = (r.h * s).round() as i32;
        if w <= 0 || h <= 0 {
            return;
        }
        let x = (r.x * s).round() as i32;
        let y = (r.y * s).round() as i32;
        let l = x.max((clip.x * s).round() as i32).max(0);
        let t = y.max((clip.y * s).round() as i32).max(0);
        let right = x
            .saturating_add(w)
            .min((clip.right() * s).round() as i32)
            .min(self.target.width() as i32);
        let bottom = y
            .saturating_add(h)
            .min((clip.bottom() * s).round() as i32)
            .min(self.target.height() as i32);
        if l >= right || t >= bottom {
            return;
        }
        self.immediate();
        if !fast && alpha == 256 {
            let area = Rect::new(
                l as f32 / s,
                t as f32 / s,
                (right - l) as f32 / s,
                (bottom - t) as f32 / s,
            );
            let uv = Rect::new(
                (l - x) as f32 / w as f32,
                (t - y) as f32 / h as f32,
                (right - l) as f32 / w as f32,
                (bottom - t) as f32 / h as f32,
            );
            Self::resample(self.target, area, s, image, uv, None);
            return;
        }
        let stride = self.target.width() as usize;
        let dst = self.target.data_mut().as_chunks_mut::<4>().0;
        let src = image.data().as_chunks::<4>().0;
        let sw = image.width() as usize;
        let ix = ((sw as u64) << 24) / w as u64;
        let iy = ((image.height() as u64) << 24) / h as u64;
        let start = (l - x) as u64 * ix + ix / 2;
        let mut sy = (t - y) as u64 * iy + iy / 2;
        for row in t..bottom {
            let offset = row as usize * stride + l as usize;
            let src = &src[(sy >> 24) as usize * sw..];
            sy += iy;
            let mut sx = start;
            let line = &mut dst[offset..offset + (right - l) as usize];
            let (a, b) = if alpha == 256 {
                (0, line.len())
            } else if inner > 0. {
                let radius = 0.5 * w.min(h) as f32 * inner;
                let dy = (row - y) as f32 + 0.5 - h as f32 * 0.5;
                let half = (radius * radius - dy * dy).max(0.).sqrt();
                let cx = w as f32 * 0.5 - (l - x) as f32;
                (
                    ((cx - half).round() as usize).min(line.len()),
                    ((cx + half).round() as usize).min(line.len()),
                )
            } else {
                (0, 0)
            };
            let fade = |line: &mut [[u8; 4]], mut sx: u64| {
                for pixel in line {
                    let val = src[(sx >> 24) as usize];
                    sx += ix;
                    if val[3] == 0 {
                        continue;
                    }
                    let inverse = if val[3] == 255 {
                        256 - alpha
                    } else {
                        256 - ((u64::from(val[3]) * alpha + 127) / 255)
                    };
                    let sum = expand(val) * alpha + expand(*pixel) * inverse + 0x0080008000800080;
                    let px = (sum >> 8) & 0x00ff00ff00ff00ff;
                    *pixel = ((px | (px >> 24)) as u32).to_le_bytes();
                }
            };
            if a > 0 {
                fade(&mut line[..a], sx);
                sx += a as u64 * ix;
            }
            for pixel in &mut line[a..b] {
                let val = src[(sx >> 24) as usize];
                sx += ix;
                blend(val, pixel);
            }
            if b < line.len() {
                fade(&mut line[b..], sx);
            }
        }
    }

    /// A clipped inset ring. Visit only its two edge spans per scanline.
    pub fn disc_outline(&mut self, rect: Rect, clip: Rect, ink: Color, width: f32, opacity: f32) {
        let s = self.scale;
        let r = self.positioned(rect);
        let clip = self.positioned(clip);
        let (x, y, outer) = (r.cx() * s, r.cy() * s, r.w.min(r.h) * 0.5 * s);
        let inner = (outer - width * s).max(0.);
        if outer < 1. || opacity <= 0. || inner >= outer {
            return;
        }
        let opacity = opacity.min(1.);
        self.immediate();
        let stride = self.target.width() as usize;
        let left = (clip.x * s).round() as usize;
        let right = ((clip.right() * s).round() as usize).min(stride);
        let top = ((y - outer - 0.5).max(clip.y * s)).round() as usize;
        let end = ((y + outer + 0.5).min(clip.bottom() * s).round() as usize)
            .min(self.target.height() as usize);
        if left >= right || top >= end {
            return;
        }
        let [_, red, green, blue] = ink.to_be_bytes();
        let rgb = [red, green, blue, 255];
        let rows = self.target.data_mut().as_chunks_mut::<4>().0;
        for j in top..end {
            let dy = j as f32 + 0.5 - y;
            let a = ((outer + 0.5).powi(2) - dy * dy).max(0.).sqrt();
            let b = ((inner - 0.5).max(0.).powi(2) - dy * dy).max(0.).sqrt();
            let at = |d: f32| ((x + d).round() as usize).clamp(left, right);
            let solid = if opacity == 1. && outer - inner > 4. {
                let from = ((inner + 0.5).powi(2) - dy * dy).max(0.).sqrt();
                let to = ((outer - 0.5).powi(2) - dy * dy).max(0.).sqrt();
                [at(-to)..at(-from), at(from)..at(to)]
            } else {
                [at(-a)..at(-a), at(b)..at(b)]
            };
            for (range, interior) in [at(-a)..at(-b), at(b)..at(a)].into_iter().zip(solid) {
                rows[j * stride + interior.start..j * stride + interior.end].fill(rgb);
                for i in (range.start..interior.start).chain(interior.end..range.end) {
                    let dx = i as f32 + 0.5 - x;
                    let d = (dx * dx + dy * dy).sqrt();
                    let k = ((outer - d).min(d - inner) + 0.5).clamp(0., 1.) * opacity;
                    let pixel = &mut rows[j * stride + i];
                    if k >= 1. {
                        *pixel = rgb;
                    } else {
                        let v = lerp(expand(*pixel), expand(rgb), (k * 256.) as u64);
                        *pixel = ((v | (v >> 24)) as u32).to_le_bytes();
                    }
                }
            }
        }
    }

    /// Composite circular layers at native resolution. Large batches use
    /// disjoint row bands, preserving draw order without intermediate images.
    pub fn circular_sprites(&mut self, clip: Rect, batch: &[CircularSprite<'_>]) {
        if batch.is_empty() {
            return;
        }
        self.immediate();
        let stride = self.target.width() as usize;
        let clip = self.positioned(clip);
        let (scale, [dx, dy]) = (self.scale, self.offset);
        let dst = self.target.data_mut().as_chunks_mut::<4>().0;
        let draw = |first: usize, pixels: &mut [[u8; 4]]| {
            for item in batch {
                let mut rect = item.rect;
                rect.x += dx;
                rect.y += dy;
                item.draw((pixels, stride, first), rect, clip, scale);
            }
        };
        raster_rows(dst, stride, batch.len() >= 8, draw);
    }
}

#[derive(Clone, Copy)]
pub struct CircularSprite<'a> {
    pub rect: Rect,
    pub face: &'a Pixmap,
    /// A concentric layer, its inner radius fraction, and its opacity.
    pub rim: Option<(&'a Pixmap, f32, f32)>,
    /// Optional opaque stroke inside the edge, in logical pixels.
    pub outline: Option<(Color, f32)>,
}
impl CircularSprite<'_> {
    fn draw(
        &self,
        (dst, stride, first): (&mut [[u8; 4]], usize, usize),
        r: Rect,
        clip: Rect,
        s: f32,
    ) {
        let Self { face, rim, .. } = *self;
        let radius = r.w.min(r.h) * s * 0.5;
        if !(0.5..=65536.).contains(&radius) {
            return;
        }
        let cx = r.cx() * s;
        let cy = r.cy() * s;
        let l = (clip.x * s).max(0.).round() as usize;
        let right = (clip.right() * s).round().min(stride as f32) as usize;
        let top = first.max((cy - radius).max(clip.y * s).round() as usize);
        let bottom = (cy + radius)
            .min(clip.bottom() * s)
            .round()
            .min((first + dst.len() / stride) as f32) as usize;
        if l >= right || top >= bottom {
            return;
        }
        let (image, inner, opacity) = rim.unwrap_or((face, 1., 0.));
        let opacity = opacity.clamp(0., 1.);
        let alpha = (opacity * 256.).round() as u64;
        // Move the face out of the label band before its text is fully opaque.
        let progress = 1. - (1. - opacity).powi(3);
        let inner = radius * (1. - (1. - inner.clamp(0., 1.)) * progress);
        let row_src = |pix: &Pixmap, dy: f32, rad: f32| {
            (((dy / rad + 1.) * 0.5 * pix.height() as f32) as usize).min(pix.height() as usize - 1)
                * pix.width() as usize
        };
        let span = |half: f32| {
            let a = ((cx - half).round() as usize).clamp(l, right);
            let b = ((cx + half).round() as usize).clamp(a, right);
            a..b
        };
        let src = face.data().as_chunks::<4>().0;
        let border = image.data().as_chunks::<4>().0;
        let step = face.width() as f32 * 0.5 / inner.max(0.001);
        let fixed = (step * 65536.) as usize;
        let edge = self.outline.map(|(ink, w)| {
            let [_, r, g, b] = ink.to_be_bytes();
            ([r, g, b, 255], (radius - w * s).clamp(0., radius))
        });
        for y in top..bottom {
            let dy = y as f32 + 0.5 - cy;
            let row = &mut dst[(y - first) * stride..(y + 1 - first) * stride];
            let outer = span((radius * radius - dy * dy).max(0.).sqrt());
            let area = if let Some((ink, limit)) = edge {
                let inside = span((limit * limit - dy * dy).max(0.).sqrt());
                row[outer.start..inside.start].fill(ink);
                row[inside.end..outer.end].fill(ink);
                inside
            } else {
                outer
            };
            let core = if alpha == 0 {
                area.clone()
            } else {
                let d = inner * inner - dy * dy;
                let r = span(d.max(0.).sqrt());
                r.start.max(area.start)..r.end.min(area.end)
            };
            if !core.is_empty() {
                let from = row_src(face, dy, inner);
                let pixels = &src[from..from + face.width() as usize];
                let mut u = ((core.start as f32 + 0.5 - cx + inner) * step * 65536.) as usize;
                for pixel in &mut row[core.clone()] {
                    blend(pixels[(u >> 16).min(pixels.len() - 1)], pixel);
                    u += fixed;
                }
            }
            if alpha == 0 {
                continue;
            }
            let from = row_src(image, dy, radius);
            let pixels = &border[from..from + image.width() as usize];
            let scale = image.width() as f32 * 0.5 / radius;
            let step = (scale * 65536.) as usize;
            for band in [area.start..core.start, core.end..area.end] {
                let mut u = ((band.start as f32 + 0.5 - cx + radius) * scale * 65536.) as usize;
                for px in &mut row[band] {
                    let v = pixels[(u >> 16).min(pixels.len() - 1)];
                    u += step;
                    if v[3] == 0 {
                        continue;
                    }
                    let inv = if v[3] == 255 {
                        256 - alpha
                    } else {
                        256 - ((u64::from(v[3]) * alpha + 127) / 255)
                    };
                    let sum = expand(v) * alpha + expand(*px) * inv + 0x0080008000800080;
                    let packed = (sum >> 8) & 0x00ff00ff00ff00ff;
                    *px = ((packed | (packed >> 24)) as u32).to_le_bytes();
                }
            }
        }
    }
}

impl Painter<'_> {
    /// Place upright graphemes on either half of a dial. Positive radius
    /// denotes the upper arc and negative radius the lower one. The span
    /// is in radians. Cache the layer for frequently redrawn labels.
    pub fn arc_text(&mut self, center: [f32; 2], radius: f32, span: f32, label: &str, style: Text) {
        let dir = radius.signum();
        let r = radius.abs();
        if !(r > 0. && span > 0. && style.size > 0.) || label.is_empty() {
            return;
        }
        let mut width = 0.;
        let mut items = Vec::new();
        for g in label.graphemes(true).take(128) {
            let advance = self.measure(g, style) + style.size * 0.08;
            if width + advance > r * span {
                let last = self.measure("…", style);
                while width + last > r * span {
                    let Some((_, prev)) = items.pop() else { return };
                    width -= prev;
                }
                items.push(("…", last));
                width += last;
                break;
            }
            width += advance;
            items.push((g, advance));
        }
        let s = self.scale;
        let px = style.size * s;
        let (ascent, height) = self.fonts.line_metrics(px, style.bold, style.serif);
        self.immediate();
        let [_, red, green, blue] = style.color.to_be_bytes();
        let color = expand([red, green, blue, 255]);
        let stride = self.target.width() as usize;
        let rows = self.target.height() as usize;
        let dst = self.target.data_mut().as_chunks_mut::<4>().0;
        let mut at = -width * 0.5;
        for (g, advance) in items {
            let angle = (at + advance * 0.5) / r;
            at += advance;
            let (sin, cos) = angle.sin_cos();
            let x = (center[0] + self.offset[0] + r * sin) * s;
            let y = (center[1] + self.offset[1] - dir * r * cos) * s;
            let sin = sin * dir;
            let mut pen = -(advance - style.size * 0.08) * s * 0.5;
            for ch in g.chars() {
                let glyph = self.fonts.glyph(ch, px, style.bold, style.serif);
                let w = glyph.width;
                let left = pen + glyph.left as f32;
                pen += glyph.advance;
                if w == 0 || glyph.mask.is_empty() {
                    continue;
                }
                let h = glyph.mask.len() / w;
                let top = ascent - 0.5 * height + glyph.top as f32;
                let a = left + w as f32 * 0.5;
                let b = top + h as f32 * 0.5;
                let cx = x + a * cos - b * sin;
                let cy = y + a * sin + b * cos;
                let rx = (w as f32 * cos.abs() + h as f32 * sin.abs()) * 0.5 + 1.;
                let ry = (h as f32 * cos.abs() + w as f32 * sin.abs()) * 0.5 + 1.;
                let x0 = (cx - rx) as usize;
                let x1 = ((cx + rx).ceil() as usize).min(stride);
                if x0 >= x1 {
                    continue;
                }
                // Inverse-map the cached alpha mask, bilinear at pixel centers.
                // 8 fractional bits avoid per-pixel float conversions.
                let du = (cos * 256.).round() as i32;
                let dv = (-sin * 256.).round() as i32;
                let sample = |u: i32, v: i32| -> u32 {
                    if (u as usize) < w && (v as usize) < h {
                        u32::from(glyph.mask[v as usize * w + u as usize])
                    } else {
                        0
                    }
                };
                for j in (cy - ry) as usize..((cy + ry).ceil() as usize).min(rows) {
                    let dx = x0 as f32 + 0.5 - x;
                    let dy = j as f32 + 0.5 - y;
                    let mut u = ((dx * cos + dy * sin - left - 0.5) * 256.) as i32;
                    let mut v = ((dy * cos - dx * sin - top - 0.5) * 256.) as i32;
                    for pixel in &mut dst[j * stride + x0..j * stride + x1] {
                        let (i, k) = (u >> 8, v >> 8);
                        let (fx, fy) = ((u & 255) as u32, (v & 255) as u32);
                        u += du;
                        v += dv;
                        if i < -1 || k < -1 || i >= w as i32 || k >= h as i32 {
                            continue;
                        }
                        let upper = sample(i, k) * (256 - fx) + sample(i + 1, k) * fx;
                        let lower = sample(i, k + 1) * (256 - fx) + sample(i + 1, k + 1) * fx;
                        let alpha = (upper * (256 - fy) + lower * fy + 32768) >> 16;
                        if alpha == 0 {
                            continue;
                        }
                        let value = lerp(expand(*pixel), color, u64::from(alpha + (alpha >> 7)));
                        *pixel = ((value | (value >> 24)) as u32).to_le_bytes();
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Context, Pixmap, Rect};
    #[test]
    fn reveal_is_round_at_fractional_scale_and_preserves_live_chrome() {
        let mut ctx = Context::default();
        let mut target = Pixmap::new(234, 165).unwrap();
        let clip = Rect::new(14., 12., 126., 88.);
        for radius in [0., 0.2, 8., 38.5, 140.] {
            ctx.render(&mut target, 1.5, |ui| {
                ui.clear(0x000000);
                let old = ui.paint.snapshot();
                ui.clear(0x00ff00);
                ui.paint.rounded(clip, 0., 0xffffff);
                ui.paint.reveal_circle(clip, [42., 66.], radius, &old);
            });
            for (i, pixel) in target.data().as_chunks::<4>().0.iter().enumerate() {
                let x = (i % 234) as f32 + 0.5;
                let y = (i / 234) as f32 + 0.5;
                if !clip.contains([x / 1.5, y / 1.5]) {
                    assert_eq!(*pixel, [0, 255, 0, 255]);
                } else {
                    let d = (x - 63.).hypot(y - 99.);
                    let a = ((radius * 1.5 + 0.5 - d).clamp(0., 1.) * 255.).round() as u8;
                    assert!(
                        a.abs_diff(pixel[0]) <= 1,
                        "{x}, {y}: {pixel:?} expected {a}"
                    );
                    assert_eq!(*pixel, [pixel[0], pixel[0], pixel[0], 255]);
                }
            }
        }
    }

    #[test]
    fn backdrop_interpolates_both_axes_and_preserves_clipped_edges() {
        let mut ctx = Context::default();
        let mut target = Pixmap::new(12, 12).unwrap();
        let mut mesh = Pixmap::new(2, 2).unwrap();
        for (dst, color) in mesh.data_mut().as_chunks_mut::<4>().0.iter_mut().zip([
            [0, 0, 0, 255],
            [240, 0, 0, 255],
            [0, 240, 0, 255],
            [240, 240, 0, 255],
        ]) {
            *dst = color;
        }
        ctx.render(&mut target, 1., |ui| {
            ui.clear(0xffffff);
            ui.paint.backdrop(Rect::new(1., 1., 10., 10.), &mesh);
        });
        assert_eq!(target.pixel(0, 6).unwrap().blue(), 255);
        for i in 4..8 {
            let a = target.pixel(i, i).unwrap();
            let b = target.pixel(i + 1, i + 1).unwrap();
            assert_eq!(a.red(), a.green());
            assert_eq!(b.green() - a.green(), 48);
        }
    }

    #[test]
    fn clipped_batches_match_single_draws_across_band_boundaries() {
        use super::CircularSprite;
        let mut ctx = Context::default();
        let mut target = Pixmap::new(1501, 1001).unwrap();
        let mut reference = target.clone();
        let mut inner = Pixmap::new(15, 15).unwrap();
        inner.fill(super::rgb(0x11cc55));
        let mut outer = Pixmap::new(20, 20).unwrap();
        outer.fill(super::rgb(0xff6070));
        let items: Vec<_> = (0..12)
            .map(|i| CircularSprite {
                rect: Rect::new(
                    -82. + (i % 4) as f32 * 282.,
                    -24. + (i / 4) as f32 * 253.,
                    355.,
                    355.,
                ),
                face: &inner,
                outline: Some((0xc46420, 2.5)),
                rim: Some((&outer, 0.6, 0.75)),
            })
            .collect();
        let clip = Rect::new(20., 19., 1165., 750.);
        ctx.render(&mut target, 1.25, |ui| {
            ui.paint.circular_sprites(clip, &items)
        });
        ctx.render(&mut reference, 1.25, |ui| {
            for item in &items {
                ui.paint.circular_sprites(clip, std::slice::from_ref(item));
            }
        });
        assert!(target.data() == reference.data());
    }

    #[test]
    fn zoom_rim_fades_only_the_outer_band_and_clips_to_the_canvas() {
        let mut ctx = Context::default();
        let mut target = Pixmap::new(90, 60).unwrap();
        let mut red = Pixmap::new(30, 30).unwrap();
        red.fill(super::rgb(0xff0000));
        ctx.render(&mut target, 1., |ui| {
            ui.clear(0x000000);
            ui.paint.sprite_rim(
                Rect::new(0., 0., 60., 60.),
                Rect::new(10., 5., 48., 50.),
                &red,
                0.5,
                0.5,
            );
        });
        assert_eq!(target.pixel(9, 30).unwrap().red(), 0);
        assert_eq!(target.pixel(10, 30).unwrap().red(), 128);
        assert_eq!(target.pixel(30, 30).unwrap().red(), 255);
        assert_eq!(target.pixel(57, 30).unwrap().red(), 128);
        assert_eq!(target.pixel(58, 30).unwrap().red(), 0);
    }
}

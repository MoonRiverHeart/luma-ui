//! Clipped scanlines for frosted and refractive surfaces. Sample the
//! backdrop before painting so a panel never reads its own pixels.
use super::*;

type Rgba = [u8; 4];
fn rgba(color: Color) -> Rgba {
    let [_, r, g, b] = color.to_be_bytes();
    [r, g, b, 255]
}
#[inline]
fn blend(dst: &mut Rgba, src: Rgba, a: u16) {
    for c in 0..4 {
        dst[c] = ((u16::from(dst[c]) * (256 - a) + u16::from(src[c]) * a + 128) >> 8) as u8;
    }
}
fn cover(row: &mut [Rgba], color: Rgba, a: u16) {
    for px in row {
        blend(px, color, a)
    }
}

struct Surface {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    radius: f32,
    continuous: bool,
}
impl Surface {
    fn clipped(p: &Painter, b: Rect, radius: f32) -> Option<Self> {
        let s = p.scale;
        let b = p.positioned(b);
        let [left, top, right, bottom] = [b.x, b.y, b.right(), b.bottom()].map(|n| (n * s).round());
        let (x, y) = (left as usize, top as usize);
        let w = (right as usize)
            .min(p.target.width() as usize)
            .checked_sub(x)?;
        let h = (bottom as usize)
            .min(p.target.height() as usize)
            .checked_sub(y)?;
        if w == 0 || h == 0 {
            return None;
        }
        let half = (right - left).min(bottom - top) * 0.5;
        let requested = (radius * s).clamp(0., half);
        // Keep circular controls round. Extend non-circular corners along
        // the straight edges to preserve their apparent size.
        let continuous = requested > 0. && requested < half - 0.5;
        let radius = if continuous {
            (requested * 1.72).min(half)
        } else {
            requested
        };
        Some(Self {
            x,
            y,
            w,
            h,
            left,
            top,
            right,
            bottom,
            radius,
            continuous,
        })
    }
    // x^4 + y^4 = 1 has zero curvature at both axes, matching the
    // straight segments. Use the same profile for mask, fill and light.
    fn inset(&self, n: f32) -> f32 {
        if n <= 0. {
            return 0.;
        }
        if self.continuous {
            let v = (n / self.radius).min(1.);
            self.radius * (1. - (1. - v.powi(4)).max(0.).sqrt().sqrt())
        } else {
            self.radius - (self.radius * self.radius - n * n).max(0.).sqrt()
        }
    }
    fn span(&self, j: usize) -> (usize, usize, u16, u16) {
        let y = (self.y + j) as f32 + 0.5;
        let n = self.radius - (y - self.top).min(self.bottom - y);
        let d = self.inset(n);
        let left = (self.left + d - self.x as f32).max(0.);
        let right = (self.right - d - self.x as f32).min(self.w as f32);
        (
            left.floor() as usize,
            right.ceil() as usize,
            ((1. - left.fract()) * 256.) as u16,
            ((1. + right - right.ceil()) * 256.) as u16,
        )
    }
}
impl Painter<'_> {
    /// A solid rectangle with a continuous-curvature corner. Radii at
    /// least half the short side deliberately retain the capsule shape.
    pub fn smooth_rect(&mut self, b: Rect, radius: f32, color: Color) {
        self.tint(b, radius, color, 255);
    }
    /// Source-over tint. Coordinates are snapped to the physical pixel grid.
    pub fn tint(&mut self, b: Rect, radius: f32, color: Color, opacity: u8) {
        let Some(a) = Surface::clipped(self, b, radius) else {
            return;
        };
        if opacity == 0 {
            return;
        }
        self.immediate();
        let stride = self.target.width() as usize;
        let pixels = self.target.data_mut().as_chunks_mut::<4>().0;
        let alpha = u16::from(opacity) + u16::from(opacity >> 7);
        let color = rgba(color);
        for j in 0..a.h {
            let (l, r, lo, hi) = a.span(j);
            if l >= r {
                continue;
            }
            let x = (j + a.y) * stride + a.x;
            let row = &mut pixels[x + l..x + r];
            let edge = |w: u16| ((u32::from(w) * u32::from(alpha)) >> 8) as u16;
            blend(&mut row[0], color, edge(lo));
            if row.len() > 1 {
                let last = row.len() - 1;
                blend(&mut row[last], color, edge(hi));
                if alpha == 256 {
                    row[1..last].fill(color)
                } else {
                    cover(&mut row[1..last], color, alpha);
                }
            }
        }
    }
    /// Frosted glass with a reflected highlight. Higher opacity strengthens
    /// the tint. Opaque panels avoid sampling the underlying content.
    pub fn glass(&mut self, b: Rect, radius: f32, tint: Color, opacity: u8) {
        let Some(a) = Surface::clipped(self, b, radius) else {
            return;
        };
        self.immediate();
        let stride = self.target.width() as usize;
        let reflect = |y: usize| {
            let t = y as f32 / a.h as f32;
            let glow = if t < 0.48 {
                0.19 * (1. - t / 0.48)
            } else {
                0.045 * (t - 0.48) / 0.52
            };
            rgba(crate::mix(tint, 0xffffff, glow))
        };
        let pixels = self.target.data_mut().as_chunks_mut::<4>().0;
        let blur = opacity < 255 && !self.resizing;
        let step = if opacity > 230 {
            32
        } else if self.scale >= 1.6 {
            24
        } else {
            12
        };
        let cols = a.w.div_ceil(step) + 1;
        let rows = a.h.div_ceil(step) + 1;
        let mut grid = Vec::new();
        let mut lines = [Vec::new(), Vec::new()];
        if blur {
            grid.reserve(cols * rows);
            for j in 0..rows {
                let ink = reflect((j * step).min(a.h));
                for i in 0..cols {
                    let mut sum = [0u32; 4];
                    for dy in [1, 3, 5, 7] {
                        let y = (j * step + dy * step / 8)
                            .saturating_sub(step / 2)
                            .min(a.h - 1);
                        let start = (a.y + y) * stride + a.x;
                        for dx in [1, 3, 5, 7] {
                            let x = (i * step + dx * step / 8)
                                .saturating_sub(step / 2)
                                .min(a.w - 1);
                            let px = pixels[start + x];
                            for c in 0..4 {
                                sum[c] += u32::from(px[c]);
                            }
                        }
                    }
                    let mut px = sum.map(|v| (v >> 4) as u8);
                    blend(&mut px, ink, u16::from(opacity));
                    grid.push(px)
                }
            }
            for line in &mut lines {
                line.resize(a.w, [0; 4])
            }
        }
        // Expand each grid row horizontally once. Vertical interpolation
        // below is a contiguous multiply/add suitable for auto-vectorization.
        let expand = |line: &mut [Rgba], j: usize| {
            let src = &grid[j * cols..(j + 1) * cols];
            for (i, chunk) in line.chunks_mut(step).enumerate() {
                let (u, v) = (src[i], src[i + 1]);
                for (k, px) in chunk.iter_mut().enumerate() {
                    *px = u;
                    blend(px, v, (256 * k / step) as u16);
                }
            }
        };
        if blur {
            expand(&mut lines[0], 0)
        }
        let rim = (self.scale * 0.8).round().max(1.) as usize;
        for j in 0..a.h {
            if blur && j % step == 0 {
                if j > 0 {
                    lines.swap(0, 1);
                }
                expand(&mut lines[1], j / step + 1);
            }
            let (l, r, lo, hi) = a.span(j);
            if l >= r {
                continue;
            }
            let x = (a.y + j) * stride + a.x;
            let row = &mut pixels[x + l..x + r];
            let n = row.len();
            let (first, last) = (row[0], row[n - 1]);
            if blur {
                let t = (256 * (j % step) / step) as u16;
                let u = lines[0][l..r].as_flattened();
                let v = lines[1][l..r].as_flattened();
                for ((out, &a), &b) in row.as_flattened_mut().iter_mut().zip(u).zip(v) {
                    *out = ((u16::from(a) * (256 - t) + u16::from(b) * t + 128) >> 8) as u8;
                }
            } else {
                row.fill(reflect(j))
            }
            if j < rim || j + rim >= a.h {
                cover(row, [255; 4], if j < rim { 128 } else { 52 });
            } else if n > rim * 2 {
                cover(&mut row[..rim], [255; 4], 77);
                cover(&mut row[n - rim..], [255; 4], 77);
            }
            blend(&mut row[0], first, 256 - lo);
            blend(&mut row[n - 1], last, 256 - hi);
        }
    }
}

// Refract only the meniscus. The flat center transmits the composited scene
// directly. Gather the rim before writing so adjacent rows cannot feed back.
impl Painter<'_> {
    /// Clear optical surface, with a curved, light-catching edge. The lens
    /// strength is independent of tint. Use 255 for reduced transparency.
    pub fn liquid(&mut self, b: Rect, radius: f32, color: Color, opacity: u8) {
        if opacity == 255 {
            self.tint(b, radius, color, 255);
            return;
        }
        self.refractive_surface(b, radius, color, opacity)
    }
    /// An opaque writing surface with a transparent refractive rim. The
    /// interior does not load or blend the pixels behind the window.
    pub fn liquid_frame(&mut self, b: Rect, radius: f32, color: Color) {
        self.refractive_surface(b, radius, color, 255)
    }
    fn refractive_surface(&mut self, b: Rect, radius: f32, color: Color, opacity: u8) {
        let Some(a) = Surface::clipped(self, b, radius) else {
            return;
        };
        self.immediate();
        let stride = self.target.width() as usize;
        let scale = self.scale;
        let pixels = self.target.data_mut().as_chunks_mut::<4>().0;
        let ink = rgba(color);
        let depth = (8. * scale)
            .min(a.radius)
            .min(a.h.min(a.w) as f32 * 0.4)
            .max(1.);
        let border = depth.ceil() as usize;
        let rad = a.radius;
        // The normal of each straight section is constant. Cache the
        // distance-dependent displacement and the two lighting profiles.
        let profile: Vec<_> = (0..border)
            .map(|i| {
                let d = i as f32 + 0.5;
                let t = (1. - d / depth).max(0.);
                let shift = (t * t * depth * 1.75).round() as usize;
                let light = |spec: f32| {
                    (((spec * spec * 0.84 + 0.13) * (1. - d / (1.55 * scale)).max(0.)
                        + t * t * 0.12)
                        * 235.) as u16
                };
                (
                    shift,
                    (opacity as f32 * (1. - 0.49 * t)) as u16,
                    light(0.55),
                    light(0.835),
                )
            })
            .collect();
        let straight = rad.ceil() as usize;
        let mut edge = Vec::with_capacity((a.w + a.h) * border * 2);
        let rows = |j: usize| {
            let (l, r, _, _) = a.span(j);
            if r <= l {
                return (0, 0, 0, 0);
            }
            let near = j.min(a.h - 1 - j) < border;
            let left = if near { r } else { (l + border).min(r) };
            (l, left, left.max(r.saturating_sub(border)), r)
        };
        for j in 0..a.h {
            let (l, m, n, r) = rows(j);
            let fy = j as f32 + 0.5;
            let dy = fy
                - fy.clamp(
                    rad.min(a.h as f32 * 0.5),
                    (a.h as f32 - rad).max(a.h as f32 * 0.5),
                );
            for i in (l..m).chain(n..r) {
                let ax = i.min(a.w - 1 - i);
                let ay = j.min(a.h - 1 - j);
                if (ax >= straight || ay >= straight) && ax.min(ay) < border {
                    let (shift, alpha, h, v) = profile[ax.min(ay)];
                    let index = (a.y + j) * stride + a.x + i;
                    let (source, light) = if ax < ay {
                        let x = if i < a.w / 2 {
                            (i + shift).min(a.w - 1)
                        } else {
                            i.saturating_sub(shift)
                        };
                        ((a.y + j) * stride + a.x + x, h)
                    } else {
                        let y = if j < a.h / 2 {
                            (j + shift).min(a.h - 1)
                        } else {
                            j.saturating_sub(shift)
                        };
                        ((a.y + y) * stride + a.x + i, v)
                    };
                    let mut px = pixels[source];
                    blend(&mut px, ink, alpha);
                    blend(&mut px, [255; 4], light);
                    if ax.min(ay) == 0 {
                        blend(&mut px, pixels[index], 11)
                    }
                    edge.push(px);
                    continue;
                }
                let fx = i as f32 + 0.5;
                let dx = fx
                    - fx.clamp(
                        rad.min(a.w as f32 * 0.5),
                        (a.w as f32 - rad).max(a.w as f32 * 0.5),
                    );
                let (nx, ny, d) = if a.continuous {
                    let u = dx / rad;
                    let v = dy / rad;
                    let gx = u * u * u;
                    let gy = v * v * v;
                    let norm = (gx * gx + gy * gy).sqrt().max(0.00001);
                    let rho = (gx * u + gy * v).max(0.).sqrt().sqrt();
                    (
                        gx / norm,
                        gy / norm,
                        (rad * (1. - rho) * rho.powi(3) / norm).max(0.),
                    )
                } else {
                    let len = (dx * dx + dy * dy).sqrt().max(0.01);
                    (dx / len, dy / len, (rad - len).max(0.))
                };
                let t = (1. - d / depth).clamp(0., 1.);
                let bend = t * t * depth * 1.75;
                let x = ((fx - nx * bend) as usize).min(a.w - 1);
                let y = ((fy - ny * bend) as usize).min(a.h - 1);
                let index = (a.y + j) * stride + a.x + i;
                let mut px = pixels[(a.y + y) * stride + a.x + x];
                let spec = (nx * 0.55 + ny * 0.835).abs();
                let light =
                    (spec * spec * 0.84 + 0.13) * (1. - d / (1.55 * scale)).max(0.) + t * t * 0.12;
                blend(&mut px, ink, (opacity as f32 * (1. - 0.49 * t)) as u16);
                blend(&mut px, [255; 4], (light * 235.) as u16);
                if d < 0.55 {
                    blend(&mut px, pixels[index], ((0.55 - d) * 220.) as u16)
                }
                edge.push(px);
            }
        }
        let mut start = 0;
        for j in 0..a.h {
            let (l, m, n, r) = rows(j);
            let x = (a.y + j) * stride + a.x;
            let row = &mut pixels[x..x + a.w];
            for (u, v) in [(l, m), (n, r)] {
                let end = start + v - u;
                row[u..v].copy_from_slice(&edge[start..end]);
                start = end;
            }
            if m < n {
                let mut face = ink;
                let t = 1. - j as f32 / a.h as f32;
                blend(&mut face, [255; 4], (t * t * 21.) as u16);
                if opacity == 255 {
                    row[m..n].fill(face)
                } else {
                    cover(&mut row[m..n], face, u16::from(opacity));
                }
            }
        }
    }

    /// Thin antialiased inner outline suitable for a floating surface.
    pub fn outline(&mut self, b: Rect, radius: f32, width: f32, c: Color, opacity: u8) {
        if b.w < 18. || b.h < 18. || radius >= b.w.min(b.h) * 0.5 {
            if let Some(path) = self
                .positioned(b)
                .inset(width * 0.5)
                .rounded_path((radius - width * 0.5).max(0.))
            {
                self.stroke_alpha(&path, width, c, opacity)
            }
            return;
        }
        let Some(a) = Surface::clipped(self, b, radius) else {
            return;
        };
        let Some(inner) = Surface::clipped(self, b.inset(width), radius - width) else {
            return;
        };
        self.immediate();
        let stride = self.target.width() as usize;
        let pixels = self.target.data_mut().as_chunks_mut::<4>().0;
        let ink = rgba(c);
        for j in 0..a.h {
            let (l, r, lo, hi) = a.span(j);
            if l >= r {
                continue;
            }
            let y = a.y + j;
            let x = y * stride + a.x;
            let row = &mut pixels[x..x + a.w];
            let (m, n) = if y >= inner.y && y < inner.y + inner.h {
                let (il, ir, _, _) = inner.span(y - inner.y);
                let begin = (inner.x - a.x + il).clamp(l, r);
                (begin, (inner.x - a.x + ir).clamp(begin, r))
            } else {
                (r, r)
            };
            let alpha = opacity as u16;
            if m > l {
                blend(&mut row[l], ink, (lo * alpha) >> 8);
                cover(&mut row[l + 1..m], ink, alpha)
            }
            if n < r {
                cover(&mut row[n..r - 1], ink, alpha);
                blend(&mut row[r - 1], ink, (hi * alpha) >> 8)
            }
        }
    }
    /// Mask just the four desktop corners, leaving the central frame intact.
    pub fn rounded_frame(&mut self, b: Rect, radius: f32, outside: Color) {
        let Some(a) = Surface::clipped(self, b, radius) else {
            return;
        };
        self.immediate();
        let stride = self.target.width() as usize;
        let data = self.target.data_mut().as_chunks_mut::<4>().0;
        let ink = rgba(outside);
        for j in 0..(a.radius.ceil() as usize).min(a.h) {
            let (l, r, lo, hi) = a.span(j);
            for y in [j, a.h - j - 1] {
                let x = (a.y + y) * stride + a.x;
                let row = &mut data[x..x + a.w];
                if l < r {
                    row[..l].fill(ink);
                    row[r..].fill(ink);
                    blend(&mut row[l], ink, 256 - lo);
                    blend(&mut row[r - 1], ink, 256 - hi);
                }
            }
        }
        self.outline(b, radius, 1.4, 0xffffff, 166);
        self.outline(b.inset(1.4), radius - 1.4, 1., 0x122038, 88);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn continuous_corner_meets_straight_edge_with_zero_curvature() {
        let mut pixels = Pixmap::new(300, 180).unwrap();
        crate::Context::default().render(&mut pixels, 1., |ui| {
            let corner = Surface::clipped(&ui.paint, Rect::new(0., 0., 300., 180.), 32.).unwrap();
            let r = corner.radius;
            assert!(corner.continuous);
            assert_eq!(corner.inset(0.), 0.);
            let small = corner.inset(r * 0.1);
            assert!(small > 0. && small < r * 0.00004);
            assert!(corner.inset(r * 0.2) > 14. * small);
            let capsule = Surface::clipped(&ui.paint, Rect::new(0., 0., 120., 40.), 20.).unwrap();
            assert!(!capsule.continuous);
            ui.paint
                .liquid_frame(Rect::new(-145., -55., 240., 70.), 24., 0x222222);
            ui.paint
                .outline(Rect::new(288., 165., 40., 60.), 14., 1., 0xffffff, 255)
        });
    }
    #[test]
    fn clips_and_blends_without_overwriting_neighbors() {
        let mut frame = Pixmap::new(80, 64).unwrap();
        crate::Context::default().render(&mut frame, 1., |ui| {
            ui.clear(0);
            ui.paint
                .glass(Rect::new(-32., -10., 70., 60.), 12., 0x2288ff, 145);
            ui.paint
                .tint(Rect::new(26., 20., 70., 32.), 8., 0xffffff, 120);
            ui.paint
                .glass(Rect::new(79., 63., 10., 10.), 0., 0xffffff, 255);
        });
        assert_eq!(frame.pixel(55, 6).unwrap().red(), 0);
        assert_eq!(frame.pixel(79, 63).unwrap().red(), 255);
        assert_eq!(frame.pixel(50, 28).unwrap().red(), 120);
        assert!(frame.pixel(10, 15).unwrap().blue() > 90)
    }

    #[test]
    fn liquid_refracts_the_rim_and_preserves_sharp_pixels_in_the_middle() {
        let mut frame = Pixmap::new(96, 64).unwrap();
        crate::Context::default().render(&mut frame, 1., |ui| {
            ui.clear(0x000000);
            ui.paint.rounded(Rect::new(22., 0., 9., 64.), 0., 0xff0000);
            ui.paint.rounded(Rect::new(46., 0., 1., 64.), 0., 0x00ff00);
            ui.paint.liquid(Rect::new(12., 6., 72., 52.), 14., 0, 0);
        });
        let at = |x| frame.pixel(x, 32).unwrap();
        assert_eq!(at(46).green(), 255);
        assert_eq!(at(45).green(), 0);
        assert_eq!(at(11).red(), 0);
        assert!(at(13).red() > at(13).blue());
    }
}

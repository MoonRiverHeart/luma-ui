//! Integer-aligned opaque fills. One small coverage stencil per physical
//! diameter, independent of position, colour and the length of a pill.
use super::{Color, Rect};
use tiny_skia::{FillRule, Mask, Pixmap, PremultipliedColorU8 as Pixel, Transform};

#[derive(Default)]
pub(crate) struct Corners(Vec<Option<Vec<Span>>>);

struct Span {
    start: usize,
    end_gap: usize,
    // Only partially covered edge pixels need blending.
    edges: Vec<(usize, u8)>,
}

impl Corners {
    fn rows(&mut self, d: usize) -> &[Span] {
        if self.0.len() <= d {
            self.0.resize_with(d + 1, || None);
        }
        self.0[d].get_or_insert_with(|| {
            let side = d as u32;
            let mut mask = Mask::new(side, side).unwrap();
            let path = Rect::new(0., 0., side as f32, side as f32)
                .rounded_path(side as f32 / 2.)
                .unwrap();
            mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
            mask.data()
                .chunks_exact(d)
                .map(|row| {
                    let start = row.iter().position(|&v| v == 255).unwrap_or(d / 2);
                    let end_gap = row
                        .iter()
                        .rev()
                        .position(|&v| v == 255)
                        .unwrap_or(d - start);
                    let edges = row
                        .iter()
                        .enumerate()
                        .filter(|&(_, &v)| v != 0 && v != 255)
                        .map(|(i, &a)| (i, a))
                        .collect();
                    Span {
                        start,
                        end_gap,
                        edges,
                    }
                })
                .collect()
        })
    }

    pub fn fill(
        &mut self,
        target: &mut Pixmap,
        rect: Rect,
        scale: f32,
        radius: f32,
        color: Color,
        panel: bool,
    ) -> bool {
        let [x, y, right, bottom] =
            [rect.x, rect.y, rect.right(), rect.bottom()].map(|v| v * scale);
        let stride = target.width() as usize;
        let h = target.height() as usize;
        let aligned = [x, y, right, bottom].iter().all(|v| v.fract() == 0.);
        // Most channel gradients have only two fractional vertical edges.
        if !aligned {
            if radius > 0.
                || y.fract() != 0.
                || bottom.fract() != 0.
                || x < 0.
                || right > stride as f32
                || !(right - x).is_finite()
                || right - x < 1.
            {
                return false;
            }
            let top = (y as usize).min(h);
            let end = (bottom as usize).min(h);
            if top >= end {
                return true;
            }
            let [_, r, g, b] = color.to_be_bytes();
            let ink = Pixel::from_rgba(r, g, b, 255).unwrap();
            let start = x.ceil() as usize;
            let stop = right as usize;
            let before = ((x.ceil() - x) * 255.).round() as u8;
            let after = (right.fract() * 255.).round() as u8;
            for row in target.pixels_mut()[top * stride..end * stride].chunks_exact_mut(stride) {
                if before > 0 {
                    cover(&mut row[start - 1], ink, before);
                }
                row[start..stop].fill(ink);
                if after > 0 {
                    cover(&mut row[stop], ink, after);
                }
            }
            return true;
        }
        let left = x as usize;
        let top = y as usize;
        let right_clipped = (right as usize).min(stride);
        let bottom_clipped = (bottom as usize).min(h);
        if left >= right_clipped || top >= bottom_clipped {
            return true;
        }
        let [_, r, g, b] = color.to_be_bytes();
        let ink = Pixel::from_rgba(r, g, b, 255).unwrap();
        let pixels = target.pixels_mut();
        if radius <= 0. {
            if bottom_clipped == top + 1 {
                pixels[top * stride + left..top * stride + right_clipped].fill(ink);
            } else {
                for row in pixels[top * stride..bottom_clipped * stride].chunks_exact_mut(stride) {
                    row[left..right_clipped].fill(ink);
                }
            }
            return true;
        }

        let diameter = (radius * 2. * scale).min(right - x).min(bottom - y);
        // Subpixel shapes and clipped corners keep the general path rasterizer.
        if !(4.0..=320.).contains(&diameter)
            || diameter.fract() != 0.
            || x < 0.
            || y < 0.
            || right > stride as f32
            || bottom > h as f32
        {
            return false;
        }
        let d = diameter as usize;
        let spans = self.rows(d);
        let height = bottom_clipped - top;
        let width = right_clipped - left;
        for (y, row) in pixels[top * stride..bottom_clipped * stride]
            .chunks_exact_mut(stride)
            .enumerate()
        {
            let row = &mut row[left..right_clipped];
            if y >= d.div_ceil(2) && height - y > d / 2 {
                let border = scale.ceil() as usize;
                if panel && border < width / 2 && y >= border && height - y > border {
                    row[..border].fill(ink);
                    row[width - border..].fill(ink);
                } else {
                    row.fill(ink);
                }
                continue;
            }
            let span = &spans[if y < d.div_ceil(2) {
                y
            } else {
                d - (height - y)
            }];
            row[span.start..width - span.end_gap].fill(ink);
            for &(pos, alpha) in &span.edges {
                let dst = &mut row[if pos < d / 2 { pos } else { pos + width - d }];
                cover(dst, ink, alpha);
            }
        }
        true
    }
}

fn cover(dst: &mut Pixel, ink: Pixel, alpha: u8) {
    let a = alpha as u16;
    let over = |src: u8, dst: u8| ((src as u16 * a + dst as u16 * (255 - a) + 127) / 255) as u8;
    *dst = Pixel::from_rgba(
        over(ink.red(), dst.red()),
        over(ink.green(), dst.green()),
        over(ink.blue(), dst.blue()),
        over(255, dst.alpha()),
    )
    .unwrap();
}

// Keep the fractional centre so moving slider handles retain subpixel precision.
#[derive(Default)]
pub(crate) struct Discs {
    masks: std::collections::HashMap<[u32; 3], Mask>,
    order: std::collections::VecDeque<[u32; 3]>,
}

impl Discs {
    pub fn fill(&mut self, target: &mut Pixmap, x: f32, y: f32, r: f32, color: Color) -> bool {
        if !(0.5..=32.).contains(&r)
            || x < r
            || y < r
            || x + r > target.width() as f32
            || y + r > target.height() as f32
            || !x.is_finite()
            || !y.is_finite()
        {
            return false;
        }
        let left = (x - r).floor();
        let top = (y - r).floor();
        let key = [x - left, y - top, r].map(f32::to_bits);
        if self.masks.len() == 128 && !self.masks.contains_key(&key) {
            self.masks.remove(&self.order.pop_front().unwrap());
        }
        let mask = self.masks.entry(key).or_insert_with(|| {
            self.order.push_back(key);
            let mut mask =
                Mask::new((x + r - left).ceil() as u32, (y + r - top).ceil() as u32).unwrap();
            let path = tiny_skia::PathBuilder::from_circle(x - left, y - top, r).unwrap();
            mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
            mask
        });
        let stride = target.width() as usize;
        let start = top as usize * stride + left as usize;
        let w = mask.width() as usize;
        let [_, r, g, b] = color.to_be_bytes();
        let ink = Pixel::from_rgba(r, g, b, 255).unwrap();
        for (dst, src) in target.pixels_mut()[start..]
            .chunks_mut(stride)
            .zip(mask.data().chunks_exact(w))
        {
            for (pixel, &a) in dst.iter_mut().zip(src) {
                match a {
                    0 => {}
                    255 => *pixel = ink,
                    a => cover(pixel, ink, a),
                }
            }
        }
        true
    }
}

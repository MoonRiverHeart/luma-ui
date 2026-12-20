//! A small light field shared by the flowing background and contact shadows.
//! Its cost depends on logical area, independent of display pixel density.
use super::{Group, layout::Cell, mix::Preferences};
use luma_ui::{MotionMode, Pixmap, Rect, Ui, mix};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct River {
    mesh: Option<Pixmap>,
    time: Option<Instant>,
    phase: f32,
    shares: [f32; 4],
}

fn distribution(counts: [usize; 4], filter: Option<Group>) -> [f32; 4] {
    let total = counts.iter().sum::<usize>();
    if let Some(source) = filter {
        return Group::ALL.map(|g| f32::from(g == source));
    }
    if total == 0 {
        return [0.25; 4];
    }
    counts.map(|n| n as f32 / total as f32)
}

fn palette(shares: [f32; 4], base: u32, dark: bool) -> [[u8; 4]; 256] {
    let mut colors = [base; 256];
    let mut edge = 0.;
    for (i, share) in shares.into_iter().enumerate() {
        let start = edge;
        edge += share * 256.;
        let tint = mix(base, Group::ALL[i].color(), if dark { 0.54 } else { 0.41 });
        colors[start as usize..(edge.round() as usize).min(256)].fill(tint);
    }
    // A circular box filter preserves each band's share, including a
    // narrow band of a single video, across the repeating seam.
    let mut sums = [0i32; 3];
    let mut add = |i: usize, sign: i32| {
        let [_, r, g, b] = colors[i % 256].to_be_bytes();
        for (sum, c) in sums.iter_mut().zip([r, g, b]) {
            *sum += sign * i32::from(c);
        }
        [
            (sums[0] / 40) as u8,
            (sums[1] / 40) as u8,
            (sums[2] / 40) as u8,
            255,
        ]
    };
    for i in 236..276 {
        add(i, 1);
    }
    std::array::from_fn(|i| {
        add(i + 236, -1);
        add(i + 276, 1)
    })
}

impl River {
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        prefs: &Preferences,
        cells: &[Cell],
        counts: [usize; 4],
        filter: Option<Group>,
    ) {
        if !prefs.effects {
            self.time = None;
            return;
        }
        let now = ui.frame_time();
        let reduced = ui.motion_mode() == MotionMode::Reduced;
        let dt = self
            .time
            .replace(now)
            .map(|then| now.saturating_duration_since(then).as_secs_f32().min(0.12));
        let goal = distribution(counts, filter);
        if reduced || dt.is_none() || filter.is_some() {
            self.shares = goal;
        } else {
            let step = 1. - (-12. * dt.unwrap_or_default()).exp();
            for (v, to) in self.shares.iter_mut().zip(goal) {
                *v += (to - *v) * step;
                if (*v - to).abs() < 0.001 {
                    *v = to;
                }
            }
        }
        let flowing = prefs.flow && !reduced;
        if flowing {
            self.phase = (self.phase + dt.unwrap_or_default() * 0.44)
                .rem_euclid(20. * std::f32::consts::TAU);
        }
        if flowing || self.shares != goal {
            ui.request_redraw_after(Duration::from_millis(66));
        }
        let dark = ui.theme.background < ui.theme.text;
        let colors = palette(self.shares, ui.theme.background, dark);
        // Give phone shadows more samples. Bound the field on large
        // displays and interpolate to native resolution in the painter.
        let spacing = ((area.w * area.h).sqrt() / 218.).clamp(1.75, 5.);
        let w = (area.w / spacing).clamp(96., 396.) as u32;
        let h = (area.h / spacing).clamp(64., 350.) as u32;
        if self
            .mesh
            .as_ref()
            .is_none_or(|p| (p.width(), p.height()) != (w, h))
        {
            self.mesh = Pixmap::new(w, h);
        }
        let Some(mesh) = self.mesh.as_mut() else {
            return;
        };
        let phase = self.phase;
        let pixels = mesh.data_mut().as_chunks_mut::<4>().0;
        let stride = w as usize;
        let mut columns = Vec::with_capacity(stride);
        for ix in 0..w {
            let x = (ix as f32 + 0.5) / w as f32;
            let wave =
                0.12 * (5.5 * x - phase).sin() + 0.056 * (10. * x + phase * 0.65).cos() - 0.21 * x;
            columns.push((
                wave,
                (x * 7. - phase * 1.5).sin(),
                (x * 17. + phase * 0.8).cos(),
            ));
        }
        for (iy, row) in pixels.chunks_exact_mut(stride).enumerate() {
            let y = (iy as f32 + 0.5) / h as f32;
            let twist = 0.052 * (5.4 * y + phase * 0.5).sin();
            let glint = 0.014 * (11. * y - phase * 0.8).cos();
            for (dst, &(wave, a, b)) in row.iter_mut().zip(&columns) {
                let t = y + wave + twist * a + glint * b;
                let [r, g, b, _] = colors[((t * 256. + 512.) as usize) & 255];
                let ripple = ((t * 5. + phase * 0.4 + a * 0.19).fract().abs() - 0.5).abs();
                let light = ((0.15 - ripple).max(0.) * 66. + 4. + 4. * a) as u8;
                *dst = [
                    r.saturating_add(light),
                    g.saturating_add(light),
                    b.saturating_add(light),
                    255,
                ];
            }
        }
        if prefs.shadows {
            for c in cells {
                if c.diameter < 18. {
                    continue;
                }
                let sx = w as f32 / area.w;
                let sy = h as f32 / area.h;
                let radius = c.diameter * 0.5;
                let soft = (radius * 0.21).clamp(spacing * 2.5, 23.);
                let cx = (c.point[0] - area.x + soft * 0.12) * sx;
                let cy = (c.point[1] - area.y + soft * 0.42) * sy;
                let (rx, ry) = ((radius + soft) * sx, (radius + soft) * sy);
                let gain = if dark { 0.45 } else { 0.27 };
                let range = (cx - rx) as usize..((cx + rx).ceil() as usize).min(stride);
                for j in (cy - ry) as usize..((cy + ry).ceil() as usize).min(h as usize) {
                    let y = (j as f32 + 0.5 - cy) / sy;
                    let y2 = y * y;
                    let inner = (radius - soft * 1.5).max(0.).powi(2);
                    let outer = (radius + soft).powi(2);
                    for i in range.clone() {
                        let x = (i as f32 + 0.5 - cx) / sx;
                        let d = x * x + y2;
                        if d < inner || d >= outer {
                            continue;
                        }
                        let falloff = ((radius + soft - d.sqrt()) / (soft * 1.45)).min(1.);
                        let k = 1. - gain * falloff * falloff * (3. - 2. * falloff);
                        let p = &mut pixels[j * stride + i];
                        for ch in &mut p[..3] {
                            *ch = (*ch as f32 * k) as u8;
                        }
                    }
                }
            }
        }
        ui.paint.backdrop(area, mesh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colors_follow_the_visible_mix_and_empty_filter() {
        assert_eq!(distribution([2, 1, 0, 1], None), [0.5, 0.25, 0., 0.25]);
        let shares = distribution([0; 4], Some(Group::Following));
        assert_eq!(shares, [0., 0., 0., 1.]);
        let colors = palette(shares, 0xffffff, false);
        assert!(colors.iter().all(|c| *c == colors[0]));
    }
}

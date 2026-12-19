//! A screen sampler control and a reusable, pixel-aligned magnifier.
use crate::{Color, Painter, Pixmap, Rect, Text, Ui, color_picker::Rgba};

pub const SIDE: usize = 13;
const MID: i32 = (SIDE / 2) as i32;

/// A small RGB neighbourhood and the selected pixel's alpha.
#[derive(PartialEq)]
pub struct Magnifier {
    pixels: [Color; SIDE * SIDE],
    alpha: u8,
}

impl Magnifier {
    pub const SIZE: [u32; 2] = [202, 252];

    /// Sample at physical pixel coordinates. Unavailable neighbours at screen
    /// edges are shaded. A missing centre never produces a fabricated pick.
    pub fn sample(
        [x, y]: [i32; 2],
        mut pixel: impl FnMut(i32, i32) -> Option<Color>,
    ) -> Option<Self> {
        let centre = pixel(x, y)?;
        let pixels = std::array::from_fn(|i| {
            if i == SIDE * SIDE / 2 {
                return centre;
            }
            pixel(
                x.saturating_add((i % SIDE) as i32 - MID),
                y.saturating_add((i / SIDE) as i32 - MID),
            )
            .unwrap_or(0x383d4b)
        });
        Some(Self { pixels, alpha: 255 })
    }

    pub fn from_image(image: &Pixmap, point: [i32; 2]) -> Option<Self> {
        let mut sample = Self::sample(point, |x, y| {
            let c = image.pixel(x as u32, y as u32)?.demultiply();
            Some(u32::from_be_bytes([0, c.red(), c.green(), c.blue()]))
        })?;
        sample.alpha = image.pixel(point[0] as u32, point[1] as u32)?.alpha();
        Some(sample)
    }

    pub fn at_uv(image: &Pixmap, [u, v]: [f32; 2]) -> Option<Self> {
        if !(0.0..1.).contains(&u) || !(0.0..1.).contains(&v) {
            return None;
        }
        Self::from_image(
            image,
            [
                (u * image.width() as f32) as i32,
                (v * image.height() as f32) as i32,
            ],
        )
    }

    /// Desktop captures contain the composited display colour.
    pub fn color(&self) -> Rgba {
        Rgba::from_packed((self.pixels[SIDE * SIDE / 2] << 8) | u32::from(self.alpha))
    }

    /// Place beside the pointer and flip near the right and bottom edges.
    pub fn position(area: Rect, [x, y]: [f32; 2], scale: f32) -> [f32; 2] {
        let place = |p: f32, start: f32, end: f32, size: u32| {
            let size = size as f32 * scale;
            let gap = 22. * scale;
            let a = if p + gap + size <= end {
                p + gap
            } else {
                p - gap - size
            };
            a.clamp(start, (end - size).max(start))
        };
        [
            place(x, area.x, area.right(), Self::SIZE[0]),
            place(y, area.y, area.bottom(), Self::SIZE[1]),
        ]
    }

    /// Draw the grid, outlined centre pixel and readout in logical coordinates.
    pub fn paint(&self, p: &mut Painter, [x, y]: [f32; 2]) {
        let [x, y] = [x, y].map(|n| (n * p.scale()).round() / p.scale());
        let rect = |dx, dy, w, h| Rect::new(x + dx, y + dy, w, h);
        let color = self.color();
        let [r, g, b, a] = color.packed().to_be_bytes();
        let palette = p.style().dark;
        p.rounded(rect(0., 0., 202., 252.), 0., palette.border);
        p.rounded(rect(1., 1., 200., 250.), 0., palette.background);
        for (i, &pixel) in self.pixels.iter().enumerate() {
            let cell = rect(
                10. + (i % SIDE) as f32 * 14.,
                10. + (i / SIDE) as f32 * 14.,
                14.,
                14.,
            );
            p.rounded(cell, 0., crate::mix(pixel, palette.soft, 0.28));
            p.rounded(cell.inset(0.5), 0., pixel);
        }
        p.rounded(rect(91., 91., 20., 20.), 0., 0x12141c);
        p.rounded(rect(93., 93., 16., 16.), 0., 0xffffff);
        p.rounded(rect(95., 95., 12., 12.), 0., color.rgb());
        p.control(rect(11., 203., 38., 38.), 7., 0xffffff);
        p.control(rect(12., 204., 36., 36.), 6., color.rgb());
        p.text(
            rect(59., 199., 137., 23.),
            &color.hex(),
            Text::new(15., palette.text).bold(),
        );
        p.text(
            rect(59., 222., 139., 21.),
            &format!("RGBA  {r} {g} {b} {a}"),
            Text::new(12., palette.muted),
        );
    }
}

impl Ui<'_> {
    /// Fit a source image, magnify the original pixels during a drag and
    /// return the colour only when the pointer is released inside the image.
    pub fn image_eyedropper(&mut self, area: Rect, image: &Pixmap) -> Option<Rgba> {
        let response = self.image_viewport(area, image, crate::viewport::ScaleMode::Fit);
        self.magnify_image(response, image, false)
    }

    /// Overlay a magnifier on an existing image viewport. Always sample the
    /// original image. With live=true, also return colours during a drag.
    pub fn magnify_image(
        &mut self,
        response: crate::viewport::ViewportResponse,
        image: &Pixmap,
        live: bool,
    ) -> Option<Rgba> {
        if let Some(uv) = response.released {
            return Magnifier::at_uv(image, uv).map(|lens| lens.color());
        }
        if let Some(uv) = response.hover
            && let Some(point) = response.view.project(uv)
            && let Some(lens) = Magnifier::at_uv(image, uv)
        {
            // Mark the source after sampling so the target cannot tint itself.
            self.paint
                .circle(point[0], point[1], 7., self.style().dark.background);
            self.paint.circle(point[0], point[1], 5.5, 0xffffff);
            self.paint
                .circle(point[0], point[1], 3.5, lens.color().rgb());
            let pos = Magnifier::position(self.content_bounds(), point, 1.);
            lens.paint(&mut self.paint, pos);
            if live && response.pressed {
                return Some(lens.color());
            }
        }
        None
    }

    /// Press and drag to pick a desktop pixel. On Wayland the desktop portal
    /// supplies a snapshot first. Only a confirmed release returns a colour.
    /// Without the screen-picker feature this draws nothing.
    pub fn eyedropper(&mut self, rect: Rect) -> Option<Rgba> {
        #[cfg(not(feature = "screen-picker"))]
        {
            let _ = rect;
            None
        }
        #[cfg(feature = "screen-picker")]
        {
            let hit = self.input.register(rect, crate::input::Kind::Eyedropper);
            let state = &mut self.input.pick;
            let failed = state.failed == Some(hit.id);
            let label = if failed {
                "取色失败"
            } else if state.portal && state.pending == Some(hit.id) {
                "等待授权"
            } else if state.portal {
                "屏幕取色"
            } else {
                "拖动取色"
            };
            let t = self.theme;
            let fg = if failed { 0xdc5149 } else { t.accent };
            self.paint
                .control(rect, 8., if hit.hover { t.border } else { t.soft });
            let (x, y) = (rect.cx() - 30., rect.cy());
            self.paint
                .line(&[(x - 6., y + 6.), (x + 4., y - 4.)], 3., fg);
            self.paint
                .line(&[(x - 2., y - 5.), (x + 5., y + 2.)], 2., fg);
            self.paint.circle(x + 5., y - 5., 3., fg);
            self.paint.circle(x - 7., y + 7., 1.2, fg);
            self.paint.text(
                Rect::new(x + 13., rect.y, 60., rect.h),
                label,
                Text::new(13., fg).bold(),
            );
            if let Some((id, color)) = state.picked
                && id == hit.id
            {
                state.picked = None;
                return Some(color);
            }
            None
        }
    }
}

#[cfg(feature = "screen-picker")]
#[derive(Default)]
pub(crate) struct PickState {
    pub portal: bool,
    pub pending: Option<usize>,
    pub failed: Option<usize>,
    pub picked: Option<(usize, Rgba)>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Context, Event, TouchPhase};

    #[test]
    fn centre_pixel_and_alpha_are_preserved_at_image_edges() {
        let mut pixels = Pixmap::new(2, 1).unwrap();
        pixels
            .data_mut()
            .copy_from_slice(&[128, 0, 0, 128, 55, 182, 147, 255]);
        let at = |u| Magnifier::at_uv(&pixels, [u, 0.]).map(|s| s.color().packed());
        assert_eq!(at(0.), Some(0xff000080));
        assert_eq!(at(0.999), Some(0x37b693ff));
        assert_eq!(at(1.), None);
        assert_eq!(at(-0.01), None);
        assert_eq!(at(f32::NAN), None);
        assert!(Magnifier::from_image(&pixels, [0, 1]).is_none());
    }

    #[test]
    fn lens_flips_on_negative_origin_and_high_density_monitors() {
        let screen = Rect::new(-1920., -120., 1920., 1080.);
        for mouse in [[-1920., -120.], [-1., 959.], [-1900., 930.], [-15., -80.]] {
            let [x, y] = Magnifier::position(screen, mouse, 2.);
            let lens = Rect::new(x, y, 404., 504.);
            assert!(
                x >= screen.x
                    && y >= screen.y
                    && lens.right() <= screen.right()
                    && lens.bottom() <= screen.bottom()
            );
            assert!(!lens.inset(-6.).contains(mouse));
        }
    }

    #[test]
    fn image_picking_commits_the_release_and_ignores_padding_and_cancellation() {
        let mut ctx = Context::default();
        let mut target = Pixmap::new(360, 440).unwrap();
        let mut pixels = Pixmap::new(2, 1).unwrap();
        pixels
            .data_mut()
            .copy_from_slice(&[12, 34, 56, 255, 255, 83, 12, 255]);
        let mut render = |event: Option<(TouchPhase, f32, f32)>| {
            if let Some((phase, x, y)) = event {
                ctx.event(Event::Touch { id: 1, phase, x, y });
            }
            let mut result = None;
            ctx.render(&mut target, 1., |ui| {
                result = ui.image_eyedropper(ui.bounds(), &pixels).map(Rgba::packed);
            });
            result
        };
        use TouchPhase::*;
        assert_eq!(render(None), None);
        assert_eq!(render(Some((Start, 20., 200.))), None);
        assert_eq!(render(Some((Move, 310., 210.))), None);
        assert_eq!(render(Some((End, 310., 210.))), Some(0xff530cff));
        assert_eq!(render(None), None);
        render(Some((Start, 20., 200.)));
        assert_eq!(render(Some((End, 20., 30.))), None);
        render(Some((Start, 20., 200.)));
        assert_eq!(render(Some((Cancel, 20., 200.))), None);
    }
}

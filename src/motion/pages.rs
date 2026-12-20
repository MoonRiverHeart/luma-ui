//! A single snapshot of the outgoing content, never of permanent navigation.
use super::*;
#[derive(Default)]
pub(super) struct Pages {
    last: Option<(usize, [usize; 4])>,
    slide: Option<Slide>,
    requested: bool,
}
struct Slide {
    pixels: Vec<u8>,
    start: Instant,
    forward: bool,
}

impl Ui<'_> {
    /// Call once before painting a page, while the previous frame remains in
    /// the same pixmap. Page indices define the horizontal travel direction.
    pub fn transition_page(&mut self, index: usize, area: Rect) {
        let s = self.paint.scale();
        let dst = &self.paint.target;
        let x = |v: f32| (v * s).round().clamp(0., dst.width() as f32) as usize;
        let y = |v: f32| (v * s).round().clamp(0., dst.height() as f32) as usize;
        let region = [x(area.x), y(area.y), x(area.right()), y(area.bottom())];
        let [l, t, r, b] = region;
        let pages = &mut self.motion.pages;
        pages.requested = true;
        let Some((previous, old)) = pages.last.replace((index, region)) else {
            return;
        };
        if self.motion.mode == MotionMode::Reduced
            || old != region
            || l >= r
            || t >= b
            || self.paint.resizing
            || self.paint.clear.is_none()
        {
            pages.slide = None;
            return;
        }
        if previous != index {
            let mut pixels = pages
                .slide
                .take()
                .map_or_else(Vec::new, |slide| slide.pixels);
            pixels.clear();
            if pixels.try_reserve_exact((b - t) * (r - l) * 4).is_err() {
                return;
            }
            for row in dst
                .data()
                .chunks_exact(dst.width() as usize * 4)
                .take(b)
                .skip(t)
            {
                pixels.extend_from_slice(&row[l * 4..r * 4]);
            }
            pages.slide = Some(Slide {
                pixels,
                start: self.motion.now.unwrap(),
                forward: index > previous,
            });
        } else if self.input.settle_page
            || (self.input.active.is_some() && self.input.pointer.is_some_and(|p| area.contains(p)))
            || self
                .input
                .activation
                .is_some_and(|r| area.contains([r.cx(), r.cy()]))
        {
            pages.slide = None;
        }
    }
    pub(crate) fn finish_transition(&mut self) {
        let pages = &mut self.motion.pages;
        self.input.sliding = None;
        // The composited pixels differ from the recorded page operations.
        // Discard that history even if the next frame interrupts the slide.
        self.paint.finish(pages.slide.is_none());
        if !std::mem::take(&mut pages.requested) {
            *pages = Pages::default();
            return;
        }
        let Some(slide) = &pages.slide else {
            return;
        };
        let (_, [l, t, r, b]) = pages.last.unwrap();
        let seconds = self
            .motion
            .now
            .unwrap()
            .saturating_duration_since(slide.start)
            .as_secs_f32();
        let a = seconds
            * if self.motion.mode == MotionMode::Expressive {
                24.
            } else {
                44.
            };
        // Unit step response, critically damped. Retarget from the current
        // composite even when the last transition is still in flight.
        let remaining = ((r - l) as f32 * (1. + a) * (-a).exp()).round() as usize;
        if remaining == 0 {
            pages.slide = None;
            return;
        }
        // Do not dispatch a tap to an invisible control at its final position.
        // The last few pixels of travel are within normal targeting tolerance.
        let s = self.paint.scale();
        if remaining as f32 > 3. * s {
            self.input.sliding = Some(Rect::new(
                l as f32 / s,
                t as f32 / s,
                (r - l) as f32 / s,
                (b - t) as f32 / s,
            ));
        }
        let stride = self.paint.target.width() as usize * 4;
        let width = (r - l) * 4;
        let n = remaining * 4;
        for (row, old) in self
            .paint
            .target
            .data_mut()
            .chunks_exact_mut(stride)
            .take(b)
            .skip(t)
            .zip(slide.pixels.chunks_exact(width))
        {
            let row = &mut row[l * 4..r * 4];
            if slide.forward {
                row.copy_within(..width - n, n);
                row[..n].copy_from_slice(&old[width - n..]);
            } else {
                row.copy_within(n.., 0);
                row[width - n..].copy_from_slice(&old[..n]);
            }
        }
        self.request_animation_frame();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Context, Event, Pixmap, paint::Scene};

    // Use the same physical buffer and scene across navigation, including
    // partial frames, just as a retained mobile surface does.
    struct Screen {
        ctx: Context,
        image: Pixmap,
        scene: Scene,
        clock: Instant,
    }
    impl Screen {
        fn new(mode: MotionMode) -> Self {
            let mut ctx = Context::default();
            ctx.set_motion_mode(mode);
            Self {
                ctx,
                image: Pixmap::new(240, 80).unwrap(),
                scene: Scene::default(),
                clock: Instant::now(),
            }
        }
        fn frame(&mut self, ms: u64, index: usize) -> Vec<u8> {
            let bounds = Rect::new(0., 0., 120., 40.);
            let layout = self
                .ctx
                .motion
                .begin(bounds, self.clock + Duration::from_millis(ms));
            self.ctx
                .paint_frame(&mut self.image, 2., layout, Some(&mut self.scene), |ui| {
                    let area = Rect::new(10., 10., 100., 20.);
                    ui.transition_page(index, area);
                    ui.clear(0xff0000);
                    ui.paint
                        .rounded(area, 0., [0x110000, 0x220000, 0x330000][index]);
                    ui.clickable(area, |_, _, _| {});
                });
            let data = self.image.data();
            let at = |x, y| data[4 * (y * 240_usize + x)];
            for (x, y) in [(119_usize, 19_usize), (80, 60), (19, 25), (220, 26)] {
                assert_eq!(at(x, y), 255, "navigation and gutters must not move");
            }
            (20..220).map(|x| at(x, 30)).collect()
        }
    }

    #[test]
    fn direction_interruption_and_idle_are_consistent_at_two_x() {
        for mode in [MotionMode::Standard, MotionMode::Expressive] {
            let mut s = Screen::new(mode);
            assert_eq!(s.frame(0, 0), vec![17; 200]);
            assert_eq!(s.ctx.redraw_after(), None);
            s.ctx.reset_page();
            assert_eq!(s.frame(10, 1), vec![17; 200]);
            assert!(s.ctx.redraw_after().is_some());
            let part = s.frame(55, 1);
            assert_eq!((part[0], part[199]), (17, 34));
            s.ctx.reset_page();
            assert_eq!(s.frame(56, 2), part, "retarget from visible pixels");
            assert_eq!(s.frame(1056, 2), vec![51; 200]);
            assert_eq!(s.ctx.redraw_after(), None);
            assert!(s.ctx.motion.pages.slide.is_none());
            s.frame(1060, 0);
            let back = s.frame(1105, 0);
            assert_eq!((back[0], back[199]), (17, 51));
            assert_eq!(s.frame(2060, 0), vec![17; 200]);
            assert_eq!(s.frame(3000, 0), vec![17; 200]);
        }
    }

    #[test]
    fn reduced_motion_and_interrupted_retained_frames_leave_no_ghosts() {
        let mut s = Screen::new(MotionMode::Reduced);
        s.frame(0, 0);
        assert_eq!(s.frame(5, 1), vec![34; 200]);
        assert_eq!(s.ctx.redraw_after(), None);
        s.ctx.set_motion_mode(MotionMode::Standard);
        s.frame(10, 2);
        s.frame(45, 2);
        s.ctx.event(Event::Move(30., 21.));
        s.ctx.event(Event::Down);
        assert!(s.ctx.input.active.is_none());
        s.ctx.event(Event::Up);
        assert_eq!(s.frame(46, 2), vec![51; 200]);
        assert_eq!(s.frame(47, 2), vec![51; 200]);
        assert_eq!(s.ctx.redraw_after(), None);
    }
}

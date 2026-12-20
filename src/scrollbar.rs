//! Pointer capture belongs to the window. Use the last displayed tracks on
//! mouse-down, even when press, move and release arrive between two frames.
use crate::{Rect as R, Theme, Ui, controls::ControlPainter, mix};

#[derive(Clone, Copy)]
pub struct ScrollTrack {
    pub hit: R,
    pub top: f32,
    pub height: f32,
}

#[derive(Clone, Copy)]
struct Drag {
    hit: R,
    // Keep the point that was grabbed under the pointer if output grows.
    grab: f32,
    y: f32,
    released: bool,
}

/// Explicit pointer capture for custom hosts. In a standard window use
/// [`Ui::scroll_list`] or [`Ui::scroll_position`] instead.
/// Forward pointer events between frames, then call begin, list/position
/// for each pane, and paint once on top of the contents.
#[derive(Default)]
pub struct Scrollbars {
    tracks: Vec<ScrollTrack>,
    drag: Option<Drag>,
    mouse: [f32; 2],
}

impl Scrollbars {
    pub fn tracks(&self) -> &[ScrollTrack] {
        &self.tracks
    }
    pub fn begin(&mut self, mouse: [f32; 2]) {
        self.mouse = mouse;
        self.tracks.clear();
    }

    pub fn press(&mut self, point: [f32; 2]) -> bool {
        let Some(track) = self.tracks.iter().rev().find(|t| t.hit.contains(point)) else {
            return false;
        };
        let grab = (point[1] - track.top) / track.height;
        self.drag = Some(Drag {
            hit: track.hit,
            grab: if (0.0..=1.0).contains(&grab) {
                grab
            } else {
                0.5
            },
            y: point[1],
            released: false,
        });
        true
    }

    pub fn motion(&mut self, y: f32) -> bool {
        if let Some(drag) = &mut self.drag
            && !drag.released
        {
            drag.y = y;
            return true;
        }
        false
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some_and(|d| !d.released)
    }

    pub fn release(&mut self) -> bool {
        if let Some(drag) = &mut self.drag {
            drag.released = true;
            return true;
        }
        false
    }

    pub fn cancel(&mut self) {
        self.drag = None;
        self.tracks.clear();
    }

    /// Standard lists use a top-relative visible row. Logs and terminals
    /// translate this position to their own anchor or scrollback offset.
    pub fn list(&mut self, ui: &Ui, area: R, first: &mut usize, total: usize, cap: usize) {
        self.list_delta(ui.scroll_delta(), area, first, total, cap);
    }

    fn list_delta(&mut self, delta: f32, area: R, first: &mut usize, total: usize, cap: usize) {
        if area.contains(self.mouse) && self.drag.is_none() {
            *first = first.saturating_add_signed((-delta * 3.).round() as isize);
        }
        *first = self.position(area, *first, total, cap);
    }

    pub fn position(&mut self, area: R, first: usize, total: usize, cap: usize) -> usize {
        let max = total.saturating_sub(cap);
        let mut first = first.min(max);
        if max == 0 || cap == 0 || area.h < 12. {
            return first;
        }
        // The visual thumb stays thin. The wider hit area includes the gutter.
        let hit = R::new(area.right() - 8., area.y, 12., area.h);
        let height = (area.h * cap as f32 / total as f32)
            .max(22.)
            .min(area.h - 8.);
        let travel = area.h - height;
        if let Some(drag) = self.drag.filter(|d| d.hit == hit) {
            let fraction = ((drag.y - area.y - drag.grab * height) / travel).clamp(0., 1.);
            first = (fraction as f64 * max as f64).round() as usize;
        }
        let top = area.y + travel * first as f32 / max as f32;
        self.tracks.push(ScrollTrack { hit, top, height });
        first
    }

    pub fn paint(&mut self, ui: &mut Ui) {
        self.drag = self
            .drag
            .filter(|d| !d.released && self.tracks.iter().any(|t| t.hit == d.hit));
        let t = ui.theme;
        for track in &self.tracks {
            let mut hover = false;
            // Register last so nearby rows don't take hover over the thumb.
            ui.clickable_at(track.hit, |_, h, _| hover = h);
            let active = self.drag.is_some_and(|d| d.hit == track.hit);
            let (over, down) = ui.control_motion(track.hit, (hover || active, active));
            track.paint(&mut ui.paint, t, over, down);
        }
    }
}

impl ScrollTrack {
    /// over 和 down 为悬停和按压动画的进度（0 到 1）。
    pub fn paint(&self, p: &mut impl ControlPainter, t: Theme, over: f32, down: f32) {
        let width = 4. + 3. * over;
        let x = self.hit.cx() - width / 2.;
        if over > 0.01 {
            p.rounded(
                R::new(x, self.hit.y, width, self.hit.h),
                width / 2.,
                mix(t.background, t.border, 0.42 * over),
            );
        }
        let color = mix(mix(t.border, t.muted, 0.32 + 0.5 * over), t.accent, down);
        p.rounded(R::new(x, self.top, width, self.height), width / 2., color);
    }
}

impl Ui<'_> {
    /// Add a vertical scrollbar for a virtual list. Wheel and drag change
    /// the first visible row. Paint only the visible rows after this call.
    pub fn scroll_list(&mut self, area: R, first: &mut usize, total: usize, capacity: usize) {
        self.input
            .bars
            .list_delta(self.input.scroll, area, first, total, capacity);
    }

    /// Scrollbar without wheel handling for content with its own scroll policy.
    pub fn scroll_position(
        &mut self,
        area: R,
        first: usize,
        total: usize,
        capacity: usize,
    ) -> usize {
        self.input.bars.position(area, first, total, capacity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thumb_grab_offset_release_and_track_click() {
        let mut bars = Scrollbars::default();
        let a = R::new(5., 50., 280., 500.);
        let b = R::new(305., 50., 100., 500.);
        assert_eq!(bars.position(a, 40, 100, 20), 40);
        assert_eq!(bars.position(b, 0, 40, 10), 0);
        assert!(!bars.press([270., 260.]));
        assert!(bars.press([283., 260.]));
        bars.begin([0., 0.]);
        assert_eq!(bars.position(a, 40, 100, 20), 40);
        assert!(bars.motion(360.));
        assert!(bars.release()); // no frame between move and up
        assert!(!bars.motion(3.));
        bars.begin([0., 0.]);
        assert_eq!(bars.position(b, 0, 40, 10), 0);
        assert_eq!(bars.position(a, 40, 100, 20), 60);
        assert!(bars.press([283., 50.]));
        bars.begin([0., 0.]);
        assert_eq!(bars.position(a, 60, 100, 20), 0);
        assert!(bars.motion(800.));
        assert_eq!(bars.position(a, 0, 100, 20), 80);
        bars.cancel();
        assert!(!bars.motion(0.));
        assert_eq!(bars.position(a, 5, 8, 10), 0);
        assert!(!bars.press([283., 255.]));
    }

    #[test]
    fn standard_host_captures_pointer_before_rows() {
        use crate::{Context, Event, Pixmap, TouchPhase};
        let mut ctx = Context::default();
        let mut pixels = Pixmap::new(200, 200).unwrap();
        let mut first = 0;
        let mut frame = |ctx: &mut Context| {
            ctx.render(&mut pixels, 1., |ui| {
                let area = ui.bounds();
                ui.scroll_list(area, &mut first, 100, 10);
                assert!(!ui.clickable(area, |_, _, _| {}));
            });
            first
        };
        assert_eq!(frame(&mut ctx), 0);
        for event in [
            Event::Move(198., 5.),
            Event::Down,
            Event::Move(12., 250.),
            Event::Up,
        ] {
            ctx.event(event);
        }
        assert_eq!(frame(&mut ctx), 90);
        ctx.event(Event::Move(90., 90.));
        ctx.event(Event::Scroll(1.));
        assert_eq!(frame(&mut ctx), 87);
        for (phase, y) in [(TouchPhase::Start, 180.), (TouchPhase::End, 0.)] {
            ctx.event(Event::Touch {
                id: 1,
                phase,
                x: 198.,
                y,
            });
        }
        assert_eq!(frame(&mut ctx), 0);
        ctx.event(Event::Move(198., 5.));
        ctx.event(Event::Down);
        ctx.event(Event::Blur);
        ctx.event(Event::Move(198., 200.));
        assert_eq!(frame(&mut ctx), 0);
    }
}

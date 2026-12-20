//! Shared opening and closing transition. The native host receives exactly
//! one request, only after the circular reveal covers the canvas.
use super::{Item, VideoMap, VideoPlayer};
use luma_ui::{Key, MotionMode, Pixmap, Rect, Text, Ui};
use std::time::Instant;

pub(super) struct Expansion {
    anchor: [f32; 2],
    canvas: Rect,
    window: Rect,
    scale: f32,
    poster: Option<Pixmap>,
    start: Instant,
    progress: f32,
    closing: bool,
    player: VideoPlayer,
    title: String,
    face: Option<Pixmap>,
    backdrop: Option<Pixmap>,
    submitted: bool,
    stage: Option<Rect>,
}

impl Expansion {
    pub fn new(item: &Item, tap: [f32; 2], canvas: Rect, start: Instant) -> Option<Self> {
        Some(Self {
            anchor: [
                (tap[0] - canvas.x) / canvas.w,
                (tap[1] - canvas.y) / canvas.h,
            ],
            canvas,
            window: Rect::default(),
            scale: 0.,
            poster: None,
            start,
            progress: 0.,
            closing: false,
            player: VideoPlayer::bilibili(&item.video.bv)?,
            title: item.video.title.clone(),
            face: item
                .layers
                .detail
                .as_ref()
                .or(item.layers.cover.as_ref())
                .map(|c| c.image.clone())
                .or_else(|| item.layers.dial.as_ref().map(|d| d.image.clone())),
            backdrop: None,
            submitted: false,
            stage: None,
        })
    }
    fn advance(&mut self, now: Instant, mode: MotionMode) -> f32 {
        let duration = match mode {
            MotionMode::Expressive => 0.44,
            MotionMode::Standard => 0.30,
            MotionMode::Reduced => 0.,
        };
        let dt = now.saturating_duration_since(self.start).as_secs_f32();
        self.start = now;
        if duration == 0. {
            self.progress = if self.closing { 0. } else { 1. };
        } else if self.closing {
            self.progress = (self.progress - dt / (duration * 0.84)).max(0.);
        } else {
            self.progress = (self.progress + dt / duration).min(1.);
        }
        let p = self.progress;
        // Minimum-jerk trajectory. Reverse the same trajectory on dismissal.
        p * p * p * (10. + p * (-15. + 6. * p))
    }
    pub(super) fn layout(&mut self, canvas: Rect, window: Rect, scale: f32) {
        if self.canvas != canvas || self.window != window || self.scale != scale {
            // A snapshot only belongs to the frame geometry that produced it.
            self.backdrop = None;
            self.poster = None;
            self.canvas = canvas;
            self.window = window;
            self.scale = scale;
        }
    }

    fn aperture(&self, t: f32) -> ([f32; 2], f32) {
        let b = self.canvas;
        let [u, v] = self.anchor;
        let center = [b.x + u * b.w, b.y + v * b.h];
        let dx = u.max(1. - u) * b.w;
        let dy = v.max(1. - v) * b.h;
        // One physical pixel of overscan covers the antialiased far corner.
        (center, (dx.hypot(dy) + self.scale.recip()) * t)
    }
}

// The cached cover is already a disc. Take the largest opaque rectangle
// matching the canvas so the picture stays still while the mask expands.
fn poster(face: &Pixmap, canvas: Rect) -> Option<Pixmap> {
    let (w, h) = (face.width(), face.height());
    let scale = w.min(h).saturating_sub(3) as f32 / canvas.w.hypot(canvas.h);
    let cw = (canvas.w * scale) as u32;
    let ch = (canvas.h * scale) as u32;
    let rect = tiny_skia::IntRect::from_xywh(((w - cw) / 2) as i32, ((h - ch) / 2) as i32, cw, ch)?;
    let mut image = face.clone_rect(rect)?;
    for pixel in image.data_mut().as_chunks_mut::<4>().0 {
        for c in &mut pixel[..3] {
            *c = (*c as u16 * 3 / 5) as u8;
        }
        pixel[3] = 255;
    }
    Some(image)
}

impl VideoMap {
    pub(super) fn safe_canvas(&self, r: Rect) -> Rect {
        let safe = self.player_safe.unwrap_or(r);
        let x = r.x.max(safe.x);
        let y = r.y.max(safe.y);
        Rect::new(
            x,
            y,
            r.right().min(safe.right()) - x,
            r.bottom().min(safe.bottom()) - y,
        )
    }
    /// Distance from the native video surface to the bottom of the window.
    pub fn player_bottom(&self) -> f32 {
        if self.fullscreen() {
            return 0.;
        }
        self.expansion
            .as_ref()
            .and_then(|e| {
                e.stage
                    .map(|r| e.window.bottom() - self.safe_canvas(r).bottom() + 48.)
            })
            .unwrap_or(0.)
    }
    /// The selected video owns input until the return completes.
    pub fn expanded(&self) -> bool {
        self.expansion.is_some()
    }
    /// Constrain the return controls to an unobstructed area on phones.
    pub fn set_player_safe_area(&mut self, safe: Rect) {
        self.player_safe = Some(safe);
    }
    /// Space reserved for the native player, in logical pixels.
    pub fn player_area(&self) -> Option<Rect> {
        self.expansion.as_ref()?.stage
    }
    pub fn close_player(&mut self) {
        self.media = None;
        if let Some(e) = &mut self.expansion
            && !e.closing
        {
            e.closing = true;
            e.stage = None;
            e.start = Instant::now();
        }
    }
    pub fn take_player(&mut self) -> Option<VideoPlayer> {
        let e = self.expansion.as_mut()?;
        if e.stage.is_none() || e.submitted || e.closing {
            return None;
        }
        e.submitted = true;
        let player = e.player.clone();
        self.release_decorations();
        Some(player)
    }
    /// Skip the map while the transition or the native player owns the canvas.
    pub fn covers_canvas(&self) -> bool {
        self.expansion
            .as_ref()
            .is_some_and(|e| e.backdrop.is_some() || e.stage.is_some())
    }
    /// Draw after host chrome. A visible opaque player can skip the cover.
    pub fn show_player(&mut self, ui: &mut Ui, player_visible: bool) {
        if self.expansion.is_none() {
            return;
        }
        let was_fullscreen = self.fullscreen();
        let escape = ui.shortcut(Key::Escape);
        if was_fullscreen {
            if escape {
                self.leave_fullscreen();
                ui.request_redraw();
            } else {
                if let Some(e) = &mut self.expansion {
                    e.stage = Some(e.canvas);
                }
                ui.clear(0x000000);
                return;
            }
        }
        let Some(e) = &self.expansion else { return };
        let b = e.canvas;
        let safe = self.safe_canvas(b);
        let e = self.expansion.as_mut().unwrap();
        e.layout(b, ui.bounds(), ui.paint.scale());
        let t = e.advance(ui.frame_time(), ui.motion_mode()).clamp(0., 1.);
        let arrived = e.progress == 1. && !e.closing;
        if arrived {
            e.backdrop = None;
        } else if e.backdrop.is_none() {
            e.backdrop = Some(ui.paint.snapshot());
        }
        ui.clickable_at(b, |_, _, _| {});
        // A shortcut stays pressed for the whole frame. One key leaves
        // exactly one level, even when the normal bar is redrawn immediately.
        let escape = escape && !was_fullscreen;
        let back = Rect::new(safe.x + 10., safe.y + 6., 92., 34.);
        let mut hot = false;
        let clicked = arrived && ui.clickable_at(back, |_, over, down| hot = over || down);
        if player_visible && arrived && !escape && !clicked {
            e.poster = None;
            ui.paint.rounded(b, 0., 0x0d1012);
        } else {
            if e.poster.is_none() {
                e.poster = e.face.as_ref().and_then(|face| poster(face, b));
            }
            if let Some(poster) = &e.poster {
                ui.paint.backdrop(b, poster);
            } else {
                ui.paint.rounded(b, 0., 0x191918);
            }
        }
        let y = safe.y + 46.;
        ui.paint
            .rounded(Rect::new(b.x, b.y, b.w, y - b.y), 0., 0x0d1012);
        ui.paint
            .control(back, 10., if hot { 0x514d4a } else { 0x323130 });
        ui.paint
            .text(back, "‹  返回", Text::new(15., 0xffffff).bold().center());
        ui.paint.text(
            Rect::new(
                safe.x + 118.,
                safe.y,
                safe.w - 134. - if self.desktop { 132. } else { 0. },
                46.,
            ),
            &e.title,
            Text::new(15., 0xffffff),
        );
        if let Some(frozen) = &e.backdrop {
            let (center, radius) = e.aperture(t);
            ui.paint.reveal_circle(b, center, radius, frozen);
            if e.closing && e.progress <= 0. {
                self.expansion = None;
                ui.request_redraw();
                return;
            }
            ui.request_animation_frame();
        } else {
            e.stage = Some(Rect::new(b.x, y, b.w, b.bottom() - y));
        }
        if clicked || escape {
            self.close_player();
            ui.request_redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn aperture_is_anchored_to_the_tap_in_every_orientation() {
        let map = crate::tests::fixture();
        let item = &map.groups[0].items[0];
        let now = Instant::now();
        for (w, h) in [(1280., 800.), (390., 844.), (844., 390.)] {
            let b = Rect::new(76., 64., w, h);
            let tap = [b.right() - 41., b.y + 87.];
            let mut e = Expansion::new(item, tap, b, now).unwrap();
            e.layout(b, Rect::new(0., 0., b.right(), b.bottom() + 56.), 2.);
            let mut prev = e.aperture(0.).1;
            assert_eq!(prev, 0.);
            for i in 1..=88 {
                let t = e.advance(now + Duration::from_millis(i * 5), MotionMode::Expressive);
                let ([x, y], radius) = e.aperture(t);
                assert!((x - tap[0]).abs() < 0.001 && (y - tap[1]).abs() < 0.001);
                assert!(radius >= prev);
                prev = radius;
                if i == 44 {
                    assert!((t - 0.5).abs() < 0.001)
                }
            }
            let ([cx, cy], radius) = e.aperture(1.);
            for x in [b.x, b.right()] {
                for y in [b.y, b.bottom()] {
                    assert!((x - cx).hypot(y - cy) < radius);
                }
            }
            assert!((radius - (w - 41.).hypot(h - 87.) - 0.5).abs() < 0.001);
            e.closing = true;
            let t = e.advance(now + Duration::from_millis(620), MotionMode::Expressive);
            assert!(t > 0. && t < 1.);
            assert_eq!(e.aperture(t).0, [cx, cy]);
            assert_eq!(
                e.advance(now + Duration::from_millis(830), MotionMode::Expressive),
                0.
            );
        }
    }

    #[test]
    fn off_center_click_survives_rotation_without_reusing_a_stale_snapshot() {
        use luma_ui::{Context, Event};
        let mut map = crate::tests::fixture();
        let mut ctx = Context::default().with_motion_mode(MotionMode::Expressive);
        let mut image = Pixmap::new(400, 800).unwrap();
        let portrait = Rect::new(0., 62., 400., 660.);
        ctx.render(&mut image, 1., |ui| map.show(ui, portrait));
        for event in [Event::Move(225., 378.), Event::Down, Event::Up] {
            ctx.event(event);
        }
        ctx.render(&mut image, 1., |ui| map.show(ui, portrait));
        let e = map.expansion.as_ref().unwrap();
        assert_eq!(e.aperture(0.4).0, [225., 378.]);
        let landscape = Rect::new(76., 42., 724., 358.);
        let mut image = Pixmap::new(1600, 800).unwrap();
        ctx.render(&mut image, 2., |ui| map.show(ui, landscape));
        let e = map.expansion.as_ref().unwrap();
        let [x, y] = e.aperture(0.6).0;
        assert!((x - (76. + 225. / 400. * 724.)).abs() < 0.001);
        assert!((y - (42. + 316. / 660. * 358.)).abs() < 0.001);
        assert_eq!(e.backdrop.as_ref().unwrap().width(), 1600);
        map.set_player_safe_area(Rect::new(12., 26., 776., 354.));
        ctx = Context::default().with_motion_mode(MotionMode::Reduced);
        ctx.render(&mut image, 2., |ui| map.show(ui, landscape));
        assert_eq!(map.player_area(), Some(Rect::new(76., 88., 724., 312.)));
        assert_eq!(map.player_bottom(), 68.);
        assert!(map.expansion.as_ref().unwrap().backdrop.is_none());
    }
}

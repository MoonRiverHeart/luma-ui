//! Exact solution of a critically damped spring. A retarget changes the
//! equilibrium only, so position and velocity are continuous at input time.
use super::*;
use crate::Context;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    panic::Location,
};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionMode {
    /// Draw the final state immediately, including on navigation.
    Reduced,
    /// Short page transitions and standard control tweens.
    #[default]
    Standard,
    /// Spring-driven layout and control-specific interaction feedback.
    Expressive,
}

#[derive(Clone, Copy)]
pub(super) struct Spring {
    pub value: f32,
    velocity: f32,
    goal: f32,
    time: Instant,
}

impl Spring {
    pub fn new(value: f32, now: Instant) -> Self {
        Self {
            value,
            velocity: 0.,
            goal: value,
            time: now,
        }
    }
    // A tap may complete before a single pressed frame is drawn.
    pub fn push(&mut self, speed: f32) {
        self.velocity = self.velocity.max(speed);
    }
    pub fn step(&mut self, goal: f32, now: Instant, omega: f32, eps: f32) -> bool {
        let dt = now.saturating_duration_since(self.time).as_secs_f32();
        self.time = now;
        if dt > 0. && (self.value != self.goal || self.velocity != 0.) {
            let decay = (-omega * dt).exp();
            let offset = self.value - self.goal;
            let drift = (self.velocity + omega * offset) * dt;
            self.value = self.goal + (offset + drift) * decay;
            self.velocity = (self.velocity - omega * drift) * decay;
        }
        self.goal = goal;
        if (self.value - goal).abs() < eps && self.velocity.abs() < omega * eps {
            self.value = goal;
            self.velocity = 0.;
            return false;
        }
        true
    }
}

#[derive(PartialEq, Eq, Hash)]
enum LayoutKey {
    Automatic(u64),
    Explicit(u64),
    Crop(u64),
}
struct Layout {
    axes: [Spring; 4],
    seen: bool,
}
#[derive(Default)]
pub(super) struct Dynamics {
    layout: HashMap<LayoutKey, Layout>,
    occurrences: HashMap<u64, u32>,
}

impl Dynamics {
    pub fn reset(&mut self) {
        // Explicit keys can identify common chrome across a page change.
        // Entries absent on the new page expire at the end of this frame.
        self.layout
            .retain(|k, _| matches!(k, LayoutKey::Explicit(_) | LayoutKey::Crop(_)));
        self.occurrences.clear();
    }
    pub fn end(&mut self) {
        self.layout.retain(|_, l| std::mem::take(&mut l.seen));
        self.occurrences.clear();
    }
}
impl Motion {
    pub(crate) fn set_mode(&mut self, mode: MotionMode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.zoom = None;
        self.window = None;
        self.dynamics = Dynamics::default();
        self.controls.clear();
        // Keep the slot count even when a toolbar changes modes mid-frame.
        for v in &mut self.values {
            v.from = v.to;
            v.spring = Spring::new(v.to, v.start);
        }
        if mode == MotionMode::Reduced {
            self.pages = Default::default();
            self.zoom = None;
        }
    }
}
impl Context {
    pub fn with_motion_mode(mut self, mode: MotionMode) -> Self {
        self.set_motion_mode(mode);
        self
    }
    pub fn motion_mode(&self) -> MotionMode {
        self.motion.mode
    }
    pub fn set_motion_mode(&mut self, mode: MotionMode) {
        self.motion.set_mode(mode);
        if mode == MotionMode::Reduced {
            self.input.sliding = None;
        }
    }
}

impl Ui<'_> {
    pub fn motion_mode(&self) -> MotionMode {
        self.motion.mode
    }
    pub fn set_motion_mode(&mut self, mode: MotionMode) {
        if self.motion.mode != mode {
            self.motion.set_mode(mode);
            self.request_redraw();
        }
    }
    /// Spring a custom layout rectangle using a stable logical key. Use the
    /// result for both drawing and hit testing, including after reordering.
    pub fn animate_rect(&mut self, key: impl Hash, target: Rect) -> Rect {
        if self.motion.mode != MotionMode::Expressive {
            return target;
        }
        let mut hash = DefaultHasher::new();
        key.hash(&mut hash);
        self.layout_step(LayoutKey::Explicit(hash.finish()), target)
    }
    /// Spring a normalized source rectangle independently of changes to the
    /// destination window. Use with Painter::image_region. The tolerance is
    /// in texture coordinates, not logical window pixels.
    pub fn animate_crop(&mut self, key: impl Hash, target: Rect) -> Rect {
        if self.motion.mode != MotionMode::Expressive {
            return target;
        }
        let mut hash = DefaultHasher::new();
        key.hash(&mut hash);
        self.layout_step(LayoutKey::Crop(hash.finish()), target)
    }
    // The call site separates conditionally inserted controls. Repeated calls
    // at a single site use row order unless the caller supplies a stable key.
    #[track_caller]
    pub(crate) fn widget_rect(&mut self, target: Rect) -> Rect {
        if self.fixed_layout || self.motion.mode != MotionMode::Expressive {
            return target;
        }
        let mut hash = DefaultHasher::new();
        Location::caller().hash(&mut hash);
        let count = self
            .motion
            .dynamics
            .occurrences
            .entry(hash.finish())
            .or_default();
        count.hash(&mut hash);
        *count += 1;
        self.layout_step(LayoutKey::Automatic(hash.finish()), target)
    }
    fn layout_step(&mut self, key: LayoutKey, target: Rect) -> Rect {
        let now = self.motion.now.unwrap();
        let coords = [target.x, target.y, target.w, target.h];
        if !coords.iter().all(|v| v.is_finite()) {
            return target;
        }
        let crop = matches!(key, LayoutKey::Crop(_));
        let item = self
            .motion
            .dynamics
            .layout
            .entry(key)
            .or_insert_with(|| Layout {
                axes: coords.map(|v| Spring::new(v, now)),
                seen: false,
            });
        item.seen = true;
        // A window already interpolates the parent coordinate system.
        // Animating every child again causes lag followed by a second settle.
        if !crop && self.motion.window.is_some() {
            item.axes = coords.map(|v| Spring::new(v, now));
            return target;
        }
        let mut moving = false;
        for (axis, goal) in item.axes.iter_mut().zip(coords) {
            moving |= if crop {
                axis.step(goal, now, 23., 0.000015)
            } else {
                axis.step(goal, now, 35., 0.035)
            };
        }
        let [x, y, w, h] = item.axes.map(|a| a.value);
        if moving {
            self.request_animation_frame();
        }
        Rect::new(x, y, w, h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Event, Pixmap, TouchPhase};

    #[test]
    fn crop_keeps_moving_across_a_native_resize_and_reversal() {
        let mut ctx = Context::default();
        ctx.set_motion_mode(MotionMode::Expressive);
        let t = Instant::now();
        let mut frame = |w: u32, goal: f32, ms: u64| {
            let mut pixels = Pixmap::new(w, 90).unwrap();
            let layout = ctx.motion.begin(
                Rect::new(0., 0., w as f32, 90.),
                t + Duration::from_millis(ms),
            );
            let mut span = 0.;
            ctx.paint_frame(&mut pixels, 1., layout, None, |ui| {
                span = ui.animate_crop("camera", Rect::new(0., 0., goal, 1.)).w;
            });
            span
        };
        assert_eq!(frame(240, 1., 0), 1.);
        assert_eq!(frame(480, 0.5, 8), 1.);
        let first = frame(480, 0.5, 16);
        let second = frame(480, 0.5, 64);
        assert!(first < 1. && first > second && second > 0.5);
        assert_eq!(frame(240, 1., 64), second);
        let reversed = frame(240, 1., 72);
        assert!(reversed < second && reversed > 0.5);
        assert!(frame(240, 1., 160) > reversed);
        assert_eq!(frame(240, 1., 1250), 1.);
    }
    #[test]
    fn spring_preserves_velocity_on_reversal_independent_of_frame_rate() {
        let t = Instant::now();
        let mut a = Spring::new(0., t);
        a.step(100., t, 35., 0.01);
        let mut b = a;
        for i in 1..=10 {
            b.step(100., t + Duration::from_millis(i * 5), 35., 0.01);
        }
        let now = t + Duration::from_millis(50);
        a.step(100., now, 35., 0.01);
        assert!((a.value - b.value).abs() < 0.001);
        let old = (a.value, a.velocity);
        assert!(a.step(0., now, 35., 0.01));
        assert_eq!(old, (a.value, a.velocity));
        a.step(0., now + Duration::from_millis(1), 35., 0.01);
        assert!(a.value > old.0 && a.velocity < old.1);
        assert!(!a.step(0., now + Duration::from_secs(2), 35., 0.01));
        assert_eq!(a.value, 0.);
    }

    #[test]
    fn clickable_paints_and_picks_at_the_same_intermediate_position() {
        let mut ctx = Context::default();
        ctx.set_motion_mode(MotionMode::Expressive);
        let mut image = Pixmap::new(300, 72).unwrap();
        let t = Instant::now();
        let mut frame = |ctx: &mut Context, x, ms| {
            let mut clicked = false;
            let layout = ctx
                .motion
                .begin(Rect::new(0., 0., 300., 72.), t + Duration::from_millis(ms));
            ctx.paint_frame(&mut image, 1., layout, None, |ui| {
                let r = Rect::new(x, 15., 40., 32.);
                clicked = ui.clickable(r, |p, _, _| p.rounded(r, 0., 0x118822));
            });
            let actual = ctx.input.hits[0].0;
            assert_eq!(
                image.pixel((actual.x + 6.) as u32, 22).unwrap().green(),
                136
            );
            (actual.x, clicked)
        };
        assert_eq!(frame(&mut ctx, 10., 0).0, 10.);
        assert_eq!(frame(&mut ctx, 210., 20).0, 10.);
        let pos = frame(&mut ctx, 210., 70).0;
        assert!(pos > 50. && pos < 170.);
        ctx.event(Event::Move(pos + 20., 30.));
        ctx.event(Event::Down);
        ctx.event(Event::Up);
        assert!(frame(&mut ctx, 210., 72).1);
        ctx.event(Event::Leave);
        frame(&mut ctx, 210., 73);
        assert_eq!(frame(&mut ctx, 210., 1000).0, 210.);
        assert_eq!(ctx.redraw_after(), None);
    }

    #[test]
    fn hover_and_short_touch_produce_visible_feedback_then_go_idle() {
        let mut ctx = Context::default();
        ctx.set_motion_mode(MotionMode::Expressive);
        let t = Instant::now();
        let mut image = Pixmap::new(100, 64).unwrap();
        let mut frame = |ctx: &mut Context, ms| {
            let layout = ctx
                .motion
                .begin(Rect::new(0., 0., 100., 64.), t + Duration::from_millis(ms));
            ctx.paint_frame(&mut image, 1., layout, None, |ui| {
                ui.button("Tap");
            });
            image.data().to_vec()
        };
        let idle = frame(&mut ctx, 0);
        ctx.event(Event::Move(50., 30.));
        frame(&mut ctx, 10);
        assert_ne!(frame(&mut ctx, 60), idle);
        ctx.event(Event::Leave);
        frame(&mut ctx, 70);
        assert_eq!(frame(&mut ctx, 800), idle);
        for phase in [TouchPhase::Start, TouchPhase::End] {
            ctx.event(Event::Touch {
                id: 1,
                phase,
                x: 50.,
                y: 30.,
            });
        }
        let tap = frame(&mut ctx, 810);
        assert!(ctx.redraw_after().is_some());
        assert_ne!(frame(&mut ctx, 850), tap);
        assert_eq!(frame(&mut ctx, 1200), idle);
        assert_eq!(ctx.redraw_after(), None);
    }
}

#[cfg(test)]
mod behavior {
    use super::*;
    use crate::{Event, Pixmap};

    #[test]
    fn maximize_can_reverse_at_any_frame_without_resetting_the_viewport() {
        let mut motion = Motion::default();
        motion.set_mode(MotionMode::Expressive);
        let start = Instant::now();
        let small = Rect::new(0., 0., 1100., 750.);
        let large = Rect::new(0., 0., 1860., 1120.);
        motion.begin(small, start);
        let (first, _) = motion.begin(large, start);
        assert_eq!(first.w, small.w);
        let t = start + Duration::from_millis(52);
        let (mid, _) = motion.begin(large, t);
        let (back, _) = motion.begin(small, t);
        assert_eq!(mid.w, back.w);
        assert_eq!(mid.h, back.h);
        let (later, _) = motion.begin(small, t + Duration::from_millis(1));
        assert!(later.w >= mid.w && later.w - mid.w < 12.);
        assert_eq!(
            motion.begin(small, t + Duration::from_secs(1)),
            (small, None)
        );
    }

    #[test]
    fn slider_changes_the_grip_without_outlining_the_control() {
        let mut ctx = Context::default().with_motion_mode(MotionMode::Expressive);
        let mut canvas = Pixmap::new(240, 80).unwrap();
        let t = Instant::now();
        let mut value = 0.5;
        let mut sample = |ctx: &mut Context, ms| {
            let layout = ctx
                .motion
                .begin(Rect::new(0., 0., 240., 80.), t + Duration::from_millis(ms));
            ctx.paint_frame(&mut canvas, 1., layout, None, |ui| {
                ui.slider(&mut value, 0.0..=1.0);
            });
            canvas.data().to_vec()
        };
        let idle = sample(&mut ctx, 0);
        ctx.event(Event::Move(120., 34.));
        ctx.event(Event::Down);
        sample(&mut ctx, 5);
        let pressed = sample(&mut ctx, 70);
        assert_ne!(idle, pressed);
        for y in [20, 21, 22, 45, 46, 47] {
            let band = 4 * (y * 240 + 22)..4 * (y * 240 + 95);
            assert_eq!(idle[band.clone()], pressed[band]);
        }
        ctx.event(Event::Up);
        ctx.event(Event::Leave);
        sample(&mut ctx, 82);
        assert_eq!(sample(&mut ctx, 740), idle);
        assert_eq!(ctx.redraw_after(), None);
    }
}

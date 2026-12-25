//! A single frame timestamp drives all transitions, including their wake-up time.
use crate::{Rect, Ui, mix};
use std::collections::HashMap;
use std::time::{Duration, Instant};

mod pages;
mod physics;
pub use physics::MotionMode;
use physics::{Dynamics, Spring};

pub(crate) const FRAME: Duration = Duration::from_millis(16);
const SETTLE: Duration = Duration::from_millis(100);
const ZOOM: Duration = Duration::from_millis(180);

struct Tween {
    spring: Spring,
    start: Instant,
    from: f32,
    to: f32,
}

impl Tween {
    fn sample(&self, now: Instant, duration: Duration) -> f32 {
        let elapsed = now.saturating_duration_since(self.start);
        if elapsed >= duration {
            return self.to;
        }
        let t = elapsed.as_secs_f32() / duration.as_secs_f32();
        self.from + (self.to - self.from) * (t * t * (3. - 2. * t))
    }
}

#[derive(Default)]
pub(crate) struct Motion {
    now: Option<Instant>,
    pub interval: Option<Duration>,
    pub display_interval: Option<Duration>,
    pub animating: bool,
    pub bounds: Rect,
    zoom: Option<(Instant, f32, f32)>,
    window: Option<[Spring; 2]>,
    settle: Option<Instant>,
    controls: HashMap<(Role, [i32; 4]), ControlMotion>,
    mode: MotionMode,
    dynamics: Dynamics,
    pages: pages::Pages,
    values: Vec<Tween>,
    index: usize,
}

impl Motion {
    pub fn interval(&self) -> Duration {
        self.interval.or(self.display_interval).unwrap_or(FRAME)
    }

    pub fn begin(&mut self, bounds: Rect, now: Instant) -> (Rect, Option<Duration>) {
        // An idle window can sleep for minutes while the pointer stays over a control.
        let previous = self.now.replace(now);
        self.controls.retain(|_, v| {
            Some(v.time) == previous
                || now.saturating_duration_since(v.time) < Duration::from_secs(2)
        });
        self.animating = false;
        self.index = 0;
        let old = std::mem::replace(&mut self.bounds, bounds);
        let dx = old.w - bounds.w;
        let dy = old.h - bounds.h;
        if self.mode == MotionMode::Expressive && old.w > 0. {
            if dx != 0. || dy != 0. {
                self.settle = Some(now + SETTLE);
                if dx.abs().max(dy.abs()) >= 96. && self.window.is_none() {
                    self.window = Some([Spring::new(old.w, now), Spring::new(old.h, now)]);
                }
            }
            // One continuously retargeted viewport. A second resize must
            // never restart interpolation at the previous *destination*.
            if let Some(pair) = &mut self.window {
                let active = pair[0].step(bounds.w, now, 28., 0.012)
                    | pair[1].step(bounds.h, now, 28., 0.012);
                if active {
                    let w = pair[0].value;
                    let h = pair[1].value;
                    self.animating = true;
                    return (
                        Rect::new((bounds.w - w) * 0.5, (bounds.h - h) * 0.5, w, h),
                        Some(self.interval()),
                    );
                }
                self.window = None;
            }
        } else if old.w > 0. && (dx != 0. || dy != 0.) {
            // A drag follows the pointer exactly. A single large jump (maximize,
            // restore or snap) eases the content into place inside the new surface.
            self.zoom = (self.mode != MotionMode::Reduced && dx.abs().max(dy.abs()) >= 96.)
                .then_some((now, dx.min(28.), dy.min(28.)));
            self.settle = Some(now + SETTLE);
        }
        if let Some((start, dw, dh)) = self.zoom {
            let elapsed = now.duration_since(start);
            if elapsed < ZOOM {
                self.animating = true;
                let k = (1. - elapsed.as_secs_f32() / ZOOM.as_secs_f32()).powi(3);
                let (x, y) = (dw * k, dh * k);
                return (
                    Rect::new(-x / 2., -y / 2., bounds.w + x, bounds.h + y),
                    Some(self.interval()),
                );
            }
            self.zoom = None;
        }
        self.settle = self.settle.filter(|end| now < *end);
        (bounds, self.settle.map(|end| end - now))
    }

    pub fn value(&mut self, target: f32, duration: Duration) -> (f32, bool) {
        let now = self.now.unwrap();
        if self.values.len() == self.index {
            self.values.push(Tween {
                spring: Spring::new(target, now),
                start: now,
                from: target,
                to: target,
            });
        }
        let tween = &mut self.values[self.index];
        self.index += 1;
        if duration.is_zero() || self.mode == MotionMode::Reduced {
            tween.spring = Spring::new(target, now);
            tween.from = target;
            tween.to = target;
            return (target, false);
        }
        if self.mode == MotionMode::Expressive {
            let omega = (5.4 / duration.as_secs_f32()).clamp(1., 80.);
            let active = tween.spring.step(target, now, omega, 0.001);
            return (tween.spring.value, active);
        }
        let value = tween.sample(now, duration);
        if tween.to != target {
            *tween = Tween {
                spring: Spring::new(value, now),
                start: now,
                from: value,
                to: target,
            };
        }
        (value, value != target)
    }

    pub fn reset_page(&mut self) {
        self.dynamics.reset();
        self.values.clear();
        self.controls.clear();
        self.index = 0;
    }

    pub fn end(&mut self) {
        self.dynamics.end();
        self.values.truncate(self.index);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Custom,
    Button,
    Row,
    Slider,
    Toggle,
    Check,
    Field,
}
impl Role {
    fn response(self) -> (f32, f32, f32) {
        // Hover frequency, contact frequency and optional tap impulse.
        match self {
            Self::Button => (32., 52., 1.85),
            Self::Row => (25., 37., 1.1),
            Self::Slider => (45., 62., 0.),
            Self::Toggle => (30., 46., 1.15),
            Self::Check => (36., 58., 0.95),
            Self::Field => (22., 32., 0.),
            Self::Custom => (42., 58., 0.),
        }
    }
}
/// Persistent interaction state for one control, independent of window and renderer.
pub struct ControlMotion {
    springs: [Spring; 2],
    value: [f32; 2],
    goal: [f32; 2],
    time: Instant,
}

impl ControlMotion {
    /// The two channels usually represent hover and press. A selection
    /// indicator may also use the first channel as its checked progress.
    pub fn new(now: Instant, initial: [f32; 2]) -> Self {
        Self {
            springs: initial.map(|v| Spring::new(v, now)),
            value: initial,
            goal: initial,
            time: now,
        }
    }

    /// Sample at the renderer's frame time. The flag requests another redraw.
    pub fn sample(
        &mut self,
        role: Role,
        now: Instant,
        goal: [f32; 2],
        clicked: bool,
    ) -> ([f32; 2], bool) {
        self.time = now;
        let (rise, contact, impulse) = role.response();
        let a = self.springs[0].step(goal[0], now, rise, 0.003);
        let mut b = self.springs[1].step(goal[1], now, contact, 0.003);
        if clicked && self.springs[1].value < 0.16 && impulse > 0. {
            self.springs[1].push(contact * impulse);
            b = true;
        }
        ([self.springs[0].value, self.springs[1].value], a || b)
    }
}

impl Ui<'_> {
    /// Shared sample time for animations implemented by a custom control.
    pub fn frame_time(&self) -> Instant {
        self.motion.now.unwrap()
    }

    /// Discard transitions belonging to a replaced subtree. Call after drawing
    /// shared chrome, just before the first widget of the new page.
    pub fn reset_page_motion(&mut self) {
        self.motion.values.truncate(self.motion.index);
        self.motion.dynamics.reset();
        self.motion.controls.clear();
    }

    pub(crate) fn animate_control(&mut self, target: f32, ms: u64) -> f32 {
        self.animate(
            target,
            if self.motion.mode == MotionMode::Reduced {
                Duration::ZERO
            } else {
                Duration::from_millis(ms)
            },
        )
    }

    /// Enable or disable built-in control transitions for this context.
    pub fn set_control_animations(&mut self, enabled: bool) {
        self.set_motion_mode(if enabled {
            MotionMode::Standard
        } else {
            MotionMode::Reduced
        });
        if !enabled {
            self.motion.controls.clear();
        }
    }

    /// Smooth hover and press amounts for a clickable region. Key by
    /// geometry so changing the number of rows does not shift the animation.
    pub fn control_motion(&mut self, rect: Rect, (hover, press): (bool, bool)) -> (f32, f32) {
        self.react(Role::Custom, rect, hover, press, false)
    }

    pub(crate) fn react(
        &mut self,
        role: Role,
        rect: Rect,
        hover: bool,
        press: bool,
        clicked: bool,
    ) -> (f32, f32) {
        let goal = [u8::from(hover) as f32, u8::from(press) as f32];
        if self.motion.mode == MotionMode::Reduced
            || (self.motion.mode == MotionMode::Standard && role != Role::Custom)
        {
            return (goal[0], goal[1]);
        }
        let now = self.motion.now.unwrap();
        let key = if self.motion.mode == MotionMode::Expressive
            && self.input.hits.last().is_some_and(|(r, _)| *r == rect)
        {
            // The registered widget can change position every frame.
            [i32::MIN, self.input.hits.len() as i32, 0, 0]
        } else {
            [rect.x, rect.y, rect.w, rect.h].map(|x| x.round() as i32)
        };
        let key = (role, key);
        let controls = &mut self.motion.controls;
        if !hover && !press && !clicked && !controls.contains_key(&key) {
            return (0., 0.);
        }
        let v = controls
            .entry(key)
            .or_insert_with(|| ControlMotion::new(now, [0.; 2]));
        if self.motion.mode == MotionMode::Expressive {
            let ([hover, press], moving) = v.sample(role, now, goal, clicked);
            if !moving && goal == [0., 0.] {
                controls.remove(&key);
            }
            if moving {
                self.request_animation_frame();
            }
            return (hover, press);
        }
        let elapsed = now.saturating_duration_since(v.time).as_secs_f32();
        v.time = now;
        for (i, target) in goal.into_iter().enumerate() {
            // Start on the input frame. Extra redraws at the same timestamp must
            // not advance the effect, and a late frame should catch up in one step.
            let dt = if v.goal[i] == target { elapsed } else { 0.001 };
            let step = dt / [0.10, 0.07][i];
            v.value[i] += (target - v.value[i]).clamp(-step, step);
        }
        v.goal = goal;
        let value = v.value;
        if value == [0., 0.] {
            controls.remove(&key);
        }
        if value != goal {
            self.request_animation_frame();
        }
        (value[0], value[1])
    }

    /// Draw a pixel-aligned inner border without consuming layout space.
    /// Call after the content and overlays in a frameless window.
    pub fn window_frame(&mut self, focused: bool) {
        let t = self.theme;
        let edge = if !focused {
            t.border
        } else {
            mix(t.border, t.accent, 0.42)
        };
        let b = self.bounds();
        let scale = self.paint.scale();
        let w = scale.round().max(1.) / scale;
        for side in [
            Rect::new(0., 0., b.w, w),
            Rect::new(0., b.h - w, b.w, w),
            Rect::new(0., w, w, b.h - 2. * w),
            Rect::new(b.w - w, w, w, b.h - 2. * w),
        ] {
            self.paint.rounded(side, 0., edge);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_is_local_to_each_context_and_reduced_motion_stops_redraws() {
        use crate::{Context, Pixmap};
        let mut a = Context::default();
        let mut b = Context::default();
        let mut image = Pixmap::new(120, 60).unwrap();
        let mut sample = |ctx: &mut Context, enabled, hover| {
            let mut value = (0., 0.);
            ctx.render(&mut image, 1.25, |ui| {
                ui.set_control_animations(enabled);
                value = ui.control_motion(ui.bounds(), (hover, false));
                ui.window_frame(true);
            });
            (value, ctx.redraw_after())
        };
        let ((value, _), wake) = sample(&mut a, true, true);
        assert!(value > 0. && value < 1.);
        assert_eq!(wake, Some(FRAME));
        assert_eq!(sample(&mut b, true, false), ((0., 0.), None));
        assert_eq!(sample(&mut a, false, true), ((1., 0.), None));
        assert_eq!(sample(&mut a, true, false), ((0., 0.), None));
    }

    #[test]
    fn hovered_checkbox_samples_the_click_frame_and_animates_both_ways() {
        use crate::{Context, Event, Pixmap};
        let mut ctx = Context::default();
        let start = Instant::now();
        let bounds = Rect::new(0., 0., 160., 70.);
        let mut pixels = Pixmap::new(160, 70).unwrap();
        let mut checked = false;
        let mut sample = |ms, click| {
            if click {
                ctx.event(Event::Down);
                ctx.event(Event::Up);
            }
            let layout = ctx.motion.begin(bounds, start + Duration::from_millis(ms));
            ctx.paint_frame(&mut pixels, 1., layout, None, |ui| {
                assert_eq!(ui.checkbox("Check", &mut checked), click);
            });
            ctx.event(Event::Move(30., 34.));
            (pixels.data().to_vec(), ctx.redraw_after())
        };
        sample(0, false);
        let empty = sample(10, false).0;
        assert_eq!(sample(20, true), (empty.clone(), Some(FRAME)));
        let half = sample(90, false).0;
        let (full, wake) = sample(160, false);
        assert_eq!(wake, None);
        assert!(empty != half && half != full && empty != full);
        assert_eq!(sample(200, true).1, Some(FRAME));
        assert!(sample(270, false).0 == half);
        assert!(sample(340, false) == (empty, None));
    }

    #[test]
    fn segment_starts_on_click_and_reduced_motion_finishes_it() {
        use crate::{Context, Event, Pixmap};
        let mut ctx = Context::default();
        let mut image = Pixmap::new(300, 90).unwrap();
        let mut selected = 0;
        let mut draw = |ctx: &mut Context, enabled| {
            ctx.render(&mut image, 1., |ui| {
                ui.set_control_animations(enabled);
                ui.segmented(&["A", "B", "C"], &mut selected);
            });
            (selected, ctx.redraw_after())
        };
        ctx.motion.display_interval = Some(Duration::from_millis(8));
        assert_eq!(draw(&mut ctx, true), (0, None));
        ctx.event(Event::Move(240., 34.));
        ctx.event(Event::Down);
        ctx.event(Event::Up);
        assert_eq!(draw(&mut ctx, true), (2, Some(Duration::from_millis(8))));
        assert_eq!(draw(&mut ctx, false), (2, None));
        assert_eq!(draw(&mut ctx, true), (2, None));
    }

    #[test]
    fn hover_uses_elapsed_time_and_stays_settled_across_idle() {
        use crate::{Context, Pixmap};
        let mut ctx = Context::default();
        let mut image = Pixmap::new(80, 60).unwrap();
        let start = Instant::now();
        let mut sample = |ms, hover| {
            let layout = ctx.motion.begin(
                Rect::new(0., 0., 80., 60.),
                start + Duration::from_millis(ms),
            );
            let mut value = 0.;
            ctx.paint_frame(&mut image, 1., layout, None, |ui| {
                value = ui.control_motion(ui.bounds(), (hover, false)).0;
            });
            (value, ctx.redraw_after())
        };
        let mid = {
            sample(0, true);
            sample(55, true)
        };
        assert!(mid.0 > 0.4 && mid.0 < 0.6);
        assert_eq!(mid, sample(55, true));
        assert_eq!(sample(200, true), (1., None));
        assert_eq!(sample(5000, true), (1., None));
        assert!(sample(5010, false).0 > 0.9);
        assert_eq!(sample(5200, false), (0., None));
    }

    #[test]
    fn drag_is_exact_zoom_is_bounded_and_both_settle() {
        let mut motion = Motion::default();
        let start = Instant::now();
        let b = Rect::new(0., 0., 900., 640.);
        assert_eq!(motion.begin(b, start), (b, None));
        let drag = Rect { w: 907., ..b };
        assert_eq!(motion.begin(drag, start), (drag, Some(SETTLE)));
        assert_eq!(motion.begin(drag, start + SETTLE), (drag, None));
        let next = Rect { w: 1600., ..b };
        let (first, wait) = motion.begin(next, start + SETTLE);
        assert_eq!(wait, Some(FRAME));
        assert_eq!(first.w, drag.w);
        let (mid, _) = motion.begin(next, start + SETTLE + ZOOM / 2);
        assert!(mid.w > first.w && mid.w < next.w);
        assert_eq!(motion.begin(next, start + SETTLE + ZOOM), (next, None));
    }

    #[test]
    fn animation_reverses_without_a_jump_and_stops() {
        let mut motion = Motion::default();
        let start = Instant::now();
        let mut sample = |t, value| {
            motion.begin(Rect::default(), start + t);
            motion.value(value, SETTLE)
        };
        assert_eq!(sample(Duration::ZERO, 0.), (0., false));
        assert_eq!(sample(Duration::ZERO, 1.), (0., true));
        assert_eq!(sample(SETTLE / 2, 0.), (0.5, true));
        assert_eq!(sample(SETTLE * 2, 0.), (0., false));
    }
}

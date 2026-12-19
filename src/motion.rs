//! A single frame timestamp drives all transitions, including their wake-up time.
use crate::{Rect, Ui, mix};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub(crate) const FRAME: Duration = Duration::from_millis(16);
const SETTLE: Duration = Duration::from_millis(100);
const ZOOM: Duration = Duration::from_millis(180);

struct Tween {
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
    pub bounds: Rect,
    zoom: Option<(Instant, f32, f32)>,
    settle: Option<Instant>,
    controls: HashMap<[i32; 4], Control>,
    reduce_motion: bool,
    values: Vec<Tween>,
    index: usize,
}

impl Motion {
    pub fn interval(&self) -> Duration {
        self.interval.unwrap_or(FRAME)
    }

    pub fn begin(&mut self, bounds: Rect, now: Instant) -> (Rect, Option<Duration>) {
        self.now = Some(now);
        self.controls
            .retain(|_, v| now.saturating_duration_since(v.time) < Duration::from_secs(2));
        self.index = 0;
        let old = std::mem::replace(&mut self.bounds, bounds);
        let dx = old.w - bounds.w;
        let dy = old.h - bounds.h;
        if old.w > 0. && (dx != 0. || dy != 0.) {
            // A drag follows the pointer exactly. A single large jump (maximize,
            // restore or snap) eases the content into place inside the new surface.
            self.zoom = (dx.abs().max(dy.abs()) >= 96.).then_some((now, dx.min(28.), dy.min(28.)));
            self.settle = Some(now + SETTLE);
        }
        if let Some((start, dw, dh)) = self.zoom {
            let elapsed = now.duration_since(start);
            if elapsed < ZOOM {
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
                start: now,
                from: target,
                to: target,
            });
        }
        let tween = &mut self.values[self.index];
        self.index += 1;
        let value = tween.sample(now, duration);
        if tween.to != target {
            *tween = Tween {
                start: now,
                from: value,
                to: target,
            };
        }
        let current = tween.sample(now, duration);
        (current, current != target)
    }

    pub fn end(&mut self) {
        self.values.truncate(self.index);
    }
}

struct Control {
    value: [f32; 2],
    time: Instant,
}

impl Ui<'_> {
    /// Control hover/press transitions are local to this context.
    pub fn set_control_animations(&mut self, enabled: bool) {
        self.motion.reduce_motion = !enabled;
        if !enabled {
            self.motion.controls.clear();
        }
    }

    /// Smooth hover and press amounts for a clickable region. Key by
    /// geometry so changing the number of rows does not shift the animation.
    pub fn control_motion(&mut self, rect: Rect, (hover, press): (bool, bool)) -> (f32, f32) {
        let goal = [u8::from(hover) as f32, u8::from(press) as f32];
        if self.motion.reduce_motion {
            return (goal[0], goal[1]);
        }
        let now = self.motion.now.unwrap();
        let key = [rect.x, rect.y, rect.w, rect.h].map(|x| x.round() as i32);
        let controls = &mut self.motion.controls;
        if !hover && !press && !controls.contains_key(&key) {
            return (0., 0.);
        }
        let v = controls.entry(key).or_insert(Control {
            value: [0., 0.],
            time: now,
        });
        let dt = now
            .saturating_duration_since(v.time)
            .as_secs_f32()
            .clamp(0.001, 0.036);
        v.time = now;
        for (i, target) in goal.into_iter().enumerate() {
            let d = target - v.value[i];
            if d.abs() > 0.015 {
                v.value[i] += d * (1. - (-dt * if i == 0 { 27. } else { 50. }).exp());
            } else {
                v.value[i] = target;
            }
        }
        let value = v.value;
        if value == [0., 0.] {
            controls.remove(&key);
        }
        if value != goal {
            self.request_redraw_after(self.motion.interval());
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

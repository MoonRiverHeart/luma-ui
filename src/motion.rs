//! A single frame timestamp drives all transitions, including their wake-up time.
use crate::Rect;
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
    pub bounds: Rect,
    zoom: Option<(Instant, f32, f32)>,
    settle: Option<Instant>,
    values: Vec<Tween>,
    index: usize,
}

impl Motion {
    pub fn begin(&mut self, bounds: Rect, now: Instant) -> (Rect, Option<Duration>) {
        self.now = Some(now);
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
                    Some(FRAME),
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

#[cfg(test)]
mod tests {
    use super::*;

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

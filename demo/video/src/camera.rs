use crate::{
    Group,
    layout::{MIN, STEP, scale, unproject},
};
use luma_ui::{CanvasInput, MotionMode, Rect, Ui};
use std::time::Instant;

pub fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
pub struct Camera {
    pub center: [f32; 2],
    pub grid_offset: [i64; 2],
    pub zoom: f32,
    target: [f32; 3],
    speed: [f32; 3],
    inertia: [f32; 2],
    time: Option<Instant>,
    grabbed: bool,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            center: [0.; 2],
            grid_offset: [0; 2],
            zoom: 1.,
            target: [0., 0., 1.],
            speed: [0.; 3],
            inertia: [0.; 2],
            time: None,
            grabbed: false,
        }
    }
}
impl Camera {
    #[cfg(test)]
    pub fn project(&self, area: Rect, p: [f32; 2]) -> [f32; 2] {
        let z = scale(area, self.zoom);
        [
            area.cx() + (p[0] - self.center[0]) * z,
            area.cy() + (p[1] - self.center[1]) * z,
        ]
    }
    pub fn focus(&mut self, g: Option<Group>) {
        let [x, y] = g.map_or(self.center, crate::layout::home);
        let z = if g.is_some() { 1. } else { MIN };
        self.target = [x, y, 1. / z];
        // Travel to the nearest equivalent video across the wrap seam.
        for (i, step) in STEP.iter().enumerate() {
            self.target[i] += ((self.center[i] - self.target[i]) / (2. * step)).round() * 2. * step;
        }
        self.inertia = [0.; 2];
    }
    pub fn halt(&mut self) {
        self.sync();
        self.inertia = [0.; 2];
        self.grabbed = false;
    }
    fn sync(&mut self) {
        self.target = [self.center[0], self.center[1], 1. / self.zoom];
        self.speed = [0.; 3];
    }
    pub fn zoom_by(&mut self, area: Rect, p: [f32; 2], amount: f32) {
        // Anchor in world coordinates on both sides of the scale change.
        // The peripheral compression can change on very narrow screens.
        let old = self.target[2];
        let next = (old * (-amount).exp()).clamp(1. / 2.6, 1. / MIN);
        let before = scale(area, 1. / old);
        let after = scale(area, 1. / next);
        let shift = |delta, half| {
            unproject(delta, half, before) / before - unproject(delta, half, after) / after
        };
        self.target[0] += shift(p[0] - area.cx(), area.w * 0.5);
        self.target[1] += shift(p[1] - area.cy(), area.h * 0.5);
        self.target[2] = next;
        self.inertia = [0.; 2];
    }
    pub fn update(&mut self, ui: &mut Ui, area: Rect, input: CanvasInput) -> bool {
        let now = ui.frame_time();
        let dt = self
            .time
            .replace(now)
            .map_or(0., |t| now.saturating_duration_since(t).as_secs_f32());
        let reduced = ui.motion_mode() == MotionMode::Reduced;
        let drag = input.held || input.pan != [0.; 2] || input.cancelled;
        if drag {
            if !self.grabbed {
                self.inertia = [0.; 2];
            }
            self.sync();
            let z = scale(area, self.zoom);
            for i in 0..2 {
                let mut d = input.pan[i] / z;
                if let Some(position) = input
                    .anchor
                    .or(input.hover)
                    .or(input.contact)
                    .or(input.drag_position)
                {
                    let half = if i == 0 { area.w * 0.5 } else { area.h * 0.5 };
                    let end = position[i] - if i == 0 { area.cx() } else { area.cy() };
                    d = (unproject(end, half, z) - unproject(end - input.pan[i], half, z)) / z;
                }
                self.target[i] -= d;
                if input.held && input.pan != [0.; 2] {
                    let speed = (-d / dt.clamp(0.005, 0.05)).clamp(-3600., 3600.);
                    self.inertia[i] += (speed - self.inertia[i]) * 0.52;
                } else if input.held {
                    self.inertia[i] *= (-18. * dt).exp();
                    if self.inertia[i].abs() < 1. {
                        self.inertia[i] = 0.;
                    }
                }
            }
        }
        if input.cancelled || reduced {
            self.inertia = [0.; 2];
        }
        self.grabbed = input.held;
        if input.zoom != 0. {
            self.zoom_by(
                area,
                input.anchor.unwrap_or([area.cx(), area.cy()]),
                input.zoom,
            );
        }
        let mut value = [self.center[0], self.center[1], 1. / self.zoom];
        let mut moving = false;
        if drag || reduced {
            value = self.target;
            self.speed = [0.; 3];
        } else if self.inertia != [0.; 2] {
            let decay = (-7.5 * dt).exp();
            for (i, v) in self.inertia.iter_mut().enumerate() {
                value[i] += *v * (1. - decay) / 7.5;
                *v *= decay;
                if v.abs() < 1.0 {
                    *v = 0.;
                }
            }
            self.target = value;
            moving = true;
        } else {
            let omega = if ui.motion_mode() == MotionMode::Expressive {
                19.
            } else {
                26.
            };
            let step = dt.min(0.033);
            let decay = (-omega * step).exp();
            for (i, x) in value.iter_mut().enumerate() {
                let diff = *x - self.target[i];
                let drift = (self.speed[i] + omega * diff) * step;
                *x = self.target[i] + (diff + drift) * decay;
                self.speed[i] = (self.speed[i] - omega * drift) * decay;
                let epsilon = if i == 2 { 0.00015 } else { 0.08 };
                if (*x - self.target[i]).abs() < epsilon && self.speed[i].abs() < epsilon * omega {
                    *x = self.target[i];
                    self.speed[i] = 0.;
                } else {
                    moving = true;
                }
            }
        }
        for (i, step) in STEP.iter().enumerate() {
            let turns = (value[i] / (step * 2.)).round();
            self.grid_offset[i] += turns as i64 * [10, 8][i];
            let shift = turns * step * 2.;
            self.center[i] = value[i] - shift;
            self.target[i] -= shift;
        }
        self.zoom = 1. / value[2].max(1. / 2.6);
        if moving || (input.held && self.inertia != [0.; 2]) {
            ui.request_animation_frame()
        }
        moving || drag
    }
}

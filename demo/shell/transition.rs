//! One critically damped trajectory per visible window. Geometry, content
//! reveal and the icon use the same clock, even when the user reverses.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Anchor {
    icon: Rect,
    screen: Rect,
}
impl Anchor {
    pub fn new(icon: Rect, screen: Rect) -> Self {
        Self { icon, screen }
    }
    pub fn in_layout(self, l: Layout) -> Rect {
        let d = self.icon.w.min(self.icon.h);
        let x = (self.icon.cx() - self.screen.x) / self.screen.w;
        let y = (self.icon.cy() - self.screen.y) / self.screen.h;
        r(l.b.x + x * l.b.w - d / 2., l.b.y + y * l.b.h - d / 2., d, d)
    }
}

fn remap(old: Rect, from: Rect, to: Rect) -> Rect {
    let scale = (to.w / old.w).min(to.h / old.h).min(1.);
    let (w, h) = (old.w * scale, old.h * scale);
    let x = to.x + (old.cx() - from.x) / from.w * to.w - w * 0.5;
    let y = to.y + (old.cy() - from.y) / from.h * to.h - h * 0.5;
    r(
        x.max(to.x).min(to.right() - w),
        y.max(to.y).min(to.bottom() - h),
        w,
        h,
    )
}

struct PreviousView {
    layout: Rect,
    phone: bool,
    full: bool,
    image: Option<Pixmap>,
    start: Instant,
}
fn fit(a: Rect, layout: Rect) -> Rect {
    let k = (a.w / layout.w).min(a.h / layout.h);
    let (w, h) = (layout.w * k, layout.h * k);
    r(a.cx() - w * 0.5, a.cy() - h * 0.5, w, h)
}

pub(super) struct Flight {
    previous: Option<PreviousView>,
    pose: [f32; 5],
    velocity: [f32; 5],
    time: Instant,
    pub preview: Option<Pixmap>,
    pub badge: Option<Pixmap>,
    pub layout: Rect,
    pub phone: bool,
    pub full: bool,
}
impl Flight {
    fn new(start: Rect, open: bool, layout: Rect, phone: bool, full: bool, now: Instant) -> Self {
        Self {
            previous: None,
            pose: [
                start.x,
                start.y,
                start.w,
                start.h,
                if open { 0. } else { 1. },
            ],
            velocity: [0.; 5],
            time: now,
            preview: None,
            badge: None,
            layout,
            phone,
            full,
        }
    }
    pub fn release(&mut self) {
        self.preview = None;
        self.badge = None;
        self.previous = None;
    }
    pub fn area(&self) -> Rect {
        r(self.pose[0], self.pose[1], self.pose[2], self.pose[3])
    }
    pub fn opacity(&self) -> f32 {
        self.pose[4].clamp(0., 1.)
    }
    fn step(&mut self, to: Rect, min: bool, now: Instant) -> bool {
        let dt = now.saturating_duration_since(self.time).as_secs_f32();
        self.time = now;
        let omega = if min { 27. } else { 23. };
        let decay = (-omega * dt).exp();
        let mut moving = false;
        let goal = [to.x, to.y, to.w, to.h, if min { 0. } else { 1. }];
        for (i, ((p, v), target)) in self
            .pose
            .iter_mut()
            .zip(&mut self.velocity)
            .zip(goal)
            .enumerate()
        {
            if dt > 0. {
                let delta = *p - target;
                let drift = (*v + omega * delta) * dt;
                *p = target + (delta + drift) * decay;
                *v = (*v - omega * drift) * decay;
            }
            let epsilon = if i == 4 { 0.0008 } else { 0.19 };
            moving |= (*p - target).abs() > epsilon || v.abs() > epsilon * omega;
        }
        moving
    }
}

impl Task {
    pub fn changing(&self, l: Layout, paired: bool) -> bool {
        self.transition.is_some()
            || self
                .last_layout
                .is_none_or(|(mode, p, _)| mode != self.mode || p != paired)
            || self.previous.is_some_and(|old| old.phone != l.phone)
    }
    pub fn advance(
        &mut self,
        l: Layout,
        paired: bool,
        area: Rect,
        clock: Instant,
        reduce: bool,
    ) -> bool {
        let previous = self.previous.replace(l);
        let rotated = previous.is_some_and(|old| old.phone != l.phone);
        if reduce {
            self.transition = None;
            self.start = None;
            return false;
        }
        let full = l.phone && !paired;
        let anchor = self
            .origin
            .map_or_else(|| home::destination(l, self.app), |s| s.in_layout(l));
        let to = if !self.min {
            area
        } else if !self.closing && !l.phone {
            home::destination(l, self.app)
        } else {
            anchor
        };
        if self.transition.is_none() && (self.min || rotated || self.changing(l, paired)) {
            let opened = self.last_layout.is_none();
            let from = self
                .last_layout
                .map_or_else(|| self.start.take().unwrap_or(anchor), |v| v.2);
            let layout = if self.min { from } else { area };
            let phone = if self.min {
                previous.unwrap_or(l).phone
            } else {
                l.phone
            };
            let maximized = if self.min {
                phone && !self.last_layout.is_some_and(|v| v.1)
            } else {
                full
            };
            self.transition = Some(Box::new(Flight::new(
                from, opened, layout, phone, maximized, clock,
            )));
        }
        let Some(m) = self.transition.as_mut() else {
            return false;
        };
        if rotated && let Some(old) = previous {
            // Reproject once into the new coordinate system. Both views
            // ride the same moving frame, with no stop at an interim size.
            if !self.min
                && let Some((_, paired, rect)) = self.last_layout
            {
                m.previous = Some(PreviousView {
                    layout: if m.preview.is_some() { m.layout } else { rect },
                    phone: old.phone,
                    full: old.phone && !paired,
                    image: m.preview.take(),
                    start: clock,
                });
            }
            let from = remap(m.area(), old.work, l.work);
            m.pose[..4].copy_from_slice(&[from.x, from.y, from.w, from.h]);
            for (v, s) in
                m.velocity
                    .iter_mut()
                    .zip([l.work.w / old.work.w, l.work.h / old.work.h, 1., 1.])
            {
                *v *= s
            }
        }
        if !self.min
            && (m.layout.w != area.w
                || m.layout.h != area.h
                || m.phone != l.phone
                || m.full != full)
        {
            m.preview = None;
            m.layout = area;
            m.phone = l.phone;
            m.full = full;
        }
        if !m.step(to, self.min, clock) {
            self.transition = None;
            return false;
        }
        self.last_layout = Some((self.mode, paired, m.area()));
        true
    }
}

impl Desktop {
    pub(super) fn revealing_home(&self, l: Layout) -> bool {
        !self.store.data.reduce
            && self
                .tasks
                .iter()
                .rev()
                .find(|t| !t.min)
                .is_some_and(|t| t.changing(l, self.split.is_some_and(|s| s.contains(&t.id))))
    }
}

impl Task {
    #[allow(clippy::too_many_arguments)]
    pub fn draw_transition(
        &mut self,
        ui: &mut Ui,
        now: Date,
        store: &mut Store,
        mobile: bool,
        count: usize,
        cmd: &mut Action,
        layer_pixels: f32,
    ) {
        let mut flight = self.transition.take().unwrap();
        let a = flight.area();
        let openness = flight.opacity();
        let radius =
            (26. * openness + a.w.min(a.h) * 0.25 * (1. - openness)).min(a.w.min(a.h) * 0.46);
        let face = if store.data.dark { 0x182139 } else { 0xf5f8ff };
        let ink = mix(self.app.color(), face, (openness * 2.8).min(1.));
        if !store.data.solid {
            if !flight.phone && !self.last_layout.unwrap().1 {
                shadow(&mut ui.paint, a, radius)
            }
            ui.paint.liquid_frame(a, radius, ink);
        } else {
            ui.paint.tint(a, radius, ink, 255)
        }
        let layout = flight.layout;
        let frame = fit(a, layout);
        let k = frame.w / layout.w;
        let budget = ui.paint.scale();
        let pixels = if flight.previous.is_some() {
            layer_pixels * 0.5
        } else {
            layer_pixels
        };
        let mut render = |ui: &mut Ui, size: Rect, phone: bool, full: bool| {
            let scale = budget.min((pixels / (size.w * size.h)).sqrt());
            let width = (size.w * scale).round().max(1.) as u32;
            let height = (size.h * scale).round().max(1.) as u32;
            let mut image = Pixmap::new(width, height)?;
            ui.preview_layer(&mut image, scale, |child| {
                self.draw_content(
                    child,
                    r(0., 0., size.w, size.h),
                    true,
                    phone,
                    full,
                    now,
                    store,
                    &mut Action::None,
                    mobile,
                    count,
                )
            });
            Some(image)
        };
        let mut alpha = ((openness - 0.08) / 0.52).clamp(0., 1.);
        if let Some(old) = &mut flight.previous {
            let t = ui
                .frame_time()
                .saturating_duration_since(old.start)
                .as_secs_f32()
                * 23.;
            let phase = 1. - (1. + t) * (-t).exp();
            let mix = ((phase - 0.09) / 0.59).clamp(0., 1.);
            if mix < 1. {
                if old.image.is_none() {
                    old.image = render(ui, old.layout, old.phone, old.full)
                }
                if let Some(image) = &old.image {
                    ui.paint
                        .animated_layer(fit(a, old.layout), image, alpha * (1. - mix));
                }
                alpha *= mix;
            } else {
                flight.previous = None;
            }
        }
        // Cache one layout at the final width. Wrapping, caret geometry and
        // text alignment are invariant as the layer moves toward its goal.
        if flight.preview.is_none() && alpha > 0. {
            flight.preview = render(ui, layout, flight.phone, flight.full);
        }
        if let Some(image) = &flight.preview {
            ui.paint.animated_layer(frame, image, alpha);
        }
        if openness < 0.42 {
            let badge = flight.badge.get_or_insert_with(|| {
                let mut image = Pixmap::new(128, 128).unwrap();
                ui.paint.layer(&mut image, 2., |p| {
                    icon(p, self.app, r(0., 0., 64., 64.), now)
                });
                image
            });
            let side = a.w.min(a.h);
            ui.paint.animated_layer(
                r(a.cx() - side / 2., a.cy() - side / 2., side, side),
                badge,
                1. - openness / 0.42,
            );
        }
        ui.paint.outline(a, radius, 1.25, WHITE, 210);
        ui.paint.outline(a.inset(-1.), radius + 1., 1., INK, 65);
        // Hit the moving surface, never the full-size hidden content below.
        if !self.min {
            ui.clickable_at(a, |_, _, _| {});
            let pitch = (layout.w * 0.083).clamp(21., 29.);
            for j in 0..if flight.full { 2 } else { 3 } {
                let q = r(
                    frame.x + (10. + pitch * j as f32) * k,
                    frame.y + 6. * k,
                    pitch * k,
                    38. * k,
                );
                if ui.clickable_at(q, |_, _, _| {}) {
                    *cmd = match j {
                        0 => Action::Close(self.id),
                        1 => Action::Min(self.id),
                        _ => Action::Expand(self.id),
                    };
                }
            }
        }
        self.transition = Some(flight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn icon_to_window_has_one_monotonic_target_and_reverses_in_flight() {
        let begin = Instant::now();
        let origin = r(111., 677., 48., 48.);
        let end = r(249., 112., 500., 420.);
        let mut motion = Flight::new(origin, true, end, false, false, begin);
        let mut previous = origin;
        for frame in 1..=14 {
            assert!(motion.step(end, false, begin + Duration::from_micros(8333 * frame)));
            let a = motion.area();
            assert!(a.w > previous.w && a.h > previous.h && a.x > previous.x && a.y < previous.y);
            let x = (a.cx() - origin.cx()) / (end.cx() - origin.cx());
            assert!(((a.h - origin.h) / (end.h - origin.h) - x).abs() < 0.00001);
            previous = a;
        }
        let at = motion.time;
        let speed = motion.velocity;
        assert!(motion.step(origin, true, at));
        for (before, after) in speed.iter().zip(motion.velocity) {
            assert!((before - after).abs() < 0.001)
        }
        assert_eq!(motion.area(), previous);
        assert!(motion.step(origin, true, at + Duration::from_millis(1)));
        assert!(motion.area().w > previous.w);
        assert!(!motion.step(origin, true, at + Duration::from_secs(1)));
        assert!((motion.area().x - origin.x).abs() < 0.01)
    }

    #[test]
    fn orientation_transition_starts_in_new_viewport_and_preserves_return_bounds() {
        let mut shell = Desktop::new(None);
        shell.open(App::Notes);
        let mut ctx = luma_ui::MobileSurface::new(luma_ui::Context::default());
        shell.store.data.reduce = true;
        ctx.render(960, 490, 1., |ui| shell.show(ui, true)).unwrap();
        let initial = shell.front_bounds().unwrap();
        shell.store.data.reduce = false;
        let layout = Layout::new(r(0., 0., 490., 960.), true);
        ctx.render(490, 960, 1., |ui| shell.show(ui, true)).unwrap();
        let early = shell.front_bounds().unwrap();
        assert!(early.h < layout.work.h && early.y >= layout.work.y);
        let motion = shell.tasks[0].transition.as_mut().unwrap();
        assert!(motion.previous.is_some());
        motion.time -= Duration::from_secs(1);
        ctx.render(490, 960, 1., |ui| shell.show(ui, true)).unwrap();
        assert_eq!(shell.front_bounds(), Some(layout.work));
        ctx.render(960, 490, 1., |ui| shell.show(ui, true)).unwrap();
        assert_ne!(shell.front_bounds(), Some(initial));
        shell.tasks[0].transition.as_mut().unwrap().time -= Duration::from_secs(1);
        ctx.render(960, 490, 1., |ui| shell.show(ui, true)).unwrap();
        assert_eq!(shell.front_bounds(), Some(initial));
        assert!(shell.tasks[0].transition.is_none());
    }

    #[test]
    fn notes_share_one_text_layer_and_close_only_after_return() {
        let mut shell = Desktop::new(None);
        let mut ctx = luma_ui::Context::default();
        let mut screen = Pixmap::new(800, 600).unwrap();
        let mut frame = |s: &mut Desktop| {
            ctx.render(&mut screen, 1., |ui| s.show(ui, false));
        };
        frame(&mut shell);
        let icon = r(80., 138., 32., 32.);
        shell.store.origin = Some(icon);
        shell.act(Action::Open(App::Notes, 1));
        frame(&mut shell);
        assert_eq!(shell.front_bounds(), Some(icon));
        let m = shell.tasks[0].transition.as_mut().unwrap();
        m.time = Instant::now() - Duration::from_millis(68);
        frame(&mut shell);
        let m = shell.tasks[0].transition.as_mut().unwrap();
        let image = m.preview.as_ref().unwrap();
        assert_eq!((image.width(), image.height()), (500, 420));
        let pixels = image.data().as_ptr();
        m.time = Instant::now() - Duration::from_millis(20);
        frame(&mut shell);
        assert_eq!(
            shell.tasks[0]
                .transition
                .as_ref()
                .unwrap()
                .preview
                .as_ref()
                .unwrap()
                .data()
                .as_ptr(),
            pixels
        );
        shell.act(Action::Min(1));
        frame(&mut shell);
        assert!(shell.tasks[0].min && shell.tasks[0].transition.is_some());
        shell.act(Action::Raise(1));
        assert!(!shell.tasks[0].min);
        shell.tasks[0].transition.as_mut().unwrap().time -= Duration::from_secs(1);
        frame(&mut shell);
        assert!(shell.tasks[0].transition.is_none());
        shell.act(Action::Close(1));
        assert_eq!(shell.tasks.len(), 1);
        frame(&mut shell);
        shell.tasks[0].transition.as_mut().unwrap().time -= Duration::from_secs(1);
        frame(&mut shell);
        assert!(shell.tasks.is_empty());
    }
}

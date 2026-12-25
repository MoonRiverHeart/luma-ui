//! Fixed design coordinates and time-domain primitives. Only actively
//! moving controls ask the host for another frame.
use super::*;
use tiny_skia::PathBuilder;
pub(super) type Point = [f32; 2];

pub(super) fn unit(x: f32) -> f32 {
    x.clamp(0., 1.)
}
pub(super) fn ease(x: f32) -> f32 {
    let x = unit(x);
    x * x * (3. - 2. * x)
}
pub(super) fn polar(x: f32, y: f32, r: f32, a: f32) -> Point {
    [x + r * a.cos(), y + r * a.sin()]
}
pub(super) fn reduced(ui: &Ui) -> bool {
    ui.motion_mode() == MotionMode::Reduced
}

#[derive(Default, Clone, Copy)]
pub(super) struct Pulse(Option<Instant>);
impl Pulse {
    pub fn fire(&mut self, ui: &mut Ui) {
        self.0 = Some(ui.frame_time());
        ui.request_redraw();
    }
    pub fn elapsed(self, ui: &Ui) -> f32 {
        self.0.map_or(f32::INFINITY, |s| {
            ui.frame_time().saturating_duration_since(s).as_secs_f32()
        })
    }
    pub fn progress(self, ui: &mut Ui, seconds: f32) -> f32 {
        let t = unit(self.elapsed(ui) / seconds);
        if reduced(ui) {
            return 1.;
        }
        if t < 1. {
            ui.request_animation_frame();
        }
        t
    }
    pub fn visible(self, ui: &mut Ui, seconds: f32) -> bool {
        let left = seconds - self.elapsed(ui);
        if left > 0. {
            ui.request_redraw_after(Duration::from_secs_f32(left));
        }
        left > 0.
    }
}

/// Analytic damped oscillator. On interruption the incoming velocity is
/// retained. No fixed integration steps or dependence on display refresh.
#[derive(Clone, Copy, Default)]
pub(super) struct Spring {
    x: f32,
    v: f32,
    goal: f32,
    last: Option<Instant>,
}
impl Spring {
    pub fn x(self) -> f32 {
        self.x
    }
    pub fn place(&mut self, ui: &Ui, x: f32) -> f32 {
        *self = Self {
            x,
            v: 0.,
            goal: x,
            last: Some(ui.frame_time()),
        };
        x
    }
    pub fn follow(&mut self, ui: &mut Ui, to: f32, speed: f32, damping: f32) -> f32 {
        let now = ui.frame_time();
        let Some(last) = self.last.replace(now) else {
            return self.place(ui, to);
        };
        if reduced(ui) {
            return self.place(ui, to);
        }
        if self.x == to && self.v == 0. && self.goal == to {
            return to;
        }
        let dt = now.saturating_duration_since(last).as_secs_f32().min(2.);
        let damp = if ui.motion_mode() == MotionMode::Expressive {
            damping
        } else {
            (damping + 0.1).min(0.99)
        };
        let decay = speed * damp;
        let w = speed * (1. - damp * damp).sqrt();
        let (sin, cos) = (w * dt).sin_cos();
        let z = self.x - self.goal;
        let f = (-decay * dt).exp();
        self.x = self.goal + f * (z * cos + (self.v + decay * z) * sin / w);
        self.v = f * (self.v * cos - (self.v * decay + speed * speed * z) * sin / w);
        self.goal = to;
        if (self.x - to).abs() < 0.001 && self.v.abs() < 0.012 {
            return self.place(ui, to);
        }
        ui.request_animation_frame();
        self.x
    }
}
#[derive(Clone, Copy)]
pub(super) struct Stage {
    left: f32,
    top: f32,
    pub(super) k: f32,
}
impl Stage {
    pub fn new(r: Rect) -> Self {
        let k = (r.w / 240.).min(r.h / 124.).max(0.0001);
        Self {
            left: r.cx() - 120. * k,
            top: r.cy() - 62. * k,
            k,
        }
    }
    pub fn rect(self, [x, y, w, h]: [f32; 4]) -> Rect {
        Rect::new(
            self.left + x * self.k,
            self.top + y * self.k,
            w * self.k,
            h * self.k,
        )
    }
    pub fn local(self, p: Point) -> Point {
        [(p[0] - self.left) / self.k, (p[1] - self.top) / self.k]
    }
    pub fn button(self, ui: &mut Ui, r: [f32; 4]) -> crate::input::Response {
        let area = self.rect(r);
        let hit = ui.input.register(area, crate::input::Kind::Button);
        if hit.ring {
            ui.paint
                .framed(area.inset(-3.), 8., ui.theme.accent, ui.theme.surface);
        }
        hit
    }
    pub fn pad(self, ui: &mut Ui, r: [f32; 4]) -> Pad {
        let input = ui.canvas_input(self.rect(r));
        let (start, current) = ui.input.canvas.drag();
        let start = self.local(start);
        let point = input
            .drag_position
            .or(if input.held { current } else { None })
            .or(input.contact)
            .or(input.tapped)
            .map(|p| self.local(p));
        Pad {
            point: point.filter(|_| !input.cancelled),
            hover: input.hover.map(|p| self.local(p)),
            origin: start,
            held: input.held,
            released: input.released,
            zoom: input.zoom,
        }
    }
    pub fn draw<'a, 'b>(self, ui: &'a mut Ui<'b>) -> Art<'a, 'b> {
        Art {
            p: &mut ui.paint,
            s: self,
        }
    }
}
pub(super) struct Pad {
    pub point: Option<Point>,
    pub hover: Option<Point>,
    pub origin: Point,
    pub held: bool,
    pub released: bool,
    pub zoom: f32,
}
impl Pad {
    pub fn drag(&self) -> Option<Point> {
        self.point
            .map(|[x, y]| [x - self.origin[0], y - self.origin[1]])
    }
}

pub(super) struct Art<'a, 'b> {
    p: &'a mut Painter<'b>,
    s: Stage,
}
impl Art<'_, '_> {
    pub fn rect(&mut self, r: [f32; 4], radius: f32, c: Color) {
        self.p.rounded(self.s.rect(r), radius * self.s.k, c);
    }
    pub fn disc(&mut self, x: f32, y: f32, r: f32, c: Color) {
        if r > 0. {
            self.p.circle(
                self.s.left + x * self.s.k,
                self.s.top + y * self.s.k,
                r * self.s.k,
                c,
            );
        }
    }
    pub fn ring(&mut self, x: f32, y: f32, r: f32, width: f32, c: Color) {
        if r <= 0. {
            return;
        }
        let b = self.s.rect([x - r, y - r, 2. * r, 2. * r]);
        self.p
            .disc_outline(b, b.inset(-1.), c, width * self.s.k, 1.);
    }
    fn path(&self, points: &[Point], closed: bool) -> Option<tiny_skia::Path> {
        let ([x, y], rest) = points.split_first()?;
        let mut path = PathBuilder::with_capacity(points.len() + 1, points.len());
        path.move_to(self.s.left + x * self.s.k, self.s.top + y * self.s.k);
        for [x, y] in rest {
            path.line_to(self.s.left + x * self.s.k, self.s.top + y * self.s.k);
        }
        if closed {
            path.close();
        }
        path.finish()
    }
    pub fn line(&mut self, points: &[Point], w: f32, c: Color) {
        if let Some(p) = self.path(points, false) {
            self.p.stroke(&p, w * self.s.k, c);
        }
    }
    pub fn poly(&mut self, points: &[Point], c: Color) {
        if let Some(p) = self.path(points, true) {
            self.p.path(&p, c);
        }
    }
    pub fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, angle: f32, c: Color) {
        let r = self.s.rect([x - rx, y - ry, 2. * rx, 2. * ry]);
        let Some(path) =
            tiny_skia::Rect::from_xywh(r.x, r.y, r.w, r.h).and_then(PathBuilder::from_oval)
        else {
            return;
        };
        if angle == 0. {
            self.p.path(&path, c);
        } else if let Some(path) = path.transform(tiny_skia::Transform::from_rotate_at(
            angle.to_degrees(),
            r.cx(),
            r.cy(),
        )) {
            self.p.path(&path, c);
        }
    }
    pub fn arc(&mut self, [x, y]: Point, r: f32, from: f32, len: f32, w: f32, c: Color) {
        if len.abs() < 0.001 {
            return;
        }
        let n = ((r * len.abs() / 3.).ceil() as usize).clamp(2, 88);
        let mut points = [[0.; 2]; 89];
        for (i, p) in points[..=n].iter_mut().enumerate() {
            *p = polar(x, y, r, from + len * i as f32 / n as f32);
        }
        self.line(&points[..=n], w, c);
    }
    pub fn text(&mut self, x: f32, y: f32, text: &str, size: f32, c: Color) {
        self.label([x - 110., y - size, 220., 2. * size], text, size, c);
    }
    pub fn label(&mut self, r: [f32; 4], text: &str, size: f32, c: Color) {
        self.p.text(
            self.s.rect(r),
            text,
            Text::new(size * self.s.k, c).bold().center(),
        );
    }
    pub fn clipped(&mut self, rect: [f32; 4], clip: [f32; 4], text: &str, size: f32, c: Color) {
        self.p.text_clipped(
            self.s.rect(rect),
            self.s.rect(clip),
            text,
            Text::new(size * self.s.k, c).bold().center(),
        );
    }
    pub fn check(&mut self, x: f32, y: f32, k: f32, t: f32, c: Color) {
        let a = unit(t * 3.);
        let b = unit((t - 1. / 3.) * 1.5);
        self.line(
            &[
                [x - 8. * k, y],
                [x + (-8. + 5. * a) * k, y + 5. * a * k],
                [x + (-8. + 5. * a + 11. * b) * k, y + (5. * a - 11. * b) * k],
            ],
            2.6 * k,
            c,
        );
    }
}

use super::*;

#[derive(Default)]
pub struct MagnetGrid {
    x: Spring,
    y: Spring,
    force: Spring,
}
impl MagnetGrid {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) {
        let s = Stage::new(r);
        let t = ui.theme;
        let pad = s.pad(ui, [4., 0., 232., 124.]);
        let at = pad.point.or(pad.hover);
        let [tx, ty] = at.unwrap_or([120., 62.]);
        let x = self.x.follow(ui, tx, 38., 0.79);
        let y = self.y.follow(ui, ty, 38., 0.79);
        let power = self
            .force
            .follow(ui, if at.is_some() { 1. } else { 0. }, 22., 0.53);
        let mut a = s.draw(ui);
        for i in 0..40 {
            let (u, v) = (
                120. + ((i % 8) as f32 - 3.5) * 26.,
                62. + ((i / 8) as f32 - 2.) * 24.,
            );
            let (dx, dy) = (x - u, y - v);
            let f = power * unit(1. - (dx * dx + dy * dy) / 6400.).powi(2);
            a.disc(
                u + dx * f * 0.42,
                v + dy * f * 0.42,
                3.6 + 3.9 * f,
                mix(t.muted, t.accent, f),
            );
        }
    }
}

#[derive(Default)]
pub struct JellyCube {
    x: Spring,
    y: Spring,
}
impl JellyCube {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) {
        let s = Stage::new(r);
        let t = ui.theme;
        let pad = s.pad(ui, [0., 0., 240., 124.]);
        let [dx, dy] = pad.drag().unwrap_or_default();
        let axis = |v: f32, limit: f32, spring: &mut Spring, ui: &mut Ui| {
            if pad.held || pad.released {
                spring.place(ui, limit * (v / limit).tanh());
            }
            if pad.held {
                spring.x()
            } else {
                spring.follow(ui, 0., 15., 0.32)
            }
        };
        let x = axis(dx, 66., &mut self.x, ui);
        let y = axis(dy, 26., &mut self.y, ui);
        let k = unit(x.hypot(y) / 66.);
        let mut a = s.draw(ui);
        a.oval(120. + x * 0.72, 105., 27. + k * 9., 4. - k, 0., t.soft);
        let shear = x * 0.16;
        let shape = |cx, cy, rx: f32, ry: f32| -> [Point; 48] {
            std::array::from_fn(|i| {
                let (sin, cos) = (TAU * i as f32 / 48.).sin_cos();
                let v = sin.abs().sqrt() * sin.signum();
                [
                    cx + rx * cos.abs().sqrt() * cos.signum() + shear * v,
                    cy + ry * v,
                ]
            })
        };
        let (cx, cy) = (120. + x, 59. + y);
        a.poly(&shape(cx, cy, 31. + k * 6., 31. - k * 4.), t.text);
        for j in [-1., 1.] {
            a.oval(
                cx + 9. * j + x * 0.07,
                cy - 2. + y * 0.1,
                2.6,
                4.8 - k * 2.,
                0.,
                t.surface,
            );
        }
        a.arc([cx, cy + 2.], 7., 0.24 * PI, 0.52 * PI, 1.8, t.surface);
    }
}

#[derive(Default)]
pub struct MergeDrops {
    x: Spring,
    y: Spring,
    pub merged: bool,
}
impl MergeDrops {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let pad = s.pad(ui, [0., 0., 240., 124.]);
        let [dx, dy] = pad.drag().unwrap_or_default();
        if pad.held || pad.released {
            self.x.place(ui, (179. + dx).clamp(20., 220.));
            self.y.place(ui, (62. + dy).clamp(20., 104.));
        }
        let x = if pad.held {
            self.x.x()
        } else {
            self.x.follow(ui, 179., 15., 0.54)
        };
        let y = if pad.held {
            self.y.x()
        } else {
            self.y.follow(ui, 62., 15., 0.54)
        };
        let (cx, cy) = (93., 62.);
        let d = (x - cx).hypot(y - cy);
        let q = ease((85. - d) / 36.);
        let old = self.merged;
        self.merged = d <= 52.;
        let mut a = s.draw(ui);
        let ink = t.text;
        a.disc(cx, cy, 34. + 4. * q, ink);
        a.disc(x, y, 19., ink);
        if d > 0. && q > 0. {
            let (u, v) = ((x - cx) / d, (y - cy) / d);
            // A pinched neck joins the two moving circular boundaries.
            let mut bridge = [[0.; 2]; 34];
            for i in 0..17 {
                let p = i as f32 / 16.;
                let width = (26. - 10. * p) * q * (1. - 0.71 * (PI * p).sin());
                let along = (18. * (1. - p) + (d - 7.) * p).max(0.);
                bridge[i] = [cx + u * along - width * v, cy + v * along + width * u];
                bridge[33 - i] = [cx + u * along + width * v, cy + v * along - width * u];
            }
            a.poly(&bridge, ink);
        }
        a.arc([cx, cy], 24., 3.55, 0.69, 3.5, mix(t.surface, ink, 0.46));
        self.merged != old
    }
}

#[derive(Default)]
pub struct RipplePad {
    at: Point,
    down: Option<Instant>,
    wave: Pulse,
    amount: f32,
}
impl RipplePad {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let pad = s.pad(ui, [3., 4., 234., 116.]);
        if pad.held {
            self.down.get_or_insert(ui.frame_time());
        }
        if pad.held || pad.released {
            if let Some([x, y]) = pad.point {
                self.at = [x.clamp(18., 222.), y.clamp(19., 105.)];
            }
            self.amount = self.down.map_or(0., |d| {
                unit(ui.frame_time().duration_since(d).as_secs_f32() / 0.8)
            });
        }
        if pad.held && self.amount < 1. {
            ui.request_animation_frame();
        }
        if pad.released {
            self.wave.fire(ui);
        }
        if !pad.held {
            self.down = None;
        }
        let q = self.wave.progress(ui, 1.15);
        let mut a = s.draw(ui);
        let bg = mix(t.soft, 0x6195ad, 0.08);
        a.rect([3., 4., 234., 116.], 23., bg);
        let [x, y] = self.at;
        let extent = (x - 3.).min(237. - x).min(y - 4.).min(120. - y);
        if pad.held {
            a.disc(x, y, extent.min(6. + 10. * self.amount), t.text);
        } else if q < 1. {
            for j in 0..3 {
                let p = unit(q * 1.46 - j as f32 * 0.23);
                a.ring(
                    x,
                    y,
                    5. + (32. + 15. * self.amount).min(extent - 5.) * p.sqrt(),
                    2.6 - 1.5 * p,
                    mix(t.text, bg, p),
                );
            }
        } else {
            a.disc(120., 62., 5., t.text);
            for i in [16., 30.] {
                a.ring(120., 62., i, 1.5, mix(bg, t.text, 0.25));
            }
        }
        pad.released
    }
}

#[derive(Default)]
pub struct BloomToggle {
    pub on: bool,
    petals: [Spring; 6],
    sequence: Pulse,
}
impl BloomToggle {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let h = s.button(ui, [60., 2., 120., 120.]);
        if h.clicked {
            self.on = !self.on;
            self.sequence.fire(ui);
        }
        let _ = self.sequence.progress(ui, 0.26);
        let spread: [f32; 6] = std::array::from_fn(|i| {
            let delay = if self.on { i } else { 5 - i } as f32 * 0.047;
            let target = if !reduced(ui) && self.sequence.elapsed(ui) < delay {
                self.petals[i].x()
            } else {
                u8::from(self.on) as f32
            };
            self.petals[i].follow(ui, target, 20., 0.61)
        });
        let mut a = s.draw(ui);
        for (i, k) in spread.into_iter().enumerate() {
            let angle = i as f32 * TAU / 6. + 0.52 * k;
            let [x, y] = polar(120., 62., 16. + 15. * k, angle);
            a.oval(
                x,
                y,
                13. + 10. * k,
                9. + 3. * k,
                angle + 0.6 * (1. - k),
                mix(t.muted, t.accent, k),
            );
        }
        a.disc(120., 62., 14., t.surface);
        a.disc(
            120.,
            62.,
            if h.pressed { 9. } else { 11. },
            mix(t.text, 0xf8b94b, spread[3]),
        );
        h.clicked
    }
}

use super::*;

#[derive(Default)]
pub struct HueOrbit {
    pub selected: usize,
    emphasis: [Spring; 12],
}
impl HueOrbit {
    pub fn color(&self) -> Color {
        hue(self.selected % 12)
    }
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let pad = s.pad(ui, [60., 2., 120., 120.]);
        let old = self.selected;
        if let Some([x, y]) = pad.point {
            let (dx, dy) = (x - 120., y - 62.);
            if dx.hypot(dy) > 15. {
                self.selected =
                    ((dx.atan2(-dy) / TAU * 12.).round() as i32).rem_euclid(12) as usize;
            }
        }
        self.selected %= 12;
        let ks: [f32; 12] = std::array::from_fn(|i| {
            self.emphasis[i].follow(ui, u8::from(i == self.selected) as f32, 28., 0.58)
        });
        let mut a = s.draw(ui);
        for (i, k) in ks.into_iter().enumerate() {
            let [x, y] = polar(120., 62., 47., i as f32 * TAU / 12. - FRAC_PI_2);
            a.ring(x, y, 8. + 5. * k, 1.6, mix(t.surface, hue(i), k));
            a.disc(x, y, 7.8 + 2.1 * k, hue(i));
        }
        a.disc(120., 62., 26., self.color());
        a.disc(113., 54., 4., mix(self.color(), 0xffffff, 0.44));
        old != self.selected
    }
}
fn hue(i: usize) -> Color {
    crate::color_picker::Rgba::from_hsva([i as f32 * 30., 0.72, 0.91, 1.]).rgb()
}

#[derive(Default)]
pub struct PullCordLamp {
    pub on: bool,
    cord: Spring,
    glow: Spring,
}
impl PullCordLamp {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let pad = s.pad(ui, [110., 21., 64., 102.]);
        let dy = pad.drag().unwrap_or_default()[1].clamp(0., 40.);
        let pulled = pad.released && dy >= 23.;
        if pulled {
            self.on = !self.on;
        }
        if pad.held || pad.released {
            self.cord.place(ui, dy);
        }
        let end = 77.
            + if pad.held {
                dy
            } else {
                self.cord.follow(ui, 0., 23., 0.36)
            };
        let light = self.glow.follow(ui, u8::from(self.on) as f32, 16., 0.8);
        let mut a = s.draw(ui);
        for i in 0..22 {
            let p = i as f32 / 22.;
            let w = 41. + 32. * p;
            a.rect(
                [120. - w, 54. + p * 67., 2. * w, 3.4],
                1.,
                mix(t.surface, 0xffc34e, 0.53 * (1. - p) * light),
            );
        }
        a.line(&[[120., 4.], [120., 27.]], 3., t.text);
        a.line(&[[144., 40.], [144., end]], 1.8, t.muted);
        a.disc(144., end, 5., if dy >= 23. { t.accent } else { t.text });
        a.disc(120., 53., 13., mix(t.border, 0xffbc35, light));
        a.poly(&[[77., 55.], [94., 20.], [146., 20.], [163., 55.]], t.text);
        a.rect([77., 51., 86., 6.], 3., t.text);
        pulled
    }
}

#[derive(Default)]
pub struct FlipCoin {
    pub sun: bool,
    flip: Pulse,
    previous: bool,
}
impl FlipCoin {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let h = s.button(ui, [64., 8., 112., 112.]);
        let launch = h.clicked && self.flip.elapsed(ui) > 0.8;
        if launch {
            self.previous = self.sun;
            self.sun = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .subsec_nanos()
                .count_ones()
                % 2
                == 1;
            self.flip.fire(ui);
        }
        let p = self.flip.progress(ui, 0.8);
        let height = 4. * p * (1. - p);
        let y = 71. - 32. * height;
        let cos = (ease(p) * PI * if self.sun == self.previous { 4. } else { 5. }).cos();
        let k = cos.abs().max(0.055);
        let sun = if p >= 1. {
            self.sun
        } else {
            self.previous == (cos >= 0.)
        };
        let mut a = s.draw(ui);
        a.oval(
            120.,
            114.,
            32. - height * 15.,
            3.5,
            0.,
            mix(t.border, t.surface, height * 0.7),
        );
        let (face, ink) = if sun {
            (0xffcb54, 0x95501e)
        } else {
            (0x6071b3, 0xe9eaff)
        };
        a.oval(
            120.,
            y + 4.,
            38.,
            38. * k,
            0.,
            if sun { 0xc58623 } else { 0x394478 },
        );
        a.oval(120., y, 38., 38. * k, 0., face);
        if k > 0.2 {
            if sun {
                a.oval(120., y, 10., 10. * k, 0., ink);
                for i in 0..8 {
                    let (v, u) = (i as f32 * TAU / 8.).sin_cos();
                    a.line(
                        &[
                            [120. + u * 16., y + v * 16. * k],
                            [120. + u * 22., y + v * 22. * k],
                        ],
                        3. * k,
                        ink,
                    );
                }
            } else {
                a.oval(120., y, 20., 20. * k, 0., ink);
                a.oval(128., y - 6. * k, 17., 17. * k, 0., face);
                a.disc(133., y - 10. * k, 3. * k, ink);
            }
        }
        launch
    }
}

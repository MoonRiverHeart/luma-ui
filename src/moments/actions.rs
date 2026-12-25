use super::*;

/// Places the text on the same host clipboard queue as a text editor.
#[derive(Default)]
pub struct CopyButton {
    feedback: Pulse,
    roll: Spring,
}
impl CopyButton {
    pub fn show(&mut self, ui: &mut Ui, r: Rect, text: &str) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let hit = s.button(ui, [45., 36., 150., 52.]);
        if hit.clicked {
            ui.input.copied_text = Some(text.into());
            self.feedback.fire(ui);
        }
        let ok = self.feedback.visible(ui, 1.5);
        let k = self.roll.follow(ui, u8::from(ok) as f32, 26., 0.81);
        let mut a = s.draw(ui);
        let bg = mix(t.text, 0x267464, k);
        let ink = mix(t.surface, 0xffffff, k);
        a.rect([45., 36., 150., 52.], 26., bg);
        let c = mix(ink, bg, k);
        for i in [0., 5.] {
            a.rect([77. + i, 52. + i, 14., 15.], 3.5, c);
            a.rect([79. + i, 54. + i, 10., 11.], 2., bg);
        }
        if k > 0. {
            a.check(87., 62., 1., k, ink);
        }
        for (i, text) in ["复制", "已复制"].iter().enumerate() {
            a.clipped(
                [100., 47. + (i as f32 - k) * 30., 70., 30.],
                [100., 47., 70., 30.],
                text,
                15.,
                ink,
            );
        }
        hit.clicked
    }
}

#[derive(Default)]
pub struct LikeBurst {
    pub liked: bool,
    pub count: u32,
    burst: Pulse,
    roll: Spring,
}
impl LikeBurst {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let t = ui.theme;
        let s = Stage::new(r);
        let hit = s.button(ui, [48., 33., 144., 58.]);
        if hit.clicked {
            self.liked = !self.liked;
            self.count = if self.liked {
                self.count.saturating_add(1)
            } else {
                self.count.saturating_sub(1)
            };
            self.burst.fire(ui);
        }
        let q = self.burst.progress(ui, 0.64);
        let v = self.roll.follow(ui, self.count as f32, 24., 0.79);
        let mut a = s.draw(ui);
        a.rect([48., 33., 144., 58.], 29., t.soft);
        let red = 0xe44760;
        let ink = if self.liked { red } else { t.muted };
        let k = if hit.pressed {
            0.82
        } else {
            1. - (q * PI * 5.).sin() * (1. - q).powi(2) * 0.35
        };
        if q < 1. && self.liked {
            a.ring(
                91.,
                62.,
                14. + 28. * ease(q * 2.),
                2.,
                mix(red, t.soft, unit(q * 2.)),
            );
            for i in 0..9 {
                let [x, y] = polar(91., 62., 17. + 36. * q.sqrt(), i as f32 * TAU / 9.);
                a.disc(
                    x,
                    y,
                    3.4 * (1. - q),
                    if i % 2 == 0 { red } else { 0xf4ad43 },
                );
            }
        }
        let heart: [Point; 54] = std::array::from_fn(|i| {
            let u = TAU * i as f32 / 54.;
            [
                91. + 15. * k * u.sin().powi(3),
                60. - k
                    * (12. * u.cos() - 5. * (2. * u).cos() - 2. * (3. * u).cos() - (4. * u).cos()),
            ]
        });
        a.poly(&heart, ink);
        let label = if self.count > 9999 {
            format!("{:.1}k", self.count as f32 / 1000.)
        } else {
            String::new()
        };
        if label.is_empty() {
            super::basic::roll(&mut a, 143., 62., v, 20., t.text, 9999);
        } else {
            a.label([110., 44., 76., 36.], &label, 16., t.text);
        }
        hit.clicked
    }
}

/// Emits a send request. Delivery belongs to the caller.
#[derive(Default)]
pub struct PaperPlane {
    flight: Pulse,
}
impl PaperPlane {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let hit = s.button(ui, [42., 35., 156., 54.]);
        let send = hit.clicked && self.flight.elapsed(ui) >= 1.15;
        if send {
            self.flight.fire(ui);
        }
        let p = self.flight.progress(ui, 1.15);
        let sent = self.flight.visible(ui, 1.15);
        let back = ease(p / 0.18);
        let forward = ease((p - 0.18) / 0.33);
        let home = ease((p - 0.74) / 0.26);
        let x = if p < 0.74 {
            88. - 13. * back + 123. * forward
        } else {
            18. + 70. * home
        };
        let y = if p < 0.74 {
            62. + 5. * back - 51. * forward.powi(2)
        } else {
            91. - 29. * home
        };
        let flying = sent && (p > 0.33 && p < 0.83 || reduced(ui));
        let k = if p < 0.74 { 1. - forward.powi(3) } else { home };
        let mut a = s.draw(ui);
        a.rect(
            [42., 35., 156., 54.],
            27.,
            if hit.pressed { t.pressed } else { t.accent },
        );
        let c = t.on_accent();
        if k > 0.01 {
            let pts = [
                [-12., -1.],
                [12., -11.],
                [5., 12.],
                [-1., 4.],
                [5., -5.],
                [-4., 2.],
            ];
            a.poly(
                &pts.map(|[u, v]| [x + u * k, y + v * k]),
                mix(t.text, c, unit((y - 28.) / 15.)),
            );
        }
        a.text(
            if flying { 120. } else { 139. },
            62.,
            if flying { "已发送" } else { "发送" },
            15.,
            c,
        );
        send
    }
}

/// Host-owned transfer lifecycle, including cancellation and a completion state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TransferAction {
    Start,
    Cancel,
}
#[derive(Default)]
pub struct DownloadRing {
    pub progress: Option<f32>,
    turn: Spring,
}
impl DownloadRing {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> Option<TransferAction> {
        let t = ui.theme;
        let s = Stage::new(r);
        let hit = s.button(ui, [86., 28., 68., 68.]);
        let mut response = None;
        if hit.clicked {
            if self.progress.is_some_and(|p| p < 1.) {
                self.progress = None;
                response = Some(TransferAction::Cancel);
            } else {
                self.progress = Some(0.);
                response = Some(TransferAction::Start);
            }
        }
        let amount = unit(self.progress.unwrap_or(0.));
        let k = self
            .turn
            .follow(ui, u8::from(self.progress.is_some()) as f32, 24., 0.7);
        let mut a = s.draw(ui);
        a.disc(120., 62., 32., mix(t.text, t.soft, k));
        if self.progress.is_none() {
            a.line(&[[120., 47.], [120., 69.]], 2.7, t.surface);
            a.line(&[[111., 60.], [120., 69.], [129., 60.]], 2.7, t.surface);
            a.line(&[[109., 76.], [131., 76.]], 2.7, t.surface);
        } else {
            a.arc([120., 62.], 29., -FRAC_PI_2, amount * TAU, 4.2, t.accent);
            if amount < 1. {
                a.rect([113., 55., 14., 14.], 3., t.text);
            } else {
                a.check(120., 62., 1.42, 1., t.accent);
            }
        }
        response
    }
}

#[derive(Default)]
pub struct BellToggle {
    pub on: bool,
    swing: Pulse,
    badge: Spring,
}
impl BellToggle {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let hit = s.button(ui, [78., 20., 84., 84.]);
        if hit.clicked {
            self.on = !self.on;
            self.swing.fire(ui);
        }
        let k = self.badge.follow(ui, u8::from(self.on) as f32, 26., 0.53);
        let q = self.swing.progress(ui, 0.92);
        let (v, u) = ((1. - q).powi(2) * (q * TAU * 4.).sin() * 0.54).sin_cos();
        let point = |x: f32, y: f32| [120. + x * u - y * v, 37. + x * v + y * u];
        let mut a = s.draw(ui);
        a.disc(120., 62., 41., t.soft);
        let [x, y] = point(0., 4.);
        a.disc(x, y, 4., t.text);
        let [x, y] = point(0., 19.);
        a.disc(x, y, 15., t.text);
        a.poly(
            &[
                point(-15., 18.),
                point(-16., 30.),
                point(-22., 38.),
                point(22., 38.),
                point(16., 30.),
                point(15., 18.),
            ],
            t.text,
        );
        let [x, y] = point(2. * v, 42.);
        a.disc(x, y, 5.5, t.text);
        if k < 0.99 {
            let b = 22. - 44. * k;
            a.line(&[[98., 40.], [120. + b, 62. + b]], 6., t.soft);
            a.line(&[[98., 40.], [120. + b, 62. + b]], 2.6, t.text);
        }
        a.disc(138., 44., 10. * k, t.soft);
        a.disc(138., 44., 7.6 * k, 0xe44940);
        hit.clicked
    }
}

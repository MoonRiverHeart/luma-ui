use super::*;

#[derive(Default)]
pub struct SwipeConfirm {
    travel: Spring,
    done: Pulse,
    tip: Pulse,
    initialized: bool,
}
impl SwipeConfirm {
    /// Only a release from the thumb past the threshold can commit.
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        if !self.initialized {
            self.tip.fire(ui);
            self.initialized = true;
        }
        let pad = s.pad(ui, [12., 33., 216., 58.]);
        let drag = unit(pad.drag().unwrap_or_default()[0] / 158.);
        let enabled = pad.origin[0] <= 69. && self.done.elapsed(ui) > 1.2;
        let fired = pad.released && enabled && drag >= 0.92;
        if fired {
            self.done.fire(ui);
        }
        let done = self.done.visible(ui, 1.2);
        let q = if pad.held && enabled {
            self.travel.place(ui, drag)
        } else {
            self.travel.follow(ui, u8::from(done) as f32, 20., 0.59)
        };
        let blink = self.tip.progress(ui, 2.4);
        let mut a = s.draw(ui);
        a.rect([12., 33., 216., 58.], 29., t.soft);
        let x = 41. + q * 158.;
        if done {
            a.text(112., 62., "已确认", 15., t.text);
        } else {
            let c = mix(t.muted, t.soft, q * 2.9);
            a.text(123., 62., "滑动确认", 14., c);
            for i in 0..3 {
                let x = 170. + i as f32 * 10.;
                a.line(
                    &[[x, 57.], [x + 5., 62.], [x, 67.]],
                    1.9,
                    mix(c, t.soft, 0.38 * (1. - (blink * TAU * 2. - i as f32).cos())),
                );
            }
        }
        a.disc(x, 62., 23., if done { 0x278469 } else { t.text });
        if done {
            a.check(x, 62., 1., 1., 0xffffff);
        } else {
            a.line(&[[x - 9., 62.], [x + 8., 62.]], 2.1, t.surface);
            a.line(
                &[[x + 2., 55.], [x + 9., 62.], [x + 2., 69.]],
                2.1,
                t.surface,
            );
        }
        fired
    }
}

#[derive(Default)]
pub struct PullRefresh {
    offset: Spring,
    drop: Pulse,
    pub count: usize,
}
impl PullRefresh {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let pad = s.pad(ui, [22., 0., 196., 124.]);
        let y = pad.drag().unwrap_or_default()[1].max(0.);
        let trigger = pad.released && y >= 46. && self.drop.elapsed(ui) > 0.8;
        if trigger {
            self.count = self.count.wrapping_add(1);
            self.drop.fire(ui);
        }
        let loading = self.drop.visible(ui, 0.65);
        let phase = self.drop.progress(ui, 1.);
        let shift = if pad.held && !loading {
            self.offset.place(ui, 46. * (y / 48.).tanh())
        } else {
            self.offset
                .follow(ui, if loading { 32. } else { 0. }, 19., 0.63)
        };
        let mut a = s.draw(ui);
        let progress = if loading { 0.82 } else { unit(y / 46.) };
        if progress > 0. {
            a.arc(
                [120., 20.],
                9.,
                phase * TAU * 2. - FRAC_PI_2,
                progress * TAU,
                2.8,
                if y >= 46. || loading {
                    t.accent
                } else {
                    t.muted
                },
            );
        }
        for i in 0..4 {
            let row = if loading {
                i as f32
            } else {
                i as f32 - 1. + ease((phase - 0.65) / 0.35)
            };
            let cy = 23. + row * 35. + shift;
            if !(11. ..=113.).contains(&cy) {
                continue;
            }
            let id = (i + 6 - (self.count.wrapping_sub(usize::from(loading))) % 3) % 3;
            let ink = [t.accent, 0x398778, 0x7874b2][id];
            a.disc(49., cy, 10., ink);
            a.rect([69., cy - 7., [83., 56., 104.][id], 5.5], 3., t.text);
            a.rect([69., cy + 3., [45., 73., 63.][id], 4.5], 2., t.border);
            a.disc(191., cy, 2., t.muted);
            a.disc(197., cy, 2., t.muted);
        }
        trigger
    }
}

#[derive(Default)]
pub struct ElasticString {
    vibration: Spring,
    anchor: f32,
}
impl ElasticString {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) {
        let s = Stage::new(r);
        let t = ui.theme;
        let pad = s.pad(ui, [6., 0., 228., 124.]);
        if let Some([x, y]) = pad.point {
            self.anchor = x.clamp(24., 216.);
            if pad.held {
                self.vibration.place(ui, (y - 62.).clamp(-50., 50.));
            }
        }
        let bend = if pad.held {
            self.vibration.x()
        } else {
            self.vibration.follow(ui, 0., 34., 0.096)
        };
        let pivot = self.anchor.clamp(24., 216.);
        let mut a = s.draw(ui);
        let pts: [Point; 45] = std::array::from_fn(|i| {
            let x = 10. + i as f32 * 5.;
            let k = if x < pivot {
                (x - 10.) / (pivot - 10.)
            } else {
                (230. - x) / (230. - pivot)
            };
            [
                x,
                62. + bend * if pad.held { k } else { (k * FRAC_PI_2).sin() },
            ]
        });
        a.line(&pts, 2.5, t.text);
        for x in [10., 230.] {
            a.disc(x, 62., 4.4, t.text);
        }
        if pad.held {
            a.disc(pivot, 62. + bend, 6., t.accent);
        } else if let Some([x, _]) = pad.hover {
            a.disc(x, 62., 3., t.accent);
        }
    }
}

#[derive(Default)]
pub struct DominoRow {
    pub fallen: bool,
    tiles: [Spring; 7],
    impulse: Pulse,
}
impl DominoRow {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let t = ui.theme;
        let s = Stage::new(r);
        let h = s.button(ui, [0., 16., 240., 100.]);
        if h.clicked {
            self.fallen = !self.fallen;
            self.impulse.fire(ui);
        }
        let p = self.impulse.progress(ui, 0.55);
        let angles: [f32; 7] = std::array::from_fn(|i| {
            let j = if self.fallen { i } else { 6 - i };
            let target = if p * 7. >= j as f32 {
                u8::from(self.fallen) as f32
            } else {
                self.tiles[i].x()
            };
            self.tiles[i].follow(ui, target, 21., 0.59)
        });
        let mut a = s.draw(ui);
        a.line(&[[8., 100.], [232., 100.]], 1.5, t.border);
        for i in (0..7).rev() {
            let x = 17. + i as f32 * 26.;
            let angle = angles[i] * if i == 6 { 1.54 } else { 1.28 };
            let (v, u) = angle.sin_cos();
            let w = 12.;
            let end = [x + 56. * v, 97. - 56. * u];
            a.poly(
                &[
                    [x, 97.],
                    end,
                    [end[0] - w * u, end[1] - w * v],
                    [x - w * u, 97. - w * v],
                ],
                if i == 0 { t.accent } else { t.text },
            );
            a.disc(
                end[0] - 6. * (u + v),
                end[1] + 6. * (u - v),
                1.85,
                t.surface,
            );
        }
        h.clicked
    }
}

#[derive(Default)]
pub struct RockerSwitch {
    pub on: bool,
    tilt: Spring,
}
impl RockerSwitch {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let t = ui.theme;
        let s = Stage::new(r);
        let hit = s.button(ui, [83., 5., 74., 114.]);
        if hit.clicked {
            self.on = !self.on;
        }
        let k = self
            .tilt
            .follow(ui, if self.on { 1. } else { -1. }, 32., 0.5);
        let mut a = s.draw(ui);
        a.rect([82., 4., 76., 116.], 19., t.soft);
        a.rect([89., 11., 62., 102.], 13., t.text);
        let top = 18. + k * 4.;
        let bottom = 106. + k * 4.;
        for i in 0..18 {
            let v = i as f32 / 18.;
            let d = 25. + (v - 0.5) * 5. * k;
            a.rect(
                [120. - d, top + (bottom - top) * v, 2. * d, 5.3],
                0.8,
                mix(t.surface, t.muted, 0.27 + (0.5 - v) * k * 0.40),
            );
        }
        a.line(
            &[[120., top + 13.], [120., top + 24.]],
            3.,
            if self.on { t.accent } else { t.muted },
        );
        a.ring(120., bottom - 19., 6., 2., t.muted);
        hit.clicked
    }
}

/// Waveform transport. Read `position` as a fraction and feed the host's
/// playback position back on subsequent frames.
#[derive(Default)]
pub struct ScrubWave {
    pub position: f32,
    pub playing: bool,
}
impl ScrubWave {
    pub fn show(&mut self, ui: &mut Ui, r: Rect, samples: &[f32]) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let hit = s.button(ui, [5., 40., 44., 44.]);
        if hit.clicked {
            self.playing = !self.playing;
        }
        let pad = s.pad(ui, [55., 10., 180., 104.]);
        let old = self.position;
        if let Some([x, _]) = pad.point {
            self.position = unit((x - 57.) / 176.);
        }
        let mut a = s.draw(ui);
        a.disc(27., 62., if hit.pressed { 17. } else { 20. }, t.text);
        if self.playing {
            for x in [23., 31.] {
                a.line(&[[x, 55.], [x, 69.]], 3.4, t.surface);
            }
        } else {
            a.poly(&[[23., 54.], [35., 62.], [23., 70.]], t.surface);
        }
        for i in 0..45 {
            let v = samples.get(i * samples.len() / 45).copied().unwrap_or(0.);
            let h = 6. + unit(v.abs()) * 55.;
            a.rect(
                [56. + i as f32 * 4., 62. - h / 2., 2.35, h],
                1.2,
                if i as f32 / 44. <= self.position {
                    t.accent
                } else {
                    t.border
                },
            );
        }
        let x = 57. + 176. * unit(self.position);
        a.line(&[[x, 25.], [x, 99.]], 1.65, t.text);
        a.disc(x, 25., 3., t.text);
        hit.clicked || old != self.position
    }
}

#[derive(Default)]
pub struct SnapGrid {
    pub cell: [usize; 2],
    x: Spring,
    y: Spring,
}
impl SnapGrid {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let pad = s.pad(ui, [18., 0., 204., 124.]);
        let old = self.cell;
        self.cell = [self.cell[0].min(4), self.cell[1].min(2)];
        let mut target = self.cell;
        if let Some([x, y]) = pad.point {
            target = [
                ((x - 40.) / 40.).round().clamp(0., 4.) as usize,
                ((y - 22.) / 40.).round().clamp(0., 2.) as usize,
            ];
            if pad.held {
                self.x.place(ui, x.clamp(34., 206.));
                self.y.place(ui, y.clamp(19., 105.));
            }
            if pad.released {
                self.cell = target;
            }
        }
        if pad.hover.is_some() && !pad.held {
            for (key, axis, step, max) in [
                (Key::Left, 0, -1, 4),
                (Key::Right, 0, 1, 4),
                (Key::Up, 1, -1, 2),
                (Key::Down, 1, 1, 2),
            ] {
                if ui.shortcut(key) {
                    self.cell[axis] = self.cell[axis].saturating_add_signed(step).min(max);
                }
            }
        }
        let x = if pad.held {
            self.x.x()
        } else {
            self.x
                .follow(ui, 40. + 40. * self.cell[0] as f32, 20., 0.56)
        };
        let y = if pad.held {
            self.y.x()
        } else {
            self.y
                .follow(ui, 22. + 40. * self.cell[1] as f32, 20., 0.56)
        };
        let mut a = s.draw(ui);
        for i in 0..5 {
            for j in 0..3 {
                a.rect(
                    [23. + i as f32 * 40., 5. + j as f32 * 40., 34., 34.],
                    9.,
                    if pad.held && target == [i, j] {
                        t.border
                    } else {
                        t.soft
                    },
                );
            }
        }
        a.rect([x - 17., y - 17., 34., 34.], 9., t.text);
        for i in [-3., 3.] {
            for j in [-3., 3.] {
                a.disc(x + i, y + j, 1.85, t.surface);
            }
        }
        old != self.cell
    }
}

#[derive(Default)]
pub struct RadialMenu {
    pub open: bool,
    pub selected: Option<usize>,
    spread: Spring,
}
impl RadialMenu {
    pub fn show(&mut self, ui: &mut Ui, r: Rect, labels: [&str; 4]) -> Option<usize> {
        let t = ui.theme;
        let s = Stage::new(r);
        let toggle = s.button(ui, [99., 80., 42., 42.]).clicked;
        if toggle {
            self.open = !self.open;
        }
        let p = unit(
            self.spread
                .follow(ui, u8::from(self.open) as f32, 19., 0.77),
        );
        let mut picked = None;
        for (i, label) in labels.iter().enumerate() {
            let k = ease((p - i as f32 * 0.055) / 0.83);
            let [x, y] = polar(120., 101., 84. * k, PI * 1.09 + i as f32 * PI * 0.27333);
            let hit = s.button(
                ui,
                if k > 0.85 {
                    [x - 20., y - 19., 40., 38.]
                } else {
                    [0.; 4]
                },
            );
            if hit.clicked && self.open {
                picked = Some(i);
                self.selected = picked;
                self.open = false;
            }
            if k > 0.05 {
                let mut a = s.draw(ui);
                let chosen = hit.hover || self.selected == Some(i);
                a.disc(x, y, 19. * k, if chosen { t.accent } else { t.soft });
                if k > 0.68 {
                    a.label(
                        [x - 18., y - 12., 36., 24.],
                        label,
                        12.,
                        if chosen { t.on_accent() } else { t.text },
                    );
                }
            }
        }
        let mut a = s.draw(ui);
        a.disc(120., 101., 21., t.text);
        for angle in [0., FRAC_PI_2] {
            a.line(
                &[
                    polar(120., 101., -8., angle + p * PI * 0.25),
                    polar(120., 101., 8., angle + p * PI * 0.25),
                ],
                2.,
                t.surface,
            );
        }
        if !self.open && p < 0.1 {
            a.text(
                120.,
                45.,
                self.selected.map_or("选择操作", |i| labels[i.min(3)]),
                15.,
                t.muted,
            );
        }
        if picked.is_some() {
            ui.request_redraw();
        }
        picked
    }
}

#[derive(Default)]
pub struct StepTrack {
    pub step: usize,
    travel: Spring,
    nodes: [Spring; 4],
}
impl StepTrack {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let old = self.step;
        self.step = self.step.min(3);
        for i in 0..4 {
            if s.button(ui, [9. + i as f32 * 59., 11., 46., 48.]).clicked {
                self.step = i;
            }
        }
        for i in 0..2 {
            let x = 42. + i as f32 * 82.;
            let h = s.button(ui, [x, 78., 74., 36.]);
            if h.clicked {
                self.step = if i == 0 {
                    self.step.saturating_sub(1)
                } else {
                    (self.step + 1) % 4
                };
            }
            let mut a = s.draw(ui);
            a.rect(
                [x, 78., 74., 36.],
                18.,
                if i == 0 { t.soft } else { t.text },
            );
            a.text(
                x + 37.,
                96.,
                if i == 0 {
                    "后退"
                } else if self.step == 3 {
                    "重置"
                } else {
                    "前进"
                },
                13.,
                if i == 0 { t.text } else { t.surface },
            );
        }
        let p = self
            .travel
            .follow(ui, self.step as f32, 16., 0.87)
            .clamp(0., 3.);
        let k: [f32; 4] = std::array::from_fn(|i| {
            self.nodes[i].follow(ui, u8::from((p - i as f32).abs() < 0.18) as f32, 26., 0.39)
        });
        let mut a = s.draw(ui);
        a.line(&[[32., 35.], [209., 35.]], 3., t.border);
        a.line(&[[32., 35.], [32. + 59. * p, 35.]], 3., t.accent);
        for (i, k) in k.into_iter().enumerate() {
            let x = 32. + 59. * i as f32;
            let on = p + 0.1 >= i as f32;
            a.disc(x, 35., 13. + 5. * k, if on { t.accent } else { t.soft });
            if i < self.step {
                a.check(x, 35., 0.72, 1., t.on_accent());
            } else {
                a.text(
                    x,
                    35.,
                    &(i + 1).to_string(),
                    13.,
                    if on { t.on_accent() } else { t.muted },
                );
            }
        }
        old != self.step
    }
}

#[derive(Default)]
pub struct BreathOrb {
    pub paused: bool,
    clock: LoaderClock,
}
impl BreathOrb {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let hit = s.button(ui, [60., 2., 120., 120.]);
        if hit.clicked {
            self.paused = !self.paused;
        }
        let period = if self.paused {
            Duration::ZERO
        } else {
            Duration::from_secs(8)
        };
        let phase = self.clock.phase(ui, period);
        let mut a = s.draw(ui);
        let k = (1. - (phase * TAU).cos()) * 0.5;
        let ink = 0x337d75;
        a.ring(
            120.,
            62.,
            49. - 10. * (phase * TAU - 0.45).cos(),
            1.6,
            mix(t.surface, ink, 0.62),
        );
        a.disc(120., 62., 31. + 20. * k, mix(t.surface, ink, 0.24));
        a.disc(120., 62., 25. + 18. * k, ink);
        a.text(
            120.,
            62.,
            if self.paused {
                "继续"
            } else if phase < 0.5 {
                "吸气"
            } else {
                "呼气"
            },
            13.,
            0xffffff,
        );
        hit.clicked
    }
}

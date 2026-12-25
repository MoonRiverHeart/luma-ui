use super::*;

/// A liquid switch with a trailing meniscus.
#[derive(Default)]
pub struct InkSwitch {
    pub on: bool,
    slide: Spring,
    spill: Spring,
    press: Spring,
}
impl InkSwitch {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let h = s.button(ui, [66., 32., 108., 60.]);
        if h.clicked {
            self.on = !self.on;
        }
        let goal = u8::from(self.on) as f32;
        let p = self.slide.follow(ui, goal, 23., 0.62);
        let q = unit(self.spill.follow(ui, goal, 15., 0.86));
        let down = self.press.follow(
            ui,
            if h.pressed {
                1.
            } else if h.hover {
                0.35
            } else {
                0.
            },
            28.,
            0.8,
        );
        let mut a = s.draw(ui);
        let ink = t.text;
        let rail = mix(t.soft, t.border, 0.4);
        a.rect([66., 33., 108., 58.], 29., rail);
        let x = 95. + 50. * p;
        let end = 95. + 50. * q;
        a.rect(
            [66., 33., 58. + 50. * q, 58.],
            29.,
            mix(rail, ink, unit(q * 6.)),
        );
        let splash = (p - q).abs() * 3.;
        for i in 0..3 {
            let b = (i as f32 - 1.) * 0.66;
            let d = 22. + splash * 8.;
            a.disc(end + d * b.cos(), 62. + d * b.sin(), 4.8 * splash, ink);
        }
        a.disc(x, 64., 23. - down * 2., mix(rail, ink, 0.27 + 0.7 * q));
        a.disc(x, 62., 23. - down * 2., t.surface);
        a.disc(x, 62., 3.8 + down, mix(t.border, ink, q));
        h.clicked
    }
}

#[derive(Default)]
pub struct DetentDial {
    pub value: u8,
    pointer: Spring,
    roll: Spring,
}
impl DetentDial {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let h = s.pad(ui, [58., 0., 124., 124.]);
        let old = self.value;
        let sweep = PI * 0.75;
        if let Some([x, y]) = h.point {
            let (dx, dy) = (x - 120., y - 62.);
            if dx.hypot(dy) > 9. {
                let angle = dx.atan2(-dy);
                self.value = if angle.abs() > sweep {
                    if self.value < 5 { 0 } else { 10 }
                } else {
                    ((angle / sweep + 1.) * 5.).round() as u8
                };
            }
        }
        if h.zoom != 0. {
            self.value = self.value.saturating_add_signed(h.zoom.signum() as i8);
        }
        self.value = self.value.min(10);
        let p = self.pointer.follow(ui, self.value as f32, 32., 0.66);
        let digit = self.roll.follow(ui, self.value as f32, 29., 0.85);
        let mut a = s.draw(ui);
        for i in 0..=40 {
            let u = (i as f32 / 20. - 1.) * sweep - FRAC_PI_2;
            let major = i % 4 == 0;
            a.line(
                &[
                    polar(120., 62., if major { 48. } else { 54. }, u),
                    polar(120., 62., 58., u),
                ],
                if major { 2.5 } else { 1.2 },
                if i as f32 <= p * 4. + 0.05 {
                    t.accent
                } else {
                    t.border
                },
            );
        }
        a.disc(120., 64., 42., t.border);
        a.disc(120., 62., 42., t.soft);
        a.disc(120., 62., 39., t.surface);
        let [x, y] = polar(120., 62., 32., (p / 5. - 1.) * sweep - FRAC_PI_2);
        a.disc(x, y, 3.8, t.accent);
        roll(&mut a, 120., 62., digit, 25., t.text, 10);
        a.text(120., 112., "LEVEL", 9., t.muted);
        old != self.value
    }
}

pub(super) fn roll(a: &mut Art, x: f32, y: f32, v: f32, size: f32, c: Color, max: i32) {
    let v = v.clamp(0., max as f32);
    let n = v.floor() as i32;
    let h = size * 1.28;
    let w = size * if max > 99 { 3.25 } else { 2.35 };
    for i in n..=n + 1 {
        if (0..=max).contains(&i) {
            a.clipped(
                [x - w / 2., y + (i as f32 - v - 0.5) * h, w, h],
                [x - w / 2., y - h / 2., w, h],
                &i.to_string(),
                size,
                c,
            );
        }
    }
}

/// Returns true exactly once per completed hold. Pointer exit cancels the hold.
#[derive(Default)]
pub struct HoldConfirm {
    since: Option<Instant>,
    done: Pulse,
    latched: bool,
    progress: Spring,
}
impl HoldConfirm {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let pad = s.pad(ui, [21., 34., 198., 56.]);
        let held = pad.held
            && pad
                .point
                .is_some_and(|[x, y]| (21. ..=219.).contains(&x) && (34. ..=90.).contains(&y));
        let mut fired = false;
        if !held {
            self.since = None;
            self.latched = false;
        }
        let ratio = if held {
            let elapsed = ui
                .frame_time()
                .saturating_duration_since(*self.since.get_or_insert(ui.frame_time()))
                .as_secs_f32();
            if elapsed >= 1.1 && !self.latched {
                self.latched = true;
                self.done.fire(ui);
                fired = true;
            }
            if !self.latched {
                ui.request_animation_frame();
            }
            unit(elapsed / 1.1)
        } else {
            0.
        };
        let done = self.latched || (!held && self.done.visible(ui, 1.));
        let q = if done {
            self.progress.place(ui, 1.)
        } else if held {
            self.progress.place(ui, ratio)
        } else {
            self.progress.follow(ui, 0., 22., 0.94)
        };
        let shake = if ratio > 0.72 && !done && !reduced(ui) {
            (ratio * 156.).sin() * 1.6
        } else {
            0.
        };
        let mut a = s.draw(ui);
        a.rect([21., 34., 198., 56.], 28., t.soft);
        if q > 0. {
            a.rect(
                [21., 34., 198. * q, 56.],
                (99. * q).min(28.),
                if done { 0x297864 } else { t.text },
            );
        }
        if done {
            a.check(120., 62., 1.2, 1., 0xffffff);
        } else {
            let label = if held { "继续按住" } else { "长按确认" };
            for (x, w, c) in [
                (21., 198. * q, t.surface),
                (21. + 198. * q, 198. * (1. - q), t.text),
            ] {
                a.clipped(
                    [21. + shake, 34., 198., 56.],
                    [x, 34., w, 56.],
                    label,
                    15.,
                    c,
                );
            }
        }
        fired
    }
}

/// Two accelerating buttons, bounded to 0..=99.
#[derive(Default)]
pub struct OdometerStepper {
    pub value: u8,
    repeat: Option<(Instant, Instant)>,
    roll: Spring,
    bump: Pulse,
}
impl OdometerStepper {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let now = ui.frame_time();
        let old = self.value;
        let mut active = false;
        let hits = [
            s.button(ui, [16., 39., 46., 46.]),
            s.button(ui, [178., 39., 46., 46.]),
        ];
        for (i, h) in hits.iter().enumerate() {
            let dir = if i == 0 { -1 } else { 1 };
            let mut step = h.clicked && self.repeat.is_none();
            if h.pressed {
                active = true;
                if self.repeat.is_none() {
                    self.repeat = Some((now, now + Duration::from_millis(420)));
                    step = true;
                }
                if let Some((start, next)) = &mut self.repeat {
                    if now >= *next {
                        step = true;
                        *next = now
                            + Duration::from_millis(
                                if now.duration_since(*start).as_millis() > 1300 {
                                    52
                                } else {
                                    125
                                },
                            );
                    }
                    ui.request_redraw_after(*next - now);
                }
            }
            if step {
                self.value = self.value.saturating_add_signed(dir).min(99);
                if self.value == old {
                    self.bump.fire(ui);
                }
            }
        }
        if !active {
            self.repeat = None;
        }
        let n = self.roll.follow(ui, self.value as f32, 34., 0.86);
        let k = self.bump.progress(ui, 0.27);
        let x = 120. + (k * TAU).sin() * (1. - k) * 5.;
        let mut a = s.draw(ui);
        a.rect([12., 35., 216., 54.], 27., t.soft);
        for (i, h) in hits.iter().enumerate() {
            let x = 39. + 162. * i as f32;
            a.disc(
                x,
                62.,
                if h.pressed { 18. } else { 21. },
                if h.hover { t.text } else { t.surface },
            );
            let c = if h.hover { t.surface } else { t.text };
            a.line(&[[x - 7., 62.], [x + 7., 62.]], 2., c);
            if i == 1 {
                a.line(&[[x, 55.], [x, 69.]], 2., c);
            }
        }
        roll(&mut a, x, 62., n, 26., t.text, 99);
        self.value != old
    }
}

/// A folding selector with one seven-sample series per tab.
#[derive(Default)]
pub struct LeafTabs {
    pub selected: usize,
    flip: Pulse,
    from: usize,
    bars: [Spring; 7],
}
impl LeafTabs {
    pub fn show(&mut self, ui: &mut Ui, r: Rect, tabs: &[(&str, [f32; 7])]) -> bool {
        if tabs.is_empty() {
            return false;
        }
        let s = Stage::new(r);
        let t = ui.theme;
        let w = 212. / tabs.len() as f32;
        self.selected = self.selected.min(tabs.len() - 1);
        let old = self.selected;
        for i in 0..tabs.len() {
            if s.button(ui, [14. + i as f32 * w, 5., w, 36.]).clicked {
                self.selected = i;
            }
        }
        if old != self.selected {
            self.from = old;
            self.flip.fire(ui);
        }
        let q = ease(self.flip.progress(ui, 0.36));
        let center = |i: usize| 14. + (i as f32 + 0.5) * w;
        let x = center(self.selected) * q + center(self.from.min(tabs.len() - 1)) * (1. - q);
        let width = (w - 4.).max(1.) * (1. - 0.80 * (PI * q).sin());
        let data = tabs[self.selected].1;
        let peak = data.iter().copied().fold(1., f32::max);
        let heights: [f32; 7] = std::array::from_fn(|i| {
            let progress = if reduced(ui) {
                1.
            } else {
                ease((self.flip.elapsed(ui) - i as f32 * 0.025) / 0.15)
            };
            let h = data[i] / peak;
            let start = tabs[self.from.min(tabs.len() - 1)].1;
            let from = start[i] / start.into_iter().fold(1., f32::max);
            self.bars[i].follow(ui, from * (1. - progress) + h * progress, 28., 0.64)
        });
        let mut a = s.draw(ui);
        a.rect([12., 4., 216., 38.], 17., t.soft);
        a.rect([x - width / 2., 7., width, 32.], 13., t.text);
        for (i, (label, _)) in tabs.iter().enumerate() {
            a.label(
                [center(i) - w / 2., 6., w, 34.],
                label,
                13.,
                if (center(i) - x).abs() < width / 2. {
                    t.surface
                } else {
                    t.muted
                },
            );
        }
        for (i, h) in heights.iter().enumerate() {
            let peak = *h >= 0.98;
            let h = 5. + h * 54.;
            a.rect(
                [22. + i as f32 * 30., 115. - h, 16., h],
                5.,
                if peak {
                    t.accent
                } else {
                    mix(t.soft, t.text, 0.54)
                },
            );
        }
        self.selected != old
    }
}

#[derive(Default)]
pub struct TideProgress {
    pub value: f32,
    level: Spring,
    wave: Pulse,
}
impl TideProgress {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let h = s.button(ui, [64., 6., 112., 112.]);
        if h.clicked {
            self.value = if self.value >= 1. {
                0.
            } else {
                unit(self.value + 0.25)
            };
            self.wave.fire(ui);
        }
        let water = unit(self.level.follow(ui, unit(self.value), 11., 0.56));
        let phase = self.wave.progress(ui, 1.45);
        let y = 114. - water * 104.;
        let mut a = s.draw(ui);
        a.disc(120., 62., 55., t.soft);
        let mut pts = [[0.; 2]; 106];
        for i in 0..53 {
            let x = (i as f32 - 26.) * 2.;
            let dy = (52. * 52. - x * x).max(0.).sqrt();
            let wave = (1. - phase) * 6. * (x * 0.089 + 23. * phase).sin();
            pts[i] = [120. + x, (y + wave).clamp(62. - dy, 62. + dy)];
            pts[105 - i] = [120. + x, 62. + dy];
        }
        a.poly(&pts, t.accent);
        let label = format!("{:.0}%", 100. * water);
        a.clipped(
            [68., 40., 104., 44.],
            [68., 10., 104., y - 10.],
            &label,
            23.,
            t.text,
        );
        a.clipped(
            [68., 40., 104., 44.],
            [68., y, 104., 114. - y],
            &label,
            23.,
            t.on_accent(),
        );
        h.clicked
    }
}

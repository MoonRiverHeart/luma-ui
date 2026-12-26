use super::*;
impl State {
    pub fn time(&mut self, ui: &mut Ui, b: Rect, app: App, now: Date, id: u64) {
        let t = ui.theme;
        let top = r(b.x, b.y, b.w, 34.);
        let bottom = r(b.x, b.bottom() - 36., b.w, 36.);
        match app {
            Calendar => {
                let mut date = now.month(self.offset);
                date.d = if self.index == 0 {
                    now.d.min(date.days())
                } else {
                    (self.index as i32).min(date.days())
                };
                for (j, key) in ["‹", "›"].iter().enumerate() {
                    if button(
                        ui,
                        r(if j == 0 { b.x } else { b.right() - 44. }, b.y, 44., 34.),
                        key,
                        false,
                    ) {
                        self.offset =
                            (self.offset + if j == 0 { -1 } else { 1 }).clamp(-12000, 12000);
                        self.index = 1;
                        ui.request_redraw();
                    }
                }
                center(
                    &mut ui.paint,
                    top,
                    &format!("{} 年  {} 月", date.y, date.m),
                    16.,
                    t.text,
                );
                if let Some(d) =
                    home::month(ui, r(b.x, b.y + 40., b.w, b.h - 82.), date, id, t.text)
                {
                    self.index = d as usize;
                    ui.request_redraw()
                }
                if button(
                    ui,
                    bottom,
                    &format!("{}    ·    回到今天", date.label()),
                    false,
                ) {
                    self.index = 0;
                    self.offset = 0;
                    ui.request_redraw()
                }
            }
            World => {
                let utc = (std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()
                    / 60
                    % 1440) as i32;
                for (j, (name, zone)) in [
                    ("协调世界时", 0),
                    ("北京", 8),
                    ("东京", 9),
                    ("新德里", 5),
                    ("迪拜", 4),
                    ("曼谷", 7),
                ]
                .into_iter()
                .enumerate()
                {
                    let h = (b.h / 6.).min(64.);
                    let q = r(b.x, b.y + j as f32 * h, b.w, h - 2.);
                    let m = (utc + zone * 60 + if j == 3 { 30 } else { 0 }) % 1440;
                    let day = (360..1080).contains(&m);
                    ui.paint
                        .circle(q.x + 13., q.cy(), 8., if day { 0xffae3a } else { 0x58659e });
                    if !day {
                        ui.paint.circle(q.x + 16., q.cy() - 3., 6., t.surface)
                    }
                    title(
                        &mut ui.paint,
                        r(q.x + 32., q.y, q.w - 32., q.h),
                        name,
                        15.,
                        t.text,
                    );
                    ui.paint.text(
                        q,
                        &format!(
                            "UTC+{}    {:02}:{:02}",
                            if j == 3 {
                                "5:30".into()
                            } else {
                                zone.to_string()
                            },
                            m / 60,
                            m % 60
                        ),
                        Text::new(15., t.muted).right(),
                    )
                }
            }
            _ => {
                let timer = app != Clock;
                let instant = ui.frame_time();
                let elapsed = self.elapsed
                    + self
                        .started
                        .map_or(Duration::ZERO, |s| instant.saturating_duration_since(s));
                let total = Duration::from_secs(60 * self.steps.value.max(1) as u64);
                let remain = total.saturating_sub(elapsed);
                let mut y = b.y;
                if timer {
                    let h = (b.h * 0.38).min(124.);
                    if self.started.is_none() && self.elapsed.is_zero() {
                        self.steps.show(ui, r(b.x, y, b.w, h));
                        self.steps.value = self.steps.value.max(1);
                    } else if app == Focus {
                        self.breath
                            .get_or_insert_with(Default::default)
                            .show(ui, r(b.x, y, b.w, h));
                    } else {
                        center(
                            &mut ui.paint,
                            r(b.x, y, b.w, h),
                            &format!("{} 分钟", self.steps.value),
                            18.,
                            t.muted,
                        )
                    }
                    y += h;
                } else {
                    tabs(ui, top, &["时钟", "秒表"], &mut self.choice);
                    y += 40.;
                    if self.choice == 0 {
                        let dial = ((b.h - 136.).min(b.w) * 0.5).min(136.);
                        if dial > 45. {
                            let (x, cy) = (b.cx(), y + dial + 4.);
                            ui.paint.circle(x, cy, dial, t.surface);
                            let point = |v: f32, k: f32| {
                                let a = v * std::f32::consts::TAU;
                                (x + dial * k * a.sin(), cy - dial * k * a.cos())
                            };
                            for i in 0..12 {
                                let n = i as f32 / 12.;
                                ui.paint
                                    .line(&[point(n, 0.84), point(n, 0.92)], 2., t.muted)
                            }
                            for (v, k, w, c) in [
                                (
                                    (now.h as f32 + now.min as f32 / 60.) / 12.,
                                    0.50,
                                    5.,
                                    t.text,
                                ),
                                (
                                    (now.min as f32 + now.sec as f32 / 60.) / 60.,
                                    0.73,
                                    3.,
                                    t.text,
                                ),
                                (now.sec as f32 / 60., 0.81, 1.6, 0xf05e46),
                            ] {
                                ui.paint.line(&[point(v, -0.09), point(v, k)], w, c)
                            }
                            ui.paint.circle(x, cy, 4., 0xf05e46);
                            y += 2. * dial + 8.;
                        }
                        center(
                            &mut ui.paint,
                            r(b.x, y, b.w, bottom.y - y),
                            &format!("{}:{:02}", now.time(), now.sec),
                            (b.w * 0.18).min((bottom.y - y) * 0.72).min(56.),
                            t.text,
                        );
                        center(&mut ui.paint, bottom, &now.label(), 17., t.muted);
                        ui.request_redraw_after(Duration::from_secs(1));
                        return;
                    }
                }
                let secs = if timer {
                    remain.as_secs_f64().ceil() as u64
                } else {
                    elapsed.as_secs()
                };
                let label = if timer {
                    format!("{:02}:{:02}", secs / 60, secs % 60)
                } else {
                    format!(
                        "{:02}:{:02}.{:02}",
                        secs / 60,
                        secs % 60,
                        elapsed.subsec_millis() / 10
                    )
                };
                let screen = r(b.x, y, b.w, bottom.y - y);
                let dial = (screen.w.min(screen.h) * 0.47).min(154.);
                if timer && dial > 62. {
                    let (x, y) = (screen.cx(), screen.cy());
                    ui.paint.circle(x, y, dial, t.surface);
                    let ratio = remain.as_secs_f32() / total.as_secs_f32();
                    let mark = |n: f32| {
                        let a = std::f32::consts::TAU * n;
                        (x + dial * a.sin(), y - dial * a.cos())
                    };
                    if app == Timer {
                        for j in 0..60 {
                            let (a, b) = mark(j as f32 / 60.);
                            ui.paint.circle(
                                a,
                                b,
                                if j % 5 == 0 { 3.1 } else { 1.6 },
                                if (j as f32) < ratio * 60. {
                                    t.accent
                                } else {
                                    t.border
                                },
                            );
                        }
                    } else {
                        let points: [_; 97] = std::array::from_fn(|i| mark(i as f32 * ratio / 96.));
                        ui.paint.line(&points, 4., t.accent);
                        ui.paint.circle(points[96].0, points[96].1, 5., t.accent);
                    }
                    center(
                        &mut ui.paint,
                        r(x - dial, y + dial * 0.29, 2. * dial, 19.),
                        if app == Focus {
                            "专注时间"
                        } else {
                            "剩余时间"
                        },
                        12.,
                        t.muted,
                    );
                }
                center(
                    &mut ui.paint,
                    screen,
                    &label,
                    if timer && dial > 62. {
                        (dial * 0.47).min(58.)
                    } else {
                        (b.w * 0.18).min(screen.h * 0.6).clamp(10., 58.)
                    },
                    t.text,
                );
                if self.started.is_some() {
                    ui.request_redraw_after(if timer {
                        Duration::from_secs(1)
                    } else {
                        Duration::from_millis(10)
                    })
                }
                if button(
                    ui,
                    cell(bottom, 0, 2),
                    if self.started.is_some() {
                        "暂停"
                    } else {
                        "开始"
                    },
                    true,
                ) {
                    if self.started.take().is_some() {
                        self.elapsed = elapsed;
                        self.deadline = None
                    } else {
                        self.started = Some(instant);
                        if timer {
                            self.deadline = Some(instant + remain)
                        }
                    }
                    ui.request_redraw()
                }
                if button(ui, cell(bottom, 1, 2), "重置", false) {
                    self.elapsed = Duration::ZERO;
                    self.started = None;
                    self.deadline = None;
                    ui.request_redraw()
                }
            }
        }
    }
}

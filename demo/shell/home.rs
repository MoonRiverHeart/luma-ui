use super::*;
use App::*;
const DOCK: &[App] = &[
    Files, Photos, Notes, Calendar, Clock, Calc, Sketch, Settings, Trash,
];
fn dock_cell(b: Rect) -> (Rect, impl Fn(usize) -> Rect) {
    let step = ((b.w - 52.) / (DOCK.len() + 2) as f32).min(if b.h < 540. { 44. } else { 68. });
    let h = step + 6.;
    let w = step * (DOCK.len() + 2) as f32 + 28.;
    let dock = r(
        b.cx() - w * 0.5,
        b.bottom() - h - if b.h < 540. { 5. } else { 13. },
        w,
        h,
    );
    (dock, move |i| {
        r(
            dock.x + 10. + i as f32 * step + if i >= 9 { 8. } else { 0. },
            dock.y,
            step,
            h,
        )
    })
}
pub(super) fn destination(l: Layout, app: App) -> Rect {
    if l.phone {
        let b = l.b;
        let x = [Files, Notes, Camera, Settings]
            .iter()
            .position(|a| *a == app)
            .map_or(b.cx(), |i| b.x + 14. + (b.w - 28.) * (i as f32 + 0.5) / 4.);
        return r(x - 24., b.bottom() - 115., 48., 48.);
    }
    let (_, q) = dock_cell(l.b);
    let cell = q(DOCK
        .iter()
        .position(|v| *v == app)
        .map_or(DOCK.len() + 1, |i| i + 1));
    let d = (cell.h - 8.).min(cell.w * 0.73).clamp(15., 60.);
    r(cell.cx() - d / 2., cell.cy() - d / 2., d, d)
}
fn tile(ui: &mut Ui, b: Rect, app: App, now: Date, label: bool, key: usize) -> Option<Rect> {
    let mut scale = 0.;
    let hit = ui.clickable_at(b, |_, hot, press| {
        scale = if press {
            -0.09
        } else if hot {
            0.13
        } else {
            0.
        }
    });
    let s = ((b.h - if label { 23. } else { 8. }).min(b.w * 0.73)).clamp(15., 60.);
    let size = s * (1. + scale);
    let y = b.y + (b.h - if label { 20. } else { 0. } - s) * 0.5;
    let shift = ui.animate_rect(
        ("tile", key, app as u8),
        r((s - size) * 0.5, -scale * 62., size, size),
    );
    let q = r(b.cx() - s * 0.5 + shift.x, y + shift.y, shift.w, shift.h);
    icon(&mut ui.paint, app, q, now);
    if label {
        let area = r(b.x, b.bottom() - 21., b.w, 21.);
        let fs = (b.w / 5.4).clamp(10., 14.);
        center(
            &mut ui.paint,
            Rect {
                y: area.y + 1.,
                ..area
            },
            app.name(),
            fs,
            0x0b1634,
        );
        center(&mut ui.paint, area, app.name(), fs, WHITE);
    } else if scale > 0. {
        let tip = r(b.cx() - 44., b.y - 43., 88., 27.);
        ui.paint.tint(tip, 14., INK, 205);
        center(&mut ui.paint, tip, app.name(), 13., WHITE);
    }
    hit.then_some(q)
}
fn link(ui: &mut Ui, b: Rect, s: &str) -> bool {
    ui.pressable_at(b, |p, b, hot, down| {
        if hot + down > 0.01 {
            p.tint(b, 13., WHITE, (36. * hot + 42. * down) as u8)
        }
        center(p, b, s, 14., WHITE)
    })
}
fn glass_panel(p: &mut Painter, b: Rect, solid: bool) {
    if !solid {
        shadow(p, b, 26.)
    }
    p.liquid(b, 28., 0x102845, if solid { 255 } else { 104 });
}
fn clock_face(p: &mut Painter, b: Rect, now: Date) {
    let x = b.x + 8.;
    let s = (b.w * 0.275).min(b.h * 0.61);
    let line = r(x, b.y, b.w - 16., s * 1.2);
    p.text(line, &now.time(), Text::new(s, WHITE));
    p.text(
        r(x + 4., b.y + s * 1.12, b.w - 18., 30.),
        &now.label(),
        Text::new(16., 0xf3f7ff).bold(),
    );
}
fn week(ui: &mut Ui, b: Rect, now: Date, solid: bool) -> bool {
    glass_panel(&mut ui.paint, b, solid);
    let start = now.d - now.weekday();
    for (i, name) in WEEK.iter().enumerate() {
        let w = (b.w - 20.) / 7.;
        let x = b.x + 10. + w * i as f32;
        let day = start + i as i32;
        let current = day == now.d;
        let cell = r(x + 1., b.y + 9., w - 2., b.h - 18.);
        if current {
            ui.paint.rounded(cell, 24., 0xffe3cd)
        }
        let ink = if current { 0x713720 } else { WHITE };
        center(&mut ui.paint, r(x, b.y + 16., w, 19.), name, 11., ink);
        let d = if day < 1 {
            now.month(-1).days() + day
        } else {
            (day - 1) % now.days() + 1
        };
        ui.paint.text(
            r(x, b.y + 37., w, 28.),
            &d.to_string(),
            Text::new(16., ink).bold().center(),
        );
    }
    ui.clickable_at(b, |_, _, _| {})
}
pub(super) fn month(ui: &mut Ui, b: Rect, date: Date, id: u64, c: Color) -> Option<i32> {
    let start = date.month(0).weekday();
    let h = b.h / 7.;
    let w = b.w / 7.;
    let size = (h * 0.62).min(w * 0.52).clamp(8., 17.);
    let mut selected = None;
    for (i, day) in WEEK.iter().enumerate() {
        center(
            &mut ui.paint,
            r(b.x + i as f32 * w, b.y, w, h),
            day,
            size * 0.87,
            mix(c, 0x91a8c9, 0.46),
        )
    }
    let index = start + date.d - 1;
    let mark = ui.animate_rect(
        ("calendar", id),
        r((index % 7) as f32 * w, (index / 7 + 1) as f32 * h, w, h),
    );
    let x = b.x + mark.cx();
    let y = b.y + mark.cy();
    ui.paint.circle(x, y, w.min(h) * 0.49, 0xe16c42);
    for d in 1..=date.days() {
        let index = start + d - 1;
        let q = r(
            b.x + (index % 7) as f32 * w,
            b.y + (index / 7 + 1) as f32 * h,
            w,
            h,
        );
        let active = (q.cx() - x).hypot(q.cy() - y) < w.min(h) * 0.43;
        center(
            &mut ui.paint,
            q,
            &d.to_string(),
            size,
            if active { WHITE } else { c },
        );
        if ui.clickable_at(q, |_, _, _| {}) {
            selected = Some(d)
        }
    }
    selected
}
impl Desktop {
    // Continue from the finger's actual release position, including
    // interruptions of a previous page transition.
    fn swipe(&mut self, ui: &mut Ui, input: luma_ui::CanvasInput, pages: usize, width: f32) -> f32 {
        let now = ui.frame_time();
        let mut progress = self.page as f32;
        if let Some((from, start)) = self.slide {
            let t = now.saturating_duration_since(start).as_secs_f32();
            if t < 0.34 && !self.store.data.reduce {
                progress += (from - progress) * (1. + 22. * t) * (-22. * t).exp();
                ui.request_animation_frame()
            } else {
                self.slide = None
            }
        }
        if input.held || input.released || input.cancelled {
            if self.slide.take().is_some() {
                self.swipe = (self.page as f32 - progress) * width
            }
            self.swipe += input.pan[0];
            progress = (self.page as f32 - self.swipe / width).clamp(0., (pages - 1) as f32);
            if input.released || input.cancelled {
                if !input.cancelled && self.swipe.abs() > 38. {
                    self.page = if self.swipe < 0. {
                        (self.page + 1).min(pages - 1)
                    } else {
                        self.page.saturating_sub(1)
                    };
                }
                self.slide = Some((progress, now));
                self.swipe = 0.;
                ui.request_redraw()
            }
        }
        progress * width
    }
    pub(super) fn home(&mut self, ui: &mut Ui, l: Layout, now: Date, cmd: &mut Action) {
        let a = l.work;
        let solid = self.store.data.solid;
        if l.phone {
            let top = if a.h > 480. {
                (a.h * 0.24).min(161.)
            } else {
                0.
            };
            if top > 0. {
                let clock = r(a.x + 12., a.y + 14., a.w - 24., top - 22.);
                ui.paint.tint(clock, 32., 0x0c1539, 32);
                clock_face(&mut ui.paint, clock, now);
                if ui.clickable_at(clock, |_, _, _| {}) {
                    self.store.origin = Some(r(clock.cx() - 25., clock.cy() - 25., 50., 50.));
                    *cmd = Action::New(Clock)
                }
            }
            let grid = r(a.x + 5., a.y + top + 8., a.w - 10., a.h - top - 121.);
            let rows = ((grid.h / 82.).floor() as usize).clamp(1, 4);
            let pages = APPS.len().div_ceil(rows * 4);
            self.page = self.page.min(pages - 1);
            let (w, h) = (grid.w / 4., (grid.h / rows as f32).min(113.));
            let input = ui.canvas_input(grid);
            if input.zoom != 0. {
                self.wallpaper_zoom = (self.wallpaper_zoom * input.zoom.exp()).clamp(1., 3.);
                ui.request_redraw()
            }
            let progress = self.swipe(ui, input, pages, grid.w);
            for (pos, app) in APPS.iter().enumerate() {
                let i = pos % (rows * 4);
                let offset = (pos / (rows * 4)) as f32 * grid.w - progress;
                if offset.abs() >= grid.w {
                    continue;
                }
                let q = r(
                    grid.x + offset + (i % 4) as f32 * w,
                    grid.y + (i / 4) as f32 * h,
                    w,
                    h,
                );
                let size = (w * 0.64).min(h - 26.).clamp(18., 62.);
                let delta = ui.animate_rect(
                    ("page", *app as u8),
                    r(
                        if input.contact.is_some_and(|p| q.contains(p)) {
                            3.
                        } else {
                            0.
                        },
                        0.,
                        size,
                        size,
                    ),
                );
                let b =
                    r(q.cx() - size * 0.5, q.cy() - size * 0.5 - 10., size, size).inset(delta.x);
                icon(&mut ui.paint, *app, b, now);
                let name = r(q.x, b.bottom() + 3., w, 21.);
                let size = (w / 5.5).clamp(10., 14.);
                center(
                    &mut ui.paint,
                    Rect {
                        y: name.y + 1.,
                        ..name
                    },
                    app.name(),
                    size,
                    INK,
                );
                center(&mut ui.paint, name, app.name(), size, WHITE);
                if input.tapped.is_some_and(|p| q.contains(p)) {
                    self.store.origin = Some(b);
                    *cmd = Action::New(*app)
                }
            }
            for j in 0..pages {
                let q = r(
                    a.cx() + (j as f32 - pages as f32 * 0.5) * 26.,
                    grid.bottom(),
                    26.,
                    31.,
                );
                ui.paint.tint(
                    r(q.cx() - 4., q.cy() - 4., 8., 8.),
                    4.,
                    WHITE,
                    if j == self.page { 255 } else { 100 },
                );
                if ui.clickable_at(q, |_, _, _| {}) {
                    self.slide = Some((progress / grid.w, ui.frame_time()));
                    self.page = j;
                    ui.request_redraw()
                }
            }
        } else {
            let width = (a.w * 0.285).clamp(260., 346.).min(a.w - 36.);
            let x = a.x + 32.;
            let y = a.y + 33.;
            if a.h > 202. {
                let clock = r(x, y, width, 154.);
                clock_face(&mut ui.paint, clock, now);
                if ui.clickable_at(clock, |_, _, _| {}) {
                    self.store.origin = Some(r(clock.cx() - 25., clock.cy() - 25., 50., 50.));
                    *cmd = Action::New(Clock)
                }
            }
            if a.h > 306. && week(ui, r(x, y + 173., width, 84.), now, solid) {
                *cmd = Action::New(Calendar)
            }
            if a.h > 450. {
                let q = r(x, y + 272., width, 106.);
                glass_panel(&mut ui.paint, q, solid);
                let items = self
                    .store
                    .data
                    .items
                    .iter()
                    .rev()
                    .filter(|i| i.kind == Kind::Task && !i.done && !i.deleted);
                let n = items.clone().count();
                title(
                    &mut ui.paint,
                    r(q.x + 22., q.y + 12., q.w - 70., 30.),
                    "提醒事项",
                    14.,
                    0xe8f3ff,
                );
                ui.paint.text(
                    r(q.right() - 66., q.y + 12., 42., 30.),
                    &n.to_string(),
                    Text::new(17., WHITE).right(),
                );
                let label = items
                    .filter_map(|i| i.text.lines().next())
                    .next()
                    .unwrap_or("今天的事项已完成");
                let circ = r(q.x + 22., q.y + 60., 18., 18.);
                ui.paint.outline(circ, 9., 2., 0xffddaf, 255);
                ui.paint.text(
                    r(q.x + 52., q.y + 53., q.w - 66., 32.),
                    label,
                    Text::new(16., WHITE),
                );
                if ui.clickable_at(q, |_, _, _| {}) {
                    self.store.origin = Some(circ);
                    *cmd = Action::New(Tasks)
                }
            }
            for (i, app) in [Files, Camera, Music, Moments, Trash]
                .into_iter()
                .enumerate()
            {
                let b = r(a.right() - 111., y + i as f32 * 103., 94., 86.);
                if b.bottom() < a.bottom()
                    && b.x > x + width
                    && let Some(icon) = tile(ui, b, app, now, true, 0)
                {
                    self.store.origin = Some(icon);
                    *cmd = Action::New(app)
                }
            }
        }
    }

    pub(super) fn bars(&mut self, ui: &mut Ui, l: Layout, now: Date, cmd: &mut Action) {
        let b = l.b;
        let solid = self.store.data.solid;
        if !l.mobile || !l.phone {
            let h = if l.mobile { 37. } else { 56. };
            let bar = r(b.x, b.y, b.w, h);
            if !l.mobile {
                let left = if b.w > 666. { 353. } else { 111. };
                ui.paint.liquid(
                    r(bar.x + 11., bar.y + 10., left, 38.),
                    19.,
                    0x192540,
                    if solid { 255 } else { 77 },
                );
                if b.w > 431. {
                    let right = if b.w > 824. { 382. } else { 245. };
                    ui.paint.liquid(
                        r(bar.right() - right - 10., bar.y + 10., right, 38.),
                        19.,
                        0x18273e,
                        if solid { 255 } else { 84 },
                    );
                }
            }
            let x = b.x + 25.;
            let y = bar.cy() - 16.;
            let right = bar.right() - if l.mobile { 12. } else { 140. };
            emblem(&mut ui.paint, x + 12., bar.cy(), 22., WHITE);
            title(&mut ui.paint, r(x + 32., y, 78., 32.), "Luma", 18., WHITE);
            if ui.clickable_at(r(x, y, 98., 32.), |_, _, _| {}) {
                *cmd = Action::Panel(Panel::Apps)
            }
            if right - x > 526. {
                for (i, (txt, op)) in [
                    ("应用", Action::Panel(Panel::Apps)),
                    ("文件", Action::New(Files)),
                    ("窗口", Action::Panel(Panel::Tasks)),
                    ("桌面", Action::Home),
                ]
                .into_iter()
                .enumerate()
                {
                    if link(ui, r(x + 102. + i as f32 * 58., y, 58., 32.), txt) {
                        *cmd = op
                    }
                }
            }
            if right - x > 225. {
                let size = if right - x > 665. { 196. } else { 62. };
                let text = if size > 100. {
                    format!("{}    {}", now.label(), now.time())
                } else {
                    now.time()
                };
                if link(ui, r(right - size, y, size, 32.), &text) {
                    *cmd = Action::New(Calendar)
                }
                let control = r(right - size - 42., y, 38., 32.);
                if ui.clickable_at(control, |p, hot, _| {
                    if hot {
                        p.tint(control, 15., WHITE, 45)
                    }
                    for i in 0..2 {
                        let cy = y + 11. + 10. * i as f32;
                        p.rounded(r(control.x + 9., cy - 1., 20., 2.), 1., WHITE);
                        p.circle(control.x + 14. + 10. * i as f32, cy, 3.7, WHITE);
                    }
                }) {
                    *cmd = Action::Panel(Panel::Control)
                }
            }
        }
        if l.phone {
            let nav = r(b.x + 10., b.bottom() - 46., b.w - 20., 44.);
            if self.front().is_none() || self.revealing_home(l) {
                let dock = r(b.x + 14., nav.y - 85., b.w - 28., 80.);
                glass_panel(&mut ui.paint, dock, solid);
                for (i, app) in [Files, Notes, Camera, Settings].into_iter().enumerate() {
                    if let Some(icon) = tile(
                        ui,
                        r(
                            dock.x + (i as f32) * dock.w / 4.,
                            dock.y,
                            dock.w / 4.,
                            dock.h,
                        ),
                        app,
                        now,
                        false,
                        2,
                    ) {
                        self.store.origin = Some(icon);
                        *cmd = Action::Dock(app)
                    }
                }
            }
            for (j, (label, op)) in [
                ("多任务", Action::Panel(Panel::Tasks)),
                ("主屏幕", Action::Home),
                ("应用", Action::Panel(Panel::Apps)),
            ]
            .into_iter()
            .enumerate()
            {
                let q = r(nav.x + nav.w / 3. * j as f32, nav.y, nav.w / 3., nav.h);
                if link(ui, q, label) {
                    *cmd = op
                }
            }
        } else {
            let (dock, q) = dock_cell(b);
            let step = q(0).w;
            let h = dock.h;
            shadow(&mut ui.paint, dock, 32.);
            ui.paint
                .liquid(dock, 34., 0xc4daff, if solid { 255 } else { 53 });
            let start = q(0);
            if ui.clickable_at(start, |p, hot, down| {
                let size = step
                    * if down {
                        0.59
                    } else if hot {
                        0.82
                    } else {
                        0.71
                    };
                p.smooth_rect(
                    r(start.cx() - size * 0.5, start.cy() - size * 0.5, size, size),
                    0.26 * size,
                    0x6153de,
                );
                emblem(p, start.cx(), start.cy(), size * 0.66, WHITE)
            }) {
                *cmd = Action::Panel(Panel::Apps)
            }
            for (i, app) in DOCK.iter().copied().enumerate() {
                let cell = q(i + 1);
                if let Some(icon) = tile(ui, cell, app, now, false, 1) {
                    self.store.origin = Some(icon);
                    *cmd = Action::Dock(app)
                }
                let n = self.tasks.iter().filter(|t| t.app == app).count().min(3);
                for j in 0..n {
                    ui.paint.circle(
                        cell.cx() + (j as f32 - (n as f32 - 1.) * 0.5) * 6.,
                        dock.bottom() - 5.,
                        2.,
                        WHITE,
                    )
                }
            }
            ui.paint
                .tint(r(q(9).x - 5., dock.y + 13., 1., h - 26.), 0., WHITE, 88);
            let task = q(10);
            if ui.clickable_at(task, |p, hot, _| {
                if hot {
                    p.tint(task.inset(5.), 14., WHITE, 44)
                }
                let d = step * 0.24;
                for i in [1., -1.] {
                    let z = r(
                        task.cx() - d + i * d * 0.25,
                        task.cy() - d * 0.78 - i * d * 0.2,
                        d * 2.,
                        d * 1.56,
                    );
                    p.framed(z, 5., WHITE, 0x5874ab);
                }
                if !self.tasks.is_empty() {
                    p.circle(task.cx() + d, task.cy() - d, 9., 0xec664c);
                    center(
                        p,
                        r(task.cx() + d - 9., task.cy() - d - 9., 18., 18.),
                        &self.tasks.len().to_string(),
                        11.,
                        WHITE,
                    )
                }
            }) {
                *cmd = Action::Panel(Panel::Tasks)
            }
        }
    }
    pub(super) fn panel_ui(&mut self, ui: &mut Ui, l: Layout, now: Date, cmd: &mut Action) {
        let b = l.b;
        let w = (b.w - 24.).min(680.);
        let h = (l.work.h - 12.).min(542.);
        let panel = r(b.cx() - w * 0.5, l.work.cy() - h * 0.5, w, h);
        let current = self.panel;
        if ui.clickable_at(b, |p, _, _| p.tint(b, 0., 0x04132c, 83)) {
            *cmd = Action::Panel(current)
        }
        ui.clickable_at(panel, |_, _, _| {});
        ui.paint.liquid(
            panel,
            28.,
            0x132740,
            if self.store.data.solid { 255 } else { 212 },
        );
        let a = panel.inset(14.);
        let label = match current {
            Panel::Tasks => "多任务",
            Panel::Control => "控制中心",
            Panel::Split(_) => "新分屏",
            Panel::Pair(_) => "选择已有窗口",
            _ => "启动台",
        };
        title(
            &mut ui.paint,
            r(a.x + 8., a.y, a.w - 50., 37.),
            label,
            19.,
            WHITE,
        );
        if link(ui, r(a.right() - 38., a.y, 38., 36.), "×") {
            *cmd = Action::Panel(current)
        }
        let mut grid = r(a.x, a.y + 52., a.w, a.h - 92.);
        let pages;
        if let Panel::Split(first) = current
            && self.tasks.len() > 1
            && link(ui, r(a.x + 90., a.y, 86., 36.), "已有窗口")
        {
            *cmd = Action::Panel(Panel::Pair(first))
        }
        let pairing = if let Panel::Pair(id) = current {
            Some(id)
        } else {
            None
        };
        if current == Panel::Tasks || pairing.is_some() {
            let rows = (grid.h / 60.).max(1.) as usize;
            pages = (self.tasks.len() - usize::from(pairing.is_some()))
                .div_ceil(rows)
                .max(1);
            self.search_page = self.search_page.min(pages - 1);
            if self.tasks.is_empty() {
                center(&mut ui.paint, grid, "没有打开的窗口", 16., WHITE)
            }
            for (i, t) in self
                .tasks
                .iter()
                .rev()
                .filter(|t| Some(t.id) != pairing)
                .skip(rows * self.search_page)
                .take(rows)
                .enumerate()
            {
                let q = r(grid.x, grid.y + 60. * i as f32, grid.w, 54.);
                ui.paint.tint(q, 17., WHITE, 29);
                icon(&mut ui.paint, t.app, r(q.x + 9., q.y + 8., 38., 38.), now);
                title(
                    &mut ui.paint,
                    r(q.x + 60., q.y, q.w - 155., q.h),
                    &format!(
                        "{}  #{} {}",
                        t.app.name(),
                        t.id,
                        if t.min { "· 已收起" } else { "" }
                    ),
                    14.,
                    WHITE,
                );
                if ui.clickable_at(q, |_, _, _| {}) {
                    self.store.origin = Some(r(q.x + 9., q.y + 8., 38., 38.));
                    *cmd = Action::Raise(t.id)
                }
                if pairing.is_some() {
                    center(
                        &mut ui.paint,
                        r(q.right() - 65., q.y, 60., q.h),
                        "选择",
                        14.,
                        WHITE,
                    );
                    continue;
                }
                if link(ui, r(q.right() - 92., q.y, 52., 54.), "分屏") {
                    *cmd = Action::Panel(Panel::Split(t.id));
                    break;
                }
                if link(ui, r(q.right() - 40., q.y, 40., 54.), "×") {
                    *cmd = Action::Close(t.id)
                }
            }
        } else if current == Panel::Control {
            for (j, (name, on)) in [
                ("深色模式", &mut self.store.data.dark),
                ("降低动效", &mut self.store.data.reduce),
                ("不透明面板", &mut self.store.data.solid),
                ("调暗壁纸", &mut self.store.data.night),
            ]
            .into_iter()
            .enumerate()
            {
                let h = (grid.h / 5.).min(65.);
                let q = r(grid.x, grid.y + j as f32 * h, grid.w, h - 4.);
                if button(
                    ui,
                    q,
                    &format!("{name}   {}", if *on { "开" } else { "关" }),
                    *on,
                ) {
                    *on = !*on;
                    self.store.dirty = true;
                    ui.request_redraw()
                }
            }
            return;
        } else {
            if !l.mobile
                && a.w > 460.
                && ui
                    .input_line(
                        r(a.right() - 266., a.y, 210., 36.),
                        &mut self.query,
                        "搜索应用",
                    )
                    .changed
            {
                self.search_page = 0
            }
            let cols = (grid.w / 74.).clamp(3., 6.) as usize;
            let rows = (grid.h / 80.).clamp(1., 4.) as usize;
            let n = rows * cols;
            let query = self.query.to_ascii_lowercase();
            let list = APPS.iter().filter(|t| {
                query.is_empty()
                    || t.name().contains(&query)
                    || t.id().to_lowercase().contains(&query)
            });
            pages = list.clone().count().div_ceil(n).max(1);
            self.search_page = self.search_page.min(pages - 1);
            grid.w /= cols as f32;
            grid.h /= rows as f32;
            for (i, &app) in list.skip(self.search_page * n).take(n).enumerate() {
                let cell = r(
                    grid.x + (i % cols) as f32 * grid.w,
                    grid.y + (i / cols) as f32 * grid.h,
                    grid.w,
                    grid.h,
                );
                if let Some(icon) = tile(ui, cell, app, now, true, 3) {
                    self.store.origin = Some(icon);
                    *cmd = Action::New(app)
                }
            }
        }
        if pages > 1 {
            for (j, txt) in ["上一页", "下一页"].iter().enumerate() {
                if link(
                    ui,
                    r(a.cx() - 110. + j as f32 * 145., a.bottom() - 34., 75., 35.),
                    txt,
                ) {
                    self.search_page =
                        (self.search_page + if j == 0 { pages - 1 } else { 1 }) % pages;
                    ui.request_redraw()
                }
            }
            center(
                &mut ui.paint,
                r(a.cx() - 34., a.bottom() - 34., 68., 35.),
                &format!("{} / {pages}", self.search_page + 1),
                13.,
                WHITE,
            )
        }
    }
    pub(super) fn keys(&mut self, ui: &mut Ui, b: Rect, id: u64, cmd: &mut Action) {
        let Some(t) = self.tasks.iter_mut().find(|w| w.id == id) else {
            return;
        };
        let w = b.w.min(520.);
        let h = b.h.min(292.);
        let q = r(b.cx() - w * 0.5, b.bottom() - h, w, h);
        if ui.clickable_at(b, |_, _, _| {}) {
            *cmd = Action::Raise(id)
        }
        glass_panel(&mut ui.paint, q, false);
        ui.clickable_at(q, |_, _, _| {});
        let text = &mut t.state.text;
        let s = text
            .chars()
            .rev()
            .take(40)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<String>();
        ui.paint.text(
            r(q.x + 14., q.y, q.w - 28., 42.),
            &s,
            Text::new(16., WHITE).right(),
        );
        let dh = (h - 50.) / 5.;
        for (i, row) in ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm.-@"]
            .into_iter()
            .enumerate()
        {
            let dw = (w - 10.) / row.len() as f32;
            for (j, c) in row.chars().enumerate() {
                if button(
                    ui,
                    r(q.x + 5. + dw * j as f32, q.y + 42. + dh * i as f32, dw, dh).inset(2.),
                    &c.to_string(),
                    false,
                ) {
                    text.push(c);
                    ui.request_redraw()
                }
            }
        }
        for (i, label) in ["删除", "空格", "换行", "完成"].iter().enumerate() {
            if button(
                ui,
                r(
                    q.x + 5. + (w - 10.) * i as f32 / 4.,
                    q.y + 42. + 4. * dh,
                    (w - 10.) / 4.,
                    dh,
                )
                .inset(2.),
                label,
                i == 3,
            ) {
                match i {
                    0 => {
                        text.pop();
                    }
                    1 => text.push(' '),
                    2 => text.push('\n'),
                    _ => *cmd = Action::Raise(id),
                }
                ui.request_redraw();
            }
        }
    }
}

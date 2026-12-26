mod calc;
mod library;
pub(super) mod media;
mod services;
mod time;
use super::*;
use App::*;

#[derive(Default)]
struct Toys {
    jelly: moments::JellyCube,
    drops: moments::MergeDrops,
    grid: moments::MagnetGrid,
    pad: moments::RipplePad,
    string: moments::ElasticString,
}
#[derive(Default)]
pub(super) struct State {
    pub text: String,
    pub(super) recipient: String,
    service: Option<Box<services::Service>>,
    media: Option<Box<media::Media>>,
    zoom: f32,
    pan: [f32; 2],
    breath: Option<Box<moments::BreathOrb>>,
    doc: u64,
    index: usize,
    offset: i32,
    choice: usize,
    calc: calc::Calculator,
    toggles: Option<Box<[moments::InkSwitch; 4]>>,
    hue: Option<Box<moments::HueOrbit>>,
    toys: Option<Box<Toys>>,
    steps: moments::OdometerStepper,
    started: Option<Instant>,
    elapsed: Duration,
    deadline: Option<Instant>,
    strokes: Vec<(Color, Vec<(f32, f32)>)>,
}
fn cell(a: Rect, i: usize, n: usize) -> Rect {
    let w = (a.w + 6.) / n as f32;
    r(a.x + i as f32 * w, a.y, w - 6., a.h)
}
fn tabs(ui: &mut Ui, b: Rect, labels: &[&str], index: &mut usize) {
    for (i, label) in labels.iter().enumerate() {
        if button(ui, cell(b, i, labels.len()), label, *index == i) {
            *index = i;
            ui.request_redraw()
        }
    }
}
#[allow(clippy::too_many_arguments)]
fn field(
    ui: &mut Ui,
    b: Rect,
    text: &mut String,
    mobile: bool,
    multi: bool,
    placeholder: &str,
    id: u64,
    cmd: &mut Action,
) -> bool {
    let t = ui.theme;
    ui.paint
        .smooth_rect(b, if multi { 17. } else { b.h * 0.5 }, t.surface);
    if mobile {
        if ui.clickable_at(b, |p, _, down| {
            if down {
                p.tint(b, 14., t.accent, 32)
            }
        }) {
            *cmd = Action::Edit(id)
        }
        let ink = if text.is_empty() { t.muted } else { t.text };
        let message = if text.is_empty() {
            placeholder
        } else {
            text.as_str()
        };
        if multi {
            let cols = ((b.w - 24.) / 15.).max(1.) as usize;
            let mut y = b.y + 8.;
            'lines: for line in message.lines() {
                let mut chars = line.chars().peekable();
                loop {
                    if y + 22. > b.bottom() {
                        break 'lines;
                    }
                    let run = chars.by_ref().take(cols).collect::<String>();
                    ui.paint
                        .text(r(b.x + 12., y, b.w - 24., 22.), &run, Text::new(15., ink));
                    y += 22.;
                    if chars.peek().is_none() {
                        break;
                    }
                }
            }
        } else {
            ui.paint.text(b.inset(9.), message, Text::new(15., ink))
        }
        false
    } else if multi {
        ui.input_multiline(b, text, placeholder).submitted
    } else {
        ui.input_line(b, text, placeholder).submitted
    }
}

impl State {
    pub fn new(app: App, doc: u64, data: &Data) -> Self {
        let mut s = Self {
            doc,
            ..Default::default()
        };
        if let Some(i) = data.item(doc) {
            s.text = i.text.clone();
            if matches!(i.kind, Kind::Mail | Kind::Message)
                && let Some((to, body)) = i.text.split_once('\n')
            {
                s.recipient = to.into();
                s.text = body.into();
            }
        }
        if app == Focus {
            s.steps.value = 25
        }
        if app == Timer {
            s.steps.value = 1
        }
        if app == Lights {
            s.offset = 0b101_010_101
        }
        if app == Terminal {
            s.calc.display = "help   ls   date   ps   open <应用名>".into()
        }
        s
    }
    pub fn tick(&mut self, ui: &mut Ui, store: &mut Store) {
        if let Some(end) = self.deadline {
            if let Some(delay) = end.checked_duration_since(ui.frame_time()) {
                ui.request_redraw_after(delay);
            } else {
                store.message = "计时结束".into();
                self.started = None;
                self.elapsed = Duration::ZERO;
                self.deadline = None;
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut Ui,
        b: Rect,
        app: App,
        id: u64,
        now: Date,
        store: &mut Store,
        cmd: &mut Action,
        mobile: bool,
        count: usize,
    ) {
        let t = ui.theme;
        let row = r(b.x, b.y, b.w, 34.);
        let bottom = r(b.x, b.bottom() - 34., b.w, 34.);
        let area = r(b.x, b.y + 42., b.w, b.h - 85.);
        match app {
            Web | Maps | Weather => self.service.get_or_insert_with(Default::default).show(
                ui,
                b,
                app,
                id,
                &mut self.text,
                mobile,
                cmd,
            ),
            Phone | Messages | Mail => self.comms(ui, b, app, id, store, cmd, mobile),
            Music | Video => self
                .media
                .get_or_insert_with(Default::default)
                .show(ui, b, app, store, id),
            Calc => self.calc.show(ui, b),
            Calendar | Clock | Focus | Timer | World => self.time(ui, b, app, now, id),
            Files | Trash | Notes | Contacts | Tasks | Journal | Reader | Camera | Photos
            | Sketch => self.library(ui, b, app, id, now, store, cmd, mobile),
            Settings => {
                let switches = self.toggles.get_or_insert_with(Default::default);
                let h = (b.h / 4.).min(80.);
                let data = &mut store.data;
                for (i, (name, target)) in [
                    ("深色模式", &mut data.dark),
                    ("降低动效", &mut data.reduce),
                    ("不透明面板", &mut data.solid),
                    ("调暗壁纸", &mut data.night),
                ]
                .into_iter()
                .enumerate()
                {
                    let q = r(b.x, b.y + h * i as f32, b.w, h - 3.);
                    if q.h > 43. {
                        let c = [0x5062ba, 0x178073, 0x9e61a2, 0xb37240][i];
                        let mark = r(q.x + 3., q.cy() - 16., 32., 32.);
                        ui.paint.smooth_rect(mark, 11., c);
                        let (x, y) = (mark.cx(), mark.cy());
                        match i {
                            0 => {
                                ui.paint.circle(x, y, 8., WHITE);
                                ui.paint.circle(x + 3., y - 3., 7., c)
                            }
                            1 => {
                                for j in [-1., 1.] {
                                    ui.paint.line(
                                        &[(x - 6., y + 4. * j), (x + 6., y + 4. * j)],
                                        2.,
                                        WHITE,
                                    );
                                    ui.paint.circle(x + j * 2., y + 4. * j, 3., WHITE)
                                }
                            }
                            2 => {
                                ui.paint.outline(mark.inset(8.), 5., 1.7, WHITE, 245);
                                ui.paint.circle(x, y, 4., WHITE)
                            }
                            _ => {
                                ui.paint.circle(x, y, 5., WHITE);
                                ui.paint.outline(mark.inset(7.), 9., 1., WHITE, 190)
                            }
                        }
                        if q.h > 61. && q.w > 272. {
                            let hints = [
                                "切换深浅配色",
                                "关闭过渡和回弹",
                                "用纯色代替折射",
                                "降低背景亮度",
                            ];
                            ui.paint.text(
                                r(q.x + 46., q.cy() + 2., q.w - 130., 20.),
                                hints[i],
                                Text::new(12., t.muted),
                            )
                        }
                    }
                    title(
                        &mut ui.paint,
                        r(
                            q.x + if q.h > 43. { 46. } else { 4. },
                            q.y - if q.h > 61. && q.w > 272. { 10. } else { 0. },
                            q.w - 118.,
                            q.h,
                        ),
                        name,
                        15.,
                        t.text,
                    );
                    let toggle = &mut switches[i];
                    toggle.on = *target;
                    if toggle.show(ui, r(q.right() - 102., q.y, 116., q.h)) {
                        *target = toggle.on;
                        store.dirty = true;
                        ui.request_redraw()
                    }
                }
            }
            ColorLab => {
                let hue = self.hue.get_or_insert_with(Default::default);
                hue.show(ui, r(b.x, b.y, b.w, b.h - 46.));
                let color = hue.color();
                if button(ui, cell(bottom, 0, 2), "保存色值", true) {
                    store.data.add(Kind::Note, format!("#{color:06X}"));
                    store.dirty = true;
                    store.message = "色值已存入备忘录".into()
                }
                let q = cell(bottom, 1, 2);
                ui.paint.rounded(q, 16., color);
                center(
                    &mut ui.paint,
                    q,
                    &format!("#{color:06X}"),
                    16.,
                    if (color >> 8) & 255 > 168 { INK } else { WHITE },
                )
            }
            Units => {
                tabs(ui, row, &["距离", "温度", "重量", "容量"], &mut self.choice);
                let a = r(b.x, b.y + 44., b.w, (b.h - 95.).min(46.));
                field(ui, a, &mut self.text, mobile, false, "输入数值", id, cmd);
                let (from, to, ratio, add) = [
                    ("km", "mi", 0.621371, 0.),
                    ("°C", "°F", 1.8, 32.),
                    ("kg", "lb", 2.20462, 0.),
                    ("L", "gal", 0.264172, 0.),
                ][self.choice];
                let rev = self.index == 1;
                let y = self
                    .text
                    .parse::<f64>()
                    .map(|x| {
                        if rev {
                            (x - add) / ratio
                        } else {
                            x * ratio + add
                        }
                    })
                    .unwrap_or(0.);
                center(
                    &mut ui.paint,
                    r(b.x, a.bottom(), b.w, bottom.y - a.bottom()),
                    &format!("{y:.4} {}", if rev { from } else { to }),
                    (b.w / 10.).min(35.),
                    t.accent,
                );
                let label = if rev {
                    format!("{to}  →  {from}")
                } else {
                    format!("{from}  →  {to}")
                };
                if button(ui, bottom, &label, true) {
                    self.index = 1 - self.index;
                    ui.request_redraw()
                }
            }
            Dice => {
                let h = (b.h - 44.).min(b.w).min(162.);
                let elapsed = self.started.map_or(1., |t| {
                    ui.frame_time().saturating_duration_since(t).as_secs_f32()
                });
                let mut k = 0.;
                let mut shown = self.index;
                if elapsed < 0.42 && ui.motion_mode() != MotionMode::Reduced {
                    k = (elapsed / 0.42 * std::f32::consts::PI).sin();
                    shown = (self.index + (elapsed * 24.) as usize) % 6;
                    ui.request_animation_frame()
                }
                let cy = b.y + (b.h - 40.) * 0.5 - h * k * 0.05;
                let h = h * (1. - 0.16 * k);
                let face = r(b.cx() - h * 0.5, cy - h * 0.5, h, h);
                ui.paint.smooth_rect(face, h * 0.23, 0xf74a67);
                for i in 0..9 {
                    if [16, 257, 273, 325, 341, 365][shown] & (1 << i) != 0 {
                        ui.paint.circle(
                            face.x + (1 + i % 3) as f32 * h / 4.,
                            face.y + (1 + i / 3) as f32 * h / 4.,
                            h * 0.074,
                            WHITE,
                        )
                    }
                }
                if button(ui, bottom, "掷骰子", true) {
                    self.started = Some(ui.frame_time());
                    self.index = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .subsec_nanos() as usize
                        % 6;
                    ui.request_redraw()
                }
            }
            Lights => {
                center(
                    &mut ui.paint,
                    row,
                    if self.offset == 511 {
                        "全部点亮！"
                    } else {
                        "点亮所有方格 · 同时翻转上下左右"
                    },
                    14.,
                    t.text,
                );
                let d = area.w.min(area.h) / 3.;
                for i in 0..9i32 {
                    let q = r(
                        area.cx() + (i % 3) as f32 * d - 1.5 * d,
                        area.cy() + (i / 3) as f32 * d - 1.5 * d,
                        d,
                        d,
                    );
                    if button(ui, q.inset(3.), "", self.offset & (1 << i) != 0) {
                        for j in 0..9i32 {
                            if (i % 3 - j % 3).abs() + (i / 3 - j / 3).abs() <= 1 {
                                self.offset ^= 1 << j
                            }
                        }
                        ui.request_redraw()
                    }
                }
                if button(ui, bottom, "重置", false) {
                    self.offset = 341;
                    ui.request_redraw()
                }
            }
            Monitor => {
                let mb = store.cache_bytes() as f32 / 1048576.;
                for (i, (name, value)) in [
                    ("应用窗口", format!("{count}")),
                    ("图片缓存", format!("{mb:.1} MiB")),
                    ("本地项目", format!("{}", store.data.items.len())),
                ]
                .into_iter()
                .enumerate()
                {
                    let h = ((b.h - 48.) / 3.).min(66.);
                    let q = r(b.x, b.y + h * i as f32, b.w, h);
                    let c = [BLUE, 0xb54770, 0x23816f][i];
                    ui.paint.circle(q.x + 8., q.cy(), 5., c);
                    title(
                        &mut ui.paint,
                        r(q.x + 24., q.y, q.w - 24., q.h),
                        name,
                        15.,
                        t.muted,
                    );
                    ui.paint
                        .text(q, &value, Text::new(18., t.text).bold().right());
                }
                if button(ui, bottom, "管理任务", true) {
                    *cmd = Action::Panel(Panel::Tasks)
                }
            }
            Terminal => {
                ui.paint
                    .smooth_rect(r(b.x, b.y, b.w, b.h - 43.), 14., 0x141c2d);
                title(
                    &mut ui.paint,
                    r(b.x + 16., b.y + 8., b.w - 32., 25.),
                    "Luma   /   本地终端",
                    13.,
                    0xb8c8e9,
                );
                for (i, line) in self
                    .calc
                    .display
                    .lines()
                    .take(((b.h - 84.) / 22.) as usize)
                    .enumerate()
                {
                    ui.paint.text(
                        r(b.x + 16., b.y + 38. + i as f32 * 22., b.w - 32., 22.),
                        line,
                        Text::new(14., 0x9befcd),
                    )
                }
                if field(
                    ui,
                    r(b.x, bottom.y, b.w - 66., 34.),
                    &mut self.text,
                    mobile,
                    false,
                    "help",
                    id,
                    cmd,
                ) || button(ui, r(b.right() - 60., bottom.y, 60., 34.), "执行", true)
                {
                    let input = self.text.trim();
                    self.calc.display = match input {
                        "ls" => store
                            .data
                            .items
                            .iter()
                            .filter(|i| !i.deleted)
                            .filter_map(|i| i.text.lines().next())
                            .collect::<Vec<_>>()
                            .join("\n"),
                        "date" => format!("{}  {}", now.label(), now.time()),
                        "ps" => format!("{count} 个窗口"),
                        "clear" => String::new(),
                        x if x.starts_with("open ") => {
                            if let Some(app) = APPS.iter().find(|a| {
                                a.id().eq_ignore_ascii_case(x[5..].trim())
                                    || a.name() == x[5..].trim()
                            }) {
                                *cmd = Action::New(*app);
                                format!("打开 {}", app.name())
                            } else {
                                "未找到应用".into()
                            }
                        }
                        _ => "Luma Shell\nhelp   ls   date   ps   clear\nopen Files   open 计算器"
                            .into(),
                    };
                    self.text.clear();
                    ui.request_redraw()
                }
            }
            Moments => {
                let toys = self.toys.get_or_insert_with(Default::default);
                tabs(
                    ui,
                    bottom,
                    &["磁吸", "果冻", "水滴", "波纹", "弹弦"],
                    &mut self.index,
                );
                let q = r(b.x, b.y, b.w, b.h - 45.);
                match self.index {
                    0 => {
                        toys.grid.show(ui, q);
                    }
                    1 => {
                        toys.jelly.show(ui, q);
                    }
                    2 => {
                        toys.drops.show(ui, q);
                    }
                    3 => {
                        toys.pad.show(ui, q);
                    }
                    _ => {
                        toys.string.show(ui, q);
                    }
                }
            }
        }
    }
}

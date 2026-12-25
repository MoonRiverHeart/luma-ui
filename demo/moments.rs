//! The same interactive catalog for the desktop and mobile example apps.
use luma_ui::{Event, Key, MotionMode, Rect as R, Text, Ui, mix, moments::*};
use std::time::{Duration, Instant};

macro_rules! collection {
    ($( $name:ident : $ty:ident, $title:literal, $hint:literal; )+) => {
        #[derive(Default)]
        struct Controls {$( $name:$ty, )+}
        #[derive(Clone,Copy)]
        #[repr(usize)]
        enum Study {$( $ty, )+}
        const ITEMS:&[(Study,&str,&str)]=&[$((Study::$ty,$title,$hint)),+];
    }
}
collection! {
    ink:InkSwitch,"墨滴开关","点击切换";
    dial:DetentDial,"刻度旋钮","绕圆心拖动";
    hold:HoldConfirm,"长按确认","按住 1.1 秒";
    step:OdometerStepper,"滚轮步进器","长按加速";
    tabs:LeafTabs,"翻页标签","切换时间范围";
    tide:TideProgress,"潮汐进度","点击增加 25%";
    magnet:MagnetGrid,"磁吸点阵","移动指针或手指";
    jelly:JellyCube,"果冻方块","拖动后松开";
    drops:MergeDrops,"融合水滴","拖向大水滴";
    ripple:RipplePad,"涟漪画板","长按蓄力";
    flower:BloomToggle,"花朵开关","点击开合";
    swipe:SwipeConfirm,"滑动确认","将圆钮拖到右端";
    refresh:PullRefresh,"下拉刷新","下拉列表后松开";
    string:ElasticString,"弹弦","拉动后松开";
    domino:DominoRow,"多米诺","点击推倒或复位";
    rocker:RockerSwitch,"翘板开关","点击翻转";
    wave:ScrubWave,"波形拖动","播放或拖动";
    snap:SnapGrid,"吸附网格","拖动或使用方向键";
    radial:RadialMenu,"扇形菜单","点击加号";
    track:StepTrack,"步骤条","前进或后退";
    orb:BreathOrb,"呼吸球","点击暂停或继续";
    copy:CopyButton,"复制按钮","复制项目地址";
    like:LikeBurst,"点赞爆发","点击点赞";
    plane:PaperPlane,"纸飞机发送","模拟发送";
    ring:DownloadRing,"下载进度环","再点取消模拟下载";
    code:CodeShake,"验证码输入","试试 2468";
    bell:BellToggle,"通知铃","点击切换";
    tasks:StrokeChecklist,"划线清单","点击完成";
    rating:PebbleRating,"石子评分","选择评分";
    notch:NotchSlider,"档位滑块","拖动调节";
    strength:StrengthMeter,"密码强度","仅输入测试字符";
    chips:ChipInput,"标签输入","回车添加，退格删除";
    plans:PlanPicker,"方案卡片","点击选择";
    hue:HueOrbit,"色轮","沿圆周选色";
    lamp:PullCordLamp,"拉绳灯","下拉绳子后松开";
    coin:FlipCoin,"抛硬币","点击抛起";
}
const GROUPS: [(&str, &str, usize); 7] = [
    ("基础控件", "基础", Study::InkSwitch as usize),
    ("图形交互", "图形", Study::MagnetGrid as usize),
    ("手势物理", "手势", Study::SwipeConfirm as usize),
    ("操作反馈", "反馈", Study::CopyButton as usize),
    ("表单输入", "表单", Study::StrokeChecklist as usize),
    ("多彩控件", "多彩", Study::HueOrbit as usize),
    ("加载动效", "加载", ITEMS.len()),
];
const TOTAL: usize = ITEMS.len() + Loader::ALL.len();
const TREND: [(&str, [f32; 7]); 4] = [
    ("日", [2., 6., 5., 8., 3., 6., 4.]),
    ("周", [2., 4., 3., 6., 8., 5., 7.]),
    ("月", [7., 3., 5., 3., 4., 6., 8.]),
    ("年", [5., 8., 6., 5., 3., 2., 4.]),
];

pub struct Gallery {
    pub dark: bool,
    controls: Controls,
    group: usize,
    page: usize,
    focused: Option<usize>,
    loading: LoaderClock,
    speed: usize,
    color: usize,
    size: usize,
    paused: bool,
    transfer: Option<Instant>,
    last_wave: Option<Instant>,
    samples: [f32; 45],
}
impl Default for Gallery {
    fn default() -> Self {
        let mut c = Controls::default();
        c.tide.value = 0.4;
        c.ink.on = true;
        c.dial.value = 6;
        c.step.value = 24;
        c.tabs.selected = 1;
        c.like.count = 128;
        c.rocker.on = true;
        c.tasks.checked[1] = true;
        c.notch.index = 2;
        c.plans.index = 1;
        c.rating.rating = 3;
        c.flower.on = true;
        c.snap.cell = [2, 1];
        c.track.step = 1;
        c.wave.position = 0.34;
        c.chips.tags = vec!["Rust".into(), "Luma".into()];
        c.hue.selected = 9;
        Self {
            dark: false,
            controls: c,
            group: 0,
            page: 0,
            focused: None,
            loading: LoaderClock::default(),
            speed: 1,
            color: 0,
            size: 1,
            paused: false,
            transfer: None,
            last_wave: None,
            samples: std::array::from_fn(|i| {
                let v = i as f32;
                (0.26 + 0.52 * (v * 0.32).sin().abs()) * (0.79 + 0.32 * (v * 1.83).sin())
            }),
        }
    }
}
impl Gallery {
    pub fn draw_toolbar(&mut self, ui: &mut Ui, bar: R) {
        let t = ui.theme;
        let compact = bar.w < 430.;
        let slot = if compact {
            (bar.w * 0.23).min(70.)
        } else {
            84.
        };
        let at = |i: f32| R::new(bar.right() - slot * i, bar.cy() - 16., slot - 5., 32.);
        let label = R::new(bar.x, bar.y, bar.w - slot * 3. - 3., bar.h);
        let title = if compact {
            "动效图鉴"
        } else {
            "Luma Moments"
        };
        ui.paint.text(
            label,
            title,
            ui.style().heading(
                if compact {
                    (label.w / 4.5).clamp(12., 18.)
                } else {
                    21.
                },
                t.text,
            ),
        );
        let high = ui.motion_mode() == MotionMode::Expressive;
        if button(ui, at(3.), "高动效", high) {
            ui.set_motion_mode(if high {
                MotionMode::Standard
            } else {
                MotionMode::Expressive
            });
        }
        ui.style_button(at(2.));
        if button(ui, at(1.), if self.dark { "浅色" } else { "深色" }, false) {
            self.dark = !self.dark;
        }
    }
    fn exhibit(&mut self, ui: &mut Ui, id: usize, r: R, phase: f32) {
        if id >= ITEMS.len() {
            let loader = Loader::ALL[id - ITEMS.len()];
            let t = ui.theme;
            let ink = [t.accent, t.text, 0x408e84, 0x8482d0][self.color];
            let size = r.w.min(r.h) * [0.53, 0.73, 0.94][self.size];
            loader.draw(
                ui,
                R::new(r.cx() - size / 2., r.cy() - size / 2., size, size),
                phase,
                ink,
            );
            return;
        }
        let c = &mut self.controls;
        let now = ui.frame_time();
        match ITEMS[id].0 {
            Study::InkSwitch => {
                c.ink.show(ui, r);
            }
            Study::DetentDial => {
                c.dial.show(ui, r);
            }
            Study::HoldConfirm => {
                c.hold.show(ui, r);
            }
            Study::OdometerStepper => {
                c.step.show(ui, r);
            }
            Study::LeafTabs => {
                c.tabs.show(ui, r, &TREND);
            }
            Study::TideProgress => {
                c.tide.show(ui, r);
            }
            Study::MagnetGrid => c.magnet.show(ui, r),
            Study::JellyCube => c.jelly.show(ui, r),
            Study::MergeDrops => {
                c.drops.show(ui, r);
            }
            Study::RipplePad => {
                c.ripple.show(ui, r);
            }
            Study::BloomToggle => {
                c.flower.show(ui, r);
            }
            Study::SwipeConfirm => {
                c.swipe.show(ui, r);
            }
            Study::PullRefresh => {
                c.refresh.show(ui, r);
            }
            Study::ElasticString => c.string.show(ui, r),
            Study::DominoRow => {
                c.domino.show(ui, r);
            }
            Study::RockerSwitch => {
                c.rocker.show(ui, r);
            }
            Study::ScrubWave => {
                let dt = self
                    .last_wave
                    .replace(now)
                    .map_or(0., |prev| now.duration_since(prev).as_secs_f32());
                c.wave.show(ui, r, &self.samples);
                if c.wave.playing {
                    c.wave.position = (c.wave.position + dt.min(0.1) / 12.).fract();
                    ui.request_animation_frame();
                }
            }
            Study::SnapGrid => {
                c.snap.show(ui, r);
            }
            Study::RadialMenu => {
                c.radial.show(ui, r, ["存储", "分享", "标记", "编辑"]);
            }
            Study::StepTrack => {
                c.track.show(ui, r);
            }
            Study::BreathOrb => {
                c.orb.show(ui, r);
            }
            Study::CopyButton => {
                c.copy
                    .show(ui, r, "https://github.com/MoonRiverHeart/luma-ui");
            }
            Study::LikeBurst => {
                c.like.show(ui, r);
            }
            Study::PaperPlane => {
                c.plane.show(ui, r);
            }
            Study::DownloadRing => {
                if let Some(time) = self.transfer {
                    let p = (now.duration_since(time).as_secs_f32() / 3.).min(1.);
                    c.ring.progress = Some(p);
                    if p < 1. {
                        ui.request_animation_frame();
                    } else {
                        self.transfer = None;
                    }
                }
                match c.ring.show(ui, r) {
                    Some(TransferAction::Start) => self.transfer = Some(now),
                    Some(TransferAction::Cancel) => self.transfer = None,
                    None => {}
                }
            }
            Study::CodeShake => {
                c.code.show(ui, r, |text| text == "2468");
            }
            Study::BellToggle => {
                c.bell.show(ui, r);
            }
            Study::StrokeChecklist => {
                c.tasks
                    .show(ui, r, ["绘制控件草图", "调试交互动效", "检查触控手感"]);
            }
            Study::PebbleRating => {
                c.rating.show(ui, r);
            }
            Study::NotchSlider => {
                c.notch.show(ui, r);
            }
            Study::StrengthMeter => {
                c.strength.show(ui, r);
            }
            Study::ChipInput => {
                c.chips.show(ui, r);
            }
            Study::PlanPicker => {
                c.plans
                    .show(ui, r, [("基础", "¥ 0"), ("进阶", "¥ 18"), ("团队", "¥ 48")]);
            }
            Study::HueOrbit => {
                c.hue.show(ui, r);
            }
            Study::PullCordLamp => {
                c.lamp.show(ui, r);
            }
            Study::FlipCoin => {
                c.coin.show(ui, r);
            }
        }
    }
    fn entry(&mut self, id: usize) -> Option<&mut Entry> {
        let c = &mut self.controls;
        Some(match ITEMS.get(id)?.0 {
            Study::CodeShake => &mut c.code.entry,
            Study::ChipInput => &mut c.chips.entry,
            Study::StrengthMeter => &mut c.strength.entry,
            _ => return None,
        })
    }
    fn loader_options(&mut self, ui: &mut Ui, r: R) -> f32 {
        let t = ui.theme;
        let w = (r.w / 4.).min(106.);
        let slot = |i: f32| R::new(r.cx() + (i - 2.) * w + 2., r.cy() - 16., w - 4., 32.);
        if button(
            ui,
            slot(0.),
            ["原色", "墨色", "松绿", "紫藤"][self.color],
            false,
        ) {
            self.color = (self.color + 1) % 4;
        }
        if button(ui, slot(1.), ["小号", "中号", "大号"][self.size], false) {
            self.size = (self.size + 1) % 3;
        }
        if button(
            ui,
            slot(2.),
            ["0.5×", "1×", "1.5×", "2×"][self.speed],
            false,
        ) {
            self.speed = (self.speed + 1) % 4;
        }
        let still = ui.motion_mode() == MotionMode::Reduced;
        if button(
            ui,
            slot(3.),
            if still {
                "静止"
            } else if self.paused {
                "继续"
            } else {
                "暂停"
            },
            self.paused,
        ) && !still
        {
            self.paused = !self.paused;
        }
        if r.w > 680. {
            ui.paint.text(r, "加载预览", Text::new(14., t.muted).bold());
        }
        let period = if self.paused {
            0
        } else {
            [4000, 2000, 1333, 1000][self.speed]
        };
        self.loading.phase(ui, Duration::from_millis(period))
    }
    pub fn show(&mut self, ui: &mut Ui, bounds: R, mobile: bool) {
        if bounds.h < 110. || bounds.w < 200. {
            return;
        }
        let t = ui.theme;
        let width = bounds.w.min(1136.);
        let margin = if mobile { 0. } else { 24. };
        let b = R::new(bounds.cx() - width / 2., bounds.y, width, bounds.h).inset(margin);
        let wide = b.w >= 880.;
        let bar = R::new(b.x, b.y, b.w, if wide { 66. } else { 38. });
        if wide {
            ui.paint
                .text(bar, "动效图鉴", ui.style().heading(26., t.text));
            let badge = R::new(b.x + 122., bar.cy() - 13., 42., 26.);
            ui.paint.rounded(badge, 13., mix(t.surface, t.accent, 0.13));
            ui.paint.text(
                badge,
                &TOTAL.to_string(),
                Text::new(14., t.accent).bold().center(),
            );
            let reset = R::new(b.right() - 75., bar.cy() - 17., 75., 34.);
            if button(ui, reset, "重置", false) {
                let (group, page, focus) = (self.group, self.page, self.focused);
                *self = Self {
                    dark: self.dark,
                    group,
                    page,
                    focused: focus,
                    ..Default::default()
                };
                ui.request_redraw();
            }
        }
        let tabs = if wide {
            R::new(b.x + 186., bar.cy() - 21., b.w - 285., 42.)
        } else {
            bar
        };
        let pitch = tabs.w / GROUPS.len() as f32;
        ui.paint.control(tabs, 10., t.soft);
        let mut next = None;
        for (i, (title, short, _)) in GROUPS.iter().enumerate() {
            let slot = R::new(
                tabs.x + i as f32 * pitch + 2.,
                tabs.y + 3.,
                pitch - 4.,
                tabs.h - 6.,
            );
            let selected = self.group == i;
            if ui.clickable_at(slot, |p, hot, _| {
                if selected || hot {
                    p.control(slot, 8., if selected { t.text } else { t.surface });
                }
                p.text(
                    slot,
                    if pitch < 75. { short } else { title },
                    Text::new(
                        if pitch < 46. { 12. } else { 14. },
                        if selected { t.surface } else { t.muted },
                    )
                    .bold()
                    .center(),
                );
            }) {
                next = Some(i);
            }
        }
        if let Some(group) = next {
            self.group = group;
            self.page = 0;
            self.focused = None;
            ui.reset_page_motion();
            ui.request_redraw();
        }
        let loaders = self.group == GROUPS.len() - 1;
        let mut top = bar.bottom() + if wide { 16. } else { 9. };
        let phase = if loaders {
            let options = R::new(b.x, top, b.w, 34.);
            top += if wide { 47. } else { 41. };
            self.loader_options(ui, options)
        } else {
            0.
        };
        let start = GROUPS[self.group].2;
        let end = GROUPS.get(self.group + 1).map_or(TOTAL, |g| g.2);
        let count = end - start;
        let gap = if wide { 18. } else { 10. };
        let available = b.bottom() - top;
        let cols = if loaders {
            if wide {
                6
            } else if b.w >= 520. {
                4
            } else {
                3
            }
        } else if wide {
            3
        } else if b.w >= 510. {
            2
        } else {
            1
        };
        let rows = if loaders {
            if available > 428. {
                3
            } else if available > 309. {
                2
            } else {
                1
            }
        } else if available > 435. {
            2
        } else {
            1
        };
        let per = cols * rows;
        let pages = count.div_ceil(per);
        self.page = self.page.min(pages - 1);
        let pager = pages > 1 || self.focused.is_some();
        let nav_h = if pager {
            if available > 230. { 47. } else { 36. }
        } else {
            0.
        };
        let mut main = R::new(b.x, top, b.w, (available - nav_h).max(1.));
        if let Some(id) = self.focused
            && mobile
            && let Some(field) = self.entry(id)
        {
            let h = (main.h * 0.46).min(199.);
            let kb = R::new(main.x, main.bottom() - h, main.w, h);
            main.h -= h + 6.;
            keyboard(ui, kb, field, matches!(ITEMS[id].0, Study::CodeShake));
        }
        let (from, to, nx, ny) = if let Some(id) = self.focused {
            (id, id + 1, 1, 1)
        } else {
            let first = start + self.page * per;
            let last = end.min(first + per);
            (
                first,
                last,
                cols.min(last - first),
                (last - first).div_ceil(cols),
            )
        };
        let w = (main.w - gap * (nx - 1) as f32) / nx as f32;
        let h = (main.h - gap * (ny - 1) as f32) / ny as f32;
        let mut open = None;
        for (index, id) in (from..to).enumerate() {
            let x = main.x + (index % nx) as f32 * (w + gap);
            let y = main.y + (index / nx) as f32 * (h + gap);
            let card = R::new(x, y, w, h);
            ui.paint.panel(card, t);
            let (title, hint) = if loaders {
                (Loader::ALL[id - ITEMS.len()].title(), "")
            } else {
                (ITEMS[id].1, ITEMS[id].2)
            };
            let compact = loaders || h < 156.;
            let pad = if compact {
                6.
            } else if wide {
                21.
            } else {
                15.
            };
            let label_h = if compact { 27. } else { 46. };
            let label = R::new(
                x + pad,
                card.bottom() - label_h,
                w - 2. * pad,
                label_h - if compact { 3. } else { 7. },
            );
            let expand = R::new(card.right() - 41., y + 5., 36., 34.);
            let focused = self.focused.is_some();
            let heading = Text::new(if compact { 13. } else { 16. }, t.text).bold();
            if compact {
                if ui.clickable_at(label, |p, over, _| {
                    p.text(
                        label,
                        title,
                        if over {
                            Text::new(13., t.accent).bold().center()
                        } else {
                            heading.center()
                        },
                    );
                }) {
                    open = Some(id);
                }
            } else {
                ui.paint.text(label, title, heading);
                ui.paint.text(label, hint, Text::new(13., t.muted).right());
                let number = R::new(x + pad, y + 8., 55., 27.);
                ui.paint.text(
                    number,
                    &format!("{:02}", id + 1),
                    Text::new(13., t.muted).bold(),
                );
                if ui.clickable_at(expand, |p, hot, _| {
                    let (x, y) = (expand.cx(), expand.cy());
                    if hot {
                        p.circle(x, y, 16., t.soft);
                    }
                    for dir in [1., -1.] {
                        let (a, b) = if focused { (1., 7.) } else { (7., 1.) };
                        p.line(
                            &[
                                (x + dir * b, y - dir * a),
                                (x + dir * a, y - dir * a),
                                (x + dir * a, y - dir * b),
                            ],
                            1.6,
                            t.muted,
                        );
                    }
                    p.line(&[(x - 6., y + 6.), (x + 6., y - 6.)], 1.6, t.muted);
                }) {
                    open = Some(id);
                }
            }
            let upper = if compact { 3. } else { 32. };
            let stage_h = (h - label_h - upper - 4.).clamp(1., if focused { 300. } else { 190. });
            let stage = R::new(
                x + 8.,
                y + upper + (h - upper - label_h - stage_h) / 2.,
                w - 16.,
                stage_h,
            );
            self.exhibit(ui, id, stage, phase);
            if mobile && !focused && self.entry(id).is_some_and(|e| e.focused) {
                open = Some(id);
            }
        }
        if pager {
            let nav = R::new(b.x, b.bottom() - nav_h + 4., b.w, nav_h - 4.);
            let spread = nav.w.min(302.);
            let btn = |i: f32| {
                R::new(
                    nav.cx() - spread * 0.5 + i * (spread - 56.),
                    nav.cy() - 16.,
                    56.,
                    32.,
                )
            };
            let mut shift = 0;
            if button(ui, btn(0.), "‹", false) {
                shift = -1;
            }
            if button(ui, btn(1.), "›", false) {
                shift = 1;
            }
            if let Some(id) = self.focused {
                let close = R::new(nav.cx() - 56., nav.cy() - 16., 112., 32.);
                if button(ui, close, "返回图鉴", true) || ui.shortcut(Key::Escape) {
                    open = Some(id);
                }
                if shift != 0 {
                    self.focused = Some(
                        start + ((id - start) as isize + shift).rem_euclid(count as isize) as usize,
                    );
                }
            } else {
                for i in 0..pages {
                    ui.paint.circle(
                        nav.cx() + (i as f32 - (pages - 1) as f32 / 2.) * 16.,
                        nav.cy(),
                        if i == self.page { 4.5 } else { 3. },
                        if i == self.page { t.accent } else { t.border },
                    );
                }
                if shift != 0 {
                    self.page = (self.page as isize + shift).rem_euclid(pages as isize) as usize;
                }
            }
            if shift != 0 {
                ui.reset_page_motion();
                ui.request_redraw();
            }
        }
        if let Some(id) = open {
            self.focused = if self.focused.is_some() {
                self.page = (id - start) / per;
                None
            } else {
                Some(id)
            };
            ui.reset_page_motion();
            ui.request_redraw();
        }
    }
}
fn button(ui: &mut Ui, r: R, label: &str, selected: bool) -> bool {
    let t = ui.theme;
    let clicked = ui.clickable_at(r, |p, hot, down| {
        let bg = if selected {
            t.text
        } else if down {
            t.border
        } else if hot {
            t.surface
        } else {
            t.soft
        };
        p.control(r, 8., bg);
        let ink = if selected { t.surface } else { t.text };
        let (x, y) = (r.cx(), r.cy());
        // The compact mobile font intentionally omits several symbol glyphs.
        match label {
            "‹" | "›" => {
                let dx = if label == "‹" { 3. } else { -3. };
                p.line(
                    &[(x + dx, y - 5.5), (x - dx, y), (x + dx, y + 5.5)],
                    2.,
                    ink,
                );
            }
            "←" => {
                p.line(&[(x - 1., y - 5.), (x - 6., y), (x - 1., y + 5.)], 1.8, ink);
                p.line(&[(x - 6., y), (x + 6., y)], 1.8, ink);
            }
            "✓" => p.line(&[(x - 6., y), (x - 2., y + 4.), (x + 6., y - 4.)], 2., ink),
            _ => p.text(r, label, Text::new(13., ink).bold().center()),
        }
    });
    if clicked {
        ui.request_redraw();
    }
    clicked
}
// Shared on-screen keys for the touch-only demo hosts.
fn keyboard(ui: &mut Ui, b: R, field: &mut Entry, numeric: bool) {
    let rows: &[&str] = if numeric {
        &["123", "456", "789", "←0✓"]
    } else {
        &["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm!←✓"]
    };
    let height = b.h / rows.len() as f32;
    for (i, row) in rows.iter().enumerate() {
        let pitch = b.w / row.chars().count() as f32;
        for (j, ch) in row.chars().enumerate() {
            let slot = R::new(
                b.x + j as f32 * pitch + 1.5,
                b.y + i as f32 * height + 1.5,
                pitch - 3.,
                height - 3.,
            );
            if button(ui, slot, &ch.to_string(), ch == '✓') {
                field.send(match ch {
                    '←' => Event::Key(Key::Backspace),
                    '✓' => Event::Key(Key::Enter),
                    _ => Event::Text(ch.to_string()),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use luma_ui::{Context, Pixmap};

    #[test]
    fn gallery_renders_all_studies() {
        assert_eq!(TOTAL, 54);
        let mut gallery = Gallery::default();
        let mut context = Context::default();
        context.set_motion_mode(MotionMode::Reduced);
        let mut pix = Pixmap::new(1120, 742).unwrap();
        for group in 0..GROUPS.len() {
            gallery.group = group;
            context.render(&mut pix, 1., |ui| {
                ui.dark_mode(group % 2 == 1);
                ui.clear(ui.theme.background);
                gallery.show(ui, ui.bounds(), false);
            });
            if group == 2 {
                gallery.page = 1;
                context.render(&mut pix, 1., |ui| gallery.show(ui, ui.bounds(), false));
                gallery.page = 0;
            }
        }
    }

    #[test]
    fn touch_catalog_pages_focus_and_return() {
        use luma_ui::TouchPhase::{End, Start};
        let mut gallery = Gallery::default();
        let mut context = Context::default();
        context.set_motion_mode(MotionMode::Reduced);
        let mut pix = Pixmap::new(360, 600).unwrap();
        let mut tap = |g: &mut Gallery, x, y| {
            for phase in [Start, End] {
                context.event(Event::Touch { id: 1, phase, x, y });
            }
            for _ in 0..2 {
                context.render(&mut pix, 1., |ui| g.show(ui, ui.bounds(), true));
            }
        };
        tap(&mut gallery, 0., 0.);
        tap(&mut gallery, 330., 20.);
        assert_eq!(gallery.group, 6);
        tap(&mut gallery, 303., 578.);
        assert_eq!(gallery.page, 1);
        tap(&mut gallery, 54., 223.);
        assert_eq!(gallery.focused, Some(ITEMS.len() + 9));
        tap(&mut gallery, 303., 578.);
        assert_eq!(gallery.focused, Some(ITEMS.len() + 10));
        tap(&mut gallery, 180., 578.);
        assert!(gallery.focused.is_none());
        assert_eq!(gallery.page, 1);
    }
}

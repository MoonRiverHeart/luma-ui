//! Adaptive desktop shared by the native hosts. A task owns its state for
//! its whole lifetime. Rotation only changes the layout of visible tasks.
mod apps;
mod home;
mod icons;
mod store;
mod transition;
use apps::State;
pub use apps::media::Player;
use icons::*;
pub use icons::{APPS, App};
use luma_ui::{Color, Key, MotionMode, Painter, Pixmap, Rect, Text, Ui, mix, moments};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use store::*;
use transition::{Anchor, Flight};
const WHITE: Color = 0xffffff;
const BLUE: Color = 0x465add;
const INK: Color = 0x17223b;
fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w, h)
}
fn center(p: &mut Painter, b: Rect, s: &str, size: f32, c: Color) {
    p.text(b, s, Text::new(size, c).center())
}
fn title(p: &mut Painter, b: Rect, s: &str, size: f32, c: Color) {
    p.text(b, s, Text::new(size, c).bold())
}
fn button(ui: &mut Ui, b: Rect, label: &str, accent: bool) -> bool {
    let t = ui.theme;
    ui.pressable_at(b, |p, b, hot, down| {
        let c = if accent { t.accent } else { t.soft };
        let face = mix(mix(c, t.accent, hot * 0.16), t.text, down * 0.13);
        p.rounded(b, b.h * 0.5, face);
        let ink = if accent { WHITE } else { t.text };
        let label = match label {
            "−" => "-",
            "±" => "+/-",
            "⌫" => "删除",
            "‹" => "<",
            "›" => ">",
            "✓" => "完成",
            "○" => "待办",
            _ => label,
        };
        if label == "÷" {
            let (x, y) = (b.cx(), b.cy());
            p.line(&[(x - 6., y), (x + 6., y)], 1.7, ink);
            for d in [5., -5.] {
                p.circle(x, y + d, 1.4, ink)
            }
        } else {
            center(
                p,
                b,
                label,
                14f32
                    .min(b.h * 0.58)
                    .min(b.w / (label.chars().count() as f32)),
                ink,
            )
        }
    })
}
fn shadow(p: &mut Painter, b: Rect, rad: f32) {
    for spread in [9., 5., 2.] {
        let mut q = b.inset(-spread);
        q.y += 4.;
        p.outline(
            q,
            rad + spread,
            4.,
            0x04122d,
            if spread > 6. { 12 } else { 23 },
        );
    }
}
#[derive(Clone, Copy, Default, PartialEq)]
enum Mode {
    #[default]
    Float,
    Full,
    Left,
    Right,
}
// Interpolate a sparse pointer stream for at most one input period. A
// high-rate device still moves the window to its raw target immediately.
#[derive(Default)]
struct DragMotion {
    last_input: Option<Instant>,
    segment: Option<(Instant, Rect, Duration)>,
}
impl DragMotion {
    fn sample(&mut self, now: Instant, old: Rect, target: Rect, moved: bool) -> Rect {
        if moved {
            let interval = self
                .last_input
                .replace(now)
                .map(|last| now.saturating_duration_since(last))
                .unwrap_or_default();
            self.segment =
                if (Duration::from_millis(12)..Duration::from_millis(70)).contains(&interval) {
                    Some((now, old, interval.min(Duration::from_millis(34))))
                } else {
                    None
                };
        }
        let Some((from, start, duration)) = self.segment else {
            return target;
        };
        let f = (now.saturating_duration_since(from).as_secs_f32() + 1. / 120.)
            / duration.as_secs_f32();
        if f >= 1. {
            self.segment = None;
            return target;
        }
        r(
            start.x + (target.x - start.x) * f,
            start.y + (target.y - start.y) * f,
            start.w + (target.w - start.w) * f,
            start.h + (target.h - start.h) * f,
        )
    }
}
struct Task {
    drag_motion: DragMotion,
    id: u64,
    app: App,
    area: Rect,
    mode: Mode,
    min: bool,
    state: State,
    origin: Option<Anchor>,
    start: Option<Rect>,
    previous: Option<Layout>,
    closing: bool,
    last_layout: Option<(Mode, bool, Rect)>,
    transition: Option<Box<Flight>>,
}
#[derive(Default, Clone, Copy, PartialEq)]
enum Panel {
    #[default]
    None,
    Apps,
    Tasks,
    Control,
    Split(u64),
    Pair(u64),
}
enum Action {
    New(App),
    Dock(App),
    Open(App, u64),
    Raise(u64),
    Close(u64),
    Min(u64),
    Expand(u64),
    Panel(Panel),
    Home,
    Edit(u64),
    Recipient(u64),
    None,
}
#[derive(Clone, Copy)]
struct Layout {
    b: Rect,
    work: Rect,
    phone: bool,
    mobile: bool,
}
impl Layout {
    fn new(b: Rect, mobile: bool) -> Self {
        let phone = b.h > b.w;
        let top = if mobile {
            if phone { 4. } else { 38. }
        } else {
            58.
        };
        let bottom = if phone {
            48.
        } else if b.h < 540. {
            60.
        } else {
            96.
        };
        Self {
            b,
            work: r(b.x + 6., b.y + top + 4., b.w - 12., b.h - top - bottom - 6.),
            phone,
            mobile,
        }
    }
    fn pair(self, ratio: f32) -> (Rect, Rect, Rect) {
        let a = self.work;
        if self.phone {
            let y = a.y + a.h * ratio;
            (
                r(a.x, a.y, a.w, y - a.y - 7.),
                r(a.x, y + 7., a.w, a.bottom() - y - 7.),
                r(a.x, y - 10., a.w, 20.),
            )
        } else {
            let x = a.x + a.w * ratio;
            (
                r(a.x, a.y, x - a.x - 7., a.h),
                r(x + 7., a.y, a.right() - x - 7., a.h),
                r(x - 10., a.y, 20., a.h),
            )
        }
    }
}
fn clamp_window(mut b: Rect, a: Rect) -> Rect {
    b.w = b.w.max(286.).min(a.w);
    b.h = b.h.max(246.).min(a.h);
    b.x = b.x.max(a.x).min(a.right() - b.w);
    b.y = b.y.max(a.y).min(a.bottom() - b.h);
    b
}

pub struct Desktop {
    pub(super) store: Store,
    tasks: Vec<Task>,
    serial: u64,
    screen: Option<Rect>,
    split: Option<[u64; 2]>,
    ratio: f32,
    panel: Panel,
    query: String,
    page: usize,
    wallpaper_zoom: f32,
    backdrop: Option<(u64, luma_ui::DragBackdrop)>,
    swipe: f32,
    slide: Option<(f32, Instant)>,
    search_page: usize,
    toast: Option<(String, Instant)>,
    keyboard: Option<u64>,
    editing: Option<u64>,
    address: bool,
}
impl Desktop {
    pub fn new(root: Option<PathBuf>) -> Self {
        Self {
            store: Store::new(root),
            tasks: vec![],
            serial: 0,
            screen: None,
            split: None,
            ratio: 0.5,
            panel: Panel::None,
            query: String::new(),
            page: 0,
            wallpaper_zoom: 1.,
            backdrop: None,
            swipe: 0.,
            slide: None,
            search_page: 0,
            toast: None,
            keyboard: None,
            editing: None,
            address: false,
        }
    }
    pub fn import(&mut self, p: Pixmap) {
        if let Some(id) = self.store.add_photo(p) {
            self.act(Action::Open(App::Photos, id));
            self.store.save();
        }
    }
    #[allow(dead_code)] // Mobile host callback.
    pub fn finish_edit(&mut self, text: &str) {
        if let Some(id) = self.editing.take()
            && let Some(t) = self.tasks.iter_mut().find(|t| t.id == id)
        {
            if self.address {
                t.state.recipient = text.into()
            } else {
                t.state.text = text.into()
            }
        }
    }
    pub fn take_intent(&mut self) -> Option<String> {
        self.store.intent.take()
    }
    pub fn take_image_request(&mut self) -> i32 {
        std::mem::take(&mut self.store.image_request)
    }
    pub fn release_images(&mut self) {
        self.backdrop = None;
        for w in &mut self.tasks {
            if let Some(m) = &mut w.transition {
                m.release();
            }
        }
        self.store.release()
    }
    pub fn open(&mut self, a: App) {
        self.act(Action::New(a))
    }
    pub fn split_last(&mut self) {
        if let [.., x, y] = self.tasks.as_slice() {
            self.split = Some([x.id, y.id])
        }
    }
    #[allow(dead_code)]
    pub fn front_bounds(&self) -> Option<Rect> {
        self.tasks
            .iter()
            .rev()
            .find(|t| !t.min)?
            .last_layout
            .map(|v| v.2)
    }
    fn front(&self) -> Option<u64> {
        self.tasks.iter().rev().find(|w| !w.min).map(|w| w.id)
    }
    fn raise(&mut self, id: u64) {
        if let Some(i) = self.tasks.iter().position(|t| t.id == id) {
            let mut task = self.tasks.remove(i);
            if task.min && task.transition.is_none() {
                task.start = self.store.origin.take();
                task.last_layout = None;
                task.previous = None;
            }
            task.closing = false;
            task.min = false;
            self.tasks.push(task);
        }
    }
    fn act(&mut self, action: Action) {
        let panel = self.panel;
        self.panel = Panel::None;
        self.keyboard = None;
        match action {
            Action::Panel(p) => {
                if let Panel::Split(id) = p {
                    self.raise(id)
                }
                if p != panel {
                    self.panel = p
                }
                self.search_page = 0;
                self.query.clear();
            }
            Action::Home => {
                let hide = self.front().is_some();
                for w in &mut self.tasks {
                    w.min = hide || w.closing
                }
            }
            Action::New(app) | Action::Open(app, _) => {
                let doc = if let Action::Open(_, id) = action {
                    id
                } else {
                    0
                };
                self.serial += 1;
                self.tasks.push(Task {
                    drag_motion: DragMotion::default(),
                    id: self.serial,
                    app,
                    mode: Mode::Float,
                    min: false,
                    area: Rect::default(),
                    state: State::new(app, doc, &self.store.data),
                    origin: self
                        .store
                        .origin
                        .zip(self.screen)
                        .map(|(icon, b)| Anchor::new(icon, b)),
                    start: self.store.origin.take(),
                    previous: None,
                    closing: false,
                    last_layout: None,
                    transition: None,
                });
                if let Panel::Split(_) = panel {
                    self.split_last();
                    self.ratio = 0.5;
                }
            }
            Action::Dock(a) => {
                if let Some(w) = self.tasks.iter().rev().find(|w| w.app == a) {
                    self.act(if self.front() == Some(w.id) {
                        Action::Min(w.id)
                    } else {
                        Action::Raise(w.id)
                    });
                } else {
                    self.open(a)
                }
            }
            Action::Raise(id) if matches!(panel, Panel::Pair(_)) => {
                if let Panel::Pair(first) = panel
                    && id != first
                {
                    self.raise(first);
                    self.raise(id);
                    self.split = Some([first, id]);
                    self.ratio = 0.5;
                }
            }
            Action::Raise(id) => {
                if self.split.is_some_and(|s| s.contains(&id)) {
                    for other in self.split.unwrap() {
                        self.raise(other)
                    }
                }
                self.raise(id)
            }
            Action::Close(id) | Action::Min(id) | Action::Expand(id) => {
                if self.split.is_some_and(|s| s.contains(&id)) {
                    self.split = None
                }
                if matches!(action, Action::Close(_)) {
                    if let Some(w) = self.tasks.iter_mut().find(|w| w.id == id)
                        && !self.store.data.reduce
                        && w.last_layout.is_some()
                    {
                        w.min = true;
                        w.closing = true;
                    } else {
                        self.tasks.retain(|w| w.id != id)
                    }
                } else if let Some(w) = self.tasks.iter_mut().find(|w| w.id == id) {
                    if matches!(action, Action::Min(_)) {
                        w.min = true;
                        if let Some((icon, screen)) = self.store.origin.zip(self.screen) {
                            w.origin = Some(Anchor::new(icon, screen))
                        }
                    } else {
                        w.mode = if w.mode == Mode::Full {
                            Mode::Float
                        } else {
                            Mode::Full
                        };
                        self.raise(id)
                    }
                }
            }
            Action::Edit(id) | Action::Recipient(id) => {
                self.address = matches!(action, Action::Recipient(_));
                if let Some(t) = self.tasks.iter().find(|t| t.id == id) {
                    let draft = if self.address {
                        &t.state.recipient
                    } else {
                        &t.state.text
                    };
                    if draft.len() < 4091 {
                        self.editing = Some(id);
                        self.store.intent = Some(format!("edit:{draft}"));
                    } else {
                        self.keyboard = Some(id)
                    }
                }
            }
            Action::None => {}
        }
    }
    pub fn show(&mut self, ui: &mut Ui, mobile: bool) {
        let now = Date::now();
        let clock = ui.frame_time();
        ui.request_redraw_after(Duration::from_secs((60 - now.sec).max(1) as u64));
        ui.set_motion_mode(if self.store.data.reduce {
            MotionMode::Reduced
        } else {
            MotionMode::Expressive
        });
        ui.dark_mode(self.store.data.dark);
        let canvas = ui.canvas_input(ui.bounds());
        if canvas.zoom != 0. {
            self.wallpaper_zoom = (self.wallpaper_zoom * canvas.zoom.exp()).clamp(1., 3.);
        }
        if self.front().is_none() && ui.shortcut(Key::Home) {
            self.wallpaper_zoom = 1.
        }

        // Neutral glass palette; accents belong to the active application.
        let t = &mut ui.theme;
        if self.store.data.dark {
            t.text = 0xf2f5ff;
            t.muted = 0xb3c2dc;
            t.surface = 0x293044;
            t.soft = 0x374257;
            t.border = 0x46546a;
        } else {
            t.text = 0x18253b;
            t.muted = 0x586782;
            t.surface = 0xffffff;
            t.soft = 0xe7eef8;
            t.border = 0xd3deec;
        }
        t.accent = BLUE;
        let b = if mobile {
            ui.content_bounds()
        } else {
            ui.bounds()
        };
        if b.w < 150. || b.h < 160. {
            return;
        }
        let l = Layout::new(b, mobile);
        self.screen = Some(b);
        self.store.origin = None;
        let mut cmd = Action::None;
        if ui.shortcut(Key::Escape) {
            if self.panel != Panel::None || self.keyboard.is_some() {
                self.act(Action::None)
            } else if let Some(id) = self.front() {
                self.act(Action::Min(id))
            }
            ui.request_redraw();
        }
        let front = self.front();
        let split = self
            .split
            .filter(|s| front.is_some_and(|id| s.contains(&id)));
        let covered = split.is_some() || self.tasks.iter().any(|w| !w.min && w.mode == Mode::Full);
        let frozen = self.backdrop.as_ref().is_some_and(|(id, layer)| {
            Some(*id) == front
                && self.panel == Panel::None
                && split.is_none()
                && ui.restore_backdrop(layer)
        });
        if !frozen {
            self.backdrop = None;
            self.store.background(ui, self.wallpaper_zoom);
        }
        let reveal = self.revealing_home(l);
        if !frozen && (front.is_none() || (!l.phone && !covered) || reveal) {
            self.home(ui, l, now, &mut cmd)
        }
        if !frozen {
            self.bars(ui, l, now, &mut cmd);
        }
        let mut pair = l.pair(self.ratio);
        if split.is_some() {
            let input = ui.canvas_input(pair.2);
            let (pan, length, min) = if l.phone {
                (input.pan[1], l.work.h, 190.)
            } else {
                (input.pan[0], l.work.w, 252.)
            };
            let limit = (min / length).min(0.5);
            self.ratio = (self.ratio + pan / length).clamp(limit, 1. - limit);
            pair = l.pair(self.ratio);
        }
        let mut start = 0;
        for (i, w) in self.tasks.iter_mut().enumerate() {
            w.state.tick(ui, &mut self.store);
            if !w.min
                && split.is_none()
                && (w.mode == Mode::Full || l.phone)
                && (!reveal || Some(w.id) != front)
            {
                start = i
            }
        }
        // Once a full window covers its siblings, release their transient layers.
        for w in &mut self.tasks[..start] {
            w.transition = None;
            if w.min {
                w.last_layout = None;
                w.previous = None
            }
        }
        let visible = |w: &Task| {
            if w.min {
                w.last_layout.is_some()
            } else {
                split.is_none_or(|s| s.contains(&w.id))
            }
        };
        if !self.tasks[start..]
            .iter()
            .any(|w| visible(w) && w.app == App::Photos)
        {
            self.store.trim_photos();
        }
        let count = self.tasks.len();
        // A show-desktop gesture can animate many instances at once.
        let simultaneous = self.tasks[start..]
            .iter()
            .filter(|w| visible(w) && (w.min || w.changing(l, split.is_some())))
            .count()
            .max(1);
        let layer_pixels = (4_200_000. / simultaneous as f32).min(2_100_000.);
        for w in self.tasks.iter_mut().skip(start) {
            if !visible(w) || (frozen && front != Some(w.id)) {
                continue;
            }
            let float = split.is_none() && !l.phone && w.mode == Mode::Float;
            if w.area.w == 0. && !l.phone {
                let (width, height) = match w.app {
                    App::Calc => (338., 488.),
                    App::Photos | App::Sketch => (670., 508.),
                    App::Files | App::Calendar | App::Notes => (500., 420.),
                    _ => (408., 410.),
                };
                let offset = ((w.id - 1) % 6) as f32 * 24.;
                let dx = if l.work.w > 960. {
                    if w.id % 2 == 1 {
                        -l.work.w * 0.14
                    } else {
                        l.work.w * 0.205
                    }
                } else {
                    offset - 44.
                };
                w.area = r(
                    l.work.cx() - width * 0.5 + dx,
                    l.work.cy() - height * 0.5 + offset - 44.,
                    width,
                    height,
                );
            }
            let mut area = if let Some(ids) = split {
                if ids[0] == w.id { pair.0 } else { pair.1 }
            } else if l.phone {
                l.work
            } else {
                match w.mode {
                    Mode::Left => pair.0,
                    Mode::Right => pair.1,
                    Mode::Full => l.work,
                    Mode::Float => {
                        w.area = clamp_window(w.area, l.work);
                        w.area
                    }
                }
            };
            let active = front == Some(w.id) || split.is_some();
            let former = w.last_layout.map_or(area, |v| v.2);
            let was_moving = w.transition.is_some();
            let moving = w.advance(l, split.is_some(), area, clock, self.store.data.reduce);
            if moving {
                w.draw_transition(
                    ui,
                    now,
                    &mut self.store,
                    mobile,
                    count,
                    &mut cmd,
                    layer_pixels,
                );
                ui.request_animation_frame();
                continue;
            }
            if was_moving {
                ui.request_redraw()
            }
            if w.min {
                w.last_layout = None;
                w.previous = None;
                ui.request_redraw();
                continue;
            }
            if area.h < 48. || area.w < 80. {
                continue;
            }
            if float
                && active
                && !frozen
                && !ui.paint.is_resizing()
                && ui.canvas_press().is_some_and(|p| {
                    r(area.x, area.y, area.w, 46.).contains(p)
                        || r(area.right() - 22., area.bottom() - 22., 24., 24.).contains(p)
                })
            {
                self.backdrop = Some((w.id, ui.capture_backdrop()));
            }
            let mut resizing = false;
            let mut sizing = false;
            if float {
                let resize = ui.canvas_input(r(area.right() - 22., area.bottom() - 22., 24., 24.));
                sizing = resize.held;
                resizing = resize.pan != [0., 0.];
                if resizing {
                    w.area.w = (w.area.w + resize.pan[0]).min(l.work.right() - w.area.x);
                    w.area.h = (w.area.h + resize.pan[1]).min(l.work.bottom() - w.area.y);
                    w.area = clamp_window(w.area, l.work);
                    area = w.area;
                }
            }
            ui.clickable_at(r(area.x, area.y, area.w, area.h - 22.), |_, _, _| {});
            ui.clickable_at(
                r(area.x, area.bottom() - 22., area.w - 22., 22.),
                |_, _, _| {},
            );
            let header = r(area.x, area.y, area.w, 46.);
            let drag = ui.canvas_input(header);
            if drag.tapped.is_some() && !active {
                cmd = Action::Raise(w.id)
            }
            if !l.phone && split.is_none() && drag.pan != [0., 0.] {
                if w.mode != Mode::Float {
                    w.mode = Mode::Float;
                    w.area.x = drag.drag_position.unwrap_or([area.cx(), 0.])[0] - w.area.w * 0.5;
                    w.area.y = area.y;
                }
                w.area.x += drag.pan[0];
                w.area.y += drag.pan[1];
                w.area = clamp_window(w.area, l.work);
                area = w.area;
                w.transition = None;
            }
            if float && !self.store.data.reduce && (sizing || drag.held) {
                area = w
                    .drag_motion
                    .sample(clock, former, area, resizing || drag.pan != [0., 0.]);
                if w.drag_motion.segment.is_some() {
                    ui.request_animation_frame()
                }
            } else {
                w.drag_motion = DragMotion::default()
            }
            let drawn_mode = w.mode;
            if drag.released && !l.phone && split.is_none() && drag.tapped.is_none() {
                if let Some([x, y]) = drag.drag_position {
                    w.mode = if y < l.work.y + 6. {
                        Mode::Full
                    } else if x < l.work.x + 12. {
                        Mode::Left
                    } else if x > l.work.right() - 12. {
                        Mode::Right
                    } else {
                        Mode::Float
                    };
                }
                cmd = Action::Raise(w.id);
            }
            if !self.store.data.solid && !l.phone && split.is_none() {
                shadow(&mut ui.paint, area, 26.);
            }
            let face = if self.store.data.dark {
                0x182139
            } else {
                0xf5f8ff
            };
            if self.store.data.solid {
                ui.paint.tint(area, 26., face, 255)
            } else {
                ui.paint.liquid_frame(area, 26., face)
            }
            w.last_layout = Some((drawn_mode, split.is_some(), area));
            ui.fixed_layout(|ui| {
                w.draw_content(
                    ui,
                    area,
                    active,
                    l.phone,
                    l.phone && split.is_none(),
                    now,
                    &mut self.store,
                    &mut cmd,
                    mobile,
                    count,
                )
            });
            let body = r(area.x + 17., area.y + 51., area.w - 34., area.h - 68.);
            if !active && ui.clickable_at(body, |_, _, _| {}) {
                cmd = Action::Raise(w.id)
            }
            ui.paint.outline(
                area,
                26.,
                if active { 1.25 } else { 0.8 },
                WHITE,
                if active { 210 } else { 108 },
            );
            ui.paint.outline(area.inset(-1.), 27., 1., INK, 65);
            if float {
                let x = area.right() - 23.;
                let y = area.bottom() - 23.;
                for d in [6., 10.] {
                    ui.paint.line(
                        &[(x + 5., y + 5. + d), (x + 5. + d, y + 5.)],
                        1.5,
                        ui.theme.muted,
                    )
                }
            }
        }
        self.tasks.retain(|w| !w.closing || w.last_layout.is_some());
        ui.theme.accent = BLUE;
        if split.is_some() {
            let g = pair.2;
            let (w, h) = if l.phone { (52., 5.) } else { (5., 52.) };
            ui.paint
                .rounded(r(g.cx() - w * 0.5, g.cy() - h * 0.5, w, h), 3., WHITE);
        }

        if self.panel != Panel::None {
            self.panel_ui(ui, l, now, &mut cmd)
        }
        if let Some(id) = self.keyboard {
            self.keys(ui, b, id, &mut cmd)
        }
        if !matches!(cmd, Action::None) {
            self.act(cmd);
            ui.request_redraw()
        }
        self.store.save();
        if !self.store.message.is_empty() {
            self.toast = Some((
                std::mem::take(&mut self.store.message),
                clock + Duration::from_secs(3),
            ))
        }
        if let Some((msg, until)) = &self.toast {
            if *until > clock {
                ui.request_redraw_after(*until - clock);
                let w = (b.w - 26.).min(320.);
                let q = r(b.cx() - w * 0.5, l.work.y + 8., w, 44.);
                ui.paint.liquid(q, 22., INK, 200);
                center(&mut ui.paint, q, msg, 14., WHITE)
            } else {
                self.toast = None
            }
        }
    }
}

impl Task {
    #[allow(clippy::too_many_arguments)]
    fn draw_content(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        active: bool,
        phone: bool,
        full: bool,
        now: Date,
        store: &mut Store,
        cmd: &mut Action,
        mobile: bool,
        count: usize,
    ) {
        let w = self;
        let header = r(area.x, area.y, area.w, 46.);

        let text = ui.theme.text;
        let accent = match w.app {
            App::Calc => 0xdd6727,
            App::Calendar | App::Focus | App::Timer => 0xd85535,
            App::World | App::Clock | App::Tasks | App::Contacts | App::Messages => 0x08786e,
            App::Notes | App::Journal | App::Reader => 0xa85927,
            App::Photos | App::Sketch | App::Music | App::ColorLab => 0xb43868,
            _ => BLUE,
        };
        ui.theme.accent = accent;
        let controls = if full { 2 } else { 3 };
        let pitch = (area.w * 0.083).clamp(21., 29.);
        for j in 0..controls {
            let q = r(header.x + 10. + pitch * j as f32, header.y + 6., pitch, 38.);
            let c = [0xfb6c65, 0xf8b748, 0x44c79c][j];
            if ui.pressable_at(q, |p, z, h, d| {
                let size = 6.2 + h * 2. - d * 1.1;
                p.circle(
                    z.cx(),
                    z.cy(),
                    size,
                    if active || h > 0.1 { c } else { 0xb6bfcd },
                );
                if h > 0.1 || d > 0.1 {
                    let (x, y) = (z.cx(), z.cy());
                    if j == 0 {
                        for k in [-3., 3.] {
                            p.line(&[(x - 3., y - k), (x + 3., y + k)], 1.4, INK)
                        }
                    } else {
                        p.line(&[(x - 3., y), (x + 3., y)], 1.5, INK);
                        if j == 2 {
                            p.line(&[(x, y - 3.), (x, y + 3.)], 1.5, INK)
                        }
                    }
                }
            }) {
                *cmd = match j {
                    0 => Action::Close(w.id),
                    1 => Action::Min(w.id),
                    _ => Action::Expand(w.id),
                }
            }
        }
        let center_area = r(
            header.x + 10. + controls as f32 * pitch,
            header.y + 3.,
            header.w - 99. - controls as f32 * pitch,
            44.,
        );
        ui.paint.text(
            center_area,
            w.app.name(),
            Text::new(15., text).bold().center(),
        );
        let group = r(header.right() - 83., header.y + 9., 72., 32.);
        ui.paint.tint(group, 19., ui.theme.surface, 178);
        for j in 0..2 {
            let q = r(group.x + 36. * j as f32, group.y - 3., 36., 38.);
            if ui.pressable_at(q, |p, z, h, d| {
                let (x, y) = (z.cx(), z.cy());
                let c = mix(text, accent, h);
                if h > 0.01 {
                    p.tint(z.inset(3.), 18., accent, (34. * h) as u8)
                }
                if j == 0 {
                    p.line(&[(x - 6., y), (x + 6., y)], 1.75, c);
                    p.line(&[(x, y - 6.), (x, y + 6.)], 1.75, c)
                } else {
                    let k = 2. * h - d;
                    p.outline(r(x - 8., y - 6.5, 16., 13.), 3., 1.6, c, 255);
                    if phone {
                        p.line(&[(x - 6., y + k), (x + 6., y + k)], 1.6, c)
                    } else {
                        p.line(&[(x + k, y - 5.), (x + k, y + 5.)], 1.6, c)
                    }
                }
            }) {
                *cmd = if j == 0 {
                    {
                        store.origin = Some(q);
                        Action::New(w.app)
                    }
                } else {
                    Action::Panel(Panel::Split(w.id))
                }
            }
        }
        let body = r(area.x + 17., area.y + 51., area.w - 34., area.h - 68.);
        if body.w >= 145. && body.h >= 88. {
            w.state
                .show(ui, body, w.app, w.id, now, store, cmd, mobile, count);
        } else {
            center(
                &mut ui.paint,
                body,
                "拖动分隔条调整空间",
                12.,
                ui.theme.muted,
            )
        }
    }
}

#[cfg(test)]
mod tests;

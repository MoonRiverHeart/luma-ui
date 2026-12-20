mod board;
mod transcript;
use super::{
    App, Page, Turn, cloud,
    icons::{self, Icon, icon},
    scene,
    session::{Engine, Identity, limit},
    team,
};
use luma_ui::{
    Color, Key, Rect as R, Text, Theme, Ui, mix,
    rich::{self, Grid, Mono, RichText, Style},
};
use std::time::Duration;

const SIDE: f32 = 230.;
const RED: Color = 0xd44c59;

fn palette(dark: bool) -> Theme {
    if dark {
        Theme {
            surface: 0x171821,
            background: 0x1e1f2a,
            border: 0x323443,
            soft: 0x2c2c40,
            accent: 0xb3a5ff,
            ..Theme::DARK
        }
    } else {
        Theme {
            surface: 0xffffff,
            background: 0xf7f8fc,
            border: 0xe6e7ef,
            soft: 0xedeafa,
            accent: 0x604ede,
            text: 0x202133,
            muted: 0x74778e,
            ..Theme::LIGHT
        }
    }
}

fn label(ui: &mut Ui, r: R, s: &str, size: f32, color: Color) {
    ui.paint.text(r, s, Text::new(size, color));
}

fn button(ui: &mut Ui, r: R, glyph: Icon, title: &str, primary: bool) -> bool {
    let t = ui.theme;
    let style = Text::new(14., if primary { t.on_accent() } else { t.muted });
    let w = if title.is_empty() {
        0.
    } else {
        ui.paint.measure(title, style) + 8.
    };
    ui.clickable(r, |p, h, d| {
        let color = if primary {
            let bg = if matches!(glyph, Icon::Stop) {
                RED
            } else {
                t.accent
            };
            p.control(
                r,
                10.,
                mix(
                    bg,
                    t.pressed,
                    if h && d {
                        0.25
                    } else if h {
                        0.13
                    } else {
                        0.
                    },
                ),
            );
            t.on_accent()
        } else if h {
            p.control(r, 8., if d { t.border } else { t.soft });
            t.accent
        } else {
            t.muted
        };
        let x = r.cx() - w / 2.;
        icon(p, glyph, x, r.cy(), color);
        p.text(R::new(x + 16., r.y, w, r.h), title, Text::new(14., color));
    })
}

fn divider(ui: &mut Ui, x: f32, y: f32, w: f32) {
    ui.paint.rounded(R::new(x, y, w, 1.), 0., ui.theme.border);
}

#[derive(Default)]
enum Action {
    #[default]
    None,
    Page(Page),
    New,
    Folder,
    Board,
    BoardTab(usize),
    Approve,
    Search,
    Switch(bool),
    Select(usize),
    Engine(Engine),
    Lead(usize),
    SaveProfiles,
    Examples,
    ReloadProfiles,
    Fill(String),
    Start,
    Cancel,
    Copy(String),
    AddNote,
    EditNote(Option<std::ops::Range<usize>>),
    Expand(usize),
    Member(usize, usize),
}

impl App {
    pub fn show(&mut self, ui: &mut Ui) {
        if self.job.is_none()
            && let Some(dir) = ui.dropped_files().iter().find(|p| p.is_dir())
        {
            match Self::new(dir.clone()) {
                Ok(mut next) => {
                    next.dark = self.dark;
                    *self = next;
                }
                Err(e) => self.message = e.to_string(),
            }
        }
        let t = if ui.style() == luma_ui::Style::CLASSIC {
            palette(self.dark)
        } else {
            let base = ui.style().theme(self.dark);
            Theme {
                background: luma_ui::mix(base.background, base.soft, 0.42),
                ..base
            }
        };
        ui.theme = t;
        ui.clear(if ui.style() == luma_ui::Style::CLASSIC {
            t.surface
        } else {
            ui.style().theme(self.dark).background
        });
        let bounds = ui.content_bounds();
        let panel = self.view.board && self.has_board();
        let side = if panel && bounds.w < 1080. { 0. } else { SIDE };
        let width = if panel { board::WIDTH } else { 0. };
        let main = R::new(side, bounds.y, bounds.w - side - width, bounds.h);
        let w = (main.w - if panel { 42. } else { 80. }).min(726.);
        let area = R::new(main.cx() - w / 2., main.y + 72., w, main.h - 112.);
        let mut action = Action::None;

        // Keep fixed navigation before variable controls (roster, transcript, search results).
        if side > 0. {
            self.sidebar(ui, &mut action);
        }
        match self.view.page {
            Page::Main => {
                let home = self.current().turns.is_empty();
                let y = if home {
                    area.cy() + 36.
                } else {
                    area.bottom() - 112.
                };
                // A short local command fits in a single row. Keep engine, permission
                // and approval details visible for all other modes.
                let compact = home
                    && self.engine == Engine::Local
                    && self.job.is_none()
                    && ui.style().control_radius.is_some()
                    && !self.draft.contains('\n')
                    && ui.paint.measure(&self.draft, Text::new(15., t.text)) < area.w - 255.;
                let box_area = R::new(area.x, y, area.w, if compact { 72. } else { 112. });
                self.composer(ui, box_area, &mut action);
                if home {
                    self.welcome(ui, box_area, &mut action);
                } else {
                    self.transcript(
                        ui,
                        R::new(area.x, area.y + 9., area.w, y - area.y - 34.),
                        &mut action,
                    );
                }
            }
            Page::Models => self.model_info(ui, area, &mut action),
            Page::Document => self.notes(ui, area, &mut action),
        }
        self.header(ui, main, &mut action);
        if side > 0. {
            self.history(ui, bounds.h, &mut action);
        }
        if panel {
            self.board(
                ui,
                R::new(main.right(), main.y, width, bounds.h),
                &mut action,
            );
        }
        let r = R::new(area.x, bounds.bottom() - 37., w, 31.);
        if !self.message.is_empty() {
            if ui.clickable(r, |p, h, _| {
                p.text(
                    r,
                    &self.message,
                    Text::new(13., if h { t.text } else { t.accent }).center(),
                )
            }) {
                self.message.clear();
            }
        } else if self.view.selection.range().is_empty()
            && self.view.page == Page::Main
            && self.chat()
            && !self.current().turns.is_empty()
        {
            ui.paint.text(
                r,
                if self.engine == Engine::Local {
                    "当前使用本地工具。要继续模型对话，请在左侧选择模型或 Codex CLI。"
                } else {
                    "将向所选服务发送当前消息、上下文文档和最近五轮模型对话"
                },
                Text::new(12., t.muted).center(),
            );
        } else if self.view.selection.range().is_empty() && self.view.page == Page::Main {
            ui.paint.text(
                r,
                "Enter 发送  ·  Shift + Enter 换行",
                Text::new(12., t.muted).center(),
            );
        }
        if !matches!(action, Action::None) {
            ui.request_redraw();
            if let Err(e) = self.apply(action) {
                self.message = e.to_string();
            }
        }
        // Resolve the click against the button that was actually on screen. A
        // finishing job must not turn a pending Stop click into a new submission.
        if self.job.is_some() {
            self.poll();
            if self.job.is_some() {
                ui.request_redraw_after(Duration::from_millis(65));
            } else {
                ui.request_redraw();
            }
        }
    }

    fn apply(&mut self, action: Action) -> std::io::Result<()> {
        if let Some(job) = &self.job {
            match action {
                Action::Cancel => job.cancel(),
                Action::Expand(_)
                | Action::Member(..)
                | Action::Copy(_)
                | Action::Board
                | Action::BoardTab(_)
                | Action::Approve
                | Action::Search => {}
                _ => {
                    self.message = "请先停止当前任务或等待完成".into();
                    return Ok(());
                }
            }
        }
        self.message.clear();
        if !matches!(action, Action::Copy(_)) {
            self.view.selection.clear();
        }
        match action {
            Action::None | Action::Cancel => {}
            Action::Board => {
                self.view.board = !self.view.board;
                self.view.first = usize::MAX;
            }
            Action::BoardTab(i) => {
                self.view.board_top = 0;
                self.view.board_tab = i;
            }
            Action::Approve => {
                if self.awaiting_approval()
                    && let Some(tx) = self.job.as_mut().and_then(|j| j.approval.take())
                {
                    let _ = tx.send(());
                }
            }
            Action::Folder => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_directory(&self.root)
                    .pick_folder()
                    && path != self.root
                {
                    let mut app = Self::new(path)?;
                    app.dark = self.dark;
                    *self = app;
                }
            }
            Action::Search => {
                self.view.searching = !self.view.searching;
                self.view.search.clear();
                self.view.history_top = 0;
            }
            Action::Page(page) => {
                if page == Page::Document {
                    self.reload()?;
                }
                self.view.page = page;
                self.view.first = if page == Page::Main { usize::MAX } else { 0 };
            }
            Action::New => self.open(None, self.chat()),
            Action::Select(index) => self.open(Some(index), false),
            Action::Switch(chat) => {
                if chat != self.chat() {
                    let existing = self.sessions.iter().position(|s| s.chat == chat);
                    self.open(existing, chat);
                }
                self.view.page = Page::Main;
            }
            Action::Engine(engine) => {
                self.engine = engine;
                self.view.page = Page::Main;
            }
            Action::Lead(index) => {
                self.lead = index;
                self.message = format!("{} 参与组队时将担任组长", cloud::NAMES[index]);
            }
            Action::SaveProfiles => self.save_profiles()?,
            Action::Examples => self.view.profiles = Identity::examples(),
            Action::ReloadProfiles => {
                self.identities = self.store.identities(&self.model_keys)?;
                self.view.profiles.clone_from(&self.identities);
            }
            Action::Fill(s) => self.draft = s,
            Action::Start => self.start()?,
            Action::Copy(value) => self.copy(value),
            Action::AddNote => self.save_note()?,
            Action::EditNote(range) => {
                self.view.note = range
                    .clone()
                    .map(|r| self.document[r].to_owned())
                    .unwrap_or_default();
                self.view.editing = range;
            }
            Action::Expand(index) => {
                self.view.expanded =
                    if self.view.expanded == Some(index) && self.view.member.is_none() {
                        None
                    } else {
                        Some(index)
                    };
                self.view.member = None;
            }
            Action::Member(index, member) => {
                if self.view.expanded == Some(index) && self.view.member == Some(member) {
                    self.view.expanded = None;
                    self.view.member = None;
                } else {
                    self.view.expanded = Some(index);
                    self.view.member = Some(member);
                }
            }
        }
        Ok(())
    }

    fn header(&mut self, ui: &mut Ui, main: R, action: &mut Action) {
        let t = ui.theme;
        divider(ui, main.x, main.y + 63., main.w);
        for (i, (glyph, name)) in [(Icon::Tasks, "任务模式"), (Icon::Chat, "长对话")]
            .into_iter()
            .enumerate()
        {
            let chat = i == 1;
            let active = self.chat() == chat && self.view.page != Page::Models;
            let x = main.x + 26. + 107. * i as f32;
            let r = R::new(x, main.y + 10., 99., 44.);
            if ui.clickable(r, |p, h, _| {
                let c = if active {
                    t.accent
                } else if h {
                    t.text
                } else {
                    t.muted
                };
                icon(p, glyph, x + 16., r.cy(), c);
                p.text(
                    R::new(x + 33., r.y, 66., r.h),
                    name,
                    Text::new(15., c).bold(),
                );
                if active {
                    p.rounded(
                        R::new(x + 4., main.y + 61., if chat { 80. } else { 92. }, 3.),
                        1.5,
                        c,
                    );
                }
            }) {
                *action = Action::Switch(chat);
            }
        }
        let x = main.right() - 61.;
        if button(
            ui,
            R::new(x, main.y + 14., 36., 36.),
            if self.dark { Icon::Sun } else { Icon::Moon },
            "",
            false,
        ) {
            self.dark = !self.dark;
        }
        let models = self.view.page == Page::Models;
        let compact = self.has_board() && main.w < 680.;
        if self.has_board() {
            let start = if compact {
                x - 206.
            } else if self.chat() {
                x - 345.
            } else {
                x - 226.
            };
            if button(
                ui,
                R::new(start, main.y + 14., 106., 36.),
                Icon::Models,
                if self.view.board {
                    "收起看板"
                } else {
                    "团队看板"
                },
                false,
            ) {
                *action = Action::Board;
            }
        }
        if compact {
            if button(
                ui,
                R::new(x - 46., main.y + 14., 37., 36.),
                Icon::Config,
                "",
                false,
            ) {
                *action = Action::Page(Page::Models);
            }
            if self.chat()
                && button(
                    ui,
                    R::new(x - 90., main.y + 14., 37., 36.),
                    Icon::Doc,
                    "",
                    false,
                )
            {
                *action = Action::Page(Page::Document);
            }
            return;
        }
        if button(
            ui,
            R::new(x - 111., main.y + 14., 102., 36.),
            Icon::Config,
            if models {
                "返回会话"
            } else {
                "模型配置"
            },
            false,
        ) {
            *action = Action::Page(if models { Page::Main } else { Page::Models });
        }
        if self.chat() && !models {
            let notes = self.view.page == Page::Document;
            if button(
                ui,
                R::new(x - 230., main.y + 14., 115., 36.),
                Icon::Doc,
                if notes {
                    "返回对话"
                } else {
                    "上下文文档"
                },
                false,
            ) {
                *action = Action::Page(if notes { Page::Main } else { Page::Document });
            }
        }
    }

    fn sidebar(&mut self, ui: &mut Ui, action: &mut Action) {
        let t = ui.theme;
        let top = ui.content_bounds().y;
        ui.paint.rounded(
            R::new(0., top, SIDE, ui.content_bounds().h),
            0.,
            t.background,
        );
        ui.paint.rounded(
            R::new(SIDE - 1., top, 1., ui.content_bounds().h),
            0.,
            t.border,
        );
        icons::bot(&mut ui.paint, 38., top + 37., t.accent);
        ui.paint.text(
            R::new(65., top + 14., 150., 44.),
            "Luma Agent",
            ui.style().heading(20., t.text),
        );
        if button(
            ui,
            R::new(17., top + 76., SIDE - 34., 42.),
            Icon::Plus,
            "新建会话",
            true,
        ) {
            *action = Action::New;
        }
        let heading = |y| R::new(27., top + y, SIDE - 54., 25.);
        label(ui, heading(139.), "执行器", 13., t.muted);
        label(ui, heading(268.), "模型团队", 13., t.muted);
        let team_button = R::new(SIDE - 93., top + 266., 74., 28.);
        if ui.clickable(team_button, |p, h, _| {
            if h {
                p.control(team_button, 7., t.soft);
            }
            p.text(
                team_button,
                if self.engine.models() == [true; 3] {
                    "取消组队"
                } else {
                    "一键组队"
                },
                Text::new(12., t.accent).center(),
            );
        }) {
            *action = Action::Engine(if self.engine.models() == [true; 3] {
                Engine::Local
            } else {
                Engine::Models([true; 3])
            });
        }
        let selected = self.engine.models();
        for (i, name) in ["本地工具", "Codex CLI"]
            .into_iter()
            .chain(cloud::NAMES)
            .enumerate()
        {
            let y = top + if i < 2 { 169. } else { 212. } + 43. * i as f32;
            let r = R::new(16., y, SIDE - 32., 39.);
            let on = match i {
                0 => self.engine == Engine::Local,
                1 => self.engine == Engine::Codex,
                _ => selected[i - 2],
            };
            if ui.clickable(r, |p, h, d| {
                let ink = if on { t.accent } else { t.text };
                if h || on {
                    p.control(
                        r,
                        9.,
                        if on {
                            t.soft
                        } else {
                            mix(t.background, t.border, if d { 1. } else { 0.6 })
                        },
                    );
                }
                if i < 2 {
                    icon(
                        p,
                        if i == 0 { Icon::Local } else { Icon::Code },
                        38.,
                        r.cy(),
                        ink,
                    );
                } else {
                    icons::model(p, i - 2, 38., r.cy(), t.text);
                }
                let role = if i < 2 {
                    ""
                } else {
                    self.identities[i - 2].role.as_str()
                };
                let s = Text::new(if role.is_empty() { 15. } else { 14. }, ink);
                if !role.is_empty() {
                    p.text(
                        R::new(60., r.y + 20., 118., 18.),
                        &limit(role, 9),
                        Text::new(11.5, t.muted),
                    );
                }
                p.text(
                    R::new(60., r.y, 118., if role.is_empty() { r.h } else { 22. }),
                    name,
                    if on { s.bold() } else { s },
                );
                if i >= 2 {
                    if self.engine.is_team() && i - 2 == self.engine.lead(self.lead) {
                        p.text(
                            R::new(r.right() - 66., r.y, 32., r.h),
                            "组长",
                            Text::new(11., t.accent),
                        );
                    }
                    let check = R::new(r.right() - 30., r.cy() - 8., 16., 16.);
                    p.control(
                        check,
                        5.,
                        if on {
                            t.accent
                        } else {
                            mix(t.border, t.muted, 0.24)
                        },
                    );
                    if on {
                        icon(p, Icon::Check, check.cx(), check.cy(), t.on_accent());
                    } else {
                        p.control(check.inset(1.4), 3.6, t.background);
                    }
                } else if on {
                    icon(p, Icon::Check, r.right() - 22., r.cy(), t.accent);
                }
            }) {
                let mut engine = self.engine;
                match i {
                    0 => engine = Engine::Local,
                    1 => engine = Engine::Codex,
                    _ => engine.toggle(i - 2),
                }
                *action = Action::Engine(engine);
            }
        }
    }

    fn history(&mut self, ui: &mut Ui, h: f32, action: &mut Action) {
        let t = ui.theme;
        let top = ui.content_bounds().y;
        let heading = |y| R::new(27., top + y, SIDE - 54., 25.);
        divider(ui, 21., top + 444., SIDE - 42.);
        if self.view.searching {
            let area = R::new(19., top + 453., 156., 33.);
            ui.paint.control(area, 7., t.surface);
            let edit = ui.input_line(area, &mut self.view.search, "搜索会话…");
            if edit.changed {
                self.view.history_top = 0;
            }
            if edit.copied
                && let Some(text) = ui.take_copied_text()
            {
                *action = Action::Copy(text);
            }
        } else {
            label(ui, heading(458.), "最近会话", 13., t.muted);
        }
        if button(
            ui,
            R::new(181., top + 455., 31., 31.),
            if self.view.searching {
                Icon::Close
            } else {
                Icon::Search
            },
            "",
            false,
        ) {
            *action = Action::Search;
        }
        let skip = usize::from(self.current().turns.is_empty() && self.document.is_empty());
        let q = self.view.search.trim().to_lowercase();
        let filtered: Vec<_> = self
            .sessions
            .iter()
            .enumerate()
            .skip(skip)
            .filter(|(_, s)| {
                q.is_empty()
                    || s.turns.iter().any(|turn| {
                        turn.question.to_lowercase().contains(&q)
                            || turn.answer.to_lowercase().contains(&q)
                    })
            })
            .collect();
        let area = R::new(13., top + 490., SIDE - 20., h - 569.);
        let rows = (area.h / 36.) as usize;
        ui.scroll_list(area, &mut self.view.history_top, filtered.len(), rows);
        if filtered.is_empty() {
            label(
                ui,
                heading(493.),
                if q.is_empty() {
                    "暂无会话记录"
                } else {
                    "未找到匹配的会话"
                },
                13.,
                t.muted,
            );
        }
        for (j, (i, s)) in filtered
            .into_iter()
            .skip(self.view.history_top)
            .take(rows)
            .enumerate()
        {
            let r = R::new(16., top + 490. + j as f32 * 36., SIDE - 32., 34.);
            if ui.clickable(r, |p, h, _| {
                let color = if i == 0 { t.accent } else { t.muted };
                if h || i == 0 {
                    p.control(r, 8., if h { t.border } else { t.soft });
                }
                icon(
                    p,
                    if s.chat { Icon::Chat } else { Icon::Tasks },
                    36.,
                    r.cy(),
                    color,
                );
                let area = R::new(56., r.y, r.w - 51., r.h);
                let style = Text::new(13.5, if i == 0 { color } else { t.text });
                let mut title = limit(s.title(), 36);
                while p.measure(&title, style) > area.w && title.chars().count() > 1 {
                    if title.ends_with('…') {
                        title.pop();
                    }
                    title.pop();
                    title.push('…');
                }
                p.text(area, &title, style);
            }) {
                *action = Action::Select(i);
            }
        }
        let h = top + h;
        divider(ui, 20., h - 72., SIDE - 40.);
        let switch = R::new(13., h - 65., SIDE - 26., 58.);
        if ui.clickable(switch, |p, h, _| {
            if h {
                p.control(switch, 9., t.soft)
            }
        }) {
            *action = Action::Folder;
        }
        let folder = R::new(22., h - 54., 36., 36.);
        ui.paint.control(folder, 10., t.soft);
        icon(
            &mut ui.paint,
            Icon::Folder,
            folder.cx(),
            folder.cy(),
            t.accent,
        );
        let dir = self
            .root
            .file_name()
            .unwrap_or(self.root.as_os_str())
            .to_string_lossy();
        ui.paint.text(
            R::new(70., h - 59., SIDE - 84., 24.),
            &dir,
            Text::new(14., t.text).bold(),
        );
        label(
            ui,
            R::new(70., h - 36., SIDE - 84., 19.),
            "点击或拖入文件夹切换",
            12.,
            t.muted,
        );
    }

    fn composer(&mut self, ui: &mut Ui, r: R, action: &mut Action) {
        let t = ui.theme;
        let chat = self.chat();
        let running = self.job.is_some();
        let text = match (self.engine, chat) {
            _ if self.awaiting_approval() => "检查团队分工，确认后开始执行。可在此预写下一条消息…",
            _ if running => "可在此预写下一条消息…",
            (Engine::Local, _) => "输入本地指令，例如「搜索 Window::new」",
            (_, true) => "输入消息，继续这段对话…",
            (Engine::Codex, _) => "让 Codex 在当前工作区执行只读任务…",
            _ => "描述任务，发送给左侧已选模型…",
        };
        let compact = r.h < 100.;
        let radius = if compact {
            ui.style().radius(r, 18.)
        } else {
            ui.style().panel_radius.map_or(18., |r| r + 10.)
        };
        for i in (1..=7).rev() {
            let a = i as f32;
            let mut layer = r.inset(-a);
            layer.y += 3.;
            ui.paint.rounded(
                layer,
                radius + a,
                mix(t.surface, t.accent, 0.008 * (8. - a)),
            );
        }
        ui.paint.rounded(r, radius, t.surface);
        let edit = ui.input_multiline(
            if compact {
                R::new(r.x + 51., r.y + 16., r.w - 218., 40.)
            } else {
                R::new(r.x + 8., r.y + 6., r.w - 16., 52.)
            },
            &mut self.draft,
            text,
        );
        if edit.copied
            && let Some(text) = ui.take_copied_text()
        {
            *action = Action::Copy(text);
        }
        if edit.focused {
            self.view.selection.clear();
        }
        if edit.changed {
            ui.request_redraw();
            self.view.selection.clear();
            self.message.clear();
        }
        let (stroke, width) = if edit.focused {
            (t.accent, 1.6)
        } else {
            (mix(t.border, t.accent, 0.19), 1.2)
        };
        ui.paint
            .stroke(&r.rounded_path(radius).unwrap(), width, stroke);
        if compact {
            ui.paint.circle(r.x + 35., r.cy(), 20., t.soft);
            icon(&mut ui.paint, Icon::Local, r.x + 35., r.cy(), t.muted);
            let badge = R::new(r.right() - 156., r.cy() - 17., 88., 34.);
            ui.paint.control(badge, 8., t.soft);
            ui.paint
                .text(badge, "本地工具", Text::new(14., t.text).center());
            let submit = R::new(r.right() - 55., r.cy() - 21., 42., 42.);
            let ready = !self.draft.trim().is_empty();
            let clicked = ui.clickable(submit, |p, h, d| {
                let fill = if ready {
                    luma_ui::controls::button_color(t, h, d)
                } else {
                    mix(t.surface, t.accent, 0.63)
                };
                p.control(submit, 10., fill);
                icon(p, Icon::Send, submit.cx(), submit.cy(), t.on_accent());
            });
            if ready && (clicked || edit.submitted) {
                *action = Action::Start;
            }
            return;
        }
        let glyph = match self.engine {
            Engine::Local => Icon::Local,
            Engine::Codex => Icon::Code,
            _ => Icon::Models,
        };
        let y = r.bottom() - 32.;
        icon(&mut ui.paint, glyph, r.x + 29., y, t.accent);
        let engine = self.engine.label();
        let waiting = self.awaiting_approval();
        let status = match self.engine {
            _ if waiting => "分工已就绪  ·  等待确认".into(),
            Engine::Local => "本地工具   ·   离线只读".to_owned(),
            Engine::Codex => "Codex CLI   ·   只读沙箱".to_owned(),
            e if e.is_team() => {
                let lead = cloud::NAMES[e.lead(self.lead)];
                let calls = if e.models() == [true; 3] {
                    "6–8"
                } else {
                    "4–5"
                };
                format!("组长 {lead}   ·   {calls} 次请求")
            }
            Engine::Models(indices) => {
                let role = &self.identities[indices.iter().position(|&on| on).unwrap_or(0)].role;
                if role.is_empty() {
                    engine
                } else {
                    format!("{engine}  ·  {}", limit(role, 14))
                }
            }
        };
        label(
            ui,
            R::new(r.x + 46., y - 14., r.w - 164., 28.),
            &status,
            14.,
            t.muted,
        );
        let submit = R::new(r.right() - 99., y - 19., 85., 38.);
        if running {
            if button(ui, submit, Icon::Stop, "停止", true) {
                *action = Action::Cancel;
            }
        } else {
            let click = button(
                ui,
                submit,
                Icon::Send,
                if chat { "发送" } else { "运行" },
                true,
            );
            if (click || edit.submitted) && !self.draft.trim().is_empty() {
                *action = Action::Start;
            }
        }
        if waiting && !self.view.board {
            if button(
                ui,
                R::new(r.right() - 222., y - 19., 112., 38.),
                Icon::Tasks,
                "查看分工",
                false,
            ) {
                *action = Action::Board;
                self.view.board_tab = 0;
            }
        } else if self.engine.is_team() && !running {
            ui.at(R::new(r.right() - 222., y - 14., 118., 28.), |ui| {
                ui.checkbox("先看分工", &mut self.view.confirm);
            });
        }
    }

    fn welcome(&self, ui: &mut Ui, r: R, action: &mut Action) {
        let t = ui.theme;
        let chat = self.chat();
        let cx = r.cx();
        if self.engine.is_team() {
            self.roster(ui, r, action);
        } else if ui.style() == luma_ui::Style::CLASSIC {
            scene::draw(&mut ui.paint, cx, r.y - 191., self.dark);
        }
        let title = if self.engine.is_team() {
            if chat {
                "开始团队对话"
            } else {
                "把任务交给团队"
            }
        } else if chat {
            "开始一段长对话"
        } else {
            "今天想做点什么？"
        };
        let paper = ui.style() != luma_ui::Style::CLASSIC;
        let heading = ui
            .style()
            .heading(if paper { 32. } else { 28. }, t.text)
            .center();
        if paper {
            let x = cx - ui.paint.measure(title, heading) / 2. - 11.;
            for i in 0..12 {
                let a = i as f32 * std::f32::consts::PI / 6.;
                let (dy, dx) = a.sin_cos();
                ui.paint.line(
                    &[(x, r.y - 76.), (x + 14. * dx, r.y - 76. + 14. * dy)],
                    3.,
                    t.accent,
                );
            }
        }
        ui.paint.text(
            R::new(r.x + if paper { 20. } else { 0. }, r.y - 99., r.w, 46.),
            title,
            heading,
        );
        let subtitle = match (self.engine, chat) {
            (e, _) if e.is_team() && self.view.confirm => {
                "先看组长的分工和验收标准，确认后再让成员执行。"
            }
            (Engine::Local, true) => "本地指令也会留下摘要。自由对话请选 Codex CLI 或左侧模型。",
            (_, true) => "所选成员会收到文档和最近五轮模型对话，最终答复会更新摘要。",
            (Engine::Local, false) => "使用本地工具探索项目，或在左侧勾选多个模型组队。",
            (Engine::Codex, false) => "Codex 将使用当前 CLI 配置，读取任务所需的工作区内容。",
            (e, false) if e.is_team() => {
                "组长拆解任务，成员分工、交接和审查，按反馈修订后由组长验收。"
            }
            _ => "仅发送当前任务。再勾选一个模型，即可组成团队。",
        };
        ui.paint.text(
            R::new(r.x, r.y - 54., r.w, 29.),
            subtitle,
            Text::new(14., t.muted).center(),
        );
        let choices = match self.engine {
            Engine::Local => [
                (Icon::Folder, "项目概览", "概览项目结构"),
                (Icon::Bars, "代码统计", "统计代码行数"),
                (Icon::Search, "搜索代码", "搜索 Window::new"),
                if chat {
                    (Icon::Doc, "查看记忆", "查看记忆")
                } else {
                    (Icon::Doc, "阅读文档", "读取 README.md")
                },
            ],
            Engine::Codex => [
                (
                    Icon::Folder,
                    "梳理架构",
                    "请根据当前项目的源代码梳理模块职责和调用关系。",
                ),
                (
                    Icon::Code,
                    "审查改动",
                    "请检查工作区未提交的改动，列出可能引入的缺陷和对应位置。",
                ),
                (
                    Icon::Search,
                    "查找入口",
                    "请列出当前项目的程序入口和运行方式。",
                ),
                (
                    Icon::Doc,
                    "测试建议",
                    "请评估当前项目的测试覆盖，列出最值得补的三个测试。",
                ),
            ],
            _ => [
                (
                    Icon::Tasks,
                    "拆解任务",
                    "请把下面的目标拆成可验证的小任务：",
                ),
                (
                    Icon::Bars,
                    "比较方案",
                    "请比较以下方案的成本、风险和可维护性：",
                ),
                (Icon::Search, "检查盲点", "请检查以下计划的关键假设和遗漏："),
                (
                    Icon::Doc,
                    "整理要点",
                    "请从以下内容提取决定、待办和开放问题：",
                ),
            ],
        };
        let gap = 10.;
        let w = 112.;
        for (i, (glyph, title, prompt)) in choices.into_iter().enumerate() {
            let chip = R::new(
                cx - 2. * w - 1.5 * gap + i as f32 * (w + gap),
                r.bottom() + 23.,
                w,
                37.,
            );
            if ui.clickable(chip, |p, h, d| {
                p.control(chip, 11., if h { t.soft } else { t.background });
                if d {
                    p.stroke(
                        &chip.rounded_path(p.style().radius(chip, 11.)).unwrap(),
                        1.,
                        t.accent,
                    );
                }
                let color = if paper {
                    t.muted
                } else {
                    [0xe79a32, 0x368cdf, 0x9663db, 0x20a681][i]
                };
                icon(p, glyph, chip.x + 22., chip.cy(), color);
                p.text(
                    R::new(chip.x + 40., chip.y, 70., chip.h),
                    title,
                    Text::new(14., if h { t.accent } else { t.text }),
                );
            }) {
                *action = Action::Fill(prompt.to_owned());
            }
        }
    }

    fn model_info(&mut self, ui: &mut Ui, r: R, action: &mut Action) {
        let t = ui.theme;
        ui.paint.text(
            R::new(r.x, r.y + 9., r.w - 130., 38.),
            "模型配置",
            ui.style().heading(23., t.text),
        );
        if button(
            ui,
            R::new(r.right() - 110., r.y + 10., 110., 36.),
            Icon::Models,
            "填入示例",
            false,
        ) {
            *action = Action::Examples;
        }
        label(
            ui,
            R::new(r.x, r.y + 48., r.w, 24.),
            "组长按身份分工，留空则自动分配。工作要求只发给对应的模型。",
            14.,
            t.muted,
        );
        let h = ((r.h - 179.) / 3.).min(143.);
        let width = (r.w * 0.28).min(188.);
        for (i, provider) in cloud::providers().into_iter().enumerate() {
            let card = R::new(r.x, r.y + 84. + (h + 14.) * i as f32, r.w, h);
            let cy = card.y + if h < 130. { 22. } else { 29. };
            ui.paint
                .rounded(card, ui.style().panel_radius.unwrap_or(13.), t.background);
            icons::model(&mut ui.paint, i, card.x + 28., cy, t.text);
            ui.paint.text(
                R::new(card.x + 48., cy - 12., 86., 24.),
                provider.name,
                Text::new(16., t.text).bold(),
            );
            let dot = card.right() - 299.;
            label(
                ui,
                R::new(card.x + 135., cy - 12., dot - card.x - 144., 24.),
                &provider.model,
                13.,
                t.muted,
            );
            let (color, state) = if provider.configured {
                (0x1eaf86, "已配置")
            } else {
                (t.muted, "未配置")
            };
            ui.paint.circle(dot, cy, 3., color);
            label(
                ui,
                R::new(dot + 10., cy - 12., 178., 24.),
                &format!("{}  {state}", provider.key_var),
                12.,
                t.muted,
            );
            let leader = R::new(card.right() - 107., cy - 16., 95., 32.);
            if self.lead == i {
                ui.paint.control(leader, 8., t.soft);
                ui.paint
                    .text(leader, "首选组长", Text::new(13., t.accent).bold().center());
            } else if button(ui, leader, Icon::Plus, "设为组长", false) {
                *action = Action::Lead(i);
            }
            let profile = &mut self.view.profiles[i];
            let top = card.bottom() - if h < 130. { 48. } else { 61. };
            let left = R::new(card.x + 16., top, width, 38.);
            let right = R::new(left.right() + 14., top, card.w - width - 46., 38.);
            for (field, name, value, hint) in [
                (
                    left,
                    "身份",
                    &mut profile.role,
                    ["如 产品经理", "如 架构师", "如 测试专家"][i],
                ),
                (
                    right,
                    "工作要求",
                    &mut profile.instructions,
                    "希望它关注什么，怎样交付？",
                ),
            ] {
                label(
                    ui,
                    R::new(field.x + 2., top - 24., field.w, 21.),
                    name,
                    12.5,
                    t.muted,
                );
                ui.paint.control(field, 8., t.surface);
                let edit = ui.input_line(field, value, hint);
                ui.paint.stroke(
                    &field.rounded_path(ui.style().radius(field, 8.)).unwrap(),
                    1.,
                    if edit.focused { t.accent } else { t.border },
                );
                if edit.copied
                    && let Some(text) = ui.take_copied_text()
                {
                    *action = Action::Copy(text);
                }
                if edit.changed {
                    self.message.clear();
                }
                if edit.submitted {
                    *action = Action::SaveProfiles;
                }
            }
        }
        let y = r.y + 84. + 3. * h + 48.;
        let dirty = self.identities != self.view.profiles;
        label(
            ui,
            R::new(r.x, y, r.w - 242., 39.),
            if dirty {
                "有未保存的修改"
            } else {
                "按工作区和模型保存，清空后可恢复默认"
            },
            13.,
            if dirty { t.accent } else { t.muted },
        );
        if button(
            ui,
            R::new(r.right() - 230., y, 105., 39.),
            Icon::Refresh,
            "重新加载",
            false,
        ) {
            *action = Action::ReloadProfiles;
        }
        if button(
            ui,
            R::new(r.right() - 113., y, 113., 39.),
            Icon::Check,
            "保存身份",
            true,
        ) {
            *action = Action::SaveProfiles;
        }
    }

    fn notes(&mut self, ui: &mut Ui, r: R, action: &mut Action) {
        let t = ui.theme;
        let y = r.y + 15.;
        ui.paint.text(
            R::new(r.x, y, r.w - 135., 34.),
            "上下文文档",
            Text::new(22., t.text).bold(),
        );
        let path = self.store.path(self.current().id).display().to_string();
        if button(
            ui,
            R::new(r.right() - 109., y, 109., 35.),
            Icon::Copy,
            "复制路径",
            false,
        ) {
            *action = Action::Copy(path.clone());
        }
        let short = if ui.paint.measure(&path, Text::new(13., t.muted)) > r.w {
            format!("…/{}.md", self.current().id)
        } else {
            path
        };
        label(ui, R::new(r.x, y + 39., r.w, 24.), &short, 13., t.muted);
        let editing = self.view.editing.is_some();
        label(
            ui,
            R::new(r.x, y + 73., r.w, 26.),
            if editing {
                "编辑选中的行，清空并保存可删除。"
            } else {
                "点击正文可编辑，也可直接修改文件。发送前会重新读取文档。"
            },
            14.,
            t.muted,
        );
        let add = R::new(r.x, y + 117., r.w - if editing { 200. } else { 114. }, 42.);
        ui.paint.control(add, 10., t.background);
        let edit = ui.input_line(
            add,
            &mut self.view.note,
            if editing {
                "保存后将删除此行"
            } else {
                "例如：所有示例使用 Rust 2024"
            },
        );
        if edit.copied
            && let Some(text) = ui.take_copied_text()
        {
            *action = Action::Copy(text);
        }
        ui.paint.stroke(
            &add.rounded_path(ui.style().radius(add, 10.)).unwrap(),
            1.,
            if edit.focused { t.accent } else { t.border },
        );
        if button(
            ui,
            R::new(add.right() + 12., add.y, 102., 42.),
            if editing { Icon::Check } else { Icon::Plus },
            if editing { "保存" } else { "记住" },
            true,
        ) || edit.submitted
        {
            *action = Action::AddNote;
        }
        if editing
            && button(
                ui,
                R::new(add.right() + 118., add.y, 82., 42.),
                Icon::Refresh,
                "取消",
                false,
            )
        {
            *action = Action::EditNote(None);
        }
        divider(ui, r.x, y + 183., r.w);
        let area = R::new(r.x, y + 206., r.w, r.bottom() - y - 206.);
        if self.document.is_empty() {
            label(
                ui,
                R::new(area.x, area.y, area.w, 26.),
                "添加固定要点或完成首轮对话后，会在这里生成 Markdown 文档。",
                14.,
                t.muted,
            );
        } else {
            let cols = ((area.w - 15.) / rich::cell_width(15.)) as usize;
            let lines = rich::ranges(&self.document, cols);
            let cap = (area.h / 26.) as usize;
            ui.scroll_list(area, &mut self.view.first, lines.len(), cap);
            for (i, range) in lines
                .into_iter()
                .skip(self.view.first)
                .take(cap)
                .enumerate()
            {
                let text = &self.document[range.clone()];
                let at = R::new(area.x, area.y + 26. * i as f32, area.w - 15., 26.);
                let start = self.document[..range.start]
                    .rfind('\n')
                    .map_or(0, |n| n + 1);
                let end = self.document[range.end..]
                    .find('\n')
                    .map_or(self.document.len(), |n| range.end + n);
                let line = start..end;
                let selected = self.view.editing.as_ref() == Some(&line);
                if start != end
                    && !self.document[start..end].starts_with('#')
                    && ui.clickable(at, |p, h, _| {
                        if h || selected {
                            p.control(at, 5., t.soft);
                        }
                    })
                {
                    *action = Action::EditNote(Some(line));
                }
                draw_line(
                    ui,
                    &mut self.view.mono,
                    at,
                    text,
                    t.text,
                    text.starts_with('#'),
                );
            }
        }
    }
}

fn draw_line(ui: &mut Ui, mono: &mut Mono, r: R, text: &str, fg: Color, bold: bool) {
    let grid = Grid {
        size: 15.,
        base: if bold {
            Style::bold(fg)
        } else {
            Style::normal(fg)
        },
        background: ui.theme.surface,
        highlight: ui.theme.accent,
    };
    RichText::default().draw(&mut ui.paint, mono, r, text, 0..text.len(), grid);
}

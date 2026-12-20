//! The team view is derived from the turn, so a reopened conversation keeps
//! the original roles and handoffs even after the workspace roster changes.
use super::*;

pub(super) const WIDTH: f32 = 312.;

impl App {
    pub(super) fn has_board(&self) -> bool {
        self.view.page == Page::Main
            && self
                .current()
                .turns
                .last()
                .is_some_and(|turn| turn.engine.is_team())
    }

    pub(super) fn roster(&self, ui: &mut Ui, area: R, action: &mut Action) {
        let t = ui.theme;
        let chosen = self.engine.models();
        let lead = self.engine.lead(self.lead);
        let n = chosen.iter().filter(|&&on| on).count() as f32;
        let gap = 22.;
        let w = ((area.w - gap * (n - 1.)) / n).min(171.);
        let x = area.cx() - (w * n + gap * (n - 1.)) / 2.;
        let y = area.y - 253.;
        for (column, i) in (0..3).filter(|&i| chosen[i]).enumerate() {
            let r = R::new(x + column as f32 * (w + gap), y, w, 123.);
            if column > 0 {
                let cx = r.x - gap * 0.5;
                for j in -1..=1 {
                    ui.paint.circle(
                        cx + j as f32 * 5.,
                        r.cy(),
                        1.2,
                        mix(t.muted, t.surface, 0.48),
                    );
                }
            }
            let captain = i == lead;
            let name = cloud::NAMES[i];
            let identity = &self.identities[i].role;
            let role = if identity.is_empty() {
                if captain {
                    "规划与验收".into()
                } else {
                    "由组长分配".into()
                }
            } else {
                limit(identity, 8)
            };
            if ui.clickable(r, |p, h, d| {
                let edge = if captain || h {
                    mix(t.surface, t.accent, 0.6)
                } else {
                    t.border
                };
                let radius = p.style().panel_radius.unwrap_or(16.);
                p.rounded(r, radius, edge);
                let bg = if captain {
                    mix(t.surface, t.accent, 0.055)
                } else if h {
                    t.background
                } else {
                    t.surface
                };
                p.rounded(r.inset(1.2), radius - 1., if d { t.soft } else { bg });
                let center = r.y + 36.;
                p.circle(
                    r.cx(),
                    center,
                    21.,
                    mix(bg, [t.text, 0x6180fc, 0x3684ee][i], 0.07),
                );
                icons::model(p, i, r.cx(), center, t.text);
                let title = R::new(r.x + 3., r.y + 61., r.w - 6., 25.);
                p.text(title, name, Text::new(16., t.text).bold().center());
                let hint = if h && !captain {
                    "点击设为组长"
                } else {
                    role.as_str()
                };
                p.text(
                    R::new(title.x, r.y + 86., title.w, 22.),
                    hint,
                    Text::new(13., if captain || h { t.accent } else { t.muted }).center(),
                );
                if captain {
                    let tag = R::new(r.cx() - 24., r.y - 11., 48., 21.);
                    p.control(tag, 10., t.accent);
                    p.text(tag, "组长", Text::new(12., t.on_accent()).bold().center());
                }
            }) {
                *action = Action::Lead(i);
            }
        }
    }

    pub(super) fn board(&mut self, ui: &mut Ui, area: R, action: &mut Action) {
        let t = ui.theme;
        let Some(turn) = self.sessions[0].turns.last() else {
            return;
        };
        let waiting = self.awaiting_approval();
        let lead = cloud::NAMES[turn.engine.lead(turn.lead)];
        let x = area.x + 20.;
        let w = area.w - 40.;
        ui.paint.rounded(area, 0., t.background);
        ui.paint
            .rounded(R::new(area.x, area.y + 0., 1., area.h), 0., t.border);
        icon(&mut ui.paint, Icon::Models, x + 9., area.y + 32., t.accent);
        ui.paint.text(
            R::new(x + 29., area.y + 0., 155., 64.),
            "团队看板",
            Text::new(17., t.text).bold(),
        );
        if button(
            ui,
            R::new(area.right() - 52., area.y + 15., 34., 34.),
            Icon::Close,
            "",
            false,
        ) {
            *action = Action::Board;
        }
        divider(ui, area.x, area.y + 63., area.w);
        let state = if turn.failed {
            "运行失败"
        } else if turn.cancelled {
            "已停止"
        } else if waiting {
            "待确认分工"
        } else if self.job.is_some() {
            "协作中"
        } else if turn.steps.iter().any(|(s, _)| s.contains("失败")) {
            "部分失败"
        } else {
            "已交付"
        };
        let color = if turn.failed {
            RED
        } else if self.job.is_some() {
            t.accent
        } else {
            t.muted
        };
        label(
            ui,
            R::new(x, area.y + 76., 166., 28.),
            &format!("组长  {lead}"),
            14.,
            t.text,
        );
        ui.paint.text(
            R::new(x + w - 94., area.y + 76., 94., 28.),
            state,
            Text::new(13., color).bold().right(),
        );
        progress(ui, R::new(x, area.y + 113., w, 48.), turn);
        let tabs = R::new(x, area.y + 178., w, 36.);
        ui.paint
            .control(tabs, 10., mix(t.border, t.background, 0.4));
        for (i, name) in ["分工", "审查", "成果"].iter().enumerate() {
            let tw = (tabs.w - 6.) / 3.;
            let r = R::new(x + 3. + i as f32 * tw, tabs.y + 3., tw, tabs.h - 6.);
            let active = i == self.view.board_tab;
            if ui.clickable(r, |p, h, _| {
                if active {
                    p.control(r, 8., t.surface);
                }
                p.text(
                    r,
                    name,
                    Text::new(14., if active || h { t.accent } else { t.muted })
                        .bold()
                        .center(),
                );
            }) {
                *action = Action::BoardTab(i);
            }
        }

        let mut lines = Vec::new();
        let mut copy = String::new();
        let cols = ((w - 10.) / rich::cell_width(14.)) as usize;
        for (title, detail) in &turn.steps {
            let (route, key) = title.split_once(" · ").unwrap_or(("", title));
            let tab = match key {
                "确定目标" | "分派" | "交接" | "依赖失败" | "执行失败" | "计划解析失败" => {
                    0
                }
                "通过" | "退回" | "互审失败" | "修订失败" => 1,
                "提交" | "修订稿" => 2,
                _ => continue,
            };
            if tab != self.view.board_tab {
                continue;
            }
            let heading = match key {
                "确定目标" => "共同目标".to_string(),
                "分派" => format!(
                    "{}  ·  {}",
                    route.split(" → ").last().unwrap_or(route),
                    limit(detail.lines().next().unwrap_or(""), 8)
                ),
                _ => title.clone(),
            };
            let text = if key == "分派" {
                detail.split_once('\n').map_or(detail.as_str(), |(_, s)| s)
            } else {
                detail
            };
            copy.push_str(&format!("{heading}\n{text}\n\n"));
            let accent = match key {
                "退回" => 0xd88624,
                "通过" => 0x1ca477,
                s if s.contains("失败") => RED,
                _ => t.accent,
            };
            lines.push((Some(accent), heading));
            rich::split(text, cols, |range| {
                lines.push((None, text[range].to_owned()))
            });
            lines.push((None, String::new()));
        }
        let body = R::new(x, area.y + 232., w + 7., area.h - 307.);
        let cap = (body.h / 23.) as usize;
        ui.scroll_list(body, &mut self.view.board_top, lines.len(), cap);
        if lines.is_empty() {
            let empty = if self.job.is_some() {
                "等待成员提交本阶段的内容"
            } else {
                "本轮没有此类记录"
            };
            ui.paint.text(
                R::new(x, body.y + 15., w, 30.),
                empty,
                Text::new(13., t.muted).center(),
            );
        }
        for (i, (heading, text)) in lines
            .into_iter()
            .skip(self.view.board_top)
            .take(cap)
            .enumerate()
        {
            let line = R::new(x, body.y + 23. * i as f32, w - 6., 23.);
            if let Some(color) = heading {
                ui.paint.text(line, &text, Text::new(14., color).bold());
            } else {
                RichText::default().draw(
                    &mut ui.paint,
                    &mut self.view.mono,
                    line,
                    &text,
                    0..text.len(),
                    Grid {
                        size: 14.,
                        base: Style::normal(t.text),
                        background: t.background,
                        highlight: t.accent,
                    },
                );
            }
        }
        divider(ui, x, area.bottom() - 66., w);
        if !copy.is_empty()
            && button(
                ui,
                R::new(x, area.bottom() - 52., 119., 38.),
                Icon::Copy,
                "复制本页",
                false,
            )
        {
            *action = Action::Copy(copy.trim_end().to_string());
        }
        if waiting
            && button(
                ui,
                R::new(x + w - 128., area.bottom() - 52., 128., 38.),
                Icon::Check,
                "开始执行",
                true,
            )
        {
            *action = Action::Approve;
        }
    }
}

fn progress(ui: &mut Ui, r: R, turn: &Turn) {
    let phases = ["分工", "执行", "互审", "修订", "验收"];
    let mut seen = [false; 5];
    for (name, _) in &turn.steps {
        let index = match name.rsplit(" · ").next().unwrap_or("") {
            "规划" | "分派" => 0,
            "执行" => 1,
            "互审" => 2,
            "修订" => 3,
            "验收" => 4,
            _ => continue,
        };
        seen[index] = true;
    }
    let t = ui.theme;
    let pitch = (r.w - 34.) / 4.;
    let y = r.y + 9.;
    for (i, phase) in phases.iter().enumerate() {
        let x = r.x + 17. + pitch * i as f32;
        if i < 4 {
            ui.paint.line(
                &[(x + 8., y), (x + pitch - 8., y)],
                1.5,
                if seen[i + 1] {
                    mix(t.accent, t.background, 0.58)
                } else {
                    t.border
                },
            );
        }
        ui.paint
            .circle(x, y, 5., if seen[i] { t.accent } else { t.border });
        if !seen[i] {
            ui.paint.circle(x, y, 3., t.surface);
        }
        ui.paint.text(
            R::new(x - 24., r.y + 17., 48., 26.),
            phase,
            Text::new(12.5, if seen[i] { t.text } else { t.muted }).center(),
        );
    }
}

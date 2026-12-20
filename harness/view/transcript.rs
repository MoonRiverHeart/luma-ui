use super::*;
use rich::Selection;

const HEIGHT: f32 = 28.;
const FONT: f32 = 15.;

#[derive(Clone, Copy)]
enum Content {
    Question(usize),
    Step,
    Detail,
    Answer,
}

enum Row<'a> {
    Text {
        kind: Content,
        start: usize,
        text: &'a str,
        first: bool,
    },
    Header(usize),
    Team(usize),
    Space,
}

// Blocks retain their original newlines. Wrapping only changes the rows, so
// copying across a wrap or resizing during a selection cannot insert newlines.
#[derive(Default)]
struct Transcript<'a> {
    blocks: Vec<&'a str>,
    rows: Vec<Row<'a>>,
    len: usize,
}

impl<'a> Transcript<'a> {
    fn push(&mut self, kind: Content, source: &'a str, cols: usize) {
        if !self.blocks.is_empty() {
            self.len += 1;
        }
        self.blocks.push(source);
        rich::split(source, cols, |range| {
            self.rows.push(Row::Text {
                kind,
                start: self.len + range.start,
                first: range.start == 0,
                text: &source[range],
            });
        });
        self.len += source.len();
    }

    fn hit(&self, area: R, first: usize, pos: [f32; 2]) -> usize {
        let capacity = (area.h / HEIGHT) as usize;
        let line = ((pos[1] - area.y) / HEIGHT) as usize;
        let row = first + line.min(capacity.saturating_sub(1));
        let Some(content) = self.rows.get(row..) else {
            return self.len;
        };
        if let Some(Row::Text { start, text, .. }) = content.first() {
            return start + Selection::hit(text, pos[0] - area.x - 30., FONT);
        }
        content
            .iter()
            .find_map(|r| match r {
                Row::Text { start, .. } => Some(*start),
                _ => None,
            })
            .unwrap_or(self.len)
    }

    fn select(
        &self,
        ui: &mut Ui,
        area: R,
        view: &mut super::super::View,
        action: &mut Action,
        show_copy: bool,
    ) {
        let capacity = (area.h / HEIGHT) as usize;
        ui.scroll_list(area, &mut view.first, self.rows.len(), capacity);
        let selection = &mut view.selection;
        if let Some(drag) = ui.text_drag(area) {
            if drag.started {
                selection.start(self.hit(area, view.first, drag.start));
            }
            if !drag.released {
                let max = self.rows.len().saturating_sub(capacity);
                if drag.end[1] < area.y && view.first > 0 {
                    view.first -= 1;
                    ui.request_redraw_after(Duration::from_millis(55));
                } else if drag.end[1] >= area.bottom() && view.first < max {
                    view.first += 1;
                    ui.request_redraw_after(Duration::from_millis(55));
                }
            }
            selection.extend(self.hit(area, view.first, drag.end));
        }
        if ui.shortcut(Key::SelectAll) {
            selection.set(0, self.len);
            ui.request_redraw();
        }
        let copy = ui.shortcut(Key::Copy);
        if selection.range().is_empty() {
            return;
        }
        let r = R::new(
            area.cx() - 94.,
            ui.content_bounds().bottom() - 34.,
            188.,
            29.,
        );
        let caption = if cfg!(target_os = "macos") {
            "复制选区   Cmd+C"
        } else {
            "复制选区   Ctrl+C"
        };
        if ((show_copy && button(ui, r, Icon::Copy, caption, false)) || copy)
            && let Some(text) = self.blocks.join("\n").get(selection.range())
        {
            *action = Action::Copy(text.to_string());
        }
    }
}

impl App {
    pub(super) fn transcript(&mut self, ui: &mut Ui, area: R, action: &mut Action) {
        let t = ui.theme;
        let turns = &self.sessions[0].turns;
        let mut doc = Transcript::default();
        let mut latest = 0;
        let columns = ((area.w - 56.) / rich::cell_width(FONT)) as usize;
        for (index, turn) in turns.iter().enumerate() {
            latest = doc.rows.len();
            doc.push(
                Content::Question(index),
                &turn.question,
                columns.saturating_sub(5),
            );
            doc.rows.extend([Row::Space, Row::Header(index)]);
            if turn.engine.is_team() && !turn.steps.is_empty() {
                doc.rows.extend([Row::Team(index), Row::Space]);
            }
            if self.view.expanded == Some(index) {
                for (title, detail) in &turn.steps {
                    if self
                        .view
                        .member
                        .is_some_and(|m| !title.contains(cloud::NAMES[m]))
                    {
                        continue;
                    }
                    doc.push(Content::Step, title, columns);
                    doc.push(Content::Detail, detail, columns);
                }
            }
            if !turn.answer.is_empty() {
                doc.push(Content::Answer, &turn.answer, columns);
            } else if self.view.expanded != Some(index)
                && let Some((title, _)) = turn.steps.last()
            {
                doc.push(Content::Step, title, columns);
            }
            if index + 1 < turns.len() {
                doc.rows.push(Row::Space);
            }
        }
        let capacity = (area.h / HEIGHT) as usize;
        if self.view.first == usize::MAX {
            self.view.first = latest;
        }
        doc.select(ui, area, &mut self.view, action, self.message.is_empty());
        let mut rich = RichText::default();
        for (i, row) in doc
            .rows
            .into_iter()
            .skip(self.view.first)
            .take(capacity)
            .enumerate()
        {
            let r = R::new(area.x, area.y + HEIGHT * i as f32, area.w - 15., HEIGHT);
            let inner = R::new(r.x + 30., r.y, r.w - 36., r.h);
            match row {
                Row::Text {
                    kind,
                    text,
                    start,
                    first,
                } => {
                    let style = match kind {
                        Content::Question(index) => {
                            ui.paint.control(r, 6., t.background);
                            ui.paint
                                .rounded(R::new(r.x + 12., r.y + 6., 3., 16.), 1.5, t.accent);
                            if first
                                && button(
                                    ui,
                                    R::new(r.right() - 40., r.y, 36., r.h),
                                    Icon::Copy,
                                    "",
                                    false,
                                )
                            {
                                *action = Action::Copy(turns[index].question.clone());
                            }
                            Style::bold(t.text)
                        }
                        Content::Step => {
                            if first {
                                ui.paint.circle(r.x + 13., r.cy(), 3.5, t.accent);
                            }
                            Style::normal(if text.contains("失败") {
                                RED
                            } else {
                                t.accent
                            })
                        }
                        Content::Detail => {
                            ui.paint
                                .rounded(R::new(r.x + 12., r.y, 2., r.h), 1., t.border);
                            Style::normal(t.muted)
                        }
                        Content::Answer => Style::normal(t.text),
                    };
                    rich.matches.clear();
                    rich.matches
                        .extend(self.view.selection.highlight(start, text));
                    rich.draw(
                        &mut ui.paint,
                        &mut self.view.mono,
                        inner,
                        text,
                        0..text.len(),
                        Grid {
                            size: FONT,
                            base: style,
                            background: t.surface,
                            highlight: t.accent,
                        },
                    );
                }
                Row::Header(index) => {
                    let turn = &turns[index];
                    let busy = self.job.is_some() && index + 1 == turns.len();
                    if turn_header(ui, r, turn, busy, self.view.expanded == Some(index)) {
                        *action = Action::Expand(index);
                    }
                    if !busy {
                        let again = R::new(r.right() - 166., r.y, 94., r.h);
                        if button(ui, again, Icon::Refresh, "再编辑", false) {
                            *action = Action::Fill(turn.question.clone());
                        }
                        if button(
                            ui,
                            R::new(r.right() - 72., r.y, 72., r.h),
                            Icon::Copy,
                            "复制",
                            false,
                        ) {
                            *action = Action::Copy(turn.answer.clone());
                        }
                    }
                }
                Row::Team(index) => {
                    if i + 1 < capacity {
                        let member = self
                            .view
                            .member
                            .filter(|_| self.view.expanded == Some(index));
                        if let Some(m) = team_strip(ui, r, &turns[index], member) {
                            *action = Action::Member(index, m);
                        }
                    }
                }
                Row::Space => {}
            }
        }
    }
}

fn team_strip(ui: &mut Ui, r: R, turn: &Turn, selected: Option<usize>) -> Option<usize> {
    let t = ui.theme;
    let chosen = turn.engine.models();
    let lead = turn.engine.lead(turn.lead);
    let mut order: Vec<_> = (0..3).filter(|&i| chosen[i]).collect();
    order.sort_by_key(|&i| i != lead);
    let width = (r.w - 22.) / order.len() as f32;
    let mut clicked = None;
    for (j, i) in order.into_iter().enumerate() {
        let name = cloud::NAMES[i];
        let (role, state) = team::member_status(&turn.steps, name, i == lead);
        let role = if turn.roles[i].is_empty() {
            role
        } else {
            turn.roles[i].as_str()
        };
        let state = if turn.cancelled {
            "已停止"
        } else if turn.failed {
            "未交付"
        } else {
            state
        };
        let card = R::new(r.x + 30. + width * j as f32, r.y + 3., width - 8., 49.);
        let active = Some(i) == selected;
        if ui.clickable(card, |p, h, _| {
            p.control(card, 9., if active || h { t.soft } else { t.background });
            icons::model(p, i, card.x + 19., card.cy(), t.text);
            p.text(
                R::new(card.x + 37., card.y + 2., card.w - 40., 23.),
                &if i == lead && !turn.roles[i].is_empty() {
                    format!("{name} · 组长")
                } else {
                    name.to_owned()
                },
                Text::new(14., if active { t.accent } else { t.text }).bold(),
            );
            let role = limit(role, if width < 180. { 5 } else { 8 });
            let subtitle = format!("{role} · {state}");
            p.text(
                R::new(card.x + 37., card.y + 24., card.w - 39., 20.),
                &subtitle,
                Text::new(12., if state == "失败" { RED } else { t.muted }),
            );
        }) {
            clicked = Some(i);
        }
    }
    clicked
}

fn turn_header(ui: &mut Ui, r: R, turn: &Turn, running: bool, expanded: bool) -> bool {
    let t = ui.theme;
    let warning = turn.steps.iter().any(|(title, _)| title.contains("失败"));
    let (state, c) = if running {
        ("运行中", t.accent)
    } else if turn.cancelled {
        ("已停止", t.muted)
    } else if turn.failed {
        ("失败", RED)
    } else if warning {
        ("部分失败", 0xd58928)
    } else {
        ("已完成", 0x17a67d)
    };
    let r = R::new(r.x, r.y, r.w - 170., r.h);
    let status = format!(
        "{}   {:.1}s   {} 步",
        state,
        turn.elapsed_ms as f32 / 1000.,
        turn.steps.len()
    );
    let status_width = ui.paint.measure(&status, Text::new(13., c));
    let style = Text::new(14., t.text).bold();
    let title = if turn.engine.is_team() {
        "团队记录".to_string()
    } else if let Some(role) = turn.roles.iter().find(|s| !s.is_empty()) {
        format!("{} · {}", turn.engine.label(), limit(role, 5))
    } else {
        turn.engine.label()
    };
    let length = ui.paint.measure(&title, style);
    let x = r.x + 44. + length;
    ui.paint.circle(r.x + 13., r.cy(), 4., c);
    ui.paint
        .text(R::new(r.x + 30., r.y, length + 1., r.h), &title, style);
    label(ui, R::new(x, r.y, r.right() - x, r.h), &status, 13., c);
    if turn.steps.is_empty() {
        return false;
    }
    let at = x + status_width + 14.;
    ui.clickable(r, |p, h, _| {
        let ink = if h { t.accent } else { t.muted };
        if expanded {
            p.line(
                &[
                    (at - 4., r.cy() - 2.),
                    (at, r.cy() + 2.),
                    (at + 4., r.cy() - 2.),
                ],
                1.5,
                ink,
            );
        } else {
            icon(p, Icon::Arrow, at, r.cy(), ink);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_across_wrap_and_message_boundary_preserves_the_original_text() {
        let mut doc = Transcript::default();
        doc.push(Content::Question(0), "问题", 4);
        doc.rows.push(Row::Header(0));
        doc.push(Content::Answer, "一二三四\nend", 4);
        let area = R::new(0., 0., 250., 300.);
        let from = doc.hit(area, 0, [48., 14.]);
        let to = doc.hit(area, 0, [48., 3. * HEIGHT + 14.]);
        let mut selection = Selection::default();
        selection.set(to, from);
        assert_eq!(&doc.blocks.join("\n")[selection.range()], "题\n一二三");
        assert_eq!(doc.hit(area, 3, [48., 14.]), to);
    }
}

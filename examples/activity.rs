//! A grouped activity viewer. Run with --example activity --features rich-text.
use luma_ui::{
    FoldHeader, Rect, StickyList, Text, Theme, TimelineItem, Window, mix,
    rich::{Grid, Keywords, Mono, RichText, Style, readable},
};
use std::collections::HashSet;

const STAGES: [(&str, &str); 3] = [
    ("09:15:03", "准备资源"),
    ("09:15:08", "构建索引"),
    ("09:15:16", "检查结果"),
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let keywords = Keywords::new(&["完成".into(), "重试".into()]);
    let mut mono = Mono::<()>::default();
    let mut rich = RichText::default();
    let mut folded = HashSet::new();
    let mut first = 0;
    let mut selected = 0;
    let mut hex = String::new();
    let mut previous = None;
    let mut accent = None;
    let mut rows = Vec::new();

    Window::new("Luma UI · Activity", [930, 624])
        .with_style_switch()
        .min_size([810, 600])
        .run(move |ui| {
            let base = ui.style().dark;
            let default_accent = if ui.style() == luma_ui::Style::CLASSIC {
                0x85e7de
            } else {
                base.accent
            };
            let t = Theme {
                accent: accent.unwrap_or(default_accent),
                ..base
            };
            if accent.is_none() && previous != Some(default_accent) {
                hex = format!("#{:06X}", t.accent);
                previous = Some(default_accent);
            }
            ui.theme = t;
            ui.clear(t.background);
            let area = ui.content_bounds().inset(24.);
            let side = Rect::new(area.right() - 290., area.y, 290., area.h);
            let list = Rect::new(area.x, area.y + 52., area.w - 322., area.h - 52.);
            let heading = ui.style().heading(19., t.text);
            ui.paint
                .text(Rect::new(area.x, area.y, 180., 34.), "任务记录", heading);
            let button = Rect::new(list.right() - 98., area.y, 98., 34.);
            let mut state = (false, false);
            let toggle = ui.clickable(button, |_, hover, down| state = (hover, down));
            let (hover, press) = ui.control_motion(button, state);
            ui.paint.control(
                button,
                8.,
                mix(t.soft, t.accent, 0.14 * hover + 0.18 * press),
            );
            let all = folded.len() == STAGES.len();
            ui.paint.text(
                button,
                if all { "全部展开" } else { "全部折叠" },
                Text::new(14., t.text).center(),
            );
            if toggle {
                folded.clear();
                if !all {
                    folded.extend(0..STAGES.len());
                }
                first = 0;
            }

            ui.paint
                .text(Rect::new(side.x, side.y, side.w, 34.), "时间线", heading);
            rows.clear();
            for (group, (stamp, title)) in STAGES.iter().enumerate() {
                let row = Rect::new(side.x, side.y + 47. + 51. * group as f32, side.w, 50.);
                let item = TimelineItem {
                    stamp,
                    title,
                    selected: group == selected,
                    muted: false,
                };
                if ui
                    .timeline_item(row, item, group == 0, group + 1 == STAGES.len())
                    .clicked
                {
                    first = rows.len();
                    selected = group;
                    folded.remove(&group);
                }
                rows.push((group, 0));
                if !folded.contains(&group) {
                    rows.extend((1..=24).map(|i| (group, i)));
                }
            }
            let picker = Rect::new(side.x, side.bottom() - 324., side.w, 324.);
            ui.paint.text(
                Rect::new(side.x, picker.y - 43., side.w, 30.),
                "强调色",
                heading,
            );
            if let Some(rgb) = ui.color_picker(picker, &mut hex) {
                accent = Some(readable(rgb, t.background, false));
            }

            let layout = StickyList::new(&rows, (list.h / 30.) as usize, |&(_, i)| i != 0);
            ui.scroll_list(list, &mut first, rows.len(), layout.capacity());
            let window = layout.window(first, |&(group, i)| (i != 0).then_some((group, 0)));
            for (j, (group, i)) in window
                .header
                .into_iter()
                .chain(window.body.iter().copied())
                .enumerate()
            {
                let row = Rect::new(list.x, list.y + 30. * j as f32, list.w - 14., 30.);
                let label = Rect::new(row.x + 32., row.y, row.w - 40., row.h);
                if i == 0 {
                    if ui.fold_header(row, group, &mut folded, FoldHeader::default(), |p| {
                        p.text(label, STAGES[group].1, Text::new(15., t.text).bold());
                    }) && j == 0
                    {
                        first = rows.partition_point(|&(g, _)| g < group);
                    }
                    continue;
                }
                let status = if i % 7 == 0 { "重试" } else { "完成" };
                let line = format!(
                    "batch_{:02}   {status}    {:3} ms",
                    i,
                    25 + group * 50 + i * 3
                );
                rich.highlight(&line, Some(&keywords), |k| {
                    if k == 0 {
                        Style::bold(t.accent)
                    } else {
                        Style::underlined(0xffbf98)
                    }
                });
                let grid = Grid {
                    size: 15.,
                    base: Style::normal(t.muted),
                    background: t.background,
                    highlight: t.accent,
                };
                rich.draw(&mut ui.paint, &mut mono, label, &line, 0..line.len(), grid);
            }
            ui.window_frame(true);
        })
}

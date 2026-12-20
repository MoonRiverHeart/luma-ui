use super::{Group, VideoMap, view::button};
use luma_ui::{Key, Rect as R, Text, Ui, mix};

impl VideoMap {
    pub(super) fn settings(&mut self, ui: &mut Ui, safe: R, counts: [usize; 4]) {
        let t = ui.theme;
        let w = (safe.w - 16.).min(368.);
        let h = (safe.h - 12.).min(396.);
        let r = R::new(safe.right() - w - 8., safe.y + 6., w, h);
        let outside = ui.clickable_at(safe, |_, _, _| {});
        ui.clickable_at(r, |_, _, _| {});
        ui.paint.panel(r, t);
        let s = r.inset(if h < 184. { 6. } else { 12. });
        let compact = h < 320.;
        let row = (s.h / if compact { 6. } else { 8. }).min(46.);
        let height = (row - 3.).min(36.);
        let slot = |i: usize| R::new(s.x, s.y + row * i as f32, s.w, height);
        let title = slot(0);
        ui.paint
            .text(title, "画布设置", ui.style().heading(17., t.text));
        if button(
            ui,
            R::new(title.right() - 123., title.y, 57., height),
            "重置",
            false,
        ) {
            self.preferences = Default::default();
            self.slots.clear();
            ui.request_redraw();
        }
        if button(
            ui,
            R::new(title.right() - 60., title.y, 60., height),
            "完成",
            true,
        ) || outside
            || ui.shortcut(Key::Escape)
        {
            self.settings_open = false;
            ui.request_redraw();
            return;
        }
        let prefs = &mut self.preferences;
        let old_directions = (prefs.directional, prefs.directions);
        let pair = |i: usize| {
            let w = (s.w - 6.) * 0.5;
            R::new(
                s.x + (i % 2) as f32 * (w + 6.),
                slot(1 + i / 2).y,
                w,
                height,
            )
        };
        for (i, (name, enabled)) in [
            ("特效", &mut prefs.effects),
            ("方向混排", &mut prefs.directional),
            ("光影流动", &mut prefs.flow),
            ("圆圈阴影", &mut prefs.shadows),
        ]
        .into_iter()
        .enumerate()
        {
            let pos = pair(i);
            if compact {
                if button(ui, pos, name, *enabled) {
                    *enabled = !*enabled;
                    ui.request_redraw();
                }
            } else {
                ui.at(R::new(pos.x + 4., pos.cy() - 14., pos.w - 8., 28.), |ui| {
                    ui.switch(name, enabled);
                });
            }
        }
        let visual = slot(3);
        let third = (visual.w + 4.) / 3.;
        let slot3 = |i: usize| R::new(visual.x + third * i as f32, visual.y, third - 4., height);
        if button(ui, slot3(0), "深色", self.dark) {
            self.dark = !self.dark;
            ui.request_redraw();
        }
        let high = ui.motion_mode() == luma_ui::MotionMode::Expressive;
        if button(ui, slot3(1), "高动效", high) {
            ui.set_motion_mode(if high {
                luma_ui::MotionMode::Standard
            } else {
                luma_ui::MotionMode::Expressive
            });
            ui.request_redraw();
        }
        ui.style_button(slot3(2));
        let comments = slot(4);
        ui.paint.text(comments, "长按评论", Text::new(14., t.text));
        for (i, label) in ["环绕", "发射"].into_iter().enumerate() {
            let b = R::new(
                comments.x + third * (i + 1) as f32,
                comments.y,
                third - 4.,
                height,
            );
            if button(ui, b, label, prefs.launch == (i == 1)) {
                prefs.launch = i == 1;
                ui.request_redraw();
            }
        }
        if !compact {
            ui.paint
                .text(slot(5), "拖动方向 · 点选交换来源", Text::new(14., t.muted));
        }
        let pos = slot(if compact { 5 } else { 6 });
        let pitch = (pos.w + 4.) / 4.;
        for (i, dir) in ["下", "上", "左", "右"].into_iter().enumerate() {
            let g = prefs.directions[i];
            let name = format!("{dir}·{}", g.short());
            let r = R::new(pos.x + pitch * i as f32, pos.y, pitch - 4., height);
            if ui.pressable(r, |p, r, hot, down| {
                p.control(
                    r,
                    10.,
                    mix(t.soft, g.color(), 0.18 + 0.12 * hot + 0.14 * down),
                );
                p.text(
                    r,
                    &name,
                    Text::new(if r.w < 59. { 11. } else { 13. }, t.text)
                        .bold()
                        .center(),
                );
            }) {
                prefs.cycle(i);
                ui.request_redraw();
            }
        }
        if !compact {
            let total = counts.iter().sum::<usize>().max(1) as f32;
            for (i, g) in Group::ALL.into_iter().enumerate() {
                let r = R::new(s.x + pitch * i as f32, slot(7).y, pitch - 4., height);
                let share = format!("{:.0}%", 100. * counts[i] as f32 / total);
                ui.paint.circle(r.cx() - 20., r.cy(), 4., g.color());
                ui.paint.text(
                    R::new(r.cx() - 13., r.y, 44., r.h),
                    &share,
                    Text::new(13., t.text),
                );
            }
        }
        if old_directions != (prefs.directional, prefs.directions) {
            self.slots.clear();
        }
    }
}

//! A touch-sized navigation bar that can also occupy a narrow side rail.
use crate::{Color, Painter, Rect, Text, Ui, mix};

impl Ui<'_> {
    /// Draw equal-sized destinations in a row (or a column for a tall rect).
    /// The icon callback receives the item index, center and foreground.
    /// Returns the tapped index, including a second tap on the selected item.
    pub fn navigation_bar(
        &mut self,
        area: Rect,
        labels: &[&str],
        selected: usize,
        mut icon: impl FnMut(&mut Painter, usize, f32, f32, Color),
    ) -> Option<usize> {
        if labels.is_empty() || area.w <= 0. || area.h <= 0. {
            return None;
        }
        let side = area.h > area.w;
        let n = labels.len() as f32;
        let w = if side { area.w } else { area.w / n };
        let h = if side { area.h / n } else { area.h };
        let slot = |i: f32| {
            if side {
                Rect::new(area.x, area.y + i * h, w, h)
            } else {
                Rect::new(area.x + i * w, area.y, w, h)
            }
        };
        let mut tapped = None;
        let mut focus = None;
        for i in 0..labels.len() {
            let hit = self
                .input
                .register(slot(i as f32), crate::input::Kind::Button);
            if hit.clicked {
                tapped = Some(i);
                self.request_redraw();
            }
            if hit.ring || hit.pressed {
                focus = Some(i);
            }
        }
        let active = tapped.unwrap_or_else(|| selected.min(labels.len() - 1));
        let t = self.theme;
        self.paint.panel(area, t);
        let pos = self.animate_control(active as f32, 165);
        let indicator = |r: Rect| {
            let width = (r.w - 6.).clamp(0., 72.);
            let height = (r.h - 8.).clamp(0., 52.);
            Rect::new(r.cx() - width / 2., r.cy() - height / 2., width, height)
        };
        self.paint
            .control(indicator(slot(pos)), 14., mix(t.surface, t.accent, 0.15));
        for (i, label) in labels.iter().enumerate() {
            let r = slot(i as f32);
            if Some(i) == focus {
                self.paint
                    .control(indicator(r), 14., mix(t.surface, t.accent, 0.23));
            }
            let color = if i == active { t.accent } else { t.muted };
            let compact = h < 46.;
            icon(
                &mut self.paint,
                i,
                r.cx(),
                r.cy() - if compact { 0. } else { 8. },
                color,
            );
            if !compact {
                self.paint.text(
                    Rect::new(r.x, r.cy() + 4., w, 19.),
                    label,
                    Text::new(12., color).bold().center(),
                );
            }
        }
        tapped
    }
}

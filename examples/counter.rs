use luma_ui::{Rect, Ui};

pub fn show(ui: &mut Ui, count: &mut i64) {
    let b = ui.content_bounds();
    let w = 368_f32.min(b.w);
    ui.panel(Rect::new(b.cx() - w / 2., b.cy() - 90., w, 180.), |ui| {
        let text = ui.style().heading(42., ui.theme.accent).center();
        let n = ui.take(66.);
        ui.paint.text(n, &count.to_string(), text);
        ui.row(44., |ui| {
            if ui.button("− 1") {
                *count = count.saturating_sub(1);
            }
            if ui.button("+ 1") {
                *count = count.saturating_add(1);
            }
            if ui.button("重置") {
                *count = 0;
            }
        });
    });
}

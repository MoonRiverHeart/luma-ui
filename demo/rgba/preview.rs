//! The desktop binary and the three mobile hosts draw this same view.
use luma_ui::{
    Painter, Rect, Text, Ui,
    color_picker::{ColorPicker, Rgba},
    viewport::{ScaleMode, Viewport},
};

const PRESETS: [u32; 7] = [
    0xff665c, 0xffa044, 0xffd250, 0x32c8a1, 0x64bef5, 0x7654ee, 0xee69b0,
];
const MODES: [ScaleMode; 3] = [ScaleMode::Fit, ScaleMode::Fill, ScaleMode::Stretch];

pub struct Preview {
    pub(crate) picker: ColorPicker,
    mode: usize,
    mark: [f32; 2],
}

impl Default for Preview {
    fn default() -> Self {
        Self {
            picker: ColorPicker::new(Rgba::from_packed(0x64bef5cc)),
            mode: 0,
            mark: [0.5, 0.5],
        }
    }
}

impl Preview {
    pub fn show(&mut self, ui: &mut Ui, area: Rect) {
        let gap = if area.w < 700. { 12. } else { 18. };
        let (canvas, controls) = if area.w >= 620. || (area.w >= 448. && area.w > area.h) {
            let width = (area.w * 0.36).clamp(238., 350.);
            let x = area.right() - width;
            (
                Rect::new(area.x, area.y, x - area.x - gap, area.h),
                Rect::new(x, area.y, width, area.h),
            )
        } else {
            let height = (area.h * 0.53).clamp(216., 408.).min(area.h);
            let y = area.bottom() - height;
            (
                Rect::new(area.x, area.y, area.w, y - area.y - gap),
                Rect::new(area.x, y, area.w, height),
            )
        };
        for r in [canvas, controls] {
            ui.paint.rounded(r, 18., ui.theme.border);
            ui.paint.rounded(r.inset(1.), 17., ui.theme.surface);
        }
        let pad = if controls.h >= 450. {
            22.
        } else if controls.h >= 250. {
            14.
        } else {
            7.
        };
        // Handle the picker first so the preview changes in the same frame.
        ui.at(controls.inset(pad), |ui| self.editor(ui));
        self.canvas(ui, canvas.inset(pad));
    }

    fn editor(&mut self, ui: &mut Ui) {
        let t = ui.theme;
        let tall = ui.available().h >= 420.;
        if ui.available().h < 202. {
            ui.rgba_picker(&mut self.picker);
            return;
        }
        ui.gap = if tall { 18. } else { 8. };
        let header = ui.take(32.);
        let title = if header.w >= 271. {
            "RGBA 调色板"
        } else {
            "RGBA"
        };
        ui.paint.text(header, title, Text::new(18., t.text).bold());
        let sample = Rect::new(header.right() - 156., header.y, 92., header.h);
        if let Some(color) = ui.eyedropper(sample) {
            self.picker.set_color(color);
        }
        let reset = Rect::new(header.right() - 56., header.y, 56., header.h);
        if ui.clickable(reset, |p, hover, down| {
            p.rounded(reset, 8., if hover { t.border } else { t.soft });
            p.text(
                reset,
                "重置",
                Text::new(14., if down { t.pressed } else { t.accent }).center(),
            );
        }) {
            *self = Self::default();
        }
        ui.rgba_picker(&mut self.picker);
        if ui.available().h < 36. {
            return;
        }
        if tall {
            let title = ui.available();
            ui.paint.text(
                Rect::new(title.x, title.y, title.w, 20.),
                "预设颜色",
                Text::new(14., t.muted),
            );
            ui.space(26.);
        }
        let row = ui.take(36.);
        let step = row.w / PRESETS.len() as f32;
        for (i, rgb) in PRESETS.into_iter().enumerate() {
            let r = Rect::new(row.x + step * i as f32, row.y, step, row.h);
            let color = self.picker.color();
            let radius = (step * 0.5 - 5.).min(13.);
            if ui.clickable(r, |p, hover, down| {
                if color.rgb() == rgb || hover {
                    p.circle(
                        r.cx(),
                        r.cy(),
                        radius + 4.,
                        if hover { t.muted } else { t.text },
                    );
                    p.circle(r.cx(), r.cy(), radius + 2., t.surface);
                }
                p.circle(r.cx(), r.cy(), if down { radius - 2. } else { radius }, rgb);
            }) {
                let mut next = Rgba::from_packed(rgb << 8);
                next.set(luma_ui::color_picker::Channel::Alpha, color.channels()[3]);
                self.picker.set_color(next);
            }
        }

        let color = self.picker.color();
        if tall {
            ui.separator();
        }
        if ui.available().h >= 90. {
            let info = ui.take(23.);
            ui.paint
                .text(info, "合成结果", Text::new(15., t.text).bold());
            let alpha = format!("不透明度 {:.0}%", color.channels()[3] * 100.);
            ui.paint.text(info, &alpha, Text::new(14., t.muted).right());
        }
        let r = ui.available();
        if r.h >= 46. {
            let w = (r.w - 12.) / 2.;
            for (x, label, bg) in [(r.x, "白底", 0xffffff), (r.right() - w, "黑底", 0)] {
                let result = color.over(bg);
                let swatch = Rect::new(x, r.y, w, r.h - 24.);
                ui.paint.rounded(swatch, 9., t.border);
                ui.paint.rounded(swatch.inset(1.), 8., result);
                let caption = Rect::new(x, swatch.bottom() + 4., w, 20.);
                ui.paint.text(
                    caption,
                    &format!("{label}  #{result:06X}"),
                    Text::new(13., t.muted),
                );
            }
        }
    }

    fn canvas(&mut self, ui: &mut Ui, r: Rect) {
        if r.h < 110. {
            self.draw_view(ui, r);
            return;
        }
        let t = ui.theme;
        let width = if r.w >= 410. { 246. } else { r.w };
        let modes = Rect::new(r.right() - width, r.y, width, 42.);
        if r.w >= 410. {
            ui.paint.text(
                Rect::new(r.x, r.y, r.w, 42.),
                "视口预览",
                Text::new(18., t.text).bold(),
            );
            let badge = Rect::new(r.x + 86., r.y + 9., 54., 24.);
            ui.paint.rounded(badge, 6., t.soft);
            ui.paint
                .text(badge, "16 : 9", Text::new(13., t.muted).bold().center());
        }
        ui.at(modes, |ui| {
            ui.segmented(&["Fit", "Fill", "Stretch"], &mut self.mode)
        });
        let gap = if r.h >= 420. { 18. } else { 10. };
        let room = Rect::new(r.x, modes.bottom() + gap, r.w, r.h - 66. - 2. * gap);
        let frame = self.draw_view(ui, room);
        let footer = Rect::new(r.x, r.bottom() - 24., r.w, 24.);
        let [u, v] = self.mark;
        let uv = format!("U  {u:.3}     V  {v:.3}");
        ui.paint.text(footer, &uv, Text::new(14., t.text).bold());
        if r.w < 228. {
            return;
        }
        let [w, h] = frame.extent;
        let status = if frame.project(self.mark).is_none() {
            "标记已裁剪".into()
        } else {
            format!("{w} x {h} px")
        };
        ui.paint
            .text(footer, &status, Text::new(13., t.muted).right());
    }

    fn draw_view(&mut self, ui: &mut Ui, area: Rect) -> Viewport {
        let color = self.picker.color();
        let response = ui.viewport(area, [16, 9], MODES[self.mode], |p, frame| {
            p.rounded(frame.area, 0., 0x1e2432);
            checkerboard(p, frame, color);
        });
        if let Some(uv) = response.released {
            self.mark = uv;
        }
        // Project after processing the release, so the mark and its readout agree.
        if let Some([x, y]) = response.view.project(self.mark) {
            ui.paint.circle(x, y, 10., 0x202333);
            ui.paint.circle(x, y, 8.5, 0xffffff);
            ui.paint.circle(x, y, 5., 0x202333);
            ui.paint.circle(x, y, 2., 0xffffff);
        }
        response.view
    }
}

// The grid lives in the source image. Fit keeps its squares, Fill clips them,
// and Stretch changes their aspect ratio. Snap shared edges to physical pixels.
fn checkerboard(p: &mut Painter, frame: Viewport, color: Rgba) {
    let r = frame.image;
    let uv = frame.uv;
    let light = color.over(0xf0f1f5);
    let dark = color.over(0xa1a4ac);
    p.rounded(r, 0., light);
    if light == dark {
        return;
    }
    let scale = p.scale();
    let snap = |x: f32| (x * scale).round() / scale;
    let x = |i| snap(r.x + (i as f32 / 32. - uv.x) / uv.w * r.w).clamp(r.x, r.right());
    let y = |i| snap(r.y + (i as f32 / 18. - uv.y) / uv.h * r.h).clamp(r.y, r.bottom());
    for j in 0..18 {
        for i in (j % 2..32).step_by(2) {
            let cell = Rect::new(x(i), y(j), x(i + 1) - x(i), y(j + 1) - y(j));
            if cell.w > 0. && cell.h > 0. {
                p.rounded(cell, 0., dark);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use luma_ui::{Context, Event, Pixmap};

    #[test]
    fn release_in_letterbox_is_ignored_and_cropping_preserves_the_mark() {
        let mut ctx = Context::default();
        let mut image = Pixmap::new(320, 240).unwrap();
        let mut demo = Preview::default();
        let mut draw = |mode, events: &[Event]| {
            demo.mode = mode;
            for event in events {
                ctx.event(event.clone());
            }
            let mut point = None;
            ctx.render(&mut image, 1., |ui| {
                let frame = demo.draw_view(ui, Rect::new(0., 0., 320., 240.));
                point = frame.project(demo.mark);
            });
            (demo.mark, point)
        };
        let click = |x, y| [Event::Move(x, y), Event::Down, Event::Up];
        draw(0, &[]);
        let picked = draw(0, &click(20., 75.));
        assert_eq!(picked, ([0.0625, 0.25], Some([20., 75.])));
        assert_eq!(draw(0, &click(85., 12.)), picked);
        assert_eq!(draw(1, &[]), (picked.0, None));
        assert_eq!(draw(2, &[]), (picked.0, Some([20., 60.])));
        assert_eq!(draw(0, &[]), picked);
    }

    #[test]
    fn presets_preserve_alpha_and_reset_restores_the_original_view() {
        let mut demo = Preview::default();
        let mut ctx = Context::default();
        let mut image = Pixmap::new(1060, 572).unwrap();
        let mut draw = |events: &[Event]| {
            for event in events {
                ctx.event(event.clone());
            }
            ctx.render(&mut image, 1., |ui| demo.show(ui, ui.available()));
            (demo.picker.color().packed(), demo.mode, demo.mark)
        };
        let click = |x, y| [Event::Move(x, y), Event::Down, Event::Up];
        let start = draw(&[]);
        assert_eq!(draw(&click(824., 236.)).0, 0x64bef580);
        assert_eq!(draw(&click(734., 316.)).0, 0xff665c80);
        assert_eq!(draw(&click(525., 63.)).1, 1);
        assert_ne!(draw(&click(112., 270.)).2, start.2);
        assert_eq!(draw(&click(990., 58.)), start);
    }
}

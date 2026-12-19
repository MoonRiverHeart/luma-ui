//! Application state and UI, identical on all three hosts.
use crate::landscape::{Landscape, Scene};
use crate::preview::Preview;
use luma_ui::{Pixmap, Rect, Text, Ui};

pub struct App {
    night: bool,
    stars: bool,
    palette: usize,
    altitude: f32,
    seed: u32,
    layer: Option<Landscape>,
    rgba: Preview,
    show_rgba: bool,
    pub request_image: bool,
    pub image: Option<Pixmap>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            night: false,
            stars: true,
            palette: 1,
            altitude: 56.,
            seed: 752,
            layer: None,
            rgba: Preview::default(),
            show_rgba: false,
            request_image: false,
            image: None,
        }
    }
}

impl App {
    pub fn release_images(&mut self) {
        self.layer = None;
        self.image = None;
    }

    pub fn show(&mut self, ui: &mut Ui) {
        ui.dark_mode(self.night);
        let b = ui.content_bounds();
        let wide = b.w >= 570. && b.w > b.h;
        let width = (b.w - 32.).min(if wide { 960. } else { 490. });
        let x = b.x + (b.w - width) / 2.;
        let t = ui.theme;
        if width < 244. || b.h < 235. {
            ui.paint
                .text(b, "Luma UI", Text::new(22., t.accent).bold().center());
            return;
        }
        let top = b.y + if b.h < 350. || b.y > 0. { 6. } else { 12. };
        if let Some(image) = &self.image {
            let cancel = Rect::new(b.right() - 78., top, 62., 34.);
            let area = Rect::new(b.x, top + 42., b.w, b.bottom() - top - 42.);
            ui.paint.text(
                Rect::new(b.x + 16., top, b.w - 100., 34.),
                "拖动取色，松开确认",
                Text::new(15., t.text),
            );
            if ui.clickable(cancel, |p, _, _| {
                p.text(cancel, "取消", Text::new(16., t.accent).center())
            }) {
                self.image = None;
            } else if let Some(color) = ui.image_eyedropper(area, image) {
                self.rgba.picker.set_color(color);
                self.image = None;
                ui.request_redraw();
            }
            return;
        }
        if self.show_rgba {
            let pick = Rect::new(x, top, (width - 176.).min(120.), 34.);
            self.request_image |= ui.clickable(pick, |p, hover, _| {
                p.control(pick, 10., if hover { t.hover } else { t.accent });
                p.text(
                    pick,
                    "图片取色",
                    Text::new(14., t.on_accent()).bold().center(),
                );
            });
        } else {
            ui.style_button(Rect::new(x + width - 242., top, 66., 34.));
            if width >= 284. {
                let logo = Rect::new(x, top, 34., 34.);
                ui.paint.control(logo, 10., t.accent);
                ui.paint.line(
                    &[
                        (x + 7., top + 22.),
                        (x + 15., top + 10.),
                        (x + 23., top + 23.),
                    ],
                    3.1,
                    0xffffff,
                );
                ui.paint.line(
                    &[
                        (x + 15., top + 23.),
                        (x + 22., top + 13.),
                        (x + 27., top + 21.),
                    ],
                    3.1,
                    luma_ui::mix(t.accent, 0xffffff, 0.72),
                );
                let room = width - 242. - 44. - 9.;
                let text = ui.style().heading(20., t.text);
                if let Some(label) = ["Luma UI", "Luma"]
                    .into_iter()
                    .find(|label| ui.paint.measure(label, text) <= room)
                {
                    ui.paint
                        .text(Rect::new(x + 44., top, room, 34.), label, text);
                }
            }
        }
        let page = Rect::new(x + width - 169., top, 66., 34.);
        if ui.clickable(page, |p, hover, down| {
            p.control(page, 10., if hover { t.border } else { t.soft });
            p.text(
                page,
                if self.show_rgba { "风景" } else { "RGBA" },
                Text::new(15., if down { t.pressed } else { t.accent })
                    .bold()
                    .center(),
            );
        }) {
            self.show_rgba = !self.show_rgba;
        }
        ui.at(Rect::new(x + width - 91., top + 3., 91., 28.), |ui| {
            ui.switch("深色", &mut self.night);
        });

        let y = top + if b.h < 350. { 42. } else { 54. };
        let bottom = b.bottom().min(ui.bounds().bottom() - 12.);
        let room = bottom - y;
        if self.show_rgba {
            self.rgba.show(ui, Rect::new(x, y, width, room));
            return;
        }
        let (art, controls) = if wide {
            let w = (width * 0.47).min(385.);
            (
                Rect::new(x, y, width - w - 16., room),
                Rect::new(x + width - w, y, w, room),
            )
        } else {
            let gap = if room < 484. { 10. } else { 18. };
            let h = (room * 0.48).clamp(246., 358.).min(room);
            // Let the landscape absorb the extra height on tall phones.
            let scene = (room - h - gap).max(0.);
            let panel_y = if scene > 30. { bottom - h } else { y };
            (
                Rect::new(x, y, width, scene),
                Rect::new(x, panel_y, width, bottom - panel_y),
            )
        };
        self.settings(ui, controls);
        if art.h > 30. {
            self.preview(ui, art);
        }
    }

    fn settings(&mut self, ui: &mut Ui, r: Rect) {
        let t = ui.theme;
        ui.paint.panel(r, t);
        let inset = if r.h < 250. { 10. } else { 18. };
        let area = r.inset(inset);
        let head = area.h >= 250.;
        let gap =
            ((area.h - 169. - if head { 26. } else { 0. }) / if head { 5. } else { 4. }).max(0.);
        ui.at(area, |ui| {
            ui.gap = 0.;
            if head {
                let row = ui.take(26.);
                ui.paint
                    .text(row, "画面设置", ui.style().heading(18., t.text));
                let reset = Rect::new(row.right() - 50., row.y, 50., row.h);
                if ui.clickable(reset, |p, _, down| {
                    p.text(
                        reset,
                        "重置",
                        Text::new(14., if down { t.pressed } else { t.accent }).right(),
                    )
                }) {
                    let initial = Self::default();
                    self.stars = initial.stars;
                    self.palette = initial.palette;
                    self.altitude = initial.altitude;
                    self.seed = initial.seed;
                }
                ui.space(gap);
            }
            ui.segmented(&["晨曦", "黄昏", "月夜"], &mut self.palette);
            ui.space(gap);
            let row = ui.take(23.);
            ui.paint.text(
                row,
                if self.palette == 2 {
                    "月亮高度"
                } else {
                    "太阳高度"
                },
                Text::new(15., t.text),
            );
            ui.space(gap * 0.35);
            ui.slider(&mut self.altitude, 0.0..=100.);
            ui.paint.text(
                row,
                &format!("{:.0}%", self.altitude),
                Text::new(15., t.accent).bold().right(),
            );
            ui.space(gap * 0.65);
            ui.switch("显示星光", &mut self.stars);
            ui.space((ui.available().h - 44.).max(0.));
            if ui.button("换一幅风景") {
                self.seed = self.seed.wrapping_add(12345);
                self.altitude = (self.seed.wrapping_mul(7919) % 74 + 16) as f32;
            }
        });
    }

    fn preview(&mut self, ui: &mut Ui, r: Rect) {
        let s = ui.paint.scale();
        let scene = Scene {
            palette: self.palette,
            paper: ui.style() != luma_ui::Style::CLASSIC,
            stars: self.stars,
            seed: self.seed,
            radius: 17. * s,
            size: [
                (r.w * s).round().max(1.) as u32,
                (r.h * s).round().max(1.) as u32,
            ],
        };
        scene.draw(&mut ui.paint, &mut self.layer, r, self.altitude);
        let label = ["晨光湖畔", "暮色山谷", "静夜星河"][self.palette];
        if r.h >= 135. {
            let y = r.bottom() - 68.;
            for (i, c) in scene.swatches().into_iter().skip(2).enumerate() {
                ui.paint.circle(r.x + 25. + i as f32 * 13., y, 4., c);
            }
            ui.paint.text(
                Rect::new(r.x + 20., y + 9., r.w - 40., 42.),
                label,
                Text::new(26., 0xffffff).bold(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use luma_ui::{Context, MobileSurface};

    #[test]
    fn tall_and_wide_previews_use_the_full_available_height() {
        for (width, height, top, bottom, preview_height) in [
            (400, 960, 0, 0, 506),
            (400, 960, 48, 34, 442),
            (950, 620, 0, 0, 542),
        ] {
            let font = include_bytes!("../assets/LumaSubset.ttf");
            let mut surface = MobileSurface::new(Context::with_font(font.to_vec()).unwrap());
            surface.set_safe_insets(0, top, 0, bottom);
            let mut app = App::default();
            surface
                .render(width, height, 1., |ui| app.show(ui))
                .unwrap();
            assert_eq!(app.layer.unwrap().scene.size[1], preview_height);
        }
    }
}

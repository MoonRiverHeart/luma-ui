//! Application state and UI, identical on all three hosts.
use crate::landscape::{Landscape, Scene};
use luma_ui::{Rect, Text, Theme, Ui};

pub struct App {
    night: bool,
    stars: bool,
    palette: usize,
    altitude: f32,
    seed: u32,
    layer: Option<Landscape>,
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
        }
    }
}

impl App {
    pub fn release_images(&mut self) {
        self.layer = None;
    }

    pub fn show(&mut self, ui: &mut Ui) {
        if self.night {
            ui.theme = Theme::DARK;
            ui.clear(ui.theme.background);
        }
        let b = ui.bounds();
        let wide = b.w >= 570. && b.w > b.h;
        let width = (b.w - 32.).min(if wide { 960. } else { 490. });
        let x = (b.w - width) / 2.;
        let t = ui.theme;
        if width < 244. || b.h < 235. {
            ui.paint
                .text(b, "Luma UI", Text::new(22., t.accent).bold().center());
            return;
        }
        let top = if b.h < 350. { 6. } else { 15. };
        let logo = Rect::new(x, top, 34., 34.);
        ui.paint.rounded(logo, 10., t.accent);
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
            0xd9d2ff,
        );
        ui.paint.text(
            Rect::new(x + 44., top, 115., 34.),
            "Luma UI",
            Text::new(21., t.text).bold(),
        );
        ui.at(Rect::new(x + width - 91., top + 3., 91., 28.), |ui| {
            ui.switch("深色", &mut self.night);
        });

        let y = top + if b.h < 350. { 42. } else { 54. };
        let room = b.h - y - 14.;
        let (art, controls) = if wide {
            let w = (width * 0.47).min(385.);
            let h = room.min(465.);
            let start = y + (room - h) * 0.5;
            (
                Rect::new(x, start, width - w - 16., h),
                Rect::new(x + width - w, start, w, h),
            )
        } else {
            let gap = if room < 484. { 10. } else { 18. };
            let h = (room * 0.48).clamp(246., 358.).min(room);
            let scene = (room - h - gap).clamp(0., 420.);
            (
                Rect::new(x, y, width, scene),
                Rect::new(x, y + scene + gap, width, h),
            )
        };
        self.settings(ui, controls);
        if art.h > 30. {
            self.preview(ui, art);
        }
    }

    fn settings(&mut self, ui: &mut Ui, r: Rect) {
        let t = ui.theme;
        ui.paint.rounded(r, 18., t.border);
        ui.paint.rounded(r.inset(1.), 17., t.surface);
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
                    .text(row, "画面设置", Text::new(18., t.text).bold());
                let reset = Rect::new(row.right() - 50., row.y, 50., row.h);
                if ui.clickable(reset, |p, _, down| {
                    p.text(
                        reset,
                        "重置",
                        Text::new(14., if down { t.pressed } else { t.accent }).right(),
                    )
                }) {
                    *self = Self {
                        night: self.night,
                        ..Self::default()
                    };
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
            stars: self.stars,
            seed: self.seed,
            radius: 17. * s,
            size: [
                (r.w * s).round().max(1.) as u32,
                (r.h * s).round().max(1.) as u32,
            ],
        };
        if self.layer.as_ref().is_none_or(|old| old.scene != scene) {
            self.layer = Some(scene.render());
        }
        let image = self
            .layer
            .as_mut()
            .unwrap()
            .image(self.altitude.round() as u8);
        ui.paint.image(r.x, r.y, image);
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

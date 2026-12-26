//! Application state and UI, identical on all three hosts.
use crate::landscape::{Landscape, Scene};
use crate::{
    demos::Demos,
    nav::{self, Page, TABS},
    preview::Preview,
};
use luma_ui::{Pixmap, Rect, Text, Ui};

#[derive(Default)]
pub enum Edition {
    #[default]
    Demo,
    Video,
    Moments(Box<crate::moments::Gallery>),
    Desktop(Box<crate::shell::Desktop>),
}

pub struct App {
    pub edition: Edition,
    night: bool,
    stars: bool,
    palette: usize,
    altitude: f32,
    seed: u32,
    layer: Option<Landscape>,
    rgba: Preview,
    pub(crate) page: Page,
    last: Page,
    pub(crate) demos: Demos,
    pub request_image: bool,
    pub image: Option<Pixmap>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            edition: Edition::Demo,
            night: false,
            stars: true,
            palette: 1,
            altitude: 56.,
            seed: 752,
            layer: None,
            rgba: Preview::default(),
            page: Page::Gallery,
            last: Page::Gallery,
            demos: Demos::default(),
            request_image: false,
            image: None,
        }
    }
}

impl App {
    pub fn release_images(&mut self) {
        if let Edition::Desktop(shell) = &mut self.edition {
            shell.release_images();
        }
        self.demos.suspend();
        self.layer = None;
        self.image = None;
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let b = ui.content_bounds();
        match &mut self.edition {
            Edition::Desktop(shell) => {
                if let Some(img) = self.image.take() {
                    shell.import(img)
                }
                shell.show(ui, true);
                return;
            }
            Edition::Video => {
                self.demos.video.show_app(ui, false);
                self.demos.video.native_player(ui, None);
                return;
            }
            Edition::Moments(gallery) => {
                ui.dark_mode(gallery.dark);
                let bar = Rect::new(b.x + 12., b.y + 5., b.w - 24., 36.);
                gallery.draw_toolbar(ui, bar);
                let top = bar.bottom() + 9.;
                gallery.show(
                    ui,
                    Rect::new(bar.x, top, bar.w, b.bottom() - top - 8.),
                    true,
                );
                return;
            }
            Edition::Demo => {}
        }
        ui.dark_mode(self.night);
        let t = ui.theme;
        if b.w < 276. || b.h < 235. {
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
        let (b, bar) = nav::layout(b);
        let wide = b.w >= 448. && b.w > b.h;
        let width = (b.w - 32.).min(if wide { 960. } else { 490. });
        let x = b.cx() - width / 2.;
        // A navigation tap schedules the new page for the next frame.
        // This frame finishes the old body with the updated navigation.
        let page = self.page;
        let y = top + if b.h < 350. { 42. } else { 52. };
        ui.transition_page(page as usize, Rect::new(b.x, y, b.w, b.bottom() - y));
        let tab = TABS
            .iter()
            .position(|p| *p == page)
            .unwrap_or(TABS.len() - 1);
        if let Some(i) = ui.navigation_bar(bar, &TABS.map(Page::title), tab, |p, i, x, y, c| {
            TABS[i].icon(p, x, y, c)
        }) {
            self.page = TABS[i];
        }
        if page != self.last {
            ui.reset_page_motion();
            if self.last == Page::Gallery {
                self.layer = None;
            }
            self.demos.leave(self.last);
            self.last = page;
        }
        let compact = width < 312.;
        let label = Rect::new(x, top, width - if compact { 174. } else { 246. }, 34.);
        if page == Page::Rgba {
            self.request_image |= ui.clickable(
                Rect {
                    w: label.w.min(112.),
                    ..label
                },
                |p, r, _| {
                    let pick = Rect {
                        w: label.w.min(112.),
                        ..label
                    };
                    p.control(pick, 10., if r { t.hover } else { t.accent });
                    p.text(
                        pick,
                        "图片取色",
                        Text::new(14., t.on_accent()).bold().center(),
                    );
                },
            );
        } else if compact && page == Page::All {
            crate::shared::motion_button(ui, label);
        } else if page == Page::Gallery {
            let logo = Rect::new(x, top, 34., 34.);
            ui.paint.control(logo, 10., t.accent);
            Page::Gallery.icon(&mut ui.paint, logo.cx(), logo.cy(), t.on_accent());
            if label.w >= 92. {
                ui.paint.text(
                    Rect::new(x + 42., top, label.w - 42., 34.),
                    if label.w >= 122. { "Luma UI" } else { "Luma" },
                    ui.style().heading(19., t.text),
                );
            }
        } else {
            let title = match page {
                Page::Music => "Luma Music",
                Page::Atlas => "Atlas",
                Page::All => "全部示例",
                _ => page.title(),
            };
            ui.paint.text(
                label,
                if label.w < 110. { page.title() } else { title },
                ui.style()
                    .heading(if label.w < 80. { 16. } else { 19. }, t.text),
            );
        }
        if !compact {
            crate::shared::motion_button(ui, Rect::new(x + width - 238., top, 66., 34.));
        }
        ui.style_button(Rect::new(x + width - 166., top, 66., 34.));
        ui.at(Rect::new(x + width - 91., top + 3., 91., 28.), |ui| {
            ui.switch("深色", &mut self.night);
        });
        let bottom = b.bottom().min(ui.bounds().bottom() - 10.);
        let room = bottom - y;
        let body = Rect::new(x, y, width, room);
        match page {
            Page::Gallery => {}
            Page::Rgba => return self.rgba.show(ui, body),
            Page::All => {
                if let Some(page) = nav::launcher(ui, body) {
                    self.page = page;
                }
                return;
            }
            page => return self.demos.show(page, ui, body),
        }
        let (art, controls) = if wide {
            let w = (width * 0.47).min(385.);
            (
                Rect::new(x, y, width - w - 16., room),
                Rect::new(x + width - w, y, w, room),
            )
        } else {
            let gap = if room < 484. { 10. } else { 18. };
            let h = (room * 0.48).clamp(226., 358.).min(room);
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
            (400, 960, 0, 0, 436),
            (400, 960, 48, 34, 365),
            (950, 620, 0, 0, 546),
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

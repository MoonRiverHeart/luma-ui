mod landscape;

use landscape::{Landscape, Scene};
#[cfg(any(feature = "snapshot", test))]
use luma_ui::Pixmap;
use luma_ui::{Color, Painter, Rect, Text, Theme, Ui, Window};
use tiny_skia::PathBuilder;

const SIZE: [u32; 2] = [1000, 664];

struct Gallery {
    dark: bool,
    title: String,
    palette: usize,
    height: f32,
    show_title: bool,
    stars: bool,
    seed: u32,
    layer: Option<Landscape>,
}

impl Default for Gallery {
    fn default() -> Self {
        Self {
            dark: false,
            title: "暮色山谷".into(),
            palette: 1,
            height: 56.,
            show_title: true,
            stars: true,
            seed: 752,
            layer: None,
        }
    }
}

impl Gallery {
    fn show(&mut self, ui: &mut Ui) {
        let b = ui.bounds();
        if self.dark {
            ui.theme = Theme::DARK;
            ui.clear(ui.theme.background);
        }
        let margin = (b.w * 0.032).clamp(20., 48.);
        let width = (b.w - 2. * margin).min(1250.);
        let left = (b.w - width) / 2.;
        self.header(ui, left);
        let gap = 24.;
        let right = (width * 0.395).clamp(324., 430.);
        let h = (b.h - 104. - margin).min(700.);
        let y = 104. + (b.h - 104. - margin - h) / 2.;
        ui.panel(Rect::new(left + width - right, y, right, h), |ui| {
            self.controls(ui)
        });
        ui.panel(Rect::new(left, y, width - right - gap, h), |ui| {
            self.preview(ui)
        });
    }

    fn header(&mut self, ui: &mut Ui, x: f32) {
        let t = ui.theme;
        let w = ui.bounds().w;
        let p = &mut ui.paint;
        p.rounded(Rect::new(0., 0., w, 75.), 0., t.border);
        p.rounded(Rect::new(0., 0., w, 74.), 0., t.surface);
        p.rounded(Rect::new(x, 19., 36., 36.), 11., t.accent);
        p.line(
            &[(x + 8., 41.), (x + 16., 29.), (x + 25., 43.)],
            3.4,
            0xffffff,
        );
        p.line(
            &[(x + 16., 43.), (x + 23., 33.), (x + 28., 41.)],
            3.4,
            0xd8d3ff,
        );
        p.text(
            Rect::new(x + 48., 17., 108., 40.),
            "Luma UI",
            Text::new(23., t.text).bold(),
        );
        p.rounded(Rect::new(x + 158., 25., 1., 24.), 0., t.border);
        p.text(
            Rect::new(x + 179., 17., 154., 40.),
            "基础组件预览",
            Text::new(16., t.muted),
        );
        let mx = w - x - 139.;
        p.circle(mx, 37., 9., t.muted);
        p.circle(mx + 3.7, 33.6, 8.4, t.surface);
        p.line(&[(mx + 3., 30.), (mx + 3., 34.)], 1.4, t.muted);
        p.line(&[(mx + 1., 32.), (mx + 5., 32.)], 1.4, t.muted);
        ui.at(Rect::new(w - x - 118., 23., 118., 28.), |ui| {
            ui.switch("深色模式", &mut self.dark);
        });
    }

    fn controls(&mut self, ui: &mut Ui) {
        let t = ui.theme;
        let area = ui.available();
        let gap = ((area.h - 310.) / 6.).max(0.);
        ui.gap = 0.;
        let header = ui.take(28.);
        let (x, y) = (header.x + 11., header.cy());
        for (dy, dx) in [(-7., -3.), (0., 4.), (7., -1.)] {
            ui.paint
                .line(&[(x - 9., y + dy), (x + 9., y + dy)], 1.8, t.accent);
            ui.paint.circle(x + dx, y + dy, 3.4, t.accent);
            ui.paint.circle(x + dx, y + dy, 1.5, t.surface);
        }
        ui.paint.text(
            Rect::new(x + 22., header.y, 150., header.h),
            "组件面板",
            Text::new(19., t.text).bold(),
        );
        let reset = Rect::new(area.right() - 64., header.y, 64., 28.);
        if ui.clickable(reset, |p, hover, _| {
            let c = if hover { t.accent } else { t.muted };
            let (x, y) = (reset.x + 14., reset.cy());
            let mut path = PathBuilder::new();
            path.move_to(x - 6., y - 1.);
            path.cubic_to(x - 5., y - 9., x + 6., y - 9., x + 6., y);
            path.cubic_to(x + 6., y + 7., x - 2., y + 8., x - 5., y + 4.);
            p.stroke(&path.finish().unwrap(), 1.7, c);
            p.line(
                &[(x - 6.5, y - 5.7), (x - 6.5, y - 0.5), (x - 2., y - 0.5)],
                1.7,
                c,
            );
            p.text(reset, "重置", Text::new(14., c).right());
        }) {
            *self = Self {
                dark: self.dark,
                ..Self::default()
            };
        }
        ui.space(gap);
        ui.label("卡片标题");
        ui.space(9.);
        ui.input(&mut self.title, "输入标题");
        ui.space(gap);
        ui.label("场景配色");
        ui.space(9.);
        ui.segmented(&["晨曦", "黄昏", "月夜"], &mut self.palette);
        ui.space(gap);
        let label = ui.take(23.);
        let name = if self.palette == 2 {
            "月亮高度"
        } else {
            "太阳高度"
        };
        ui.paint.text(label, name, Text::new(15., t.text));
        ui.space(9.);
        ui.slider(&mut self.height, 0.0..=100.);
        ui.paint.text(
            label,
            &format!("{:.0}%", self.height),
            Text::new(15., t.accent).bold().right(),
        );
        ui.space(gap);
        ui.separator();
        ui.space(gap);
        ui.row(28., |ui| {
            ui.checkbox("显示标题", &mut self.show_title);
            ui.space(area.w / 2. - ui.available().x + area.x + 9.);
            ui.checkbox("显示星光", &mut self.stars);
        });
        ui.space(ui.available().h - 44.);
        if ui.icon_button("随机风景", dice) {
            self.seed = self.seed.wrapping_add(12345);
            self.height = (self.seed.wrapping_mul(7919) % 74 + 16) as f32;
        }
    }

    fn preview(&mut self, ui: &mut Ui) {
        let t = ui.theme;
        let area = ui.available();
        let header = ui.take(28.);
        let (x, y) = (header.x + 1., header.cy());
        let p = &mut ui.paint;
        p.stroke(
            &Rect::new(x, y - 8.5, 19., 17.).rounded_path(4.).unwrap(),
            1.9,
            t.accent,
        );
        p.line(
            &[
                (x + 1., y + 4.),
                (x + 6., y - 1.),
                (x + 10., y + 3.),
                (x + 14., y - 1.),
                (x + 18., y + 3.),
            ],
            1.8,
            t.accent,
        );
        p.circle(x + 12., y - 4., 1.8, t.accent);
        p.text(
            Rect::new(x + 32., header.y, 150., header.h),
            "画布预览",
            Text::new(19., t.text).bold(),
        );
        let badge = Rect::new(area.right() - 84., y - 13., 84., 26.);
        let (bg, fg) = if self.dark {
            (0x203e3c, 0x5be3b6)
        } else {
            (0xe6f9f2, 0x128364)
        };
        p.rounded(badge, 13., bg);
        p.circle(badge.x + 14., y, 3.5, fg);
        p.text(
            Rect::new(badge.x + 24., badge.y, 58., badge.h),
            "实时更新",
            Text::new(12., fg).bold(),
        );

        let art = Rect::new(area.x, header.bottom() + 20., area.w, area.h - 98.);
        let s = p.scale();
        let scene = Scene {
            seed: self.seed,
            stars: self.stars,
            palette: self.palette,
            size: [
                (art.w * s).round().max(1.) as u32,
                (art.h * s).round().max(1.) as u32,
            ],
            radius: 12. * s,
        };
        if self.layer.as_ref().is_none_or(|layer| layer.scene != scene) {
            self.layer = Some(scene.render());
        }
        let image = self
            .layer
            .as_mut()
            .unwrap()
            .image(self.height.round() as u8);
        p.image(art.x, art.y, image);
        if self.show_title && !self.title.is_empty() {
            let x = art.x + 27.;
            let y = art.bottom() - 83.;
            p.line(&[(x, y), (x + 23., y)], 1.8, 0xffffff);
            let name = ["D A W N", "D U S K", "N I G H T"][self.palette];
            p.text(
                Rect::new(x + 33., y - 10., 120., 20.),
                name,
                Text::new(12., 0xffffff).bold(),
            );
            p.text(
                Rect::new(x, y + 11., art.w - 50., 47.),
                &self.title,
                Text::new(32., 0xffffff).bold(),
            );
        }
        let footer = Rect::new(area.x, area.bottom() - 28., area.w, 28.);
        p.text(footer, "当前色板", Text::new(14., t.muted));
        for (i, c) in scene.swatches().into_iter().rev().enumerate() {
            let r = Rect::new(
                footer.right() - 26. - i as f32 * 34.,
                footer.y + 1.,
                26.,
                26.,
            );
            p.rounded(r, 7., c);
        }
    }
}

fn dice(p: &mut Painter, x: f32, y: f32, c: Color) {
    p.stroke(
        &Rect::new(x - 8., y - 8., 16., 16.)
            .rounded_path(4.)
            .unwrap(),
        1.7,
        c,
    );
    for i in [-3.7, 0., 3.7] {
        p.circle(x + i, y + i, 1.25, c);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut gallery = Gallery::default();
    #[cfg(feature = "snapshot")]
    if let Some(file) = std::env::args().nth(1) {
        let mut ctx = luma_ui::Context::default();
        let mut pixels = Pixmap::new(SIZE[0] * 2, SIZE[1] * 2).unwrap();
        gallery.dark = std::env::args().any(|s| s == "--dark");
        ctx.render(&mut pixels, 2., |ui| gallery.show(ui));
        pixels.save_png(file)?;
        return Ok(());
    }
    Window::new("Luma UI", SIZE)
        .min_size([780, 600])
        .run(|ui| gallery.show(ui))
}

#[cfg(test)]
mod tests;

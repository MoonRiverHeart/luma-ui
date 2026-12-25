//! Luma 绘制命令与保留模式画布的转换，共享同一个字体图集。

use crate::{Canvas, Color, Layout, Point, Rect, Style};
use luma_ui::{controls::ControlPainter, Rect as LumaRect, Theme};

pub use luma_ui::controls;

pub(crate) fn rgb(color: Color) -> u32 {
    crate::theme::pack_rgba(color) >> 8
}

pub(crate) fn color(rgb: u32) -> Color {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color::from_rgba(r, g, b, 255)
}

/// 从编辑器当前语义色派生，保持 C# 的主题角色编号和主题切换行为。
pub fn theme() -> Theme {
    let t = crate::theme::colors();
    Theme {
        background: rgb(t.canvas),
        surface: rgb(t.panel),
        soft: rgb(t.active),
        border: rgb(t.border_strong),
        text: rgb(t.text_primary),
        muted: rgb(t.text_secondary),
        accent: rgb(t.accent),
        hover: rgb(t.accent_hover),
        pressed: rgb(t.button_primary_pressed),
    }
}

/// 把控件的局部范围换算成 Luma 逻辑尺寸。父级位置由 WidgetTree 处理。
pub fn bounds(layout: &Layout, scale: f32) -> LumaRect {
    LumaRect::new(0., 0., layout.width / scale, layout.height / scale)
}

pub struct ScaledCanvas<'a, 'font> {
    canvas: &'a mut Canvas<'font>,
    scale: f32,
}

impl<'a, 'font> ScaledCanvas<'a, 'font> {
    pub fn new(canvas: &'a mut Canvas<'font>, scale: f32) -> Self {
        Self { canvas, scale }
    }

    pub fn text(&mut self, r: LumaRect, text: &str, style: &crate::TextStyle) {
        self.canvas.draw_text(self.rect(r), text, style);
    }

    pub fn caption(&mut self, r: LumaRect, text: &str, style: &crate::TextStyle) {
        self.canvas.draw_caption(self.rect(r), text, style);
    }

    pub fn rect(&self, r: LumaRect) -> Rect {
        let s = self.scale;
        Rect::new(r.x * s, r.y * s, r.w * s, r.h * s)
    }
}

impl ControlPainter for ScaledCanvas<'_, '_> {
    fn style(&self) -> luma_ui::Style {
        luma_ui::Style::CLASSIC
    }
    fn rounded(&mut self, r: LumaRect, radius: f32, rgb: u32) {
        if r.w > 0. && r.h > 0. {
            self.canvas.draw_rect(
                self.rect(r),
                &Style::new().with_background(color(rgb)).with_border(
                    Color::transparent(),
                    0.,
                    radius * self.scale,
                ),
            );
        }
    }

    fn line(&mut self, points: &[(f32, f32)], width: f32, rgb: u32) {
        let s = self.scale;
        let point = |(x, y): (f32, f32)| Point::new(x * s, y * s);
        for segment in points.windows(2) {
            self.canvas
                .draw_line(point(segment[0]), point(segment[1]), color(rgb), width * s);
        }
    }
}

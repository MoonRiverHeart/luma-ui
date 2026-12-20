//! 控件的公共绘制层。宿主提供逻辑坐标、输入状态和主题，保留自己的
//! 窗口、字体、裁剪和事件循环。普通 Luma 应用仍然直接使用 `Ui`。

use crate::{Color, Painter, Rect, Theme, mix};

/// 由软件画布或宿主的命令缓冲区实现，颜色使用 0xRRGGBB。
pub trait ControlPainter {
    /// Override for custom hosts using a different preset.
    fn style(&self) -> crate::Style {
        crate::Style::default()
    }
    fn control(&mut self, rect: Rect, fallback: f32, color: Color) {
        self.rounded(rect, self.style().radius(rect, fallback), color);
    }
    /// Draw an opaque face inside a one-unit border.
    fn framed(&mut self, rect: Rect, radius: f32, edge: Color, face: Color) {
        self.rounded(rect, radius, edge);
        self.rounded(rect.inset(1.), (radius - 1.).max(0.), face);
    }
    fn rounded(&mut self, rect: Rect, radius: f32, color: Color);
    fn line(&mut self, points: &[(f32, f32)], width: f32, color: Color);
    fn circle(&mut self, x: f32, y: f32, radius: f32, color: Color) {
        self.rounded(
            Rect::new(x - radius, y - radius, 2. * radius, 2. * radius),
            radius,
            color,
        );
    }
}

impl ControlPainter for Painter<'_> {
    fn style(&self) -> crate::Style {
        Painter::style(self)
    }
    fn framed(&mut self, rect: Rect, radius: f32, edge: Color, face: Color) {
        Painter::framed(self, rect, radius, edge, face)
    }
    fn rounded(&mut self, rect: Rect, radius: f32, color: Color) {
        Painter::rounded(self, rect, radius, color);
    }
    fn line(&mut self, points: &[(f32, f32)], width: f32, color: Color) {
        Painter::line(self, points, width, color);
    }
    fn circle(&mut self, x: f32, y: f32, radius: f32, color: Color) {
        Painter::circle(self, x, y, radius, color);
    }
}

/// 指针按下后移出按钮时恢复常态。
pub fn button_color(t: Theme, hover: bool, down: bool) -> Color {
    if down && hover {
        t.pressed
    } else if hover {
        t.hover
    } else {
        t.accent
    }
}

/// 输入框的外框和底色。光标、选区和输入法由宿主处理。
pub fn input_frame(p: &mut impl ControlPainter, r: Rect, t: Theme, hover: bool, focused: bool) {
    let color = if focused || hover { t.accent } else { t.border };
    p.control(r, 9., color);
    p.control(r.inset(if focused { 1.8 } else { 1. }), 8., t.surface);
}

pub const CHECK_SIZE: f32 = 19.;
pub const CHECK_LABEL_OFFSET: f32 = 28.;

/// 返回文字区域。无动画的宿主可将 progress 直接设为 0 或 1。
pub fn checkbox(
    p: &mut impl ControlPainter,
    r: Rect,
    t: Theme,
    checked: bool,
    hover: bool,
    progress: f32,
) -> Rect {
    let progress = if progress.is_finite() {
        progress.clamp(0., 1.)
    } else {
        u8::from(checked) as f32
    };
    let color = if hover {
        t.hover
    } else {
        mix(t.border, t.accent, progress)
    };
    let cy = r.cy();
    let s = (r.h.min(r.w) / CHECK_SIZE).min(1.);
    let size = CHECK_SIZE * s;
    let box_rect = Rect::new(r.x, cy - size * 0.5, size, size);
    p.control(box_rect, 5. * s, color);
    if progress < 1. {
        p.control(
            box_rect.inset(1.5 * s),
            3.5 * s,
            mix(t.surface, color, progress),
        );
    }
    if progress > 0. {
        // Trace both strokes at approximately uniform speed, including on reversal.
        let a = (r.x + 4.5 * s, cy);
        let b = (r.x + 8. * s, cy + 3.5 * s);
        let c = (r.x + 14.5 * s, cy - 3.5 * s);
        let ink = mix(t.surface, t.on_accent(), (progress * 2.).min(1.));
        if progress < 1. / 3. {
            let t = progress * 3.;
            p.line(
                &[a, (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)],
                2. * s,
                ink,
            );
        } else {
            let t = (progress * 3. - 1.) * 0.5;
            p.line(
                &[a, b, (b.0 + (c.0 - b.0) * t, b.1 + (c.1 - b.1) * t)],
                2. * s,
                ink,
            );
        }
    }
    Rect::new(r.x + CHECK_LABEL_OFFSET, r.y, r.w - CHECK_LABEL_OFFSET, r.h)
}

/// 拖动和绘制共用同一条轨道，避免滑块位置和鼠标位置不一致。
#[derive(Clone, Copy)]
pub struct SliderTrack {
    rect: Rect,
    radius: f32,
    travel: f32,
}

impl SliderTrack {
    pub fn new(rect: Rect) -> Self {
        let radius = 10_f32.min(rect.h * 0.5).min((rect.w - 1.).max(0.) * 0.5);
        Self {
            rect,
            radius,
            travel: (rect.w - 2. * radius).max(1.),
        }
    }

    /// 返回未截断的比例，宿主在键盘微调或步长取整后限制范围。
    pub fn fraction_at(self, x: f32) -> f32 {
        (x - self.rect.x - self.radius) / self.travel
    }

    pub fn paint(self, p: &mut impl ControlPainter, t: Theme, fraction: f32, active: bool) {
        self.paint_emphasis(p, t, fraction, u8::from(active) as f32);
    }

    pub(crate) fn paint_emphasis(
        self,
        p: &mut impl ControlPainter,
        t: Theme,
        fraction: f32,
        emphasis: f32,
    ) {
        let r = self.rect;
        if self.radius <= 0. {
            return;
        }
        let x = r.x + self.radius + self.travel * fraction.clamp(0., 1.);
        let half = self.radius.min(3. + (emphasis - 1.).max(0.) * 0.5);
        let track = Rect::new(r.x, r.cy() - half, r.w, 2. * half);
        p.rounded(track, half, t.soft);
        p.rounded(
            Rect {
                w: x - r.x,
                ..track
            },
            half,
            t.accent,
        );
        let radius = (self.radius + emphasis).min(r.h / 2.);
        p.circle(x, r.cy(), radius, mix(t.accent, t.hover, emphasis.min(1.)));
        p.circle(x, r.cy(), self.radius * 0.72, t.surface);
    }
}

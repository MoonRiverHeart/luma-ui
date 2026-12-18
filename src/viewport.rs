//! 画布、视频和渲染纹理共用的视口。布局与输入使用逻辑坐标，extent 为物理像素。
//! UV 原点位于左上角，纵轴向下。黑边和右、下边界不参与拾取。

use crate::{Painter, Pixmap, Rect, Ui, dock::Drag, input::Kind};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ScaleMode {
    /// 显示完整内容并居中留边。
    #[default]
    Fit,
    /// 按原比例铺满，裁去超出的部分。
    Fill,
    /// 两个轴分别缩放，适合按容器尺寸实时渲染的纹理。
    Stretch,
}

/// 目标区域、实际可见图像和源图像的归一化采样范围。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub area: Rect,
    pub image: Rect,
    pub uv: Rect,
    pub extent: [u32; 2],
}

impl Viewport {
    /// source 可以是图像像素尺寸，也可以是 [16, 9] 等比例。
    /// 空区域、空源图或非法缩放产生不可交互的空视口。
    pub fn new(area: Rect, source: [u32; 2], mode: ScaleMode, scale: f32) -> Self {
        let empty = || Self {
            area,
            image: Rect::new(0., 0., 0., 0.),
            uv: Rect::new(0., 0., 0., 0.),
            extent: [0, 0],
        };
        if source.contains(&0)
            || !scale.is_finite()
            || scale <= 0.
            || ![area.x, area.y, area.right(), area.bottom()]
                .iter()
                .all(|f| f.is_finite())
        {
            return empty();
        }
        // 先确定可用的整数像素数，FBO 和绘制目标共用该尺寸。
        let w = (area.w * scale).floor();
        let h = (area.h * scale).floor();
        if w < 1. || h < 1. || w >= u32::MAX as f32 || h >= u32::MAX as f32 {
            return empty();
        }
        let aspect = source[0] as f32 / source[1] as f32;
        let mut uv = Rect::new(0., 0., 1., 1.);
        let (width, height) = match mode {
            ScaleMode::Fit => (
                (h * aspect).round().clamp(1., w),
                (w / aspect).round().clamp(1., h),
            ),
            ScaleMode::Fill => {
                let u = (w / h / aspect).min(1.);
                let v = (h / w * aspect).min(1.);
                uv = Rect::new((1. - u) * 0.5, (1. - v) * 0.5, u, v);
                (w, h)
            }
            ScaleMode::Stretch => (w, h),
        };
        let image = Rect::new(
            area.x + ((w - width) * 0.5).floor() / scale,
            area.y + ((h - height) * 0.5).floor() / scale,
            width / scale,
            height / scale,
        );
        Self {
            area,
            image,
            uv,
            extent: [width as u32, height as u32],
        }
    }

    /// 将屏幕点映射回原图 UV，裁剪和留边与绘制保持一致。
    pub fn pick(self, point: [f32; 2]) -> Option<[f32; 2]> {
        if !self.image.contains(point) {
            return None;
        }
        Some([
            self.uv.x + (point[0] - self.image.x) / self.image.w * self.uv.w,
            self.uv.y + (point[1] - self.image.y) / self.image.h * self.uv.h,
        ])
    }

    /// 将源图像 UV 投影到可见区域，适合绘制标注和操纵柄。
    pub fn project(self, uv: [f32; 2]) -> Option<[f32; 2]> {
        if !self.uv.contains(uv) {
            return None;
        }
        Some([
            self.image.x + (uv[0] - self.uv.x) / self.uv.w * self.image.w,
            self.image.y + (uv[1] - self.uv.y) / self.uv.h * self.image.h,
        ])
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ViewportResponse {
    pub view: Viewport,
    /// 当前鼠标或触点的源图像 UV。
    pub hover: Option<[f32; 2]>,
    /// 持有拖动时为真，指针离开图像后 hover 为空。
    pub pressed: bool,
    /// 点击或拖动结束时的 UV。移出图像释放或取消时为空。
    pub released: Option<[f32; 2]>,
    /// 仅在指针位于图像内时包含滚轮增量。
    pub scroll: f32,
}

impl Ui<'_> {
    /// 在居中的可见范围内用应用自己的绘制代码呈现内容。
    pub fn viewport(
        &mut self,
        area: Rect,
        source: [u32; 2],
        mode: ScaleMode,
        draw: impl FnOnce(&mut Painter<'_>, Viewport),
    ) -> ViewportResponse {
        let view = Viewport::new(area, source, mode, self.paint.scale());
        let hit = self.input.register(view.image, Kind::Viewport);
        let hover = self.input.pointer.and_then(|p| view.pick(p));
        let mut released = None;
        for &(_, drag) in self.input.drags.iter().filter(|(id, _)| *id == hit.id) {
            match drag {
                Drag::Release(point) => released = view.pick(point),
                Drag::Cancel => released = None,
                _ => {}
            }
        }
        if !view.extent.contains(&0) {
            self.paint.rounded(area, 0., 0);
            draw(&mut self.paint, view);
        }
        ViewportResponse {
            view,
            hover,
            pressed: hit.pressed,
            released,
            scroll: if hover.is_some() {
                self.scroll_delta()
            } else {
                0.
            },
        }
    }

    /// 使用原图尺寸计算宽高比，按可见 UV 范围采样图像。
    pub fn image_viewport(
        &mut self,
        area: Rect,
        pixels: &Pixmap,
        mode: ScaleMode,
    ) -> ViewportResponse {
        self.viewport(area, [pixels.width(), pixels.height()], mode, |p, v| {
            p.image_region(v.image, pixels, v.uv);
        })
    }
}

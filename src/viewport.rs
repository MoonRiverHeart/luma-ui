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

/// An immutable source with one cached viewport raster. Replace the wrapper
/// when the image changes. This keeps repeated zoom-lens drags inexpensive.
pub struct CachedImage {
    pixels: std::sync::Arc<Pixmap>,
    raster: Option<(Rect, Pixmap)>,
}

impl CachedImage {
    pub fn new(pixels: Pixmap) -> Self {
        Self {
            pixels: std::sync::Arc::new(pixels),
            raster: None,
        }
    }

    pub fn pixels(&self) -> &Pixmap {
        &self.pixels
    }

    fn paint(&mut self, p: &mut Painter, v: Viewport) {
        let [w, h] = v.extent;
        if p.scene.is_some() {
            // The retained surface already stores the scaled result. Restore
            // just the pixels under a moving overlay from the immutable source.
            self.raster = None;
            p.rounded(v.area, 0., 0);
            p.record_image(v.image, v.uv, &self.pixels);
            return;
        }
        // Bound the extra raster to 16 MiB. Avoid rebuilding it on every resize.
        if p.is_resizing() || u64::from(w) * u64::from(h) > 4 * 1024 * 1024 {
            p.rounded(v.area, 0., 0);
            p.image_region(v.image, &self.pixels, v.uv);
            return;
        }
        if self
            .raster
            .as_ref()
            .is_none_or(|(uv, raster)| *uv != v.uv || raster.width() != w || raster.height() != h)
        {
            let Some(mut scaled) = Pixmap::new(w, h) else {
                return;
            };
            // The image viewport always composites over opaque black.
            scaled.fill(tiny_skia::Color::BLACK);
            Painter::resample(
                &mut scaled,
                Rect::new(0., 0., w as f32, h as f32),
                1.,
                &self.pixels,
                v.uv,
                None,
            );
            self.raster = Some((v.uv, scaled));
        }
        // The cached pixels are opaque, so only clear the letterbox bars.
        let a = v.area;
        let i = v.image;
        let s = p.scale();
        if [
            a.x,
            a.y,
            a.right(),
            a.bottom(),
            i.x,
            i.y,
            i.right(),
            i.bottom(),
        ]
        .iter()
        .all(|n| (n * s).fract() == 0.)
        {
            for bar in [
                Rect::new(a.x, a.y, a.w, i.y - a.y),
                Rect::new(a.x, i.bottom(), a.w, a.bottom() - i.bottom()),
                Rect::new(a.x, i.y, i.x - a.x, i.h),
                Rect::new(i.right(), i.y, a.right() - i.right(), i.h),
            ] {
                if bar.w > 0. && bar.h > 0. {
                    p.rounded(bar, 0., 0);
                }
            }
        } else {
            p.rounded(a, 0., 0);
        }
        p.blit(v.image.x, v.image.y, &self.raster.as_ref().unwrap().1, true);
    }
}

impl Ui<'_> {
    /// As [Self::image_viewport], retaining one resampled static image.
    #[track_caller]
    pub fn cached_image_viewport(
        &mut self,
        area: Rect,
        image: &mut CachedImage,
        mode: ScaleMode,
    ) -> ViewportResponse {
        let area = self.widget_rect(area);
        let response =
            self.viewport_input(area, [image.pixels.width(), image.pixels.height()], mode);
        if !response.view.extent.contains(&0) {
            image.paint(&mut self.paint, response.view);
        }
        response
    }

    /// 在居中的可见范围内用应用自己的绘制代码呈现内容。
    #[track_caller]
    pub fn viewport(
        &mut self,
        area: Rect,
        source: [u32; 2],
        mode: ScaleMode,
        draw: impl FnOnce(&mut Painter<'_>, Viewport),
    ) -> ViewportResponse {
        self.viewport_with_background(area, source, mode, 0, draw)
    }

    /// Set the canvas colour directly to avoid painting the same background twice.
    #[track_caller]
    pub fn viewport_with_background(
        &mut self,
        area: Rect,
        source: [u32; 2],
        mode: ScaleMode,
        background: crate::Color,
        draw: impl FnOnce(&mut Painter<'_>, Viewport),
    ) -> ViewportResponse {
        let area = self.widget_rect(area);
        let response = self.viewport_input(area, source, mode);
        if !response.view.extent.contains(&0) {
            self.paint.rounded(area, 0., background);
            draw(&mut self.paint, response.view);
        }
        response
    }

    fn viewport_input(
        &mut self,
        area: Rect,
        source: [u32; 2],
        mode: ScaleMode,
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
    #[track_caller]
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

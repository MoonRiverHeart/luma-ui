//! 滚动网格的布局与命中。应用只需绘制 `visible()` 中的格子，内容可以是任意类型。
use crate::{Rect, Theme, controls::ControlPainter, mix};
use std::ops::Range;

/// 图库项的内容区域。文字与图片渲染由宿主提供。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub image: Rect,
    pub label: Rect,
}

impl Tile {
    /// 保持长宽比，在图片槽内居中。
    pub fn contain(self, width: f32, height: f32) -> Rect {
        if width <= 0. || height <= 0. {
            return Rect::default();
        }
        let scale = (self.image.w / width).min(self.image.h / height);
        let (w, h) = (width * scale, height * scale);
        Rect::new(self.image.cx() - w * 0.5, self.image.cy() - h * 0.5, w, h)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Grid {
    viewport: Rect,
    count: usize,
    columns: usize,
    size: [f32; 2],
    gap: f32,
    offset: f32,
    limit: f32,
}

impl Grid {
    /// 传入去除内边距后的视口。格子从左到右排列，滚动量与坐标使用同一单位。
    pub fn new(viewport: Rect, count: usize, size: [f32; 2], gap: f32, scroll: f32) -> Self {
        let size = size.map(|value| value.max(1.));
        let gap = gap.max(0.);
        let columns = (((viewport.w + gap) / (size[0] + gap) + 1e-6) as usize).max(1);
        let extent = count.div_ceil(columns) as f32 * (size[1] + gap) - gap;
        let limit = (extent - viewport.h).max(0.);
        let offset = scroll.max(0.).min(limit);
        Self {
            viewport,
            count,
            size,
            columns,
            gap,
            offset,
            limit,
        }
    }

    /// 以最小宽度计算列数，均分剩余宽度。过窄时只保留一列。
    pub fn adaptive(viewport: Rect, count: usize, size: [f32; 2], gap: f32, scroll: f32) -> Self {
        let mut grid = Self::new(viewport, count, size, gap, scroll);
        grid.size[0] = ((viewport.w + grid.gap) / grid.columns as f32 - grid.gap).max(1.);
        grid
    }

    /// 缩放时保留选中项，滚动距离不超过显示该项所需的距离。
    pub fn reveal(self, index: usize) -> f32 {
        if index >= self.count {
            return self.offset;
        }
        let cell = self.cell(index);
        let delta = if cell.y < self.viewport.y || cell.h > self.viewport.h {
            cell.y - self.viewport.y
        } else {
            (cell.bottom() - self.viewport.bottom()).max(0.)
        };
        (self.offset + delta).clamp(0., self.limit)
    }

    /// 在按比例显示的滚动指示器和宿主拖动逻辑之间共享几何。
    pub fn thumb(self, track: Rect, min_height: f32) -> Option<Rect> {
        if self.limit <= 0. || self.viewport.h <= 0. || track.h <= 0. {
            return None;
        }
        let height = (track.h * self.viewport.h / (self.viewport.h + self.limit))
            .max(min_height)
            .min(track.h);
        let y = track.y + (track.h - height) * self.offset / self.limit;
        Some(Rect::new(track.x, y, track.w, height))
    }

    /// 统一图库的选中、悬停和标题槽。图标、缩略图、文字均按返回的区域绘制。
    pub fn paint_tile(
        self,
        painter: &mut impl ControlPainter,
        index: usize,
        theme: Theme,
        hovered: bool,
        selected: bool,
    ) -> Tile {
        let cell = self.cell(index);
        let edge = if selected {
            theme.accent
        } else if hovered {
            mix(theme.border, theme.accent, 0.6)
        } else {
            theme.border
        };
        let face = if selected {
            mix(theme.surface, theme.accent, 0.22)
        } else if hovered {
            mix(theme.surface, theme.accent, 0.12)
        } else {
            theme.surface
        };
        let radius = painter.style().panel_radius.map_or(6., |r| r.min(14.));
        painter.rounded(cell, radius, edge);
        painter.rounded(cell.inset(1.), radius - 1., face);
        let caption = 22_f32.min(cell.h * 0.4);
        let image = Rect::new(cell.x, cell.y, cell.w, cell.h - caption).inset(2.);
        painter.rounded(
            image,
            radius - 2.,
            mix(theme.background, theme.border, 0.24),
        );
        Tile {
            image: image.inset(1.),
            label: Rect::new(
                cell.x + 3.,
                cell.bottom() - caption,
                cell.w - 6.,
                caption - 1.,
            ),
        }
    }

    pub fn offset(self) -> f32 {
        self.offset
    }
    pub fn max_offset(self) -> f32 {
        self.limit
    }

    pub fn visible(self) -> Range<usize> {
        if self.viewport.w <= 0. || self.viewport.h <= 0. {
            return 0..0;
        }
        let stride = self.size[1] + self.gap;
        let first_row = ((self.offset + self.gap) / stride).floor() as usize;
        let end_row = ((self.offset + self.viewport.h) / stride).ceil() as usize;
        let index = |row: usize| row.saturating_mul(self.columns).min(self.count);
        index(first_row)..index(end_row)
    }

    pub fn cell(self, i: usize) -> Rect {
        Rect::new(
            self.viewport.x + (i % self.columns) as f32 * (self.size[0] + self.gap),
            self.viewport.y + (i / self.columns) as f32 * (self.size[1] + self.gap) - self.offset,
            self.size[0],
            self.size[1],
        )
    }

    pub fn hit(self, point: [f32; 2]) -> Option<usize> {
        if !self.viewport.contains(point) {
            return None;
        }
        let col = ((point[0] - self.viewport.x) / (self.size[0] + self.gap)) as usize;
        let row = ((point[1] - self.viewport.y + self.offset) / (self.size[1] + self.gap)) as usize;
        let index = row.checked_mul(self.columns)?.checked_add(col)?;
        (col < self.columns && index < self.count && self.cell(index).contains(point))
            .then_some(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawn_cells_are_the_only_targets_after_scrolling() {
        let area = Rect::new(10., 25., 140., 64.);
        let grid = Grid::new(area, 5, [64., 64.], 8., 72.);
        assert_eq!(grid.visible(), 2..4);
        assert_eq!(grid.hit([11., 26.]), Some(2));
        assert_eq!(grid.hit([75., 26.]), None);
        assert_eq!(grid.hit([84., 26.]), Some(3));
        let end = Grid::new(area, 5, [64., 64.], 8., 999.);
        assert_eq!(end.visible(), 4..5);
        assert_eq!(end.hit([84., 26.]), None);
        assert_eq!(end.hit([10., 89.]), None);
    }

    #[test]
    fn adaptive_grid_distributes_width_and_keeps_targets_within_viewport() {
        let r = Rect::new(10., 25., 310., 60.);
        let grid = Grid::adaptive(r, 7, [88., 60.], 8., 0.);
        assert!((grid.cell(2).right() - r.right()).abs() < 1e-4);
        assert_eq!(grid.hit([319., 27.]), Some(2));
        assert_eq!(grid.hit([320., 27.]), None);
        let narrow = Grid::adaptive(Rect::new(0., 0., 54., 60.), 2, [88., 60.], 8., 0.);
        assert_eq!(narrow.cell(0).w, 54.);
        assert_eq!(narrow.hit([53., 10.]), Some(0));
        assert_eq!(grid.reveal(6), grid.max_offset());
        let last = Grid::adaptive(r, 7, [88., 60.], 8., grid.reveal(6));
        assert_eq!(last.hit([11., 26.]), Some(6));
        assert_eq!(last.thumb(r, 12.).unwrap().bottom(), r.bottom());
    }

    #[test]
    fn preview_slot_preserves_aspect_ratio() {
        let tile = Tile {
            image: Rect::new(10., 20., 80., 60.),
            label: Rect::default(),
        };
        assert_eq!(tile.contain(64., 64.), Rect::new(20., 20., 60., 60.));
        assert_eq!(tile.contain(100., 50.), Rect::new(10., 30., 80., 40.));
    }

    #[test]
    fn empty_or_hidden_grid_has_no_rows() {
        let grid = Grid::new(Rect::default(), 2000, [0., 0.], 0., 5.);
        assert!(grid.visible().is_empty());
        assert_eq!(grid.hit([0., 0.]), None);
        let empty = Grid::new(Rect::new(1., 2., 64., 64.), 0, [32., 32.], 4., 5.);
        assert_eq!(empty.offset(), 0.);
        assert_eq!(empty.visible(), 0..0);
    }
}

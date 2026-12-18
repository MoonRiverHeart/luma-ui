//! 滚动网格的布局与命中。应用只需绘制 `visible()` 中的格子，内容可以是任意类型。
use crate::Rect;
use std::ops::Range;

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
    fn empty_or_hidden_grid_has_no_rows() {
        let grid = Grid::new(Rect::default(), 2000, [0., 0.], 0., 5.);
        assert!(grid.visible().is_empty());
        assert_eq!(grid.hit([0., 0.]), None);
        let empty = Grid::new(Rect::new(1., 2., 64., 64.), 0, [32., 32.], 4., 5.);
        assert_eq!(empty.offset(), 0.);
        assert_eq!(empty.visible(), 0..0);
    }
}

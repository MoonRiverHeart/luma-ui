//! 可持久化的分栏状态。收起时保持展开比例，应用可直接保存 `expanded_ratio` 和 `collapsed`。
use crate::{Rect, dock::Split};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    First,
    Second,
}

#[derive(Clone, Copy, Debug)]
pub struct Fold {
    side: Side,
    limits: [f32; 2],
    expanded_ratio: f32,
    pub collapsed: bool,
}

impl Fold {
    pub fn new(side: Side, ratio: f32, min: f32, max: f32) -> Option<Self> {
        if !(0.0..=1.0).contains(&min) || !(min..=1.0).contains(&max) || !ratio.is_finite() {
            return None;
        }
        Some(Self {
            side,
            limits: [min, max],
            expanded_ratio: ratio.clamp(min, max),
            collapsed: false,
        })
    }

    pub fn expanded_ratio(self) -> f32 {
        self.expanded_ratio
    }

    /// 拖动与恢复文件共用相同的约束。收起期间写回的极值不能覆盖展开比例。
    pub fn remember(&mut self, ratio: f32) {
        if !self.collapsed && ratio.is_finite() {
            self.expanded_ratio = ratio.clamp(self.limits[0], self.limits[1]);
        }
    }

    pub fn apply(self, split: &mut Split) {
        let [min, max] = self.limits;
        if self.collapsed {
            let edge = if self.side == Side::First { 0.0 } else { 1.0 };
            split.set_limits(edge, edge);
        } else {
            split.set_limits(min, max);
            split.set_ratio(self.expanded_ratio);
        }
    }
}

/// 命中最上层的可见停靠区，按绘制顺序传入。可直接使用分栏或标签组的布局矩形。
pub fn drop_target<K>(zones: impl IntoIterator<Item = (K, Rect)>, pointer: [f32; 2]) -> Option<K> {
    zones
        .into_iter()
        .filter_map(|(id, bounds)| bounds.contains(pointer).then_some(id))
        .last()
}

/// 保留浮窗尺寸。小于浮窗的视口从左上角裁切，始终留出可拖动的标题。
pub fn constrain_window(viewport: Rect, window: Rect) -> Rect {
    Rect::new(
        window
            .x
            .clamp(viewport.x, (viewport.right() - window.w).max(viewport.x)),
        window
            .y
            .clamp(viewport.y, (viewport.bottom() - window.h).max(viewport.y)),
        window.w,
        window.h,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dock::Axis;

    #[test]
    fn either_pane_can_collapse_without_overwriting_saved_position() {
        for (side, edge) in [(Side::First, 0.), (Side::Second, 1.)] {
            let mut fold = Fold::new(side, 0.6, 0.2, 0.8).unwrap();
            let mut split = Split::new(Axis::Vertical, 0.3);
            fold.remember(0.7);
            fold.collapsed = true;
            fold.apply(&mut split);
            split.set_ratio(0.3);
            assert_eq!(split.split_ratio, edge);
            fold.remember(edge);
            fold.collapsed = false;
            fold.apply(&mut split);
            assert_eq!(split.split_ratio, 0.7);
            assert_eq!((split.min_ratio, split.max_ratio), (0.2, 0.8));
        }
        assert!(Fold::new(Side::First, f32::NAN, 0., 1.).is_none());
        assert!(Fold::new(Side::First, 0.2, 0.8, 0.1).is_none());
    }

    #[test]
    fn nested_targets_and_small_viewports() {
        let viewport = Rect::new(10., 20., 100., 50.);
        let zones = [(1, viewport), (2, viewport.inset(5.))];
        assert_eq!(drop_target(zones, [15., 25.]), Some(2));
        assert_eq!(drop_target(zones, [15., 70.]), None);
        assert_eq!(
            constrain_window(viewport, Rect::new(-20., 99., 110., 10.)),
            Rect::new(10., 60., 110., 10.)
        );
    }
}

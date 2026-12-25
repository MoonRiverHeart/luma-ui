//! Responsive command strips. Use the returned rectangles for both paint and
//! hit testing. Omitted actions can be exposed in an overflow menu or palette.
use crate::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Debug)]
pub struct Tool {
    pub anchor: Anchor,
    /// Preferred width in logical pixels. Zero hides the item.
    pub width: f32,
    /// Lower values disappear first. Ties keep earlier items.
    pub priority: u8,
}

/// Place items in declaration order within each group. Keep the middle group
/// centered until an edge group would collide with it, then slide it inward.
pub fn layout(area: Rect, gap: f32, tools: &[Tool]) -> Vec<Option<Rect>> {
    let gap = gap.max(0.);
    let mut result = vec![None; tools.len()];
    if area.w <= 0. || area.h <= 0. {
        return result;
    }
    let mut order: Vec<_> = tools
        .iter()
        .enumerate()
        .filter(|(_, t)| t.width > 0. && t.width.is_finite())
        .collect();
    order.sort_by_key(|(_, t)| std::cmp::Reverse(t.priority));
    let mut remaining = area.w + gap;
    let mut widths = [0.; 3];
    for (i, t) in order {
        let width = t.width + gap;
        if width <= remaining {
            remaining -= width;
            result[i] = Some(Rect::new(0., area.y, t.width, area.h));
            widths[t.anchor as usize] += width;
        }
    }
    let [left, mid, right] = widths;
    let center = (area.w - mid + gap) * 0.5;
    let mut x = [
        0.,
        center.max(left).min(left + remaining),
        area.w + gap - right,
    ];
    for (tool, r) in tools.iter().zip(&mut result) {
        if let Some(r) = r {
            let start = &mut x[tool.anchor as usize];
            r.x = area.x + *start;
            *start += r.w + gap;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn center_slides_and_secondary_actions_collapse_before_transport() {
        let tools = [
            Tool {
                anchor: Anchor::Start,
                width: 100.,
                priority: 2,
            },
            Tool {
                anchor: Anchor::Center,
                width: 80.,
                priority: 3,
            },
            Tool {
                anchor: Anchor::End,
                width: 50.,
                priority: 1,
            },
        ];
        for width in 1..=512 {
            let area = Rect::new(7., 8., width as f32, 28.);
            let r = layout(area, 6., &tools);
            assert_eq!(r[1].is_some(), width >= 80);
            let visible: Vec<_> = r.iter().flatten().collect();
            assert!(
                visible
                    .iter()
                    .all(|x| x.x >= area.x && x.right() <= area.right())
            );
            assert!(visible.windows(2).all(|p| p[0].right() + 6. <= p[1].x));
            if width >= 292 {
                assert_eq!(r[1].unwrap().cx(), area.cx());
            }
        }
    }
}

//! Borrowed windows over grouped rows. The application owns the data
//! and the set of collapsed keys, so filtering and persistence stay local.
use crate::{Color, Painter, Rect, Text, Ui, mix};
use std::{collections::HashSet, hash::Hash};

/// Layout for a list with a pinned group header. Build over visible rows
/// after filtering, wrapping and folding. Rows can be lightweight indices.
pub struct StickyList<'a, T> {
    rows: &'a [T],
    height: usize,
    capacity: usize,
}

/// At most one synthetic header, followed by a borrowed slice.
pub struct StickyWindow<'a, T> {
    pub header: Option<T>,
    pub body: &'a [T],
}

impl<'a, T> StickyList<'a, T> {
    /// Reserve a row only if the final viewport would begin inside a group.
    /// A single-row viewport always shows content.
    pub fn new(rows: &'a [T], height: usize, needs_header: impl FnOnce(&T) -> bool) -> Self {
        let tail = rows.len().saturating_sub(height);
        let reserve = height > 1 && rows.get(tail).is_some_and(needs_header);
        Self {
            rows,
            height,
            capacity: height - usize::from(reserve),
        }
    }

    /// Pass this capacity to the scrollbar, including when following the tail.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Resolve the pinned header for the first visible row. Return None for
    /// a natural header or an ungrouped row. No scan or allocation is needed.
    pub fn window(
        &self,
        first: usize,
        header_for: impl FnOnce(&T) -> Option<T>,
    ) -> StickyWindow<'a, T> {
        let start = first.min(self.rows.len().saturating_sub(self.capacity));
        let rows = &self.rows[start..];
        let header = if self.height > 1 {
            rows.first().and_then(header_for)
        } else {
            None
        };
        let count = self.height - usize::from(header.is_some());
        StickyWindow {
            header,
            body: &rows[..count.min(rows.len())],
        }
    }
}

#[derive(Clone, Copy)]
pub struct FoldHeader {
    pub selected: bool,
    pub highlight: Option<Color>,
    /// Horizontal offset of the disclosure sign. None hides it on a continuation.
    pub toggle_x: Option<f32>,
}

impl Default for FoldHeader {
    fn default() -> Self {
        Self {
            selected: false,
            highlight: None,
            toggle_x: Some(10.),
        }
    }
}

impl Ui<'_> {
    /// Paint a group header and toggle its stable key on activation.
    /// The caller draws the label and omits collapsed children on the next frame.
    pub fn fold_header<K: Hash + Eq>(
        &mut self,
        row: Rect,
        key: K,
        folded: &mut HashSet<K>,
        style: FoldHeader,
        label: impl FnOnce(&mut Painter),
    ) -> bool {
        let t = self.theme;
        let collapsed = folded.contains(&key);
        let clicked = self.clickable(row.inset(1.), |p, hover, _| {
            let background = if let Some(color) = style.highlight {
                mix(t.surface, color, 0.22)
            } else if style.selected || hover {
                mix(
                    t.surface,
                    t.accent,
                    if style.selected { 0.20 } else { 0.11 },
                )
            } else {
                t.soft
            };
            p.control(row.inset(1.), 5., background);
            if style.selected && p.style().control_radius.is_none() {
                p.rounded(Rect::new(row.x, row.y + 1., 3., row.h - 2.), 1., t.accent);
            }
            if let Some(x) = style.toggle_x {
                p.text(
                    Rect::new(row.x + x, row.y, 21., row.h),
                    if collapsed { "+" } else { "−" },
                    Text::new(16., t.accent),
                );
            }
            label(p);
        });
        if clicked && !folded.remove(&key) {
            folded.insert(key);
        }
        clicked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn viewport_keeps_tail_reachable_and_avoids_duplicate_headers() {
        let data = [0, 1, 2, 3, 0, 4, 5, 6];
        let list = StickyList::new(&data, 3, |item| *item != 0);
        assert_eq!(list.capacity(), 2);
        let header = |item: &i32| (*item != 0).then_some(0);
        let tail = list.window(usize::MAX, header);
        assert_eq!(tail.header, Some(0));
        assert_eq!(tail.body, [5, 6]);
        let group = list.window(4, header);
        assert_eq!(group.header, None);
        assert_eq!(group.body, [0, 4, 5]);
        for h in 0..=1 {
            let list = StickyList::new(&data, h, |_| true);
            let window = list.window(100, |_| panic!("no room for a header"));
            assert_eq!(window.body.len(), h);
        }
        let empty = StickyList::<i32>::new(&[], 5, |_| true);
        assert!(empty.window(8, header).body.is_empty());
    }
}

use super::cell_width;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// A selection in the original text. Both ends are UTF-8 byte offsets, so
/// rewrapping the text does not move the selection.
#[derive(Default)]
pub struct Selection {
    anchor: usize,
    head: usize,
}

impl Selection {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn set(&mut self, anchor: usize, head: usize) {
        self.anchor = anchor;
        self.head = head;
    }

    pub fn start(&mut self, offset: usize) {
        self.set(offset, offset);
    }

    pub fn extend(&mut self, offset: usize) {
        self.head = offset;
    }

    /// Ordered text range, even when dragging backwards across the anchor.
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    /// Intersect with a visual line and return offsets relative to that line.
    pub fn highlight(&self, line_start: usize, line: &str) -> Option<Range<usize>> {
        let range = self.range();
        let start = range.start.saturating_sub(line_start);
        let end = range.end.saturating_sub(line_start).min(line.len());
        (start < end && line.is_char_boundary(start) && line.is_char_boundary(end))
            .then_some(start..end)
    }

    /// Nearest insertion point in a visual line. Measure `x` in logical pixels
    /// from the left edge, then add the line's byte offset to the result.
    pub fn hit(line: &str, x: f32, size: f32) -> usize {
        if x <= 0. || x.is_nan() {
            return 0;
        }
        let cell = cell_width(size);
        let mut left = 0.;
        for (i, glyph) in line.grapheme_indices(true) {
            let cells = if glyph == "\t" { 4 } else { glyph.width() };
            let width = cells as f32 * cell;
            if x < left + width * 0.5 {
                return i;
            }
            left += width;
        }
        line.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backwards_drag_survives_wrap_and_preserves_newlines() {
        let text = "A中\n文B";
        let mut selection = Selection::default();
        selection.start(text.len() - 1);
        selection.extend(1);
        assert_eq!(&text[selection.range()], "中\n文");
        for cols in [2, 4] {
            let highlights: Vec<_> = crate::rich::ranges(text, cols)
                .into_iter()
                .filter_map(|r| {
                    let line = &text[r.clone()];
                    selection.highlight(r.start, line).map(|s| &line[s])
                })
                .collect();
            assert_eq!(highlights, ["中", "文"]);
        }
        selection.extend(text.len());
        assert_eq!(&text[selection.range()], "B");
        selection.clear();
        assert_eq!(selection.highlight(0, text), None);
        selection.set(1, 2);
        assert_eq!(selection.highlight(0, "中文"), None);
    }

    #[test]
    fn hit_snaps_to_whole_graphemes_and_four_cell_tabs() {
        let line = "e\u{301}中\t👨‍💻";
        let hit = |x| Selection::hit(line, x * cell_width(15.), 15.);
        assert_eq!(hit(-1.), 0);
        assert_eq!(hit(0.5), "e\u{301}".len());
        assert_eq!(hit(2.), "e\u{301}中".len());
        assert_eq!(hit(4.9), "e\u{301}中".len());
        assert_eq!(hit(7.9), "e\u{301}中\t".len());
        assert_eq!(hit(8.), line.len());
        assert_eq!(hit(100.), line.len());
    }
}

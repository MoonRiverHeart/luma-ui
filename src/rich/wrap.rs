use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// Byte ranges of visual lines for fixed-width cells. Tabs occupy four columns.
pub fn ranges(text: &str, columns: usize) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    split(text, columns.max(1), |range| lines.push(range));
    lines
}

/// Non-allocating variant of [`ranges`].
pub fn split(text: &str, columns: usize, mut emit: impl FnMut(Range<usize>)) {
    let columns = columns.max(1);
    // Most records are short and have no control characters. UTF-8 byte
    // length is an upper bound on their display width.
    if !text.as_bytes().contains(&b'\n') && !text.as_bytes().contains(&b'\t') {
        if text.len() <= columns {
            emit(0..text.len());
            return;
        }
        if text.is_ascii() {
            let mut start = 0;
            while start < text.len() {
                let mut end = start.saturating_add(columns).min(text.len());
                if end < text.len()
                    && columns >= 16
                    && text.as_bytes()[end].is_ascii_alphanumeric()
                    && let Some(pos) = text[end - columns / 4..end].rfind([' ', ',', '/'])
                {
                    end = end - columns / 4 + pos + 1;
                }
                emit(start..end);
                start = end;
            }
            return;
        }
    }
    let mut base = 0;
    for line in text.split('\n') {
        let mut start = base;
        let mut used = 0;
        for (i, grapheme) in line.grapheme_indices(true) {
            let width = if grapheme == "\t" {
                4
            } else {
                grapheme.width()
            };
            if used > 0 && used + width > columns {
                emit(start..base + i);
                start = base + i;
                used = 0;
            }
            used += width;
        }
        emit(start..base + line.len());
        base += line.len() + 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lines(s: &str, cols: usize) -> Vec<&str> {
        ranges(s, cols).into_iter().map(|r| &s[r]).collect()
    }

    #[test]
    fn no_phantom_rows_or_broken_graphemes() {
        assert_eq!(lines("123456", 3), ["123", "456"]);
        assert_eq!(lines("考试abc", 4), ["考试", "abc"]);
        assert_eq!(lines("e\u{301}👨‍💻考试", 3), ["e\u{301}👨‍💻", "考", "试"]);
        assert_eq!(lines("abc", 0), ["a", "b", "c"]);
        assert_eq!(lines("考", 1), ["考"]);
        assert_eq!(lines("12\t考", 4), ["12", "\t", "考"]);
        assert_eq!(lines("A\n\nB", 3), ["A", "", "B"]);
        assert_eq!(lines("", 3), [""]);
    }
}

//! Fixed-cell rich text. All style and search ranges address the original
//! UTF-8 string, so a visual wrap never changes search or copy offsets.
mod contrast;
mod keywords;
mod mono;
mod selection;
mod wrap;
use crate::{Color, Painter, Rect as R, mix};
pub use contrast::readable;
pub use keywords::Keywords;
pub use mono::{Face, Mono, SymbolFont, is_private_use};
use regex::Regex;
pub use selection::Selection;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
pub use wrap::{ranges, split};

pub fn cell_width(size: f32) -> f32 {
    ((size - 0.5).max(11.) * 0.605).round()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Style {
    pub fg: Color,
    pub bg: Option<Color>,
    pub face: Face,
    pub underline: bool,
}

impl Style {
    pub fn normal(fg: Color) -> Self {
        Self {
            fg,
            bg: None,
            face: Face::default(),
            underline: false,
        }
    }
    pub fn bold(fg: Color) -> Self {
        let mut style = Self::normal(fg);
        style.face.bold = true;
        style
    }
    pub fn italic(fg: Color) -> Self {
        let mut style = Self::normal(fg);
        style.face.italic = true;
        style
    }
    pub fn underlined(fg: Color) -> Self {
        Self {
            underline: true,
            ..Self::normal(fg)
        }
    }
}

/// A half-open UTF-8 byte range within the logical line.
pub struct Run {
    pub range: Range<usize>,
    pub style: Style,
}

/// Cell metrics and colours for one draw pass.
#[derive(Clone, Copy)]
pub struct Grid {
    pub size: f32,
    pub base: Style,
    pub background: Color,
    pub highlight: Color,
}

/// Reusable layers for one logical line. Keep each layer sorted and
/// non-overlapping. Keyword styles override syntax. Search paints last.
#[derive(Default)]
pub struct RichText {
    pub syntax: Vec<Run>,
    pub custom: Vec<Run>,
    pub matches: Vec<Range<usize>>,
}

impl RichText {
    /// Replace search results, merging adjacent ranges.
    pub fn search(&mut self, line: &str, search: Option<&Regex>) {
        self.matches.clear();
        if let Some(re) = search {
            for m in re.find_iter(line).filter(|m| !m.is_empty()) {
                if let Some(last) = self.matches.last_mut()
                    && last.end == m.start()
                {
                    last.end = m.end();
                } else {
                    self.matches.push(m.range());
                }
            }
        }
    }

    /// Replace custom styles, resolving each phrase group once per match.
    pub fn highlight(
        &mut self,
        line: &str,
        keywords: Option<&Keywords>,
        mut style: impl FnMut(usize) -> Style,
    ) {
        self.custom.clear();
        if let Some(keywords) = keywords {
            for (range, group) in keywords.find(line) {
                let style = style(group);
                if let Some(last) = self.custom.last_mut()
                    && last.range.end == range.start
                    && last.style == style
                {
                    last.range.end = range.end;
                } else {
                    self.custom.push(Run { range, style });
                }
            }
        }
    }

    /// Draw a single visual line. Use [`ranges`] to wrap and reuse these
    /// layers for each resulting byte range.
    pub fn draw<S: SymbolFont>(
        &self,
        p: &mut Painter,
        mono: &mut Mono<S>,
        area: R,
        value: &str,
        range: Range<usize>,
        grid: Grid,
    ) {
        let Some(part) = value.get(range.clone()) else {
            return;
        };
        if area.w < 1. || part.is_empty() {
            return;
        }
        let Grid {
            size,
            base,
            background,
            highlight,
        } = grid;
        let cw = cell_width(size);
        let fs = (size - 0.5).max(11.);
        let mut x = area.x;
        let runs = &self.syntax;
        let custom = &self.custom;
        let hits = &self.matches;
        let mut mark = custom.partition_point(|s| s.range.end <= range.start);
        let mut run = runs.partition_point(|s| s.range.end <= range.start);
        let mut hit = hits.partition_point(|s| s.end <= range.start);
        let mut draw = |i: usize, glyph: &str, columns: usize| {
            if columns == 0 {
                return true;
            }
            let start = i + range.start;
            while runs.get(run).is_some_and(|s| s.range.end <= start) {
                run += 1;
            }
            while custom.get(mark).is_some_and(|s| s.range.end <= start) {
                mark += 1;
            }
            while hits.get(hit).is_some_and(|s| s.end <= start) {
                hit += 1;
            }
            let style = if let Some(s) = custom
                .get(mark)
                .filter(|s| s.range.start < start + glyph.len())
            {
                s.style
            } else if let Some(s) = runs.get(run).filter(|s| s.range.start <= start) {
                s.style
            } else {
                base
            };
            let w = (columns as f32 * cw).min(area.right() - x);
            let r = R::new(x, area.y, w, area.h);
            if let Some(bg) = style.bg {
                p.rounded(r, 0., bg);
            }
            let mut fg = style.fg;
            if hits.get(hit).is_some_and(|s| s.start < start + glyph.len()) {
                let bg = mix(style.bg.unwrap_or(background), highlight, 0.40);
                p.rounded(R::new(x, r.y + 2., w, r.h - 4.), 0., bg);
                fg = readable(fg, bg, false);
            }
            if glyph != " " && glyph != "\t" {
                mono.draw_styled(p, r, glyph, fs, fg, style.face);
            }
            if style.underline {
                p.rounded(R::new(x, r.bottom() - 2., w, 1.), 0., style.fg);
            }
            x += w;
            x < area.right()
        };
        if part.is_ascii() {
            for (i, byte) in part.bytes().enumerate() {
                if !draw(i, &part[i..i + 1], if byte == b'\t' { 4 } else { 1 }) {
                    break;
                }
            }
        } else {
            for (i, glyph) in part.grapheme_indices(true) {
                if !draw(i, glyph, if glyph == "\t" { 4 } else { glyph.width() }) {
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Context, Pixmap};

    #[test]
    fn search_and_keyword_layers_keep_logical_offsets_after_wrapping() {
        let line = "考试  A B";
        let mut rich = RichText::default();
        let mut native = Style::normal(0xffffff);
        native.bg = Some(0x123456);
        rich.syntax.push(Run {
            range: 0..line.len(),
            style: native,
        });
        let mut keyword = Style::underlined(0xee1111);
        keyword.bg = Some(0x334455);
        rich.highlight(line, Some(&Keywords::new(&["A B".into()])), |_| keyword);
        rich.search(line, Some(&Regex::new(" A| B").unwrap()));
        assert_eq!(rich.matches.len(), 1);
        assert_eq!(rich.matches[0], 7..11);
        let mut mono = Mono::<()>::default();
        let mut ctx = Context::default();
        let mut image = Pixmap::new(36, 72).unwrap();
        let grid = Grid {
            size: 15.,
            base: Style::normal(0xffffff),
            background: 0,
            highlight: 0xffff00,
        };
        ctx.render(&mut image, 1., |ui| {
            for (i, r) in ranges(line, 4).into_iter().enumerate() {
                let area = R::new(0., 24. * i as f32, 36., 24.);
                rich.draw(&mut ui.paint, &mut mono, area, line, r, grid);
            }
        });
        let pixel = |x: usize, y: usize| {
            let i = 4 * (x + 36 * y);
            u32::from_be_bytes([0, image.data()[i], image.data()[i + 1], image.data()[i + 2]])
        };
        assert_eq!(pixel(3, 26), 0x123456);
        assert_eq!(pixel(11, 26), mix(0x123456, 0xffff00, 0.40));
        assert_eq!(pixel(30, 26), mix(0x334455, 0xffff00, 0.40));
        assert_eq!(pixel(30, 46), keyword.fg);
        assert_eq!(pixel(3, 70), keyword.fg);
    }
}

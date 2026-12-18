//! Text layout shared by bitmap painters, GPU atlases and editors.
//!
//! Measurements and positions use the same units as the font provider. Glyphs
//! use a y-up bearing from the baseline, while output rectangles are y-down.
//! Cursors index extended grapheme clusters, including spaces and hard breaks.
use crate::Rect;
use std::borrow::Cow;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LineMetrics {
    pub ascent: f32,
    pub line_height: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GlyphMetrics {
    pub advance_x: f32,
    pub bearing_x: f32,
    pub bearing_y: f32,
    pub width: f32,
    pub height: f32,
    /// Normalized atlas coordinates [x, y, width, height].
    pub uv: [f32; 4],
    pub is_color: bool,
}

/// A font at a given size and weight. Providers may lazily cache glyphs.
pub trait FontMetrics {
    fn line_metrics(&self) -> LineMetrics;
    fn glyph(&mut self, character: char) -> GlyphMetrics;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

impl Align {
    fn offset(self, remaining: f32) -> f32 {
        match self {
            Self::Start => 0.,
            Self::Center => remaining * 0.5,
            Self::End => remaining,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayoutOptions {
    /// Alignment rectangle. Clipping belongs to the draw target.
    pub bounds: Rect,
    pub horizontal: Align,
    pub vertical: Align,
    /// When set, wrap only between complete graphemes. A grapheme wider
    /// than the limit may occupy a line on its own.
    pub wrap_width: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphLayout {
    pub character: char,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub uv_x: f32,
    pub uv_y: f32,
    pub uv_w: f32,
    pub uv_h: f32,
    pub is_color: bool,
    pub grapheme_index: usize,
    pub advance_x: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraphemeLayout {
    pub x: f32,
    pub baseline_y: f32,
    pub advance_x: f32,
    pub byte_start: usize,
    pub byte_end: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineLayout {
    pub baseline_y: f32,
    pub x_start: f32,
    pub x_end: f32,
    pub start_grapheme: usize,
    pub end_grapheme: usize,
    pub height: f32,
}

#[derive(Debug, Default, Clone)]
pub struct TextLayout {
    pub lines: Vec<LineLayout>,
    pub graphemes: Vec<GraphemeLayout>,
    pub glyphs: Vec<GlyphLayout>,
    pub width: f32,
    pub height: f32,
    pub ascent: f32,
    pub line_height: f32,
}

fn is_break(s: &str) -> bool {
    matches!(s, "\r\n" | "\n" | "\r" | "\u{2028}" | "\u{2029}")
}

fn glyphs<'a>(
    cluster: &'a str,
    font: &'a mut impl FontMetrics,
) -> impl Iterator<Item = (char, GlyphMetrics)> + 'a {
    cluster.chars().filter_map(|ch| match ch {
        // Joiners, variation selectors and emoji tags affect boundaries but
        // must never turn into visible missing-glyph boxes or extra advances.
        '\u{200b}'..='\u{200d}'
        | '\u{fe00}'..='\u{fe0f}'
        | '\u{feff}'
        | '\u{e0020}'..='\u{e007f}'
        | '\u{e0100}'..='\u{e01ef}' => None,
        '\t' => Some((
            ch,
            GlyphMetrics {
                advance_x: 4. * font.glyph(' ').advance_x,
                ..Default::default()
            },
        )),
        _ => Some((ch, font.glyph(ch))),
    })
}

/// Measure the widest line and the whole block without allocating geometry.
pub fn measure(text: &str, font: &mut impl FontMetrics) -> (f32, f32) {
    if text.is_empty() {
        return (0., 0.);
    }
    let mut layout = TextLayout::default();
    layout.collect::<false>(text, font, None);
    (layout.width, layout.height)
}

/// Fit a single-line caption without cutting a grapheme. Borrow the source
/// when it fits and draw nothing when even the suffix would overflow.
pub fn ellipsize<'a>(
    text: &'a str,
    max_width: f32,
    suffix: &str,
    font: &mut impl FontMetrics,
) -> Cow<'a, str> {
    fit_caption(text, max_width, suffix, font, false)
}

/// Fit the end of a path or identifier, replacing leading graphemes with a
/// marker. As with [ellipsize], return the original string if it already fits.
pub fn ellipsize_start<'a>(
    text: &'a str,
    max_width: f32,
    prefix: &str,
    font: &mut impl FontMetrics,
) -> Cow<'a, str> {
    fit_caption(text, max_width, prefix, font, true)
}

fn fit_caption<'a>(
    text: &'a str,
    max_width: f32,
    marker: &str,
    font: &mut impl FontMetrics,
    keep_end: bool,
) -> Cow<'a, str> {
    let marker_width = measure(marker, font).0;
    let mut used = 0.;
    let mut cut = if keep_end { text.len() } else { 0 };
    let mut clusters = text.grapheme_indices(true);
    while let Some((start, cluster)) = if keep_end {
        clusters.next_back()
    } else {
        clusters.next()
    } {
        let hard_break = is_break(cluster);
        if !hard_break {
            used += glyphs(cluster, font).map(|(_, g)| g.advance_x).sum::<f32>();
        }
        if hard_break || used > max_width {
            if marker_width > max_width {
                return Cow::Borrowed("");
            }
            return Cow::Owned(if keep_end {
                format!("{marker}{}", &text[cut..])
            } else {
                format!("{}{marker}", &text[..cut])
            });
        }
        if used + marker_width <= max_width {
            cut = if keep_end {
                start
            } else {
                start + cluster.len()
            };
        }
    }
    Cow::Borrowed(text)
}

impl TextLayout {
    pub fn new(text: &str, font: &mut impl FontMetrics, options: LayoutOptions) -> Self {
        let mut layout = Self::default();
        layout.update(text, font, options);
        layout
    }

    /// Rebuild using the existing allocations. Even empty editor content has
    /// one addressable line, with a caret at its start.
    pub fn update(&mut self, text: &str, font: &mut impl FontMetrics, options: LayoutOptions) {
        self.lines.clear();
        self.graphemes.clear();
        self.glyphs.clear();
        self.collect::<true>(text, font, options.wrap_width);
        let bounds = options.bounds;
        let top = bounds.y + options.vertical.offset(bounds.h - self.height);
        for (index, line) in self.lines.iter_mut().enumerate() {
            line.height = self.line_height;
            line.baseline_y = top + self.ascent + index as f32 * self.line_height;
            line.x_start = bounds.x + options.horizontal.offset(bounds.w - line.x_end);
            line.x_end += line.x_start;
            let end = line.end_grapheme;
            for cluster in &mut self.graphemes[line.start_grapheme..end] {
                cluster.x += line.x_start;
                cluster.baseline_y = line.baseline_y;
            }
            // A hard line break belongs to the preceding line. A soft wrap
            // shares its boundary with the next line, which sets its position.
            if let Some(cluster) = self.graphemes.get_mut(end)
                && is_break(&text[cluster.byte_start..cluster.byte_end])
            {
                cluster.x = line.x_end;
                cluster.baseline_y = line.baseline_y;
            }
        }
        for glyph in &mut self.glyphs {
            let cluster = self.graphemes[glyph.grapheme_index];
            glyph.x += cluster.x;
            glyph.y += cluster.baseline_y;
        }
    }

    fn collect<const POSITION: bool>(
        &mut self,
        text: &str,
        font: &mut impl FontMetrics,
        wrap_width: Option<f32>,
    ) {
        let base = font.line_metrics();
        self.ascent = base.ascent.max(0.);
        let mut descent = (base.line_height - self.ascent).max(0.);
        self.width = 0.;
        let mut count = 0;
        let mut start = 0;
        let mut pen = 0.;
        let mut line_count = 1;
        for (byte_start, cluster) in text.grapheme_indices(true) {
            let hard_break = is_break(cluster);
            let mut advance = 0.;
            if !hard_break {
                for (character, g) in glyphs(cluster, font) {
                    if g.width > 0. && g.height > 0. {
                        self.ascent = self.ascent.max(g.bearing_y);
                        descent = descent.max(g.height - g.bearing_y);
                        if POSITION {
                            let [uv_x, uv_y, uv_w, uv_h] = g.uv;
                            self.glyphs.push(GlyphLayout {
                                character,
                                x: advance + g.bearing_x,
                                y: -g.bearing_y,
                                width: g.width,
                                height: g.height,
                                uv_x,
                                uv_y,
                                uv_w,
                                uv_h,
                                is_color: g.is_color,
                                grapheme_index: count,
                                advance_x: g.advance_x,
                            });
                        }
                    }
                    advance += g.advance_x;
                }
            }
            if hard_break || (pen > 0. && wrap_width.is_some_and(|w| pen + advance > w)) {
                self.end_line::<POSITION>(start, count, pen);
                start = count + usize::from(hard_break);
                pen = 0.;
                line_count += 1;
            }
            if POSITION {
                self.graphemes.push(GraphemeLayout {
                    x: pen,
                    baseline_y: 0.,
                    advance_x: advance,
                    byte_start,
                    byte_end: byte_start + cluster.len(),
                });
            }
            pen += advance;
            count += 1;
        }
        self.end_line::<POSITION>(start, count, pen);
        self.line_height = self.ascent + descent;
        self.height = line_count as f32 * self.line_height;
    }

    fn end_line<const POSITION: bool>(&mut self, start: usize, end: usize, width: f32) {
        self.width = self.width.max(width);
        if POSITION {
            self.lines.push(LineLayout {
                baseline_y: 0.,
                x_start: 0.,
                x_end: width,
                start_grapheme: start,
                end_grapheme: end,
                height: 0.,
            });
        }
    }

    pub fn line_at_y(&self, y: f32) -> Option<usize> {
        let top = self.lines.first()?.baseline_y - self.ascent;
        if y < top || y >= top + self.height {
            return None;
        }
        Some((((y - top) / self.line_height) as usize).min(self.lines.len() - 1))
    }

    /// Lines with any visible pixels inside a vertical clip interval.
    pub fn visible_lines(&self, top: f32, bottom: f32) -> std::ops::Range<usize> {
        if top >= bottom || self.line_height <= 0. {
            return 0..0;
        }
        let first = self
            .lines
            .partition_point(|l| l.baseline_y - self.ascent + l.height <= top);
        let end = self
            .lines
            .partition_point(|l| l.baseline_y - self.ascent < bottom);
        first..end.max(first)
    }

    pub fn hit_test(&self, x: f32, y: f32) -> usize {
        let Some(index) = self.line_at_y(y) else {
            return if self
                .lines
                .first()
                .is_some_and(|line| y < line.baseline_y - self.ascent)
            {
                0
            } else {
                self.graphemes.len()
            };
        };
        let line = self.lines[index];
        let row = &self.graphemes[line.start_grapheme..line.end_grapheme];
        line.start_grapheme + row.partition_point(|g| x >= g.x + g.advance_x * 0.5)
    }

    /// Return (pen x, baseline y). At a soft wrap use the following line.
    pub fn cursor(&self, index: usize) -> (f32, f32) {
        if let Some(g) = self.graphemes.get(index) {
            return (g.x, g.baseline_y);
        }
        self.lines
            .last()
            .map_or((0., 0.), |l| (l.x_end, l.baseline_y))
    }

    /// A wrapped boundary belongs to the next line. Explicit line breaks
    /// have an index of their own at the end of the preceding line.
    pub fn line_at_grapheme(&self, index: usize) -> Option<usize> {
        self.lines
            .partition_point(|line| line.start_grapheme <= index)
            .checked_sub(1)
    }

    pub fn move_vertical(&self, caret: usize, rows: isize) -> usize {
        let Some(current) = self.line_at_grapheme(caret) else {
            return 0;
        };
        let target = current
            .saturating_add_signed(rows)
            .min(self.lines.len() - 1);
        let line = self.lines[target];
        self.hit_test(
            self.cursor(caret).0,
            line.baseline_y - self.ascent + line.height * 0.5,
        )
    }

    /// One rectangle per selected line, based on advances including spaces.
    pub fn selection_rects(&self, selection: Selection) -> impl Iterator<Item = Rect> + '_ {
        let range = selection.range();
        self.lines.iter().filter_map(move |line| {
            let start = line.start_grapheme.max(range.start);
            let end = line.end_grapheme.min(range.end);
            if start >= end {
                return None;
            }
            let x = self.cursor(start).0;
            let right = if end == line.end_grapheme {
                line.x_end
            } else {
                self.cursor(end).0
            };
            Some(Rect::new(
                x,
                line.baseline_y - self.ascent,
                right - x,
                line.height,
            ))
        })
    }

    pub fn byte_at(&self, index: usize) -> usize {
        self.graphemes.get(index).map_or_else(
            || self.graphemes.last().map_or(0, |g| g.byte_end),
            |g| g.byte_start,
        )
    }
}

/// Editable selection expressed in the same grapheme indices as [TextLayout].
/// The anchor stays fixed during keyboard and pointer selection.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Selection {
    anchor: usize,
    caret: usize,
}

impl Selection {
    pub fn caret(self) -> usize {
        self.caret
    }

    pub fn range(self) -> std::ops::Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    pub fn is_empty(self) -> bool {
        self.anchor == self.caret
    }

    pub fn move_to(&mut self, index: usize, extend: bool) {
        self.caret = index;
        if !extend {
            self.anchor = index;
        }
    }

    pub fn to_end(&mut self, text: &str, extend: bool) {
        self.move_to(text.graphemes(true).count(), extend);
    }

    /// Jump to the beginning of a zero-based hard line, before layout is available.
    pub fn to_line(&mut self, text: &str, line: usize) {
        let index = if line == 0 {
            0
        } else {
            text.graphemes(true)
                .enumerate()
                .filter(|(_, g)| is_break(g))
                .take(line)
                .last()
                .map_or(0, |(index, _)| index + 1)
        };
        self.move_to(index, false);
    }

    pub fn select_all(&mut self, text: &str) {
        self.anchor = 0;
        self.to_end(text, true);
    }

    pub fn step(&mut self, text: &str, forward: bool, extend: bool) {
        let next = if !extend && !self.is_empty() {
            if forward {
                self.range().end
            } else {
                self.range().start
            }
        } else if forward {
            (self.caret.saturating_add(1)).min(text.graphemes(true).count())
        } else {
            self.caret.saturating_sub(1)
        };
        self.move_to(next, extend);
    }

    fn bytes(self, text: &str) -> std::ops::Range<usize> {
        let range = self.range();
        let mut boundaries = text.grapheme_indices(true).map(|(i, _)| i);
        let start = boundaries.nth(range.start).unwrap_or(text.len());
        if range.is_empty() {
            return start..start;
        }
        let end = boundaries.nth(range.len() - 1).unwrap_or(text.len());
        start..end
    }

    pub fn selected(self, text: &str) -> &str {
        &text[self.bytes(text)]
    }

    /// Replace the selection as one operation, including multi-cluster pastes.
    /// Segmentation can change across either edge of the insertion.
    pub fn replace(&mut self, text: &mut String, insert: &str) -> bool {
        let bytes = self.bytes(text);
        if bytes.is_empty() && insert.is_empty() {
            return false;
        }
        let after = bytes.start + insert.len();
        text.replace_range(bytes, insert);
        let caret = text
            .grapheme_indices(true)
            .take_while(|(byte, _)| *byte < after)
            .count();
        self.move_to(caret, false);
        true
    }

    pub fn delete(&mut self, text: &mut String, forward: bool) -> bool {
        if self.is_empty() {
            self.step(text, forward, true);
        }
        self.replace(text, "")
    }
}

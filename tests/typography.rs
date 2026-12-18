use luma_ui::{
    Rect,
    typography::{
        Align, FontMetrics, GlyphMetrics, LayoutOptions, LineMetrics, TextLayout, ellipsize,
        ellipsize_start, measure,
    },
};
use std::borrow::Cow;

struct Font;

#[test]
fn fit_path_end_preserves_the_last_complete_graphemes() {
    let fit = |text: &'static str, width| ellipsize_start(text, width, "...", &mut Font);
    assert!(matches!(fit("文A", 15.), Cow::Borrowed("文A")));
    assert_eq!(fit("foo/文A", 18.), "...文A");
    assert_eq!(fit("foo/e\u{301}A", 13.), "...e\u{301}A");
    assert_eq!(fit("foo/👩‍💻A", 20.), "...A");
    assert_eq!(fit("foo/👩‍💻A", 2.), "");
}

impl FontMetrics for Font {
    fn line_metrics(&self) -> LineMetrics {
        LineMetrics {
            ascent: 8.,
            line_height: 10.,
        }
    }

    fn glyph(&mut self, ch: char) -> GlyphMetrics {
        let (advance, left, top, width, height) = match ch {
            ' ' => (3., 0., 0., 0., 0.),
            '.' => (1., 0., 1., 1., 1.),
            '\u{301}' => (0., -3., 10., 2., 2.),
            '文' => (10., 0., 11., 10., 14.),
            '👩' | '💻' => (9., 0., 8., 9., 10.),
            _ => (5., 1., 7., 4., 8.),
        };
        GlyphMetrics {
            advance_x: advance,
            bearing_x: left,
            bearing_y: top,
            width,
            height,
            uv: [0.25, 0.5, 0.1, 0.2],
            is_color: ch == '💻',
        }
    }
}

#[test]
fn wrap_keeps_zwj_variation_selector_and_combining_mark_with_their_base() {
    let text = "e\u{301}👩‍💻\u{fe0f}A";
    let layout = TextLayout::new(
        text,
        &mut Font,
        LayoutOptions {
            wrap_width: Some(12.),
            ..Default::default()
        },
    );
    assert_eq!(layout.graphemes.len(), 3);
    assert_eq!(layout.lines.len(), 3);
    assert_eq!(layout.width, 18.);
    assert_eq!(layout.glyphs.len(), 5);
    assert_eq!(layout.glyphs[1].x, 2.);
    assert_eq!(layout.glyphs[1].grapheme_index, 0);
    assert_eq!(layout.glyphs[3].x, 9.);
    assert_eq!(layout.glyphs[3].grapheme_index, 1);
    assert!(layout.glyphs[3].is_color);
    assert_eq!(layout.glyphs[3].uv_y, 0.5);
    assert_eq!(&text[layout.byte_at(1)..layout.byte_at(2)], "👩‍💻\u{fe0f}");
    assert_eq!(layout.byte_at(3), text.len());
    assert_eq!(layout.cursor(1), (0., 22.));
    assert_eq!(layout.hit_test(10., 20.), 2);
    assert_eq!(layout.hit_test(8., 20.), 1);
}

#[test]
fn mixed_fallback_metrics_cover_ink_and_align_each_line_independently() {
    let text = "A文\r\nB";
    assert_eq!(measure(text, &mut Font), (15., 28.));
    let mut options = LayoutOptions {
        bounds: Rect::new(13., 4., 45., 50.),
        horizontal: Align::End,
        vertical: Align::End,
        ..Default::default()
    };
    let mut layout = TextLayout::new(text, &mut Font, options);
    assert_eq!(layout.graphemes.len(), 4);
    assert_eq!(layout.lines.len(), 2);
    assert_eq!(layout.cursor(0), (43., 37.));
    assert_eq!(layout.cursor(2), (58., 37.));
    assert_eq!(layout.cursor(3), (53., 51.));
    assert_eq!(layout.cursor(4), (58., 51.));
    assert_eq!(layout.glyphs[1].y, 26.);
    assert!(layout.glyphs.iter().all(|g| g.y + g.height <= 54.));
    options.horizontal = Align::Center;
    options.vertical = Align::Center;
    layout.update(text, &mut Font, options);
    assert_eq!(layout.cursor(0), (28., 26.));
    assert_eq!(layout.cursor(3), (33., 40.));
    assert_eq!(layout.hit_test(33., 39.), 3);
    assert_eq!(layout.byte_at(3), "A文\r\n".len());
}

#[test]
fn whitespace_and_empty_lines_have_carets_without_visible_quads() {
    let text = " A \n\nB\n";
    let layout = TextLayout::new(text, &mut Font, LayoutOptions::default());
    assert_eq!(layout.lines.len(), 4);
    assert_eq!(layout.glyphs.len(), 2);
    assert_eq!(layout.cursor(1), (3., 8.));
    assert_eq!(layout.cursor(3), (11., 8.));
    assert_eq!(layout.cursor(4), (0., 18.));
    assert_eq!(layout.cursor(7), (0., 38.));
    assert_eq!(layout.hit_test(1.4, 7.), 0);
    assert_eq!(layout.hit_test(1.6, 7.), 1);
    for index in 0..=layout.graphemes.len() {
        let (x, y) = layout.cursor(index);
        assert_eq!(layout.hit_test(x, y), index);
    }
    let empty = TextLayout::new("", &mut Font, LayoutOptions::default());
    assert_eq!(empty.cursor(0), (0., 8.));
    assert_eq!(empty.hit_test(40., 0.), 0);
    assert_eq!(empty.byte_at(1), 0);
}

#[test]
fn captions_fit_an_explicit_suffix_without_splitting_graphemes() {
    let text = "e\u{301}👩‍💻文";
    assert_eq!(ellipsize(text, 20., "...", &mut Font), "e\u{301}...");
    assert_eq!(ellipsize(text, 26., "...", &mut Font), "e\u{301}👩‍💻...");
    assert_eq!(ellipsize(text, 2., "...", &mut Font), "");
    assert_eq!(ellipsize("A\nB", 50., "...", &mut Font), "A...");
    assert!(matches!(
        ellipsize(text, 33., "...", &mut Font),
        Cow::Borrowed(_)
    ));
}

#[test]
fn selection_crosses_crlf_and_resegments_insertions_atomically() {
    use luma_ui::typography::Selection;
    let mut value = String::from("A👩💻\r\n文");
    let mut selection = Selection::default();
    selection.move_to(2, false);
    selection.replace(&mut value, "\u{200d}");
    assert_eq!(selection.caret(), 2);
    selection.step(&value, true, true);
    assert_eq!(selection.selected(&value), "\r\n");
    selection.replace(&mut value, "e\u{301}B");
    assert_eq!(value, "A👩‍💻e\u{301}B文");
    assert_eq!(selection.caret(), 4);
    selection.move_to(1, true);
    assert_eq!(selection.selected(&value), "👩‍💻e\u{301}B");
    selection.delete(&mut value, false);
    assert_eq!(value, "A文");
    assert!(selection.is_empty());
    assert_eq!(selection.caret(), 1);
}

#[test]
fn scrolling_and_navigation_share_visible_lines_and_selection_bounds() {
    use luma_ui::typography::Selection;
    let text = "a b\r\n文\n\nZ";
    let mut selection = Selection::default();
    selection.to_line(text, 1);
    let layout = TextLayout::new(text, &mut Font, LayoutOptions::default());
    assert_eq!(selection.caret(), layout.lines[1].start_grapheme);
    assert_eq!(
        layout.move_vertical(selection.caret(), 1),
        layout.lines[2].start_grapheme
    );
    assert_eq!(layout.visible_lines(14., 28.), 1..2);
    assert_eq!(layout.visible_lines(13., 29.), 0..3);
    selection.move_to(1, true);
    let selected: Vec<_> = layout.selection_rects(selection).collect();
    assert_eq!(selected, vec![Rect::new(5., 0., 8., 14.)]);
    selection.to_line(text, 20);
    assert_eq!(selection.caret(), layout.lines[3].start_grapheme);
}

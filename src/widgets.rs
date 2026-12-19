use crate::{
    Color, Event, Key, Painter, Rect, Text, Ui,
    controls::{self, SliderTrack},
    input::{Editor, Kind},
};
use std::ops::RangeInclusive;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

#[derive(Clone, Copy, Default)]
pub struct EditResponse {
    pub changed: bool,
    pub focused: bool,
    /// The user requested a copy of the selected field. The app owns the clipboard.
    pub copied: bool,
    /// Enter was pressed in this field. The value includes edits from the same frame.
    pub submitted: bool,
}

impl Ui<'_> {
    pub fn label(&mut self, label: &str) {
        self.text(label, Text::new(15., self.theme.text));
    }

    pub fn heading(&mut self, label: &str) {
        self.text(label, self.style().heading(21., self.theme.text));
    }

    pub fn text(&mut self, label: &str, style: Text) {
        let (w, h) = self.paint.measure_size(label, style);
        let rect = self.allocate(w.ceil() + 2., h.ceil().max(style.size + 8.));
        self.paint.text(rect, label, style);
    }

    pub fn separator(&mut self) {
        let rect = self.take(1.);
        self.paint.rounded(rect, 0., self.theme.border);
    }

    fn ring(&mut self, rect: Rect) {
        if let Some(path) = rect
            .inset(-3.)
            .rounded_path(self.style().radius(rect.inset(-3.), 10.))
        {
            self.paint.stroke(&path, 1.5, self.theme.accent);
        }
    }

    fn button_hit(&mut self, rect: Rect) -> crate::input::Response {
        let hit = self.input.register(rect, Kind::Button);
        self.input.redraw |= hit.clicked;
        if hit.ring {
            self.ring(rect);
        }
        hit
    }

    /// Custom control with standard focus, hover and activation behavior.
    pub fn clickable(&mut self, rect: Rect, draw: impl FnOnce(&mut Painter, bool, bool)) -> bool {
        let response = self.button_hit(rect);
        draw(&mut self.paint, response.hover, response.pressed);
        response.clicked
    }

    pub fn button(&mut self, label: &str) -> bool {
        self.button_impl(label, None)
    }

    /// The icon callback receives its center and foreground color.
    pub fn icon_button(&mut self, label: &str, icon: fn(&mut Painter, f32, f32, Color)) -> bool {
        self.button_impl(label, Some(icon))
    }

    fn button_impl(
        &mut self,
        label: &str,
        icon: Option<fn(&mut Painter, f32, f32, Color)>,
    ) -> bool {
        let t = self.theme;
        let text = Text::new(15., t.on_accent()).bold();
        let gap = if icon.is_some() { 27. } else { 0. };
        let width = self.paint.measure(label, text) + gap;
        let r = self.allocate(width + 40., 44.);
        let hit = self.button_hit(r);
        let (hover, press) = self.control_motion(r, (hit.hover, hit.pressed && hit.hover));
        let color = crate::mix(crate::mix(t.accent, t.hover, hover), t.pressed, press);
        self.paint.control(r, 10., color);
        if let Some(icon) = icon {
            icon(
                &mut self.paint,
                r.cx() - width / 2. + 9.,
                r.cy(),
                text.color,
            );
        }
        self.paint.text(
            Rect::new(r.x + gap, r.y, r.w - gap, r.h),
            label,
            text.center(),
        );
        hit.clicked
    }

    pub fn checkbox(&mut self, label: &str, value: &mut bool) -> bool {
        self.toggle(label, value, false)
    }

    pub fn switch(&mut self, label: &str, value: &mut bool) -> bool {
        self.toggle(label, value, true)
    }

    fn toggle(&mut self, label: &str, value: &mut bool, switch: bool) -> bool {
        let t = self.theme;
        let style = Text::new(15., t.text);
        let w = self.paint.measure(label, style)
            + if switch {
                56.
            } else {
                controls::CHECK_LABEL_OFFSET + 4.
            };
        let r = self.allocate(w, 28.);
        let hit = self.button_hit(r);
        if hit.clicked {
            *value = !*value;
        }
        let progress = self.animate_control(u8::from(*value) as f32, 140);
        let p = &mut self.paint;
        if switch {
            let color = if hit.hover {
                crate::mix(t.muted, t.hover, progress)
            } else {
                crate::mix(t.border, t.accent, progress)
            };
            let cy = r.cy();
            let x = r.right() - 42.;
            p.text(Rect::new(r.x, r.y, r.w - 48., r.h), label, style);
            p.rounded(Rect::new(x, cy - 12., 42., 24.), 12., color);
            p.circle(x + 12. + 18. * progress, cy, 9., 0xffffff);
        } else {
            let text_rect = controls::checkbox(p, r, t, *value, hit.hover, progress);
            p.text(text_rect, label, style);
        }
        hit.clicked
    }

    pub fn segmented(&mut self, labels: &[&str], selected: &mut usize) -> bool {
        if labels.is_empty() {
            return false;
        }
        let t = self.theme;
        let old = *selected;
        *selected = old.min(labels.len() - 1);
        let r = self.allocate(92. * labels.len() as f32, 42.);
        self.paint.control(r, 10., t.soft);
        let w = (r.w - 6.) / labels.len() as f32;
        let segment = |i: usize| Rect::new(r.x + 3. + w * i as f32, r.y + 3., w, r.h - 6.);
        let mut hovered = None;
        let mut ring = None;
        for i in 0..labels.len() {
            let hit = self.input.register(segment(i), Kind::Button);
            if hit.clicked {
                *selected = i;
                self.input.redraw = true;
            }
            if hit.hover {
                hovered = Some(i);
            }
            if hit.ring {
                ring = Some(i);
            }
        }
        let pos = self.animate_control(*selected as f32, 160);
        self.paint.control(
            Rect::new(
                r.x + 3. + w * pos.clamp(0., labels.len() as f32 - 1.),
                r.y + 3.,
                w,
                r.h - 6.,
            ),
            8.,
            t.surface,
        );
        for (i, label) in labels.iter().enumerate() {
            let style = if i == *selected {
                Text::new(15., t.accent).bold()
            } else {
                Text::new(
                    15.,
                    if hovered == Some(i) {
                        t.accent
                    } else {
                        t.muted
                    },
                )
            };
            self.paint.text(segment(i), label, style.center());
        }
        if let Some(i) = ring {
            self.ring(segment(i));
        }
        old != *selected
    }

    /// Arrow keys adjust by one percent of the range.
    pub fn slider(&mut self, value: &mut f32, range: RangeInclusive<f32>) -> bool {
        self.slider_with(value, range, |ui, rect, fraction, active| {
            let (emphasis, _) = ui.control_motion(rect, (active, false));
            SliderTrack::new(rect).paint_emphasis(&mut ui.paint, ui.theme, fraction, emphasis);
        })
    }

    pub(crate) fn slider_with(
        &mut self,
        value: &mut f32,
        range: RangeInclusive<f32>,
        paint: impl FnOnce(&mut Self, Rect, f32, bool),
    ) -> bool {
        let (lo, hi) = range.into_inner();
        let r = self.allocate(200., 28.);
        let response = self.input.register(r, Kind::Slider);
        if response.ring {
            self.ring(r);
        }
        let track = SliderTrack::new(r);
        let old = *value;
        let span = hi - lo;
        if !span.is_finite() {
            return false;
        }
        let mut fraction = if span == 0. || !value.is_finite() {
            0.
        } else {
            (*value - lo) / span
        };
        if let Some(x) = response.drag {
            fraction = track.fraction_at(x);
        }
        for &(_, key) in self.input.keys.iter().filter(|(id, _)| *id == response.id) {
            match key {
                Key::Left => fraction -= 0.01,
                Key::Right => fraction += 0.01,
                Key::Home => fraction = 0.,
                Key::End => fraction = 1.,
                _ => {}
            }
        }
        fraction = fraction.clamp(0., 1.);
        if response.drag.is_some()
            || self.input.keys.iter().any(|(id, _)| *id == response.id)
            || !old.is_finite()
            || old < lo.min(hi)
            || old > lo.max(hi)
        {
            *value = lo + fraction * span;
        }
        paint(self, r, fraction, response.hover || response.pressed);
        self.input.redraw |= old != *value;
        old != *value
    }

    /// Single-line UTF-8 input with IME pre-edit and horizontal scrolling.
    pub fn input(&mut self, value: &mut String, placeholder: &str) -> bool {
        let r = self.allocate(220., 42.);
        self.input_impl(r, value, placeholder, true).changed
    }

    /// Borderless single-line editor with the same padding and IME support as `input`.
    pub fn input_line(&mut self, r: Rect, value: &mut String, placeholder: &str) -> EditResponse {
        self.input_impl(r, value, placeholder, false)
    }

    /// Borderless editor with soft wrapping and a 23 px line height. Enter submits.
    /// Shift+Enter on desktop and a newline in Event::Text insert a line break.
    pub fn input_multiline(
        &mut self,
        r: Rect,
        value: &mut String,
        placeholder: &str,
    ) -> EditResponse {
        let response = self.input.register(r, Kind::Multiline);
        let mut result = EditResponse {
            focused: response.focused,
            ..Default::default()
        };
        let mut idle = Editor::default();
        let editor = self
            .input
            .editors
            .get_mut(&response.id)
            .unwrap_or(&mut idle);
        let t = self.theme;
        let style = Text::new(15., t.text);
        let (x, w) = (r.x + 13., (r.w - 26.).max(0.));
        let count = ((r.h / 23.) as usize).max(1);
        let height = r.h.min(23.);
        let top = r.cy() - height * count as f32 * 0.5;
        let row = |i: usize| Rect::new(x, top + height * i as f32, w, height);
        let wrap = |paint: &mut Painter, s: &str| {
            let mut rows = Vec::new();
            let (mut start, mut width) = (0, 0.);
            for (i, cluster) in s.grapheme_indices(true) {
                if matches!(cluster, "\n" | "\r" | "\r\n" | "\u{2028}" | "\u{2029}") {
                    rows.push(start..i);
                    start = i + cluster.len();
                    width = 0.;
                    continue;
                }
                let advance = paint.measure(cluster, style);
                if width + advance > w - 1.5 && start < i {
                    rows.push(start..i);
                    start = i;
                    width = 0.;
                }
                width += advance;
            }
            rows.push(start..s.len());
            rows
        };
        editor.caret = caret_boundary(value, editor.caret);
        if let Some([px, py]) = editor.click.take() {
            let rows = wrap(&mut self.paint, value);
            let index = ((py - top) / height) as usize;
            let i = editor.first + index.min(count - 1);
            editor.caret = rows.get(i).map_or(value.len(), |range| {
                range.start
                    + self
                        .paint
                        .hit_test_text(&value[range.clone()], style, px - x)
            });
            editor.selected = false;
        }
        for (id, event) in &self.input.edits {
            if *id != response.id {
                continue;
            }
            if let Event::Key(key @ (Key::Up | Key::Down)) = event {
                let rows = wrap(&mut self.paint, value);
                let i = rows.partition_point(|line| line.start <= editor.caret) - 1;
                let dx = self
                    .paint
                    .measure(&value[rows[i].start..editor.caret], style);
                let target = if *key == Key::Up {
                    i.saturating_sub(1)
                } else {
                    (i + 1).min(rows.len() - 1)
                };
                let line = &rows[target];
                editor.caret =
                    line.start + self.paint.hit_test_text(&value[line.clone()], style, dx);
                editor.selected = false;
            } else {
                editor.apply(value, event, true, &mut result);
            }
        }

        // Preedit participates in layout but never mutates the submitted value.
        let mut text = std::borrow::Cow::Borrowed(value.as_str());
        let mut caret = editor.caret;
        if result.focused && !editor.preedit.is_empty() {
            text.to_mut().insert_str(caret, &editor.preedit);
            caret += editor.preedit.len();
        }
        let rows = wrap(&mut self.paint, &text);
        let active = rows.partition_point(|line| line.start <= caret) - 1;
        editor.first = editor
            .first
            .min(rows.len().saturating_sub(count))
            .clamp((active + 1).saturating_sub(count), active);
        if text.is_empty() {
            self.paint
                .text(row(0), placeholder, Text::new(15., t.muted));
        }
        for (i, range) in rows.iter().skip(editor.first).take(count).enumerate() {
            let rect = row(i);
            if result.focused && editor.selected {
                let width = self.paint.measure(&text[range.clone()], style);
                self.paint.rounded(
                    Rect {
                        w: width.min(w),
                        ..rect
                    },
                    2.,
                    t.soft,
                );
            }
            let a = editor.caret.clamp(range.start, range.end);
            let b = caret.clamp(range.start, range.end);
            let before = &text[range.start..a];
            let pre = &text[a..b];
            self.paint.text(rect, before, style);
            let left = self.paint.measure(before, style);
            self.paint
                .text_at(rect, pre, Text::new(15., t.accent), left);
            let dx = left + self.paint.measure(pre, style);
            self.paint.text_at(rect, &text[b..range.end], style, dx);
            if result.focused && editor.first + i == active {
                let h = height.min(20.);
                let cursor = Rect::new(
                    x + dx.min((w - 1.5).max(0.)),
                    rect.cy() - h / 2.,
                    w.min(1.5),
                    h,
                );
                self.paint.rounded(cursor, 0., t.accent);
                self.input.ime = Some(cursor);
            }
        }
        self.input.redraw |= result.changed;
        result
    }

    fn input_impl(
        &mut self,
        r: Rect,
        value: &mut String,
        placeholder: &str,
        framed: bool,
    ) -> EditResponse {
        let response = self.input.register(r, Kind::Edit);
        let mut result = EditResponse {
            focused: response.focused,
            ..Default::default()
        };
        let t = self.theme;
        if framed {
            controls::input_frame(&mut self.paint, r, t, response.hover, response.focused);
        }
        let inner = Rect::new(r.x + 13., r.y, r.w - 26., r.h);
        let style = Text::new(15., t.text);
        let Some(editor) = self.input.editors.get_mut(&response.id) else {
            if value.is_empty() {
                self.paint.text(inner, placeholder, Text::new(15., t.muted));
            } else {
                self.paint.text(inner, value, style);
            }
            return result;
        };
        editor.caret = caret_boundary(value, editor.caret);
        if let Some([x, _]) = editor.click.take() {
            editor.selected = false;
            editor.caret = self
                .paint
                .hit_test_text(value, style, x - inner.x + editor.offset);
        }
        for (id, event) in &self.input.edits {
            if *id == response.id {
                editor.apply(value, event, false, &mut result);
            }
        }
        if value.is_empty() && (!response.focused || editor.preedit.is_empty()) {
            self.paint.text(inner, placeholder, Text::new(15., t.muted));
        }
        if response.focused {
            let left = self.paint.measure(&value[..editor.caret], style);
            let pre = self.paint.measure(&editor.preedit, style);
            let caret = left + pre;
            editor.offset = editor.offset.min(caret).max(caret - inner.w + 1.).max(0.);
            let x = inner.x + caret - editor.offset;
            if editor.selected {
                let w = self.paint.measure(value, style).min(inner.w);
                self.paint
                    .rounded(Rect::new(inner.x, inner.cy() - 11., w, 22.), 2., t.soft);
            }
            self.paint
                .text_at(inner, &value[..editor.caret], style, -editor.offset);
            self.paint.text_at(
                inner,
                &editor.preedit,
                Text::new(15., t.accent),
                left - editor.offset,
            );
            self.paint
                .text_at(inner, &value[editor.caret..], style, caret - editor.offset);
            let cursor = Rect::new(x, inner.cy() - 10., 1.5, 20.);
            self.paint.rounded(cursor, 0., t.accent);
            self.input.ime = Some(cursor);
        } else {
            self.paint.text(inner, value, style);
        }
        self.input.redraw |= result.changed;
        result
    }
}

fn caret_boundary(value: &str, byte: usize) -> usize {
    let byte = value.floor_char_boundary(byte);
    let mut cursor = GraphemeCursor::new(byte, value.len(), true);
    if cursor.is_boundary(value, 0).unwrap() {
        byte
    } else {
        cursor.prev_boundary(value, 0).unwrap().unwrap_or(0)
    }
}

impl Editor {
    fn apply(
        &mut self,
        value: &mut String,
        event: &Event,
        multiline: bool,
        result: &mut EditResponse,
    ) {
        self.caret = caret_boundary(value, self.caret);
        let pos = self.caret;
        let cursor = GraphemeCursor::new(pos, value.len(), true);
        let prev = cursor.clone().prev_boundary(value, 0).unwrap().unwrap_or(0);
        let next = cursor
            .clone()
            .next_boundary(value, 0)
            .unwrap()
            .unwrap_or(value.len());
        match event {
            Event::Key(Key::Enter) => {
                result.submitted = true;
                return;
            }
            Event::Key(Key::Copy) => {
                result.copied |= self.selected && !value.is_empty();
                return;
            }
            Event::Preedit(s) => {
                self.preedit.clone_from(s);
                return;
            }
            Event::Key(Key::SelectAll) => {
                self.selected = true;
                self.caret = value.len();
                return;
            }
            Event::Key(Key::Home) => self.caret = 0,
            Event::Key(Key::End) => self.caret = value.len(),
            Event::Key(Key::Left) => self.caret = if self.selected { 0 } else { prev },
            Event::Key(Key::Right) => self.caret = if self.selected { value.len() } else { next },
            Event::Text(_) | Event::Key(Key::Space | Key::Delete | Key::Backspace) => {
                let range = if self.selected {
                    0..value.len()
                } else {
                    match event {
                        Event::Key(Key::Backspace) => prev..pos,
                        Event::Key(Key::Delete) => pos..next,
                        _ => pos..pos,
                    }
                };
                let insert = match event {
                    Event::Text(s) if multiline => s
                        .replace("\r\n", "\n")
                        .replace('\r', "\n")
                        .replace('\t', "    ")
                        .chars()
                        .filter(|&c| c == '\n' || !c.is_control())
                        .collect(),
                    Event::Text(s) => s.chars().filter(|c| !c.is_control()).collect::<String>(),
                    Event::Key(Key::Space) => " ".into(),
                    _ => String::new(),
                };
                self.caret = range.start + insert.len();
                result.changed |= !range.is_empty() || !insert.is_empty();
                value.replace_range(range, &insert);
                self.caret = caret_boundary(value, self.caret);
                self.preedit.clear();
            }
            _ => {}
        }
        self.selected = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_moves_by_grapheme_and_backspace_removes_the_whole_cluster() {
        let mut value = String::from("e\u{301}👩‍💻文");
        let mut editor = Editor::default();
        let mut result = EditResponse::default();
        editor.apply(&mut value, &Event::Key(Key::Right), false, &mut result);
        assert_eq!(editor.caret, "e\u{301}".len());
        editor.apply(&mut value, &Event::Key(Key::Right), false, &mut result);
        assert_eq!(editor.caret, "e\u{301}👩‍💻".len());
        editor.apply(&mut value, &Event::Key(Key::Backspace), false, &mut result);
        assert_eq!(value, "e\u{301}文");
        editor.apply(&mut value, &Event::Key(Key::Left), false, &mut result);
        assert_eq!(editor.caret, 0);
        editor.apply(&mut value, &Event::Key(Key::Delete), false, &mut result);
        assert_eq!(value, "文");
    }
}

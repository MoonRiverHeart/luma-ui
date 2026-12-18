use crate::{
    Color, Event, Key, Painter, Rect, Text, Ui,
    controls::{self, SliderTrack},
    input::{Editor, Kind},
};
use std::ops::RangeInclusive;
use unicode_segmentation::GraphemeCursor;

impl Ui<'_> {
    pub fn label(&mut self, label: &str) {
        self.text(label, Text::new(15., self.theme.text));
    }

    pub fn heading(&mut self, label: &str) {
        self.text(label, Text::new(21., self.theme.text).bold());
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
        if let Some(path) = rect.inset(-3.).rounded_path(10.) {
            self.paint.stroke(&path, 1.5, self.theme.accent);
        }
    }

    /// Custom control with standard focus, hover and activation behavior.
    pub fn clickable(&mut self, rect: Rect, draw: impl FnOnce(&mut Painter, bool, bool)) -> bool {
        let response = self.input.register(rect, Kind::Button);
        if response.ring {
            self.ring(rect);
        }
        draw(&mut self.paint, response.hover, response.pressed);
        self.input.redraw |= response.clicked;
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
        let text = Text::new(15., 0xffffff).bold();
        let gap = if icon.is_some() { 27. } else { 0. };
        let width = self.paint.measure(label, text) + gap;
        let r = self.allocate(width + 40., 44.);
        self.clickable(r, |p, hover, down| {
            p.rounded(r, 10., controls::button_color(t, hover, down));
            if let Some(icon) = icon {
                icon(p, r.cx() - width / 2. + 9., r.cy(), text.color);
            }
            p.text(
                Rect::new(r.x + gap, r.y, r.w - gap, r.h),
                label,
                text.center(),
            );
        })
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
        let progress = self.animate(
            u8::from(*value) as f32,
            std::time::Duration::from_millis(140),
        );
        let changed = self.clickable(r, |p, hover, _| {
            if switch {
                let color = if hover && !*value {
                    t.muted
                } else if hover {
                    t.hover
                } else {
                    crate::mix(t.border, t.accent, progress)
                };
                let cy = r.cy();
                let x = r.right() - 42.;
                p.text(Rect::new(r.x, r.y, r.w - 48., r.h), label, style);
                p.rounded(Rect::new(x, cy - 12., 42., 24.), 12., color);
                p.circle(x + 12. + 18. * progress, cy, 9., 0xffffff);
            } else {
                let text_rect = controls::checkbox(p, r, t, *value, hover, progress);
                p.text(text_rect, label, style);
            }
        });
        if changed {
            *value = !*value;
        }
        changed
    }

    pub fn segmented(&mut self, labels: &[&str], selected: &mut usize) -> bool {
        if labels.is_empty() {
            return false;
        }
        let t = self.theme;
        let old = *selected;
        *selected = old.min(labels.len() - 1);
        let r = self.allocate(92. * labels.len() as f32, 42.);
        self.paint.rounded(r, 10., t.soft);
        let w = (r.w - 6.) / labels.len() as f32;
        let pos = self.animate(*selected as f32, std::time::Duration::from_millis(160));
        self.paint.rounded(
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
            let segment = Rect::new(r.x + 3. + w * i as f32, r.y + 3., w, r.h - 6.);
            if self.clickable(segment, |p, hover, _| {
                let style = if i == *selected {
                    Text::new(15., t.accent).bold()
                } else {
                    Text::new(15., if hover { t.accent } else { t.muted })
                };
                p.text(segment, label, style.center());
            }) {
                *selected = i;
            }
        }
        old != *selected
    }

    /// Arrow keys adjust by one percent of the range.
    pub fn slider(&mut self, value: &mut f32, range: RangeInclusive<f32>) -> bool {
        self.slider_with(value, range, |ui, rect, fraction, active| {
            SliderTrack::new(rect).paint(&mut ui.paint, ui.theme, fraction, active);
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
        let response = self.input.register(r, Kind::Edit);
        let t = self.theme;
        controls::input_frame(&mut self.paint, r, t, response.hover, response.focused);
        let inner = Rect::new(r.x + 13., r.y, r.w - 26., r.h);
        let style = Text::new(15., t.text);
        let Some(editor) = self.input.editors.get_mut(&response.id) else {
            if value.is_empty() {
                self.paint.text(inner, placeholder, Text::new(15., t.muted));
            } else {
                self.paint.text(inner, value, style);
            }
            return false;
        };
        let mut changed = false;
        editor.caret = caret_boundary(value, editor.caret);
        if let Some(x) = editor.click.take() {
            editor.selected = false;
            editor.caret = self
                .paint
                .hit_test_text(value, style, x - inner.x + editor.offset);
        }
        for (id, event) in &self.input.edits {
            if *id == response.id {
                changed |= editor.apply(value, event);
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
        self.input.redraw |= changed;
        changed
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
    fn apply(&mut self, value: &mut String, event: &Event) -> bool {
        self.caret = caret_boundary(value, self.caret);
        let pos = self.caret;
        let cursor = GraphemeCursor::new(pos, value.len(), true);
        let prev = cursor.clone().prev_boundary(value, 0).unwrap().unwrap_or(0);
        let next = cursor
            .clone()
            .next_boundary(value, 0)
            .unwrap()
            .unwrap_or(value.len());
        let mut changed = false;
        match event {
            Event::Preedit(s) => {
                self.preedit.clone_from(s);
                return false;
            }
            Event::Key(Key::SelectAll) => {
                self.selected = true;
                self.caret = value.len();
                return false;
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
                    Event::Text(s) => s.chars().filter(|c| !c.is_control()).collect::<String>(),
                    Event::Key(Key::Space) => " ".into(),
                    _ => String::new(),
                };
                self.caret = range.start + insert.len();
                changed = !range.is_empty() || !insert.is_empty();
                value.replace_range(range, &insert);
                self.caret = caret_boundary(value, self.caret);
                self.preedit.clear();
            }
            _ => {}
        }
        self.selected = false;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_moves_by_grapheme_and_backspace_removes_the_whole_cluster() {
        let mut value = String::from("e\u{301}👩‍💻文");
        let mut editor = Editor::default();
        editor.apply(&mut value, &Event::Key(Key::Right));
        assert_eq!(editor.caret, "e\u{301}".len());
        editor.apply(&mut value, &Event::Key(Key::Right));
        assert_eq!(editor.caret, "e\u{301}👩‍💻".len());
        editor.apply(&mut value, &Event::Key(Key::Backspace));
        assert_eq!(value, "e\u{301}文");
        editor.apply(&mut value, &Event::Key(Key::Left));
        assert_eq!(editor.caret, 0);
        editor.apply(&mut value, &Event::Key(Key::Delete));
        assert_eq!(value, "文");
    }
}

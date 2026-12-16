use crate::{
    Color, Event, Key, Painter, Rect, Text, Ui,
    input::{Editor, Kind},
};
use std::ops::RangeInclusive;

impl Ui<'_> {
    pub fn label(&mut self, label: &str) {
        self.text(label, Text::new(15., self.theme.text));
    }

    pub fn heading(&mut self, label: &str) {
        self.text(label, Text::new(21., self.theme.text).bold());
    }

    pub fn text(&mut self, label: &str, style: Text) {
        let w = self.paint.measure(label, style).ceil() + 2.;
        let rect = self.allocate(w, style.size + 8.);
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
            let bg = if down && hover {
                t.pressed
            } else if hover {
                t.hover
            } else {
                t.accent
            };
            p.rounded(r, 10., bg);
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
        let w = self.paint.measure(label, style) + if switch { 56. } else { 32. };
        let r = self.allocate(w, 28.);
        let progress = self.animate(
            u8::from(*value) as f32,
            std::time::Duration::from_millis(140),
        );
        let changed = self.clickable(r, |p, hover, _| {
            let color = if hover && switch && !*value {
                t.muted
            } else if hover {
                t.hover
            } else {
                crate::mix(t.border, t.accent, progress)
            };
            let cy = r.cy();
            if switch {
                let x = r.right() - 42.;
                p.text(Rect::new(r.x, r.y, r.w - 48., r.h), label, style);
                p.rounded(Rect::new(x, cy - 12., 42., 24.), 12., color);
                p.circle(x + 12. + 18. * progress, cy, 9., 0xffffff);
            } else {
                let box_rect = Rect::new(r.x, cy - 9.5, 19., 19.);
                p.rounded(box_rect, 5., color);
                if *value {
                    p.line(
                        &[
                            (r.x + 4.5, cy),
                            (r.x + 8., cy + 3.5),
                            (r.x + 14.5, cy - 3.5),
                        ],
                        2.,
                        0xffffff,
                    );
                } else {
                    p.rounded(box_rect.inset(1.5), 3.5, t.surface);
                }
                p.text(Rect::new(r.x + 28., r.y, r.w - 28., r.h), label, style);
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
        let (lo, hi) = range.into_inner();
        let r = self.allocate(200., 28.);
        let response = self.input.register(r, Kind::Slider);
        if response.ring {
            self.ring(r);
        }
        let start = r.x + 10.;
        let width = (r.w - 20.).max(1.);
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
            fraction = (x - start) / width;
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
        let x = start + width * fraction;
        let track = Rect::new(r.x, r.cy() - 3., r.w, 6.);
        self.paint.rounded(track, 3., self.theme.soft);
        self.paint.rounded(
            Rect {
                w: x - r.x,
                ..track
            },
            3.,
            self.theme.accent,
        );
        self.paint.circle(
            x,
            r.cy(),
            if response.hover || response.pressed {
                11.
            } else {
                10.
            },
            self.theme.accent,
        );
        self.paint.circle(x, r.cy(), 6., 0xffffff);
        self.input.redraw |= old != *value;
        old != *value
    }

    /// Single-line UTF-8 input with IME pre-edit and horizontal scrolling.
    pub fn input(&mut self, value: &mut String, placeholder: &str) -> bool {
        let r = self.allocate(220., 42.);
        let response = self.input.register(r, Kind::Edit);
        let t = self.theme;
        let color = if response.focused || response.hover {
            t.accent
        } else {
            t.border
        };
        self.paint.rounded(r, 9., color);
        self.paint.rounded(
            r.inset(if response.focused { 1.8 } else { 1. }),
            8.,
            t.surface,
        );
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
        editor.caret = value.floor_char_boundary(editor.caret);
        if let Some(x) = editor.click.take() {
            editor.selected = false;
            editor.caret = value.len();
            let mut left = r.x + 13. - editor.offset;
            for (i, ch) in value.char_indices() {
                let width = self.paint.measure(&value[i..i + ch.len_utf8()], style);
                if x < left + width / 2. {
                    editor.caret = i;
                    break;
                }
                left += width;
            }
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

impl Editor {
    fn apply(&mut self, value: &mut String, event: &Event) -> bool {
        self.caret = value.floor_char_boundary(self.caret);
        let pos = self.caret;
        let prev = value.floor_char_boundary(pos.saturating_sub(1));
        let next = value.ceil_char_boundary(pos + 1);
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
                self.preedit.clear();
            }
            _ => {}
        }
        self.selected = false;
        changed
    }
}

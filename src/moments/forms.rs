use super::*;
use crate::{
    EditResponse, Event,
    input::{Edit, Editor, Kind},
};
use unicode_segmentation::UnicodeSegmentation;

/// Editable value shared by the chip, strength and verification controls.
/// Desktop input arrives through Context. Custom keyboards can enqueue edits.
#[derive(Default)]
pub struct Entry {
    pub text: String,
    pub focused: bool,
    pending: Vec<Event>,
}
#[derive(Clone, Copy)]
enum Field {
    Code,
    Masked,
    Revealed,
    Tag,
}

impl Field {
    fn display(self, value: &str) -> std::borrow::Cow<'_, str> {
        if matches!(self, Self::Masked) {
            "•".repeat(value.graphemes(true).count()).into()
        } else {
            value.into()
        }
    }
    fn style(self, r: Rect, ink: Color) -> Text {
        Text::new(r.h * 0.32, ink)
    }
    fn position(self, p: &mut Painter, rect: Rect, text: &str, x: f32) -> usize {
        if matches!(self, Field::Code) {
            return text
                .grapheme_indices(true)
                .nth((x * 4. / rect.w).round() as usize)
                .map_or(text.len(), |(i, _)| i);
        }
        let index = p.hit_test_text(&self.display(text), self.style(rect, 0), x - rect.h * 0.22);
        if matches!(self, Self::Masked) {
            text.grapheme_indices(true)
                .nth(index / "•".len())
                .map_or(text.len(), |(i, _)| i)
        } else {
            index
        }
    }
}
impl Entry {
    pub fn send(&mut self, event: Event) {
        self.pending.push(event);
    }
    fn edit(&mut self, ui: &mut Ui, r: Rect, field: Field) -> (EditResponse, bool) {
        let private = !matches!(field, Field::Tag);
        let hit = ui.input.register(r, Kind::Edit);
        self.focused = hit.focused;
        let mut result = EditResponse {
            focused: hit.focused,
            ..Default::default()
        };
        if !hit.focused && self.pending.is_empty() && !ui.input.editors.contains_key(&hit.id) {
            return (result, false);
        }
        let editor = ui.input.editors.entry(hit.id).or_insert_with(|| Editor {
            caret: self.text.len(),
            ..Default::default()
        });
        editor.normalize(&self.text);
        let mut back = false;
        for (id, event) in &ui.input.edits {
            if *id != hit.id {
                continue;
            }
            match event {
                Edit::Press([x, _]) | Edit::Extend([x, _]) => {
                    let at = field.position(&mut ui.paint, r, &self.text, x - r.x + editor.offset);
                    editor.point(at, matches!(event, Edit::Extend(_)));
                }
                Edit::Input(event) => {
                    if private && matches!(event, Event::Key(Key::Copy)) {
                        continue;
                    }
                    back |= self.text.is_empty() && matches!(event, Event::Key(Key::Backspace));
                    editor.apply(&mut self.text, event, false, &mut result);
                }
            }
        }
        for event in self.pending.drain(..) {
            back |= self.text.is_empty() && matches!(event, Event::Key(Key::Backspace));
            if !private || !matches!(event, Event::Key(Key::Copy)) {
                editor.apply(&mut self.text, &event, false, &mut result);
            }
        }
        if hit.focused {
            ui.input.ime = Some(r);
        }
        if let Some(copied) = editor.copied.take() {
            ui.input.copied_text = Some(copied);
        }
        ui.input.redraw |= result.changed;
        (result, back)
    }

    // Keep selection offsets in UTF-8 source bytes, even for masked graphemes.
    fn paint(&self, ui: &mut Ui, r: Rect, field: Field, hint: &str) {
        let t = ui.theme;
        let style = field.style(r, t.text);
        let inner = Rect::new(r.x + r.h * 0.22, r.y, r.w - r.h * 0.44, r.h);
        let editor = ui
            .input
            .focus
            .and_then(|id| ui.input.editors.get_mut(&id))
            .filter(|_| self.focused);
        if self.text.is_empty() && editor.as_ref().is_none_or(|e| e.preedit.is_empty()) {
            ui.paint.text(r, hint, field.style(r, t.muted).center());
        }
        let Some(e) = editor else {
            let text = field.display(&self.text);
            let offset = (inner.w - ui.paint.measure(&text, style)).min(0.);
            ui.paint.text_at(inner, &text, style, offset);
            return;
        };
        e.normalize(&self.text);
        let sel = e.selection();
        let left = field.display(&self.text[..sel.start]);
        let right = field.display(&self.text[sel.end..]);
        let composing = !e.preedit.is_empty();
        let mid = field.display(if composing {
            &e.preedit
        } else {
            &self.text[sel.clone()]
        });
        let a = ui.paint.measure(&left, style);
        let b = a + ui.paint.measure(&mid, style);
        let caret = if composing || e.caret == sel.end {
            b
        } else {
            a
        };
        e.offset = e.offset.min(caret).max(caret - inner.w + 1.5).max(0.);
        let x = inner.x - e.offset;
        if !composing && !sel.is_empty() {
            let start = (x + a).max(inner.x);
            let end = (x + b).min(inner.right());
            if start < end {
                ui.paint.rounded(
                    Rect::new(start, r.y + r.h * 0.24, end - start, r.h * 0.52),
                    1.,
                    mix(t.surface, t.accent, 0.28),
                );
            }
        }
        ui.paint.text_at(inner, &left, style, -e.offset);
        ui.paint.text_at(
            inner,
            &mid,
            if composing {
                field.style(r, t.accent)
            } else {
                style
            },
            a - e.offset,
        );
        ui.paint.text_at(inner, &right, style, b - e.offset);
        let cursor = Rect::new(x + caret, r.y + r.h * 0.28, 1.5, r.h * 0.44);
        ui.paint.rounded(cursor, 0., t.accent);
        ui.input.ime = Some(cursor);
    }
}

#[derive(Default)]
pub struct CodeShake {
    pub entry: Entry,
    pub verified: bool,
    failed: bool,
    reaction: Pulse,
}
impl CodeShake {
    /// Validate exactly four ASCII digits. The callback runs only on completion.
    pub fn show(&mut self, ui: &mut Ui, r: Rect, validate: impl FnOnce(&str) -> bool) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        if self.failed && !self.reaction.visible(ui, 0.52) {
            self.entry.text.clear();
            self.failed = false;
        }
        let (response, _) = self
            .entry
            .edit(ui, s.rect([14., 26., 212., 72.]), Field::Code);
        let mut success = false;
        if response.changed {
            self.entry.text.retain(|c| c.is_ascii_digit());
            self.entry.text.truncate(4);
            self.verified = false;
            self.failed = false;
            if self.entry.text.len() == 4 {
                self.verified = validate(&self.entry.text);
                success = self.verified;
                self.failed = !self.verified;
                self.reaction.fire(ui);
            }
        }
        let k = self.reaction.progress(ui, 0.51);
        let shift = if self.failed {
            8. * (k * TAU * 3.).sin() * (1. - k)
        } else {
            0.
        };
        let mut a = s.draw(ui);
        for i in 0..4 {
            let ch = self.entry.text.as_bytes().get(i);
            let x = 18. + i as f32 * 53. + shift;
            let ok = self.verified && k >= i as f32 * 0.16;
            let focus = self.entry.focused && self.entry.text.len() == i;
            let edge = if self.failed {
                0xd05149
            } else if ok {
                0x28796a
            } else if focus {
                t.accent
            } else {
                t.border
            };
            a.rect([x, 32., 45., 60.], 12., edge);
            a.rect(
                [x + 2., 34., 41., 56.],
                10.,
                if ok { 0x28796a } else { t.surface },
            );
            if let Some(n) = ch {
                a.text(
                    x + 22.5,
                    62.,
                    &char::from(*n).to_string(),
                    23.,
                    if ok { 0xffffff } else { t.text },
                );
            } else if focus {
                a.line(&[[x + 22., 51.], [x + 22., 73.]], 1.5, t.text);
            }
        }
        success
    }
}

/// A four-segment length and character-variety indicator.
#[derive(Default)]
pub struct StrengthMeter {
    pub entry: Entry,
    pub revealed: bool,
    fill: Spring,
    blink: Pulse,
}
impl StrengthMeter {
    pub fn score(&self) -> usize {
        let text = &self.entry.text;
        let n = text.chars().count();
        let letters = text.chars().any(char::is_alphabetic);
        let digits = text.chars().any(|c| c.is_ascii_digit());
        let symbol = text.chars().any(|c| !c.is_alphanumeric());
        [
            n > 0,
            n >= 6,
            n >= 8 && digits && letters,
            n >= 10 && symbol && letters && digits,
        ]
        .into_iter()
        .filter(|&v| v)
        .count()
    }
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let field = if self.revealed {
            Field::Revealed
        } else {
            Field::Masked
        };
        let area = s.rect([15., 26., 166., 50.]);
        let (resp, _) = self.entry.edit(ui, area, field);
        let toggle = s.button(ui, [181., 26., 44., 50.]);
        if toggle.clicked {
            self.revealed = !self.revealed;
            self.blink.fire(ui);
        }
        let blink = 1. - (self.blink.progress(ui, 0.24) * PI).sin();
        let score = self.score();
        let p = self.fill.follow(ui, score as f32, 21., 0.87);
        let mut a = s.draw(ui);
        a.rect(
            [14., 26., 212., 50.],
            15.,
            if resp.focused { t.accent } else { t.border },
        );
        a.rect([15.5, 27.5, 209., 47.], 14., t.surface);
        a.oval(201., 51., 12., (8. * blink).max(1.), 0., t.text);
        a.oval(201., 51., 9., 6. * blink, 0., t.surface);
        a.disc(201., 51., 3.6 * blink, t.text);
        if !self.revealed {
            a.line(&[[191., 41.], [211., 61.]], 2., t.text);
        }
        for i in 0..4 {
            let x = 16. + i as f32 * 53.;
            a.rect([x, 88., 48., 6.], 3., t.soft);
            a.rect(
                [x, 88., 48. * unit(p - i as f32), 6.],
                3.,
                [t.border, 0xd44d43, 0xcf7931, 0x5284c0, 0x27806c][score],
            );
        }
        self.entry.paint(
            ui,
            area,
            if self.revealed {
                Field::Revealed
            } else {
                Field::Masked
            },
            "输入测试字符",
        );
        resp.changed
    }
}

#[derive(Default)]
pub struct ChipInput {
    pub entry: Entry,
    pub tags: Vec<String>,
    shake: Pulse,
}
impl ChipInput {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let (resp, back) = self
            .entry
            .edit(ui, s.rect([12., 65., 170., 43.]), Field::Tag);
        let add = s.button(ui, [188., 65., 40., 43.]);
        let mut changed = false;
        if back {
            changed = self.tags.pop().is_some();
        }
        if resp.submitted || add.clicked {
            let tag = self
                .entry
                .text
                .trim()
                .graphemes(true)
                .take(12)
                .collect::<String>();
            if !tag.is_empty() {
                if self.tags.iter().any(|v| v == &tag) {
                    self.shake.fire(ui);
                } else {
                    self.tags.push(tag);
                    self.entry.text.clear();
                    changed = true;
                }
            }
        }
        let q = self.shake.progress(ui, 0.37);
        let dx = 7. * (q * TAU * 3.).sin() * (1. - q);
        let mut remove = None;
        let first = self.tags.len().saturating_sub(3);
        for (i, tag) in self.tags[first..].iter().enumerate() {
            let x = 12. + i as f32 * 73.;
            if s.button(ui, [x, 18., 69., 36.]).clicked {
                remove = Some(first + i);
            }
            let mut a = s.draw(ui);
            a.rect([x, 18., 69., 36.], 18., mix(t.surface, t.accent, 0.13));
            a.label([x + 3., 19., 44., 34.], tag, 12., t.accent);
            a.text(x + 55., 36., "×", 15., t.accent);
        }
        if let Some(i) = remove {
            self.tags.remove(i);
            changed = true;
            ui.request_redraw();
        }
        let mut a = s.draw(ui);
        a.rect(
            [12. + dx, 65., 170., 43.],
            15.,
            if q < 1. {
                0xc44936
            } else if resp.focused {
                t.accent
            } else {
                t.border
            },
        );
        a.rect([13.5 + dx, 66.5, 167., 40.], 14., t.surface);
        a.disc(207., 86.5, 20., t.text);
        a.text(207., 86.5, "+", 21., t.surface);
        self.entry.paint(
            ui,
            s.rect([12. + dx, 65., 170., 43.]),
            Field::Tag,
            "添加标签",
        );
        changed
    }
}

#[derive(Default)]
pub struct StrokeChecklist {
    pub checked: [bool; 3],
    lines: [Spring; 3],
}
impl StrokeChecklist {
    pub fn show(&mut self, ui: &mut Ui, r: Rect, labels: [&str; 3]) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let mut changed = false;
        for (i, text) in labels.into_iter().enumerate() {
            let y = 22. + i as f32 * 40.;
            let h = s.button(ui, [23., y - 19., 194., 38.]);
            if h.clicked {
                self.checked[i] = !self.checked[i];
                changed = true;
            }
            let q = unit(self.lines[i].follow(ui, u8::from(self.checked[i]) as f32, 14., 0.9));
            let w =
                (ui.paint.measure(text, Text::new(14. * s.k, t.text).bold()) / s.k + 3.).min(145.);
            let mut a = s.draw(ui);
            a.rect([30., y - 10., 20., 20.], 6., mix(t.border, t.accent, q));
            a.rect([32., y - 8., 16., 16.], 4., mix(t.surface, t.accent, q));
            a.check(
                40.,
                y,
                0.68,
                unit(q * 1.4),
                mix(t.surface, t.on_accent(), q),
            );
            a.label([60., y - 16., w, 32.], text, 14., mix(t.text, t.muted, q));
            if q > 0.18 {
                a.line(&[[59., y], [59. + w * (q - 0.18) / 0.82, y]], 1.8, t.muted);
            }
        }
        changed
    }
}

#[derive(Default)]
pub struct PebbleRating {
    pub rating: usize,
    bounce: Pulse,
    lift: [Spring; 5],
}
impl PebbleRating {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let old = self.rating;
        let mut preview = None;
        for i in 0..5 {
            let h = s.button(ui, [10. + i as f32 * 44., 27., 44., 70.]);
            if h.hover || h.pressed {
                preview = Some(i + 1);
            }
            if h.clicked {
                self.rating = i + 1;
                self.bounce.fire(ui);
            }
        }
        let p = self.bounce.progress(ui, 0.68);
        for i in 0..5 {
            let on = i < preview.unwrap_or(self.rating);
            let v = self.lift[i].follow(ui, u8::from(on) as f32, 28., 0.62);
            let jump = if i < self.rating {
                (unit(p * 2.1 - 0.26 * i as f32) * PI).sin() * 14.
            } else {
                0.
            };
            let mut a = s.draw(ui);
            let x = 32. + i as f32 * 44.;
            let h = [13., 17., 15., 19., 21.][i];
            a.oval(x, 84., 14., 2.3, 0., t.soft);
            a.oval(
                x,
                80. - h - jump - 4. * v,
                17.,
                h,
                [0.38, -0.3, 0.13, 0.5, -0.35][i],
                mix(t.border, t.accent, v),
            );
            a.disc(
                x - 5.,
                75. - h - jump - 4. * v,
                2.,
                mix(t.soft, t.surface, v),
            );
        }
        self.rating != old
    }
}

#[derive(Default)]
pub struct NotchSlider {
    pub index: usize,
    thumb: Spring,
    stretch: Spring,
}
impl NotchSlider {
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let old = self.index;
        let pad = s.pad(ui, [5., 21., 230., 84.]);
        let v = pad.point.map(|[x, _]| ((x - 24.) / 48.).clamp(0., 4.));
        if let Some(v) = v {
            self.index = v.round() as usize;
        }
        self.index = self.index.min(4);
        let p = if pad.held {
            self.thumb.place(ui, v.unwrap_or(self.index as f32))
        } else {
            self.thumb.follow(ui, self.index as f32, 24., 0.61)
        };
        let stretch = self
            .stretch
            .follow(ui, u8::from(pad.held) as f32, 24., 0.74);
        let mut a = s.draw(ui);
        a.line(&[[24., 78.], [216., 78.]], 5., t.soft);
        a.line(&[[24., 78.], [24. + 48. * p, 78.]], 5., t.accent);
        for (i, label) in ["XS", "S", "M", "L", "XL"].iter().enumerate() {
            let x = 24. + i as f32 * 48.;
            let k = unit(1. - (p - i as f32).abs());
            a.text(
                x,
                47. - 9. * k,
                label,
                12. + 3. * k,
                mix(t.muted, t.text, k),
            );
            a.disc(x, 78., 4., if p >= i as f32 { t.accent } else { t.border });
        }
        let w = 24. + 12. * stretch;
        a.rect([24. + p * 48. - w * 0.5, 66., w, 24.], 12., t.text);
        a.disc(24. + p * 48., 78., 3., t.surface);
        old != self.index
    }
}

#[derive(Default)]
pub struct PlanPicker {
    pub index: usize,
    marker: Spring,
}
impl PlanPicker {
    pub fn show(&mut self, ui: &mut Ui, r: Rect, plans: [(&str, &str); 3]) -> bool {
        let s = Stage::new(r);
        let t = ui.theme;
        let old = self.index;
        for i in 0..3 {
            if s.button(ui, [7. + 77. * i as f32, 14., 72., 96.]).clicked {
                self.index = i;
            }
        }
        self.index = self.index.min(2);
        let p = self.marker.follow(ui, self.index as f32, 21., 0.65);
        let mut a = s.draw(ui);
        let squeeze = 5. * (p * PI).sin().abs();
        a.rect(
            [5. + 77. * p, 12. + squeeze, 76., 100. - 2. * squeeze],
            16.,
            t.accent,
        );
        for (i, (label, price)) in plans.iter().enumerate() {
            let x = 7. + 77. * i as f32;
            let on = self.index == i;
            a.rect(
                [x, 14. + squeeze, 72., 96. - 2. * squeeze],
                14.,
                if on {
                    mix(t.surface, t.accent, 0.075)
                } else {
                    t.soft
                },
            );
            a.label([x, 22., 72., 24.], label, 13., t.muted);
            a.label([x, 47., 72., 26.], price, 17., t.text);
            a.disc(x + 36., 88., 8., if on { t.accent } else { t.border });
            if on {
                a.check(x + 36., 88., 0.52, 1., t.on_accent());
            }
        }
        self.index != old
    }
}

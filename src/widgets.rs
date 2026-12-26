use crate::{
    Color, Event, Key, Painter, Rect, Text, Ui,
    controls::{self, SliderTrack},
    input::{Edit, Editor, Kind},
};
use crate::{MotionMode, mix, motion::Role};
use std::ops::RangeInclusive;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

#[derive(Clone, Copy, Default)]
pub struct EditResponse {
    pub changed: bool,
    pub focused: bool,
    /// Selected UTF-8 byte range, ordered even during a backward drag.
    pub selection: Option<(usize, usize)>,
    /// The selected text is available via Ui::take_copied_text().
    pub copied: bool,
    /// Enter was pressed in this field. The value includes edits from the same frame.
    pub submitted: bool,
}

impl Ui<'_> {
    #[track_caller]
    pub fn label(&mut self, label: &str) {
        self.text(label, Text::new(15., self.theme.text));
    }

    #[track_caller]
    pub fn heading(&mut self, label: &str) {
        self.text(label, self.style().heading(21., self.theme.text));
    }

    #[track_caller]
    pub fn text(&mut self, label: &str, style: Text) {
        let (w, h) = self.paint.measure_size(label, style);
        let rect = self.allocate(w.ceil() + 2., h.ceil().max(style.size + 8.));
        let rect = self.widget_rect(rect);
        self.paint.text(rect, label, style);
    }

    #[track_caller]
    pub fn separator(&mut self) {
        let rect = self.take(1.);
        let rect = self.widget_rect(rect);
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

    pub(crate) fn button_hit(&mut self, rect: Rect) -> crate::input::Response {
        let hit = self.input.register(rect, Kind::Button);
        self.input.redraw |= hit.clicked;
        if hit.ring {
            self.ring(rect);
        }
        hit
    }

    fn button_face(&mut self, rect: Rect, hit: &crate::input::Response) -> (Rect, f32, f32) {
        let over = hit.hover || hit.ring;
        let down = hit.pressed && hit.hover;
        if self.motion_mode() != MotionMode::Expressive {
            let (h, d) = self.control_motion(rect, (over, down));
            return (rect, h, d);
        }
        let (h, d) = self.react(Role::Button, rect, over, down, hit.clicked);
        let mut face = rect.inset(d * 1.9);
        face.y += 1.2 * d - 1.35 * h;
        (face, h, d)
    }

    /// Custom push button. Pressing compresses its face, while its layout
    /// slot and hit target remain stationary. Hover and pressure are 0..1.
    #[track_caller]
    pub fn pressable(
        &mut self,
        target: Rect,
        draw: impl FnOnce(&mut Painter, Rect, f32, f32),
    ) -> bool {
        let at = self.widget_rect(target);
        self.pressable_at(at, draw)
    }

    /// Animate pressure and hover inside a layout already moved by its parent.
    pub fn pressable_at(
        &mut self,
        r: Rect,
        draw: impl FnOnce(&mut Painter, Rect, f32, f32),
    ) -> bool {
        let hit = self.button_hit(r);
        let (face, h, d) = self.button_face(r, &hit);
        draw(&mut self.paint, face, h, d);
        hit.clicked
    }

    /// A list row changes its local tint and content inset, never the
    /// outline or the position of its neighbors.
    pub fn row_action(&mut self, r: Rect, draw: impl FnOnce(&mut Painter, bool, f32, f32)) -> bool {
        let hit = self.button_hit(r);
        let (h, d) = self.react(
            Role::Row,
            r,
            hit.hover || hit.ring,
            hit.pressed,
            hit.clicked,
        );
        draw(&mut self.paint, hit.hover, h, d);
        hit.clicked
    }

    /// Custom control with standard focus, hover and activation behavior.
    #[track_caller]
    pub fn clickable(&mut self, rect: Rect, draw: impl FnOnce(&mut Painter, bool, bool)) -> bool {
        let pos = self.widget_rect(rect);
        // The closure owns its geometry. Translate its primitives and the
        // corresponding hit target together, keeping their intrinsic size.
        let moved = Rect {
            x: pos.x,
            y: pos.y,
            ..rect
        };
        let hit = self.button_hit(moved);
        self.paint.offset = [moved.x - rect.x, moved.y - rect.y];
        draw(&mut self.paint, hit.hover, hit.pressed);
        self.paint.offset = [0.; 2];
        hit.clicked
    }

    /// Use the supplied geometry directly, e.g. after animate_rect or while dragging.
    pub fn clickable_at(
        &mut self,
        rect: Rect,
        draw: impl FnOnce(&mut Painter, bool, bool),
    ) -> bool {
        let response = self.button_hit(rect);
        draw(&mut self.paint, response.hover, response.pressed);
        response.clicked
    }

    #[track_caller]
    pub fn button(&mut self, label: &str) -> bool {
        self.button_impl(label, None)
    }

    /// The icon callback receives its center and foreground color.
    #[track_caller]
    pub fn icon_button(&mut self, label: &str, icon: fn(&mut Painter, f32, f32, Color)) -> bool {
        self.button_impl(label, Some(icon))
    }

    #[track_caller]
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
        let r = self.widget_rect(r);
        let hit = self.button_hit(r);
        let (r, hover, press) = self.button_face(r, &hit);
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

    #[track_caller]
    pub fn checkbox(&mut self, label: &str, value: &mut bool) -> bool {
        self.toggle(label, value, false)
    }

    #[track_caller]
    pub fn switch(&mut self, label: &str, value: &mut bool) -> bool {
        self.toggle(label, value, true)
    }

    #[track_caller]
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
        let r = self.widget_rect(r);
        let hit = self.button_hit(r);
        if hit.clicked {
            *value = !*value;
        }
        let expressive = self.motion_mode() == MotionMode::Expressive;
        let progress = self.animate_control(
            u8::from(*value) as f32,
            if expressive && switch { 178 } else { 140 },
        );
        let (hot, contact) = self.react(
            if switch { Role::Toggle } else { Role::Check },
            r,
            hit.hover || hit.ring,
            hit.pressed,
            hit.clicked,
        );
        let p = &mut self.paint;
        if switch {
            let color = mix(
                mix(t.border, t.accent, progress),
                mix(t.muted, t.hover, progress),
                hot,
            );
            let cy = r.cy();
            let x = r.right() - 42.;
            p.text(Rect::new(r.x, r.y, r.w - 48., r.h), label, style);
            p.rounded(Rect::new(x, cy - 12., 42., 24.), 12., color);
            let stretch = if expressive {
                hot * 0.8 + contact * 2.7 + progress * (1. - progress) * 8.
            } else {
                0.
            };
            let cx = x + 12. + 18. * progress;
            if stretch > 0.05 {
                p.rounded(
                    Rect::new(cx - 9. - stretch * progress, cy - 9., 18. + stretch, 18.),
                    9.,
                    0xffffff,
                );
            } else {
                p.circle(cx, cy, 9., 0xffffff);
            }
        } else {
            let mut ink = t;
            if expressive {
                ink.border = mix(t.border, t.hover, hot);
                ink.accent = mix(t.accent, t.hover, hot);
            }
            let face = if expressive {
                Rect {
                    y: r.y + contact * 1.4,
                    ..r
                }
            } else {
                r
            };
            let text_rect =
                controls::checkbox(p, face, ink, *value, hit.hover && !expressive, progress);
            let text_rect = Rect {
                y: r.y,
                ..text_rect
            };
            p.text(text_rect, label, style);
        }
        hit.clicked
    }

    #[track_caller]
    pub fn segmented(&mut self, labels: &[&str], selected: &mut usize) -> bool {
        if labels.is_empty() {
            return false;
        }
        let t = self.theme;
        let old = *selected;
        *selected = old.min(labels.len() - 1);
        let r = self.allocate(92. * labels.len() as f32, 42.);
        let r = self.widget_rect(r);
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
    #[track_caller]
    pub fn slider(&mut self, value: &mut f32, range: RangeInclusive<f32>) -> bool {
        self.slider_with(value, range, |ui, rect, fraction, active| {
            let emphasis = if ui.motion_mode() == MotionMode::Expressive {
                let down = ui
                    .input
                    .active
                    .is_some_and(|i| i + 1 == ui.input.hits.len());
                let (over, grab) = ui.react(Role::Slider, rect, active, down, false);
                over + 1.55 * grab
            } else {
                ui.control_motion(rect, (active, false)).0
            };
            SliderTrack::new(rect).paint_emphasis(&mut ui.paint, ui.theme, fraction, emphasis);
        })
    }

    #[track_caller]
    pub(crate) fn slider_with(
        &mut self,
        value: &mut f32,
        range: RangeInclusive<f32>,
        paint: impl FnOnce(&mut Self, Rect, f32, bool),
    ) -> bool {
        let (lo, hi) = range.into_inner();
        let r = self.allocate(200., 28.);
        let r = self.widget_rect(r);
        let response = self.input.register(r, Kind::Slider);
        if response.ring && self.motion_mode() != MotionMode::Expressive {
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
        if self.motion_mode() == crate::MotionMode::Expressive {
            fraction =
                self.animate_control(fraction, if response.drag.is_some() { 0 } else { 125 });
        }
        paint(
            self,
            r,
            fraction,
            response.hover || response.pressed || response.ring,
        );
        self.input.redraw |= old != *value;
        old != *value
    }

    /// Single-line UTF-8 input with IME pre-edit and horizontal scrolling.
    #[track_caller]
    pub fn input(&mut self, value: &mut String, placeholder: &str) -> bool {
        let r = self.allocate(220., 42.);
        self.input_impl(r, value, placeholder, true).changed
    }

    /// Borderless single-line editor with the same padding and IME support as `input`.
    #[track_caller]
    pub fn input_line(&mut self, r: Rect, value: &mut String, placeholder: &str) -> EditResponse {
        self.input_impl(r, value, placeholder, false)
    }

    /// Borderless editor with soft wrapping and a 23 px line height. Enter submits.
    /// Shift+Enter on desktop and a newline in Event::Text insert a line break.
    #[track_caller]
    pub fn input_multiline(
        &mut self,
        r: Rect,
        value: &mut String,
        placeholder: &str,
    ) -> EditResponse {
        let r = self.widget_rect(r);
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
        editor.normalize(value);
        editor.autoscroll = false;
        for (id, edit) in &self.input.edits {
            if *id != response.id {
                continue;
            }
            let event = match edit {
                Edit::Press([px, py]) | Edit::Extend([px, py]) => {
                    let rows = wrap(&mut self.paint, value);
                    let extend = matches!(edit, Edit::Extend(_));
                    editor.first = editor.first.min(rows.len().saturating_sub(count));
                    if extend {
                        if *py < top && editor.first > 0 {
                            editor.first -= 1;
                            editor.autoscroll = response.pressed && editor.first > 0;
                        } else if *py > top + height * count as f32
                            && editor.first + count < rows.len()
                        {
                            editor.first += 1;
                            editor.autoscroll =
                                response.pressed && editor.first + count < rows.len();
                        }
                    }
                    let index = ((*py - top) / height) as usize;
                    let i = editor.first + index.min(count - 1);
                    let pos = rows.get(i).map_or(value.len(), |range| {
                        range.start
                            + self
                                .paint
                                .hit_test_text(&value[range.clone()], style, *px - x)
                    });
                    editor.point(pos, extend);
                    continue;
                }
                Edit::Input(event) => event,
            };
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
                editor.anchor = None;
            } else {
                editor.apply(value, event, true, &mut result);
            }
        }

        // Preedit participates in layout but never mutates the submitted value.
        let mut text = std::borrow::Cow::Borrowed(value.as_str());
        let selection = editor.selection();
        let mut insertion = editor.caret;
        let composing = result.focused && !editor.preedit.is_empty();
        if composing {
            insertion = selection.start;
            text.to_mut()
                .replace_range(selection.clone(), &editor.preedit);
        }
        let caret = insertion + if composing { editor.preedit.len() } else { 0 };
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
            if result.focused && !composing {
                highlight(
                    &mut self.paint,
                    rect,
                    &text,
                    range.clone(),
                    selection.clone(),
                    0.,
                    t,
                );
            }
            let a = insertion.clamp(range.start, range.end);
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
        if let Some(text) = editor.copied.take() {
            self.input.copied_text = Some(text);
        }
        let range = editor.selection();
        result.selection =
            (!range.is_empty() && result.focused).then_some((range.start, range.end));
        if editor.autoscroll {
            self.request_redraw_after(std::time::Duration::from_millis(32));
        }
        self.input.redraw |= result.changed;
        result
    }

    #[track_caller]
    fn input_impl(
        &mut self,
        r: Rect,
        value: &mut String,
        placeholder: &str,
        framed: bool,
    ) -> EditResponse {
        let r = self.widget_rect(r);
        let response = self.input.register(r, Kind::Edit);
        let mut result = EditResponse {
            focused: response.focused,
            ..Default::default()
        };
        let t = self.theme;
        if framed && self.motion_mode() == MotionMode::Expressive {
            let (h, f) = self.react(Role::Field, r, response.hover, response.focused, false);
            self.paint
                .control(r, 9., mix(t.border, t.accent, (0.42 * h).max(f)));
            self.paint.control(r.inset(1. + 0.8 * f), 8., t.surface);
        } else if framed {
            controls::input_frame(&mut self.paint, r, t, response.hover, response.focused);
        }
        let inner = Rect::new(r.x + 13., r.y, (r.w - 26.).max(0.), r.h);
        let style = Text::new(15., t.text);
        let Some(editor) = self.input.editors.get_mut(&response.id) else {
            if value.is_empty() {
                self.paint.text(inner, placeholder, Text::new(15., t.muted));
            } else {
                self.paint.text(inner, value, style);
            }
            return result;
        };
        editor.normalize(value);
        editor.autoscroll = false;
        for (id, edit) in &self.input.edits {
            if *id != response.id {
                continue;
            }
            match edit {
                Edit::Press([x, _]) | Edit::Extend([x, _]) => {
                    let extend = matches!(edit, Edit::Extend(_));
                    let pos = self
                        .paint
                        .hit_test_text(value, style, *x - inner.x + editor.offset);
                    editor.point(pos, extend);
                    editor.autoscroll = extend
                        && response.pressed
                        && ((*x < inner.x && pos > 0) || (*x > inner.right() && pos < value.len()));
                    if editor.autoscroll {
                        let max = (self.paint.measure(value, style) - inner.w + 1.).max(0.);
                        editor.offset =
                            (editor.offset + if *x < inner.x { -12. } else { 12. }).clamp(0., max);
                        editor.point(
                            self.paint
                                .hit_test_text(value, style, *x - inner.x + editor.offset),
                            true,
                        );
                    }
                }
                Edit::Input(event) => editor.apply(value, event, false, &mut result),
            }
        }
        if value.is_empty() && (!response.focused || editor.preedit.is_empty()) {
            self.paint.text(inner, placeholder, Text::new(15., t.muted));
        }
        if response.focused {
            let selection = editor.selection();
            let (a, b) = if editor.preedit.is_empty() {
                (editor.caret, editor.caret)
            } else {
                (selection.start, selection.end)
            };
            let left = self.paint.measure(&value[..a], style);
            let pre = self.paint.measure(&editor.preedit, style);
            let caret = left + pre;
            editor.offset = editor.offset.min(caret).max(caret - inner.w + 1.).max(0.);
            let x = inner.x + caret - editor.offset;
            if editor.preedit.is_empty() {
                highlight(
                    &mut self.paint,
                    inner,
                    value,
                    0..value.len(),
                    selection,
                    editor.offset,
                    t,
                );
            }
            self.paint
                .text_at(inner, &value[..a], style, -editor.offset);
            self.paint.text_at(
                inner,
                &editor.preedit,
                Text::new(15., t.accent),
                left - editor.offset,
            );
            self.paint
                .text_at(inner, &value[b..], style, caret - editor.offset);
            let cursor = Rect::new(x, inner.cy() - 10., 1.5, 20.);
            self.paint.rounded(cursor, 0., t.accent);
            self.input.ime = Some(cursor);
        } else {
            self.paint.text(inner, value, style);
        }
        if let Some(text) = editor.copied.take() {
            self.input.copied_text = Some(text);
        }
        let range = editor.selection();
        result.selection =
            (!range.is_empty() && result.focused).then_some((range.start, range.end));
        if editor.autoscroll {
            self.request_redraw_after(std::time::Duration::from_millis(32));
        }
        self.input.redraw |= result.changed;
        result
    }
}

fn highlight(
    p: &mut Painter,
    r: Rect,
    text: &str,
    row: std::ops::Range<usize>,
    selection: std::ops::Range<usize>,
    offset: f32,
    t: crate::Theme,
) {
    let style = Text::new(15., t.text);
    if selection.is_empty() || selection.start > row.end || selection.end <= row.start {
        return;
    }
    let a = selection.start.max(row.start);
    let b = selection.end.min(row.end);
    let left = (p.measure(&text[row.start..a], style) - offset).max(0.);
    let extra = if selection.end > row.end { 3. } else { 0. };
    let right = (p.measure(&text[row.start..b], style) - offset + extra).min(r.w);
    if right > left {
        let h = r.h.min(22.);
        p.rounded(
            Rect::new(r.x + left, r.cy() - h / 2., right - left, h),
            2.,
            crate::mix(t.surface, t.accent, 0.28),
        );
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
    pub(crate) fn normalize(&mut self, value: &str) {
        self.caret = caret_boundary(value, self.caret);
        self.anchor = self.anchor.map(|i| caret_boundary(value, i));
    }
    pub(crate) fn point(&mut self, pos: usize, extend: bool) {
        if extend {
            self.anchor.get_or_insert(self.caret);
        } else {
            self.anchor = Some(pos);
        }
        self.caret = pos;
        self.preedit.clear();
    }
    pub(crate) fn selection(&self) -> std::ops::Range<usize> {
        let a = self.anchor.unwrap_or(self.caret);
        a.min(self.caret)..a.max(self.caret)
    }
    pub(crate) fn apply(
        &mut self,
        value: &mut String,
        event: &Event,
        multiline: bool,
        result: &mut EditResponse,
    ) {
        self.normalize(value);
        self.autoscroll = false;
        let selection = self.selection();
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
                if !selection.is_empty() {
                    self.copied = Some(value[selection].to_owned());
                    result.copied = true;
                }
                return;
            }
            Event::Preedit(s) => {
                self.preedit.clone_from(s);
                return;
            }
            Event::Key(Key::SelectAll) => {
                self.anchor = Some(0);
                self.caret = value.len();
                return;
            }
            Event::Key(Key::Home) => self.caret = 0,
            Event::Key(Key::End) => self.caret = value.len(),
            Event::Key(Key::Left) => {
                self.caret = if selection.is_empty() {
                    prev
                } else {
                    selection.start
                }
            }
            Event::Key(Key::Right) => {
                self.caret = if selection.is_empty() {
                    next
                } else {
                    selection.end
                }
            }
            Event::Text(_) | Event::Key(Key::Space | Key::Delete | Key::Backspace) => {
                let range = if !selection.is_empty() {
                    selection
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
        self.anchor = None;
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

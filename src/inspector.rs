//! A property inspector shared by immediate and retained UIs.
//!
//! Keep a list of [Property]s in the application model to preserve intermediate
//! edits such as "-" and "1e". Hosts that own their values and undo history can
//! use [Field] directly to choose controls, validate input and lay out each row.

use crate::{Rect, Text, Ui};
use std::ops::RangeInclusive;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Float(f32),
    Vector3([f32; 3]),
    Text(String),
    Bool(bool),
    Integer(i32),
}

/// The editor requested by the binding, before applying read-only policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Editor {
    Float,
    Vector3,
    Text,
    Bool,
    Integer,
    Slider,
}

impl Editor {
    /// Validate a single component. Partial numeric edits stay in the control
    /// until they can safely be sent to the data model.
    pub fn accepts(self, text: &str) -> bool {
        match self {
            Self::Float | Self::Vector3 | Self::Slider => parse_float(text).is_some(),
            Self::Integer => text.trim().parse::<i32>().is_ok(),
            Self::Text => true,
            Self::Bool => text.trim().parse::<bool>().is_ok(),
        }
    }

    pub fn placeholder(self, component: usize) -> &'static str {
        match self {
            Self::Vector3 => ["X", "Y", "Z"].get(component).copied().unwrap_or(""),
            Self::Float | Self::Integer => "0",
            _ => "",
        }
    }
}

fn parse_float(text: &str) -> Option<f32> {
    text.trim().parse::<f32>().ok().filter(|v| v.is_finite())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Label,
    Input,
    Checkbox,
    Slider,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub editor: Editor,
    pub read_only: bool,
}

/// Coordinates relative to the row. Only the first [Field::components] slots
/// in `editors` are populated.
#[derive(Clone, Copy, Debug)]
pub struct RowLayout {
    pub height: f32,
    pub label: Rect,
    pub editors: [Rect; 3],
}

impl Field {
    pub fn components(self) -> usize {
        if self.editor == Editor::Vector3 { 3 } else { 1 }
    }

    pub fn control(self) -> Control {
        if self.read_only {
            return Control::Label;
        }
        match self.editor {
            Editor::Bool => Control::Checkbox,
            Editor::Slider => Control::Slider,
            _ => Control::Input,
        }
    }

    /// Dimensions in logical pixels. Keep the labels aligned across rows.
    /// On narrow panels move the label above the editors, then stack the axes.
    pub fn layout(self, width: f32) -> RowLayout {
        const HEIGHT: f32 = 28.;
        const GAP: f32 = 6.;
        let width = width.max(0.);
        let compact = width < 280.;
        let stack = width < 174.;
        let label = if compact {
            Rect::new(0., 0., width, 20.)
        } else {
            Rect::new(0., 0., (width * 0.34).min(152.), HEIGHT)
        };
        let x = if compact { 0. } else { label.right() + GAP };
        let y = if compact { label.bottom() + 2. } else { 0. };
        let count = self.components();
        let columns = if stack { 1 } else { count } as f32;
        let cell = (width - x - GAP * (columns - 1.)) / columns;
        let mut editors = [Rect::default(); 3];
        for (i, rect) in editors[..count].iter_mut().enumerate() {
            let i = i as f32;
            *rect = if stack {
                Rect::new(x, y + i * (HEIGHT + GAP), cell, HEIGHT)
            } else {
                Rect::new(x + i * (cell + GAP), y, cell, HEIGHT)
            };
        }
        RowLayout {
            height: editors[count - 1].bottom(),
            label,
            editors,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Property {
    pub name: String,
    value: Value,
    field: Field,
    range: RangeInclusive<f32>,
    drafts: [String; 3],
}

impl Property {
    pub fn new(name: impl Into<String>, value: Value) -> Self {
        let mut drafts = [String::new(), String::new(), String::new()];
        let editor = match &value {
            Value::Float(v) => {
                drafts[0] = v.to_string();
                Editor::Float
            }
            Value::Vector3(v) => {
                drafts = v.map(|n| n.to_string());
                Editor::Vector3
            }
            Value::Text(v) => {
                drafts[0].clone_from(v);
                Editor::Text
            }
            Value::Bool(v) => {
                drafts[0] = v.to_string();
                Editor::Bool
            }
            Value::Integer(v) => {
                drafts[0] = v.to_string();
                Editor::Integer
            }
        };
        Self {
            name: name.into(),
            value,
            field: Field {
                editor,
                read_only: false,
            },
            range: 0.0..=1.0,
            drafts,
        }
    }

    pub fn read_only(mut self) -> Self {
        self.field.read_only = true;
        self
    }

    /// Use a slider for a float. An invalid range leaves the editor unchanged.
    pub fn slider(mut self, range: RangeInclusive<f32>) -> Self {
        let span = *range.end() - *range.start();
        if let Value::Float(v) = &mut self.value
            && span > 0.
            && span.is_finite()
            && v.is_finite()
        {
            *v = v.clamp(*range.start(), *range.end());
            self.drafts[0] = v.to_string();
            self.field.editor = Editor::Slider;
            self.range = range;
        }
        self
    }

    pub fn value(&self) -> &Value {
        &self.value
    }

    pub fn field(&self) -> Field {
        self.field
    }

    fn commit(&mut self, index: usize) -> bool {
        if self.field.read_only || index >= self.field.components() {
            return false;
        }
        let draft = &self.drafts[index];
        match &mut self.value {
            Value::Float(v) => parse_float(draft).is_some_and(|n| replace(v, n)),
            Value::Vector3(v) => parse_float(draft).is_some_and(|n| replace(&mut v[index], n)),
            Value::Integer(v) => draft.trim().parse().is_ok_and(|n| replace(v, n)),
            Value::Text(v) => replace(v, draft.clone()),
            Value::Bool(v) => draft.trim().parse().is_ok_and(|n| replace(v, n)),
        }
    }

    fn show(&mut self, ui: &mut Ui<'_>, index: usize) -> bool {
        match self.field.control() {
            Control::Label => {
                ui.paint.text(
                    ui.available(),
                    &self.drafts[index],
                    Text::new(14., ui.theme.muted),
                );
                false
            }
            Control::Input => {
                let rect = ui.available();
                let editor = self.field.editor;
                let edited = ui.input(&mut self.drafts[index], editor.placeholder(index));
                if !editor.accepts(&self.drafts[index]) {
                    ui.paint.rounded(
                        Rect::new(rect.x, rect.bottom() - 2., rect.w, 2.),
                        1.,
                        0xe15a55,
                    );
                }
                edited && self.commit(index)
            }
            Control::Slider => {
                let Value::Float(v) = &mut self.value else {
                    return false;
                };
                if ui.slider(v, self.range.clone()) {
                    self.drafts[0] = v.to_string();
                    true
                } else {
                    false
                }
            }
            Control::Checkbox => {
                let Value::Bool(v) = &mut self.value else {
                    return false;
                };
                if ui.checkbox("", v) {
                    self.drafts[0] = v.to_string();
                    true
                } else {
                    false
                }
            }
        }
    }
}

fn replace<T: PartialEq>(value: &mut T, new: T) -> bool {
    if *value == new {
        return false;
    }
    *value = new;
    true
}

impl Ui<'_> {
    /// Draw one property and report a committed change to its typed value.
    pub fn property(&mut self, property: &mut Property) -> bool {
        let layout = property.field.layout(self.available().w);
        let row = self.take(layout.height);
        if row.h < layout.height {
            return false;
        }
        let place = |r: Rect| Rect::new(r.x + row.x, r.y + row.y, r.w, r.h);
        self.paint.text(
            place(layout.label),
            &property.name,
            Text::new(14., self.theme.text),
        );
        let mut changed = false;
        for (i, &editor) in layout.editors[..property.field.components()]
            .iter()
            .enumerate()
        {
            changed |= self.at(place(editor), |ui| property.show(ui, i));
        }
        changed
    }

    /// Draw a column of properties. Returns the index of the last changed row.
    pub fn inspector(&mut self, properties: &mut [Property]) -> Option<usize> {
        let mut changed = None;
        for (i, property) in properties.iter_mut().enumerate() {
            if self.property(property) {
                changed = Some(i);
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drafts_preserve_the_last_valid_value_and_other_axes() {
        let mut p = Property::new("Position", Value::Vector3([1., 2., 3.]));
        for text in ["", "-", "NaN", "1e90", "1e"] {
            p.drafts[1] = text.into();
            assert!(!p.commit(1));
            assert_eq!(p.value(), &Value::Vector3([1., 2., 3.]));
        }
        p.drafts[1] = "-1.5e2".into();
        assert!(p.commit(1));
        assert!(!p.commit(1));
        assert_eq!(p.value(), &Value::Vector3([1., -150., 3.]));
        let mut p = p.read_only();
        p.drafts[1] = "8".into();
        assert!(!p.commit(1));
        assert_eq!(p.field().control(), Control::Label);
        assert_eq!(p.value(), &Value::Vector3([1., -150., 3.]));
    }

    #[test]
    fn scalar_editors_preserve_their_types() {
        let p = Property::new("Intensity", Value::Float(2.)).slider(0.0..=1.0);
        assert_eq!(p.field().control(), Control::Slider);
        assert_eq!(p.value(), &Value::Float(1.));
        assert_eq!(
            Property::new("Visible", Value::Bool(false))
                .field()
                .control(),
            Control::Checkbox
        );
        assert!(!Editor::Integer.accepts("0.5"));
        assert!(!Editor::Integer.accepts("2147483648"));
        assert!(Editor::Integer.accepts("-2147483648"));
        assert!(Editor::Text.accepts("中文"));
    }

    #[test]
    fn compact_rows_keep_all_components_inside_the_panel() {
        let field = Field {
            editor: Editor::Vector3,
            read_only: false,
        };
        for width in [0., 100., 201., 279., 280., 320., 1200.] {
            let row = field.layout(width);
            let mut previous = row.label;
            for rect in row.editors {
                assert!(rect.x >= previous.right() || rect.y >= previous.bottom());
                assert!(rect.right() <= width + 0.001);
                assert!(rect.bottom() <= row.height);
                previous = rect;
            }
            assert!((previous.right() - width).abs() <= 0.001);
        }
    }
}

//! 保留模式适配层。属性的类型、只读策略、校验和排版由 Luma 决定。
//! 编辑器保留原生控件 ID，沿用现有的聚焦、输入、撤销和脚本回调路径。

use crate::layout::Layout;
use crate::types::WidgetId;
use crate::widget::Widget;
use crate::widget_tree::WidgetTree;
use crate::widgets::{Checkbox, HStack, InputField, Label, ScrollView, Slider, VStack, WrapMode};
use luma_ui::color_picker::{Channel, PickerLayout, Rgba};
use luma_ui::inspector::{ActionRow, Control, EmptySelection, Field, Section};
use parking_lot::Mutex;

use std::sync::Arc;

#[derive(Clone)]
pub(crate) enum InspectorRow {
    Property(Field),
    Heading {
        axes: bool,
    },
    Actions,
    Empty,
    Picker {
        color: Arc<Mutex<Rgba>>,
        alpha: bool,
    },
}

// 同一列的标签、数值、色样与按钮沿相同的内边距对齐，最大化时限制阅读宽度。
fn column(width: f32) -> (f32, f32) {
    let content = (width - 24.).clamp(0., 680.);
    ((width - content) * 0.5, content)
}

impl InspectorRow {
    pub(crate) fn draw(&self, canvas: &mut crate::Canvas, layout: &Layout) {
        let scale = crate::signals::ui_get_content_scale().max(f32::EPSILON);
        let (left, width) = column(layout.width / scale);
        let mut p = crate::luma::ScaledCanvas::new(canvas, scale);
        match self {
            Self::Picker { color, .. } => {
                let rect =
                    PickerLayout::new(luma_ui::Rect::new(left, 0., width, layout.height / scale))
                        .preview;
                color.lock().preview(&mut p, rect);
            }
            Self::Empty => {
                let bounds = luma_ui::Rect::new(left, 0., width, EmptySelection::HEIGHT);
                EmptySelection::new(bounds).paint(&mut p, crate::luma::theme());
            }
            Self::Heading { axes } => {
                let mut section = Section::new(width, *axes);
                section.bounds.x = left;
                section.paint(&mut p, crate::luma::theme());
            }
            _ => {}
        }
    }
}

/// 每个滑块与本行色样共享一个颜色，拖动过程不经过 Mono 往返。
pub(crate) struct ColorChannel {
    pub channel: Channel,
    pub color: Arc<Mutex<Rgba>>,
    pub drag_start: f32,
}

fn label(text: &str, scale: f32) -> Label {
    let mut label = Label::new(text);
    label.set_wrap_mode(WrapMode::Truncate);
    label.set_font_size(14.0 * scale);
    label
}

fn centered_label(text: &str, font_size: f32, color: crate::Color) -> Label {
    use crate::{HorizontalAlignment, TextAlignment, TextStyle, VerticalAlignment};
    let mut label = Label::new(text);
    label.set_wrap_mode(WrapMode::Truncate);
    label.set_text_style(
        TextStyle::new()
            .with_size(font_size)
            .with_color(color)
            .with_alignment(TextAlignment {
                horizontal: HorizontalAlignment::Center,
                vertical: VerticalAlignment::Center,
            }),
    );
    label
}

impl WidgetTree {
    /// 子节点依次为名称和各分量，重排时不重建节点或改变 ID。
    pub fn add_inspector_row(
        &mut self,
        parent: WidgetId,
        name: &str,
        field: Field,
    ) -> Option<WidgetId> {
        self.get_widget(parent)?;
        let scale = crate::signals::ui_get_content_scale();
        let mut stack = HStack::new();
        stack.inspector = Some(InspectorRow::Property(field));
        let id = stack.id();
        self.add_widget(Box::new(stack), parent);
        self.add_widget(Box::new(label(name, scale)), id);
        for axis in 0..field.components() {
            let editor: Box<dyn Widget> = match field.control() {
                Control::Label => {
                    let mut value = label("", scale);
                    value.set_text_color(crate::theme::colors().text_secondary);
                    Box::new(value)
                }
                Control::Input => {
                    let mut input =
                        InputField::new().with_placeholder(field.editor.placeholder(axis));
                    input.inspector_editor = Some(field.editor);
                    input.set_content_scale(scale);
                    Box::new(input)
                }
                Control::Checkbox => {
                    let mut checkbox = Checkbox::new("");
                    checkbox.set_content_scale(scale);
                    Box::new(checkbox)
                }
                Control::Slider => {
                    let mut slider = Slider::new(0.0, 1.0, 0.0);
                    slider.set_content_scale(scale);
                    Box::new(slider)
                }
            };
            self.add_widget(editor, id);
        }
        Some(id)
    }

    pub fn add_inspector_group(
        &mut self,
        parent: WidgetId,
        name: &str,
        kind: u32,
    ) -> Option<WidgetId> {
        self.get_widget(parent)?;
        let mut row = HStack::new();
        let axes = kind == 10;
        row.inspector = Some(if kind == 12 {
            InspectorRow::Empty
        } else if kind == 11 {
            InspectorRow::Actions
        } else {
            InspectorRow::Heading { axes }
        });
        let id = row.id();
        self.add_widget(Box::new(row), parent);
        if kind == 12 {
            let scale = crate::signals::ui_get_content_scale();
            let t = crate::theme::colors();
            for (text, size, color) in [
                (name, 17., t.text_primary),
                ("", 14., t.text_secondary),
                ("", 13., t.text_muted),
            ] {
                let line = centered_label(text, size * scale, color);
                self.add_widget(Box::new(line), id);
            }
        } else if kind != 11 {
            let scale = crate::signals::ui_get_content_scale();
            let mut heading = label(name, scale);
            heading.set_font_size(15. * scale);
            self.add_widget(Box::new(heading), id);
            if axes {
                for (axis, color) in ["X", "Y", "Z"]
                    .into_iter()
                    .zip(Section::axis_colors(crate::luma::theme()))
                {
                    let name = centered_label(axis, 14. * scale, crate::luma::color(color));
                    self.add_widget(Box::new(name), id);
                }
            }
        }
        Some(id)
    }

    /// 名称之后按顺序放置通道输入框、滑块和通道名。保留浮点精度，
    /// RGB 模式下允许输入 HDR 值，只有渐变和预览限制在显示范围内。
    pub fn add_color_picker(
        &mut self,
        parent: WidgetId,
        name: &str,
        alpha: bool,
    ) -> Option<WidgetId> {
        self.get_widget(parent)?;
        let scale = crate::signals::ui_get_content_scale();
        let color = Arc::new(Mutex::new(Rgba::new(0., 0., 0., 1.)));
        let mut row = HStack::new();
        row.inspector = Some(InspectorRow::Picker {
            color: color.clone(),
            alpha,
        });
        let id = row.id();
        self.add_widget(Box::new(row), parent);
        self.add_widget(Box::new(label(name, scale)), id);
        let channels = &Channel::ALL[..if alpha { 4 } else { 3 }];
        for &channel in channels {
            let mut input = InputField::new().with_placeholder(channel.label());
            input.color_hdr = Some(!alpha);
            input.set_content_scale(scale);
            input.set_text(if channel == Channel::Alpha { "1" } else { "0" });
            self.add_widget(Box::new(input), id);
        }
        for &channel in channels {
            let mut slider = Slider::new(0., 1., if channel == Channel::Alpha { 1. } else { 0. });
            slider.color_channel = Some(ColorChannel {
                channel,
                color: color.clone(),
                drag_start: 0.,
            });
            slider.set_content_scale(scale);
            self.add_widget(Box::new(slider), id);
        }
        for &channel in channels {
            self.add_widget(Box::new(label(channel.label(), scale)), id);
        }
        Some(id)
    }

    // VStack 的自然宽度取决于子节点，不能反过来作为属性行的测量约束。
    fn inspector_width(&self, mut id: WidgetId) -> f32 {
        let mut padding = 0.0;
        while let Some(parent) = self.get_parent(id) {
            let Some(widget) = self.get_widget(parent) else {
                break;
            };
            if let Some(stack) = widget.as_any().downcast_ref::<VStack>() {
                padding += stack.padding.left + stack.padding.right;
            } else {
                let width = widget
                    .as_any()
                    .downcast_ref::<ScrollView>()
                    .map_or(widget.layout().width, ScrollView::viewport_width);
                if width > 0.0 {
                    return (width - padding).max(0.0);
                }
            }
            id = parent;
        }
        0.0
    }

    pub(crate) fn layout_inspector_row(&mut self, id: WidgetId, row: InspectorRow) -> (f32, f32) {
        let scale = crate::signals::ui_get_content_scale().max(f32::EPSILON);
        let width = self.inspector_width(id);
        let (left, content) = column(width / scale);
        let count = self.get_children(id).len();
        let peers = matches!(row, InspectorRow::Actions)
            && self.get_children(id).iter().all(|&child| {
                self.get_widget(child)
                    .is_some_and(|w| w.as_any().is::<crate::Button>())
            });
        let mut place = |i: usize, slot: luma_ui::Rect| {
            let Some(&child) = self.get_children(id).get(i) else {
                return;
            };
            if let Some(widget) = self.get_widget_mut(child) {
                widget.set_layout(Layout::new(
                    (left + slot.x) * scale,
                    slot.y * scale,
                    slot.w * scale,
                    slot.h * scale,
                ));
            }
        };
        let height = match row {
            InspectorRow::Property(field) => {
                let layout = field.layout(content);
                place(0, layout.label);
                for (i, &rect) in layout.editors[..field.components()].iter().enumerate() {
                    place(i + 1, rect);
                }
                layout.height
            }
            InspectorRow::Heading { axes } => {
                let section = Section::new(content, axes);
                place(0, section.title);
                if axes {
                    let slots = section.axes.unwrap_or_default();
                    for (i, slot) in slots.into_iter().enumerate() {
                        place(i + 1, slot);
                    }
                }
                section.bounds.h
            }
            InspectorRow::Empty => {
                let bounds = luma_ui::Rect::new(0., 0., content, EmptySelection::HEIGHT);
                for (i, slot) in EmptySelection::new(bounds).text.into_iter().enumerate() {
                    place(i, slot);
                }
                bounds.h
            }
            InspectorRow::Actions => {
                let row = if peers {
                    ActionRow::balanced(content, count)
                } else {
                    ActionRow::new(content, count)
                };
                for (i, slot) in row.slots.into_iter().enumerate() {
                    place(i, slot);
                }
                row.height
            }
            InspectorRow::Picker { alpha, .. } => {
                let n = if alpha { 4 } else { 3 };
                let height = PickerLayout::height(alpha);
                let layout = PickerLayout::new(luma_ui::Rect::new(0., 0., content, height));
                place(0, layout.title);
                for i in 0..n {
                    place(i + 1, layout.inputs[i]);
                    place(i + n + 1, layout.sliders[i]);
                    place(i + 2 * n + 1, layout.labels[i]);
                }
                height
            }
        } * scale;
        if let Some(row) = self.get_widget_mut(id) {
            let previous = *row.layout();
            row.set_layout(Layout::new(previous.x, previous.y, width, height));
        }
        (width, height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{font_atlas::FontAtlas, widgets::Panel};
    use luma_ui::inspector::Editor;

    #[test]
    fn retains_controls_when_panel_switches_to_compact_layout() {
        let mut tree = WidgetTree::new();
        let mut panel = Panel::new();
        panel.set_layout(Layout::new(0.0, 0.0, 380.0, 400.0));
        let root = panel.id();
        tree.set_root(Box::new(panel));
        let stack = VStack::new();
        let parent = stack.id();
        tree.add_widget(Box::new(stack), root);
        let field = Field {
            editor: Editor::Vector3,
            read_only: false,
        };
        let row = tree.add_inspector_row(parent, "位置", field).unwrap();
        let ids = tree.get_children(row).to_vec();
        assert_eq!(ids.len(), 4);
        let atlas = FontAtlas::new();
        tree.perform_layout(&atlas);
        let first = *tree.get_widget(ids[1]).unwrap().layout();
        assert_eq!(first.y, 0.0);
        assert!(first.x > 0.0);
        tree.get_widget_mut(root)
            .unwrap()
            .set_layout(Layout::new(0.0, 0.0, 220.0, 400.0));
        tree.perform_layout(&atlas);
        assert_eq!(tree.get_children(row), ids);
        let last = tree.get_widget(ids[3]).unwrap().layout();
        assert!(last.y > 0.0);
        assert!((last.x + last.width - 208.0).abs() < 0.001);
    }

    #[test]
    fn incomplete_numeric_keystrokes_are_drafts_not_binding_changes() {
        use crate::event::{Event, EventData, EventType, KeyData};
        use std::sync::{Arc, Mutex};

        let mut tree = WidgetTree::new();
        tree.set_root(Box::new(Panel::new()));
        let field = Field {
            editor: Editor::Float,
            read_only: false,
        };
        let row = tree
            .add_inspector_row(tree.root.unwrap(), "Mass", field)
            .unwrap();
        let id = tree.get_children(row)[1];
        let input = tree
            .get_widget_mut(id)
            .unwrap()
            .as_any_mut()
            .downcast_mut::<InputField>()
            .unwrap();
        let changes = Arc::new(Mutex::new(Vec::new()));
        let log = changes.clone();
        input.set_on_change(Box::new(move |text| {
            log.lock().unwrap().push(text.to_owned())
        }));
        input.set_text("1.0");
        input.focus();
        input.select_all();
        let key = |c: char| {
            Event::new(EventType::KeyDown, 0)
                .with_data(EventData::Key(KeyData::new(0, 0).with_unicode(c as u32)))
        };
        input.on_event(&key('-'));
        assert_eq!(input.text(), "-");
        assert!(changes.lock().unwrap().is_empty());
        input.on_event(&key('2'));
        input.blur();
        assert_eq!(changes.lock().unwrap().as_slice(), ["-2"]);
    }

    #[test]
    fn headings_and_actions_align_with_fields_after_resizing() {
        use crate::widgets::Button;
        let mut tree = WidgetTree::new();
        let panel = Panel::new();
        let parent = panel.id();
        tree.set_root(Box::new(panel));
        let stack = VStack::new();
        let page = stack.id();
        tree.add_widget(Box::new(stack), parent);
        let heading = tree.add_inspector_group(page, "Transform", 10).unwrap();
        let vector = tree
            .add_inspector_row(
                page,
                "Position",
                Field {
                    editor: Editor::Vector3,
                    read_only: false,
                },
            )
            .unwrap();
        let buttons = tree.add_inspector_group(page, "", 11).unwrap();
        tree.add_widget(Box::new(Label::new("Degrees")), buttons);
        tree.add_widget(Box::new(Button::new("Reset")), buttons);
        let atlas = FontAtlas::new();
        for width in [350., 210., 1280.] {
            tree.get_widget_mut(parent)
                .unwrap()
                .set_layout(Layout::new(0., 0., width, 480.));
            tree.perform_layout(&atlas);
            let slot =
                |row, i: usize| *tree.get_widget(tree.get_children(row)[i]).unwrap().layout();
            for i in 1..=3 {
                let editor = slot(vector, i);
                let title = slot(heading, i);
                assert_eq!(title.x, editor.x);
                assert_eq!(title.width, editor.width);
            }
            let primary = slot(buttons, 0);
            let secondary = slot(buttons, 1);
            assert_eq!(primary.x, slot(vector, 0).x);
            assert!(
                primary.x + primary.width <= secondary.x
                    || primary.y + primary.height <= secondary.y
            );
            assert!(secondary.x + secondary.width < width);
        }
    }

    #[test]
    fn picker_drag_previews_then_commits_once_and_cancel_restores() {
        use crate::event::{Event, EventData, EventType, TouchData};

        let mut tree = WidgetTree::new();
        let mut panel = Panel::new();
        panel.set_layout(Layout::new(0., 0., 320., 420.));
        let parent = panel.id();
        tree.set_root(Box::new(panel));
        let row = tree.add_color_picker(parent, "Albedo", true).unwrap();
        let hdr = tree.add_color_picker(parent, "Emissive", false).unwrap();
        tree.perform_layout(&FontAtlas::new());
        assert_eq!(tree.get_children(row).len(), 13);
        assert_eq!(tree.get_children(hdr).len(), 10);
        let ids = tree.get_children(row);
        let a = *tree.get_widget(ids[4]).unwrap().layout();
        let slider_id = ids[8];
        let slider = tree
            .get_widget_mut(slider_id)
            .unwrap()
            .as_any_mut()
            .downcast_mut::<Slider>()
            .unwrap();
        assert_eq!(a.y, slider.layout().y);
        assert!(slider.layout().x + slider.layout().width < a.x);
        let values = Arc::new(Mutex::new(Vec::new()));
        let changes = values.clone();
        slider.set_on_change(Box::new(move |v| changes.lock().push(v)));
        let event =
            |kind, x| Event::new(kind, 0).with_data(EventData::Touch(TouchData::new(x, 10., 0)));
        let color = slider.color_channel.as_ref().unwrap().color.clone();
        slider.set_value(0.75);
        assert!(values.lock().is_empty());
        slider.on_event(&event(EventType::TouchBegin, 50.));
        slider.on_event(&event(EventType::TouchMove, 0.));
        assert_eq!(color.lock().channels()[3], 0.);
        assert!(values.lock().is_empty());
        slider.on_event(&event(EventType::TouchEnd, 0.));
        assert_eq!(values.lock().as_slice(), [0.]);
        slider.on_event(&event(EventType::TouchBegin, 400.));
        slider.on_event(&event(EventType::TouchCancel, 400.));
        assert_eq!(color.lock().channels()[3], 0.);
        assert_eq!(values.lock().as_slice(), [0.]);
        let mut canvas = crate::Canvas::new();
        tree.get_widget_mut(row).unwrap().draw(&mut canvas);
        assert!(canvas.get_commands().len() >= 24);
    }
}

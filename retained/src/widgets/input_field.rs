use crate::canvas::*;
use crate::event::EditKey as KeyCode;
use crate::event::*;
use crate::font_atlas::FontAtlas;
use crate::layout::*;
use crate::luma::{self, controls, ScaledCanvas};
use crate::style::*;
use crate::types::Point;
use crate::types::*;
use crate::widget::*;
use luma_ui::typography::{Selection, TextLayout};
use std::sync::Arc;

type ChangeHandler = Box<dyn FnMut(&str) + Send + Sync>;

pub struct InputField {
    id: WidgetId,
    parent_id: WidgetId,
    children: Vec<WidgetId>,
    layout: Layout,
    style: Style,
    state: WidgetState,
    text: String,
    placeholder: String,
    /// all_text = text + placeholder，确保所有可能显示的字符都被预光栅化
    all_text: String,
    selection: Selection,
    text_layout: Option<Arc<TextLayout>>,
    scroll_x: f32,
    is_focused: bool,
    on_change: Option<ChangeHandler>,
    content_scale: f32,
    pub(crate) inspector_editor: Option<luma_ui::inspector::Editor>,
    pub(crate) color_hdr: Option<bool>,
    flags: crate::widget::WidgetFlags,
}

impl InputField {
    pub fn new() -> Self {
        Self {
            id: WidgetId::new(),
            parent_id: WidgetId::invalid(),
            children: Vec::new(),
            layout: Layout::new(0.0, 0.0, 200.0, 30.0),
            style: Style::new()
                .with_background(crate::theme::colors().input_bg)
                .with_border(crate::theme::colors().input_border, 1.0, 4.0),
            state: WidgetState::Normal,
            text: String::new(),
            placeholder: String::new(),
            all_text: String::new(),
            selection: Selection::default(),
            text_layout: None,
            scroll_x: 0.,
            is_focused: false,
            on_change: None,
            content_scale: 1.0,
            inspector_editor: None,
            color_hdr: None,
            flags: crate::widget::WidgetFlags::default(),
        }
    }

    fn rebuild_all_text(&mut self) {
        self.text_layout = None;
        self.all_text = format!("{}{}", self.text, self.placeholder);
    }

    pub fn clear_selection(&mut self) {
        self.selection.move_to(self.selection.caret(), false);
        self.flags.dirty_render = true;
    }

    pub fn select_all(&mut self) {
        self.selection.select_all(&self.text);
        self.flags.dirty_render = true;
    }

    pub fn has_selection(&self) -> bool {
        !self.selection.is_empty()
    }

    pub fn get_selected_text(&self) -> Option<&str> {
        self.has_selection()
            .then(|| self.selection.selected(&self.text))
    }

    pub fn with_placeholder(mut self, placeholder: &str) -> Self {
        self.placeholder = placeholder.to_string();
        self.rebuild_all_text();
        self
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_string();
        self.selection.to_end(&self.text, false);
        self.scroll_x = 0.;
        self.rebuild_all_text();
        self.flags.dirty_render = true;
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_placeholder(&mut self, placeholder: &str) {
        self.placeholder = placeholder.to_string();
        self.rebuild_all_text();
        self.flags.dirty_render = true;
    }

    pub fn set_on_change(&mut self, callback: Box<dyn FnMut(&str) + Send + Sync>) {
        self.on_change = Some(callback);
    }

    pub fn set_content_scale(&mut self, scale: f32) {
        self.content_scale = scale;
        self.text_layout = None;
    }

    pub fn focus(&mut self) {
        self.is_focused = true;
        crate::signals::ui_set_focused_input_field(self.id.id);
        self.flags.dirty_render = true;
    }

    pub fn blur(&mut self) {
        self.is_focused = false;
        crate::signals::ui_clear_focused_input_field();
        self.flags.dirty_render = true;
    }

    pub fn blur_internal(&mut self) {
        self.is_focused = false;
        self.flags.dirty_render = true;
    }

    pub fn is_focused(&self) -> bool {
        self.is_focused
    }

    fn changed(&mut self) {
        self.rebuild_all_text();
        self.trigger_on_change();
        self.flags.dirty_render = true;
    }

    fn padding(&self) -> f32 {
        (8. * self.content_scale).min(self.layout.width * 0.25)
    }

    fn refresh_layout(&mut self, atlas: &FontAtlas) {
        self.text_layout =
            Some(atlas.layout_text(0, &self.text, 14. * self.content_scale, Default::default()));
    }

    fn click(&mut self, x: f32, extend: bool) {
        if self.text_layout.is_none() {
            if let Some(atlas) = crate::get_font_atlas().try_lock() {
                self.refresh_layout(&atlas);
            }
        }
        if let Some(layout) = &self.text_layout {
            let index =
                layout.hit_test(x - self.padding() + self.scroll_x, layout.line_height * 0.5);
            self.selection.move_to(index, extend);
            self.flags.dirty_render = true;
        }
    }

    fn accepts_draft(&self) -> bool {
        self.inspector_editor
            .is_none_or(|editor| editor.accepts(&self.text))
            && self
                .color_hdr
                .is_none_or(|hdr| luma_ui::color_picker::parse_channel(&self.text, hdr).is_some())
    }

    fn trigger_on_change(&mut self) {
        // “-” 等中间输入保留在控件中，不生成属性写入或撤销记录。
        if !self.accepts_draft() {
            return;
        }
        crate::signals::queue_callback(crate::signals::PendingCallback::InputFieldChange {
            widget_id: self.id.id,
            text: self.text.clone(),
        });
        if let Some(callback) = &mut self.on_change {
            callback(&self.text);
        }
    }
}

impl Default for InputField {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for InputField {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn parent(&self) -> Option<WidgetId> {
        if self.parent_id.is_valid() {
            Some(self.parent_id)
        } else {
            None
        }
    }

    fn set_parent(&mut self, parent: WidgetId) {
        self.parent_id = parent;
    }

    fn children(&self) -> &[WidgetId] {
        &self.children
    }

    fn add_child(&mut self, child: WidgetId) {
        if !self.children.contains(&child) {
            self.children.push(child);
        }
    }

    fn remove_child(&mut self, child: WidgetId) {
        self.children.retain(|c| *c != child);
    }

    fn layout(&self) -> &Layout {
        &self.layout
    }

    fn set_layout(&mut self, layout: Layout) {
        self.layout = layout;
    }
    fn style(&self) -> &Style {
        &self.style
    }

    fn set_style(&mut self, style: Style) {
        self.style = style;
    }

    fn state(&self) -> WidgetState {
        self.state
    }

    fn set_state(&mut self, state: WidgetState) {
        self.state = state;
    }

    fn measure(&self, _font_atlas: &FontAtlas) -> (f32, f32) {
        (self.layout.width, self.layout.height)
    }

    fn widget_type(&self) -> &'static str {
        "InputField"
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn flags(&self) -> WidgetFlags {
        self.flags
    }

    fn set_flags(&mut self, flags: WidgetFlags) {
        self.flags = flags;
    }

    fn get_text(&self) -> Option<&str> {
        Some(&self.all_text)
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        let global_focused = crate::signals::ui_get_focused_input_field();
        self.is_focused = global_focused == self.id.id;

        let t = crate::theme::colors();
        let mut palette = luma::theme();
        palette.surface = luma::rgb(self.style.background_color);
        palette.border = luma::rgb(self.style.border_color);
        palette.accent = luma::rgb(t.input_focus);
        if !self.accepts_draft() {
            palette.border = luma::rgb(t.danger);
            palette.accent = palette.border;
        }
        controls::input_frame(
            &mut ScaledCanvas::new(canvas, self.content_scale),
            luma::bounds(&self.layout, self.content_scale),
            palette,
            self.state == WidgetState::Hovered,
            self.is_focused,
        );

        let font_size = 14.0 * self.content_scale;
        if let Some(atlas) = canvas.get_font_atlas() {
            self.refresh_layout(atlas);
        }
        let padding = self.padding();
        let available = (self.layout.width - 2. * padding).max(0.);
        let caret = self
            .text_layout
            .as_ref()
            .map_or(0., |l| l.cursor(self.selection.caret()).0);
        // 点击时复用上一帧的滚动位置，移动光标时只滚动超出可视范围的部分。
        self.scroll_x = if self.is_focused {
            let total = self.text_layout.as_ref().map_or(0., |l| l.width);
            self.scroll_x
                .min(caret)
                .max(caret - available)
                .min((total - available).max(0.))
        } else {
            0.
        };
        let left = padding - self.scroll_x;
        let inset = ((self.layout.height - font_size * 1.2) * 0.5).max(0.);
        canvas.set_clip_rect(Rect::new(0., 0., self.layout.width, self.layout.height));
        if self.has_selection() {
            if let Some(layout) = &self.text_layout {
                let range = self.selection.range();
                let start = layout.cursor(range.start).0;
                let end = layout.cursor(range.end).0;
                let selection_rect = Rect::new(
                    left + start,
                    inset,
                    end - start,
                    self.layout.height - 2. * inset,
                );
                canvas.draw_rect(
                    selection_rect,
                    &Style::new().with_background(t.selection_bg),
                );
            }
        }

        let display_text = if self.text.is_empty() {
            &self.placeholder
        } else {
            &self.text
        };

        let text_color = if self.text.is_empty() {
            crate::theme::colors().text_muted
        } else {
            crate::theme::colors().text_primary
        };

        let text_style = TextStyle::new()
            .with_size(font_size)
            .with_color(text_color)
            .with_alignment(TextAlignment {
                horizontal: HorizontalAlignment::Left,
                vertical: VerticalAlignment::Center,
            });

        let text_rect = Rect::new(left, 0.0, available + self.scroll_x, self.layout.height);
        canvas.draw_text(text_rect, display_text, &text_style);

        if self.is_focused {
            canvas.draw_line(
                Point::new(left + caret, inset),
                Point::new(left + caret, self.layout.height - inset),
                t.text_primary,
                1.0,
            );
        }
        canvas.clear_clip();
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        match event.event_type {
            EventType::TouchBegin => {
                if self.state != WidgetState::Disabled {
                    self.set_state(WidgetState::Pressed);
                    self.focus();
                    if let EventData::Touch(touch) = &event.data {
                        self.click(touch.x, touch.modifiers & 1 != 0);
                    } else {
                        self.clear_selection();
                    }
                    return EventResult::Handled;
                }
            }

            EventType::TouchMove if self.state == WidgetState::Pressed => {
                if let EventData::Touch(touch) = &event.data {
                    self.click(touch.x, true);
                    return EventResult::Handled;
                }
            }

            EventType::TouchEnd | EventType::TouchCancel => {
                if self.state == WidgetState::Pressed {
                    self.set_state(WidgetState::Normal);
                    return EventResult::Stopped;
                }
            }

            EventType::MouseEnter => {
                if self.state != WidgetState::Disabled {
                    self.set_state(WidgetState::Hovered);
                    return EventResult::Handled;
                }
            }

            EventType::MouseLeave => {
                if self.state == WidgetState::Hovered {
                    self.set_state(WidgetState::Normal);
                    return EventResult::Handled;
                }
            }

            EventType::KeyDown => {
                let focused_id = crate::signals::ui_get_focused_input_field();
                if focused_id != self.id.id {
                    return EventResult::Ignored;
                }

                if let EventData::Key(key) = &event.data {
                    let code = key.keycode;
                    let shift = key.modifiers & 1 != 0;
                    if key.modifiers & 2 != 0 && code == KeyCode::A as u32 {
                        self.select_all();
                    } else if code == KeyCode::Backspace as u32 || code == KeyCode::Delete as u32 {
                        if self
                            .selection
                            .delete(&mut self.text, code == KeyCode::Delete as u32)
                        {
                            self.changed();
                        }
                    } else if code == KeyCode::Enter as u32 {
                        self.blur();
                    } else if code == KeyCode::Left as u32 || code == KeyCode::Right as u32 {
                        self.selection
                            .step(&self.text, code == KeyCode::Right as u32, shift);
                    } else if code == KeyCode::Home as u32 {
                        self.selection.move_to(0, shift);
                    } else if code == KeyCode::End as u32 {
                        self.selection.to_end(&self.text, shift);
                    } else if let Some(c) =
                        char::from_u32(key.unicode_char).filter(|c| !c.is_control())
                    {
                        self.selection
                            .replace(&mut self.text, c.encode_utf8(&mut [0; 4]));
                        self.changed();
                    } else {
                        return EventResult::Ignored;
                    }
                    self.flags.dirty_render = true;
                    return EventResult::Handled;
                }
            }
            _ => {}
        }
        EventResult::Ignored
    }
}

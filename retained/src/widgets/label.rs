use crate::canvas::*;
use crate::event::*;
use crate::layout::*;
use crate::style::*;
use crate::types::*;
use crate::widget::*;

/// Label换行模式
/// None=0: 单行，原有行为
/// Wrap=1: 按 Luma 字素布局自动换行
/// Truncate=2: 截断+省略号
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WrapMode {
    #[default]
    None = 0,
    Wrap = 1,
    Truncate = 2,
}

impl From<u32> for WrapMode {
    fn from(value: u32) -> Self {
        match value {
            1 => WrapMode::Wrap,
            2 => WrapMode::Truncate,
            _ => WrapMode::None,
        }
    }
}

pub struct Label {
    id: WidgetId,
    parent_id: WidgetId,
    children: Vec<WidgetId>,
    layout: Layout,
    style: Style,
    state: WidgetState,
    flags: crate::widget::WidgetFlags,
    text: String,
    text_style: TextStyle,
    /// 换行模式: None(单行), Wrap(自动换行), Truncate(截断)
    wrap_mode: WrapMode,
}

impl Label {
    pub fn new(text: &str) -> Self {
        Self {
            id: WidgetId::new(),
            parent_id: WidgetId::invalid(),
            children: Vec::new(),
            layout: Layout::new(0.0, 0.0, 200.0, 30.0),
            style: Style::new(),
            state: WidgetState::Normal,
            flags: crate::widget::WidgetFlags::default(),
            text: text.to_string(),
            text_style: TextStyle::new()
                .with_size(15.0)
                .with_color(crate::theme::colors().text_primary),
            wrap_mode: WrapMode::None,
        }
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_string();
        self.flags.dirty_render = true;
    }

    pub fn set_text_style(&mut self, style: TextStyle) {
        self.text_style = style;
        self.flags.dirty_render = true;
    }

    pub fn set_font_size(&mut self, size: f32) {
        self.text_style.font_size = size;
        self.flags.dirty_render = true;
    }

    /// 设置换行模式
    pub fn set_wrap_mode(&mut self, mode: WrapMode) {
        self.wrap_mode = mode;
        self.flags.dirty_render = true;
        self.flags.dirty_layout = true;
    }

    /// 获取换行模式
    pub fn get_wrap_mode(&self) -> WrapMode {
        self.wrap_mode
    }

    /// 获取字体大小(用于外部measure_text计算)
    pub fn get_font_size(&self) -> f32 {
        self.text_style.font_size
    }

    fn wrapped_layout(
        &self,
        atlas: &crate::FontAtlas,
    ) -> std::sync::Arc<luma_ui::typography::TextLayout> {
        atlas.layout_text(
            0,
            &self.text,
            self.text_style.font_size,
            luma_ui::typography::LayoutOptions {
                wrap_width: (self.layout.width > 0.).then_some(self.layout.width),
                ..Default::default()
            },
        )
    }

    pub fn get_text(&self) -> &str {
        &self.text
    }
}

impl Widget for Label {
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
        self.children.push(child);
    }
    fn remove_child(&mut self, child: WidgetId) {
        self.children.retain(|c| *c != child);
    }

    fn layout(&self) -> &Layout {
        &self.layout
    }
    fn set_layout(&mut self, layout: Layout) {
        self.layout = layout;
        self.flags.dirty_layout = true;
        self.flags.dirty_render = true;
    }

    fn style(&self) -> &Style {
        &self.style
    }
    fn set_style(&mut self, style: Style) {
        self.style = style;
        self.flags.dirty_style = true;
        self.flags.dirty_render = true;
    }

    fn state(&self) -> WidgetState {
        self.state
    }
    fn set_state(&mut self, state: WidgetState) {
        self.state = state;
        self.flags.dirty_render = true;
    }

    fn widget_type(&self) -> &'static str {
        "Label"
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
        Some(&self.text)
    }

    fn set_text_color(&mut self, color: Color) {
        self.text_style.font_color = color;
        self.flags.dirty_render = true;
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        let width = self.layout.width;
        let height = self.layout.height;

        if self.style.background_color.a > 0.0 {
            canvas.draw_rect(Rect::new(0.0, 0.0, width, height), &self.style);
        }

        let text_style = self.text_style.with_alignment(TextAlignment {
            horizontal: self.text_style.alignment.horizontal,
            vertical: VerticalAlignment::Center,
        });
        let bounds = Rect::new(0.0, 0.0, width, height);
        match self.wrap_mode {
            WrapMode::None => canvas.draw_text(bounds, &self.text, &text_style),
            WrapMode::Truncate => {
                canvas.set_clip_rect(bounds);
                canvas.draw_caption(bounds, &self.text, &text_style);
                canvas.clear_clip();
            }
            WrapMode::Wrap => {
                let Some(atlas) = canvas.get_font_atlas() else {
                    return canvas.draw_text(bounds, &self.text, &text_style);
                };
                let layout = self.wrapped_layout(atlas);
                if layout.lines.len() <= 1 {
                    return canvas.draw_text(bounds, &self.text, &text_style);
                }
                // DrawCommand 以换行符表示多行文字，复用测量时的分行位置。
                let mut wrapped = String::with_capacity(self.text.len() + layout.lines.len());
                for (i, line) in layout.lines.iter().enumerate() {
                    if i > 0 {
                        wrapped.push('\n');
                    }
                    let start = layout.byte_at(line.start_grapheme);
                    let end = layout.byte_at(line.end_grapheme);
                    wrapped.push_str(&self.text[start..end]);
                }
                canvas.set_clip_rect(bounds);
                canvas.draw_text(bounds, &wrapped, &text_style);
                canvas.clear_clip();
            }
        }
    }

    fn measure(&self, font_atlas: &crate::font_atlas::FontAtlas) -> (f32, f32) {
        let (text_width, text_height) = if self.wrap_mode == WrapMode::Wrap {
            let layout = self.wrapped_layout(font_atlas);
            (layout.width, layout.height)
        } else {
            font_atlas.measure_text(0, &self.text, self.text_style.font_size)
        };
        let width = if self.wrap_mode != WrapMode::None && self.layout.width > 0. {
            self.layout.width
        } else {
            self.layout.width.max(text_width)
        };
        let height = if self.layout.height > 0.0 {
            self.layout.height.max(text_height)
        } else {
            text_height
        };

        (width, height)
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        match event.event_type {
            EventType::TouchBegin => {
                self.set_state(WidgetState::Pressed);
                return EventResult::Handled;
            }
            EventType::TouchEnd => {
                if self.state == WidgetState::Pressed {
                    self.set_state(WidgetState::Normal);
                    return EventResult::Handled;
                }
            }
            EventType::MouseEnter => {
                self.set_state(WidgetState::Hovered);
                return EventResult::Handled;
            }
            EventType::MouseLeave => {
                if self.state != WidgetState::Pressed {
                    self.set_state(WidgetState::Normal);
                }
                return EventResult::Handled;
            }
            _ => {}
        }
        EventResult::Ignored
    }
}

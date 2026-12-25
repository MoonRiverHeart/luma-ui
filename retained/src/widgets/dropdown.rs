use crate::canvas::*;
use crate::event::*;
use crate::layout::*;
use crate::style::*;
use crate::types::*;
use crate::widget::*;

pub struct Dropdown {
    id: WidgetId,
    parent_id: WidgetId,
    children: Vec<WidgetId>,
    layout: Layout,
    style: Style,
    state: WidgetState,
    options: Vec<String>,
    selected_index: usize,
    is_open: bool,
    hovered_index: Option<usize>,
    on_select: Option<Box<dyn FnMut(usize) + Send + Sync>>,
    content_scale: f32,
    flags: WidgetFlags,
    all_text: String,
}

impl Dropdown {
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
            options: Vec::new(),
            selected_index: 0,
            is_open: false,
            hovered_index: None,
            on_select: None,
            content_scale: 1.0,
            flags: WidgetFlags::default(),
            all_text: String::new(),
        }
    }

    pub fn set_options(&mut self, options: Vec<String>) {
        self.options = options;
        if self.selected_index >= self.options.len() && !self.options.is_empty() {
            self.selected_index = 0;
        }
        self.rebuild_all_text();
    }

    pub fn set_selected(&mut self, index: usize) {
        if index < self.options.len() {
            self.selected_index = index;
            self.rebuild_all_text();
        }
    }

    pub fn selected_index(&self) -> usize {
        self.selected_index
    }

    pub fn selected_value(&self) -> Option<&str> {
        self.options.get(self.selected_index).map(|s| s.as_str())
    }

    pub fn set_on_select(&mut self, callback: Box<dyn FnMut(usize) + Send + Sync>) {
        self.on_select = Some(callback);
    }

    pub fn set_content_scale(&mut self, scale: f32) {
        self.content_scale = scale;
    }

    fn rebuild_all_text(&mut self) {
        self.all_text.clear();
        for option in &self.options {
            self.all_text.push_str(option);
        }
    }

    pub fn toggle(&mut self) {
        if self.options.is_empty() {
            return;
        }
        self.is_open = !self.is_open;

        if !self.is_open {
            self.hovered_index = None;
        }
        self.flags.dirty_render = true;
    }

    pub fn close(&mut self) {
        self.is_open = false;
        self.hovered_index = None;
        self.flags.dirty_render = true;
    }

    pub fn select_option(&mut self, index: usize) {
        if index < self.options.len() {
            self.selected_index = index;
            self.is_open = false;
            self.hovered_index = None;
            self.rebuild_all_text();
            self.flags.dirty_render = true;
            crate::signals::queue_callback(crate::signals::PendingCallback::DropdownSelect {
                widget_id: self.id.id,
                index,
            });
            if let Some(callback) = &mut self.on_select {
                callback(index);
            }
        }
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn options_count(&self) -> usize {
        self.options.len()
    }
}

impl Default for Dropdown {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Dropdown {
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

    fn measure(&self, atlas: &crate::font_atlas::FontAtlas) -> (f32, f32) {
        let (width, height) = (self.layout.width, self.layout.height);
        if width > 0. && height > 0. {
            return (width, height);
        }
        let s = self.content_scale;
        let (text_width, text_height) = self
            .options
            .iter()
            .map(String::as_str)
            .chain(self.options.is_empty().then_some("(empty)"))
            .map(|text| atlas.measure_text(0, text, 14. * s))
            .fold((0_f32, 0_f32), |a, b| (a.0.max(b.0), a.1.max(b.1)));
        (
            if width > 0. {
                width
            } else {
                text_width + 30. * s
            },
            if height > 0. {
                height
            } else {
                (text_height + 8. * s).max(28. * s)
            },
        )
    }

    fn widget_type(&self) -> &'static str {
        "Dropdown"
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
        let selected_text = self.selected_value().unwrap_or("(empty)");
        let s = self.content_scale;
        let t = crate::theme::colors();
        let current_style = match self.state {
            WidgetState::Hovered => {
                Style::new()
                    .with_background(t.input_bg)
                    .with_border(t.border_strong, 1.0, 4.0)
            }
            WidgetState::Pressed => {
                Style::new()
                    .with_background(t.input_bg)
                    .with_border(t.input_focus, 1.0, 4.0)
            }
            _ => self.style,
        };

        let rect = Rect::new(0.0, 0.0, self.layout.width, self.layout.height);
        canvas.draw_rect(rect, &current_style);

        let text_style = TextStyle::new()
            .with_size(14.0 * self.content_scale)
            .with_color(t.text_primary)
            .with_alignment(TextAlignment {
                horizontal: HorizontalAlignment::Left,
                vertical: VerticalAlignment::Center,
            });

        // 左右各留 8，箭头宽 10，文字与箭头间距 4，按物理像素测字。
        let padding = 8. * s;
        let text_rect = Rect::new(padding, 0., (rect.width - 30. * s).max(0.), rect.height);
        canvas.draw_caption(text_rect, selected_text, &text_style);

        let arrow_size = (10. * s).min(rect.width.max(0.));
        let arrow_x = (rect.width - arrow_size - padding).max(0.);
        let arrow_y_center = self.layout.height / 2.0;
        let arrow_half = arrow_size / 2.0;

        canvas.draw_line(
            Point::new(arrow_x, arrow_y_center - arrow_half * 0.4),
            Point::new(arrow_x + arrow_size, arrow_y_center - arrow_half * 0.4),
            t.text_muted,
            1.5 * self.content_scale,
        );
        canvas.draw_line(
            Point::new(arrow_x + arrow_size, arrow_y_center - arrow_half * 0.4),
            Point::new(arrow_x + arrow_half, arrow_y_center + arrow_half * 0.6),
            t.text_muted,
            1.5 * self.content_scale,
        );
        canvas.draw_line(
            Point::new(arrow_x + arrow_half, arrow_y_center + arrow_half * 0.6),
            Point::new(arrow_x, arrow_y_center - arrow_half * 0.4),
            t.text_muted,
            1.5 * self.content_scale,
        );

        // === Popup选项列表渲染（is_open=true时） ===
        if self.is_open && !self.options.is_empty() {
            let option_height = self.layout.height;
            let popup_y_start = self.layout.height;
            let popup_width = self.layout.width;

            for (i, option) in self.options.iter().enumerate() {
                let option_y = popup_y_start + i as f32 * option_height;

                // 使用主题的选中和悬停背景
                let bg_color = if i == self.selected_index {
                    crate::theme::colors().selection_bg
                } else if self.hovered_index == Some(i) {
                    crate::theme::colors().menu_hover
                } else {
                    crate::theme::colors().menu_bg
                };

                let option_style = Style::new().with_background(bg_color);
                canvas.draw_rect(
                    Rect::new(0.0, option_y, popup_width, option_height),
                    &option_style,
                );

                canvas.draw_caption(
                    Rect::new(
                        padding,
                        option_y,
                        (popup_width - 2. * padding).max(0.),
                        option_height,
                    ),
                    option,
                    &text_style,
                );
            }

            // Popup边框
            let popup_total_height = self.options.len() as f32 * option_height;
            canvas.draw_rect_outline(
                Rect::new(0.0, popup_y_start, popup_width, popup_total_height),
                t.border,
                1.0 * self.content_scale,
            );
        }
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        if self.state == WidgetState::Disabled {
            return EventResult::Ignored;
        }

        match event.event_type {
            EventType::TouchBegin => {
                if let EventData::Touch(touch) = &event.data {
                    if self.is_open {
                        // Popup打开状态：检查点击位置
                        let option_height = self.layout.height;
                        let popup_y_start = self.layout.height;

                        if touch.x >= 0.0 && touch.x <= self.layout.width {
                            // 检查是否点击了popup选项
                            for i in 0..self.options.len() {
                                let option_y = popup_y_start + i as f32 * option_height;
                                if touch.y >= option_y && touch.y < option_y + option_height {
                                    self.hovered_index = Some(i);
                                    self.set_state(WidgetState::Pressed);
                                    self.flags.dirty_render = true;

                                    return EventResult::Handled;
                                }
                            }

                            // 点击在Dropdown按钮区域 → 保持Pressed状态
                            if touch.y >= 0.0 && touch.y < self.layout.height {
                                self.set_state(WidgetState::Pressed);

                                return EventResult::Handled;
                            }
                        }

                        // 点击在popup外部 → 关闭popup

                        self.is_open = false;
                        self.hovered_index = None;
                        self.set_state(WidgetState::Normal);
                        self.flags.dirty_render = true;
                        return EventResult::Stopped;
                    } else {
                        // 关闭状态：hit_test已确保事件在widget范围内，无需坐标检查
                        // 参照Button模式：直接设Pressed
                        self.set_state(WidgetState::Pressed);

                        return EventResult::Handled;
                    }
                }
                // 无坐标数据 → fallback
                self.set_state(WidgetState::Pressed);

                return EventResult::Handled;
            }

            EventType::TouchEnd => {
                if self.is_open {
                    if let Some(index) = self.hovered_index {
                        // 选中hovered选项

                        self.select_option(index);
                        return EventResult::Stopped;
                    }
                    // TouchEnd无hovered_index → 关闭popup

                    self.is_open = false;
                    self.hovered_index = None;
                    self.set_state(WidgetState::Normal);
                    self.flags.dirty_render = true;
                    return EventResult::Stopped;
                } else {
                    if self.state == WidgetState::Pressed {
                        self.set_state(WidgetState::Normal);

                        self.toggle();
                        return EventResult::Stopped;
                    }
                }
                return EventResult::Ignored;
            }

            EventType::MouseEnter => {
                self.set_state(WidgetState::Hovered);
                return EventResult::Handled;
            }

            EventType::MouseLeave => {
                self.hovered_index = None;
                if self.state != WidgetState::Pressed {
                    self.set_state(WidgetState::Normal);
                }
                self.flags.dirty_render = true;
                return EventResult::Handled;
            }

            EventType::MouseMove => {
                if self.is_open {
                    // MouseMove事件数据是EventData::Mouse，坐标已由dispatch_bubbling转换为局部坐标
                    if let EventData::Mouse(mouse) = &event.data {
                        let option_height = self.layout.height;
                        let popup_y_start = self.layout.height;

                        let mut new_hovered: Option<usize> = None;
                        if mouse.x >= 0.0 && mouse.x <= self.layout.width {
                            for i in 0..self.options.len() {
                                let option_y = popup_y_start + i as f32 * option_height;
                                if mouse.y >= option_y && mouse.y < option_y + option_height {
                                    new_hovered = Some(i);
                                    break;
                                }
                            }
                        }

                        if new_hovered != self.hovered_index {
                            self.hovered_index = new_hovered;
                            self.flags.dirty_render = true;
                            return EventResult::Handled;
                        }
                    }
                }
                return EventResult::Ignored;
            }

            _ => {}
        }
        EventResult::Ignored
    }

    fn hit_test(&self, point: Point) -> bool {
        let bounds = if self.is_open && !self.options.is_empty() {
            let popup_height = self.options.len() as f32 * self.layout.height;
            Rect::new(
                self.layout.x,
                self.layout.y,
                self.layout.width,
                self.layout.height + popup_height,
            )
        } else {
            Rect::new(
                self.layout.x,
                self.layout.y,
                self.layout.width,
                self.layout.height,
            )
        };
        bounds.contains(&point)
    }
}

use crate::canvas::*;
use crate::event::*;
use crate::layout::*;
use crate::style::*;
use crate::types::*;
use crate::widget::*;

#[repr(i32)]
#[derive(Clone, Copy)]
pub enum DialogAction {
    Ok = 0,
    Cancel = 1,
    Yes = 2,
    No = 3,
    Custom = 100,
}

pub struct DialogButton {
    text: String,
    action: DialogAction,
    id: WidgetId,
    bounds: Rect,
}

impl DialogButton {
    pub fn new(text: &str, action: DialogAction) -> Self {
        Self {
            text: text.to_string(),
            action,
            id: WidgetId::new(),
            bounds: Rect::zero(),
        }
    }

    pub fn action_value(&self) -> i32 {
        self.action.action_value()
    }
}

impl DialogAction {
    pub fn action_value(&self) -> i32 {
        match self {
            DialogAction::Ok => 0,
            DialogAction::Cancel => 1,
            DialogAction::Yes => 2,
            DialogAction::No => 3,
            DialogAction::Custom => 100,
        }
    }
}

pub struct Dialog {
    id: WidgetId,
    parent_id: WidgetId,
    children: Vec<WidgetId>,
    layout: Layout,
    style: Style,
    state: WidgetState,
    flags: crate::widget::WidgetFlags,
    title: String,
    pub(crate) content_id: Option<WidgetId>,
    buttons: Vec<DialogButton>,
    is_visible: bool,
    result: Option<i32>,
    pub(crate) title_bar_height: f32,
    pub(crate) button_height: f32,
    hovered_button_index: Option<usize>,
    pressed_button_index: Option<usize>,
    pub(crate) content_scale: f32,
    all_text: String,
    // Dialog内边距（逻辑像素）— 内容与Dialog边界之间的距离
    pub(crate) content_padding: f32,
}

impl Dialog {
    pub fn new() -> Self {
        Self {
            id: WidgetId::new(),
            parent_id: WidgetId::invalid(),
            children: Vec::new(),
            layout: Layout::new(0.0, 0.0, 400.0, 300.0),
            style: Style::new()
                .with_background(crate::theme::colors().elevated)
                .with_border(crate::theme::colors().border, 1.0, 8.0),
            state: WidgetState::Normal,
            flags: crate::widget::WidgetFlags::default(),
            title: "Dialog".to_string(),
            content_id: None,
            buttons: Vec::new(),
            is_visible: false,
            result: None,
            title_bar_height: 36.0,
            button_height: 36.0,
            hovered_button_index: None,
            pressed_button_index: None,
            content_scale: 1.0,
            all_text: String::new(),
            content_padding: 16.0, // 逻辑像素内边距
        }
    }

    fn rebuild_all_text(&mut self) {
        self.all_text.clear();
        self.all_text.push_str(&self.title);
        for button in &self.buttons {
            self.all_text.push_str(&button.text);
        }
    }

    pub fn with_title(mut self, title: &str) -> Self {
        self.title = title.to_string();
        self.rebuild_all_text();
        self
    }

    pub fn with_size(mut self, width: f32, height: f32) -> Self {
        let screen_size = crate::signals::ui_get_screen_size();
        // Like draw and hit testing, widget layouts use physical pixels.
        self.layout = Layout::new(
            ((screen_size.0 - width) / 2.0).max(0.0),
            ((screen_size.1 - height) / 2.0).max(0.0),
            width,
            height,
        );
        self
    }

    pub fn set_title(&mut self, title: &str) {
        self.title = title.to_string();
        self.rebuild_all_text();
        self.flags.dirty_render = true;
    }

    pub fn set_content(&mut self, content_id: WidgetId) {
        self.content_id = Some(content_id);
        if !self.children.contains(&content_id) {
            self.children.push(content_id);
        }
    }

    pub fn add_button(&mut self, text: &str, action: DialogAction) -> WidgetId {
        let button = DialogButton::new(text, action);
        let id = button.id;
        self.buttons.push(button);
        self.rebuild_all_text();
        id
    }

    pub fn show(&mut self) {
        self.is_visible = true;
        self.result = None;
        self.arrange_buttons(None);
        self.flags.dirty_render = true;
    }

    pub fn hide(&mut self) {
        self.is_visible = false;
        self.flags.dirty_render = true;
    }

    pub fn is_visible(&self) -> bool {
        self.is_visible
    }

    pub fn result(&self) -> Option<i32> {
        self.result
    }

    pub fn set_content_scale(&mut self, scale: f32) {
        self.content_scale = scale;
    }

    fn get_content_rect(&self) -> Rect {
        let scaled_title_height = self.title_bar_height * self.content_scale;
        let scaled_button_height = self.button_height * self.content_scale;
        let padding = self.content_padding * self.content_scale;
        Rect::new(
            padding,
            scaled_title_height + padding,
            self.layout.width - padding * 2.0,
            self.layout.height - scaled_title_height - scaled_button_height - padding * 2.0,
        )
    }

    // 绘制时测量一次，后续点击直接复用屏幕上显示的按钮范围。
    fn arrange_buttons(&mut self, atlas: Option<&crate::FontAtlas>) {
        if self.buttons.is_empty() {
            return;
        }
        let s = self.content_scale;
        let height = self.button_height * s;
        let y = self.layout.height - height - 10. * s;
        let count = self.buttons.len() as f32;
        let gap = (10. * s).min(self.layout.width.max(0.) / (2. * count));
        let available = (self.layout.width - gap * (count + 1.)).max(0.);
        let mut total = 0.;
        for button in &mut self.buttons {
            let width = atlas.map_or(0., |atlas| atlas.measure_text(0, &button.text, 14. * s).0);
            button.bounds.width = (width + 20. * s).max(80. * s);
            total += button.bounds.width;
        }
        // 先保证短按钮有最小宽度，再按各按钮的额外需求分配余量。
        let minimum = (80. * s).min(available / count);
        let base = minimum * count;
        let ratio = if total > available {
            ((available - base) / (total - base)).clamp(0., 1.)
        } else {
            1.
        };
        let mut x = (self.layout.width - total.min(available) - gap * (count - 1.)) * 0.5;
        for button in &mut self.buttons {
            let width = minimum + (button.bounds.width - minimum) * ratio;
            button.bounds = Rect::new(x, y, width, height);
            x += width + gap;
        }
    }

    fn hit_test_button(&self, local_x: f32, local_y: f32) -> Option<usize> {
        let point = Point::new(local_x, local_y);
        self.buttons
            .iter()
            .position(|b| b.bounds.width > 0. && b.bounds.contains(&point))
    }

    fn trigger_button_callback(&mut self, index: usize) {
        if index < self.buttons.len() {
            let action_value = self.buttons[index].action_value();
            self.result = Some(action_value);
            crate::signals::queue_callback(crate::signals::PendingCallback::DialogResult {
                dialog_id: self.id.id,
                result: action_value,
            });
        }
    }
}

impl Widget for Dialog {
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
        "Dialog"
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
        if !self.is_visible {
            return;
        }

        self.arrange_buttons(canvas.get_font_atlas());
        let width = self.layout.width;
        let height = self.layout.height;
        let scaled_title_height = self.title_bar_height * self.content_scale;
        if let Some(shadow) = self.style.shadow.as_ref() {
            canvas.draw_shadow(Rect::new(0.0, 0.0, width, height), shadow);
        }

        canvas.draw_rect(Rect::new(0.0, 0.0, width, height), &self.style);

        let t = crate::theme::colors();
        let title_style = TextStyle::new()
            .with_size(16.0 * self.content_scale)
            .with_color(t.text_primary)
            .with_alignment(TextAlignment {
                horizontal: HorizontalAlignment::Center,
                vertical: VerticalAlignment::Center,
            });
        let inset = self.content_padding * self.content_scale;
        canvas.draw_caption(
            Rect::new(inset, 0., (width - inset * 2.).max(0.), scaled_title_height),
            &self.title,
            &title_style,
        );

        let content_rect = self.get_content_rect();
        canvas.draw_line(
            Point::new(content_rect.x, scaled_title_height),
            Point::new(width - content_rect.x, scaled_title_height),
            t.border_strong,
            1.,
        );

        for (i, button) in self.buttons.iter().enumerate() {
            let rect = button.bounds;

            let primary = matches!(button.action, DialogAction::Ok)
                || (matches!(button.action, DialogAction::Yes)
                    && !self
                        .buttons
                        .iter()
                        .any(|b| matches!(b.action, DialogAction::Ok)));
            let bg_color = match (
                primary,
                self.pressed_button_index == Some(i),
                self.hovered_button_index == Some(i),
            ) {
                (true, true, _) => t.button_primary_pressed,
                (true, _, true) => t.button_primary_hover,
                (true, _, _) => t.button_primary_bg,
                (false, true, _) => t.button_secondary_pressed,
                (false, _, true) => t.button_secondary_hover,
                _ => t.button_secondary_bg,
            };

            let button_style = Style::new().with_background(bg_color).with_border(
                t.border,
                1.0,
                6.0 * self.content_scale,
            );

            canvas.draw_rect(rect, &button_style);

            let text_style = TextStyle::new()
                .with_size(14.0 * self.content_scale)
                .with_color(if primary {
                    t.text_on_accent
                } else {
                    t.text_primary
                })
                .with_alignment(TextAlignment {
                    horizontal: HorizontalAlignment::Center,
                    vertical: VerticalAlignment::Center,
                });
            let pad = (10. * self.content_scale).min(rect.width * 0.15);
            let caption = Rect::new(rect.x + pad, rect.y, rect.width - 2. * pad, rect.height);
            canvas.draw_caption(caption, &button.text, &text_style);
        }
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        if !self.is_visible {
            return EventResult::Ignored;
        }

        match event.event_type {
            EventType::TouchBegin => {
                if let EventData::Touch(touch) = &event.data {
                    let local_x = touch.x;
                    let local_y = touch.y;

                    if let Some(index) = self.hit_test_button(local_x, local_y) {
                        self.pressed_button_index = Some(index);
                        self.set_state(WidgetState::Pressed);
                        return EventResult::Handled;
                    }
                }
            }

            EventType::TouchEnd => {
                if let EventData::Touch(touch) = &event.data {
                    let local_x = touch.x;
                    let local_y = touch.y;

                    if let Some(pressed_index) = self.pressed_button_index {
                        if let Some(index) = self.hit_test_button(local_x, local_y) {
                            if index == pressed_index {
                                self.trigger_button_callback(index);
                            }
                            self.pressed_button_index = None;
                            self.set_state(WidgetState::Normal);
                            return EventResult::Stopped;
                        }
                        // hit_test failed — reset pressed state to avoid stuck button
                        self.pressed_button_index = None;
                        self.set_state(WidgetState::Normal);
                    }
                }
            }

            EventType::MouseEnter => {
                if let EventData::Touch(touch) = &event.data {
                    let local_x = touch.x;
                    let local_y = touch.y;

                    if let Some(index) = self.hit_test_button(local_x, local_y) {
                        self.hovered_button_index = Some(index);
                        self.set_state(WidgetState::Hovered);
                        return EventResult::Handled;
                    }
                }
            }

            EventType::MouseLeave => {
                self.hovered_button_index = None;
                self.set_state(WidgetState::Normal);
                return EventResult::Handled;
            }

            EventType::MouseMove => {
                if let EventData::Touch(touch) = &event.data {
                    let local_x = touch.x;
                    let local_y = touch.y;

                    self.hovered_button_index = self.hit_test_button(local_x, local_y);
                }
            }

            _ => {}
        }

        EventResult::Ignored
    }
}

impl Default for Dialog {
    fn default() -> Self {
        Self::new()
    }
}

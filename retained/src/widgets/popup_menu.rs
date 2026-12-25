use crate::canvas::*;
use crate::event::*;
use crate::font_atlas::FontAtlas;
use crate::layout::*;
use crate::style::*;
use crate::types::*;
use crate::widget::*;

#[derive(Clone, Debug)]
pub struct MenuItem {
    pub text: String,
    pub shortcut: Option<String>,
    pub action_id: usize,
    pub is_separator: bool,
    pub is_enabled: bool,
    pub has_submenu: bool,
}

impl MenuItem {
    pub fn new(text: String, shortcut: Option<String>, action_id: usize) -> Self {
        Self {
            text,
            shortcut,
            action_id,
            is_separator: false,
            is_enabled: true,
            has_submenu: false,
        }
    }

    pub fn separator() -> Self {
        Self {
            text: String::new(),
            shortcut: None,
            action_id: 0,
            is_separator: true,
            is_enabled: true,
            has_submenu: false,
        }
    }

    pub fn with_submenu(mut self) -> Self {
        self.has_submenu = true;
        self
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.is_enabled = enabled;
        self
    }
}

pub struct PopupMenu {
    id: WidgetId,
    parent_id: WidgetId,
    children: Vec<WidgetId>,
    layout: Layout,
    style: Style,
    state: WidgetState,
    flags: WidgetFlags,
    items: Vec<MenuItem>,
    item_height: f32,
    padding: f32,
    min_width: f32,
    on_item_click: Option<Box<dyn FnMut(usize) + Send + Sync>>,
    is_visible: bool,
    position_x: f32,
    position_y: f32,
    hovered_index: Option<usize>,
    content_scale: f32,
    all_text: String,
}

impl PopupMenu {
    pub fn new() -> Self {
        Self {
            id: WidgetId::new(),
            parent_id: WidgetId::invalid(),
            children: Vec::new(),
            layout: Layout::zero(),
            style: Style::new()
                .with_background(crate::theme::colors().menu_bg)
                .with_border(crate::theme::colors().border_strong, 1.0, 8.0),
            state: WidgetState::Normal,
            flags: WidgetFlags::default(),
            items: Vec::new(),
            item_height: 28.0,
            padding: 8.0,
            min_width: 200.0,
            on_item_click: None,
            is_visible: false,
            position_x: 0.0,
            position_y: 0.0,
            hovered_index: None,
            content_scale: 1.0,
            all_text: String::new(),
        }
    }

    fn rebuild_all_text(&mut self) {
        self.all_text.clear();
        for item in &self.items {
            if !item.is_separator {
                self.all_text.push_str(&item.text);
                if let Some(shortcut) = &item.shortcut {
                    self.all_text.push_str(shortcut);
                }
                if item.has_submenu {
                    self.all_text.push('>');
                }
            }
        }
    }

    pub fn add_item(&mut self, text: String, shortcut: Option<String>, action_id: usize) {
        self.items.push(MenuItem::new(text, shortcut, action_id));
        self.rebuild_all_text();
        self.flags.dirty_layout = true;
        self.flags.dirty_render = true;
    }

    pub fn add_separator(&mut self) {
        self.items.push(MenuItem::separator());
        self.rebuild_all_text();
        self.flags.dirty_render = true;
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.rebuild_all_text();
        self.flags.dirty_render = true;
    }

    pub fn show(&mut self, x: f32, y: f32) {
        self.position_x = x;
        self.position_y = y;
        self.is_visible = true;
        self.layout.x = x;
        self.layout.y = y;
        self.calculate_size();
        self.flags.dirty_layout = true;
        self.flags.dirty_render = true;
    }

    pub fn hide(&mut self) {
        self.is_visible = false;
        self.hovered_index = None;
        self.flags.dirty_render = true;
    }

    pub fn is_visible(&self) -> bool {
        self.is_visible
    }

    pub fn set_on_click(&mut self, callback: Box<dyn FnMut(usize) + Send + Sync>) {
        self.on_item_click = Some(callback);
    }

    pub fn set_content_scale(&mut self, scale: f32) {
        self.content_scale = scale;
        self.item_height = 28.0 * scale;
        self.padding = 8.0 * scale;
        self.min_width = 200.0 * scale;
        if self.is_visible {
            self.calculate_size();
        }
        self.flags.dirty_layout = true;
        self.flags.dirty_render = true;
    }

    fn calculate_size(&mut self) {
        // 脚本需要立即读取菜单尺寸；若宿主正持有图集锁，则由布局阶段传入图集。
        (self.layout.width, self.layout.height) = crate::font_atlas::get_font_atlas()
            .try_lock()
            .map_or((0., 0.), |atlas| self.content_size(&atlas));
    }

    fn content_size(&self, atlas: &FontAtlas) -> (f32, f32) {
        let mut max_text_width: f32 = 0.0;
        let mut max_shortcut_width: f32 = 0.0;
        let font_size = 14.0 * self.content_scale;
        let shortcut_font_size = 12.0 * self.content_scale;

        for item in &self.items {
            if !item.is_separator {
                let (tw, _) = atlas.measure_text(0, &item.text, font_size);
                max_text_width = max_text_width.max(tw);
                if let Some(shortcut) = &item.shortcut {
                    let (sw, _) = atlas.measure_text(0, shortcut, shortcut_font_size);
                    max_shortcut_width = max_shortcut_width.max(sw);
                }
            }
        }

        let arrow = if self.items.iter().any(|i| i.has_submenu) {
            atlas.measure_text(0, ">", font_size).0 + 4. * self.content_scale
        } else {
            0.
        };
        let width = self.min_width.max(
            self.padding * 2.
                + max_text_width
                + 10. * self.content_scale
                + max_shortcut_width
                + arrow,
        );

        let mut height = self.padding * 2.0;
        for item in &self.items {
            if item.is_separator {
                height += 9.0 * self.content_scale;
            } else {
                height += self.item_height;
            }
        }

        (width, height)
    }

    fn get_item_at_position(&self, local_y: f32) -> Option<usize> {
        if !self.is_visible {
            return None;
        }

        let mut current_y = self.padding;
        for (i, item) in self.items.iter().enumerate() {
            let item_height = if item.is_separator {
                9.0 * self.content_scale
            } else {
                self.item_height
            };

            if local_y >= current_y && local_y < current_y + item_height && !item.is_separator {
                return Some(i);
            }
            current_y += item_height;
        }
        None
    }
}

impl Default for PopupMenu {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for PopupMenu {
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
        self.children.retain(|&id| id != child);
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
        "PopupMenu"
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

    fn measure(&self, atlas: &FontAtlas) -> (f32, f32) {
        if self.is_visible && (self.layout.width <= 0. || self.layout.height <= 0.) {
            self.content_size(atlas)
        } else {
            (self.layout.width, self.layout.height)
        }
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        if !self.is_visible {
            return;
        }
        if self.layout.width <= 0. || self.layout.height <= 0. {
            if let Some(atlas) = canvas.get_font_atlas() {
                (self.layout.width, self.layout.height) = self.content_size(atlas);
            }
        }

        let width = self.layout.width;
        let height = self.layout.height;
        let font_size = 14.0 * self.content_scale;
        let shortcut_font_size = 12.0 * self.content_scale;

        canvas.draw_rect(Rect::new(0.0, 0.0, width, height), &self.style);

        let mut current_y = self.padding;

        for (i, item) in self.items.iter().enumerate() {
            if item.is_separator {
                let sep_y = current_y + 4.0 * self.content_scale;
                canvas.draw_line(
                    Point::new(self.padding, sep_y),
                    Point::new(width - self.padding, sep_y),
                    crate::theme::colors().border,
                    1.0,
                );
                current_y += 9.0 * self.content_scale;
            } else {
                let is_hovered = self.hovered_index == Some(i);
                if is_hovered && item.is_enabled {
                    let hover_style = Style::new()
                        .with_background(crate::theme::colors().menu_hover)
                        .with_border(Color::transparent(), 0., 5.);
                    canvas.draw_rect(
                        Rect::new(
                            self.padding,
                            current_y,
                            width - self.padding * 2.0,
                            self.item_height,
                        ),
                        &hover_style,
                    );
                }

                let text_color = if item.is_enabled {
                    crate::theme::colors().text_primary
                } else {
                    crate::theme::colors().text_disabled
                };

                let text_style = TextStyle::new()
                    .with_size(font_size)
                    .with_color(text_color)
                    .with_alignment(TextAlignment {
                        horizontal: HorizontalAlignment::Left,
                        vertical: VerticalAlignment::Center,
                    });

                // 为快捷键和子菜单箭头保留独立区域，避免长标题覆盖它们。
                let inner_width = (width - self.padding * 2.).max(0.);
                let atlas = canvas.get_font_atlas();
                let arrow = if item.has_submenu {
                    atlas
                        .map_or(font_size, |a| a.measure_text(0, ">", font_size).0)
                        .min(inner_width)
                } else {
                    0.
                };
                let available = (inner_width
                    - arrow
                    - if item.has_submenu {
                        4. * self.content_scale
                    } else {
                        0.
                    })
                .max(0.);
                let shortcut_width = item.shortcut.as_deref().map_or(0., |key| {
                    atlas
                        .map_or(available * 0.5, |a| {
                            a.measure_text(0, key, shortcut_font_size).0
                        })
                        .min(available)
                });
                let gap = if shortcut_width > 0. {
                    10. * self.content_scale
                } else {
                    0.
                };
                let caption_width = (available - shortcut_width - gap).max(0.);
                canvas.draw_caption(
                    Rect::new(self.padding, current_y, caption_width, self.item_height),
                    &item.text,
                    &text_style,
                );
                if let Some(shortcut) = &item.shortcut {
                    let shortcut_style = TextStyle::new()
                        .with_size(shortcut_font_size)
                        .with_color(crate::theme::colors().text_muted)
                        .with_alignment(TextAlignment {
                            horizontal: HorizontalAlignment::Right,
                            vertical: VerticalAlignment::Center,
                        });
                    let x = self.padding + available - shortcut_width;
                    canvas.draw_caption(
                        Rect::new(x, current_y, shortcut_width, self.item_height),
                        shortcut,
                        &shortcut_style,
                    );
                }
                if item.has_submenu {
                    canvas.draw_caption(
                        Rect::new(
                            width - self.padding - arrow,
                            current_y,
                            arrow,
                            self.item_height,
                        ),
                        ">",
                        &text_style,
                    );
                }

                current_y += self.item_height;
            }
        }
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        if !self.is_visible {
            return EventResult::Ignored;
        }

        match event.event_type {
            EventType::TouchBegin => {
                if let EventData::Touch(touch) = &event.data {
                    // touch coordinates are already relative to this widget
                    // (EventDispatcher converts window coords to local coords in both capturing+bubbling)
                    if touch.x >= 0.0
                        && touch.x <= self.layout.width
                        && touch.y >= 0.0
                        && touch.y <= self.layout.height
                    {
                        if let Some(index) = self.get_item_at_position(touch.y) {
                            if self.items[index].is_enabled {
                                self.hovered_index = Some(index);
                                return EventResult::Handled;
                            }
                        }
                    } else {
                        self.hide();
                        crate::signals::queue_callback(
                            crate::signals::PendingCallback::PopupMenuClose {
                                widget_id: self.id.id,
                            },
                        );
                        return EventResult::Stopped;
                    }
                }
            }

            EventType::TouchEnd => {
                if let Some(index) = self.hovered_index {
                    if self.items[index].is_enabled {
                        let action_id = self.items[index].action_id;

                        crate::signals::queue_callback(
                            crate::signals::PendingCallback::PopupMenuClick {
                                widget_id: self.id.id,
                                action_id,
                            },
                        );

                        if let Some(callback) = &mut self.on_item_click {
                            callback(action_id);
                        }

                        self.hide();
                        return EventResult::Stopped;
                    }
                }
            }

            EventType::MouseEnter => {
                self.state = WidgetState::Hovered;
                return EventResult::Handled;
            }

            EventType::MouseLeave => {
                self.hovered_index = None;
                self.state = WidgetState::Normal;
                self.flags.dirty_render = true;
                return EventResult::Handled;
            }

            EventType::MouseMove => {
                if let EventData::Touch(touch) = &event.data {
                    // touch coordinates are already relative to this widget
                    let new_hovered = self.get_item_at_position(touch.y);
                    if new_hovered != self.hovered_index {
                        self.hovered_index = new_hovered;
                        self.flags.dirty_render = true;
                        return EventResult::Handled;
                    }
                }
            }

            _ => {}
        }

        EventResult::Ignored
    }

    fn hit_test(&self, point: Point) -> bool {
        if !self.is_visible {
            return false;
        }
        point.x >= self.layout.x
            && point.x <= self.layout.x + self.layout.width
            && point.y >= self.layout.y
            && point.y <= self.layout.y + self.layout.height
    }

    fn get_text(&self) -> Option<&str> {
        Some(&self.all_text)
    }
}

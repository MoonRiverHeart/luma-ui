use crate::canvas::*;
use crate::event::*;
use crate::layout::*;
use crate::signals::{queue_callback, PendingCallback};
use crate::style::*;
use crate::types::*;
use crate::widget::*;

use super::tree_view::Model;
use crate::luma::{self, ScaledCanvas};
use luma_ui::tree::{TreeAction, TreeIcon, TreeRow, ICON_SPACE, INDENT, ROW_HEIGHT};

pub struct TreeNode {
    id: WidgetId,
    parent_id: WidgetId,
    children: Vec<WidgetId>,
    layout: Layout,
    style: Style,
    state: WidgetState,
    flags: WidgetFlags,
    text: String,
    icon: Option<u32>,
    depth: usize,
    pub(crate) model: Model,
    node_height: f32,
    indent_width: f32,
    user_data: u64,
    content_scale: f32,
    font_size: f32,
}

impl TreeNode {
    pub fn new(text: &str) -> Self {
        let model = Model::default();
        let id = WidgetId::new();
        model.write().insert(id, None);
        Self::in_model(id, text, model)
    }

    pub(crate) fn bind(&mut self, model: Model) {
        let branch = self.has_children();
        let expanded = self.is_expanded();
        let selected = self.is_selected();
        self.model = model;
        let mut tree = self.model.write();
        self.depth = tree.depth(self.id).unwrap_or(0);
        if branch {
            tree.set_branch(self.id, true);
        }
        if expanded {
            tree.set_expanded(self.id, true);
        }
        if selected {
            tree.set_marked(self.id, true);
        }
    }

    pub(crate) fn in_model(id: WidgetId, text: &str, model: Model) -> Self {
        let depth = model.read().depth(id).unwrap_or(0);
        Self {
            id,
            parent_id: WidgetId::invalid(),
            children: Vec::new(),
            layout: Layout::new(0.0, 0.0, 100.0, ROW_HEIGHT),
            style: Style::new().with_background(Color::transparent()),
            state: WidgetState::Normal,
            flags: WidgetFlags::default(),
            text: text.to_string(),
            icon: None,
            depth,
            model,
            node_height: ROW_HEIGHT,
            indent_width: INDENT,
            user_data: 0,
            content_scale: 1.0,
            font_size: 14.0,
        }
    }

    pub fn with_depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    pub fn with_has_children(self, has_children: bool) -> Self {
        self.model.write().set_branch(self.id, has_children);
        self
    }

    pub fn with_user_data(mut self, user_data: u64) -> Self {
        self.user_data = user_data;
        self
    }

    pub fn with_content_scale(mut self, scale: f32) -> Self {
        self.set_content_scale(scale);
        self
    }

    pub fn set_icon(&mut self, id: u32) {
        self.icon = Some(id);
        self.flags.dirty_render = true;
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_string();
        self.flags.dirty_render = true;
    }

    pub fn get_text(&self) -> &str {
        &self.text
    }

    pub fn set_depth(&mut self, depth: usize) {
        self.depth = depth;
        self.flags.dirty_render = true;
    }

    pub fn depth(&self) -> usize {
        self.depth
    }

    pub fn set_expanded(&mut self, expanded: bool) {
        self.model.write().set_expanded(self.id, expanded);
        self.flags.dirty_layout = true;
        self.flags.dirty_render = true;
    }

    pub fn is_expanded(&self) -> bool {
        self.model.read().is_expanded(self.id)
    }

    pub fn set_has_children(&mut self, has_children: bool) {
        self.model.write().set_branch(self.id, has_children);
        self.flags.dirty_render = true;
    }

    pub fn has_children(&self) -> bool {
        self.model.read().is_branch(self.id)
    }

    pub fn set_selected(&mut self, selected: bool) {
        self.model.write().set_marked(self.id, selected);
        self.flags.dirty_render = true;
    }

    pub fn is_selected(&self) -> bool {
        self.model.read().is_marked(self.id)
    }

    pub fn set_user_data(&mut self, user_data: u64) {
        self.user_data = user_data;
    }

    pub fn user_data(&self) -> u64 {
        self.user_data
    }

    pub fn set_node_height(&mut self, height: f32) {
        self.node_height = height;
        self.layout.height = height;
        self.flags.dirty_layout = true;
        self.flags.dirty_render = true;
    }

    pub fn node_height(&self) -> f32 {
        self.node_height
    }

    pub fn set_indent_width(&mut self, width: f32) {
        self.indent_width = width;
        self.flags.dirty_render = true;
    }

    pub fn indent_width(&self) -> f32 {
        self.indent_width
    }

    pub fn set_content_scale(&mut self, scale: f32) {
        let scale = scale.max(0.01);
        if self.content_scale == scale {
            return;
        }
        self.content_scale = scale;
        self.node_height = ROW_HEIGHT * scale;
        self.indent_width = INDENT * scale;
        self.font_size = 14.0 * scale;
        self.layout.height = self.node_height;
        self.flags.dirty_layout = true;
        self.flags.dirty_render = true;
    }

    fn row(&self) -> TreeRow<WidgetId> {
        self.model
            .read()
            .row(self.id, luma::bounds(&self.layout, self.content_scale))
    }

    fn activate(&mut self, disclosure: bool) {
        let action = self.model.write().activate(self.id, disclosure);
        let callback = match action {
            Some(TreeAction::Toggled(id, _)) => {
                self.flags.dirty_layout = true;
                PendingCallback::TreeNodeToggle { widget_id: id.id }
            }
            Some(TreeAction::Selected(id)) => PendingCallback::TreeNodeSelect {
                widget_id: id.id,
                user_data: self.user_data,
            },
            None => return,
        };
        self.flags.dirty_render = true;
        queue_callback(callback);
    }

    pub fn toggle(&mut self) {
        if self.has_children() {
            self.activate(true);
        }
    }

    pub fn select(&mut self) {
        self.activate(false);
    }

    pub fn right_click(&mut self, x: f32, y: f32) {
        queue_callback(PendingCallback::TreeNodeRightClick {
            widget_id: self.id.id,
            x,
            y,
        });
    }
}

impl Widget for TreeNode {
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
        "TreeNode"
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

    fn draw(&mut self, canvas: &mut Canvas) {
        let row = self.row();
        let scale = self.content_scale;
        let theme = luma::theme();
        let colors = crate::theme::colors();
        let icon = self.icon.and_then(crate::icons::icon).map(|def| {
            let color = match def.name {
                "folder" | "light" | "sun" => luma::rgb(colors.warning),
                "file" | "console" => luma::rgb(colors.success),
                _ => theme.accent,
            };
            TreeIcon {
                segments: def.segments,
                color,
            }
        });
        // 根目录显示直接子项数量，按当前树模型更新，避免宿主手工维护计数。
        let count = (row.depth == 0 && row.branch && icon.is_some())
            .then(|| self.model.read().children(self.id).len().to_string());
        let badge_size = 12. * scale;
        let badge_width = count
            .as_ref()
            .and_then(|s| {
                canvas
                    .get_font_atlas()
                    .map(|atlas| atlas.measure_text(0, s, badge_size).0 / scale)
            })
            .unwrap_or(0.);
        let mut painter = ScaledCanvas::new(canvas, scale);
        let content = row.paint_content(
            &mut painter,
            theme,
            self.state == WidgetState::Hovered,
            self.state == WidgetState::Pressed,
            icon,
            badge_width,
        );
        if let (Some(badge), Some(text)) = (content.badge, count) {
            let style = TextStyle::new()
                .with_size(badge_size)
                .with_color(colors.text_secondary)
                .with_alignment(TextAlignment {
                    horizontal: HorizontalAlignment::Center,
                    vertical: VerticalAlignment::Center,
                });
            painter.text(badge, &text, &style);
        }
        if content.label.w <= 0. {
            return;
        }
        let style = TextStyle::new()
            .with_size(self.font_size)
            .with_color(colors.text_primary)
            .with_alignment(TextAlignment {
                horizontal: HorizontalAlignment::Left,
                vertical: VerticalAlignment::Center,
            });
        let label = painter.rect(content.label);
        canvas.draw_caption(label, &self.text, &style);
    }

    fn measure(&self, font_atlas: &crate::font_atlas::FontAtlas) -> (f32, f32) {
        let (text_width, _) = font_atlas.measure_text(0, &self.text, self.font_size);
        let indent = self.depth as f32 * self.indent_width;
        let icon = if self.icon.is_some() { ICON_SPACE } else { 0. };
        let width = indent + self.indent_width + text_width + (8. + icon) * self.content_scale;
        let height = self.node_height;

        (width, height)
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        match (&event.event_type, &event.data) {
            (EventType::TouchBegin, EventData::Touch(touch)) => {
                let row = self.row();
                let point = [touch.x / self.content_scale, touch.y / self.content_scale];
                if !row.rect.contains(point) {
                    return EventResult::Ignored;
                }
                self.set_state(WidgetState::Pressed);
                self.activate(row.disclosure().contains(point));
            }
            (EventType::RightClick, EventData::Mouse(mouse)) => self.right_click(mouse.x, mouse.y),
            (EventType::TouchEnd, _) if self.state == WidgetState::Pressed => {
                self.set_state(WidgetState::Hovered);
            }
            (EventType::MouseEnter, _) if self.state != WidgetState::Pressed => {
                self.set_state(WidgetState::Hovered);
            }
            (EventType::MouseLeave | EventType::TouchCancel, _) => {
                self.set_state(WidgetState::Normal);
            }
            _ => return EventResult::Ignored,
        }
        EventResult::Handled
    }
}

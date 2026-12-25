use crate::canvas::*;
use crate::event::*;
use crate::font_atlas::FontAtlas;
use crate::layout::*;
use crate::style::*;
use crate::types::*;
use crate::widget::*;
use crate::widgets::TreeNode;

use crate::luma::{self, ScaledCanvas};
use luma_ui::{
    tree::{Tree, TreeLayout, TreeRow, INDENT, ROW_HEIGHT},
    Scrollbars,
};
use parking_lot::RwLock;
use std::sync::Arc;

// 行事件在 WidgetTree 已上锁时派发。与各 TreeNode 共享一个模型，
// 无需回到 WidgetTree 获取父节点或把选中、展开状态再同步一遍。
pub(crate) type Model = Arc<RwLock<Tree<WidgetId>>>;

pub struct TreeView {
    id: WidgetId,
    parent_id: WidgetId,
    children: Vec<WidgetId>,
    layout: Layout,
    style: Style,
    state: WidgetState,
    flags: WidgetFlags,
    content_scale: f32,
    model: Model,
    bars: Scrollbars,
    viewport: Vec<WidgetId>,
    viewport_width: f32,
    scrollable: bool,
}

impl Default for TreeView {
    fn default() -> Self {
        Self::new()
    }
}

impl TreeView {
    pub fn new() -> Self {
        Self {
            id: WidgetId::new(),
            parent_id: WidgetId::invalid(),
            children: Vec::new(),
            layout: Layout::new(0.0, 0.0, 200.0, 300.0),
            style: Style::new().with_background(crate::theme::colors().panel),
            state: WidgetState::Normal,
            flags: WidgetFlags::default(),
            content_scale: 1.0,
            model: Model::default(),
            bars: Scrollbars::default(),
            viewport: Vec::new(),
            viewport_width: 200.0,
            scrollable: false,
        }
    }

    fn invalidate(&mut self) {
        self.flags.dirty_layout = true;
        self.flags.dirty_render = true;
    }

    pub fn with_layout(mut self, x: f32, y: f32, width: f32, height: f32) -> Self {
        self.layout = Layout::new(x, y, width, height);
        self.viewport_width = width;
        self
    }

    pub fn with_content_scale(mut self, scale: f32) -> Self {
        self.set_content_scale(scale);
        self
    }

    pub fn set_content_scale(&mut self, scale: f32) {
        self.content_scale = scale.max(0.01);
        self.bars.cancel();
        self.invalidate();
    }

    fn insert(&mut self, id: WidgetId, parent: Option<WidgetId>) -> bool {
        if !self.model.write().insert(id, parent) {
            return false;
        }
        self.children.push(id);
        self.invalidate();
        true
    }

    pub fn add_root_node(&mut self, node_id: WidgetId) {
        self.insert(node_id, None);
    }

    pub fn add_child_node(&mut self, parent_id: WidgetId, child_id: WidgetId) {
        self.insert(child_id, Some(parent_id));
    }

    pub fn create_node(&mut self, parent: Option<WidgetId>, text: &str) -> Option<TreeNode> {
        let id = WidgetId::new();
        if !self.insert(id, parent) {
            return None;
        }
        let mut node =
            TreeNode::in_model(id, text, self.model.clone()).with_content_scale(self.content_scale);
        if let Some(parent_id) = parent {
            node.set_parent(parent_id);
        }
        Some(node)
    }

    /// 兼容先构造独立 TreeNode、再由 Rust 宿主插入控件树的场景。
    pub(crate) fn bind(&mut self, node: &mut TreeNode) {
        if !Arc::ptr_eq(&node.model, &self.model) {
            if !self.contains(node.id()) {
                self.add_root_node(node.id());
            }
            node.bind(self.model.clone());
            node.set_content_scale(self.content_scale);
        }
    }

    pub fn contains(&self, id: WidgetId) -> bool {
        self.model.read().contains(id)
    }

    pub(crate) fn remove_subtree(&mut self, id: WidgetId) -> Vec<WidgetId> {
        let removed = self.model.write().remove(id);
        if !removed.is_empty() {
            let model = self.model.read();
            self.children.retain(|&child| model.contains(child));
            self.viewport.retain(|&child| model.contains(child));
            drop(model);
            self.invalidate();
        }
        removed
    }

    pub fn remove_node(&mut self, node_id: WidgetId) {
        self.remove_subtree(node_id);
    }

    pub fn set_selected(&mut self, node_id: WidgetId) {
        self.model.write().set_selected(Some(node_id));
        self.flags.dirty_render = true;
    }

    pub fn clear_selection(&mut self) {
        self.model.write().set_selected(None);
        self.flags.dirty_render = true;
    }

    pub fn selected_node(&self) -> Option<WidgetId> {
        self.model.read().selected()
    }

    pub fn expand_node(&mut self, node_id: WidgetId) {
        self.model.write().set_expanded(node_id, true);
        self.invalidate();
    }

    pub fn collapse_node(&mut self, node_id: WidgetId) {
        self.model.write().set_expanded(node_id, false);
        self.invalidate();
    }

    pub fn is_expanded(&self, node_id: WidgetId) -> bool {
        self.model.read().is_expanded(node_id)
    }

    pub fn root_nodes(&self) -> Vec<WidgetId> {
        self.model.read().roots().to_vec()
    }

    pub fn node_height(&self) -> f32 {
        ROW_HEIGHT * self.content_scale
    }

    pub fn indent_width(&self) -> f32 {
        INDENT * self.content_scale
    }

    pub fn get_node_children(&self, node_id: WidgetId) -> Vec<WidgetId> {
        self.model.read().children(node_id).to_vec()
    }

    pub fn get_parent_node(&self, node_id: WidgetId) -> Option<WidgetId> {
        self.model.read().parent(node_id)
    }

    pub fn get_visible_nodes(&self, _tree: &crate::WidgetTree) -> Vec<WidgetId> {
        self.model
            .write()
            .visible()
            .iter()
            .map(|&(key, _)| key)
            .collect()
    }

    pub fn with_range<R>(
        &self,
        anchor: WidgetId,
        target: WidgetId,
        read: impl FnOnce(&[(WidgetId, usize)]) -> R,
    ) -> R {
        read(self.model.write().range(anchor, target))
    }

    pub(crate) fn viewport_nodes(&self) -> Vec<WidgetId> {
        self.viewport.clone()
    }

    pub(crate) fn in_viewport(&self, id: WidgetId) -> bool {
        self.viewport.contains(&id)
    }

    pub(crate) fn viewport_width(&self) -> f32 {
        self.viewport_width
    }

    fn window(&mut self) -> TreeLayout<WidgetId> {
        let area = luma::bounds(&self.layout, self.content_scale);
        self.bars.begin([0., 0.]);
        self.model
            .write()
            .layout(area, |track, first, total, capacity| {
                *first = self.bars.position(track, *first, total, capacity);
            })
    }

    pub(crate) fn rows(&mut self) -> (f32, Vec<TreeRow<WidgetId>>) {
        let window = self.window();
        self.scrollable = window.scrollable;
        if !window.scrollable {
            self.bars.cancel();
        }
        self.viewport_width = window.width * self.content_scale;
        self.viewport.clear();
        self.viewport.extend(window.rows.iter().map(|row| row.id));
        (self.content_scale, window.rows)
    }

    pub(crate) fn apply_rows(
        tree: &mut crate::WidgetTree,
        (scale, rows): (f32, Vec<TreeRow<WidgetId>>),
    ) {
        for row in rows {
            if let Some(node) = tree
                .get_widget_mut(row.id)
                .and_then(|w| w.as_any_mut().downcast_mut::<TreeNode>())
            {
                let r = row.rect;
                node.set_content_scale(scale);
                node.set_layout(Layout::new(
                    r.x * scale,
                    r.y * scale,
                    r.w * scale,
                    r.h * scale,
                ));
            }
        }
    }

    pub fn layout_nodes(&mut self, tree: &mut crate::WidgetTree) {
        Self::apply_rows(tree, self.rows());
    }
}

impl Widget for TreeView {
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
        self.add_root_node(child);
    }

    fn remove_child(&mut self, child: WidgetId) {
        self.remove_node(child);
    }

    fn layout(&self) -> &Layout {
        &self.layout
    }

    fn set_layout(&mut self, layout: Layout) {
        if self.layout.width != layout.width || self.layout.height != layout.height {
            self.bars.cancel();
        }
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
        "TreeView"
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

    fn measure(&self, _font_atlas: &FontAtlas) -> (f32, f32) {
        (self.layout.width, self.layout.height)
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        canvas.draw_rect(
            Rect::new(0., 0., self.layout.width, self.layout.height),
            &self.style,
        );
        if let Some(track) = self.bars.tracks().first() {
            let mut painter = ScaledCanvas::new(canvas, self.content_scale);
            let active = self.bars.dragging();
            track.paint(
                &mut painter,
                luma::theme(),
                (active || self.state == WidgetState::Hovered) as u8 as f32,
                active as u8 as f32,
            );
        }
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        let scale = self.content_scale;
        match (&event.event_type, &event.data) {
            (EventType::MouseWheel, EventData::Wheel(wheel)) if self.scrollable => {
                self.model
                    .write()
                    .scroll_by((-wheel.delta_y * 3.).round() as isize);
            }
            (EventType::TouchBegin, EventData::Touch(touch))
                if self.bars.press([touch.x / scale, touch.y / scale]) =>
            {
                self.window();
            }
            (EventType::TouchMove, EventData::Touch(touch))
                if self.bars.motion(touch.y / scale) =>
            {
                // 即使按下、移动和释放都落在两帧之间，也保留最后一次拖动位置。
                self.window();
            }
            (EventType::TouchEnd | EventType::TouchCancel, _) if self.bars.dragging() => {
                self.bars.cancel();
            }
            (EventType::MouseEnter, _) => self.set_state(WidgetState::Hovered),
            (EventType::MouseLeave, _) => self.set_state(WidgetState::Normal),
            _ => return EventResult::Ignored,
        }
        self.invalidate();
        EventResult::Handled
    }
}

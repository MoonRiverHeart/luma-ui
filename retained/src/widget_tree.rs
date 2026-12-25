use crate::canvas::*;
use crate::font_atlas::FontAtlas;
use crate::types::*;
use crate::widget::*;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum RenderLayer {
    Background = 0,
    #[default]
    Content = 1,
    Popup = 2,
    Overlay = 3,
}

pub struct WidgetTree {
    frame_time: Option<std::time::Instant>,
    animating: bool,
    pub motion_mode: luma_ui::MotionMode,
    pub root: Option<WidgetId>,
    nodes: HashMap<WidgetId, WidgetNode>,
    pub parent_map: HashMap<WidgetId, WidgetId>,
    pub children_map: HashMap<WidgetId, Vec<WidgetId>>,
    // 按创建顺序登记跨控件处理的窗口，鼠标移动和预览分配不再扫描整个项目树。
    previews: Vec<WidgetId>,
    popups: Vec<WidgetId>,
}

struct WidgetNode {
    widget: Box<dyn Widget>,
    flags: crate::widget::WidgetFlags,
    layer: RenderLayer,
}

#[repr(C)]
#[derive(Clone)]
pub struct RenderData {
    pub draw_commands: Vec<crate::canvas::DrawCommand>,
    pub bounds: Rect,
    pub z_index: i32,
    pub layer: RenderLayer,
    pub widget_id: u64,
}

impl WidgetTree {
    pub fn new() -> Self {
        Self {
            frame_time: None,
            animating: false,
            motion_mode: luma_ui::MotionMode::Expressive,
            root: None,
            nodes: HashMap::new(),
            parent_map: HashMap::new(),
            children_map: HashMap::new(),
            previews: Vec::new(),
            popups: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        if let Some(root_id) = self.root {
            let children = self.children_map.get(&root_id).cloned().unwrap_or_default();
            for child in children {
                self.remove_widget(child);
            }
            self.children_map.insert(root_id, Vec::new());
        } else {
            self.previews.clear();
            self.popups.clear();
            self.nodes.clear();
            self.parent_map.clear();
            self.children_map.clear();
        }
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn recenter_widget(&mut self, id: WidgetId, container_width: f32, container_height: f32) {
        if let Some(node) = self.nodes.get_mut(&id) {
            let current_layout = *node.widget.layout();
            let new_x = (container_width - current_layout.width) / 2.0;
            let new_y = (container_height - current_layout.height) / 2.0;

            node.widget.set_layout(crate::layout::Layout::new(
                new_x,
                new_y,
                current_layout.width,
                current_layout.height,
            ));
        }
    }

    fn insert_node(&mut self, widget: Box<dyn Widget>, layer: RenderLayer) {
        let id = widget.id();
        if self.nodes.contains_key(&id) {
            self.previews.retain(|&key| key != id);
            self.popups.retain(|&key| key != id);
        }
        match widget.widget_type() {
            "PreviewWindow" => self.previews.push(id),
            "PopupMenu" | "Dropdown" | "Dialog" => self.popups.push(id),
            _ => {}
        }
        self.nodes.insert(
            id,
            WidgetNode {
                widget,
                flags: crate::widget::WidgetFlags::default(),
                layer,
            },
        );
        self.children_map.insert(id, Vec::new());
    }

    pub fn set_root(&mut self, widget: Box<dyn Widget>) {
        self.root = Some(widget.id());
        self.insert_node(widget, RenderLayer::default());
    }

    pub fn add_widget(&mut self, mut widget: Box<dyn Widget>, parent: WidgetId) {
        let id = widget.id();
        if let Some(node) = widget
            .as_any_mut()
            .downcast_mut::<crate::widgets::TreeNode>()
        {
            if let Some(view) = self
                .get_widget_mut(parent)
                .and_then(|w| w.as_any_mut().downcast_mut::<crate::widgets::TreeView>())
            {
                view.bind(node);
            }
        }

        // Child inherits parent's render layer so Overlay/Popup widgets' children
        // are rendered on the same layer as their parent (not hidden behind it).
        let parent_layer = self.nodes.get(&parent).map(|n| n.layer).unwrap_or_default();

        self.insert_node(widget, parent_layer);
        self.parent_map.insert(id, parent);

        if let Some(children) = self.children_map.get_mut(&parent) {
            children.push(id);
        }

        if let Some(parent_node) = self.nodes.get_mut(&parent) {
            parent_node.flags.dirty_children = true;
        }
    }

    pub fn remove_widget(&mut self, id: WidgetId) {
        if let Some(parent_id) = self.parent_map.remove(&id) {
            // 树中所有行都是 TreeView 的直接子控件。删除逻辑分支时一次性解除
            // 整个分支的物理绑定，避免深树递归和逐行扫描同一个兄弟列表。
            let mut removed_branch = false;
            if self.children_map.contains_key(&parent_id) {
                if let Some(tabs) = self
                    .get_widget_mut(parent_id)
                    .and_then(|w| w.as_any_mut().downcast_mut::<crate::widgets::TabWidget>())
                {
                    tabs.remove_child(id);
                }
                if let Some(view) = self
                    .get_widget_mut(parent_id)
                    .and_then(|w| w.as_any_mut().downcast_mut::<crate::widgets::TreeView>())
                {
                    for child in view.remove_subtree(id).into_iter().skip(1) {
                        removed_branch = true;
                        self.parent_map.remove(&child);
                        self.remove_widget(child);
                    }
                }
            }
            if let Some(children) = self.children_map.get_mut(&parent_id) {
                if removed_branch {
                    children.retain(|child| self.parent_map.contains_key(child));
                } else {
                    children.retain(|child| *child != id);
                }
                if children.is_empty() {
                    if let Some(scroll) = self
                        .get_widget_mut(parent_id)
                        .and_then(|w| w.as_any_mut().downcast_mut::<crate::widgets::ScrollView>())
                    {
                        scroll.set_content_size(0.0, 0.0);
                    }
                }
            }
        }

        if let Some(children) = self.children_map.remove(&id) {
            for child in children {
                self.remove_widget(child);
            }
        }

        if let Some(node) = self.nodes.remove(&id) {
            match node.widget.widget_type() {
                "PreviewWindow" => self.previews.retain(|&key| key != id),
                "PopupMenu" | "Dropdown" => self.popups.retain(|&key| key != id),
                "Dialog" => {
                    self.popups.retain(|&key| key != id);
                    crate::signals::remove_dialog_result_callback(id.id);
                }
                "InputField" | "TextEdit" if crate::signals::is_input_field_focused(id.id) => {
                    crate::signals::ui_clear_focused_input_field();
                }
                _ => {}
            }
        }
    }

    pub fn get_widget(&self, id: WidgetId) -> Option<&dyn Widget> {
        self.nodes.get(&id).map(|node| node.widget.as_ref())
    }

    pub fn get_widget_mut(&mut self, id: WidgetId) -> Option<&mut Box<dyn Widget>> {
        self.nodes.get_mut(&id).map(|node| &mut node.widget)
    }

    pub fn set_widget_layer(&mut self, id: WidgetId, layer: RenderLayer) {
        if let Some(node) = self.nodes.get_mut(&id) {
            node.layer = layer;
        }
    }

    pub fn get_widget_layer(&self, id: WidgetId) -> RenderLayer {
        self.nodes
            .get(&id)
            .map(|node| node.layer)
            .unwrap_or_default()
    }

    pub fn reorder_children(&mut self, id: WidgetId, order: &[WidgetId]) {
        if let Some(children) = self.children_map.get_mut(&id) {
            *children = order.to_vec();
        }
    }

    // 拖动时只同步已注册的页面，不移除脚本刚创建且尚未绑定的子控件。
    pub(crate) fn sync_tab_order(&mut self, id: WidgetId) {
        let (Some(node), Some(children)) = (self.nodes.get(&id), self.children_map.get_mut(&id))
        else {
            return;
        };
        let pages = node.widget.children();
        if children.len() == pages.len() && children != pages {
            children.copy_from_slice(pages);
        }
    }

    pub fn get_children(&self, id: WidgetId) -> &[WidgetId] {
        self.children_map
            .get(&id)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    pub fn get_parent(&self, id: WidgetId) -> Option<WidgetId> {
        self.parent_map.get(&id).copied()
    }

    // 模态层的输入范围和布局共用父子关系。标签页切换、面板收起及对话框
    // 隐藏后，旧的焦点、拖动捕获和展开的下拉框都不能继续接收输入。
    pub(crate) fn accepts_input(&self, mut id: WidgetId, modal: Option<WidgetId>) -> bool {
        let mut in_scope = modal.is_none();
        loop {
            let Some(widget) = self.get_widget(id) else {
                return false;
            };
            if !widget.flags().visible
                || widget
                    .as_any()
                    .downcast_ref::<crate::widgets::Dialog>()
                    .is_some_and(|dialog| !dialog.is_visible())
            {
                return false;
            }
            in_scope |= Some(id) == modal;
            let Some(parent) = self.get_parent(id) else {
                return in_scope && self.root == Some(id);
            };
            if let Some(tabs) = self
                .get_widget(parent)
                .and_then(|w| w.as_any().downcast_ref::<crate::widgets::TabWidget>())
            {
                if tabs.active_content() != Some(id) {
                    return false;
                }
            }
            id = parent;
        }
    }

    pub fn modal_dialog(&self) -> Option<WidgetId> {
        // Overlay 对话框阻止背景交互，Popup 层的浮动面板仍允许场景操作。
        self.popups.iter().rev().copied().find(|&id| {
            self.get_widget_layer(id) == RenderLayer::Overlay
                && self
                    .get_widget(id)
                    .and_then(|w| w.as_any().downcast_ref::<crate::widgets::Dialog>())
                    .is_some_and(|dialog| dialog.is_visible() && self.accepts_input(id, None))
        })
    }

    pub(crate) fn dismiss_others(&mut self, target: WidgetId) {
        use crate::widgets::{Dropdown, PopupMenu, PreviewWindow};
        for &id in self.popups.iter().chain(&self.previews) {
            if id == target {
                continue;
            }
            let Some(node) = self.nodes.get_mut(&id) else {
                continue;
            };
            let widget = node.widget.as_any_mut();
            if let Some(menu) = widget.downcast_mut::<PopupMenu>() {
                if menu.is_visible() {
                    menu.hide();
                    crate::signals::queue_callback(
                        crate::signals::PendingCallback::PopupMenuClose { widget_id: id.id },
                    );
                }
            } else if let Some(dropdown) = widget.downcast_mut::<Dropdown>() {
                if dropdown.is_open() {
                    dropdown.close();
                }
            } else if let Some(preview) = widget.downcast_mut::<PreviewWindow>() {
                if preview.is_selected() {
                    preview.set_selected(false);
                }
            }
        }
    }

    pub fn hit_test(&self, point: Point) -> Option<WidgetId> {
        let modal = self.modal_dialog();
        // 展开的下拉框可越出父级裁剪区，优先检查后创建的浮层。
        for &id in self.popups.iter().rev() {
            let Some(dropdown) = self
                .get_widget(id)
                .and_then(|w| w.as_any().downcast_ref::<crate::widgets::Dropdown>())
            else {
                continue;
            };
            if dropdown.is_open() && self.accepts_input(id, modal) {
                let Some(layout) = self.get_absolute_layout(id) else {
                    continue;
                };
                let height = (1 + dropdown.options_count()) as f32 * layout.height;
                if Rect::new(layout.x, layout.y, layout.width, height).contains(&point) {
                    return Some(id);
                }
            }
        }
        if let Some(dialog) = modal {
            let parent = self
                .get_parent(dialog)
                .and_then(|id| self.get_absolute_layout(id));
            let (x, y) = parent.map_or((0., 0.), |layout| (layout.x, layout.y));
            // 以弹窗接收遮罩区的事件，防止点击或滚轮穿透到场景。
            return self
                .hit_test_recursive(dialog, point, x, y)
                .or(Some(dialog));
        }
        self.hit_test_recursive(self.root?, point, 0.0, 0.0)
    }

    pub fn get_all_widget_ids(&self) -> Vec<WidgetId> {
        self.nodes.keys().cloned().collect()
    }

    // 布局、绘制和命中均按页面 ID 选择内容，重排后不依赖控件创建顺序。
    fn visible_children(&self, id: WidgetId) -> Vec<WidgetId> {
        let Some(widget) = self.get_widget(id) else {
            return Vec::new();
        };
        if let Some(view) = widget.as_any().downcast_ref::<crate::widgets::TreeView>() {
            view.viewport_nodes()
        } else if let Some(tabs) = widget.as_any().downcast_ref::<crate::widgets::TabWidget>() {
            tabs.active_content()
                .filter(|&child| self.get_parent(child) == Some(id))
                .into_iter()
                .collect()
        } else {
            self.get_children(id).to_vec()
        }
    }

    // 滚动内容的绘制裁剪和指针命中共用同一条视口边界。
    fn viewport_width(widget: &dyn Widget) -> Option<f32> {
        use crate::widgets::{ScrollView, TreeView};
        widget
            .as_any()
            .downcast_ref::<ScrollView>()
            .map(ScrollView::viewport_width)
            .or_else(|| {
                widget
                    .as_any()
                    .downcast_ref::<TreeView>()
                    .map(TreeView::viewport_width)
            })
    }

    fn hit_test_recursive(
        &self,
        id: WidgetId,
        point: Point,
        parent_abs_x: f32,
        parent_abs_y: f32,
    ) -> Option<WidgetId> {
        if let Some(node) = self.nodes.get(&id) {
            // Skip invisible widgets (visible=false set via ui_set_widget_visible)
            if !node.widget.as_ref().flags().visible {
                return None;
            }

            // Skip hidden Dialog and its children
            if node.widget.as_ref().widget_type() == "Dialog" {
                if let Some(dialog) = node
                    .widget
                    .as_ref()
                    .as_any()
                    .downcast_ref::<crate::widgets::Dialog>()
                {
                    if !dialog.is_visible() {
                        return None;
                    }
                }
            }

            let layout = *node.widget.as_ref().layout();
            let abs_x = parent_abs_x + layout.x;
            let abs_y = parent_abs_y + layout.y;

            // Dropdown打开时，hit区域扩展到包含popup选项列表
            let abs_bounds = if node.widget.as_ref().widget_type() == "Dropdown" {
                if let Some(dropdown) = node
                    .widget
                    .as_ref()
                    .as_any()
                    .downcast_ref::<crate::widgets::Dropdown>()
                {
                    if dropdown.is_open() {
                        let popup_height = dropdown.options_count() as f32 * layout.height;
                        Rect::new(abs_x, abs_y, layout.width, layout.height + popup_height)
                    } else {
                        Rect::new(abs_x, abs_y, layout.width, layout.height)
                    }
                } else {
                    Rect::new(abs_x, abs_y, layout.width, layout.height)
                }
            } else {
                Rect::new(abs_x, abs_y, layout.width, layout.height)
            };
            if abs_bounds.contains(&point) {
                if node.widget.widget_type() == "PreviewWindow"
                    && !node
                        .widget
                        .hit_test(Point::new(point.x - abs_x, point.y - abs_y))
                {
                    return None;
                }
                // 子内容可能超出裁剪区，滚动条槽始终由视口接收事件。
                let viewport = Self::viewport_width(node.widget.as_ref());
                if viewport.is_some_and(|width| point.x >= abs_x + width) {
                    return Some(id);
                }
                let children = self.visible_children(id);

                // Sort children by render layer (highest first: Overlay→Popup→Content→Background)
                // so that Popup layer widgets are hit-tested before Content layer widgets
                // covering the same screen area. This ensures menus and dialogs are clickable
                // even when content widgets overlap them.
                let mut sorted_children: Vec<WidgetId> = children;
                sorted_children.sort_by(|a, b| {
                    let layer_a = self.get_widget_layer(*a) as i32;
                    let layer_b = self.get_widget_layer(*b) as i32;
                    layer_b.cmp(&layer_a) // Higher layer first
                });

                // Skip invisible PopupMenu in hit_test
                for child in sorted_children.iter() {
                    let child_node = self.nodes.get(child);
                    if let Some(cn) = child_node {
                        if cn.widget.as_ref().widget_type() == "PopupMenu" {
                            if let Some(popup) = cn
                                .widget
                                .as_ref()
                                .as_any()
                                .downcast_ref::<crate::widgets::PopupMenu>()
                            {
                                if !popup.is_visible() {
                                    continue;
                                }
                            }
                        }
                    }
                    if let Some(hit) = self.hit_test_recursive(*child, point, abs_x, abs_y) {
                        return Some(hit);
                    }
                }
                return Some(id);
            }
        }
        None
    }

    /// 原子地迁移同一个页面及其子树，保留输入、滚动位置和回调。
    pub fn transfer_tab(
        &mut self,
        source: WidgetId,
        destination: WidgetId,
        page: WidgetId,
        at: usize,
    ) -> bool {
        use crate::widgets::TabWidget;
        if source == destination
            || self.get_parent(page) != Some(source)
            || !self.nodes.contains_key(&page)
            || self.find_path(destination).contains(&page)
        {
            return false;
        }
        let [Some(from), Some(to)] = self.nodes.get_disjoint_mut([&source, &destination]) else {
            return false;
        };
        let (Some(from), Some(to)) = (
            from.widget.as_any_mut().downcast_mut::<TabWidget>(),
            to.widget.as_any_mut().downcast_mut::<TabWidget>(),
        ) else {
            return false;
        };
        if !from.transfer_to(to, page, at) {
            return false;
        }
        self.children_map.insert(source, from.content_ids());
        self.children_map.insert(destination, to.content_ids());
        self.parent_map.insert(page, destination);
        self.nodes
            .get_mut(&page)
            .unwrap()
            .widget
            .set_parent(destination);
        true
    }

    pub fn find_path(&self, target: WidgetId) -> Vec<WidgetId> {
        let mut path = Vec::new();
        let mut current = target;

        while current.is_valid() {
            path.push(current);
            current = self.get_parent(current).unwrap_or_default();
        }

        path.reverse();
        path
    }

    pub fn update_layout(&mut self) {
        if let Some(root_id) = self.root {
            self.update_layout_recursive(root_id);
        }
    }

    fn update_layout_recursive(&mut self, id: WidgetId) {
        let children = self.get_children(id).to_vec();

        for child in children {
            self.update_layout_recursive(child);
        }

        if let Some(node) = self.nodes.get_mut(&id) {
            if node.flags.dirty_layout {
                node.flags.dirty_layout = false;
            }
        }
    }

    /// 预览图像的屏幕范围，单位为物理像素。隐藏页面和已收起的分栏没有预览。
    pub fn preview_bounds(&self, id: WidgetId) -> Option<crate::layout::Layout> {
        let preview = self
            .get_widget(id)?
            .as_any()
            .downcast_ref::<crate::widgets::PreviewWindow>()?;
        let view = preview.viewport();
        if view.extent.contains(&0) || !self.accepts_input(id, None) {
            return None;
        }
        let mut bounds =
            crate::layout::Layout::new(view.image.x, view.image.y, view.image.w, view.image.h);
        let mut current = id;
        loop {
            let widget = self.get_widget(current)?;
            let layout = widget.layout();
            if !widget.flags().visible
                || widget.state() == WidgetState::Disabled
                || layout.width <= 0.
                || layout.height <= 0.
            {
                return None;
            }
            bounds.x += layout.x;
            bounds.y += layout.y;
            if self.root == Some(current) {
                break;
            }
            current = self.get_parent(current)?;
        }
        Some(bounds)
    }

    /// 命中测试包含弹层遮挡和父级裁剪。坐标换算与实际绘制使用同一份 Luma 几何。
    pub fn preview_pick(&self, id: WidgetId, point: Point) -> Option<[f32; 2]> {
        let preview = self
            .get_widget(id)?
            .as_any()
            .downcast_ref::<crate::widgets::PreviewWindow>()?;
        if !preview.flags().enabled || self.hit_test(point) != Some(id) {
            return None;
        }
        let bounds = self.preview_bounds(id)?;
        let mut view = preview.viewport();
        view.image.x = bounds.x;
        view.image.y = bounds.y;
        view.pick([point.x, point.y])
    }

    pub(crate) fn in_preview_margin(&self, point: Point) -> bool {
        self.previews.iter().any(|&id| {
            self.get_absolute_layout(id)
                .is_some_and(|r| r.bounds().contains(&point))
                && self.preview_bounds(id).is_some_and(|r| {
                    !luma_ui::Rect::new(r.x, r.y, r.width, r.height).contains([point.x, point.y])
                })
        })
    }

    /// Vulkan 只为可见的场景纹理分配离屏缓冲，取同一帧实际绘制的像素尺寸。
    pub fn find_preview_window_extent(&self) -> Option<(f32, f32)> {
        self.previews
            .iter()
            .filter_map(|&id| {
                let preview = self
                    .get_widget(id)?
                    .as_any()
                    .downcast_ref::<crate::widgets::PreviewWindow>()?;
                if !preview.uses_scene_texture() {
                    return None;
                }
                let r = self.preview_bounds(id)?;
                Some((r.width, r.height))
            })
            .max_by(|a, b| (a.0 * a.1).total_cmp(&(b.0 * b.1)))
    }

    pub fn perform_layout(&mut self, font_atlas: &FontAtlas) {
        if let Some(root_id) = self.root {
            // 两帧自适应Label宽度: 首帧收集所有Wrap模式label的text_width→max_label_width
            // 次帧统一设置wrap_width=max_label_width，然后正常measure_and_layout
            self.apply_label_wrap_width(root_id, font_atlas);
            let _ = self.measure_and_layout(root_id, font_atlas);
        }
    }

    /// 两帧自适应Label宽度
    /// 遍历widget树，收集所有wrap_mode=Wrap的Label的text_width
    /// 计算max_label_width = clamp(max, 80.0, parent_panel_width * 0.45)
    /// 设置所有Wrap Label的layout.width为max_label_width
    fn apply_label_wrap_width(&mut self, id: WidgetId, font_atlas: &FontAtlas) {
        // 递归收集所有Wrap模式Label的信息: (widget_id, text_width, parent_panel_width)
        let mut wrap_labels: Vec<(WidgetId, f32, f32)> = Vec::new();
        self.collect_wrap_labels(id, font_atlas, &mut wrap_labels);

        if wrap_labels.is_empty() {
            return;
        }

        // 计算max_label_width: 取所有text_width的最大值，clamp到合理范围
        let max_text_width = wrap_labels
            .iter()
            .map(|(_, tw, _)| *tw)
            .fold(0.0f32, |a, b| a.max(b));
        // 取parent_panel_width的平均值作为参考面板宽度
        let panel_width = wrap_labels
            .iter()
            .map(|(_, _, pw)| *pw)
            .fold(0.0f32, |a, b| a.max(b));
        // panel_width为0时使用默认250px
        let effective_panel_width = if panel_width > 0.0 {
            panel_width
        } else {
            250.0
        };
        // max_label_width = clamp(max_text_width, 80.0, panel_width * 0.45)
        let max_label_width = max_text_width.max(80.0).min(effective_panel_width * 0.45);

        // 设置所有Wrap Label的layout.width为max_label_width
        for (label_id, _, _) in &wrap_labels {
            if let Some(node) = self.nodes.get_mut(label_id) {
                let current_layout = *node.widget.layout();
                // 只在width为0(auto-size)或小于max_label_width时设置
                if current_layout.width == 0.0 || current_layout.width < max_label_width {
                    node.widget.set_layout(crate::layout::Layout::new(
                        current_layout.x,
                        current_layout.y,
                        max_label_width,
                        current_layout.height,
                    ));
                }
            }
        }
    }

    /// 递归收集所有wrap_mode=Wrap的Label信息
    fn collect_wrap_labels(
        &self,
        id: WidgetId,
        font_atlas: &FontAtlas,
        result: &mut Vec<(WidgetId, f32, f32)>,
    ) {
        if self
            .get_widget(id)
            .is_some_and(|widget| widget.widget_type() == "TreeView")
        {
            return;
        }
        let children = self.visible_children(id);

        for &child_id in &children {
            if let Some(node) = self.nodes.get(&child_id) {
                if !node.widget.as_ref().flags().visible {
                    continue;
                }

                let widget_type = node.widget.as_ref().widget_type();

                if widget_type == "Label" {
                    // 检查是否是Wrap模式
                    if let Some(label) = node
                        .widget
                        .as_ref()
                        .as_any()
                        .downcast_ref::<crate::widgets::Label>()
                    {
                        if label.get_wrap_mode() == crate::widgets::label::WrapMode::Wrap {
                            // 计算text_width
                            let (text_width, _) =
                                font_atlas.measure_text(0, label.get_text(), label.get_font_size());
                            // 获取parent的panel_width
                            let parent_panel_width = self.get_parent_panel_width(child_id);
                            result.push((child_id, text_width, parent_panel_width));
                        }
                    }
                }

                // 递归子节点
                self.collect_wrap_labels(child_id, font_atlas, result);
            }
        }
    }

    /// 获取Label所在parent Panel的宽度
    fn get_parent_panel_width(&self, label_id: WidgetId) -> f32 {
        // 向上查找parent chain，找到最近的Panel并返回其width
        let mut current = label_id;
        while let Some(parent_id) = self.parent_map.get(&current).copied() {
            if let Some(parent_node) = self.nodes.get(&parent_id) {
                let parent_type = parent_node.widget.as_ref().widget_type();
                if parent_type == "Panel" || parent_type == "ScrollView" {
                    return parent_node.widget.as_ref().layout().width;
                }
                current = parent_id;
            } else {
                break;
            }
        }
        0.0
    }

    pub fn get_absolute_layout(&self, id: WidgetId) -> Option<crate::layout::Layout> {
        let node = self.nodes.get(&id)?;
        let layout = *node.widget.layout();

        if let Some(parent_id) = self.parent_map.get(&id) {
            if node.widget.widget_type() == "TreeNode"
                && self
                    .get_widget(*parent_id)
                    .and_then(|w| w.as_any().downcast_ref::<crate::widgets::TreeView>())
                    .is_some_and(|view| !view.in_viewport(id))
            {
                return None;
            }
            let parent_layout = self.get_absolute_layout(*parent_id)?;
            Some(crate::layout::Layout::new(
                parent_layout.x + layout.x,
                parent_layout.y + layout.y,
                layout.width,
                layout.height,
            ))
        } else {
            Some(layout)
        }
    }

    fn measure_and_layout(&mut self, id: WidgetId, font_atlas: &FontAtlas) -> (f32, f32) {
        // Invisible widgets contribute zero size and don't participate in layout
        if let Some(node) = self.nodes.get(&id) {
            if !node.widget.as_ref().flags().visible {
                return (0.0, 0.0);
            }
        }

        // 属性行使用面板的可用宽度，不能先按子控件的固定尺寸测量。
        if let Some(field) = self
            .get_widget(id)
            .and_then(|w| w.as_any().downcast_ref::<crate::widgets::HStack>())
            .and_then(|row| row.inspector.clone())
        {
            return self.layout_inspector_row(id, field);
        }

        let widget_type = self
            .nodes
            .get(&id)
            .map(|n| n.widget.widget_type())
            .unwrap_or("");

        // Luma 分配行、分栏和当前页面尺寸后再测量内容，避免重复遍历嵌套分栏或隐藏页面。
        let children = match widget_type {
            "TreeView" | "TabWidget" => Vec::new(),
            "SplitView" if self.get_children(id).len() >= 2 => self.get_children(id)[2..].to_vec(),
            _ => self.get_children(id).to_vec(),
        };
        let mut child_sizes = Vec::new();
        for &child_id in &children {
            let size = self.measure_and_layout(child_id, font_atlas);
            child_sizes.push(size);
        }

        let (width, height) = match widget_type {
            "HStack" | "List" => {
                // HStack和Horizontal List使用相同的布局逻辑
                let is_horizontal = if widget_type == "List" {
                    self.nodes
                        .get(&id)
                        .and_then(|n| n.widget.as_any().downcast_ref::<crate::widgets::List>())
                        .map(|l| l.orientation == crate::widgets::list::ListOrientation::Horizontal)
                        .unwrap_or(true)
                } else {
                    true
                };

                let (spacing, padding) = if widget_type == "HStack" {
                    self.nodes
                        .get(&id)
                        .and_then(|n| {
                            n.widget
                                .as_any()
                                .downcast_ref::<crate::widgets::HStack>()
                                .map(|hstack| (hstack.spacing, hstack.padding))
                        })
                        .unwrap_or((8.0, crate::types::EdgeInsets::zero()))
                } else {
                    self.nodes
                        .get(&id)
                        .and_then(|n| n.widget.as_any().downcast_ref::<crate::widgets::List>())
                        .map(|l| (l.spacing, crate::types::EdgeInsets::zero()))
                        .unwrap_or((0.0, crate::types::EdgeInsets::zero()))
                };

                if is_horizontal {
                    let mut total_width: f32 = 0.0;
                    let mut max_height: f32 = 0.0;

                    for (i, (w, h)) in child_sizes.iter().enumerate() {
                        total_width += w;
                        max_height = max_height.max(*h);
                        if i < children.len() - 1 {
                            total_width += spacing;
                        }
                    }

                    total_width += padding.left + padding.right;
                    max_height += padding.top + padding.bottom;

                    (total_width, max_height)
                } else {
                    // Vertical List
                    let mut max_width: f32 = 0.0;
                    let mut total_height: f32 = 0.0;

                    for (i, (w, h)) in child_sizes.iter().enumerate() {
                        max_width = max_width.max(*w);
                        total_height += h;
                        if i < children.len() - 1 {
                            total_height += spacing;
                        }
                    }

                    max_width += padding.left + padding.right;
                    total_height += padding.top + padding.bottom;

                    (max_width, total_height)
                }
            }
            "VStack" => {
                let mut max_width: f32 = 0.0;
                let mut total_height: f32 = 0.0;
                let (spacing, padding) = self
                    .nodes
                    .get(&id)
                    .and_then(|n| {
                        n.widget
                            .as_any()
                            .downcast_ref::<crate::widgets::VStack>()
                            .map(|vstack| (vstack.spacing, vstack.padding))
                    })
                    .unwrap_or((8.0, crate::types::EdgeInsets::zero()));

                for (i, (w, h)) in child_sizes.iter().enumerate() {
                    max_width = max_width.max(*w);
                    total_height += h;
                    if i < children.len() - 1 {
                        total_height += spacing;
                    }
                }

                max_width += padding.left + padding.right;
                total_height += padding.top + padding.bottom;

                (max_width, total_height)
            }
            "SplitView" => {
                // SplitView is self-measured: returns its own layout dimensions
                if let Some(node) = self.nodes.get_mut(&id) {
                    node.widget.as_mut().measure(font_atlas)
                } else {
                    (0.0, 0.0)
                }
            }
            _ => {
                if let Some(node) = self.nodes.get_mut(&id) {
                    node.widget.as_mut().measure(font_atlas)
                } else {
                    (0.0, 0.0)
                }
            }
        };

        if let Some(node) = self.nodes.get_mut(&id) {
            let current_layout = *node.widget.layout();
            // HStack and VStack auto-size from children every frame (children sizes can change)
            // SplitView is parent-allocated — its size comes from the parent
            // Dialog is NOT parent-allocated — it auto-sizes from content and centers on screen
            // Other widgets auto-size only on first frame (when width/height == 0)
            let auto_size_from_children = widget_type == "HStack" || widget_type == "VStack";
            let is_parent_allocated = widget_type == "SplitView";
            // Dialog auto-sizes from content (layout_dialog_children handles sizing + centering)
            let should_auto_size = auto_size_from_children
                || (!is_parent_allocated
                    && widget_type != "Dialog"
                    && (current_layout.width == 0.0 || current_layout.height == 0.0));
            if should_auto_size {
                node.widget.set_layout(crate::layout::Layout::new(
                    current_layout.x,
                    current_layout.y,
                    width,
                    height,
                ));
            }
        }

        match widget_type {
            "HStack" => {
                self.layout_hstack_children(id, &children, &child_sizes);
            }
            "VStack" => {
                self.layout_vstack_children(id, &children, &child_sizes);
            }
            "List" => {
                self.layout_list_children(id, &children, &child_sizes);
            }
            "TreeView" => {
                self.layout_tree_view_children(id);
            }
            "Dialog" => {
                self.layout_dialog_children(id, font_atlas);
            }
            "SplitView" => {
                self.layout_split_view_children(id, font_atlas);
            }
            "Panel" => {
                self.layout_panel_children(id, font_atlas);
            }
            "TabWidget" => {
                self.layout_tab_widget_children(id, font_atlas);
            }
            "ScrollView" => {
                // 未指定高度的网格或树仍需填满视口，普通命令行保留自身高度。
                let viewport_height = self.nodes[&id].widget.layout().height;
                for (&child_id, (_, h)) in children.iter().zip(&mut child_sizes) {
                    if *h == 0.0
                        && self.get_widget(child_id).is_some_and(|w| {
                            w.flags().visible && matches!(w.widget_type(), "GridView" | "TreeView")
                        })
                    {
                        *h = viewport_height;
                    }
                }
                self.layout_scroll_view_children(id, &children, &child_sizes, font_atlas);
            }
            _ => {}
        }

        let final_layout = self
            .nodes
            .get(&id)
            .map(|n| n.widget.layout())
            .map(|l| (l.width, l.height))
            .unwrap_or((width, height));

        final_layout
    }

    fn layout_hstack_children(
        &mut self,
        parent_id: WidgetId,
        children: &[WidgetId],
        child_sizes: &[(f32, f32)],
    ) {
        let (spacing, padding) = self
            .nodes
            .get(&parent_id)
            .and_then(|n| {
                n.widget
                    .as_any()
                    .downcast_ref::<crate::widgets::HStack>()
                    .map(|hstack| (hstack.spacing, hstack.padding))
            })
            .unwrap_or((8.0, crate::types::EdgeInsets::zero()));

        let parent_width = self
            .nodes
            .get(&parent_id)
            .map(|n| n.widget.layout().width)
            .unwrap_or(0.0);
        let parent_height = self
            .nodes
            .get(&parent_id)
            .map(|n| n.widget.layout().height)
            .unwrap_or(0.0);

        let content_width = parent_width - padding.left - padding.right;
        let content_height = parent_height - padding.top - padding.bottom;

        // Collect flex_expand flags
        let flex_flags: Vec<bool> = children
            .iter()
            .map(|&child_id| {
                self.nodes
                    .get(&child_id)
                    .map(|n| n.widget.flags().flex_expand)
                    .unwrap_or(false)
            })
            .collect();
        let cross_flags: Vec<bool> = children
            .iter()
            .map(|&child_id| {
                self.nodes
                    .get(&child_id)
                    .map(|n| n.widget.flags().cross_axis_fill)
                    .unwrap_or(false)
            })
            .collect();

        // Calculate fixed children total width + spacing
        let flex_count = flex_flags.iter().filter(|&f| *f).count();
        let mut fixed_total: f32 = 0.0;
        for (i, (w, _)) in child_sizes.iter().enumerate() {
            if !flex_flags[i] {
                fixed_total += *w;
                if i < children.len() - 1 {
                    fixed_total += spacing;
                }
            }
        }
        // flex children also need spacing between them and fixed children
        if flex_count > 0 && children.len() > 1 {
            // total spacing = (children.len() - 1) * spacing, already accounted in fixed_total for non-flex gaps
            // add spacing for flex children positions
            let total_spacing = (children.len() - 1) as f32 * spacing;
            let remaining = content_width - fixed_total - total_spacing;
            let flex_extra = if flex_count > 0 {
                remaining / flex_count as f32
            } else {
                0.0
            };

            let mut current_x = padding.left;
            for (i, &child_id) in children.iter().enumerate() {
                let (w, h) = child_sizes[i];
                let child_width = if flex_flags[i] { w + flex_extra } else { w };
                let child_height = if cross_flags[i] { content_height } else { h };

                if let Some(node) = self.nodes.get_mut(&child_id) {
                    node.widget.set_layout(crate::layout::Layout::new(
                        current_x,
                        padding.top,
                        child_width,
                        child_height,
                    ));
                }

                current_x += child_width + spacing;
            }
        } else {
            // No flex children — use original logic
            let mut current_x = padding.left;
            for (i, &child_id) in children.iter().enumerate() {
                let (w, h) = child_sizes[i];
                let child_height = if cross_flags[i] { content_height } else { h };

                // Skip effectively hidden children (zero-size) — they don't occupy layout space
                if w == 0.0 && h == 0.0 {
                    if let Some(node) = self.nodes.get_mut(&child_id) {
                        node.widget.set_layout(crate::layout::Layout::new(
                            current_x,
                            padding.top,
                            0.0,
                            0.0,
                        ));
                    }
                    continue;
                }

                if let Some(node) = self.nodes.get_mut(&child_id) {
                    let child_layout = *node.widget.layout();
                    node.widget.set_layout(crate::layout::Layout::new(
                        current_x,
                        padding.top,
                        w.max(child_layout.width),
                        child_height,
                    ));
                }

                current_x += w + spacing;
            }
        }
    }

    fn layout_vstack_children(
        &mut self,
        parent_id: WidgetId,
        children: &[WidgetId],
        child_sizes: &[(f32, f32)],
    ) {
        let (spacing, padding) = self
            .nodes
            .get(&parent_id)
            .and_then(|n| {
                n.widget
                    .as_any()
                    .downcast_ref::<crate::widgets::VStack>()
                    .map(|vstack| (vstack.spacing, vstack.padding))
            })
            .unwrap_or((8.0, crate::types::EdgeInsets::zero()));

        let parent_width = self
            .nodes
            .get(&parent_id)
            .map(|n| n.widget.layout().width)
            .unwrap_or(0.0);
        let parent_height = self
            .nodes
            .get(&parent_id)
            .map(|n| n.widget.layout().height)
            .unwrap_or(0.0);

        let content_width = parent_width - padding.left - padding.right;
        let content_height = parent_height - padding.top - padding.bottom;

        // Collect flex_expand and cross_axis_fill flags
        let flex_flags: Vec<bool> = children
            .iter()
            .map(|&child_id| {
                self.nodes
                    .get(&child_id)
                    .map(|n| n.widget.flags().flex_expand)
                    .unwrap_or(false)
            })
            .collect();
        let cross_flags: Vec<bool> = children
            .iter()
            .map(|&child_id| {
                self.nodes
                    .get(&child_id)
                    .map(|n| n.widget.flags().cross_axis_fill)
                    .unwrap_or(false)
            })
            .collect();

        let flex_count = flex_flags.iter().filter(|&f| *f).count();

        if flex_count > 0 {
            // Calculate remaining space for flex_expand children
            let mut fixed_total: f32 = 0.0;
            for (i, (_, h)) in child_sizes.iter().enumerate() {
                if !flex_flags[i] {
                    fixed_total += *h;
                    if i < children.len() - 1 {
                        fixed_total += spacing;
                    }
                }
            }
            let total_spacing = (children.len() - 1) as f32 * spacing;
            let remaining = content_height - fixed_total - total_spacing;
            let flex_extra = remaining / flex_count as f32;

            let mut current_y = padding.top;
            for (i, &child_id) in children.iter().enumerate() {
                let (w, h) = child_sizes[i];
                let child_width = if cross_flags[i] { content_width } else { w };
                let child_height = if flex_flags[i] { h + flex_extra } else { h };

                if let Some(node) = self.nodes.get_mut(&child_id) {
                    node.widget.set_layout(crate::layout::Layout::new(
                        padding.left,
                        current_y,
                        child_width,
                        child_height,
                    ));
                }

                current_y += child_height + spacing;
            }
        } else {
            // No flex children — use original logic with cross_axis_fill support
            let mut current_y = padding.top;
            for (i, &child_id) in children.iter().enumerate() {
                let (w, h) = child_sizes[i];
                let child_width = if cross_flags[i] { content_width } else { w };

                if let Some(node) = self.nodes.get_mut(&child_id) {
                    let child_layout = *node.widget.layout();
                    node.widget.set_layout(crate::layout::Layout::new(
                        padding.left,
                        current_y,
                        child_width.max(child_layout.width),
                        h.max(child_layout.height),
                    ));
                }

                current_y += h + spacing;
            }
        }
    }

    fn layout_list_children(
        &mut self,
        parent_id: WidgetId,
        children: &[WidgetId],
        child_sizes: &[(f32, f32)],
    ) {
        let list_info = self
            .nodes
            .get(&parent_id)
            .and_then(|n| n.widget.as_any().downcast_ref::<crate::widgets::List>())
            .map(|l| (l.spacing, l.orientation))
            .unwrap_or((0.0, crate::widgets::list::ListOrientation::Horizontal));

        let spacing = list_info.0;
        let is_horizontal = list_info.1 == crate::widgets::list::ListOrientation::Horizontal;

        if is_horizontal {
            let mut current_x = 0.0;

            for (i, &child_id) in children.iter().enumerate() {
                let (w, h) = child_sizes[i];

                if let Some(node) = self.nodes.get_mut(&child_id) {
                    let child_layout = *node.widget.layout();

                    node.widget.set_layout(crate::layout::Layout::new(
                        current_x,
                        child_layout.y,
                        w.max(child_layout.width),
                        h.max(child_layout.height),
                    ));
                }

                current_x += w + spacing;
            }
        } else {
            let mut current_y = 0.0;

            for (i, &child_id) in children.iter().enumerate() {
                let (w, h) = child_sizes[i];

                if let Some(node) = self.nodes.get_mut(&child_id) {
                    let child_layout = *node.widget.layout();

                    node.widget.set_layout(crate::layout::Layout::new(
                        child_layout.x,
                        current_y,
                        w.max(child_layout.width),
                        h.max(child_layout.height),
                    ));
                }

                current_y += h + spacing;
            }
        }
    }

    fn layout_tree_view_children(&mut self, id: WidgetId) {
        use crate::widgets::TreeView;
        if let Some(view) = self
            .get_widget_mut(id)
            .and_then(|w| w.as_any_mut().downcast_mut::<TreeView>())
        {
            let rows = view.rows();
            TreeView::apply_rows(self, rows);
        }
    }

    fn layout_split_view_children(
        &mut self,
        id: WidgetId,
        font_atlas: &crate::font_atlas::FontAtlas,
    ) {
        let Some(split) = self
            .get_widget(id)
            .and_then(|widget| widget.as_any().downcast_ref::<crate::widgets::SplitView>())
        else {
            return;
        };
        let panes = split.panes();
        let &[first, second, ..] = self.get_children(id) else {
            return;
        };
        for (child, layout) in [first, second].into_iter().zip(panes) {
            if let Some(node) = self.nodes.get_mut(&child) {
                node.widget.set_layout(layout);
                self.measure_and_layout(child, font_atlas);
            }
        }
    }

    /// Propagate Panel size to child containers (SplitView, Dialog, TabWidget, ScrollView)
    /// that should fill the Panel. These containers must always match the Panel's
    /// dimensions (minus position offset), not just on initial creation (0×0).
    /// This is critical for SplitView drag: when the divider moves, child Panels
    /// get new sizes and their content containers must re-fill immediately.
    fn layout_panel_children(&mut self, id: WidgetId, font_atlas: &crate::font_atlas::FontAtlas) {
        let panel_layout = {
            if let Some(node) = self.nodes.get(&id) {
                *node.widget.layout()
            } else {
                return;
            }
        };

        let children = self.get_children(id).to_vec();
        let mut needs_remeasure = false;

        for &child_id in &children {
            let child_type = self
                .nodes
                .get(&child_id)
                .map(|n| n.widget.widget_type())
                .unwrap_or("");
            if child_type == "PreviewWindow" {
                if let Some(preview) = self.get_widget_mut(child_id).and_then(|widget| {
                    widget
                        .as_any_mut()
                        .downcast_mut::<crate::widgets::PreviewWindow>()
                }) {
                    preview.fit_panel(panel_layout);
                }
                continue;
            }
            if panel_layout.width <= 0.0 || panel_layout.height <= 0.0 {
                continue;
            }
            if child_type == "SplitView" {
                // SplitView that fills the Panel: always sync size to Panel dimensions.
                // SplitView is a parent-allocated container — its size must track the Panel
                // even after initial creation, so drag-resize works correctly.
                // Dialog is NOT parent-allocated — it should auto-size from content and
                // center on screen, not fill the Panel.
                if let Some(node) = self.nodes.get_mut(&child_id) {
                    let child_layout = *node.widget.layout();
                    // Compute the fill dimensions: if at (0,0) fill the whole Panel;
                    // otherwise fill remaining space from the child's offset position
                    let fill_width = panel_layout.width - child_layout.x;
                    let fill_height = panel_layout.height - child_layout.y;
                    let needs_update =
                        child_layout.width != fill_width || child_layout.height != fill_height;
                    if needs_update && fill_width > 0.0 && fill_height > 0.0 {
                        node.widget.set_layout(crate::layout::Layout::new(
                            child_layout.x,
                            child_layout.y,
                            fill_width,
                            fill_height,
                        ));
                        needs_remeasure = true;
                    }
                }
            } else if child_type == "TextEdit" && children.len() == 1 {
                // A document filling a split pane keeps its symmetric inset.
                if let Some(node) = self.nodes.get_mut(&child_id) {
                    let mut area = *node.widget.layout();
                    let width = (panel_layout.width - 2. * area.x).max(1.);
                    let height = (panel_layout.height - 2. * area.y).max(1.);
                    if area.width != width || area.height != height {
                        area.width = width;
                        area.height = height;
                        node.widget.set_layout(area);
                        needs_remeasure = true;
                    }
                }
            } else if child_type == "TabWidget"
                || child_type == "ScrollView"
                || child_type == "TreeView"
                || child_type == "GridView"
            {
                // Content containers: always fill remaining space within the Panel.
                // TreeView now lives in its own Panel (inside SplitView), so it can safely
                // fill both width and height without overlapping other widgets.
                // These widgets display content that should scale with available space,
                // not just when initially created (0×0). On SplitView drag the Panel
                // changes size but these containers must re-fill to avoid invisible
                // or un-clickable regions outside the old bounds.
                // Clamp to a minimum of one pixel to avoid stale container bounds.
                if let Some(node) = self.nodes.get_mut(&child_id) {
                    let child_layout = *node.widget.layout();
                    let fill_width = f32::max(1.0, panel_layout.width - child_layout.x);
                    let fill_height = f32::max(1.0, panel_layout.height - child_layout.y);
                    let needs_update =
                        child_layout.width != fill_width || child_layout.height != fill_height;
                    if needs_update {
                        node.widget.set_layout(crate::layout::Layout::new(
                            child_layout.x,
                            child_layout.y,
                            fill_width,
                            fill_height,
                        ));
                        needs_remeasure = true;
                    }
                }
            } else if let Some(node) = self.nodes.get_mut(&child_id) {
                // Panel 中显式请求横向填充的控件保持左右等距，高度仍由自身决定。
                if node.widget.flags().cross_axis_fill {
                    let mut r = *node.widget.layout();
                    let width = (panel_layout.width - 2.0 * r.x).max(1.0);
                    if r.width != width {
                        r.width = width;
                        node.widget.set_layout(r);
                        needs_remeasure = true;
                    }
                }
            }
        }

        if needs_remeasure {
            for &child_id in &children {
                self.measure_and_layout(child_id, font_atlas);
            }
        }
    }

    fn layout_tab_widget_children(
        &mut self,
        id: WidgetId,
        font_atlas: &crate::font_atlas::FontAtlas,
    ) {
        let Some(tabs) = self
            .get_widget(id)
            .and_then(|widget| widget.as_any().downcast_ref::<crate::widgets::TabWidget>())
        else {
            return;
        };
        let Some(child) = tabs.active_content() else {
            return;
        };
        let r = tabs.get_content_area();
        if self.get_parent(child) == Some(id) {
            if let Some(node) = self.nodes.get_mut(&child) {
                node.widget
                    .set_layout(crate::layout::Layout::new(r.x, r.y, r.width, r.height));
                self.measure_and_layout(child, font_atlas);
            }
        }
    }

    fn layout_scroll_view_children(
        &mut self,
        id: WidgetId,
        children: &[WidgetId],
        child_sizes: &[(f32, f32)],
        font_atlas: &FontAtlas,
    ) {
        // 空视口允许宿主通过 FFI 指定虚拟内容尺寸。
        if children.is_empty() {
            return;
        }
        let Some(scroll) = self
            .get_widget_mut(id)
            .and_then(|w| w.as_any_mut().downcast_mut::<crate::widgets::ScrollView>())
        else {
            return;
        };

        // 复用首轮测量值。隐藏项的高度为 0，先收紧滚动范围再定位，
        // 避免命令面板筛选后第一帧仍按旧偏移绘制。
        let height = child_sizes.iter().map(|size| size.1).sum();
        let width = child_sizes
            .iter()
            .map(|size| size.0)
            .fold(scroll.layout().width, f32::max);
        scroll.set_content_size(width, height);
        let viewport_width = scroll.viewport_width();
        let mut y = -scroll.get_scroll_offset_y();

        for (&child_id, &(_, h)) in children.iter().zip(child_sizes) {
            let Some(child) = self.get_widget_mut(child_id) else {
                continue;
            };
            if !child.flags().visible {
                continue;
            }
            let width_changed = child.layout().width != viewport_width;
            child.set_layout(crate::layout::Layout::new(0.0, y, viewport_width, h));
            y += h;
            // 横纵栈按内容自动测量，重复测量会将其宽度改回自然宽度。
            // 其余容器需要在视口变窄时重新分配子项尺寸。
            if width_changed
                && !matches!(child.widget_type(), "HStack" | "VStack")
                && !self.get_children(child_id).is_empty()
            {
                self.measure_and_layout(child_id, font_atlas);
            }
        }
    }

    fn layout_dialog_children(&mut self, id: WidgetId, font_atlas: &crate::font_atlas::FontAtlas) {
        // Get Dialog properties: content_id, title_bar_height, button_height, content_scale, content_padding
        let dialog_info = {
            if let Some(node) = self.nodes.get(&id) {
                if let Some(dialog) = node
                    .widget
                    .as_any()
                    .downcast_ref::<crate::widgets::Dialog>()
                {
                    (
                        dialog.content_id,
                        dialog.title_bar_height,
                        dialog.button_height,
                        dialog.content_scale,
                        dialog.content_padding,
                        *dialog.layout(),
                    )
                } else {
                    return;
                }
            } else {
                return;
            }
        };

        let (
            content_id,
            title_bar_height,
            button_height,
            content_scale,
            content_padding,
            dialog_layout,
        ) = dialog_info;
        let title_height = title_bar_height * content_scale;
        let button_area_height = (button_height + 10.) * content_scale;
        let content_padding = content_padding * content_scale;

        // Measure content children to compute required height for auto-sizing
        // Use measure() only (not measure_and_layout) to avoid recursive layout_dialog_children
        if let Some(content_widget_id) = content_id {
            let content_children = self.get_children(content_widget_id).to_vec();
            let mut child_sizes = Vec::new();
            for &child_id in &content_children {
                let size = self
                    .nodes
                    .get(&child_id)
                    .map(|n| n.widget.as_ref().measure(font_atlas))
                    .unwrap_or((0.0, 0.0));
                child_sizes.push(size);
            }

            // Compute required content height from children + spacing + padding
            let (spacing, padding) = self
                .nodes
                .get(&content_widget_id)
                .and_then(|n| {
                    if let Some(vstack) = n.widget.as_any().downcast_ref::<crate::widgets::VStack>()
                    {
                        Some((vstack.spacing, vstack.padding))
                    } else {
                        n.widget
                            .as_any()
                            .downcast_ref::<crate::widgets::HStack>()
                            .map(|hstack| (hstack.spacing, hstack.padding))
                    }
                })
                .unwrap_or((8.0, crate::types::EdgeInsets::zero()));

            let children_total_height: f32 = child_sizes.iter().map(|(_, h)| *h).sum();
            let spacing_total = if content_children.len() > 1 {
                spacing * (content_children.len() - 1) as f32
            } else {
                0.0
            };
            let required_content_height =
                children_total_height + spacing_total + padding.top + padding.bottom;

            // content positioned with padding inside Dialog
            let content_y = title_height + content_padding;
            let content_x = content_padding;
            let content_width = dialog_layout.width - content_padding * 2.0;

            // Auto-size: if dialog is too small for content, expand it (all logical values)
            let min_dialog_height =
                required_content_height + title_height + button_area_height + content_padding * 2.0;
            let dialog_height = if dialog_layout.height < min_dialog_height {
                min_dialog_height
            } else {
                dialog_layout.height
            };

            let content_height =
                dialog_height - title_height - button_area_height - content_padding * 2.0;

            if content_height <= 0.0 {
                return;
            }

            // Floating panels retain their explicit position. Modals recenter
            // in the physical framebuffer even when only the window has resized.
            let mut layout = dialog_layout;
            layout.height = dialog_height;
            if self.get_widget_layer(id) == RenderLayer::Overlay {
                let (w, h) = crate::signals::ui_get_screen_size();
                layout.x = ((w - layout.width) * 0.5).max(0.);
                layout.y = ((h - layout.height) * 0.5).max(0.);
            }
            if let Some(node) = self.nodes.get_mut(&id) {
                if layout.x != dialog_layout.x
                    || layout.y != dialog_layout.y
                    || layout.height != dialog_layout.height
                {
                    node.widget.set_layout(layout);
                }
            }

            // Position the content widget inside the content_rect area (with padding)
            if let Some(node) = self.nodes.get_mut(&content_widget_id) {
                node.widget.set_layout(crate::layout::Layout::new(
                    content_x,
                    content_y,
                    content_width,
                    content_height,
                ));
            }

            // Layout content children (VStack/HStack specific layout)
            let content_type = self
                .nodes
                .get(&content_widget_id)
                .map(|n| n.widget.widget_type())
                .unwrap_or("");

            match content_type {
                "VStack" => {
                    self.layout_vstack_children(content_widget_id, &content_children, &child_sizes);
                }
                "HStack" => {
                    self.layout_hstack_children(content_widget_id, &content_children, &child_sizes);
                }
                _ => {}
            }
        }
    }

    pub fn generate_render_data(&mut self, font_atlas: &FontAtlas) -> Vec<RenderData> {
        self.render_at(font_atlas, std::time::Instant::now())
    }

    /// Whether an interaction is still settling. Event-driven hosts can sleep otherwise.
    pub fn needs_redraw(&self) -> bool {
        self.animating
    }

    pub fn render_at(
        &mut self,
        font_atlas: &FontAtlas,
        now: std::time::Instant,
    ) -> Vec<RenderData> {
        self.animating = false;
        self.frame_time = (self.motion_mode == luma_ui::MotionMode::Expressive).then_some(now);
        let mut render_data = Vec::new();

        if let Some(root_id) = self.root {
            self.generate_render_data_recursive(
                root_id,
                0.0,
                0.0,
                &mut render_data,
                font_atlas,
                None,
            );
        }

        render_data
    }

    fn generate_render_data_recursive(
        &mut self,
        id: WidgetId,
        parent_abs_x: f32,
        parent_abs_y: f32,
        render_data: &mut Vec<RenderData>,
        font_atlas: &FontAtlas,
        parent_clip: Option<Rect>,
    ) {
        if self
            .get_widget(id)
            .is_some_and(|w| w.widget_type() == "PreviewWindow")
            && self.preview_bounds(id).is_none()
        {
            return;
        }
        let Some(node) = self.nodes.get_mut(&id) else {
            return;
        };
        let widget = node.widget.as_mut();
        if !widget.flags().visible
            || widget
                .as_any()
                .downcast_ref::<crate::Dialog>()
                .is_some_and(|dialog| !dialog.is_visible())
        {
            return;
        }
        // A dropdown can extend outside its scroll pane. Restore the pane's
        // clip before rendering siblings, including nested scroll containers.
        let popup = widget
            .as_any()
            .downcast_ref::<crate::Dropdown>()
            .is_some_and(|d| d.is_open());
        let layout = *widget.layout();
        let abs_x = parent_abs_x + layout.x;
        let abs_y = parent_abs_y + layout.y;
        let layer = if popup {
            RenderLayer::Popup
        } else {
            node.layer
        };
        let mut canvas = Canvas::with_font_atlas(font_atlas, 0);
        if popup && parent_clip.is_some() {
            canvas.clear_clip();
        }
        if widget.as_any().is::<crate::Dialog>() {
            let (w, h) = crate::signals::ui_get_screen_size();
            canvas.draw_rect(
                Rect::new(-abs_x, -abs_y, w, h),
                &crate::Style::new().with_background(crate::theme::colors().overlay),
            );
        }
        canvas.frame_time = self.frame_time;
        widget.draw(&mut canvas);
        self.animating |= canvas.animating;
        let mut commands = canvas.into_commands();
        for cmd in &mut commands {
            Self::offset_draw_command(cmd, abs_x, abs_y, if popup { None } else { parent_clip });
        }
        if let Some(clip) = parent_clip.filter(|_| popup) {
            commands.push(DrawCommand::ClipRect { rect: clip });
        }
        render_data.push(RenderData {
            draw_commands: commands,
            bounds: Rect::new(abs_x, abs_y, layout.width, layout.height),
            z_index: 0,
            layer,
            widget_id: id.id,
        });
        let Some(node) = self.nodes.get(&id) else {
            return;
        };
        let layout = *node.widget.layout();
        let abs_x = parent_abs_x + layout.x;
        let abs_y = parent_abs_y + layout.y;
        let viewport = Self::viewport_width(node.widget.as_ref());
        let new_parent_clip = if let Some(width) = viewport {
            let clip =
                Self::intersect_clip(Rect::new(abs_x, abs_y, width, layout.height), parent_clip);
            render_data.push(RenderData {
                draw_commands: vec![DrawCommand::ClipRect { rect: clip }],
                bounds: clip,
                z_index: 0,
                layer: node.layer,
                widget_id: id.id,
            });
            Some(clip)
        } else {
            parent_clip
        };

        let children = self.visible_children(id);

        // 滚动偏移已写入子节点布局，渲染和命中共用同一组坐标。
        for child in children {
            self.generate_render_data_recursive(
                child,
                abs_x,
                abs_y,
                render_data,
                font_atlas,
                new_parent_clip,
            );
        }

        if viewport.is_some() {
            render_data.push(RenderData {
                draw_commands: vec![Self::restore_clip(parent_clip)],
                bounds: Rect::new(abs_x, abs_y, layout.width, layout.height),
                z_index: 0,
                layer: self.nodes.get(&id).map(|n| n.layer).unwrap_or_default(),
                widget_id: id.id,
            });
        }
    }

    // Vulkan 每次设置裁剪框都会覆盖前一个框。子控件（如资产网格）
    // 只允许收窄可见区域，结束自身裁剪时恢复外层视口。
    fn intersect_clip(rect: Rect, parent: Option<Rect>) -> Rect {
        let x = rect.x.max(parent.map_or(0.0, |p| p.x));
        let y = rect.y.max(parent.map_or(0.0, |p| p.y));
        let right = (rect.x + rect.width).min(parent.map_or(f32::INFINITY, |p| p.x + p.width));
        let bottom = (rect.y + rect.height).min(parent.map_or(f32::INFINITY, |p| p.y + p.height));
        Rect::new(x, y, (right - x).max(0.0), (bottom - y).max(0.0))
    }

    fn restore_clip(parent: Option<Rect>) -> DrawCommand {
        parent.map_or(DrawCommand::ClearClip, |rect| DrawCommand::ClipRect {
            rect,
        })
    }

    fn offset_draw_command(cmd: &mut DrawCommand, dx: f32, dy: f32, parent: Option<Rect>) {
        let shift = |pt: &mut Point| {
            pt.x += dx;
            pt.y += dy;
        };
        match cmd {
            DrawCommand::Rect { bounds, .. }
            | DrawCommand::Text { bounds, .. }
            | DrawCommand::Image { bounds, .. }
            | DrawCommand::RectOutline { bounds, .. } => shift(bounds),
            DrawCommand::Line { start, end, .. } => {
                shift(start);
                shift(end);
            }
            DrawCommand::Triangle { p1, p2, p3, .. } => {
                shift(p1);
                shift(p2);
                shift(p3);
            }
            DrawCommand::Shadow { bounds, .. } => {
                bounds.x += dx;
                bounds.y += dy;
            }
            DrawCommand::ClipRect { rect } => {
                rect.x += dx;
                rect.y += dy;
                *rect = Self::intersect_clip(*rect, parent);
            }
            DrawCommand::ClearClip => *cmd = Self::restore_clip(parent),
            DrawCommand::SetTransform { .. } | DrawCommand::ResetTransform => {}
        }
    }

    pub fn debug_print_tree(&self) {
        if let Some(root) = self.root {
            self.print_node(root, 0);
        }
    }

    fn print_node(&self, id: WidgetId, depth: usize) {
        let indent = "  ".repeat(depth);
        if let Some(node) = self.nodes.get(&id) {
            let layout = node.widget.layout();
            let widget_type = node.widget.widget_type();
            let layer = node.layer;
            eprintln!(
                "{}[{}] id={} pos=({:.0},{:.0}) size=({:.0},{:.0}) layer={}",
                indent,
                widget_type,
                id.id,
                layout.x,
                layout.y,
                layout.width,
                layout.height,
                layer as i32
            );

            if let Some(children) = self.children_map.get(&id) {
                for &child_id in children {
                    self.print_node(child_id, depth + 1);
                }
            }
        } else {
            eprintln!("{}[UNKNOWN] id={}", indent, id.id);
        }
    }

    pub fn root(&self) -> Option<WidgetId> {
        self.root
    }

    pub fn dump_node_to_string(&self, id: WidgetId, depth: usize, output: &mut String) {
        let indent = "  ".repeat(depth);
        if let Some(node) = self.nodes.get(&id) {
            let layout = node.widget.layout();
            let widget_type = node.widget.widget_type();
            let layer = node.layer;
            output.push_str(&format!(
                "{}[{}] id={} pos=({:.0},{:.0}) size=({:.0},{:.0}) layer={}\n",
                indent,
                widget_type,
                id.id,
                layout.x,
                layout.y,
                layout.width,
                layout.height,
                layer as i32
            ));
            if let Some(children) = self.children_map.get(&id) {
                for &child_id in children {
                    self.dump_node_to_string(child_id, depth + 1, output);
                }
            }
        }
    }
}

impl Default for WidgetTree {
    fn default() -> Self {
        Self::new()
    }
}

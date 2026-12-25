use crate::{
    Canvas, Color, Event, EventData, EventResult, EventType, Layout, Point, Rect, Style, Widget,
    WidgetFlags, WidgetId, WidgetState,
};

use luma_ui::viewport::{ScaleMode, Viewport};

pub struct PreviewWindow {
    id: WidgetId,
    parent: Option<WidgetId>,
    children: Vec<WidgetId>,
    layout: Layout,
    style: Style,
    state: WidgetState,
    texture_id: u64,
    aspect: Option<[u32; 2]>,
    selected: bool,
    edit_mode: bool, // true=Editing(橙色边框), false=Running(蓝色边框)
    flags: WidgetFlags,
}

impl PreviewWindow {
    pub fn new(texture_id: u64) -> Self {
        Self {
            id: WidgetId::new(),
            parent: None,
            children: Vec::new(),
            layout: Layout::new(0.0, 0.0, 0.0, 0.0),
            style: Style::default(),
            state: WidgetState::Normal,
            texture_id,
            aspect: None,
            selected: false,
            edit_mode: true, // 默认Editing模式
            flags: WidgetFlags::default(),
        }
    }

    pub fn set_layout(&mut self, layout: Layout) {
        self.layout = layout;
        self.flags.dirty_layout = true;
        self.flags.dirty_render = true;
    }

    /// 脚本 ABI 的画幅编号。0 跟随容器，未知编号保持当前画幅。
    pub fn set_aspect_mode(&mut self, mode: u32) -> bool {
        self.aspect = match mode {
            0 => None,
            1 => Some([16, 9]),
            2 => Some([4, 3]),
            3 => Some([1, 1]),
            _ => return false,
        };
        self.flags.dirty_render = true;
        true
    }

    /// 编辑器的 Layout 已经是帧缓冲像素，不能再次乘窗口缩放系数。
    pub(crate) fn viewport(&self) -> Viewport {
        let area = crate::luma::bounds(&self.layout, 1.);
        match self.aspect {
            Some(aspect) => Viewport::new(area, aspect, ScaleMode::Fit, 1.),
            None => Viewport::new(area, [1, 1], ScaleMode::Stretch, 1.),
        }
    }

    pub(crate) fn uses_scene_texture(&self) -> bool {
        self.texture_id == 1
    }

    /// 左侧间距也用于右侧和底部，顶部单独为工具栏预留空间。
    pub(crate) fn fit_panel(&mut self, panel: Layout) {
        let mut r = self.layout;
        r.x = r.x.max(0.);
        r.y = r.y.max(0.);
        r.width = (panel.width - r.x * 2.).max(0.);
        r.height = (panel.height - r.y - r.x).max(0.);
        if r.x != self.layout.x
            || r.y != self.layout.y
            || r.width != self.layout.width
            || r.height != self.layout.height
        {
            self.set_layout(r);
        }
    }

    pub fn id(&self) -> WidgetId {
        self.id
    }

    pub fn set_texture_id(&mut self, texture_id: u64) {
        self.texture_id = texture_id;
        self.flags.dirty_render = true;
    }

    pub fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
        self.flags.dirty_render = true;
    }

    pub fn is_selected(&self) -> bool {
        self.selected
    }

    pub fn set_edit_mode(&mut self, edit_mode: bool) {
        self.edit_mode = edit_mode;
        self.flags.dirty_render = true;
    }
}

impl Widget for PreviewWindow {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn parent(&self) -> Option<WidgetId> {
        self.parent
    }

    fn set_parent(&mut self, parent: WidgetId) {
        self.parent = Some(parent);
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
        PreviewWindow::set_layout(self, layout);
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

    fn widget_type(&self) -> &'static str {
        "PreviewWindow"
    }

    fn hit_test(&self, point: Point) -> bool {
        self.viewport().pick([point.x, point.y]).is_some()
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        let view = self.viewport();
        if view.extent.contains(&0) {
            return;
        }
        let rect = |r: luma_ui::Rect| Rect::new(r.x, r.y, r.w, r.h);
        if view.image != view.area {
            canvas.draw_rect(
                rect(view.area),
                &Style::new().with_background(Color::black()),
            );
        }
        let bounds = rect(view.image);
        canvas.draw_image(bounds, self.texture_id, rect(view.uv));

        if self.selected {
            // Editing模式：橙色边框 (1.0, 0.6, 0.3)
            // Running模式：蓝色边框 (0.2, 0.6, 1.0)
            let border_color = if self.edit_mode {
                crate::theme::colors().warning
            } else {
                crate::theme::colors().accent
            };

            let border_style = Style::new()
                .with_background(Color::transparent())
                .with_border(border_color, 1.0, 0.0);
            canvas.draw_rect(bounds, &border_style);
        }
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        if event.target == self.id
            && event.event_type == EventType::TouchBegin
            && self.state != WidgetState::Disabled
            && self.flags.enabled
            && matches!(&event.data, EventData::Touch(p) if self.hit_test(Point::new(p.x,p.y)))
        {
            self.set_selected(true);
            // 点击预览窗时清除InputField焦点 — 互斥关系
            crate::signals::ui_clear_focused_input_field();
            return EventResult::Handled;
        }
        EventResult::Ignored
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
}

impl Default for PreviewWindow {
    fn default() -> Self {
        Self::new(1)
    }
}

use crate::canvas::*;
use crate::event::*;
use crate::layout::*;
use crate::luma::{self, ScaledCanvas};
use crate::signals::*;
use crate::style::*;
use crate::types::*;
use crate::widget::*;
use luma_ui::dock::{Drag, TabAction, Tabs};

pub struct TabWidget {
    id: WidgetId,
    parent_id: WidgetId,
    children: Vec<WidgetId>,
    layout: Layout,
    style: Style,
    state: WidgetState,
    flags: crate::widget::WidgetFlags,
    tabs: Tabs<WidgetId>,
    hovered: Option<usize>,
    content_scale: f32,
    /// 所有tab标题拼接的文本，用于预栅格化字体字形
    all_text: String,
}

impl TabWidget {
    pub fn new() -> Self {
        let mut tabs = Tabs::default();
        // Reserve enough logical space for two CJK glyphs plus the side insets.
        tabs.min_width = 44.;
        Self {
            id: WidgetId::new(),
            parent_id: WidgetId::invalid(),
            children: Vec::new(),
            layout: Layout::new(0.0, 0.0, 300.0, 400.0),
            style: Style::new().with_background(crate::theme::colors().tab_bg),
            state: WidgetState::Normal,
            flags: crate::widget::WidgetFlags::default(),
            tabs,
            hovered: None,
            content_scale: 1.0,
            all_text: String::new(),
        }
    }

    pub fn with_layout(mut self, x: f32, y: f32, width: f32, height: f32) -> Self {
        self.layout = Layout::new(x, y, width, height);
        self
    }

    pub fn add_tab(&mut self, title: &str, content_id: WidgetId, closable: bool) -> usize {
        let index = self.tabs.add(content_id, title, closable);
        self.sync_pages();
        index
    }

    pub fn remove_tab(&mut self, index: usize) {
        if self.tabs.remove(index).is_some() {
            self.sync_pages();
        }
    }

    pub fn set_reorderable(&mut self, enabled: bool) {
        self.tabs.reorderable = enabled;
    }

    pub fn content_ids(&self) -> Vec<WidgetId> {
        self.children.clone()
    }

    pub fn move_tab(&mut self, from: usize, to: usize) {
        if self.tabs.reorder(from, to) {
            self.sync_pages();
        }
    }

    pub(crate) fn transfer_to(
        &mut self,
        destination: &mut Self,
        content_id: WidgetId,
        at: usize,
    ) -> bool {
        if !self
            .tabs
            .transfer_to(&mut destination.tabs, &content_id, at)
        {
            return false;
        }
        self.sync_pages();
        destination.sync_pages();
        true
    }

    // Widget 需要连续的子控件 ID 和字体图集预载文本，顺序以 Luma 的标签为准。
    fn sync_pages(&mut self) {
        self.children.clear();
        self.all_text.clear();
        for tab in self.tabs.items() {
            self.children.push(tab.id);
            self.all_text.push_str(&tab.title);
        }
        self.hovered = None;
        self.invalidate();
    }

    fn invalidate(&mut self) {
        self.flags.dirty_layout = true;
        self.flags.dirty_render = true;
    }

    pub fn set_active(&mut self, index: usize) {
        if self.tabs.select(index) {
            self.invalidate();
        }
    }

    pub fn active_index(&self) -> usize {
        self.tabs.active_index()
    }

    pub(crate) fn active_content(&self) -> Option<WidgetId> {
        self.tabs.active().copied()
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.items().len()
    }

    pub fn get_content_area(&self) -> Rect {
        let s = self.content_scale;
        let r = self.tabs.content(luma::bounds(&self.layout, s));
        Rect::new(r.x * s, r.y * s, r.w * s, r.h * s)
    }

    pub fn set_content_scale(&mut self, scale: f32) {
        if scale.is_finite() && scale > 0. {
            self.content_scale = scale;
            self.invalidate();
        }
    }

    pub fn content_scale(&self) -> f32 {
        self.content_scale
    }

    pub fn tab_bar_height(&self) -> f32 {
        self.tabs.bar_height
    }

    fn apply_action(&mut self, action: TabAction) {
        let widget_id = self.id.id;
        let callback = match action {
            TabAction::Select(index) => {
                self.invalidate();
                PendingCallback::TabSelect { widget_id, index }
            }
            TabAction::Reorder { .. } => {
                self.sync_pages();
                PendingCallback::TabSelect {
                    widget_id,
                    index: self.active_index(),
                }
            }
            TabAction::Close(index) => PendingCallback::TabClose { widget_id, index },
            TabAction::Drop { index, point } => PendingCallback::TabDragEnd {
                widget_id,
                index,
                x: point[0] * self.content_scale,
                y: point[1] * self.content_scale,
                title: self.tabs.items()[index].title.clone(),
            },
        };
        queue_callback(callback);
    }
}

impl Widget for TabWidget {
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
            self.add_tab("", child, false);
        }
    }

    fn remove_child(&mut self, child: WidgetId) {
        if let Some(index) = self.children.iter().position(|&id| id == child) {
            self.remove_tab(index);
        }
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
        if state == WidgetState::Disabled {
            self.tabs
                .handle(luma::bounds(&self.layout, self.content_scale), Drag::Cancel);
        }
        self.state = state;
        self.flags.dirty_render = true;
    }

    fn measure(&self, _font_atlas: &crate::font_atlas::FontAtlas) -> (f32, f32) {
        let w = if self.layout.width > 0.0 {
            self.layout.width
        } else {
            300.0
        };
        let h = if self.layout.height > 0.0 {
            self.layout.height
        } else {
            400.0
        };
        (w, h)
    }

    fn widget_type(&self) -> &'static str {
        "TabWidget"
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn get_text(&self) -> Option<&str> {
        Some(&self.all_text)
    }

    fn flags(&self) -> WidgetFlags {
        self.flags
    }

    fn set_flags(&mut self, flags: WidgetFlags) {
        self.flags = flags;
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        let s = self.content_scale;
        let t = crate::theme::colors();
        let palette = luma_ui::Theme {
            surface: luma::rgb(t.tab_bg),
            soft: luma::rgb(t.tab_active_bg),
            border: luma::rgb(t.hover),
            ..luma::theme()
        };
        self.tabs.paint(
            &mut ScaledCanvas::new(canvas, s),
            luma::bounds(&self.layout, s),
            palette,
            self.hovered,
            |p, r, title, active| {
                let style = TextStyle::new()
                    .with_size(luma_ui::dock::tab_text_size(r) * s)
                    .with_color(if active {
                        t.tab_active_fg
                    } else {
                        t.text_secondary
                    })
                    .with_alignment(TextAlignment {
                        horizontal: HorizontalAlignment::Center,
                        vertical: VerticalAlignment::Center,
                    });
                p.caption(r, title, &style);
            },
        );
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        if self.state == WidgetState::Disabled
            || (event.target.is_valid() && event.target != self.id)
        {
            return EventResult::Ignored;
        }
        let s = self.content_scale;
        let area = luma::bounds(&self.layout, s);
        let drag = match (event.event_type, &event.data) {
            (EventType::TouchBegin, EventData::Touch(p)) => Drag::Press([p.x / s, p.y / s]),
            (EventType::TouchMove, EventData::Touch(p)) => Drag::Move([p.x / s, p.y / s]),
            (EventType::TouchEnd, EventData::Touch(p)) => Drag::Release([p.x / s, p.y / s]),
            (EventType::TouchCancel, _) => Drag::Cancel,
            (EventType::MouseMove | EventType::MouseEnter, EventData::Mouse(p)) => {
                self.hovered = self.tabs.hit(area, [p.x / s, p.y / s]);
                self.flags.dirty_render = true;
                return EventResult::Handled;
            }
            (EventType::MouseLeave, _) => {
                self.hovered = None;
                self.flags.dirty_render = true;
                return EventResult::Handled;
            }
            _ => return EventResult::Ignored,
        };
        let captured = self.tabs.dragging();
        if let Some(action) = self.tabs.handle(area, drag) {
            self.apply_action(action);
        }
        if self.tabs.dragging() {
            self.set_state(WidgetState::Pressed);
            EventResult::Handled
        } else if captured {
            self.set_state(WidgetState::Normal);
            EventResult::Stopped
        } else {
            EventResult::Ignored
        }
    }
}

impl Default for TabWidget {
    fn default() -> Self {
        Self::new()
    }
}

use crate::canvas::*;
use crate::event::*;
use crate::layout::*;
use crate::signals::{queue_callback, PendingCallback};
use crate::style::*;
use crate::types::*;
use crate::widget::*;
use luma_ui::Scrollbars;

pub struct ScrollView {
    id: WidgetId,
    parent_id: WidgetId,
    children: Vec<WidgetId>,
    layout: Layout,
    style: Style,
    state: WidgetState,
    flags: crate::widget::WidgetFlags,
    scroll_offset_y: f32,
    content_height: f32,
    content_width: f32,
    bars: Scrollbars,
    show_v_scrollbar: bool,
    show_h_scrollbar: bool,
    on_scroll: Option<Box<dyn FnMut(f32) + Send + Sync>>,
    content_scale: f32,
}

impl ScrollView {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            id: WidgetId::new(),
            parent_id: WidgetId::invalid(),
            children: Vec::new(),
            layout: Layout::new(0.0, 0.0, width, height),
            style: Style::new().with_background(crate::theme::colors().canvas),
            state: WidgetState::Normal,
            flags: crate::widget::WidgetFlags::default(),
            scroll_offset_y: 0.0,
            content_height: 0.0,
            content_width: 0.0,
            bars: Scrollbars::default(),
            show_v_scrollbar: true,
            show_h_scrollbar: false,
            on_scroll: None,
            content_scale: 1.0,
        }
    }

    pub fn set_scroll_offset_y(&mut self, offset: f32) {
        self.bars.cancel();
        self.scroll_offset_y = offset.clamp(0.0, self.max_scroll_y());
        self.sync_track();
    }

    pub fn get_scroll_offset_y(&self) -> f32 {
        self.scroll_offset_y
    }

    pub fn set_content_size(&mut self, width: f32, height: f32) {
        self.content_width = width;
        self.content_height = height;
        self.sync_track();
    }

    pub fn set_show_scrollbars(&mut self, show_v: bool, show_h: bool) {
        self.show_v_scrollbar = show_v;
        self.show_h_scrollbar = show_h;
        self.sync_track();
    }

    pub fn set_on_scroll(&mut self, callback: Box<dyn FnMut(f32) + Send + Sync>) {
        self.on_scroll = Some(callback);
    }

    pub fn set_content_scale(&mut self, scale: f32) {
        if scale.is_finite() && scale > 0.0 && scale != self.content_scale {
            self.bars.cancel();
            self.content_scale = scale;
            self.sync_track();
        }
    }

    fn max_scroll_y(&self) -> f32 {
        (self.content_height - self.layout.height).max(0.0)
    }

    /// 画布用浮点像素，滚动模型用整数位置。保留 1/64 像素精度，
    /// 仅在拖动时把 Luma 的位置写回，避免普通布局丢失小数部分。
    fn sync_track(&mut self) {
        const UNITS: f32 = 64.0;
        self.flags.dirty_render = true;
        self.flags.dirty_layout = true;
        let max = self.max_scroll_y();
        self.scroll_offset_y = self.scroll_offset_y.min(max);
        let scale = self.content_scale;
        if !self.show_v_scrollbar || max <= 0.0 || self.layout.width < 12.0 * scale {
            self.bars.cancel();
            return;
        }

        // Luma 的命中区向右延伸 4 个逻辑像素，使其刚好落在视口内。
        let mut area = crate::luma::bounds(&self.layout, scale);
        area.w -= 4.0;
        self.bars.begin([0.0, 0.0]);
        let position = self.bars.position(
            area,
            (self.scroll_offset_y * UNITS).round() as usize,
            (self.content_height * UNITS).round() as usize,
            (self.layout.height * UNITS).round() as usize,
        );
        if self.bars.tracks().is_empty() {
            self.bars.cancel();
        } else if self.bars.dragging() {
            self.scroll_offset_y = (position as f32 / UNITS).min(max);
        }
    }

    /// 布局、裁剪和命中使用同一个滚动条边界。
    pub(crate) fn viewport_width(&self) -> f32 {
        self.bars
            .tracks()
            .first()
            .map_or(self.layout.width, |track| track.hit.x * self.content_scale)
    }

    fn notify_scroll(&mut self, previous: f32) {
        if previous == self.scroll_offset_y {
            return;
        }
        queue_callback(PendingCallback::ScrollViewScroll {
            widget_id: self.id.id,
            offset_y: self.scroll_offset_y,
        });
        if let Some(callback) = &mut self.on_scroll {
            callback(self.scroll_offset_y);
        }
    }
}

impl Widget for ScrollView {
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
        if self.layout.width != layout.width || self.layout.height != layout.height {
            self.bars.cancel();
        }
        self.layout = layout;
        self.sync_track();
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
        "ScrollView"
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

    fn draw(&mut self, canvas: &mut Canvas) {
        canvas.draw_rect(
            Rect::new(0.0, 0.0, self.layout.width, self.layout.height),
            &self.style,
        );
        if let Some(track) = self.bars.tracks().first() {
            let pressed = self.bars.dragging();
            let hovered = pressed || self.state == WidgetState::Hovered;
            track.paint(
                &mut crate::luma::ScaledCanvas::new(canvas, self.content_scale),
                crate::luma::theme(),
                u8::from(hovered) as f32,
                u8::from(pressed) as f32,
            );
        }
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        if self.state == WidgetState::Disabled {
            return EventResult::Ignored;
        }
        let previous = self.scroll_offset_y;
        let scale = self.content_scale;
        match (event.event_type, &event.data) {
            (EventType::MouseEnter | EventType::MouseMove, EventData::Mouse(mouse)) => {
                let point = [mouse.x / scale, mouse.y / scale];
                let hovered = self
                    .bars
                    .tracks()
                    .first()
                    .is_some_and(|track| track.hit.contains(point));
                let state = if hovered {
                    WidgetState::Hovered
                } else {
                    WidgetState::Normal
                };
                if self.state != state {
                    self.set_state(state);
                }
                return EventResult::Ignored;
            }
            (EventType::MouseLeave, _) if self.state == WidgetState::Hovered => {
                self.set_state(WidgetState::Normal);
                return EventResult::Ignored;
            }
            (EventType::MouseWheel, EventData::Wheel(wheel)) if self.max_scroll_y() > 0.0 => {
                if !self.bars.dragging() {
                    self.set_scroll_offset_y(previous - wheel.delta_y * 30.0 * scale);
                }
            }
            (EventType::TouchBegin, EventData::Touch(touch)) => {
                if !self.bars.press([touch.x / scale, touch.y / scale]) {
                    return EventResult::Ignored;
                }
                self.sync_track();
            }
            (EventType::TouchMove, EventData::Touch(touch))
                if self.bars.motion(touch.y / scale) =>
            {
                self.sync_track();
            }
            (EventType::TouchEnd | EventType::TouchCancel, _) if self.bars.dragging() => {
                // 自绘后端没有 Luma 的 paint 阶段，释放后须显式清除捕获。
                self.bars.cancel();
                self.sync_track();
            }
            _ => return EventResult::Ignored,
        }
        self.notify_scroll(previous);
        EventResult::Handled
    }
}

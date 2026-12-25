use crate::canvas::*;
use crate::event::*;
use crate::layout::*;
use crate::signals::{queue_callback, PendingCallback};
use crate::style::*;
use crate::types::*;
use crate::widget::*;

use crate::luma::{self, ScaledCanvas};
pub use luma_ui::dock::Axis as SplitOrientation;
use luma_ui::dock::{Drag, Split};

pub struct SplitView {
    id: WidgetId,
    parent_id: WidgetId,
    children: Vec<WidgetId>,
    layout: Layout,
    style: Style,
    state: WidgetState,
    flags: crate::widget::WidgetFlags,
    split: Split,
    on_ratio_change: Option<Box<dyn FnMut(f32) + Send + Sync>>,
    pub content_scale: f32,
}

impl SplitView {
    pub fn new(width: f32, height: f32, orientation: SplitOrientation) -> Self {
        Self {
            id: WidgetId::new(),
            parent_id: WidgetId::invalid(),
            children: Vec::new(),
            layout: Layout::new(0.0, 0.0, width, height),
            style: Style::new().with_background(crate::theme::colors().border),
            state: WidgetState::Normal,
            flags: crate::widget::WidgetFlags::default(),
            split: Split::new(orientation, 0.5),
            on_ratio_change: None,
            content_scale: 1.0,
        }
    }

    fn invalidate(&mut self) {
        self.flags.dirty_render = true;
        self.flags.dirty_layout = true;
    }

    pub fn set_split_ratio(&mut self, ratio: f32) {
        self.split.set_ratio(ratio);
        self.invalidate();
    }

    pub fn get_split_ratio(&self) -> f32 {
        self.split.split_ratio
    }

    pub fn set_min_ratio(&mut self, min: f32) {
        self.split.set_limits(min, self.split.max_ratio);
        self.invalidate();
    }

    pub fn set_max_ratio(&mut self, max: f32) {
        self.split.set_limits(self.split.min_ratio, max);
        self.invalidate();
    }

    pub fn set_on_ratio_change(&mut self, callback: Box<dyn FnMut(f32) + Send + Sync>) {
        self.on_ratio_change = Some(callback);
    }

    pub fn set_content_scale(&mut self, scale: f32) {
        if scale.is_finite() && scale > 0. {
            self.content_scale = scale;
            self.invalidate();
        }
    }

    pub(crate) fn panes(&self) -> [Layout; 2] {
        let s = self.content_scale;
        let panes = self.split.layout(luma::bounds(&self.layout, s));
        [panes.first, panes.second].map(|r| Layout::new(r.x * s, r.y * s, r.w * s, r.h * s))
    }
}

impl Widget for SplitView {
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
        if state == WidgetState::Disabled {
            self.split
                .handle(luma::bounds(&self.layout, self.content_scale), Drag::Cancel);
        }
        self.state = state;
        self.flags.dirty_render = true;
    }
    fn widget_type(&self) -> &'static str {
        "SplitView"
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
        (self.layout.width, self.layout.height)
    }

    fn hit_test(&self, point: Point) -> bool {
        let s = self.content_scale;
        self.split
            .hit_area(luma::bounds(&self.layout, s))
            .contains([point.x / s, point.y / s])
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        let area = luma::bounds(&self.layout, self.content_scale);
        canvas.draw_rect(
            Rect::new(0., 0., self.layout.width, self.layout.height),
            &self.style,
        );
        self.split.paint(
            &mut ScaledCanvas::new(canvas, self.content_scale),
            area,
            luma_ui::Theme {
                border: luma::rgb(crate::theme::colors().canvas),
                ..luma::theme()
            },
            self.state == WidgetState::Hovered,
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
        let old = self.get_split_ratio();
        let handled = match (event.event_type, &event.data) {
            (EventType::TouchBegin, EventData::Touch(p)) => {
                self.split.handle(area, Drag::Press([p.x / s, p.y / s]))
            }
            (EventType::TouchMove, EventData::Touch(p)) => {
                self.split.handle(area, Drag::Move([p.x / s, p.y / s]))
            }
            (EventType::TouchEnd, EventData::Touch(p)) => {
                self.split.handle(area, Drag::Release([p.x / s, p.y / s]))
            }
            (EventType::TouchCancel, _) => self.split.handle(area, Drag::Cancel),
            (EventType::MouseWheel, EventData::Wheel(p)) if self.hit_test(Point::new(p.x, p.y)) => {
                self.split.scroll(p.delta_y);
                true
            }
            (EventType::MouseMove | EventType::MouseEnter, EventData::Mouse(p))
                if !self.split.dragging() =>
            {
                self.set_state(if self.hit_test(Point::new(p.x, p.y)) {
                    WidgetState::Hovered
                } else {
                    WidgetState::Normal
                });
                return EventResult::Handled;
            }
            (EventType::MouseLeave, _) if !self.split.dragging() => {
                self.set_state(WidgetState::Normal);
                return EventResult::Handled;
            }
            _ => false,
        };
        if !handled {
            return EventResult::Ignored;
        }
        self.set_state(if self.split.dragging() {
            WidgetState::Pressed
        } else {
            WidgetState::Normal
        });
        let ratio = self.get_split_ratio();
        if ratio != old {
            self.invalidate();
            queue_callback(PendingCallback::SplitViewRatioChange {
                widget_id: self.id.id,
                ratio,
            });
            if let Some(callback) = &mut self.on_ratio_change {
                callback(ratio);
            }
        }
        EventResult::Handled
    }
}

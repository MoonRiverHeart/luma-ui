use crate::canvas::*;
use crate::event::*;
use crate::layout::*;
use crate::luma::{self, controls::SliderTrack, ScaledCanvas};
use crate::signals::{queue_callback, PendingCallback};
use crate::style::*;
use crate::types::*;
use crate::widget::*;

pub struct Slider {
    id: WidgetId,
    parent_id: WidgetId,
    children: Vec<WidgetId>,
    layout: Layout,
    style: Style,
    state: WidgetState,
    flags: crate::widget::WidgetFlags,
    min: f32,
    max: f32,
    value: f32,
    step: f32,
    dragging: bool,
    pub(crate) color_channel: Option<crate::inspector::ColorChannel>,
    on_change: Option<Box<dyn FnMut(f32) + Send + Sync>>,
    content_scale: f32,
}

impl Slider {
    pub fn new(min: f32, max: f32, value: f32) -> Self {
        Self {
            id: WidgetId::new(),
            parent_id: WidgetId::invalid(),
            children: Vec::new(),
            layout: Layout::new(0.0, 0.0, 100.0, 24.0),
            style: Style::new(),
            state: WidgetState::Normal,
            flags: crate::widget::WidgetFlags::default(),
            min,
            max,
            value,
            step: 0.0,
            dragging: false,
            color_channel: None,
            on_change: None,
            content_scale: 1.0,
        }
    }

    pub fn set_value(&mut self, value: f32) {
        self.value = value.clamp(self.min, self.max);
        if let Some(binding) = &self.color_channel {
            binding.color.lock().set(binding.channel, self.value);
        }
        self.flags.dirty_render = true;
    }

    pub fn get_value(&self) -> f32 {
        self.value
    }

    pub fn set_range(&mut self, min: f32, max: f32) {
        // 脚本元数据可能尚未完成一对上下界的修改，保留上次有效区间。
        if min > max || !(max - min).is_finite() {
            return;
        }
        self.min = min;
        self.max = max;
        self.value = self.value.clamp(min, max);
        self.flags.dirty_render = true;
    }

    pub fn set_step(&mut self, step: f32) {
        self.step = step;
    }

    pub fn set_on_change(&mut self, callback: Box<dyn FnMut(f32) + Send + Sync>) {
        self.on_change = Some(callback);
    }

    pub fn set_content_scale(&mut self, scale: f32) {
        self.content_scale = scale;
        self.flags.dirty_render = true;
    }

    fn track(&self) -> SliderTrack {
        SliderTrack::new(luma::bounds(&self.layout, self.content_scale))
    }

    fn update_from_input(&mut self, value: f32) {
        let value = if self.step > 0.0 {
            self.min + ((value - self.min) / self.step).round() * self.step
        } else {
            value
        }
        .clamp(self.min, self.max);
        if value == self.value {
            return;
        }
        self.set_value(value);
        if self.color_channel.is_none() || !self.dragging {
            self.notify_change(value);
        }
    }

    fn notify_change(&mut self, value: f32) {
        queue_callback(PendingCallback::SliderChange {
            widget_id: self.id.id,
            value,
        });
        if let Some(callback) = &mut self.on_change {
            callback(value);
        }
    }
}

impl Widget for Slider {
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
        self.state = state;
        self.flags.dirty_render = true;
    }
    fn widget_type(&self) -> &'static str {
        "Slider"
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
        (self.layout.width, 26.0 * self.content_scale)
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        if let Some(binding) = &self.color_channel {
            binding.channel.paint(
                &mut ScaledCanvas::new(canvas, self.content_scale),
                luma::bounds(&self.layout, self.content_scale),
                luma::theme(),
                *binding.color.lock(),
                self.dragging || self.state == WidgetState::Hovered,
            );
            return;
        }
        let fraction = if self.max > self.min {
            (self.value - self.min) / (self.max - self.min)
        } else {
            0.0
        };
        self.track().paint(
            &mut ScaledCanvas::new(canvas, self.content_scale),
            luma::theme(),
            fraction,
            self.dragging || self.state == WidgetState::Hovered,
        );
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        if self.state == WidgetState::Disabled {
            return EventResult::Ignored;
        }
        match (&event.event_type, &event.data) {
            (EventType::TouchBegin, EventData::Touch(touch))
            | (EventType::TouchMove, EventData::Touch(touch))
                if self.dragging || event.event_type == EventType::TouchBegin =>
            {
                if !self.dragging {
                    if let Some(binding) = &mut self.color_channel {
                        binding.drag_start = self.value;
                    }
                }
                self.dragging = true;
                self.set_state(WidgetState::Pressed);
                let fraction = self.track().fraction_at(touch.x / self.content_scale);
                self.update_from_input(self.min + fraction * (self.max - self.min));
            }
            (EventType::TouchEnd | EventType::TouchCancel, _) if self.dragging => {
                self.dragging = false;
                self.set_state(WidgetState::Normal);
                // 一次拖动只提交一条材质修改和撤销记录。
                if let Some(binding) = &self.color_channel {
                    if event.event_type == EventType::TouchCancel {
                        self.set_value(binding.drag_start);
                    } else if binding.drag_start != self.value {
                        self.notify_change(self.value);
                    }
                }
            }
            (EventType::MouseWheel, EventData::Wheel(wheel)) if self.color_channel.is_none() => {
                self.update_from_input(self.value - wheel.delta_y * 0.01 * (self.max - self.min));
            }
            (EventType::MouseEnter, _) if !self.dragging => self.set_state(WidgetState::Hovered),
            (EventType::MouseLeave, _) if !self.dragging => self.set_state(WidgetState::Normal),
            _ => return EventResult::Ignored,
        }
        EventResult::Handled
    }
}

use crate::event::*;
use crate::gesture::*;
use crate::types::*;

pub struct GestureRecognizer {
    active_gestures: Vec<ActiveGesture>,
}

struct ActiveGesture {
    pointer: u32,
    target: WidgetId,
    gesture_type: GestureType,
    state: GestureState,
    start_time: u64,
    start_pos: Point,
    current_pos: Point,
    velocity: Point,
    tap_count: u32,
}

impl GestureRecognizer {
    pub fn new() -> Self {
        Self {
            active_gestures: Vec::new(),
        }
    }

    pub fn process_event(&mut self, event: &Event) -> Option<Gesture> {
        match event.event_type {
            EventType::TouchBegin => self.on_touch_begin(event),
            EventType::TouchMove => self.on_touch_move(event),
            EventType::TouchEnd => self.on_touch_end(event),
            EventType::TouchCancel => self.on_touch_cancel(event),
            _ => None,
        }
    }

    fn on_touch_begin(&mut self, event: &Event) -> Option<Gesture> {
        if let EventData::Touch(touch) = &event.data {
            // 手势返回前可能已结束；同一指针的下次按下不能再命中上一笔。
            self.active_gestures
                .retain(|g| g.pointer != touch.pointer_id);
            let gesture = ActiveGesture {
                pointer: touch.pointer_id,
                target: event.target,
                gesture_type: GestureType::Tap,
                state: GestureState::Possible,
                start_time: event.timestamp,
                start_pos: Point::new(touch.x, touch.y),
                current_pos: Point::new(touch.x, touch.y),
                velocity: Point::zero(),
                tap_count: 0,
            };

            self.active_gestures.push(gesture);
        }
        None
    }

    fn on_touch_move(&mut self, event: &Event) -> Option<Gesture> {
        if let EventData::Touch(touch) = &event.data {
            for gesture in &mut self.active_gestures {
                if gesture.pointer == touch.pointer_id && gesture.target == event.target {
                    gesture.current_pos = Point::new(touch.x, touch.y);

                    let distance = gesture.start_pos.distance(&gesture.current_pos);

                    if distance > 10.0 && gesture.gesture_type == GestureType::Tap {
                        gesture.gesture_type = GestureType::Pan;
                        gesture.state = GestureState::Began;

                        return Some(Gesture::new(GestureType::Pan, gesture.target).with_data(
                            GestureData::Pan(PanData {
                                start_x: gesture.start_pos.x,
                                start_y: gesture.start_pos.y,
                                current_x: gesture.current_pos.x,
                                current_y: gesture.current_pos.y,
                                velocity_x: gesture.velocity.x,
                                velocity_y: gesture.velocity.y,
                            }),
                        ));
                    }
                }
            }
        }
        None
    }

    fn on_touch_end(&mut self, event: &Event) -> Option<Gesture> {
        if let EventData::Touch(touch) = &event.data {
            for gesture in &mut self.active_gestures.iter_mut() {
                if gesture.pointer == touch.pointer_id
                    && gesture.target == event.target
                    && gesture.state != GestureState::Failed
                {
                    let elapsed = event.timestamp.saturating_sub(gesture.start_time);
                    let distance = gesture.start_pos.distance(&Point::new(touch.x, touch.y));

                    match gesture.gesture_type {
                        GestureType::Tap => {
                            if elapsed < 500 && distance < 10.0 {
                                gesture.state = GestureState::Ended;
                                gesture.tap_count += 1;

                                let gesture_type = if gesture.tap_count == 2 {
                                    GestureType::DoubleTap
                                } else if elapsed > 300 {
                                    GestureType::LongPress
                                } else {
                                    GestureType::Tap
                                };

                                return Some(
                                    Gesture::new(gesture_type, gesture.target).with_data(
                                        GestureData::Tap(
                                            TapData::new(touch.x, touch.y)
                                                .with_count(gesture.tap_count),
                                        ),
                                    ),
                                );
                            } else {
                                gesture.state = GestureState::Failed;
                            }
                        }

                        GestureType::Pan => {
                            gesture.state = GestureState::Ended;

                            return Some(Gesture::new(GestureType::Pan, gesture.target).with_data(
                                GestureData::Pan(PanData {
                                    start_x: gesture.start_pos.x,
                                    start_y: gesture.start_pos.y,
                                    current_x: gesture.current_pos.x,
                                    current_y: gesture.current_pos.y,
                                    velocity_x: gesture.velocity.x,
                                    velocity_y: gesture.velocity.y,
                                }),
                            ));
                        }

                        _ => {}
                    }
                }
            }

            self.active_gestures
                .retain(|g| g.state != GestureState::Ended && g.state != GestureState::Failed);
        }
        None
    }

    fn on_touch_cancel(&mut self, event: &Event) -> Option<Gesture> {
        self.active_gestures.retain(|g| g.target != event.target);
        None
    }
}

impl Default for GestureRecognizer {
    fn default() -> Self {
        Self::new()
    }
}

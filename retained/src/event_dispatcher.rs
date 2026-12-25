use crate::event::*;
use crate::gesture::*;
use crate::gesture_recognizer::*;
use crate::types::*;
use crate::widget_tree::*;
use parking_lot::Mutex;
use std::sync::Arc;

pub struct EventDispatcher {
    widget_tree: Arc<Mutex<WidgetTree>>,
    gesture_recognizer: GestureRecognizer,
    hovered_widget: Option<WidgetId>,
    drag_capture: Option<(u32, WidgetId)>,
}

impl EventDispatcher {
    pub fn new() -> Self {
        Self {
            widget_tree: Arc::new(Mutex::new(WidgetTree::new())),
            gesture_recognizer: GestureRecognizer::new(),
            hovered_widget: None,
            drag_capture: None,
        }
    }

    pub fn set_widget_tree(&mut self, tree: Arc<Mutex<WidgetTree>>) {
        self.drag_capture = None;
        self.hovered_widget = None;
        self.gesture_recognizer = GestureRecognizer::new();
        self.widget_tree = tree;
    }

    pub fn widget_tree_ptr(&self) -> *const Mutex<WidgetTree> {
        Arc::as_ptr(&self.widget_tree)
    }

    pub fn preview_at(&self, target: WidgetId, point: Point) -> bool {
        self.widget_tree
            .lock()
            .preview_pick(target, point)
            .is_some()
    }

    pub fn modal_dialog(&self) -> Option<WidgetId> {
        self.widget_tree.lock().modal_dialog()
    }

    pub fn dispatch_event(&mut self, event: &mut Event) {
        // 捕获拖动后，指针移出控件仍向最初按下的目标发送移动和释放。
        if let Some((pointer, id)) = self.drag_capture {
            if matches!(&event.data, EventData::Touch(touch) if touch.pointer_id == pointer)
                && matches!(
                    event.event_type,
                    EventType::TouchMove | EventType::TouchEnd | EventType::TouchCancel
                )
            {
                let tree = self.widget_tree.lock();
                if !tree.accepts_input(id, tree.modal_dialog()) {
                    self.drag_capture = None;
                    event.stopped = true;
                    return;
                }
                drop(tree);
                if event.event_type != EventType::TouchMove {
                    self.drag_capture = None;
                }
                event.target = id;
                self.dispatch_to_widget(id, event);
                event.stopped = true;
                return;
            }
        }

        if event.event_type == EventType::TouchBegin {
            let focused_id = crate::signals::ui_get_focused_input_field();
            if focused_id != 0 {
                let target = match &event.data {
                    EventData::Touch(touch) => self
                        .widget_tree
                        .lock()
                        .hit_test(Point::new(touch.x, touch.y)),
                    EventData::Mouse(mouse) => self
                        .widget_tree
                        .lock()
                        .hit_test(Point::new(mouse.x, mouse.y)),
                    _ => None,
                };

                let target_id = target.map(|t| t.id).unwrap_or(0);

                if target_id != focused_id {
                    let mut tree = self.widget_tree.lock();
                    let old_widget_id = crate::WidgetId::from_raw(focused_id);
                    if let Some(widget) = tree.get_widget_mut(old_widget_id) {
                        if let Some(input) = widget
                            .as_any_mut()
                            .downcast_mut::<crate::widgets::InputField>()
                        {
                            input.blur_internal();
                        } else if let Some(editor) = widget
                            .as_any_mut()
                            .downcast_mut::<crate::widgets::TextEdit>()
                        {
                            editor.set_focused(false);
                        }
                    }
                    drop(tree);
                    crate::signals::ui_clear_focused_input_field();
                }
            }
        }

        if event.event_type == EventType::MouseMove {
            let target = match &event.data {
                EventData::Mouse(mouse) => {
                    let point = Point::new(mouse.x, mouse.y);
                    self.widget_tree.lock().hit_test(point)
                }
                _ => None,
            };

            event.stopped |= self.modal_dialog().is_some();
            let new_hovered = target;
            let old_hovered = self.hovered_widget;

            // 如果 hover 状态发生变化
            if new_hovered != old_hovered {
                // 发送 MouseLeave 给旧的 widget
                if let Some(old_id) = old_hovered {
                    let timestamp = event.timestamp;
                    let mut leave_event = Event::new(EventType::MouseLeave, timestamp);
                    leave_event.target = old_id;
                    let path = self.widget_tree.lock().find_path(old_id);
                    self.dispatch_bubbling(&path, &mut leave_event);
                }

                // 发送 MouseEnter 给新的 widget
                if let Some(new_id) = new_hovered {
                    let timestamp = event.timestamp;
                    if let EventData::Mouse(mouse_data) = &event.data {
                        let mut enter_event = Event::new(EventType::MouseEnter, timestamp)
                            .with_data(EventData::Mouse(*mouse_data));
                        enter_event.target = new_id;
                        let path = self.widget_tree.lock().find_path(new_id);
                        self.dispatch_bubbling(&path, &mut enter_event);
                    }
                }

                self.hovered_widget = new_hovered;
            }

            // 将MouseMove事件也dispatch给target widget（Dropdown需要MouseMove更新hovered_index）
            if let Some(target_id) = new_hovered {
                let mut move_event = event.clone();
                move_event.target = target_id;
                let path = self.widget_tree.lock().find_path(target_id);
                self.dispatch_bubbling(&path, &mut move_event);
            }

            return;
        }

        let (target, click_point) = match &event.data {
            EventData::Touch(touch) => {
                let point = Point::new(touch.x, touch.y);
                (self.widget_tree.lock().hit_test(point), point)
            }
            EventData::Mouse(mouse) => {
                let point = Point::new(mouse.x, mouse.y);
                (self.widget_tree.lock().hit_test(point), point)
            }
            EventData::Wheel(wheel) => {
                let point = Point::new(wheel.x, wheel.y);
                (self.widget_tree.lock().hit_test(point), point)
            }
            _ => (None, Point::new(0.0, 0.0)),
        };

        // 如果是Key事件，广播到所有widget
        if matches!(event.data, EventData::Key(_)) {
            self.broadcast_key_event(event);
            return;
        }

        event.target = target.unwrap_or(WidgetId::invalid());

        let tree = self.widget_tree.lock();
        let path = tree.find_path(event.target);
        let in_dialog = tree.modal_dialog().is_some();

        // 滚轮从命中控件向外只冒泡一次，弹层空白也应遮住下层面板和场景。
        if event.event_type == EventType::MouseWheel {
            let layer = tree.get_widget_layer(event.target);
            let modal = layer >= RenderLayer::Popup;
            let preview_margin = tree.in_preview_margin(click_point);
            let start = path
                .iter()
                .rposition(|&id| modal && tree.get_widget_layer(id) < layer)
                .map_or(0, |i| i + 1);
            drop(tree);
            self.dispatch_bubbling(&path[start..], event);
            event.stopped |= in_dialog || modal || preview_margin;
            return;
        }

        // 只捕获目标控件实际接收的按下事件，例如 TreeView 的滚动条和 TabWidget 的标签。
        let drag_target = event.event_type == EventType::TouchBegin
            && tree.get_widget(event.target).is_some_and(|widget| {
                matches!(
                    widget.widget_type(),
                    "ScrollView"
                        | "Slider"
                        | "SplitView"
                        | "TabWidget"
                        | "TreeView"
                        | "TextEdit"
                        | "InputField"
                )
            });
        drop(tree);
        if drag_target {
            if let EventData::Touch(touch) = &event.data {
                if self.dispatch_to_widget(event.target, event) == EventResult::Handled {
                    self.drag_capture = Some((touch.pointer_id, event.target));
                    event.stopped = true;
                    return;
                }
            }
        } else {
            self.dispatch_capturing(&path, event);
            self.dispatch_bubbling(&path, event);
        }

        event.stopped |= in_dialog;
        let gesture = self.gesture_recognizer.process_event(event);

        // Process gesture Tap on Button even when event.stopped — Button intentionally
        // stops propagation on TouchEnd, but we still need to recognize the Tap gesture
        // and trigger thunk callbacks. Only skip global_click for stopped events.
        if let Some(g) = gesture {
            if g.gesture_type == GestureType::Tap {
                let mut tree = self.widget_tree.lock();
                if in_dialog && !tree.accepts_input(g.target, tree.modal_dialog()) {
                    return;
                }
                let widget_type = tree
                    .get_widget(g.target)
                    .map(|w| w.widget_type())
                    .unwrap_or("");

                tree.dismiss_others(g.target);
                drop(tree);

                // Direct Rust handlers have already received TouchEnd. Only
                // enqueue the host signal here, and cancel a release off target.
                if matches!(widget_type, "Button" | "Label") {
                    if g.target == event.target {
                        crate::signals::queue_callback(
                            crate::signals::PendingCallback::ButtonClick {
                                widget_id: g.target.id,
                            },
                        );
                    }
                } else if !event.stopped {
                    // For non-Button widgets, only trigger global_click if event not stopped

                    // Widget types that handle their own click callbacks — skip global_click
                    const GLOBAL_CLICK_EXCLUDE: &[&str] = &[
                        "PopupMenu",
                        "Dialog",
                        "TreeView",
                        "TreeNode",
                        "GridView",
                        "Dropdown",
                        "InputField",
                        "ScrollView",
                        "Label",
                        "VStack",
                        "HStack",
                        "Panel",
                        "Checkbox",
                        "Slider",
                        "TextEdit",
                        "TabWidget",
                        "Image",
                    ];
                    let should_global_click = !GLOBAL_CLICK_EXCLUDE.contains(&widget_type);

                    if should_global_click {
                        crate::signals::queue_callback(
                            crate::signals::PendingCallback::GlobalClick {
                                x: click_point.x,
                                y: click_point.y,
                            },
                        );
                    }
                }
            }
        }
    }

    fn broadcast_key_event(&mut self, event: &mut Event) {
        let mut tree = self.widget_tree.lock();

        // 有文本焦点时，输入只发送给当前编辑控件。自定义控件仍可在未聚焦时监听按键。
        let modal = tree.modal_dialog();
        let focused = crate::signals::ui_get_focused_input_field();
        if focused != 0 {
            let id = WidgetId::from_raw(focused);
            if !tree.accepts_input(id, modal) {
                return;
            }
            if let Some(widget) = tree.get_widget_mut(id) {
                if widget.on_event(event) == EventResult::ImmediateStop {
                    event.immediate_stopped = true;
                }
                return;
            }
        }
        let widget_ids = tree.get_all_widget_ids();

        for widget_id in widget_ids {
            if event.immediate_stopped {
                break;
            }

            if !tree.accepts_input(widget_id, modal) {
                continue;
            }
            if let Some(widget) = tree.get_widget_mut(widget_id) {
                let result = widget.as_mut().on_event(event);
                if result == EventResult::ImmediateStop {
                    event.immediate_stopped = true;
                }
            }
        }
    }

    // 捕获、冒泡和越界拖动共用局部坐标，保留修饰键和指针编号。
    // 右键菜单以屏幕坐标定位，不能跟随控件偏移。
    fn dispatch_to_widget(&self, id: WidgetId, event: &Event) -> EventResult {
        let mut tree = self.widget_tree.lock();
        let mut local = event.clone();
        if event.event_type != EventType::RightClick {
            if let Some(layout) = tree.get_absolute_layout(id) {
                match &mut local.data {
                    EventData::Touch(touch) => {
                        touch.x -= layout.x;
                        touch.y -= layout.y;
                    }
                    EventData::Mouse(mouse) => {
                        mouse.x -= layout.x;
                        mouse.y -= layout.y;
                    }
                    EventData::Wheel(wheel) => {
                        wheel.x -= layout.x;
                        wheel.y -= layout.y;
                    }
                    _ => {}
                }
            }
        }
        let Some(widget) = tree.get_widget_mut(id) else {
            return EventResult::Ignored;
        };
        let result = widget.on_event(&local);
        // 拖拽和脚本移动页面后，对外提供相同的子控件顺序。
        if matches!(event.event_type, EventType::TouchMove | EventType::TouchEnd)
            && widget.widget_type() == "TabWidget"
            && result != EventResult::Ignored
        {
            tree.sync_tab_order(id);
        }
        result
    }

    fn dispatch_capturing(&self, path: &[WidgetId], event: &mut Event) {
        // 目标控件在冒泡阶段处理，捕获只遍历其祖先。
        for &id in path.iter().take(path.len().saturating_sub(1)) {
            if event.immediate_stopped {
                break;
            }
            if self.dispatch_to_widget(id, event) == EventResult::ImmediateStop {
                event.immediate_stopped = true;
            }
        }
    }

    fn dispatch_bubbling(&self, path: &[WidgetId], event: &mut Event) {
        for &id in path.iter().rev() {
            if event.stopped || event.immediate_stopped {
                break;
            }
            match self.dispatch_to_widget(id, event) {
                EventResult::Handled if event.event_type == EventType::MouseWheel => {
                    event.stopped = true;
                }
                EventResult::Stopped => event.stopped = true,
                EventResult::ImmediateStop => event.immediate_stopped = true,
                _ => {}
            }
        }
    }
}

impl Default for EventDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

use crate::types::*;
use std::fmt;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventType {
    TouchBegin,
    TouchMove,
    TouchEnd,
    TouchCancel,

    Click,
    LongPress,
    DoubleClick,
    RightClick,

    KeyDown,
    KeyUp,

    MouseEnter,
    MouseLeave,
    MouseMove,
    MouseWheel,

    FocusGain,
    FocusLost,

    LayoutChanged,
    StyleChanged,
}

impl fmt::Display for EventType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EventType::TouchBegin => write!(f, "TouchBegin"),
            EventType::TouchMove => write!(f, "TouchMove"),
            EventType::TouchEnd => write!(f, "TouchEnd"),
            EventType::TouchCancel => write!(f, "TouchCancel"),
            EventType::Click => write!(f, "Click"),
            EventType::LongPress => write!(f, "LongPress"),
            EventType::DoubleClick => write!(f, "DoubleClick"),
            EventType::RightClick => write!(f, "RightClick"),
            EventType::KeyDown => write!(f, "KeyDown"),
            EventType::KeyUp => write!(f, "KeyUp"),
            EventType::MouseEnter => write!(f, "MouseEnter"),
            EventType::MouseLeave => write!(f, "MouseLeave"),
            EventType::MouseMove => write!(f, "MouseMove"),
            EventType::MouseWheel => write!(f, "MouseWheel"),
            EventType::FocusGain => write!(f, "FocusGain"),
            EventType::FocusLost => write!(f, "FocusLost"),
            EventType::LayoutChanged => write!(f, "LayoutChanged"),
            EventType::StyleChanged => write!(f, "StyleChanged"),
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone)]
pub struct Event {
    pub event_type: EventType,
    pub timestamp: u64,
    pub target: WidgetId,
    pub bubbles: bool,
    pub cancelable: bool,
    pub stopped: bool,
    pub immediate_stopped: bool,
    pub data: EventData,
}

impl Event {
    pub fn new(event_type: EventType, timestamp: u64) -> Self {
        Self {
            event_type,
            timestamp,
            target: WidgetId::invalid(),
            bubbles: true,
            cancelable: true,
            stopped: false,
            immediate_stopped: false,
            data: EventData::None,
        }
    }

    pub fn with_target(mut self, target: WidgetId) -> Self {
        self.target = target;
        self
    }

    pub fn with_data(mut self, data: EventData) -> Self {
        self.data = data;
        self
    }

    pub fn stop_propagation(&mut self) {
        self.stopped = true;
    }

    pub fn stop_immediate_propagation(&mut self) {
        self.immediate_stopped = true;
    }

    pub fn prevent_default(&mut self) {
        // 标记事件已被取消
    }
}

#[repr(C)]
#[derive(Debug, Clone)]
pub enum EventData {
    None,
    Touch(TouchData),
    Key(KeyData),
    Mouse(MouseData),
    Wheel(WheelData),
    Layout(LayoutData),
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TouchData {
    pub x: f32,
    pub y: f32,
    pub pointer_id: u32,
    pub pressure: f32,
    pub modifiers: u32,
}

impl TouchData {
    pub fn new(x: f32, y: f32, pointer_id: u32) -> Self {
        Self {
            x,
            y,
            pointer_id,
            pressure: 1.0,
            modifiers: 0,
        }
    }

    pub fn with_pressure(mut self, pressure: f32) -> Self {
        self.pressure = pressure;
        self
    }

    pub fn with_modifiers(mut self, modifiers: u32) -> Self {
        self.modifiers = modifiers;
        self
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct KeyData {
    pub keycode: u32,
    pub modifiers: u32,
    pub unicode_char: u32,
}

impl KeyData {
    pub fn new(keycode: u32, modifiers: u32) -> Self {
        Self {
            keycode,
            modifiers,
            unicode_char: 0,
        }
    }

    pub fn with_unicode(mut self, unicode_char: u32) -> Self {
        self.unicode_char = unicode_char;
        self
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct MouseData {
    pub x: f32,
    pub y: f32,
    pub button: MouseButton,
}

impl MouseData {
    pub fn new(x: f32, y: f32, button: MouseButton) -> Self {
        Self { x, y, button }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    None,
    Left,
    Right,
    Middle,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct WheelData {
    pub x: f32,
    pub y: f32,
    pub delta_x: f32,
    pub delta_y: f32,
}

impl WheelData {
    pub fn new(x: f32, y: f32, delta_x: f32, delta_y: f32) -> Self {
        Self {
            x,
            y,
            delta_x,
            delta_y,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct LayoutData {
    pub old_bounds: Rect,
    pub new_bounds: Rect,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EventResult {
    #[default]
    Ignored,
    Handled,
    Stopped,
    ImmediateStop,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct EventPhase {
    pub capturing: bool,
    pub bubbling: bool,
}

impl EventPhase {
    pub fn capturing() -> Self {
        Self {
            capturing: true,
            bubbling: false,
        }
    }

    pub fn bubbling() -> Self {
        Self {
            capturing: false,
            bubbling: true,
        }
    }

    pub fn at_target() -> Self {
        Self {
            capturing: false,
            bubbling: false,
        }
    }
}

/// Logical editing keys used by text controls. Hosts translate platform events
/// before dispatch. Printable characters arrive through text input.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKey {
    A = 1,
    C = 3,
    V = 22,
    X = 24,
    Enter = 38,
    Backspace = 40,
    Left = 45,
    Right = 46,
    Up = 47,
    Down = 48,
    Delete = 49,
    Home = 1001,
    End = 1006,
}

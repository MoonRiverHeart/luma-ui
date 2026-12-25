use parking_lot::Mutex;
use std::sync::LazyLock;

pub enum PendingCallback {
    GridViewClick {
        widget_id: u64,
        index: usize,
        user_data: u64,
    },
    PopupMenuClick {
        widget_id: u64,
        action_id: usize,
    },
    PopupMenuClose {
        widget_id: u64,
    },
    TreeNodeSelect {
        widget_id: u64,
        user_data: u64,
    },
    TreeNodeToggle {
        widget_id: u64,
    },
    DropdownSelect {
        widget_id: u64,
        index: usize,
    },
    TabSelect {
        widget_id: u64,
        index: usize,
    },
    TabClose {
        widget_id: u64,
        index: usize,
    },
    TabDragEnd {
        widget_id: u64,
        index: usize,
        x: f32,
        y: f32,
        title: String,
    },
    ButtonClick {
        widget_id: u64,
    },
    InputFieldChange {
        widget_id: u64,
        text: String,
    },
    DialogResult {
        dialog_id: u64,
        result: i32,
    },
    FileBrowserSelect {
        browser_id: u64,
        path: String,
    },
    FileBrowserDoubleClick {
        browser_id: u64,
        path: String,
    },
    FocusChange {
        widget_id: u64,
        is_focused: bool,
    },
    GlobalClick {
        x: f32,
        y: f32,
    },
    CheckboxChange {
        widget_id: u64,
        checked: bool,
    },
    SliderChange {
        widget_id: u64,
        value: f32,
    },
    ScrollViewScroll {
        widget_id: u64,
        offset_y: f32,
    },
    SplitViewRatioChange {
        widget_id: u64,
        ratio: f32,
    },
    TreeNodeRightClick {
        widget_id: u64,
        x: f32,
        y: f32,
    },
}

static PENDING_CALLBACKS: LazyLock<Mutex<Vec<PendingCallback>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));

pub fn queue_callback(callback: PendingCallback) {
    PENDING_CALLBACKS.lock().push(callback);
}

/// Drain after dispatch and outside the tree lock. Any signals enqueued by
/// host callbacks are delivered in the next batch.
pub fn take_pending_callbacks() -> Vec<PendingCallback> {
    std::mem::take(&mut *PENDING_CALLBACKS.lock())
}

static DIALOG_CLEANUP: std::sync::OnceLock<fn(u64)> = std::sync::OnceLock::new();

/// Optional registry cleanup. This hook runs during removal, so it must never
/// reenter the tree or invoke application callbacks.
pub fn set_dialog_cleanup(cleanup: fn(u64)) {
    DIALOG_CLEANUP.get_or_init(|| cleanup);
}

pub(crate) fn remove_dialog_result_callback(id: u64) {
    if let Some(cleanup) = DIALOG_CLEANUP.get() {
        cleanup(id);
    }
}
pub static SCREEN_SIZE: LazyLock<Mutex<(f32, f32)>> = LazyLock::new(|| Mutex::new((800.0, 600.0)));

pub static CONTENT_SCALE: LazyLock<Mutex<f32>> = LazyLock::new(|| Mutex::new(1.0));

pub static FOCUSED_INPUT_FIELD: LazyLock<Mutex<Option<u64>>> = LazyLock::new(|| Mutex::new(None));

pub fn ui_set_screen_size(width: f32, height: f32) {
    let mut size = SCREEN_SIZE.lock();
    *size = (width, height);
}

pub fn ui_get_screen_size() -> (f32, f32) {
    let size = SCREEN_SIZE.lock();
    *size
}

pub fn ui_set_content_scale(scale: f32) {
    let mut content_scale = CONTENT_SCALE.lock();
    *content_scale = scale;
}

pub fn ui_get_content_scale() -> f32 {
    let content_scale = CONTENT_SCALE.lock();
    *content_scale
}

pub fn ui_set_focused_input_field(widget_id: u64) {
    let mut focused = FOCUSED_INPUT_FIELD.lock();
    *focused = Some(widget_id);
    // Focus set — no log needed (not a user-initiated action)
}

pub fn ui_clear_focused_input_field() {
    let mut focused = FOCUSED_INPUT_FIELD.lock();
    *focused = None;
}

pub fn ui_get_focused_input_field() -> u64 {
    let focused = FOCUSED_INPUT_FIELD.lock();
    focused.unwrap_or(0)
}

pub fn is_input_field_focused(widget_id: u64) -> bool {
    let focused = FOCUSED_INPUT_FIELD.lock();
    *focused == Some(widget_id)
}

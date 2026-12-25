use crate::event::EditKey as KeyCode;
use crate::{
    canvas::Canvas, event::*, font_atlas::FontAtlas, layout::Layout, style::*, types::*, widget::*,
};
use arboard::Clipboard;
use luma_ui::{
    typography::{Selection, TextLayout},
    Scrollbars,
};
use parking_lot::Mutex;
use std::sync::{Arc, LazyLock};

static CLIPBOARD_BACKUP: LazyLock<Mutex<String>> = LazyLock::new(|| Mutex::new(String::new()));
const PADDING: f32 = 10.;
const BAR: f32 = 12.;

/// 两个轴复用 Luma 的滚动位置、滑块大小、命中和捕获。水平轴交换坐标。
#[derive(Default)]
struct Axis {
    offset: f32,
    bars: Scrollbars,
}

impl Axis {
    fn sync(&mut self, area: luma_ui::Rect, total: f32) {
        const UNITS: f32 = 64.;
        let max = (total - area.h).max(0.);
        self.offset = self.offset.clamp(0., max);
        self.bars.begin([0., 0.]);
        let position = self.bars.position(
            area,
            (self.offset * UNITS).round() as usize,
            (total * UNITS).round() as usize,
            (area.h * UNITS).round() as usize,
        );
        if self.bars.tracks().is_empty() {
            self.bars.cancel();
        } else if self.bars.dragging() {
            self.offset = (position as f32 / UNITS).min(max);
        }
    }

    fn draw(&self, canvas: &mut Canvas, horizontal: bool) {
        if let Some(track) = self.bars.tracks().first() {
            let rect = if horizontal {
                Rect::new(track.top, track.hit.x + 2., track.height, BAR - 4.)
            } else {
                Rect::new(track.hit.x + 2., track.top, BAR - 4., track.height)
            };
            let colors = crate::theme::colors();
            canvas.draw_rect(
                rect,
                &Style::new()
                    .with_background(colors.scrollbar_thumb)
                    .with_border(colors.border, 1., 3.),
            );
        }
    }
}

pub struct TextEdit {
    id: WidgetId,
    parent_id: WidgetId,
    children: Vec<WidgetId>,
    layout: Layout,
    style: Style,
    state: WidgetState,
    flags: WidgetFlags,
    text: String,
    text_style: TextStyle,
    selection: Selection,
    text_layout: Option<Arc<TextLayout>>,
    atlas_revision: u64,
    horizontal: Axis,
    vertical: Axis,
    selecting: bool,
    show_line_numbers: bool,
    reveal_caret: bool,
    pending_line: Option<usize>,
}

impl TextEdit {
    pub fn new() -> Self {
        Self {
            id: WidgetId::new(),
            parent_id: WidgetId::invalid(),
            children: Vec::new(),
            layout: Layout::new(0., 0., 400., 300.),
            style: Style::new()
                .with_background(crate::theme::colors().input_bg)
                .with_border(crate::theme::colors().input_border, 1., 7.),
            state: WidgetState::Normal,
            flags: WidgetFlags::default(),
            text: String::new(),
            text_style: TextStyle::new()
                .with_size(15.)
                .with_color(crate::theme::colors().text_primary),
            selection: Selection::default(),
            text_layout: None,
            atlas_revision: 0,
            horizontal: Axis::default(),
            vertical: Axis::default(),
            selecting: false,
            show_line_numbers: false,
            reveal_caret: false,
            pending_line: None,
        }
    }

    pub fn with_size(width: f32, height: f32) -> Self {
        Self {
            layout: Layout::new(0., 0., width, height),
            ..Self::new()
        }
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_owned();
        self.selection.to_end(text, false);
        self.horizontal = Axis::default();
        self.vertical = Axis::default();
        self.changed();
        self.reveal_caret = false;
    }

    pub fn set_font_size(&mut self, size: f32) {
        self.text_style.font_size = size;
        self.text_layout = None;
        self.flags.dirty_render = true;
    }

    pub fn set_show_line_numbers(&mut self, show: bool) {
        self.show_line_numbers = show;
        self.flags.dirty_render = true;
    }

    /// 行号从 1 开始。等到第一次拿到真实字形度量后再决定滚动距离。
    pub fn set_cursor_to_line(&mut self, line: usize) {
        let index = line.saturating_sub(1);
        self.selection.to_line(&self.text, index);
        self.pending_line = Some(index);
        self.set_focused(true);
        self.sync_layout();
    }

    pub fn get_text_style(&self) -> &TextStyle {
        &self.text_style
    }

    pub fn get_text(&self) -> &str {
        &self.text
    }

    pub fn set_focused(&mut self, focused: bool) {
        if focused {
            crate::signals::ui_set_focused_input_field(self.id.id);
        } else {
            self.selecting = false;
            if self.focused() {
                crate::signals::ui_clear_focused_input_field();
            }
        }
        self.flags.dirty_render = true;
    }

    fn focused(&self) -> bool {
        crate::signals::ui_get_focused_input_field() == self.id.id
    }

    fn changed(&mut self) {
        self.text_layout = None;
        self.pending_line = None;
        self.reveal_caret = true;
        self.flags.dirty_render = true;
    }

    pub fn insert_char(&mut self, c: char) {
        self.insert_grapheme(c.encode_utf8(&mut [0; 4]));
    }

    pub fn insert_grapheme(&mut self, text: &str) {
        if self.selection.replace(&mut self.text, text) {
            self.changed();
        }
    }

    pub fn delete_char(&mut self) {
        if self.selection.delete(&mut self.text, false) {
            self.changed();
        }
    }

    fn refresh_layout(&mut self, atlas: &FontAtlas) {
        if self.text_layout.is_none() || self.atlas_revision != atlas.revision() {
            self.text_layout = Some(atlas.layout_text(
                0,
                &self.text,
                self.text_style.font_size,
                Default::default(),
            ));
            self.atlas_revision = atlas.revision();
        }
    }

    // 事件可能先于第一帧到达；帧内优先复用已显示的排版，避免重复锁定图集。
    fn sync_layout(&mut self) {
        if self.text_layout.is_none() {
            if let Some(atlas) = crate::get_font_atlas().try_lock() {
                self.refresh_layout(&atlas);
            }
        }
        if let Some(layout) = &self.text_layout {
            if let Some(index) = self.pending_line.take() {
                let index = index.min(layout.lines.len() - 1);
                self.vertical.offset = index.saturating_sub(1) as f32 * layout.line_height;
                self.horizontal.offset = 0.;
                self.reveal_caret = true;
            }
        }
        self.sync_scroll();
    }

    fn viewport(&self) -> Rect {
        let left = PADDING + if self.show_line_numbers { 50. } else { 0. };
        Rect::new(
            left,
            0.,
            (self.layout.width - BAR - PADDING - left).max(0.),
            (self.layout.height - BAR).max(0.),
        )
    }

    fn sync_scroll(&mut self) {
        let Some(layout) = &self.text_layout else {
            return;
        };
        let area = self.viewport();
        if self.reveal_caret {
            let (x, y) = layout.cursor(self.selection.caret());
            let top = y - layout.ascent + PADDING;
            self.horizontal.offset = self.horizontal.offset.min(x).max(x + 2. - area.width);
            self.vertical.offset = self
                .vertical
                .offset
                .min(top)
                .max(top + layout.line_height - area.height);
            self.reveal_caret = false;
        }
        self.vertical.sync(
            luma_ui::Rect::new(0., 0., self.layout.width - 4., area.height),
            layout.height + PADDING * 2.,
        );
        self.horizontal.sync(
            luma_ui::Rect::new(0., area.x, self.layout.height - 4., area.width),
            layout.width + 2.,
        );
    }

    fn pointer(&mut self, touch: &TouchData, extend: bool) {
        if let Some(layout) = &self.text_layout {
            let index = layout.hit_test(
                touch.x - self.viewport().x + self.horizontal.offset,
                touch.y - PADDING + self.vertical.offset,
            );
            self.selection.move_to(index, extend);
            self.reveal_caret = true;
            self.flags.dirty_render = true;
        }
    }

    fn navigate(&mut self, code: u32, extend: bool) -> bool {
        if code == KeyCode::Left as u32 || code == KeyCode::Right as u32 {
            self.selection
                .step(&self.text, code == KeyCode::Right as u32, extend);
        } else {
            self.sync_layout();
            let Some(layout) = &self.text_layout else {
                return false;
            };
            let caret = self.selection.caret();
            let line = layout.lines[layout.line_at_grapheme(caret).unwrap_or(0)];
            let next = if code == KeyCode::Up as u32 {
                layout.move_vertical(caret, -1)
            } else if code == KeyCode::Down as u32 {
                layout.move_vertical(caret, 1)
            } else if code == KeyCode::Home as u32 {
                line.start_grapheme
            } else if code == KeyCode::End as u32 {
                line.end_grapheme
            } else {
                return false;
            };
            self.selection.move_to(next, extend);
        }
        self.reveal_caret = true;
        self.flags.dirty_render = true;
        true
    }

    fn key_down(&mut self, key: &KeyData) -> bool {
        let code = key.keycode;
        let ctrl = key.modifiers & 2 != 0;
        if ctrl && code == KeyCode::A as u32 {
            self.selection.select_all(&self.text);
        } else if ctrl && (code == KeyCode::C as u32 || code == KeyCode::X as u32) {
            let selected = if self.selection.is_empty() {
                self.text.as_str()
            } else {
                self.selection.selected(&self.text)
            };
            if Clipboard::new()
                .and_then(|mut c| c.set_text(selected))
                .is_err()
            {
                *CLIPBOARD_BACKUP.lock() = selected.to_owned();
            }
            if code == KeyCode::X as u32 {
                if self.selection.is_empty() {
                    self.selection.select_all(&self.text);
                }
                self.delete_char();
            }
        } else if ctrl && code == KeyCode::V as u32 {
            let paste = Clipboard::new()
                .and_then(|mut c| c.get_text())
                .unwrap_or_else(|_| CLIPBOARD_BACKUP.lock().clone());
            if !paste.is_empty() {
                self.insert_grapheme(&paste);
            }
        } else if code == KeyCode::Backspace as u32 || code == KeyCode::Delete as u32 {
            if self
                .selection
                .delete(&mut self.text, code == KeyCode::Delete as u32)
            {
                self.changed();
            }
        } else if code == KeyCode::Enter as u32 {
            self.insert_char('\n');
        } else if let Some(c) = char::from_u32(key.unicode_char)
            .filter(|c| !c.is_control() || matches!(*c, '\n' | '\t'))
        {
            self.insert_char(c);
        } else {
            return self.navigate(code, key.modifiers & 1 != 0);
        }
        self.flags.dirty_render = true;
        true
    }
}

impl Default for TextEdit {
    fn default() -> Self {
        Self::new()
    }
}
impl Widget for TextEdit {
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
    }

    fn style(&self) -> &Style {
        &self.style
    }

    fn set_style(&mut self, style: Style) {
        self.style = style;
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
        "TextEdit"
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

    fn get_text(&self) -> Option<&str> {
        Some(&self.text)
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        canvas.draw_rect(
            Rect::new(0., 0., self.layout.width, self.layout.height),
            &self.style,
        );
        if let Some(atlas) = canvas.get_font_atlas() {
            self.refresh_layout(atlas);
        }
        self.sync_layout();
        let Some(layout) = &self.text_layout else {
            return;
        };
        let area = self.viewport();
        let x = area.x - self.horizontal.offset;
        let y = PADDING - self.vertical.offset;
        let colors = crate::theme::colors();
        let visible = |top: f32| top < area.height && top + layout.line_height > 0.;
        let line_range = layout.visible_lines(-y, area.height - y);
        if self.show_line_numbers {
            let style = TextStyle::new()
                .with_size(self.text_style.font_size)
                .with_color(colors.text_muted)
                .with_alignment(TextAlignment {
                    horizontal: HorizontalAlignment::Right,
                    vertical: VerticalAlignment::Top,
                });
            canvas.set_clip_rect(Rect::new(0., 0., area.x, area.height));
            for index in line_range.clone() {
                let top = y + layout.lines[index].baseline_y - layout.ascent;
                canvas.draw_text(
                    Rect::new(5., top, area.x - 15., layout.line_height),
                    &(index + 1).to_string(),
                    &style,
                );
            }
            canvas.clear_clip();
        }

        canvas.set_clip_rect(area);
        if !self.selection.is_empty() {
            let style = Style::new().with_background(colors.selection_bg);
            for r in layout.selection_rects(self.selection) {
                if visible(y + r.y) {
                    canvas.draw_rect(Rect::new(x + r.x, y + r.y, r.w, r.h), &style);
                }
            }
        }
        // 只发送可见行。逐行对齐同一条基线，避免后备字形更高时文字和选区错位。
        for line in &layout.lines[line_range] {
            let text =
                &self.text[layout.byte_at(line.start_grapheme)..layout.byte_at(line.end_grapheme)];
            if text.is_empty() {
                continue;
            }
            let ascent = canvas.get_font_atlas().map_or(layout.ascent, |atlas| {
                atlas
                    .layout_text(0, text, self.text_style.font_size, Default::default())
                    .ascent
            });
            let bounds = Rect::new(
                x,
                y + line.baseline_y - ascent,
                line.x_end - line.x_start,
                line.height,
            );
            canvas.draw_text(bounds, text, &self.text_style);
        }
        if self.focused() {
            let (cx, cy) = layout.cursor(self.selection.caret());
            canvas.draw_rect(
                Rect::new(x + cx, y + cy - layout.ascent, 1.5, layout.line_height),
                &Style::new().with_background(colors.text_primary),
            );
        }
        canvas.clear_clip();
        self.vertical.draw(canvas, false);
        self.horizontal.draw(canvas, true);
    }

    fn measure(&self, font_atlas: &FontAtlas) -> (f32, f32) {
        if self.layout.width > 0. && self.layout.height > 0. {
            return (self.layout.width, self.layout.height);
        }
        let (w, h) = font_atlas.measure_text(0, &self.text, self.text_style.font_size);
        let width = if self.layout.width > 0. {
            self.layout.width
        } else {
            w + 2. * PADDING + BAR
        };
        let height = if self.layout.height > 0. {
            self.layout.height
        } else {
            h + 2. * PADDING + BAR
        };
        (width, height)
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        if self.state == WidgetState::Disabled {
            return EventResult::Ignored;
        }
        match (event.event_type, &event.data) {
            (EventType::MouseWheel, EventData::Wheel(wheel)) => {
                self.sync_layout();
                let previous = (self.horizontal.offset, self.vertical.offset);
                self.horizontal.offset -= wheel.delta_x * 30.;
                self.vertical.offset -= wheel.delta_y * 30.;
                self.sync_scroll();
                if previous == (self.horizontal.offset, self.vertical.offset) {
                    return EventResult::Ignored;
                }
            }
            (EventType::TouchBegin, EventData::Touch(touch)) => {
                self.set_focused(true);
                self.sync_layout();
                if self.vertical.bars.press([touch.x, touch.y])
                    || self.horizontal.bars.press([touch.y, touch.x])
                {
                    self.sync_scroll();
                } else {
                    self.selecting = true;
                    self.pointer(touch, touch.modifiers & 1 != 0);
                }
            }
            (EventType::TouchMove, EventData::Touch(touch)) => {
                if self.vertical.bars.motion(touch.y) || self.horizontal.bars.motion(touch.x) {
                    self.sync_scroll();
                } else if self.selecting {
                    self.pointer(touch, true);
                } else {
                    return EventResult::Ignored;
                }
            }
            (EventType::TouchEnd | EventType::TouchCancel, _) => {
                self.selecting = false;
                self.horizontal.bars.cancel();
                self.vertical.bars.cancel();
            }
            (EventType::KeyDown, EventData::Key(key)) if self.focused() && self.key_down(key) => {}
            _ => return EventResult::Ignored,
        }
        self.flags.dirty_render = true;
        EventResult::Handled
    }
}

use crate::canvas::*;
use crate::event::*;
use crate::font_atlas::FontAtlas;
use crate::layout::*;
use crate::style::*;
use crate::types::*;
use crate::widget::*;

#[derive(Clone, Debug)]
struct PixelSpan {
    x: u8,
    y: u8,
    width: u8,
    color: u32,
}

// Decode tiny pixel-art thumbnails only on assignment. Merge horizontal runs
// to cut the number of draw commands without blurring nearest-pixel edges.
fn pixel_spans(thumb: Option<&str>) -> Vec<PixelSpan> {
    let Some(hex) = thumb
        .and_then(|s| s.strip_prefix("pixels:"))
        .and_then(|s| s.get(..384))
        .filter(|s| s.is_ascii())
    else {
        return Vec::new();
    };
    let mut spans: Vec<PixelSpan> = Vec::new();
    for (index, rgb) in hex.as_bytes().as_chunks::<6>().0.iter().enumerate() {
        let color = std::str::from_utf8(rgb)
            .ok()
            .and_then(|v| u32::from_str_radix(v, 16).ok())
            .unwrap_or(0);
        let x = (index % 8) as u8;
        if let Some(last) = spans
            .last_mut()
            .filter(|last| x != 0 && last.color == color)
        {
            last.width += 1;
        } else {
            spans.push(PixelSpan {
                x,
                y: (index / 8) as u8,
                width: 1,
                color,
            });
        }
    }
    spans
}

#[derive(Clone, Debug)]
pub struct GridItem {
    spans: Vec<PixelSpan>,
    pub id: WidgetId,
    pub thumbnail: Option<String>,
    pub label: String,
    pub user_data: u64,
    pub is_selected: bool,
}

impl GridItem {
    pub fn new(label: String, user_data: u64) -> Self {
        Self {
            id: WidgetId::new(),
            thumbnail: None,
            spans: Vec::new(),
            label,
            user_data,
            is_selected: false,
        }
    }

    pub fn with_thumbnail(mut self, thumbnail: Option<String>) -> Self {
        self.spans = pixel_spans(thumbnail.as_deref());
        self.thumbnail = thumbnail;
        self
    }
}

pub struct GridView {
    id: WidgetId,
    parent_id: WidgetId,
    children: Vec<WidgetId>,
    layout: Layout,
    style: Style,
    state: WidgetState,
    flags: WidgetFlags,
    items: Vec<GridItem>,
    cell_size: f32,
    spacing: f32,
    padding: f32,
    pressed_index: Option<usize>,
    selected_index: Option<usize>,
    scroll_offset: f32,
    on_item_click: Option<Box<dyn FnMut(usize, u64) + Send + Sync>>,
    content_scale: f32,
    hovered_index: Option<usize>,
    max_scroll_offset: f32,
    all_text: String,
}

impl GridView {
    pub fn new() -> Self {
        Self {
            id: WidgetId::new(),
            parent_id: WidgetId::invalid(),
            children: Vec::new(),
            layout: Layout::zero(),
            style: Style::new().with_background(crate::theme::colors().panel),
            state: WidgetState::Normal,
            flags: WidgetFlags::default(),
            items: Vec::new(),
            cell_size: 64.0,
            spacing: 8.0,
            padding: 8.0,
            pressed_index: None,
            selected_index: None,
            scroll_offset: 0.0,
            on_item_click: None,
            content_scale: 1.0,
            hovered_index: None,
            max_scroll_offset: 0.0,
            all_text: String::new(),
        }
    }

    pub fn with_cell_size(mut self, size: f32) -> Self {
        self.cell_size = size.max(32.);
        self
    }

    pub fn set_cell_size(&mut self, size: f32) -> bool {
        if !size.is_finite() || size < 32. {
            return false;
        }
        let anchor = self.selected_index.or_else(|| self.grid().visible().next());
        self.cell_size = size;
        if let Some(index) = anchor {
            self.scroll_offset = self.grid().reveal(index);
        }
        self.pressed_index = None;
        self.hovered_index = None;
        self.calculate_layout();
        self.flags.dirty_render = true;
        true
    }

    pub fn with_spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing.max(0.);
        self
    }

    pub fn add_item(&mut self, label: String, user_data: u64) -> usize {
        let item = GridItem::new(label, user_data);
        let index = self.items.len();
        self.items.push(item);
        self.all_text.push_str(&self.items[index].label);
        self.calculate_layout();
        self.flags.dirty_render = true;
        index
    }

    fn rebuild_all_text(&mut self) {
        self.all_text.clear();
        for item in &self.items {
            self.all_text.push_str(&item.label);
        }
    }

    /// 设置网格项缩略图。`icon:<id>` 使用 SVG 矢量图标作为缩略图。
    pub fn set_item_thumbnail(&mut self, index: usize, thumbnail: Option<String>) {
        if let Some(item) = self.items.get_mut(index) {
            item.spans = pixel_spans(thumbnail.as_deref());
            item.thumbnail = thumbnail;
            self.flags.dirty_render = true;
        }
    }

    pub fn remove_item(&mut self, index: usize) {
        if index < self.items.len() {
            self.items.remove(index);
            self.hovered_index = None;
            self.pressed_index = None;
            if self.selected_index == Some(index) {
                self.selected_index = None;
            } else if let Some(sel) = self.selected_index {
                if sel > index {
                    self.selected_index = Some(sel - 1);
                }
            }
            self.rebuild_all_text();
            self.calculate_layout();
            self.flags.dirty_render = true;
        }
    }

    pub fn set_selected(&mut self, index: usize) {
        if index < self.items.len() {
            if let Some(old) = self.selected_index {
                self.items[old].is_selected = false;
            }
            self.items[index].is_selected = true;
            self.selected_index = Some(index);
            self.flags.dirty_render = true;
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.all_text.clear();
        self.selected_index = None;
        self.scroll_offset = 0.0;
        self.pressed_index = None;
        self.hovered_index = None;
        self.calculate_layout();
        self.flags.dirty_render = true;
    }

    pub fn set_on_click(&mut self, callback: Box<dyn FnMut(usize, u64) + Send + Sync>) {
        self.on_item_click = Some(callback);
    }

    pub fn set_content_scale(&mut self, scale: f32) {
        if !scale.is_finite() || scale <= 0. {
            return;
        }
        self.content_scale = scale;
        self.calculate_layout();
        self.flags.dirty_render = true;
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    pub fn selected_user_data(&self) -> Option<u64> {
        self.selected_index
            .and_then(|i| self.items.get(i).map(|item| item.user_data))
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    pub fn get_item_user_data(&self, index: usize) -> Option<u64> {
        self.items.get(index).map(|item| item.user_data)
    }

    fn grid(&self) -> luma_ui::grid::Grid {
        let viewport = crate::luma::bounds(&self.layout, self.content_scale).inset(self.padding);
        // 大缩略图给文件名多留一点横向空间，短视口避免只差几像素就滚动。
        let width = self.cell_size + (self.cell_size - 48.).clamp(0., 16.);
        let height = self.cell_size.min(viewport.h.max(self.cell_size * 0.9));
        luma_ui::grid::Grid::adaptive(
            viewport,
            self.items.len(),
            [width, height],
            self.spacing,
            self.scroll_offset,
        )
    }

    fn calculate_layout(&mut self) {
        let grid = self.grid();
        self.max_scroll_offset = grid.max_offset();
        self.scroll_offset = grid.offset();
    }

    pub fn get_item_at_position(&self, x: f32, y: f32) -> Option<usize> {
        self.grid()
            .hit([x / self.content_scale, y / self.content_scale])
    }
}

impl Widget for GridView {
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
        self.children.retain(|&id| id != child);
    }

    fn layout(&self) -> &Layout {
        &self.layout
    }

    fn set_layout(&mut self, layout: Layout) {
        self.layout = layout;
        self.calculate_layout();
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
        "GridView"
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

    fn measure(&self, _font_atlas: &FontAtlas) -> (f32, f32) {
        (self.layout.width, self.layout.height)
    }

    fn draw(&mut self, canvas: &mut Canvas) {
        use crate::luma::{self, ScaledCanvas};
        use luma_ui::controls::ControlPainter;
        let s = self.content_scale;
        let bounds = luma::bounds(&self.layout, s);
        let grid = self.grid();
        let t = luma::theme();
        let physical = |r: luma_ui::Rect| Rect::new(r.x * s, r.y * s, r.w * s, r.h * s);
        let area = bounds.inset(self.padding);
        canvas.set_clip_rect(physical(bounds));
        canvas.draw_rect(physical(bounds), &self.style);
        canvas.set_clip_rect(physical(area));
        let caption = TextStyle::new()
            .with_size(12. * s)
            .with_color(luma::color(t.text))
            .with_alignment(TextAlignment {
                horizontal: HorizontalAlignment::Center,
                vertical: VerticalAlignment::Center,
            });
        if self.items.is_empty() {
            canvas.draw_caption(physical(area), "没有匹配项", &caption);
        }
        for i in grid.visible() {
            let item = &self.items[i];
            let slot = grid.paint_tile(
                &mut ScaledCanvas::new(canvas, s),
                i,
                t,
                self.hovered_index == Some(i),
                item.is_selected,
            );
            let thumb = item.thumbnail.as_deref().unwrap_or_default();
            if let Some(id) = thumb.strip_prefix("img:").and_then(|v| v.parse().ok()) {
                if let Some(region) = crate::font_atlas::get_image_region(id) {
                    canvas.draw_image(
                        physical(slot.contain(region.width as f32, region.height as f32)),
                        id,
                        Rect::new(region.uv_x, region.uv_y, region.uv_w, region.uv_h),
                    );
                }
            } else {
                let square = slot.contain(1., 1.);
                let mut painter = ScaledCanvas::new(canvas, s);
                if thumb.starts_with("pixels:") {
                    let size = square.w / 8.;
                    for span in &item.spans {
                        painter.rounded(
                            luma_ui::Rect::new(
                                square.x + span.x as f32 * size,
                                square.y + span.y as f32 * size,
                                span.width as f32 * size,
                                size,
                            ),
                            0.,
                            span.color,
                        );
                    }
                } else if let Some(kind) = thumb.strip_prefix("tex:") {
                    let n = match kind {
                        "checker" => 6,
                        "uv" => 3,
                        _ => 1,
                    };
                    let size = square.w / n as f32;
                    for y in 0..n {
                        for x in 0..n {
                            let color = match kind {
                                "uv" => [0xe85858, 0x55ba71, 0x548de9][y],
                                "checker" if (x + y) % 2 == 0 => 0x494f5b,
                                _ => 0xf5f5f5,
                            };
                            painter.rounded(
                                luma_ui::Rect::new(
                                    square.x + x as f32 * size,
                                    square.y + y as f32 * size,
                                    size,
                                    size,
                                ),
                                0.,
                                color,
                            );
                        }
                    }
                } else {
                    let id = thumb
                        .strip_prefix("icon:")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(9);
                    if let Some(icon) = crate::icons::icon(id) {
                        let r = square.inset(square.w * 0.12);
                        let project = |x, y| (r.x + x * r.w, r.y + y * r.h);
                        for &(x1, y1, x2, y2) in icon.segments {
                            painter.line(&[project(x1, y1), project(x2, y2)], 1.6, t.accent);
                        }
                    }
                }
            }
            canvas.draw_caption(physical(slot.label), &item.label, &caption);
        }
        canvas.clear_clip();
        let track = luma_ui::Rect::new(bounds.right() - 6., area.y, 4., area.h);
        if let Some(thumb) = grid.thumb(track, 18.) {
            ScaledCanvas::new(canvas, s).rounded(thumb, 2., t.border);
        }
    }

    fn on_event(&mut self, event: &Event) -> EventResult {
        match event.event_type {
            EventType::TouchBegin => {
                if let EventData::Touch(touch) = &event.data {
                    // touch coordinates are already relative to this widget
                    // (EventDispatcher converts window coords to local coords in both capturing+bubbling)
                    if touch.x >= 0.0
                        && touch.x <= self.layout.width
                        && touch.y >= 0.0
                        && touch.y <= self.layout.height
                    {
                        if let Some(index) = self.get_item_at_position(touch.x, touch.y) {
                            self.hovered_index = Some(index);
                            self.pressed_index = Some(index);
                            return EventResult::Handled;
                        }
                    }
                }
            }

            EventType::TouchCancel => {
                self.pressed_index = None;
                self.hovered_index = None;
            }
            EventType::TouchEnd => {
                let pressed = self.pressed_index.take();
                if let Some(index) = pressed {
                    let EventData::Touch(point) = &event.data else {
                        return EventResult::Ignored;
                    };
                    if self.get_item_at_position(point.x, point.y) != Some(index) {
                        return EventResult::Ignored;
                    }
                    if index < self.items.len() {
                        let user_data = self.items[index].user_data;

                        self.set_selected(index);

                        crate::signals::queue_callback(
                            crate::signals::PendingCallback::GridViewClick {
                                widget_id: self.id.id,
                                index,
                                user_data,
                            },
                        );

                        if let Some(callback) = &mut self.on_item_click {
                            callback(index, user_data);
                        }

                        self.hovered_index = None;
                        return EventResult::Stopped;
                    }
                }
            }

            EventType::MouseEnter => {
                self.state = WidgetState::Hovered;
                return EventResult::Handled;
            }

            EventType::MouseLeave => {
                self.hovered_index = None;
                self.state = WidgetState::Normal;
                self.flags.dirty_render = true;
                return EventResult::Handled;
            }

            EventType::MouseMove => {
                if let EventData::Touch(touch) = &event.data {
                    // touch coordinates are already relative to this widget
                    let new_hovered = self.get_item_at_position(touch.x, touch.y);
                    if new_hovered != self.hovered_index {
                        self.hovered_index = new_hovered;
                        self.flags.dirty_render = true;
                        return EventResult::Handled;
                    }
                }
            }

            EventType::MouseWheel => {
                if let EventData::Wheel(wheel) = &event.data {
                    if self.max_scroll_offset <= 0.0 {
                        return EventResult::Ignored;
                    }
                    let delta = -wheel.delta_y * 20.0;
                    self.hovered_index = None;
                    self.pressed_index = None;
                    self.scroll_offset =
                        (self.scroll_offset + delta).clamp(0.0, self.max_scroll_offset);
                    self.flags.dirty_render = true;
                    return EventResult::Handled;
                }
            }

            _ => {}
        }

        EventResult::Ignored
    }
}

impl Default for GridView {
    fn default() -> Self {
        Self::new()
    }
}

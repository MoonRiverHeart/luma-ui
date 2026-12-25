//! Luma 文字排版与控件文本样式之间的适配。
use crate::font_atlas::FontAtlas;
use crate::style::TextStyle;
use crate::types::{Color, Rect};
pub use luma_ui::typography::{GlyphLayout, LineLayout};
use luma_ui::typography::{LayoutOptions, TextLayout};

pub struct TextLayoutModel {
    text: String,
    font_size: f32,
    layout: TextLayout,
}

impl TextLayoutModel {
    pub fn new() -> Self {
        Self {
            text: String::new(),
            font_size: 16.,
            layout: TextLayout::default(),
        }
    }

    pub fn set_text(&mut self, text: &str, font_size: f32) {
        self.text.clear();
        self.text.push_str(text);
        self.font_size = font_size;
    }

    pub fn update_layout(
        &mut self,
        font_atlas: &FontAtlas,
        font_index: usize,
        container_x: f32,
        container_y: f32,
        wrap_width: Option<f32>,
    ) {
        self.layout.update(
            &self.text,
            &mut font_atlas.metrics(font_index, self.font_size),
            LayoutOptions {
                bounds: luma_ui::Rect::new(container_x, container_y, 0., 0.),
                wrap_width,
                ..Default::default()
            },
        );
    }

    pub fn get_total_height(&self) -> f32 {
        self.layout.height
    }

    pub fn get_total_width(&self) -> f32 {
        self.layout.width
    }

    pub fn get_glyphs(&self) -> &[GlyphLayout] {
        &self.layout.glyphs
    }

    pub fn get_lines(&self) -> &[LineLayout] {
        &self.layout.lines
    }

    pub fn get_max_bearing_y(&self) -> f32 {
        self.layout.ascent
    }

    pub fn get_line_height(&self) -> f32 {
        self.layout.line_height
    }

    pub fn find_line_at_y(&self, y: f32) -> Option<usize> {
        self.layout.line_at_y(y)
    }

    pub fn find_grapheme_at_position(&self, x: f32, y: f32) -> usize {
        self.layout.hit_test(x, y)
    }

    pub fn get_cursor_position(&self, grapheme_index: usize) -> (f32, f32) {
        self.layout.cursor(grapheme_index)
    }

    pub fn get_text(&self) -> &str {
        &self.text
    }

    pub fn get_font_size(&self) -> f32 {
        self.font_size
    }
}

impl Default for TextLayoutModel {
    fn default() -> Self {
        Self::new()
    }
}

pub struct TextLayoutPresenter {
    model: TextLayoutModel,
    scroll_offset_x: f32,
    scroll_offset_y: f32,
    clip_rect: Option<Rect>,
    container_x: f32,
    container_y: f32,
}

impl TextLayoutPresenter {
    pub fn new() -> Self {
        Self {
            model: TextLayoutModel::new(),
            scroll_offset_x: 0.0,
            scroll_offset_y: 0.0,
            clip_rect: None,
            container_x: 0.0,
            container_y: 0.0,
        }
    }

    pub fn set_text(&mut self, text: &str, font_size: f32) {
        self.model.set_text(text, font_size);
    }

    pub fn set_scroll_offset_y(&mut self, offset: f32) {
        self.scroll_offset_y = offset;
    }

    pub fn set_scroll_offset_x(&mut self, offset: f32) {
        self.scroll_offset_x = offset;
    }

    pub fn set_clip_rect(&mut self, rect: Rect) {
        self.clip_rect = Some(Rect::new(
            rect.x.round(),
            rect.y.round(),
            rect.width.round(),
            rect.height.round(),
        ));
    }

    pub fn clear_clip(&mut self) {
        self.clip_rect = None;
    }

    pub fn set_container(&mut self, x: f32, y: f32) {
        self.container_x = x;
        self.container_y = y;
    }

    pub fn update_layout(
        &mut self,
        font_atlas: &FontAtlas,
        font_index: usize,
        wrap_width: Option<f32>,
    ) {
        self.model.update_layout(
            font_atlas,
            font_index,
            self.container_x,
            self.container_y,
            wrap_width,
        );
    }

    pub fn get_visible_glyphs(&self) -> Vec<GlyphLayout> {
        self.model
            .get_glyphs()
            .iter()
            .copied()
            .map(|mut glyph| {
                glyph.x -= self.scroll_offset_x;
                glyph.y -= self.scroll_offset_y;
                glyph
            })
            .filter(|g| {
                self.clip_rect.is_none_or(|clip| {
                    g.x + g.width > clip.x
                        && g.x < clip.x + clip.width
                        && g.y + g.height > clip.y
                        && g.y < clip.y + clip.height
                })
            })
            .collect()
    }

    pub fn pixel_to_grapheme(&self, click_x: f32, click_y: f32) -> usize {
        let effective_x = click_x + self.scroll_offset_x;
        let effective_y = click_y + self.scroll_offset_y;
        self.model
            .find_grapheme_at_position(effective_x, effective_y)
    }

    pub fn grapheme_to_pixel(&self, grapheme_index: usize) -> (f32, f32) {
        let (x, y) = self.model.get_cursor_position(grapheme_index);
        (
            (x - self.scroll_offset_x).round(),
            (y - self.scroll_offset_y).round(),
        )
    }

    pub fn get_max_scroll_y(&self, container_height: f32) -> f32 {
        (self.model.get_total_height() - container_height).max(0.0)
    }

    pub fn get_max_scroll_x(&self, container_width: f32) -> f32 {
        (self.model.get_total_width() - container_width).max(0.0)
    }

    pub fn get_scroll_offset_y(&self) -> f32 {
        self.scroll_offset_y
    }

    pub fn get_scroll_offset_x(&self) -> f32 {
        self.scroll_offset_x
    }

    pub fn get_model(&self) -> &TextLayoutModel {
        &self.model
    }

    pub fn get_total_height(&self) -> f32 {
        self.model.get_total_height()
    }

    pub fn get_total_width(&self) -> f32 {
        self.model.get_total_width()
    }
}

impl Default for TextLayoutPresenter {
    fn default() -> Self {
        Self::new()
    }
}

pub struct TextRendererCommand {
    pub glyphs: Vec<GlyphLayout>,
    pub clip_rect: Option<Rect>,
    pub font_color: Color,
}

pub fn generate_render_command(
    presenter: &TextLayoutPresenter,
    style: &TextStyle,
) -> TextRendererCommand {
    TextRendererCommand {
        glyphs: presenter.get_visible_glyphs(),
        clip_rect: presenter.clip_rect,
        font_color: style.font_color,
    }
}

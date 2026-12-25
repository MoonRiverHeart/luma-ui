use crate::font_atlas::FontAtlas;
use crate::style::*;
use crate::types::*;
use luma_ui::typography::{ellipsize, LayoutOptions};

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct CharLayoutInfo {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub grapheme_index: usize,
    pub grapheme_start_byte: usize,
    pub grapheme_end_byte: usize,
}

pub struct Canvas<'a> {
    pub(crate) frame_time: Option<std::time::Instant>,
    pub(crate) animating: bool,
    commands: Vec<DrawCommand>,
    clip_rect: Option<Rect>,
    transform: Transform,
    opacity: f32,
    atlas: Option<&'a FontAtlas>,
    font_index: usize,
}

impl<'a> Canvas<'a> {
    pub fn new() -> Self {
        Self {
            commands: Vec::new(),
            frame_time: None,
            animating: false,
            clip_rect: None,
            transform: Transform::identity(),
            opacity: 1.0,
            atlas: None,
            font_index: 0,
        }
    }

    pub fn with_font_atlas(font_atlas: &'a FontAtlas, font_index: usize) -> Self {
        Self {
            commands: Vec::new(),
            frame_time: None,
            animating: false,
            clip_rect: None,
            transform: Transform::identity(),
            opacity: 1.0,
            atlas: Some(font_atlas),
            font_index,
        }
    }

    pub(crate) fn feedback(
        &mut self,
        state: &mut Option<luma_ui::ControlMotion>,
        role: luma_ui::ControlRole,
        initial: [f32; 2],
        goal: [f32; 2],
        clicked: bool,
    ) -> [f32; 2] {
        let Some(now) = self.frame_time else {
            *state = None;
            return goal;
        };
        if state.is_none() && initial == goal && !clicked {
            return goal;
        }
        let (value, moving) = state
            .get_or_insert_with(|| luma_ui::ControlMotion::new(now, initial))
            .sample(role, now, goal, clicked);
        self.animating |= moving;
        if !moving && initial == goal {
            *state = None;
        }
        value
    }

    pub fn get_font_atlas(&self) -> Option<&FontAtlas> {
        self.atlas
    }

    pub fn layout_text_for_cursor(
        &self,
        text: &str,
        font_size: f32,
        container_x: f32,
        container_y: f32,
    ) -> Vec<(f32, f32, f32, usize, usize, usize)> {
        self.layout_text_for_cursor_with_wrap(text, font_size, container_x, container_y, None)
    }

    pub fn layout_text_for_cursor_with_wrap(
        &self,
        text: &str,
        font_size: f32,
        container_x: f32,
        container_y: f32,
        wrap_width: Option<f32>,
    ) -> Vec<(f32, f32, f32, usize, usize, usize)> {
        let Some(atlas) = self.get_font_atlas() else {
            return Vec::new();
        };
        let options = LayoutOptions {
            bounds: luma_ui::Rect::new(container_x, container_y, 0., 0.),
            wrap_width,
            ..Default::default()
        };
        let layout = atlas.layout_text(self.font_index, text, font_size, options);
        layout
            .graphemes
            .iter()
            .enumerate()
            .map(|(index, g)| {
                (
                    g.x,
                    g.baseline_y,
                    g.advance_x,
                    index,
                    g.byte_start,
                    g.byte_end,
                )
            })
            .collect()
    }

    pub fn get_max_bearing_y(&self, _text: &str, font_size: f32) -> f32 {
        if let Some(atlas) = self.get_font_atlas() {
            atlas.get_font_ascent(self.font_index, font_size)
        } else {
            font_size * 0.75
        }
    }

    pub fn get_line_height(&self, font_size: f32) -> f32 {
        if let Some(atlas) = self.get_font_atlas() {
            atlas.get_font_line_height(self.font_index, font_size)
        } else {
            font_size * 1.2
        }
    }

    pub fn get_font_height(&self, font_size: f32) -> f32 {
        if let Some(atlas) = self.get_font_atlas() {
            atlas.get_font_height(self.font_index, font_size)
        } else {
            font_size
        }
    }

    pub fn draw_rect(&mut self, bounds: Rect, style: &Style) {
        let final_alpha = style.background_color.a * style.opacity * self.opacity;
        self.commands.push(DrawCommand::Rect {
            bounds: self.transform.transform_point(&bounds.origin()),
            width: bounds.width,
            height: bounds.height,
            fill_color: Color::new(
                style.background_color.r,
                style.background_color.g,
                style.background_color.b,
                final_alpha,
            ),
            stroke_color: if style.border_width > 0.0 && style.border_color.a > 0.0 {
                Some(Color::new(
                    style.border_color.r,
                    style.border_color.g,
                    style.border_color.b,
                    style.border_color.a * style.opacity * self.opacity,
                ))
            } else {
                None
            },
            stroke_width: style.border_width,
            border_radius: style.border_radius,
        });
    }

    /// 紧凑单行标题使用实际字形宽度，截断点只落在字素簇边界。
    pub fn draw_caption(&mut self, bounds: Rect, text: &str, style: &TextStyle) {
        let Some(atlas) = self.get_font_atlas() else {
            return self.draw_text(bounds, text, style);
        };
        let caption = ellipsize(
            text,
            bounds.width,
            "...",
            &mut atlas.metrics(self.font_index, style.font_size),
        );
        if !caption.is_empty() {
            self.draw_text(bounds, &caption, style);
        }
    }

    pub fn draw_text(&mut self, bounds: Rect, text: &str, style: &TextStyle) {
        self.commands.push(DrawCommand::Text {
            bounds: self.transform.transform_point(&bounds.origin()),
            width: bounds.width,
            height: bounds.height,
            text: text.as_bytes().to_vec(),
            font_size: style.font_size,
            font_color: Color::new(
                style.font_color.r,
                style.font_color.g,
                style.font_color.b,
                style.font_color.a * self.opacity,
            ),
            alignment: style.alignment,
        });
    }

    pub fn draw_image(&mut self, bounds: Rect, texture_id: u64, uv: Rect) {
        self.commands.push(DrawCommand::Image {
            bounds: self.transform.transform_point(&bounds.origin()),
            width: bounds.width,
            height: bounds.height,
            texture_id,
            uv,
        });
    }

    pub fn draw_line(&mut self, start: Point, end: Point, color: Color, width: f32) {
        self.commands.push(DrawCommand::Line {
            start: self.transform.transform_point(&start),
            end: self.transform.transform_point(&end),
            color: Color::new(color.r, color.g, color.b, color.a * self.opacity),
            width,
        });
    }

    pub fn draw_rect_outline(&mut self, bounds: Rect, color: Color, width: f32) {
        self.commands.push(DrawCommand::RectOutline {
            bounds: self.transform.transform_point(&bounds.origin()),
            width: bounds.width,
            height: bounds.height,
            color: Color::new(color.r, color.g, color.b, color.a * self.opacity),
            stroke_width: width,
        });
    }

    pub fn draw_shadow(&mut self, bounds: Rect, shadow: &Shadow) {
        self.commands.push(DrawCommand::Shadow {
            bounds,
            shadow: *shadow,
        });
    }

    pub fn set_clip_rect(&mut self, rect: Rect) {
        self.clip_rect = Some(rect);
        self.commands.push(DrawCommand::ClipRect { rect });
    }

    pub fn clear_clip(&mut self) {
        self.clip_rect = None;
        self.commands.push(DrawCommand::ClearClip);
    }

    pub fn set_transform(&mut self, transform: Transform) {
        self.transform = transform;
        self.commands.push(DrawCommand::SetTransform { transform });
    }

    pub fn reset_transform(&mut self) {
        self.transform = Transform::identity();
        self.commands.push(DrawCommand::ResetTransform);
    }

    pub fn draw_triangle(&mut self, p1: Point, p2: Point, p3: Point, fill_color: Color) {
        self.commands.push(DrawCommand::Triangle {
            p1,
            p2,
            p3,
            fill_color,
        });
    }

    pub fn set_opacity(&mut self, opacity: f32) {
        self.opacity = opacity;
    }

    pub fn get_commands(&self) -> &[DrawCommand] {
        &self.commands
    }

    pub fn into_commands(self) -> Vec<DrawCommand> {
        self.commands
    }

    pub fn clear(&mut self) {
        self.commands.clear();
    }
}

impl Default for Canvas<'_> {
    fn default() -> Self {
        Self::new()
    }
}

#[repr(C)]
#[derive(Clone)]
pub enum DrawCommand {
    Rect {
        bounds: Point,
        width: f32,
        height: f32,
        fill_color: Color,
        stroke_color: Option<Color>,
        stroke_width: f32,
        border_radius: f32,
    },

    Text {
        bounds: Point,
        width: f32,
        height: f32,
        text: Vec<u8>,
        font_size: f32,
        font_color: Color,
        alignment: TextAlignment,
    },

    Image {
        bounds: Point,
        width: f32,
        height: f32,
        texture_id: u64,
        uv: Rect,
    },

    Line {
        start: Point,
        end: Point,
        color: Color,
        width: f32,
    },

    RectOutline {
        bounds: Point,
        width: f32,
        height: f32,
        color: Color,
        stroke_width: f32,
    },

    Shadow {
        bounds: Rect,
        shadow: Shadow,
    },

    ClipRect {
        rect: Rect,
    },

    ClearClip,

    SetTransform {
        transform: Transform,
    },

    ResetTransform,

    Triangle {
        p1: Point,
        p2: Point,
        p3: Point,
        fill_color: Color,
    },
}

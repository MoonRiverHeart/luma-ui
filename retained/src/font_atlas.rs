use luma_ui::FontStack;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::OnceLock;
#[derive(Hash, Eq, PartialEq, Clone)]
struct CharacterKey {
    font_index: usize,
    character: char,
    font_size: u32,
}

pub struct CharacterInfo {
    pub uv_x: f32,
    pub uv_y: f32,
    pub uv_w: f32,
    pub uv_h: f32,
    pub width: f32,
    pub height: f32,
    pub advance_x: f32,
    pub bearing_x: f32,
    pub bearing_y: f32,
    pub is_color: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ImageRegion {
    pub uv_x: f32,
    pub uv_y: f32,
    pub uv_w: f32,
    pub uv_h: f32,
    pub width: u32,
    pub height: u32,
}

mod updates;
pub use updates::AtlasRegion;

pub struct FontAtlas {
    fonts: FontStack,
    layouts: std::cell::RefCell<luma_ui::TextCache>,
    atlas_texture: Vec<u8>,
    atlas_width: u32,
    atlas_height: u32,
    character_cache: HashMap<CharacterKey, CharacterInfo>,
    current_x: u32,
    current_y: u32,
    row_height: u32,
    updates: updates::Updates,
    image_regions: HashMap<u64, ImageRegion>,
    next_image_id: u64,
}

const PREDEFINED_FONT_SIZES: [u32; 13] = [48, 36, 32, 28, 24, 22, 20, 18, 16, 15, 14, 13, 12];

impl FontAtlas {
    pub fn new() -> Self {
        Self {
            fonts: FontStack::default(),
            layouts: std::cell::RefCell::new(luma_ui::TextCache::new(512)),
            atlas_texture: vec![0u8; (Self::SIZE * Self::SIZE * 4) as usize],
            atlas_width: Self::SIZE,
            atlas_height: Self::SIZE,
            character_cache: HashMap::new(),
            current_x: 0,
            current_y: 0,
            row_height: 0,
            updates: updates::Updates::new(),
            image_regions: HashMap::new(),
            next_image_id: 1000,
        }
    }

    pub fn get_nearest_cached_font_size(&self, requested_size: f32) -> f32 {
        let requested = requested_size.round().clamp(12., 48.) as u32;
        if requested <= 16 {
            return requested as f32;
        }
        let mut best_size = PREDEFINED_FONT_SIZES[0];
        let mut best_diff = (best_size as i32 - requested as i32).abs();

        for size in PREDEFINED_FONT_SIZES.iter() {
            let diff = (*size as i32 - requested as i32).abs();
            if diff < best_diff {
                best_diff = diff;
                best_size = *size;
            }
        }

        best_size as f32
    }

    pub fn add_font(&mut self, font_data: &[u8]) -> usize {
        self.try_add_font(font_data).expect("Failed to parse font")
    }

    pub fn try_add_font(&mut self, data: &[u8]) -> Option<usize> {
        self.fonts.add(data.to_vec(), 0)
    }

    pub fn rasterize_char_with_fallback(&mut self, primary: usize, ch: char, size: f32) {
        self.cache_glyph(primary, ch, size, true);
    }

    pub fn get_font_ascent(&self, index: usize, size: f32) -> f32 {
        self.fonts
            .line_metrics(index, size)
            .map_or(size * 0.85, |m| m.ascent)
    }

    pub fn get_font_descent(&self, index: usize, size: f32) -> f32 {
        self.fonts
            .line_metrics(index, size)
            .map_or(-size * 0.25, |m| m.descent)
    }

    pub fn get_font_height(&self, index: usize, size: f32) -> f32 {
        self.get_font_ascent(index, size) - self.get_font_descent(index, size)
    }

    pub fn get_font_line_height(&self, index: usize, size: f32) -> f32 {
        self.fonts
            .line_metrics(index, size)
            .map_or(size * 1.2, |m| m.height)
    }

    pub fn prerasterize_chars(&mut self, font_index: usize, chars: &str, sizes: &[f32]) {
        if font_index >= self.fonts.len() {
            return;
        }

        for size in sizes {
            for c in chars.chars() {
                self.rasterize_char_direct(font_index, c, *size);
            }
        }
    }

    /// 解码 PNG（RGBA/RGB/灰度/调色板）并写入字体图集空闲区域。
    /// 返回纹理 ID；绘制时用 `img:<id>` 缩略图或直接查询 UV。
    pub fn load_png_image(&mut self, path: &str) -> Option<u64> {
        let file = std::fs::File::open(path).ok()?;
        let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().ok()?;
        let buf_size = reader.output_buffer_size()?;
        let mut buf = vec![0u8; buf_size];
        let info = reader.next_frame(&mut buf).ok()?;
        let (w, h) = (info.width, info.height);
        if w == 0 || h == 0 || w > 1024 || h > 1024 {
            return None;
        }
        let color = info.color_type;
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        match color {
            png::ColorType::Rgba => rgba.extend_from_slice(&buf[..(w * h * 4) as usize]),
            png::ColorType::Rgb => {
                for px in buf[..(w * h * 3) as usize].as_chunks::<3>().0 {
                    rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                }
            }
            png::ColorType::Grayscale => {
                for &g in &buf[..(w * h) as usize] {
                    rgba.extend_from_slice(&[g, g, g, 255]);
                }
            }
            png::ColorType::GrayscaleAlpha => {
                for px in buf[..(w * h * 2) as usize].as_chunks::<2>().0 {
                    rgba.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
                }
            }
            png::ColorType::Indexed => return None,
        }
        self.register_image_rgba(w, h, &rgba)
    }

    pub fn register_image_rgba(&mut self, width: u32, height: u32, rgba: &[u8]) -> Option<u64> {
        if width == 0
            || height == 0
            || width > 1024
            || height > 1024
            || rgba.len() < (width * height * 4) as usize
        {
            return None;
        }
        if self.current_x + width > self.atlas_width {
            self.current_x = 0;
            self.current_y += self.row_height + 1;
            self.row_height = 0;
        }
        if self.current_y + height > self.atlas_height {
            return None;
        }
        let atlas_w = self.atlas_width as usize;
        for y in 0..height as usize {
            for x in 0..width as usize {
                let src = (y * width as usize + x) * 4;
                let dst =
                    ((self.current_y as usize + y) * atlas_w + self.current_x as usize + x) * 4;
                if src + 3 < rgba.len() && dst + 3 < self.atlas_texture.len() {
                    self.atlas_texture[dst] = rgba[src];
                    self.atlas_texture[dst + 1] = rgba[src + 1];
                    self.atlas_texture[dst + 2] = rgba[src + 2];
                    self.atlas_texture[dst + 3] = rgba[src + 3];
                }
            }
        }
        let id = self.next_image_id;
        self.next_image_id += 1;
        let region = ImageRegion {
            uv_x: self.current_x as f32 / self.atlas_width as f32,
            uv_y: self.current_y as f32 / self.atlas_height as f32,
            uv_w: width as f32 / self.atlas_width as f32,
            uv_h: height as f32 / self.atlas_height as f32,
            width,
            height,
        };
        self.image_regions.insert(id, region);
        image_regions().lock().insert(id, region);
        self.mark_written(width, height);
        self.current_x += width + 2;
        self.row_height = self.row_height.max(height);
        Some(id)
    }

    pub fn image_region(&self, id: u64) -> Option<ImageRegion> {
        self.image_regions.get(&id).copied()
    }

    pub fn rasterize_char_direct(&mut self, index: usize, ch: char, size: f32) {
        self.cache_glyph(index, ch, size, false);
    }

    // Luma 负责选字、字形度量和光栅化。此处仅分配纹理矩形和写入变化区。
    fn cache_glyph(&mut self, index: usize, ch: char, size: f32, fallback: bool) {
        let size = self.get_nearest_cached_font_size(size);
        let key = CharacterKey {
            font_index: index,
            character: ch,
            font_size: size as u32,
        };
        if self.character_cache.contains_key(&key) {
            return;
        }
        let Some(glyph) = self.fonts.rasterize(index, ch, size, fallback) else {
            return;
        };
        let (width, height) = (glyph.width as u32, glyph.height as u32);
        if width > self.atlas_width || height > self.atlas_height {
            return;
        }
        if self.current_x + width > self.atlas_width {
            self.current_x = 0;
            self.current_y += self.row_height + 1;
            self.row_height = 0;
        }
        if self.current_y + height > self.atlas_height {
            return;
        }
        let info = CharacterInfo {
            uv_x: self.current_x as f32 / self.atlas_width as f32,
            uv_y: self.current_y as f32 / self.atlas_height as f32,
            uv_w: width as f32 / self.atlas_width as f32,
            uv_h: height as f32 / self.atlas_height as f32,
            width: width as f32,
            height: height as f32,
            advance_x: glyph.advance,
            bearing_x: glyph.left as f32,
            bearing_y: -glyph.top as f32,
            is_color: glyph.rgba,
        };
        // 首次测量可以先于上传。新字形落位后清除尚未关联纹理坐标的布局。
        self.layouts.get_mut().clear();
        self.character_cache.insert(key, info);
        if width == 0 || height == 0 {
            return;
        }
        let stride = glyph.width * if glyph.rgba { 4 } else { 1 };
        for (y, row) in glyph.pixels.chunks_exact(stride).enumerate() {
            let start = ((self.current_y as usize + y) * self.atlas_width as usize
                + self.current_x as usize)
                * 4;
            let dest = &mut self.atlas_texture[start..start + glyph.width * 4];
            if glyph.rgba {
                dest.copy_from_slice(row);
            } else {
                for (dst, alpha) in dest.as_chunks_mut::<4>().0.iter_mut().zip(row) {
                    dst.copy_from_slice(&[255, 255, 255, *alpha]);
                }
            }
        }
        self.mark_written(width, height);
        self.current_x += width + 1;
        self.row_height = self.row_height.max(height);
    }

    pub fn get_char_info(
        &self,
        font_index: usize,
        character: char,
        font_size: f32,
    ) -> Option<&CharacterInfo> {
        let cached_size = self.get_nearest_cached_font_size(font_size);
        let key = CharacterKey {
            font_index,
            character,
            font_size: cached_size as u32,
        };

        self.character_cache.get(&key)
    }

    pub fn get_atlas_texture(&self) -> &[u8] {
        &self.atlas_texture
    }

    pub fn get_atlas_dimensions(&self) -> (u32, u32) {
        (self.atlas_width, self.atlas_height)
    }

    pub fn metrics(&self, font_index: usize, font_size: f32) -> impl FontMetrics + '_ {
        AtlasMetrics {
            atlas: self,
            font_index,
            font_size,
        }
    }

    pub fn measure_text(&self, font_index: usize, text: &str, font_size: f32) -> (f32, f32) {
        if font_index >= self.fonts.len() {
            return (0., 0.);
        }
        if text.is_empty() || text.len() > 256 {
            return typography::measure(text, &mut self.metrics(font_index, font_size));
        }
        let layout = self.layout_text(font_index, text, font_size, LayoutOptions::default());
        (layout.width, layout.height)
    }

    pub fn layout_text(
        &self,
        font_index: usize,
        text: &str,
        font_size: f32,
        options: LayoutOptions,
    ) -> Arc<TextLayout> {
        self.layouts.borrow_mut().layout(
            font_index,
            font_size,
            text,
            options,
            &mut self.metrics(font_index, font_size),
        )
    }
}

use luma_ui::typography::{
    self, FontMetrics, GlyphMetrics, LayoutOptions, LineMetrics, TextLayout,
};

struct AtlasMetrics<'a> {
    atlas: &'a FontAtlas,
    font_index: usize,
    font_size: f32,
}

impl FontMetrics for AtlasMetrics<'_> {
    fn line_metrics(&self) -> LineMetrics {
        LineMetrics {
            ascent: self.atlas.get_font_ascent(self.font_index, self.font_size),
            line_height: self
                .atlas
                .get_font_line_height(self.font_index, self.font_size),
        }
    }

    fn glyph(&mut self, character: char) -> GlyphMetrics {
        if let Some(g) = self
            .atlas
            .get_char_info(self.font_index, character, self.font_size)
        {
            GlyphMetrics {
                advance_x: g.advance_x,
                bearing_x: g.bearing_x,
                bearing_y: g.bearing_y,
                width: g.width,
                height: g.height,
                uv: [g.uv_x, g.uv_y, g.uv_w, g.uv_h],
                is_color: g.is_color,
            }
        } else {
            GlyphMetrics {
                advance_x: self
                    .atlas
                    .fonts
                    .advance(
                        self.font_index,
                        character,
                        self.atlas.get_nearest_cached_font_size(self.font_size),
                    )
                    .unwrap_or(self.font_size),
                ..Default::default()
            }
        }
    }
}

impl Default for FontAtlas {
    fn default() -> Self {
        Self::new()
    }
}

static GLOBAL_FONT_ATLAS: OnceLock<parking_lot::Mutex<FontAtlas>> = OnceLock::new();
static GLOBAL_IMAGE_REGIONS: OnceLock<parking_lot::Mutex<HashMap<u64, ImageRegion>>> =
    OnceLock::new();

fn image_regions() -> &'static parking_lot::Mutex<HashMap<u64, ImageRegion>> {
    GLOBAL_IMAGE_REGIONS.get_or_init(|| parking_lot::Mutex::new(HashMap::new()))
}

pub fn get_image_region(id: u64) -> Option<ImageRegion> {
    image_regions().lock().get(&id).copied()
}

/// Install the host's fonts before constructing the first text control.
pub fn initialize_atlas(
    make: impl FnOnce() -> FontAtlas,
) -> &'static parking_lot::Mutex<FontAtlas> {
    GLOBAL_FONT_ATLAS.get_or_init(|| parking_lot::Mutex::new(make()))
}
pub fn get_font_atlas() -> &'static parking_lot::Mutex<FontAtlas> {
    initialize_atlas(FontAtlas::new)
}

/// Ensure all characters in `text` at `font_size` are rasterized in the atlas cache.
/// Call this before rendering text to guarantee all glyphs are available.
/// This is the key function that enables on-demand rasterization of any character,
/// including CJK characters that were not in the startup precache list.
pub fn ensure_chars_rasterized(font_index: usize, text: &str, font_size: f32) {
    let atlas = get_font_atlas();
    let mut atlas_guard = atlas.lock();

    let cached_size = atlas_guard.get_nearest_cached_font_size(font_size) as u32;

    for character in text.chars() {
        let key = CharacterKey {
            font_index,
            character,
            font_size: cached_size,
        };

        // Only rasterize if not already cached
        if !atlas_guard.character_cache.contains_key(&key) {
            atlas_guard.rasterize_char_with_fallback(font_index, character, cached_size as f32);
        }
    }
}

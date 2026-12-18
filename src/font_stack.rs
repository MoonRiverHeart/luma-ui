//! Font fallback and CPU rasterization for atlas-backed and retained renderers.
//! The host owns packing and GPU uploads. One face stores one copy of its font data.
use crate::text::{Glyph, outline};
use ab_glyph::{Font, FontVec, ScaleFont, VariableFont};

#[derive(Clone, Copy, Debug)]
pub struct FontLine {
    pub ascent: f32,
    pub descent: f32,
    pub height: f32,
}

impl FontLine {
    pub(crate) fn from_font(font: &impl Font, px: f32) -> Option<Self> {
        let scale = px * font.height_unscaled() / font.units_per_em()?;
        let scaled = font.as_scaled(scale);
        Some(Self {
            ascent: scaled.ascent(),
            descent: scaled.descent(),
            height: scaled.height() + scaled.line_gap(),
        })
    }
}

/// Either an 8-bit coverage mask or a full-color glyph, tightly packed in row order.
pub struct RasterGlyph {
    pub advance: f32,
    pub left: i32,
    /// Signed Y offset from the baseline, in screen coordinates.
    pub top: i32,
    pub width: usize,
    pub height: usize,
    pub rgba: bool,
    pub pixels: Vec<u8>,
}

impl From<Glyph> for RasterGlyph {
    fn from(g: Glyph) -> Self {
        Self {
            advance: g.advance,
            left: g.left,
            top: g.top,
            width: g.width,
            height: g.mask.len().checked_div(g.width).unwrap_or_default(),
            rgba: false,
            pixels: g.mask,
        }
    }
}

struct Face {
    font: FontVec,
    #[cfg(feature = "color-glyphs")]
    source: Option<(u32, swash::CacheKey)>,
}

#[derive(Default)]
pub struct FontStack {
    faces: Vec<Face>,
    #[cfg(feature = "color-glyphs")]
    scaler: swash::scale::ScaleContext,
}

impl FontStack {
    /// Registers a font or a single face from a collection. IDs remain stable.
    pub fn add(&mut self, data: Vec<u8>, index: u32) -> Option<usize> {
        let mut font = FontVec::try_from_vec_and_index(data, index).ok()?;
        font.set_variation(b"wght", 450.);
        let face = Face {
            #[cfg(feature = "color-glyphs")]
            source: swash::FontRef::from_index(font.as_slice(), index as usize)
                .map(|f| (f.offset, f.key)),
            font,
        };
        self.faces.push(face);
        Some(self.faces.len() - 1)
    }

    pub fn len(&self) -> usize {
        self.faces.len()
    }

    pub fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }

    pub fn line_metrics(&self, id: usize, px: f32) -> Option<FontLine> {
        FontLine::from_font(&self.faces.get(id)?.font, px)
    }

    /// Advance before the corresponding bitmap is uploaded to an atlas.
    pub fn advance(&self, id: usize, ch: char, px: f32) -> Option<f32> {
        let font = &self.faces.get(id)?.font;
        let face = if font.glyph_id(ch).0 != 0 {
            font
        } else {
            &self.faces.iter().find(|f| f.font.glyph_id(ch).0 != 0)?.font
        };
        let scale = px * face.height_unscaled() / face.units_per_em()?;
        Some(face.as_scaled(scale).h_advance(face.glyph_id(ch)))
    }

    /// Resolves missing glyphs in registration order. Whitespace retains its
    /// font advance and never allocates a bitmap.
    pub fn rasterize(
        &mut self,
        id: usize,
        ch: char,
        px: f32,
        fallback: bool,
    ) -> Option<RasterGlyph> {
        if id >= self.len() || !px.is_finite() || !(0.25..=1024.).contains(&px) {
            return None;
        }
        if matches!(ch, '\n' | '\r' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}') {
            return Some(Glyph::default().into());
        }
        let query = if ch == '\t' { ' ' } else { ch };
        let face = std::iter::once(id)
            .chain((0..self.len()).filter(|&i| fallback && i != id))
            .map(|i| &self.faces[i])
            .find(|face| face.font.glyph_id(query).0 != 0);
        let Some(face) = face else {
            return Some(
                Glyph {
                    advance: px,
                    ..Glyph::default()
                }
                .into(),
            );
        };
        #[cfg(feature = "color-glyphs")]
        if matches!(ch as u32, 0x1f000..=0x1ffff | 0x2300..=0x23ff | 0x25aa..=0x27bf | 0x2b50..=0x2b55)
            && let Some(bitmap) = color_glyph(&mut self.scaler, face, ch, px)
        {
            return Some(bitmap);
        }
        let mut glyph = outline(&face.font, query, px)?;
        if ch == '\t' {
            glyph.advance *= 4.;
        }
        Some(glyph.into())
    }
}

#[cfg(feature = "color-glyphs")]
fn color_glyph(
    context: &mut swash::scale::ScaleContext,
    face: &Face,
    ch: char,
    px: f32,
) -> Option<RasterGlyph> {
    use swash::scale::{Render, Source, StrikeWith, image::Content};
    let (offset, key) = face.source?;
    let font = swash::FontRef {
        data: face.font.as_slice(),
        offset,
        key,
    };
    let id = font.charmap().map(ch);
    let mut scaler = context.builder(font).size(px).build();
    let image = Render::new(&[
        Source::ColorOutline(0),
        Source::ColorBitmap(StrikeWith::BestFit),
    ])
    .render(&mut scaler, id)?;
    if image.content != Content::Color {
        return None;
    }
    Some(RasterGlyph {
        advance: font.glyph_metrics(&[]).advance_width(id) * px
            / font.metrics(&[]).units_per_em as f32,
        left: image.placement.left,
        top: -image.placement.top,
        width: image.placement.width as usize,
        height: image.placement.height as usize,
        rgba: true,
        pixels: image.data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_font_and_missing_face_leave_stack_usable() {
        let mut stack = FontStack::default();
        assert!(stack.add(vec![1, 2, 3], 0).is_none());
        assert!(stack.is_empty());
        assert!(stack.line_metrics(0, 16.).is_none());
        assert!(stack.rasterize(0, '文', 16., true).is_none());
    }
}

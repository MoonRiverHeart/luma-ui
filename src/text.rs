use ab_glyph::{Font, FontRef, ScaleFont, VariableFont};
use fontdb::{Database, Family, ID, Query, Weight};
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct Glyph {
    pub advance: f32,
    pub left: i32,
    pub top: i32,
    pub width: usize,
    pub mask: Vec<u8>,
}

type Key = (char, u16, usize);

pub(crate) struct Fonts {
    db: Database,
    faces: [[Option<ID>; 2]; 4],
    cache: HashMap<Key, Glyph>,
    lines: [std::cell::OnceCell<(f32, f32)>; 4],
}

impl Default for Fonts {
    fn default() -> Self {
        let mut db = Database::new();
        db.load_system_fonts();
        let query = |families: &[Family], weight| {
            db.query(&Query {
                families,
                weight,
                ..Query::default()
            })
        };
        let faces = [Weight::NORMAL, Weight::BOLD].map(|weight| {
            use Family::*;
            let latin = query(
                &[
                    Name("Inter"),
                    Name("Adwaita Sans"),
                    Name("Segoe UI"),
                    Name("Helvetica Neue"),
                    Name("Noto Sans"),
                    SansSerif,
                    Name("DejaVu Sans"),
                ],
                weight,
            )
            .or_else(|| db.faces().next().map(|face| face.id));
            let cjk = query(
                &[
                    Name("PingFang SC"),
                    Name("Microsoft YaHei UI"),
                    Name("Microsoft YaHei"),
                    Name("Noto Sans CJK SC"),
                    Name("Source Han Sans SC"),
                    Name("WenQuanYi Micro Hei"),
                    Name("SimHei"),
                    Name("SimSun"),
                ],
                weight,
            );
            [latin, cjk]
        });
        let serif = [Weight::NORMAL, Weight::BOLD].map(|weight| {
            use Family::*;
            let fallback = faces[usize::from(weight == Weight::BOLD)];
            [
                query(
                    &[
                        Name("Georgia"),
                        Name("Liberation Serif"),
                        Name("Times New Roman"),
                        Serif,
                    ],
                    weight,
                )
                .or(fallback[0]),
                query(
                    &[
                        Name("Songti SC"),
                        Name("Noto Serif CJK SC"),
                        Name("Source Han Serif SC"),
                        Name("SimSun"),
                    ],
                    weight,
                )
                .or(fallback[1]),
            ]
        });
        let faces = [faces[0], faces[1], serif[0], serif[1]];
        Self {
            db,
            faces,
            cache: HashMap::new(),
            lines: Default::default(),
        }
    }
}

impl Fonts {
    pub fn from_bytes(data: Vec<u8>) -> Option<Self> {
        let mut db = Database::new();
        db.load_font_data(data);
        let id = db.faces().next()?.id;
        Some(Self {
            db,
            faces: [[Some(id), None]; 4],
            cache: HashMap::new(),
            lines: Default::default(),
        })
    }

    pub fn line_metrics(&self, px: f32, bold: bool, serif: bool) -> (f32, f32) {
        let index = usize::from(bold) + 2 * usize::from(serif);
        let &(ascent, height) = self.lines[index].get_or_init(|| {
            self.faces[index]
                .iter()
                .flatten()
                .find_map(|&id| {
                    self.db.with_face_data(id, |data, index| {
                        let font = FontRef::try_from_slice_and_index(data, index).ok()?;
                        let line = crate::FontLine::from_font(&font, 1.)?;
                        Some((line.ascent, line.height))
                    })?
                })
                .unwrap_or((0.85, 1.2))
        });
        (px * ascent, px * height)
    }

    pub fn glyph(&mut self, ch: char, px: f32, bold: bool, serif: bool) -> &Glyph {
        // Quantize fractional DPI sizes and bound cache growth across resizes.
        let size = (px * 4.).round().clamp(1., 1024.) as u16;
        let index = usize::from(bold) + 2 * usize::from(serif);
        let key = (ch, size, index);
        if self.cache.len() >= 2048 {
            self.cache.clear();
        }
        self.cache.entry(key).or_insert_with(|| {
            let px = size as f32 / 4.;
            let mut faces = self.faces[index];
            if ch as u32 >= 0x2e80 {
                faces.reverse();
            }
            for id in faces.into_iter().flatten() {
                let glyph = self.db.with_face_data(id, |data, index| {
                    let mut font = FontRef::try_from_slice_and_index(data, index).ok()?;
                    font.set_variation(b"wght", if bold { 680. } else { 450. });
                    outline(&font, ch, px)
                });
                if let Some(Some(glyph)) = glyph {
                    return glyph;
                }
            }
            Glyph {
                advance: px,
                ..Glyph::default()
            }
        })
    }
}

pub(crate) fn outline(font: &impl Font, ch: char, px: f32) -> Option<Glyph> {
    let id = font.glyph_id(ch);
    if id.0 == 0 {
        return None;
    }
    let scale = px * font.height_unscaled() / font.units_per_em()?;
    let scaled = font.as_scaled(scale);
    let mut glyph = Glyph {
        advance: scaled.h_advance(id),
        ..Glyph::default()
    };
    if let Some(outline) = font.outline_glyph(id.with_scale(scale)) {
        let b = outline.px_bounds();
        glyph.left = b.min.x as i32;
        glyph.top = b.min.y as i32;
        glyph.width = b.width() as usize;
        glyph.mask.resize(glyph.width * b.height() as usize, 0);
        outline.draw(|x, y, a| {
            glyph.mask[y as usize * glyph.width + x as usize] = (a * 255.).round() as u8;
        });
    }
    Some(glyph)
}

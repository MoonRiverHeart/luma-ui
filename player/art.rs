use luma_ui::{Color, Painter, Pixmap, Rect, Ui};
use tiny_skia::{FillRule, FilterQuality, IntRect, Mask, PathBuilder, PixmapPaint, Transform};

pub const INK: Color = 0xf6f5ff;
pub const DIM: Color = 0xaaa9c1;
pub const ACCENT: Color = 0xb9a5ff;
pub const PINK: Color = 0xff86aa;

pub struct Art {
    sheet: Pixmap,
    thumbs: Vec<Pixmap>,
    cover: Option<(usize, Pixmap)>,
    background: Option<(usize, Pixmap)>,
}

impl Art {
    pub fn new() -> Self {
        Self {
            sheet: Pixmap::decode_png(include_bytes!("assets/covers.png")).unwrap(),
            thumbs: vec![],
            cover: None,
            background: None,
        }
    }

    fn tile(&self, id: usize, size: u32, radius: f32) -> Pixmap {
        let cell = self.sheet.width() / 3;
        let x = id as u32 % 3 * cell;
        let y = id as u32 / 3 * cell;
        let tile = self
            .sheet
            .clone_rect(IntRect::from_xywh(x as i32 + 2, y as i32 + 2, cell - 4, cell - 4).unwrap())
            .unwrap();
        let mut out = Pixmap::new(size, size).unwrap();
        let scale = size as f32 / tile.width() as f32;
        let mask_path = Rect::new(0., 0., size as f32, size as f32)
            .rounded_path(radius)
            .unwrap();
        let mut mask = Mask::new(size, size).unwrap();
        mask.fill_path(&mask_path, FillRule::Winding, true, Transform::identity());
        out.draw_pixmap(
            0,
            0,
            tile.as_ref(),
            &PixmapPaint {
                quality: FilterQuality::Bicubic,
                ..Default::default()
            },
            Transform::from_scale(scale, scale),
            Some(&mask),
        );
        out
    }

    pub fn thumb(&mut self, p: &mut Painter, id: usize, r: Rect) {
        let px = (r.w * p.scale()).round().max(1.) as u32;
        if self
            .thumbs
            .first()
            .is_none_or(|img| !p.is_resizing() && img.width() != px)
        {
            self.thumbs = (0..6).map(|i| self.tile(i, px, 7. * p.scale())).collect();
        }
        p.image_fit(r, &self.thumbs[id]);
    }

    pub fn album(&mut self, p: &mut Painter, id: usize, r: Rect) {
        let px = (r.w * p.scale()).round().max(1.) as u32;
        if self
            .cover
            .as_ref()
            .is_none_or(|(i, img)| *i != id || (!p.is_resizing() && img.width() != px))
        {
            self.cover = Some((id, self.tile(id, px, 17. * p.scale())));
        }
        p.image_fit(r, &self.cover.as_ref().unwrap().1);
    }

    pub fn backdrop(&mut self, p: &mut Painter, id: usize) {
        let w = (p.bounds().w * p.scale()).round() as u32;
        let h = (p.bounds().h * p.scale()).round() as u32;
        if self.background.as_ref().is_none_or(|(i, b)| {
            *i != id || (!p.is_resizing() && (b.width() != w || b.height() != h))
        }) {
            let mut pic = Pixmap::new(w, h).unwrap();
            let [top, low]: [[f32; 3]; 2] = [
                [[38., 43., 88.], [84., 43., 78.]],
                [[85., 50., 19.], [74., 23., 24.]],
                [[6., 54., 57.], [14., 45., 65.]],
                [[68., 48., 93.], [66., 28., 67.]],
                [[17., 64., 94.], [30., 31., 67.]],
                [[91., 33., 24.], [69., 21., 30.]],
            ][id];
            // Gaussian falloff is separable. Only the two axes need exponentials.
            let columns: Vec<_> = (0..w)
                .map(|col| {
                    let x = col as f32 / w as f32;
                    (
                        (-11. * (x - 0.19).powi(2)).exp(),
                        (-14. * (x - 0.21).powi(2)).exp(),
                    )
                })
                .collect();
            for (row, pixels) in pic.data_mut().chunks_exact_mut(w as usize * 4).enumerate() {
                let y = row as f32 / h as f32;
                let ay = (-6. * (y - 0.05).powi(2)).exp();
                let by = (-12. * (y - 0.57).powi(2)).exp();
                for (px, (ax, bx)) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(&columns) {
                    let a = ax * ay;
                    let b = bx * by;
                    for k in 0..3 {
                        px[k] = ([16., 16., 26.][k] + top[k] * a + low[k] * b) as u8;
                    }
                    px[3] = 255;
                }
            }
            self.background = Some((id, pic));
        }
        p.background(&self.background.as_ref().unwrap().1);
    }
}

#[derive(Clone, Copy)]
pub enum Icon {
    Play,
    Pause,
    Skip(f32),
    Heart(bool),
    Shuffle,
    Repeat(bool),
    Speaker(bool),
    Headphones,
    Plus,
}

impl Icon {
    pub fn draw(self, p: &mut Painter, x: f32, y: f32, c: Color) {
        match self {
            Self::Play | Self::Skip(_) => {
                let (a, b, h) = match self {
                    Self::Skip(d) => (-8. * d, 5. * d, 8.),
                    _ => (-7., 12., 11.5),
                };
                let mut path = PathBuilder::new();
                path.move_to(x + a, y - h);
                path.line_to(x + b, y);
                path.line_to(x + a, y + h);
                path.close();
                let path = path.finish().unwrap();
                p.path(&path, c);
                p.stroke(&path, 1.8, c);
                if let Self::Skip(d) = self {
                    p.line(&[(x + 8. * d, y - 8.), (x + 8. * d, y + 8.)], 2.8, c);
                }
            }
            Self::Pause => {
                for dx in [-6., 6.] {
                    p.rounded(Rect::new(x + dx - 3., y - 11., 6., 22.), 2., c);
                }
            }
            Self::Heart(on) => {
                let mut h = PathBuilder::new();
                h.move_to(x, y + 8.8);
                h.cubic_to(x - 3., y + 6., x - 10., y + 2., x - 10., y - 3.);
                h.cubic_to(x - 10., y - 9., x - 4., y - 11., x, y - 6.);
                h.cubic_to(x + 4., y - 11., x + 10., y - 9., x + 10., y - 3.);
                h.cubic_to(x + 10., y + 2., x + 3., y + 6., x, y + 8.8);
                let h = h.finish().unwrap();
                if on {
                    p.path(&h, c);
                }
                p.stroke(&h, 1.85, c);
            }
            Self::Plus => {
                p.line(&[(x - 6., y), (x + 6., y)], 1.9, c);
                p.line(&[(x, y - 6.), (x, y + 6.)], 1.9, c);
            }
            Self::Shuffle => {
                p.line(
                    &[
                        (x - 10., y + 6.),
                        (x - 6., y + 6.),
                        (x + 4., y - 6.),
                        (x + 10., y - 6.),
                    ],
                    1.9,
                    c,
                );
                p.line(
                    &[(x - 10., y - 6.), (x - 6., y - 6.), (x - 3.5, y - 3.)],
                    1.9,
                    c,
                );
                p.line(
                    &[(x + 1.5, y + 3.), (x + 4., y + 6.), (x + 10., y + 6.)],
                    1.9,
                    c,
                );
                for dy in [6., -6.] {
                    p.line(
                        &[
                            (x + 7., y + dy - 3.),
                            (x + 10., y + dy),
                            (x + 7., y + dy + 3.),
                        ],
                        1.9,
                        c,
                    );
                }
            }
            Self::Repeat(one) => {
                for d in [1., -1.] {
                    let mut a = PathBuilder::new();
                    a.move_to(x - 10. * d, y + d);
                    a.quad_to(x - 10. * d, y - 6. * d, x - 4. * d, y - 6. * d);
                    a.line_to(x + 8. * d, y - 6. * d);
                    p.stroke(&a.finish().unwrap(), 1.85, c);
                    p.line(
                        &[
                            (x + 5. * d, y - 9. * d),
                            (x + 8. * d, y - 6. * d),
                            (x + 5. * d, y - 3. * d),
                        ],
                        1.85,
                        c,
                    );
                }
                if one {
                    p.line(
                        &[(x - 1.6, y - 1.2), (x + 0.5, y - 2.7), (x + 0.5, y + 2.7)],
                        1.55,
                        c,
                    );
                }
            }
            Self::Speaker(muted) => {
                p.line(
                    &[
                        (x - 10., y - 3.5),
                        (x - 6., y - 3.5),
                        (x - 1., y - 8.),
                        (x - 1., y + 8.),
                        (x - 6., y + 3.5),
                        (x - 10., y + 3.5),
                        (x - 10., y - 3.5),
                    ],
                    1.8,
                    c,
                );
                if muted {
                    for d in [1., -1.] {
                        p.line(&[(x + 4., y - 3. * d), (x + 10., y + 3. * d)], 1.9, c);
                    }
                } else {
                    for r in [4., 8.] {
                        let mut arc = PathBuilder::new();
                        arc.move_to(x + r * 0.85, y - r * 0.85);
                        arc.quad_to(x + r * 1.6, y, x + r * 0.85, y + r * 0.85);
                        p.stroke(&arc.finish().unwrap(), 1.8, c);
                    }
                }
            }
            Self::Headphones => {
                let mut a = PathBuilder::new();
                a.move_to(x - 9., y + 4.);
                a.line_to(x - 9., y);
                a.cubic_to(x - 9., y - 12., x + 9., y - 12., x + 9., y);
                a.line_to(x + 9., y + 4.);
                p.stroke(&a.finish().unwrap(), 1.8, c);
                for dx in [-7., 7.] {
                    p.stroke(
                        &Rect::new(x + dx - 2., y, 4., 8.).rounded_path(1.5).unwrap(),
                        1.8,
                        c,
                    );
                }
            }
        }
    }

    pub fn button(self, ui: &mut Ui, x: f32, y: f32, color: Color) -> bool {
        let t = ui.theme;
        let r = Rect::new(x - 19., y - 19., 38., 38.);
        ui.clickable(r, |p, hover, down| {
            if hover {
                p.control(r, 12., if down { t.border } else { t.soft });
            }
            self.draw(p, x, y, if hover { t.text } else { color });
        })
    }
}

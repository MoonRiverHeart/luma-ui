use crate::{Color, Rect as R, Text as Label, Ui};

/// Accept six RGB digits and an optional leading #.
pub fn parse_hex(hex: &str) -> Option<Color> {
    let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(s, 16).ok()
}
const CHIPS: [Color; 40] = [
    0xffffff, 0xcbd5e1, 0x94a3b8, 0x64748b, 0x475569, 0x334155, 0x1e293b, 0x131519, 0x0e141d,
    0x000000, 0xffb6bd, 0xffbf98, 0xffe4a1, 0xd4eda3, 0x9fe8bd, 0x85e7de, 0x99ddff, 0xabc5ff,
    0xc7b3ff, 0xffb6ef, 0xff747c, 0xff9c56, 0xf6cb51, 0xa3cf54, 0x38d795, 0x2fd9c6, 0x56c6f5,
    0x6699ff, 0xa382ff, 0xea7ac5, 0xb52640, 0xb64c15, 0x89560b, 0x42751e, 0x08703c, 0x00766b,
    0x075e86, 0x204dac, 0x6941bc, 0xa12679,
];

impl Ui<'_> {
    /// A labelled swatch for choosing which colour to edit.
    pub fn color_swatch(&mut self, a: R, label: &str, c: Color, selected: bool) -> bool {
        let t = self.theme;
        self.clickable(a, |p, h, _| {
            p.control(
                a,
                8.,
                if selected {
                    t.accent
                } else if h {
                    t.muted
                } else {
                    t.border
                },
            );
            p.control(a.inset(1.), 7., if selected { t.soft } else { t.surface });
            p.circle(a.x + 21., a.cy(), 9., t.border);
            p.circle(a.x + 21., a.cy(), 8., c);
            p.text(
                R::new(a.x + 40., a.y, a.w - 48., a.h),
                label,
                Label::new(14., if selected { t.accent } else { t.text }),
            );
        })
    }

    /// RGB palette with a hex editor. Keep the input string across frames
    /// so incomplete edits do not replace the last valid colour. Returns a
    /// valid new colour only on change. Allow at least 210 × 324 logical px.
    pub fn color_picker(&mut self, area: R, hex: &mut String) -> Option<Color> {
        let value = parse_hex(hex).unwrap_or(self.theme.muted);
        let mut typed = None;
        let chosen = self.color_picker_with(area, value, |ui, field| {
            if ui.at(field, |ui| ui.input(hex, "#RRGGBB")) {
                typed = parse_hex(hex);
            }
        });
        if let Some(c) = chosen {
            *hex = format!("#{c:06X}");
        }
        chosen.or(typed)
    }

    /// Palette with a custom editor slot beside the preview. The caller
    /// handles edits in the slot. Only swatches and sliders return a colour.
    pub fn color_picker_with(
        &mut self,
        area: R,
        value: Color,
        editor: impl FnOnce(&mut Self, R),
    ) -> Option<Color> {
        let t = self.theme;
        let (x, top, w) = (area.x, area.y, area.w);
        self.paint.control(R::new(x, top, 41., 37.), 7., t.border);
        self.paint
            .control(R::new(x + 1., top + 1., 39., 35.), 6., value);
        editor(self, R::new(x + 50., top, w - 50., 37.));
        let mut changed = None;
        let sw = (w + 5.) / 10.;
        for (i, &c) in CHIPS.iter().enumerate() {
            let chip = R::new(
                x + (i % 10) as f32 * sw,
                top + 56. + (i / 10) as f32 * 32.,
                sw - 5.,
                27.,
            );
            if self.clickable(chip, |p, hover, _| {
                let selected = hover || c == value;
                p.control(chip, 6., if selected { t.text } else { t.border });
                p.control(chip.inset(if selected { 2. } else { 1. }), 5., c);
            }) {
                changed = Some(c);
            }
        }
        let mut components = value.to_be_bytes();
        for (i, label) in ["R", "G", "B"].iter().enumerate() {
            let by = top + 204. + i as f32 * 42.;
            let mut v = f32::from(components[i + 1]);
            self.paint
                .text(R::new(x, by, 24., 30.), label, Label::new(13., t.muted));
            if self.at(R::new(x + 25., by, w - 74., 30.), |ui| {
                ui.slider(&mut v, 0.0..=255.0)
            }) {
                components[i + 1] = v.round() as u8;
                changed = Some(u32::from_be_bytes(components));
            }
            self.paint.text(
                R::new(x + w - 44., by, 44., 30.),
                &format!("{v:.0}"),
                Label::new(13., t.muted).right(),
            );
        }

        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Context, Event, Key, Pixmap};

    #[test]
    fn typed_rgb_preserves_partial_edits_and_swatches_sync_hex() {
        let mut ctx = Context::default();
        let mut pixels = Pixmap::new(400, 330).unwrap();
        let mut frame = |ctx: &mut Context, s: &mut String| {
            let mut result = None;
            ctx.render(&mut pixels, 1., |ui| {
                result = ui.color_picker(ui.bounds(), s)
            });
            result
        };
        let mut s = String::from("#AA0011");
        assert_eq!(frame(&mut ctx, &mut s), None);
        for e in [
            Event::Move(110., 18.),
            Event::Down,
            Event::Up,
            Event::Key(Key::SelectAll),
            Event::Text("#ffc".into()),
        ] {
            ctx.event(e);
        }
        assert_eq!(frame(&mut ctx, &mut s), None);
        assert_eq!(s, "#ffc");
        ctx.event(Event::Text("ADF".into()));
        assert_eq!(frame(&mut ctx, &mut s), Some(0xffcadf));
        for e in [Event::Move(19., 65.), Event::Down, Event::Up] {
            ctx.event(e);
        }
        assert_eq!(frame(&mut ctx, &mut s), Some(0xffffff));
        assert_eq!(s, "#FFFFFF");
        assert_eq!(parse_hex("#GGFF00"), None);
        assert_eq!(parse_hex("abcd"), None);
    }
}

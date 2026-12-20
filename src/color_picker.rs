//! RGBA controls for immediate and retained UIs. Channel values are normalized
//! floats. HEX uses CSS channel order (#RRGGBBAA) without a color space change.

use crate::{Color, Rect, Text, Theme, Ui, controls::ControlPainter, mix};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba([f32; 4]);

impl Rgba {
    pub fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self([r, g, b, a].map(unit))
    }

    pub fn channels(self) -> [f32; 4] {
        self.0
    }

    pub fn set(&mut self, channel: Channel, value: f32) {
        self.0[channel as usize] = unit(value);
    }

    pub fn rgb(self) -> Color {
        self.packed() >> 8
    }

    pub fn packed(self) -> u32 {
        u32::from_be_bytes(self.0.map(|v| (v * 255.).round() as u8))
    }

    pub fn from_packed(rgba: u32) -> Self {
        Self(rgba.to_be_bytes().map(|v| v as f32 / 255.))
    }

    /// A six-digit string has full opacity. No partial input is accepted.
    pub fn parse_hex(text: &str) -> Option<Self> {
        let hex = text.trim();
        let digits = hex.strip_prefix('#').unwrap_or(hex);
        match digits.len() {
            6 => Some(Self::from_packed((crate::parse_hex(digits)? << 8) | 255)),
            8 if digits.bytes().all(|b| b.is_ascii_hexdigit()) => {
                Some(Self::from_packed(u32::from_str_radix(digits, 16).ok()?))
            }
            _ => None,
        }
    }

    pub fn hex(self) -> String {
        format!("#{:08X}", self.packed())
    }

    /// Hue in degrees, saturation, value and alpha in [0, 1]. Grays have hue 0.
    pub fn hsva(self) -> [f32; 4] {
        let [r, g, b, a] = self.0;
        let v = r.max(g).max(b);
        let delta = v - r.min(g).min(b);
        if delta == 0. {
            return [0., 0., v, a];
        }
        let h = if v == r {
            (g - b) / delta
        } else if v == g {
            2. + (b - r) / delta
        } else {
            4. + (r - g) / delta
        };
        [h.rem_euclid(6.) * 60., delta / v, v, a]
    }

    pub fn from_hsva([h, s, v, a]: [f32; 4]) -> Self {
        let h = if h.is_finite() {
            h.rem_euclid(360.) / 60.
        } else {
            0.
        };
        let v = unit(v);
        let c = v * unit(s);
        let x = c * (1. - (h % 2. - 1.).abs());
        let [r, g, b] = match h as usize % 6 {
            0 => [c, x, 0.],
            1 => [x, c, 0.],
            2 => [0., c, x],
            3 => [0., x, c],
            4 => [x, 0., c],
            _ => [c, 0., x],
        }
        .map(|n| n + v - c);
        Self::new(r, g, b, a)
    }

    /// Composite over an opaque RGB background, using the same sRGB channel
    /// interpolation and rounding as the picker preview.
    pub fn over(self, background: Color) -> Color {
        mix(background, self.rgb(), self.0[3])
    }

    /// Show the actual transparency over a checkerboard, including alpha zero.
    pub fn preview(self, p: &mut impl ControlPainter, rect: Rect) {
        if self.0[3] == 1. {
            p.rounded(rect, 0., self.rgb());
            return;
        }
        for y in 0..4 {
            for x in 0..6 {
                let (w, h) = (rect.w / 6., rect.h / 4.);
                let left = rect.x + x as f32 * w;
                let top = rect.y + y as f32 * h;
                let cell = Rect::new(
                    left,
                    top,
                    (w + 1.).min(rect.right() - left),
                    (h + 1.).min(rect.bottom() - top),
                );
                p.rounded(cell, 0., self.over(checker(x, y)));
            }
        }
    }
}

fn checker(x: usize, y: usize) -> Color {
    if (x + y).is_multiple_of(2) {
        0xa1a4ac
    } else {
        0xf0f1f5
    }
}

fn unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0., 1.)
    } else {
        0.
    }
}

/// Parse normalized channel input without clamping an unfinished draft.
pub fn parse_channel(text: &str, allow_hdr: bool) -> Option<f32> {
    text.trim()
        .parse::<f32>()
        .ok()
        .filter(|n| n.is_finite() && *n >= 0. && (allow_hdr || *n <= 1.))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Red,
    Green,
    Blue,
    Alpha,
}

impl Channel {
    pub const ALL: [Self; 4] = [Self::Red, Self::Green, Self::Blue, Self::Alpha];
    pub fn label(self) -> &'static str {
        ["R", "G", "B", "A"][self as usize]
    }

    /// Paint a channel gradient in the same coordinates used by SliderTrack.
    pub fn paint(
        self,
        p: &mut impl ControlPainter,
        rect: Rect,
        t: Theme,
        color: Rgba,
        active: bool,
    ) {
        self.paint_grip(p, rect, t, color, u8::from(active) as f32)
    }

    fn paint_grip(
        self,
        p: &mut impl ControlPainter,
        rect: Rect,
        t: Theme,
        color: Rgba,
        emphasis: f32,
    ) {
        let radius = 10_f32.min(rect.h / 2.).min((rect.w / 2. - 0.5).max(0.));
        if radius <= 0. {
            return;
        }
        let width = rect.w - 2. * radius;
        let left = rect.x + radius;
        let n = (width / 4.).ceil().clamp(1., 64.) as usize;
        let step = width / n as f32;
        let mut sample = color;
        // End caps extend beyond the gradient, within the thumb's travel margin.
        if p.style().control_radius.is_some() {
            let cap = radius.min(5.);
            for end in [0., 1.] {
                sample.set(self, end);
                p.circle(left + width * end, rect.cy(), cap, sample.over(t.soft));
            }
        }
        for x in 0..n {
            let v = (x as f32 + 0.5) / n as f32;
            sample.set(self, v);
            // Cover the following stripe's antialiased edge without painting past
            // the track. Otherwise the background leaks through subpixel seams.
            let offset = step * x as f32;
            let stripe = Rect::new(
                left + offset,
                rect.cy() - 5.,
                (step + 1.).min(width - offset),
                10.,
            );
            if self == Self::Alpha {
                for row in 0..2 {
                    let h = if row == 0 { 6. } else { 5. };
                    let r = Rect::new(stripe.x, stripe.y + 5. * row as f32, stripe.w, h);
                    p.rounded(r, 0., mix(checker(x, row), sample.rgb(), v));
                }
            } else {
                p.rounded(stripe, 0., sample.rgb());
            }
        }
        let cx = left + width * color.0[self as usize];
        p.circle(
            cx,
            rect.cy(),
            (radius + emphasis).min(rect.h * 0.5),
            mix(t.border, t.accent, emphasis.min(1.)),
        );
        p.circle(cx, rect.cy(), radius * 0.82, t.surface);
        p.circle(cx, rect.cy(), radius * 0.56, color.rgb());
    }
}

/// Shared row dimensions, relative to the supplied rectangle's origin.
#[derive(Clone, Copy, Debug)]
pub struct PickerLayout {
    pub title: Rect,
    pub preview: Rect,
    pub labels: [Rect; 4],
    pub sliders: [Rect; 4],
    pub inputs: [Rect; 4],
}

impl PickerLayout {
    pub fn height(alpha: bool) -> f32 {
        if alpha { 162. } else { 130. }
    }
    pub fn new(area: Rect) -> Self {
        let preview_width = 48_f32.min(area.w * 0.28);
        let input_width = (area.w * 0.34).clamp(68., 92.).min(area.w);
        let cell = |i: usize, x, w| Rect::new(x, area.y + 34. + 32. * i as f32, w, 28.);
        Self {
            title: Rect::new(area.x, area.y, area.w - preview_width - 6., 28.),
            preview: Rect::new(area.right() - preview_width, area.y, preview_width, 28.),
            labels: std::array::from_fn(|i| cell(i, area.x, 18.)),
            sliders: std::array::from_fn(|i| cell(i, area.x + 18., area.w - input_width - 26.)),
            inputs: std::array::from_fn(|i| cell(i, area.right() - input_width, input_width)),
        }
    }
}

/// Persist this alongside the edited value so partial HEX and numeric input
/// survive until the next frame. Use [ColorPicker::set_color] to bind a new item.
pub struct ColorPicker {
    color: Rgba,
    hex: String,
    inputs: [String; 4],
}

impl ColorPicker {
    pub fn new(color: Rgba) -> Self {
        Self {
            color,
            hex: color.hex(),
            inputs: color.channels().map(format_channel),
        }
    }
    pub fn color(&self) -> Rgba {
        self.color
    }
    pub fn set_color(&mut self, color: Rgba) {
        *self = Self::new(color);
    }
}

fn format_channel(v: f32) -> String {
    format!("{v:.4}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .into()
}

impl Ui<'_> {
    /// Draw the HEX editor, four interactive channel sliders and numeric fields.
    /// The color remains full precision between edits. Returns true on change.
    pub fn rgba_picker(&mut self, state: &mut ColorPicker) -> bool {
        let height = PickerLayout::height(true);
        let area = self.take(height);
        if area.h < height || area.w < 108. {
            return false;
        }
        let layout = PickerLayout::new(area);
        let old = state.color;
        let edit = self.at(layout.title, |ui| ui.input(&mut state.hex, "#RRGGBBAA"));
        if let Some(color) = Rgba::parse_hex(&state.hex) {
            if edit {
                state.color = color;
                state.inputs = color.channels().map(format_channel);
            }
        } else {
            mark_invalid(self, layout.title);
        }
        for (i, channel) in Channel::ALL.into_iter().enumerate() {
            self.paint.text(
                layout.labels[i],
                channel.label(),
                Text::new(14., self.theme.muted),
            );
            let mut value = state.color.0[i];
            if self.at(layout.sliders[i], |ui| {
                ui.slider_with(&mut value, 0.0..=1.0, |ui, rect, fraction, active| {
                    let mut color = state.color;
                    color.set(channel, fraction);
                    if ui.motion_mode() == crate::MotionMode::Expressive {
                        let grab = ui
                            .input
                            .active
                            .is_some_and(|i| i + 1 == ui.input.hits.len());
                        let (h, d) =
                            ui.react(crate::motion::Role::Slider, rect, active, grab, false);
                        channel.paint_grip(&mut ui.paint, rect, ui.theme, color, h + 1.5 * d);
                    } else {
                        channel.paint(&mut ui.paint, rect, ui.theme, color, active);
                    }
                })
            }) {
                state.color.set(channel, value);
                state.hex = state.color.hex();
                state.inputs[i] = format_channel(value);
            }
            let edit = self.at(layout.inputs[i], |ui| ui.input(&mut state.inputs[i], "0"));
            if let Some(value) = parse_channel(&state.inputs[i], false) {
                if edit {
                    state.color.set(channel, value);
                    state.hex = state.color.hex();
                }
            } else {
                mark_invalid(self, layout.inputs[i]);
            }
        }
        state.color.preview(&mut self.paint, layout.preview);
        if old != state.color {
            self.request_redraw();
        }
        old != state.color
    }
}

fn mark_invalid(ui: &mut Ui<'_>, r: Rect) {
    ui.paint
        .rounded(Rect::new(r.x, r.bottom() - 2., r.w, 2.), 1., 0xe15a55);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Context, Event, Key, Pixmap};

    #[test]
    fn preview_over_white_and_black_uses_normalized_alpha() {
        let blue = Rgba::from_packed(0x64bef5cc);
        assert_eq!(blue.over(0xffffff), 0x83cbf7);
        assert_eq!(blue.over(0), 0x5098c4);
        assert_eq!(Rgba::from_packed(0x11223300).over(0x445566), 0x445566);
        assert_eq!(Rgba::from_packed(0x112233ff).over(0x445566), 0x112233);
    }

    #[test]
    fn hex_hsv_and_alpha_round_trip() {
        for value in [
            0x00000000, 0xffff00ab, 0x41cccc00, 0x112345ef, 0x555555ff, 0xfe00ad89,
        ] {
            let color = Rgba::from_packed(value);
            assert_eq!(Rgba::parse_hex(&color.hex()), Some(color));
            assert_eq!(Rgba::from_hsva(color.hsva()).packed(), value);
        }
        assert_eq!(Rgba::from_hsva([-120., 1., 1., 0.5]).packed(), 0x0000ff80);
        assert_eq!(Rgba::parse_hex("aabbcc").unwrap().packed(), 0xaabbccff);
        assert_eq!(Rgba::parse_hex("##123456"), None);
        assert_eq!(parse_channel("1.2", false), None);
        assert_eq!(parse_channel("1.2", true), Some(1.2));
        assert_eq!(parse_channel("NaN", true), None);
    }

    #[test]
    fn adjacent_gradient_segments_cover_fractional_pixel_boundaries() {
        let mut image = Pixmap::new(260, 50).unwrap();
        Context::default().render(&mut image, 1., |ui| {
            ui.clear(0);
            Channel::Red.paint(
                &mut ui.paint,
                Rect::new(10.25, 6., 218.5, 28.),
                ui.theme,
                Rgba::new(0., 1., 0., 1.),
                false,
            );
        });
        for x in 35..215 {
            assert!(image.pixel(x, 20).unwrap().green() >= 250, "seam at {x}");
        }
    }

    #[test]
    fn partial_hex_channel_typing_and_alpha_drag() {
        let mut ctx = Context::default();
        let mut image = Pixmap::new(340, 220).unwrap();
        let mut state = ColorPicker::new(Rgba::from_packed(0x112233ff));
        let mut draw = |events: Vec<Event>| {
            for event in events {
                ctx.event(event);
            }
            let mut changed = false;
            ctx.render(&mut image, 1., |ui| changed = ui.rgba_picker(&mut state));
            (changed, state.color().packed())
        };
        assert_eq!(draw(vec![]), (false, 0x112233ff));
        let tab = || Event::Tab { reverse: false };
        assert_eq!(
            draw(vec![
                tab(),
                Event::Key(Key::SelectAll),
                Event::Text("#aabb".into())
            ]),
            (false, 0x112233ff)
        );
        assert_eq!(draw(vec![Event::Text("cc99".into())]), (true, 0xaabbcc99));
        assert_eq!(
            draw(vec![
                tab(),
                tab(),
                Event::Key(Key::SelectAll),
                Event::Text("1".into())
            ]),
            (true, 0xffbbcc99)
        );
        assert_eq!(
            draw(vec![
                Event::Move(150., 164.),
                Event::Down,
                Event::Move(0., 164.),
                Event::Up
            ]),
            (true, 0xffbbcc00)
        );
        assert_eq!(state.hex, "#FFBBCC00");
    }
}

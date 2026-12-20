//! Per-view appearance. A style is just data, with no global registry.
use crate::{Color, Rect, Text, Theme, Ui};

/// Copy a preset with struct update syntax to define another style.
/// Radius overrides are in logical pixels and clamped to half the short side.
/// None keeps the component's own radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub light: Theme,
    pub dark: Theme,
    pub control_radius: Option<f32>,
    pub panel_radius: Option<f32>,
    pub serif_headings: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self::PAPER
    }
}

impl Style {
    pub const CLASSIC: Self = Self {
        light: Theme::LIGHT,
        dark: Theme::DARK,
        control_radius: None,
        panel_radius: None,
        serif_headings: false,
    };

    pub const PAPER: Self = Self {
        light: Theme {
            background: 0xfaf9f5,
            surface: 0xffffff,
            soft: 0xefeee8,
            border: 0xd8d6cd,
            text: 0x292823,
            muted: 0x6c6a61,
            accent: 0xb55335,
            hover: 0xa1482d,
            pressed: 0x893c25,
        },
        dark: Theme {
            background: 0x262624,
            surface: 0x31312e,
            soft: 0x41413c,
            border: 0x56564f,
            text: 0xf1eee6,
            muted: 0xb6b3a9,
            accent: 0xe18b6a,
            hover: 0xefa285,
            pressed: 0xd37b58,
        },
        control_radius: Some(999.),
        panel_radius: Some(24.),
        serif_headings: true,
    };

    pub fn theme(self, dark: bool) -> Theme {
        if dark { self.dark } else { self.light }
    }

    pub fn radius(self, rect: Rect, fallback: f32) -> f32 {
        self.control_radius
            .unwrap_or(fallback)
            .min(rect.w.min(rect.h) * 0.5)
            .max(0.)
    }

    pub fn heading(self, size: f32, color: Color) -> Text {
        let text = Text::new(size, color).bold();
        if self.serif_headings {
            text.serif()
        } else {
            text
        }
    }

    /// The order used by the example selector and F6.
    pub const PRESETS: &'static [(&'static str, Self)] =
        &[("Paper", Self::PAPER), ("Classic", Self::CLASSIC)];

    pub fn name(self) -> &'static str {
        Self::PRESETS
            .iter()
            .find(|(_, s)| *s == self)
            .map_or("Custom", |p| p.0)
    }

    pub fn toggled(self) -> Self {
        let i = Self::PRESETS
            .iter()
            .position(|(_, s)| *s == self)
            .map_or(0, |i| (i + 1) % Self::PRESETS.len());
        Self::PRESETS[i].1
    }
}

impl Theme {
    /// Contrasting ink for text and symbols on an accent fill.
    pub fn on_accent(self) -> Color {
        let c = self.accent;
        if 299 * (c >> 16 & 255) + 587 * (c >> 8 & 255) + 114 * (c & 255) >= 145000 {
            0x241c18
        } else {
            0xffffff
        }
    }
}

impl Ui<'_> {
    pub fn style(&self) -> Style {
        self.paint.style()
    }

    /// Apply a complete style at the next frame boundary, even when the
    /// triggering button comes after other controls in the current frame.
    pub fn set_style(&mut self, style: Style) {
        if *self.next_style != style {
            *self.next_style = style;
            self.request_redraw();
        }
    }

    /// A preset selector shared by the desktop and mobile examples.
    pub fn style_button(&mut self, rect: Rect) {
        let style = self.style();
        let t = self.theme;
        if self.pressable(rect, |p, rect, h, d| {
            p.control(rect, 9., crate::mix(t.soft, t.border, h.max(d)));
            let label = style.name();
            p.text(rect, label, Text::new(13., t.text).center());
        }) {
            self.set_style(style.toggled());
        }
    }
}

//! A small, immediate-mode UI. Application state lives in your closure.
#![forbid(unsafe_code)]

#[cfg(feature = "desktop")]
mod desktop;
mod input;
mod mobile;
mod paint;
mod text;
mod widgets;

#[cfg(feature = "desktop")]
pub use desktop::Window;
pub use input::{Event, Key, TouchPhase};
pub use mobile::MobileSurface;
pub use paint::{Color, Painter, Rect, Text};
pub use tiny_skia::Pixmap;

use input::Input;
use std::{path::PathBuf, time::Duration};
use text::Fonts;

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub background: Color,
    pub surface: Color,
    pub soft: Color,
    pub border: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub hover: Color,
    pub pressed: Color,
}

impl Theme {
    pub const LIGHT: Self = Self {
        background: 0xf5f6fa,
        surface: 0xffffff,
        soft: 0xf0f1f6,
        border: 0xe0e2ec,
        text: 0x202339,
        muted: 0x697089,
        accent: 0x6854ed,
        hover: 0x5946df,
        pressed: 0x4935c7,
    };
    pub const DARK: Self = Self {
        background: 0x141520,
        surface: 0x202231,
        soft: 0x2d3043,
        border: 0x3b3e53,
        text: 0xf4f5ff,
        muted: 0xadb2ca,
        accent: 0x8978ff,
        hover: 0x7966ef,
        pressed: 0x6553d9,
    };
}

/// Retains only interaction state and glyphs across frames. Reuse with a pixmap
/// for tests, snapshots or an alternative window backend.
#[derive(Default)]
pub struct Context {
    fonts: Fonts,
    input: Input,
}

impl Context {
    /// Use an application-provided font instead of scanning the system.
    pub fn with_font(data: Vec<u8>) -> Option<Self> {
        Some(Self {
            fonts: Fonts::from_bytes(data)?,
            input: Input::default(),
        })
    }

    /// Next timer requested by the view, for custom event loops.
    pub fn redraw_after(&self) -> Option<Duration> {
        self.input.delay
    }

    /// Returns whether this event needs a new frame. Positions are logical pixels.
    pub fn event(&mut self, event: Event) -> bool {
        self.input.event(event)
    }

    /// Paints one frame. A true result requests a follow-up frame for changes
    /// that can affect earlier widgets, e.g. a button resetting a slider.
    pub fn render(&mut self, target: &mut Pixmap, scale: f32, view: impl FnOnce(&mut Ui)) -> bool {
        assert!(scale.is_finite() && scale > 0.0);
        let area = Rect::new(
            0.,
            0.,
            target.width() as f32 / scale,
            target.height() as f32 / scale,
        );
        let theme = Theme::LIGHT;
        self.input.begin();
        let mut ui = Ui {
            paint: Painter {
                target,
                scale,
                fonts: &mut self.fonts,
            },
            input: &mut self.input,
            theme,
            area: area.inset(20.),
            horizontal: false,
            gap: 12.,
        };
        ui.clear(theme.background);
        view(&mut ui);
        self.input.end()
    }
}

/// Widgets stack vertically, or horizontally inside a row.
pub struct Ui<'a> {
    pub paint: Painter<'a>,
    pub theme: Theme,
    pub gap: f32,
    input: &'a mut Input,
    area: Rect,
    horizontal: bool,
}

impl Ui<'_> {
    pub fn clear(&mut self, color: Color) {
        self.paint.target.fill(paint::rgb(color));
    }

    pub fn bounds(&self) -> Rect {
        self.paint.bounds()
    }

    pub fn available(&self) -> Rect {
        self.area
    }

    pub fn request_redraw(&mut self) {
        self.input.redraw = true;
    }

    /// Wake once after the shortest requested interval in this frame.
    pub fn request_redraw_after(&mut self, delay: Duration) {
        self.input.delay = Some(self.input.delay.map_or(delay, |old| old.min(delay)));
    }

    pub fn dropped_files(&self) -> &[PathBuf] {
        &self.input.files
    }

    /// Vertical wheel motion in lines, positive upwards.
    pub fn scroll_delta(&self) -> f32 {
        self.input.scroll
    }

    /// Register a shortcut for this view. Text editing and Tab focus have priority.
    pub fn shortcut(&mut self, key: Key) -> bool {
        self.input.shortcuts.push(key);
        self.input.pressed.contains(&key)
    }

    /// Create an independent vertical layout in logical window coordinates.
    pub fn at<R>(&mut self, rect: Rect, contents: impl FnOnce(&mut Self) -> R) -> R {
        let saved = (self.area, self.horizontal, self.gap);
        self.area = rect;
        self.horizontal = false;
        let result = contents(self);
        (self.area, self.horizontal, self.gap) = saved;
        result
    }

    pub fn panel<R>(&mut self, rect: Rect, contents: impl FnOnce(&mut Self) -> R) -> R {
        self.paint.rounded(rect, 18., self.theme.border);
        self.paint.rounded(rect.inset(1.), 17., self.theme.surface);
        self.at(rect.inset(24.), contents)
    }

    pub fn row<R>(&mut self, height: f32, contents: impl FnOnce(&mut Self) -> R) -> R {
        let row = self.take(height);
        self.at(row, |ui| {
            ui.horizontal = true;
            contents(ui)
        })
    }

    pub fn space(&mut self, amount: f32) {
        if self.horizontal {
            self.area.x += amount;
            self.area.w = (self.area.w - amount).max(0.);
        } else {
            self.area.y += amount;
            self.area.h = (self.area.h - amount).max(0.);
        }
    }

    /// Reserve height in a column, or width in a row, for custom content.
    pub fn take(&mut self, extent: f32) -> Rect {
        let mut rect = self.area;
        if self.horizontal {
            rect.w = extent.clamp(0., rect.w);
        } else {
            rect.h = extent.clamp(0., rect.h);
        }
        self.space(extent + self.gap);
        rect
    }

    fn allocate(&mut self, width: f32, height: f32) -> Rect {
        if self.horizontal {
            let mut r = self.take(width);
            r.y += (r.h - height).max(0.) * 0.5;
            r.h = r.h.min(height);
            r
        } else {
            self.take(height)
        }
    }
}

//! A small, immediate-mode UI. Application state lives in your closure.
#![forbid(unsafe_code)]

mod canvas;
pub use canvas::{CanvasInput, DragBackdrop};
mod color;
pub mod color_picker;
pub mod controls;
#[cfg(feature = "desktop")]
mod desktop;
pub mod dock;
pub mod eyedropper;
mod font_stack;
pub use font_stack::{FontLine, FontStack, RasterGlyph};
pub mod grid;
mod input;
pub mod inspector;
mod list;
mod mobile;
pub mod moments;
mod motion;
mod navigation;
mod paint;
#[cfg(feature = "rich-text")]
pub mod rich;
mod scrollbar;
mod style;
pub use style::Style;
mod text;
mod text_cache;
pub use text_cache::TextCache;
mod timeline;
pub mod toolbar;
pub mod tree;
pub mod typography;
pub mod viewport;
mod widgets;
pub mod workspace;

pub use color::parse_hex;
#[cfg(feature = "desktop")]
pub use desktop::{FrameTiming, Window, WindowApp};
pub use input::{Event, Key, TextDrag, TouchPhase};
pub use list::{FoldHeader, StickyList, StickyWindow};
pub use mobile::MobileSurface;
pub use motion::{ControlMotion, MotionMode, Role as ControlRole};
pub use paint::{CircularSprite, Color, Painter, Rect, RetainedFrame, Text};
pub use scrollbar::{ScrollTrack, Scrollbars};
pub use timeline::{HoverDelay, TimelineItem, TimelineResponse};
pub use tiny_skia::Pixmap;
pub use widgets::EditResponse;
#[cfg(feature = "desktop")]
pub use winit::window::{Fullscreen as NativeFullscreen, Window as NativeWindow};

use input::Input;
use motion::Motion;
use std::{path::PathBuf, time::Duration};
use text::Fonts;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0., 1.);
    let channel = |shift: u32| {
        let x = ((a >> shift) & 255) as f32;
        let y = ((b >> shift) & 255) as f32;
        ((x + (y - x) * t).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

impl Theme {
    pub fn blend(self, other: Self, t: f32) -> Self {
        Self {
            background: mix(self.background, other.background, t),
            surface: mix(self.surface, other.surface, t),
            soft: mix(self.soft, other.soft, t),
            border: mix(self.border, other.border, t),
            text: mix(self.text, other.text, t),
            muted: mix(self.muted, other.muted, t),
            accent: mix(self.accent, other.accent, t),
            hover: mix(self.hover, other.hover, t),
            pressed: mix(self.pressed, other.pressed, t),
        }
    }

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

// Retain allocation capacity while changing the row stride. Every frame is
// cleared and drawn in full before the new dimensions are presented.
fn resize_buffer(buffer: &mut Option<Pixmap>, w: u32, h: u32) -> Option<&mut Pixmap> {
    if buffer
        .as_ref()
        .is_none_or(|b| b.width() != w || b.height() != h)
    {
        let size = tiny_skia::IntSize::from_wh(w, h)?;
        let len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        if len > 512 * 1024 * 1024 {
            return None;
        }
        let mut bytes = buffer.take().map(Pixmap::take).unwrap_or_default();
        // Leave a small growth margin for live resize, but don't double a
        // 4K allocation on a one-pixel increase or retain it after restore.
        let cap = (len + (len / 8).min(4 * 1024 * 1024)).min(512 * 1024 * 1024);
        if bytes.capacity() < len {
            bytes.try_reserve_exact(cap - bytes.len()).ok()?;
        }
        bytes.resize(len, 0);
        if bytes.capacity() > len.saturating_mul(2).max(len + 4 * 1024 * 1024) {
            bytes.shrink_to(cap);
        }
        *buffer = Pixmap::from_vec(bytes, size);
    }
    buffer.as_mut()
}

/// Retains interaction state, transitions and glyphs across frames. Reuse with a pixmap
/// for tests, snapshots or an alternative window backend.
pub struct Context {
    owner: std::sync::Arc<()>,
    style: Style,
    fonts: Fonts,
    layouts: TextCache,
    corners: paint::Corners,
    discs: paint::Discs,
    input: Input,
    motion: Motion,
}

impl Default for Context {
    fn default() -> Self {
        Self::new(Fonts::default())
    }
}

impl Context {
    fn new(fonts: Fonts) -> Self {
        Self {
            fonts,
            owner: Default::default(),
            layouts: TextCache::new(384),
            corners: Default::default(),
            discs: Default::default(),
            style: Style::default(),
            input: Input::default(),
            motion: Motion::default(),
        }
    }
    pub fn style(&self) -> Style {
        self.style
    }
    pub fn set_style(&mut self, style: Style) {
        self.style = style;
    }
    pub fn with_style(mut self, style: Style) -> Self {
        self.set_style(style);
        self
    }

    /// Use an application-provided font instead of scanning the system.
    pub fn with_font(data: Vec<u8>) -> Option<Self> {
        Some(Self::new(Fonts::from_bytes(data)?))
    }

    /// Forget focus, pointer capture, editor state and tweens after replacing a page.
    /// Keep font and drawing caches, display timing and the current window geometry.
    pub fn reset_page(&mut self) {
        #[cfg(feature = "screen-picker")]
        let portal = self.input.pick.portal;
        self.input = Input::default();
        #[cfg(feature = "screen-picker")]
        {
            self.input.pick.portal = portal;
        }
        self.motion.reset_page();
    }

    /// Target cadence during transitions and live desktop resizing. This
    /// doesn't start an idle render loop or override the compositor.
    /// Pass None to follow the host display again (16 ms fallback).
    pub fn set_frame_interval(&mut self, interval: Option<Duration>) {
        self.motion.interval =
            interval.map(|d| d.clamp(Duration::from_millis(1), Duration::from_secs(1)));
    }

    /// Read the exact text at the time of the most recent editor copy request.
    pub fn take_copied_text(&mut self) -> Option<String> {
        self.input.copied_text.take()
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
        self.render_scene(target, scale, None, view)
    }

    fn render_scene(
        &mut self,
        target: &mut Pixmap,
        scale: f32,
        scene: Option<&mut paint::Scene>,
        view: impl FnOnce(&mut Ui),
    ) -> bool {
        assert!(scale.is_finite() && scale > 0.0);
        let area = Rect::new(
            0.,
            0.,
            target.width() as f32 / scale,
            target.height() as f32 / scale,
        );
        let layout = self.motion.begin(area, std::time::Instant::now());
        self.paint_frame(target, scale, layout, scene, view)
    }

    fn paint_frame(
        &mut self,
        target: &mut Pixmap,
        scale: f32,
        (content, wake): (Rect, Option<Duration>),
        mut scene: Option<&mut paint::Scene>,
        view: impl FnOnce(&mut Ui),
    ) -> bool {
        if let Some(rec) = &mut scene {
            rec.begin(&self.owner);
        }
        let theme = self.style.light;
        self.input.begin();
        self.input.delay = wake;
        let mut ui = Ui {
            paint: Painter {
                style: self.style,
                offset: [0.; 2],
                target,
                scale,
                fonts: &mut self.fonts,
                layouts: &mut self.layouts,
                corners: &mut self.corners,
                discs: &mut self.discs,
                clear: Some(theme.background),
                scene,
                resizing: wake.is_some(),
                bounds: self.motion.bounds,
            },
            next_style: &mut self.style,
            input: &mut self.input,
            theme,
            motion: &mut self.motion,
            content,
            area: content.inset(20.),
            horizontal: false,
            fixed_layout: false,
            gap: 12.,
        };
        view(&mut ui);
        // Register last so rows beneath a thumb cannot receive the click.
        let mut bars = std::mem::take(&mut ui.input.bars);
        bars.paint(&mut ui);
        ui.input.bars = bars;
        ui.finish_transition();
        self.motion.end();
        self.input.end()
    }
}

/// Widgets stack vertically, or horizontally inside a row.
pub struct Ui<'a> {
    pub paint: Painter<'a>,
    pub theme: Theme,
    next_style: &'a mut Style,
    pub gap: f32,
    input: &'a mut Input,
    motion: &'a mut Motion,
    content: Rect,
    area: Rect,
    horizontal: bool,
    fixed_layout: bool,
}

impl Ui<'_> {
    /// Draw children in their parent's coordinate system. Explicit gestures
    /// and control feedback stay live, without an extra layout spring.
    pub fn fixed_layout<R>(&mut self, draw: impl FnOnce(&mut Self) -> R) -> R {
        let old = std::mem::replace(&mut self.fixed_layout, true);
        let result = draw(self);
        self.fixed_layout = old;
        result
    }

    /// Paint a transient, non-interactive view at its intended layout size.
    /// Isolate hit IDs, focus, animations and timers from the live UI. Only
    /// resources such as fonts and glyph caches are shared.
    pub fn preview_layer(&mut self, target: &mut Pixmap, scale: f32, draw: impl FnOnce(&mut Ui)) {
        assert!(scale.is_finite() && scale > 0.);
        let bounds = Rect::new(
            0.,
            0.,
            target.width() as f32 / scale,
            target.height() as f32 / scale,
        );
        let mut motion = Motion::default();
        motion.set_mode(MotionMode::Reduced);
        motion.begin(bounds, self.frame_time());
        target.data_mut().fill(0);
        let p = &mut self.paint;
        let mut style = *self.next_style;
        let mut preview = Ui {
            paint: Painter {
                style: p.style,
                offset: [0.; 2],
                target,
                scale,
                fonts: p.fonts,
                clear: None,
                scene: None,
                discs: p.discs,
                corners: p.corners,
                layouts: p.layouts,
                resizing: false,
                bounds,
            },
            theme: self.theme,
            next_style: &mut style,
            gap: self.gap,
            input: &mut Input::default(),
            motion: &mut motion,
            content: bounds,
            area: bounds,
            horizontal: false,
            fixed_layout: true,
        };
        draw(&mut preview);
        preview.paint.finish(false);
    }

    /// Transition between the built-in palettes and paint the matching background.
    pub fn dark_mode(&mut self, dark: bool) {
        let t = self.animate(u8::from(dark) as f32, Duration::from_millis(180));
        let style = self.style();
        self.theme = style.light.blend(style.dark, t);
        if t > 0. {
            self.clear(self.theme.background);
        }
    }

    pub fn clear(&mut self, color: Color) {
        if let Some(scene) = &mut self.paint.scene {
            scene.discard();
        }
        self.paint.clear = Some(color);
    }

    pub fn bounds(&self) -> Rect {
        self.paint.bounds()
    }

    /// Safe content area on mobile, eased layout on desktop. Use bounds() for backgrounds.
    pub fn content_bounds(&self) -> Rect {
        self.content
    }

    /// Animate a finite scalar. As with interactive controls, keep calls in stable order.
    pub fn animate(&mut self, target: f32, duration: Duration) -> f32 {
        if !target.is_finite() {
            return target;
        }
        let (value, active) = self.motion.value(target, duration);
        if active {
            self.request_animation_frame();
        }
        value
    }

    pub fn available(&self) -> Rect {
        self.area
    }

    pub fn request_redraw(&mut self) {
        self.input.redraw = true;
    }

    /// Request the next animation frame. Call only while the animation is active.
    pub fn request_animation_frame(&mut self) {
        self.motion.animating = true;
        self.request_redraw_after(self.motion.interval());
    }

    /// Wake once after the shortest requested interval in this frame.
    pub fn request_redraw_after(&mut self, delay: Duration) {
        self.input.delay = Some(self.input.delay.map_or(delay, |old| old.min(delay)));
    }

    /// Consume a pending editor copy before the desktop host handles it.
    pub fn take_copied_text(&mut self) -> Option<String> {
        self.input.copied_text.take()
    }

    pub fn dropped_files(&self) -> &[PathBuf] {
        &self.input.files
    }

    /// Vertical wheel motion in lines, positive upwards.
    pub fn scroll_delta(&self) -> f32 {
        self.input.scroll
    }

    /// Register a text selection area before any overlapping buttons. The application
    /// maps the pointer to text and retains the selection after release. A cancelled
    /// touch or window focus loss ends capture without a release event.
    pub fn text_drag(&mut self, rect: Rect) -> Option<TextDrag> {
        let id = self.input.register(rect, input::Kind::Text).id;
        self.input
            .text_drag
            .filter(|(i, _)| *i == id)
            .map(|(_, d)| d)
    }

    /// Register a shortcut for this view. Editors have priority. Copy and SelectAll
    /// remain available with keyboard focus on other controls.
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
        self.paint.panel(rect, self.theme);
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

#[cfg(test)]
mod buffer_tests {
    use super::*;
    #[test]
    fn restoring_a_large_window_releases_excess_capacity() {
        let mut buffer = None;
        resize_buffer(&mut buffer, 2048, 1536).unwrap();
        let initial = buffer.as_ref().unwrap().data().as_ptr();
        resize_buffer(&mut buffer, 2049, 1536).unwrap();
        assert_eq!(initial, buffer.as_ref().unwrap().data().as_ptr());
        resize_buffer(&mut buffer, 640, 480).unwrap();
        let data = buffer.unwrap().take();
        assert!(data.capacity() <= data.len() + 4 * 1024 * 1024);
    }
}

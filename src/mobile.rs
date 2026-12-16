use crate::{Context, Event, Pixmap, TouchPhase, Ui};
use std::time::Duration;

/// A reusable RGBA8 surface for a native view. Host coordinates and sizes
/// are physical pixels. The UI closure still uses density-independent units.
pub struct MobileSurface {
    context: Context,
    pixels: Option<Pixmap>,
    scale: f32,
    wake: Option<Duration>,
}

impl MobileSurface {
    pub fn new(context: Context) -> Self {
        Self {
            context,
            pixels: None,
            scale: 1.,
            wake: None,
        }
    }

    /// A true result means the host should schedule a frame.
    pub fn touch(&mut self, id: u64, phase: TouchPhase, x: f32, y: f32) -> bool {
        if self.pixels.is_none() {
            return false;
        }
        let (x, y) = (x / self.scale, y / self.scale);
        let phase = if x.is_finite() && y.is_finite() {
            phase
        } else {
            TouchPhase::Cancel
        };
        self.context.event(Event::Touch { id, phase, x, y })
    }

    pub fn event(&mut self, event: Event) -> bool {
        self.context.event(event)
    }

    /// Cancel active touches and release the pixel buffer while backgrounded.
    pub fn suspend(&mut self) {
        // Discard clicks queued for the old layout, retaining cached fonts.
        self.context.input = Default::default();
        self.context.motion = Default::default();
        self.pixels = None;
        self.wake = None;
    }

    pub fn redraw_after(&self) -> Option<Duration> {
        self.wake
    }

    /// Present the returned slice before mutating this surface again.
    /// Reject invalid dimensions and large allocations at the host boundary.
    pub fn render(
        &mut self,
        width: u32,
        height: u32,
        scale: f32,
        view: impl FnOnce(&mut Ui),
    ) -> Option<&[u8]> {
        if width == 0
            || height == 0
            || width > 16384
            || height > 16384
            || u64::from(width) * u64::from(height) > 16_777_216
            || !scale.is_finite()
            || scale <= 0.
            || !(width.max(height) as f32 / scale).is_finite()
        {
            self.suspend();
            return None;
        }
        if self.scale != scale
            || self
                .pixels
                .as_ref()
                .is_none_or(|buf| (buf.width(), buf.height()) != (width, height))
        {
            self.context.input = Default::default();
            self.scale = scale;
        }
        let pixels = crate::resize_buffer(&mut self.pixels, width, height)?;
        self.wake = if self.context.render(pixels, scale, view) {
            Some(Duration::ZERO)
        } else {
            self.context.redraw_after()
        };
        Some(pixels.data())
    }
}

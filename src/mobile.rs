use crate::{Context, Event, Pixmap, Rect, TouchPhase, Ui};
use std::time::Duration;

/// A reusable RGBA8 surface for a native view. Host coordinates and sizes
/// are physical pixels. The UI closure still uses density-independent units.
pub struct MobileSurface {
    context: Context,
    pixels: Option<Pixmap>,
    scene: Option<Box<crate::paint::Scene>>,
    insets: [u32; 4],
    scale: f32,
    wake: Option<Duration>,
}

impl MobileSurface {
    pub fn new(context: Context) -> Self {
        Self {
            context,
            pixels: None,
            scene: None,
            insets: [0; 4],
            scale: 1.,
            wake: None,
        }
    }

    /// Reuse unchanged pixels. The view still runs on each render, including
    /// hit testing and touch handling. Suspended surfaces discard the history.
    pub fn set_incremental(&mut self, enabled: bool) {
        if self.scene.is_some() != enabled {
            self.scene = enabled.then(Default::default);
            self.wake = Some(Duration::ZERO);
        }
    }

    pub fn motion_mode(&self) -> crate::MotionMode {
        self.context.motion_mode()
    }
    pub fn set_motion_mode(&mut self, mode: crate::MotionMode) {
        self.context.set_motion_mode(mode);
        self.wake = Some(Duration::ZERO);
    }
    pub fn style(&self) -> crate::Style {
        self.context.style()
    }
    pub fn set_style(&mut self, style: crate::Style) {
        self.context.set_style(style);
        self.wake = Some(Duration::ZERO);
    }

    /// Distances from the view edges to unobstructed content, in physical pixels.
    /// The background and touch coordinates always use the entire view.
    pub fn set_safe_insets(&mut self, left: u32, top: u32, right: u32, bottom: u32) {
        let insets = [left, top, right, bottom];
        if self.insets != insets {
            self.insets = insets;
            self.context.input = Default::default();
            self.wake = Some(Duration::ZERO);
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

    /// Drain an explicit user copy request after rendering.
    pub fn take_copied_text(&mut self) -> Option<String> {
        self.context.take_copied_text()
    }

    /// Cancel active touches and release the pixel buffer while backgrounded.
    pub fn suspend(&mut self) {
        // Discard clicks queued for the old layout, retaining cached fonts.
        self.context.input = Default::default();
        let mode = self.context.motion_mode();
        let interval = self.context.motion.interval;
        self.context.motion = Default::default();
        self.context.set_frame_interval(interval);
        self.context.set_motion_mode(mode);
        self.pixels = None;
        if let Some(scene) = &mut self.scene {
            **scene = Default::default();
        }
        self.wake = None;
    }

    /// Zero means the next native display callback, not a synchronous redraw loop.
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
        let [left, top, right, bottom] = self.insets;
        let safe = Rect::new(
            left.min(width) as f32 / scale,
            top.min(height) as f32 / scale,
            width.saturating_sub(left).saturating_sub(right) as f32 / scale,
            height.saturating_sub(top).saturating_sub(bottom) as f32 / scale,
        );
        self.wake = if self
            .context
            .render_scene(pixels, scale, self.scene.as_deref_mut(), |ui| {
                ui.content = safe;
                ui.area = safe.inset(20.);
                view(ui);
            })
            || (self.context.motion.animating && self.context.motion.interval.is_none())
        {
            Some(Duration::ZERO)
        } else {
            self.context.redraw_after()
        };
        Some(pixels.data())
    }
}

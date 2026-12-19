use crate::{Context, Event, Key, Pixmap, Rect, TouchPhase, Ui, input::Kind};
use softbuffer::Surface;
use std::{
    error::Error,
    num::NonZeroU32,
    rc::Rc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalPosition, LogicalSize},
    event::{
        ElementState, Ime as Composition, MouseButton, MouseScrollDelta, StartCause,
        TouchPhase as NativeTouch, WindowEvent,
    },
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key as WKey, ModifiersState, NamedKey},
    window::{CursorIcon, Window as NativeWindow, WindowAttributes, WindowId},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[cfg(feature = "screen-picker")]
mod picker;

/// A completed desktop frame. Submission includes buffer acquisition, pixel
/// conversion and present(), but the compositor may display the frame later.
#[derive(Debug, Clone, Copy)]
pub struct FrameTiming {
    pub render: Duration,
    pub submit: Duration,
    pub submitted_at: Instant,
    pub physical_size: [u32; 2],
}

/// Optional frame hooks for profiling or replaying input. Normal applications
/// can continue to use [Window::run] with a closure.
pub trait WindowApp {
    /// Opt in for interfaces that repeatedly draw similar frames.
    fn incremental(&self) -> bool {
        false
    }
    /// Called only for drawable frames, after resize coalescing.
    fn before_frame(&mut self, _context: &mut Context) {}
    fn draw(&mut self, ui: &mut Ui);
    /// Return Break to close the event loop after the last measured frame.
    fn presented(&mut self, _timing: FrameTiming) -> std::ops::ControlFlow<()> {
        std::ops::ControlFlow::Continue(())
    }
}

impl<F: FnMut(&mut Ui)> WindowApp for F {
    fn draw(&mut self, ui: &mut Ui) {
        self(ui)
    }
}

/// Single native window. Sizes are in logical pixels.
pub struct Window {
    config: WindowAttributes,
    style: crate::Style,
    style_switch: bool,
}

impl Window {
    pub fn new(title: &str, [w, h]: [u32; 2]) -> Self {
        Self {
            config: NativeWindow::default_attributes()
                .with_title(title)
                .with_inner_size(LogicalSize::new(w, h)),
            style: crate::Style::default(),
            style_switch: false,
        }
    }

    pub fn with_style(mut self, style: crate::Style) -> Self {
        self.style = style;
        self
    }

    /// Opt into the F6 preset shortcut. Off by default for embedding applications.
    pub fn with_style_switch(mut self) -> Self {
        self.style_switch = true;
        self
    }

    pub fn min_size(mut self, [w, h]: [u32; 2]) -> Self {
        self.config = self.config.with_min_inner_size(LogicalSize::new(w, h));
        self
    }

    /// The closure is called on demand. Change application state in response
    /// to a widget, not unconditionally on every frame.
    pub fn run(self, view: impl FnMut(&mut Ui)) -> Result<()> {
        self.run_app(view)
    }

    pub fn run_app(self, view: impl WindowApp) -> Result<()> {
        let events = EventLoop::new()?;
        events.set_control_flow(ControlFlow::Wait);
        let mut app = App {
            config: self.config,
            view,
            screen: None,
            #[cfg(feature = "screen-picker")]
            picker: None,
            ui: Context::default().with_style(self.style),
            style_switch: self.style_switch,
            mods: ModifiersState::empty(),
            error: None,
        };
        events.run_app(&mut app)?;
        app.error.map_or(Ok(()), Err)
    }
}

struct Screen {
    window: Rc<NativeWindow>,
    surface: Surface<Rc<NativeWindow>, Rc<NativeWindow>>,
    pixels: Option<Pixmap>,
    presented: Option<[u32; 2]>,
    ime: bool,
    cursor: CursorIcon,
    next_frame: Option<Instant>,
    animation_deadline: Option<Instant>,
    refresh_display: bool,
    hidden: bool,
    continuous: bool,
    scene: Option<Box<crate::paint::Scene>>,
}

impl Screen {
    fn open(events: &ActiveEventLoop, attrs: WindowAttributes) -> Result<Self> {
        let window = Rc::new(events.create_window(attrs)?);
        let context = softbuffer::Context::new(window.clone())?;
        let surface = Surface::new(&context, window.clone())?;
        window.request_redraw();
        Ok(Self {
            window,
            surface,
            pixels: None,
            presented: None,
            ime: false,
            cursor: CursorIcon::Default,
            next_frame: None,
            animation_deadline: None,
            refresh_display: true,
            hidden: false,
            continuous: false,
            scene: None,
        })
    }

    fn draw(&mut self, ui: &mut Context, app: &mut impl WindowApp) -> Result<Option<ControlFlow>> {
        if self.hidden {
            return Ok(Some(ControlFlow::Wait));
        }
        let w = &self.window;
        let size = w.inner_size();
        let start = Instant::now();
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return Ok(Some(ControlFlow::Wait));
        };

        let resized = self.presented != Some([size.width, size.height]);
        // OS resize notifications can arrive much faster than the display.
        // Coalesce them, but always wake for the latest size even if dragging stops.
        if resized
            && let Some(deadline) = self.next_frame
            && start < deadline
        {
            return Ok(Some(ControlFlow::WaitUntil(deadline)));
        }

        let scale = w.scale_factor() as f32;
        let bounds = Rect::new(
            0.,
            0.,
            size.width as f32 / scale,
            size.height as f32 / scale,
        );
        if self.refresh_display {
            ui.motion.display_interval = w
                .current_monitor()
                .and_then(|monitor| monitor.refresh_rate_millihertz())
                .filter(|rate| (30_000..=500_000).contains(rate))
                .map(|rate| Duration::from_secs_f64(1000. / f64::from(rate)));
            self.refresh_display = false;
        }
        app.before_frame(ui);
        let layout = ui.motion.begin(bounds, start);
        // Limit raster work on dense displays only during interactive drags.
        // Layout and pointer coordinates always use the original scale.
        let preview = scale >= 1.75 && layout.1.is_some();
        let step = if preview { 2 } else { 1 };
        let pixels = crate::resize_buffer(
            &mut self.pixels,
            size.width.div_ceil(step),
            size.height.div_ceil(step),
        )
        .ok_or("invalid frame dimensions")?;
        let retain = !preview && app.incremental();
        if resized || !retain {
            self.scene = None;
        }
        if retain {
            self.scene.get_or_insert_with(Default::default);
        }
        let again = ui.paint_frame(
            pixels,
            scale / step as f32,
            layout,
            self.scene.as_deref_mut(),
            |ui| app.draw(ui),
        );
        let rendered = Instant::now();
        // Leave the previous surface attached until a complete replacement is ready.
        if resized {
            self.surface.resize(width, height)?;
        }
        let mut frame = self.surface.buffer_mut()?;
        // Only compare against an immediately preceding frame. Resizes,
        // new buffers and redraws after an idle period need the full surface.
        let incremental = !resized
            && !preview
            && frame.age() == 1
            && self.continuous
            && size.width <= i16::MAX as u32
            && size.height <= i16::MAX as u32;
        let patches = self
            .scene
            .as_ref()
            .map(|s| s.patches.as_slice())
            .unwrap_or_default();
        let damage = if incremental && !patches.is_empty() {
            present_patches(pixels, &mut frame, patches)
        } else if incremental {
            changed_pixels(pixels, &mut frame)
        } else {
            present_pixels(pixels, &mut frame, size.width as usize, preview);
            Vec::new()
        };
        w.pre_present_notify();
        if damage.is_empty() {
            frame.present()?;
        } else {
            frame.present_with_damage(&damage)?;
        }
        self.continuous = again || ui.motion.animating;
        let submitted_at = Instant::now();
        if app
            .presented(FrameTiming {
                render: rendered - start,
                submit: submitted_at - rendered,
                submitted_at,
                physical_size: [size.width, size.height],
            })
            .is_break()
        {
            return Ok(None);
        }
        self.presented = Some([size.width, size.height]);
        if self.ime != ui.input.ime.is_some() {
            self.ime = ui.input.ime.is_some();
            w.set_ime_allowed(self.ime);
        }
        if let Some(r) = ui.input.ime {
            w.set_ime_cursor_area(LogicalPosition::new(r.x, r.y), LogicalSize::new(r.w, r.h));
        }
        let cursor = match ui.input.hovered() {
            Some(Kind::Edit | Kind::Multiline | Kind::Text) => CursorIcon::Text,
            Some(Kind::Slider) => CursorIcon::EwResize,
            Some(Kind::Button) => CursorIcon::Pointer,
            #[cfg(feature = "screen-picker")]
            Some(Kind::Eyedropper) => CursorIcon::Crosshair,
            Some(Kind::Drag) => CursorIcon::Grab,
            Some(Kind::Viewport) | None => CursorIcon::Default,
        };
        if self.cursor != cursor {
            w.set_cursor(cursor);
            self.cursor = cursor;
        }
        let interval = ui.motion.interval();
        self.next_frame = Some(start + interval);
        self.animation_deadline = ui
            .motion
            .animating
            .then(|| next_animation_frame(self.animation_deadline, start, interval));
        if again {
            w.request_redraw();
        }
        Ok(Some(
            ui.redraw_after()
                .and_then(|delay| start.checked_add(delay))
                .into_iter()
                .chain(self.animation_deadline)
                .min()
                .map_or(ControlFlow::Wait, ControlFlow::WaitUntil),
        ))
    }
}

// Keep the animation on its original clock. Input may arrive before the
// deadline and OS timer wakeups often arrive a fraction of a frame late.
// After a missed interval, resume from now instead of replaying stale frames.
fn next_animation_frame(previous: Option<Instant>, start: Instant, interval: Duration) -> Instant {
    let Some(due) = previous else {
        return start + interval;
    };
    if due > start {
        due.min(start + interval)
    } else if start - due < interval {
        due + interval
    } else {
        start + interval
    }
}

// A high-DPI text edit can invalidate hundreds of small fragments. Bound
// native damage calls by merging within a coarse grid, preserving distant
// clean regions instead of scanning the entire framebuffer.
fn coalesce(
    patches: &[crate::paint::Patch],
    width: usize,
    height: usize,
) -> Vec<crate::paint::Patch> {
    use crate::paint::Patch;
    const COLS: usize = 8;
    let (w, h) = (width.div_ceil(COLS), height.div_ceil(COLS));
    let mut bins = [(usize::MAX, usize::MAX, 0, 0); COLS * COLS];
    for p in patches {
        let right = p.x + p.w;
        let bottom = p.y + p.h;
        for row in p.y / h..bottom.div_ceil(h) {
            for col in p.x / w..right.div_ceil(w) {
                let b = &mut bins[row * COLS + col];
                b.0 = b.0.min(p.x.max(col * w));
                b.1 = b.1.min(p.y.max(row * h));
                b.2 = b.2.max(right.min((col + 1) * w));
                b.3 = b.3.max(bottom.min((row + 1) * h));
            }
        }
    }
    bins.into_iter()
        .filter(|b| b.0 < b.2)
        .map(|(x, y, r, b)| Patch {
            x,
            y,
            w: r - x,
            h: b - y,
        })
        .collect()
}

// The renderer already knows which pixels changed. When the native buffer
// has age one, convert and submit those regions without scanning other pixels.
fn present_patches(
    pixels: &Pixmap,
    frame: &mut [u32],
    patches: &[crate::paint::Patch],
) -> Vec<softbuffer::Rect> {
    let stride = pixels.width() as usize;
    let merged;
    let patches = if patches.len() > 64 {
        merged = coalesce(patches, stride, pixels.height() as usize);
        merged.as_slice()
    } else {
        patches
    };
    let src = pixels.data().as_chunks::<4>().0;
    patches
        .iter()
        .map(|p| {
            for y in p.y..p.y + p.h {
                let start = y * stride + p.x;
                for (from, to) in src[start..start + p.w]
                    .iter()
                    .zip(&mut frame[start..start + p.w])
                {
                    *to = u32::from_be_bytes(*from) >> 8;
                }
            }
            softbuffer::Rect {
                x: p.x as u32,
                y: p.y as u32,
                width: NonZeroU32::new(p.w as u32).unwrap(),
                height: NonZeroU32::new(p.h as u32).unwrap(),
            }
        })
        .collect()
}

// Compare short runs in the native format. No copy of the previous frame
// is needed. Merge changed rows into horizontal bands to bound submission cost.
fn changed_pixels(pixels: &Pixmap, frame: &mut [u32]) -> Vec<softbuffer::Rect> {
    const RUN: usize = 128;
    const BAND: usize = 32;
    let stride = pixels.width() as usize;
    let mut out: Vec<softbuffer::Rect> = Vec::new();
    let mut converted = [0u32; RUN];
    let src = pixels.data().as_chunks::<4>().0;
    for (band, (src, dst)) in src
        .chunks(stride * BAND)
        .zip(frame.chunks_mut(stride * BAND))
        .enumerate()
    {
        let (mut left, mut right) = (stride, 0);
        let height = src.len() / stride;
        for (src, dst) in src.chunks_exact(stride).zip(dst.chunks_exact_mut(stride)) {
            for (i, (input, output)) in src.chunks(RUN).zip(dst.chunks_mut(RUN)).enumerate() {
                let block = &mut converted[..input.len()];
                for (src, dst) in input.iter().zip(&mut *block) {
                    *dst = u32::from_be_bytes(*src) >> 8;
                }
                if block != output {
                    output.copy_from_slice(block);
                    left = left.min(i * RUN);
                    right = right.max(i * RUN + input.len());
                }
            }
        }
        if left >= right {
            continue;
        }
        let x = left as u32;
        let y = (band * BAND) as u32;
        let width = NonZeroU32::new((right - left) as u32).unwrap();
        if let Some(prev) = out.last_mut()
            && prev.x == x
            && prev.width == width
            && prev.y + prev.height.get() == y
        {
            prev.height = NonZeroU32::new(prev.height.get() + height as u32).unwrap();
        } else {
            out.push(softbuffer::Rect {
                x,
                y,
                width,
                height: NonZeroU32::new(height as u32).unwrap(),
            });
        }
    }
    out
}

fn present_pixels(pixels: &Pixmap, frame: &mut [u32], stride: usize, preview: bool) {
    let rgb = |pixel: &tiny_skia::PremultipliedColorU8| {
        u32::from_be_bytes([0, pixel.red(), pixel.green(), pixel.blue()])
    };
    if !preview {
        // Read a complete RGBA word so LLVM can vectorize the swizzle.
        for (src, dst) in pixels.data().as_chunks::<4>().0.iter().zip(frame) {
            *dst = u32::from_be_bytes(*src) >> 8;
        }
        return;
    }
    let rows = pixels.pixels().chunks_exact(pixels.width() as usize);
    for (src, pair) in rows.zip(frame.chunks_mut(2 * stride)) {
        let (top, bottom) = pair.split_at_mut(stride);
        let (pairs, tail) = top.as_chunks_mut::<2>();
        for (pixel, out) in src.iter().zip(pairs) {
            *out = [rgb(pixel); 2];
        }
        if !tail.is_empty() {
            tail[0] = rgb(&src[src.len() - 1]);
        }
        if !bottom.is_empty() {
            bottom.copy_from_slice(top);
        }
    }
}

struct App<F> {
    config: WindowAttributes,
    style_switch: bool,
    view: F,
    ui: Context,
    screen: Option<Screen>,
    #[cfg(feature = "screen-picker")]
    picker: Option<Box<picker::Session>>,
    mods: ModifiersState,
    error: Option<Box<dyn Error>>,
}

impl<F: WindowApp> ApplicationHandler for App<F> {
    fn new_events(&mut self, events: &ActiveEventLoop, cause: StartCause) {
        #[cfg(feature = "screen-picker")]
        if self.picker.is_some() {
            return;
        }
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            events.set_control_flow(ControlFlow::Wait);
            if let Some(screen) = &self.screen {
                screen.window.request_redraw();
            }
        }
    }

    fn resumed(&mut self, events: &ActiveEventLoop) {
        #[cfg(feature = "screen-picker")]
        {
            self.ui.input.pick.portal = picker::use_portal(events);
        }
        if self.screen.is_none() {
            match Screen::open(events, self.config.clone()) {
                Ok(screen) => self.screen = Some(screen),
                Err(e) => {
                    self.error = Some(e);
                    events.exit();
                }
            }
        }
    }

    #[cfg(feature = "screen-picker")]
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if let Some(picker) = &mut self.picker {
            let progress = picker.update(events);
            self.finish_pick(events, progress);
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        use WindowEvent::*;
        #[cfg(feature = "screen-picker")]
        if self.pick_event(events, id, &event) {
            return;
        }
        let Some(screen) = &mut self.screen else {
            return;
        };
        let window = &screen.window;
        if id != window.id() {
            return;
        }
        let event = match event {
            CloseRequested => return events.exit(),
            Occluded(hidden) => {
                screen.hidden = hidden;
                screen.continuous = false;
                if hidden {
                    events.set_control_flow(ControlFlow::Wait);
                } else {
                    window.request_redraw();
                }
                return;
            }
            Resized(size) if size.width == 0 || size.height == 0 => {
                events.set_control_flow(ControlFlow::Wait);
                return;
            }
            Moved(_) => {
                screen.refresh_display = true;
                return;
            }
            ScaleFactorChanged { .. } => {
                screen.refresh_display = true;
                return window.request_redraw();
            }
            Resized(_) => return window.request_redraw(),
            RedrawRequested => {
                match screen.draw(&mut self.ui, &mut self.view) {
                    Ok(Some(flow)) => events.set_control_flow(flow),
                    Ok(None) => events.exit(),
                    Err(e) => {
                        self.error = Some(e);
                        events.exit();
                    }
                }
                return;
            }
            DroppedFile(path) => Event::Drop(path),
            MouseWheel { delta, .. } => Event::Scroll(match delta {
                MouseScrollDelta::LineDelta(_, y) => y,
                MouseScrollDelta::PixelDelta(pos) => {
                    pos.to_logical::<f32>(window.scale_factor()).y / 40.
                }
            }),
            CursorMoved { position, .. } => {
                let pos = position.to_logical::<f32>(window.scale_factor());
                Event::Move(pos.x, pos.y)
            }
            CursorLeft { .. } => Event::Leave,
            Touch(touch) => {
                let pos = touch.location.to_logical::<f32>(window.scale_factor());
                Event::Touch {
                    id: touch.id,
                    phase: match touch.phase {
                        NativeTouch::Started => TouchPhase::Start,
                        NativeTouch::Moved => TouchPhase::Move,
                        NativeTouch::Ended => TouchPhase::End,
                        NativeTouch::Cancelled => TouchPhase::Cancel,
                    },
                    x: pos.x,
                    y: pos.y,
                }
            }
            MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                if state.is_pressed() {
                    Event::Down
                } else {
                    Event::Up
                }
            }
            Focused(false) => Event::Blur,
            ModifiersChanged(mods) => {
                self.mods = mods.state();
                return;
            }
            Ime(Composition::Commit(s)) => Event::Text(s),
            Ime(Composition::Preedit(s, _)) => Event::Preedit(s),
            Ime(Composition::Disabled) => Event::Preedit(String::new()),
            KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed => {
                let shortcut = self.mods.control_key() || self.mods.super_key();
                let multiline = self.ui.input.multiline();
                match event.logical_key {
                    WKey::Named(NamedKey::F6) if self.style_switch => {
                        if !event.repeat {
                            self.ui.set_style(self.ui.style().toggled());
                            window.request_redraw();
                        }
                        return;
                    }
                    WKey::Named(NamedKey::Tab) => Event::Tab {
                        reverse: self.mods.shift_key(),
                    },
                    WKey::Named(NamedKey::Escape) => Event::Key(Key::Escape),
                    WKey::Named(NamedKey::Enter) if multiline && self.mods.shift_key() => {
                        Event::Text("\n".into())
                    }
                    WKey::Named(NamedKey::Enter) => Event::Key(Key::Enter),
                    WKey::Named(NamedKey::Space) => Event::Key(Key::Space),
                    WKey::Named(NamedKey::ArrowUp) if multiline => Event::Key(Key::Up),
                    WKey::Named(NamedKey::ArrowDown) if multiline => Event::Key(Key::Down),
                    WKey::Named(NamedKey::ArrowLeft | NamedKey::ArrowDown) => Event::Key(Key::Left),
                    WKey::Named(NamedKey::ArrowRight | NamedKey::ArrowUp) => Event::Key(Key::Right),
                    WKey::Named(NamedKey::Home) => Event::Key(Key::Home),
                    WKey::Named(NamedKey::End) => Event::Key(Key::End),
                    WKey::Named(NamedKey::Backspace) => Event::Key(Key::Backspace),
                    WKey::Named(NamedKey::Delete) => Event::Key(Key::Delete),
                    WKey::Character(c) if shortcut && c.eq_ignore_ascii_case("a") => {
                        Event::Key(Key::SelectAll)
                    }
                    WKey::Character(c) if shortcut && c.eq_ignore_ascii_case("c") => {
                        Event::Key(Key::Copy)
                    }
                    #[cfg(feature = "clipboard")]
                    WKey::Character(c)
                        if shortcut
                            && c.eq_ignore_ascii_case("v")
                            && self.ui.input.ime.is_some() =>
                    {
                        let Ok(text) = arboard::Clipboard::new().and_then(|mut c| c.get_text())
                        else {
                            return;
                        };
                        Event::Text(if multiline {
                            text
                        } else {
                            text.replace(['\n', '\r', '\t'], " ")
                        })
                    }
                    _ if !shortcut && let Some(s) = event.text => Event::Text(s.to_string()),
                    _ => return,
                }
            }
            _ => return,
        };
        if self.ui.event(event) {
            window.request_redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animation_clock_resists_input_and_timer_drift() {
        let t = Instant::now();
        let step = Duration::from_millis(5);
        let due = next_animation_frame(None, t, step);
        assert_eq!(due, t + step);
        assert_eq!(next_animation_frame(Some(due), t + step / 2, step), due);
        assert_eq!(
            next_animation_frame(Some(due), due + step / 5, step),
            due + step
        );
        assert_eq!(
            next_animation_frame(Some(due), due + step * 3, step),
            due + step * 4
        );
    }

    #[test]
    fn scattered_damage_stays_bounded_and_matches_full_conversion() {
        use crate::paint::Patch;
        let (w, h) = (349usize, 199usize);
        let mut image = Pixmap::new(w as u32, h as u32).unwrap();
        let mut areas = Vec::new();
        for i in 0..137 {
            let x = i * 89 % w;
            let y = i * 47 % h;
            areas.push(Patch {
                x,
                y,
                w: 13.min(w - x),
                h: 4.min(h - y),
            });
        }
        areas.push(Patch {
            x: w - 1,
            y: 0,
            w: 1,
            h,
        });
        for a in &areas {
            for y in a.y..a.y + a.h {
                image.data_mut()[4 * (y * w + a.x)..4 * (y * w + a.x + a.w)].fill(255);
            }
        }
        let mut actual = vec![0; w * h];
        let mut expected = actual.clone();
        let damaged = present_patches(&image, &mut actual, &areas);
        present_pixels(&image, &mut expected, w, false);
        assert_eq!(expected, actual);
        assert!(damaged.len() <= 64);
        for r in damaged {
            assert!(r.x + r.width.get() <= w as u32 && r.y + r.height.get() <= h as u32);
        }
    }

    #[test]
    fn damage_covers_only_changed_bands_and_includes_partial_edges() {
        let mut pixels = Pixmap::new(259, 101).unwrap();
        let mut frame = vec![0; 259 * 101];
        for (x, y) in [(129, 0), (129, 63), (258, 100)] {
            let start = 4 * (y * 259 + x);
            pixels.data_mut()[start..start + 4].copy_from_slice(&[56, 81, 42, 255]);
        }
        let damage = changed_pixels(&pixels, &mut frame);
        assert_eq!(damage.len(), 2);
        let bounds = |r: &softbuffer::Rect| (r.x, r.y, r.width.get(), r.height.get());
        assert_eq!(bounds(&damage[0]), (128, 0, 128, 64));
        assert_eq!(bounds(&damage[1]), (256, 96, 3, 5));
        assert_eq!(frame[258 + 100 * 259], 0x38512a);
        let mut reference = vec![0; frame.len()];
        present_pixels(&pixels, &mut reference, 259, false);
        assert_eq!(reference, frame);
        assert!(changed_pixels(&pixels, &mut frame).is_empty());
    }

    #[test]
    fn preview_covers_odd_sized_surface_including_last_column_and_row() {
        let mut pixels = Pixmap::new(2, 2).unwrap();
        pixels
            .data_mut()
            .copy_from_slice(&[1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255]);
        let mut dst = [0; 9];
        present_pixels(&pixels, &mut dst, 3, true);
        assert_eq!(
            dst,
            [
                0x010203, 0x010203, 0x040506, 0x010203, 0x010203, 0x040506, 0x070809, 0x070809,
                0x0a0b0c
            ]
        );
    }
}

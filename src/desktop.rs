use crate::{Context, Event, Key, Pixmap, Rect, TouchPhase, Ui, input::Kind};
use softbuffer::Surface;
use std::{error::Error, num::NonZeroU32, rc::Rc, time::Instant};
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
    hidden: bool,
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
            hidden: false,
        })
    }

    fn draw(&mut self, ui: &mut Context, view: impl FnOnce(&mut Ui)) -> Result<ControlFlow> {
        if self.hidden {
            return Ok(ControlFlow::Wait);
        }
        let w = &self.window;
        let size = w.inner_size();
        let start = Instant::now();
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return Ok(ControlFlow::Wait);
        };

        let resized = self.presented != Some([size.width, size.height]);
        // OS resize notifications can arrive much faster than the display.
        // Coalesce them, but always wake for the latest size even if dragging stops.
        if resized
            && let Some(deadline) = self.next_frame
            && start < deadline
        {
            return Ok(ControlFlow::WaitUntil(deadline));
        }

        let scale = w.scale_factor() as f32;
        let bounds = Rect::new(
            0.,
            0.,
            size.width as f32 / scale,
            size.height as f32 / scale,
        );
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
        let again = ui.paint_frame(pixels, scale / step as f32, layout, view);
        // Leave the previous surface attached until a complete replacement is ready.
        if resized {
            self.surface.resize(width, height)?;
        }
        let mut frame = self.surface.buffer_mut()?;
        present_pixels(pixels, &mut frame, size.width as usize, preview);
        w.pre_present_notify();
        frame.present()?;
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
        self.next_frame = Some(start + crate::motion::FRAME);
        if again {
            w.request_redraw();
        }
        Ok(ui
            .redraw_after()
            .and_then(|delay| start.checked_add(delay))
            .map_or(ControlFlow::Wait, ControlFlow::WaitUntil))
    }
}

fn present_pixels(pixels: &Pixmap, frame: &mut [u32], stride: usize, preview: bool) {
    let rgb = |pixel: &tiny_skia::PremultipliedColorU8| {
        u32::from_be_bytes([0, pixel.red(), pixel.green(), pixel.blue()])
    };
    if !preview {
        for (src, dst) in pixels.pixels().iter().zip(frame) {
            *dst = rgb(src);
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

impl<F: FnMut(&mut Ui)> ApplicationHandler for App<F> {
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
            Resized(_) | ScaleFactorChanged { .. } => return window.request_redraw(),
            RedrawRequested => {
                match screen.draw(&mut self.ui, &mut self.view) {
                    Ok(flow) => events.set_control_flow(flow),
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

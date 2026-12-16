use crate::{Context, Event, Key, Pixmap, Ui, input::Kind};
use softbuffer::Surface;
use std::{error::Error, num::NonZeroU32, rc::Rc};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalPosition, LogicalSize},
    event::{
        ElementState, Ime as Composition, MouseButton, MouseScrollDelta, StartCause, WindowEvent,
    },
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key as WKey, ModifiersState, NamedKey},
    window::{CursorIcon, Window as NativeWindow, WindowAttributes, WindowId},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Single native window. Sizes are in logical pixels.
pub struct Window(WindowAttributes);

impl Window {
    pub fn new(title: &str, [w, h]: [u32; 2]) -> Self {
        Self(
            NativeWindow::default_attributes()
                .with_title(title)
                .with_inner_size(LogicalSize::new(w, h)),
        )
    }

    pub fn min_size(mut self, [w, h]: [u32; 2]) -> Self {
        self.0 = self.0.with_min_inner_size(LogicalSize::new(w, h));
        self
    }

    /// The closure is called on demand. Change application state in response
    /// to a widget, not unconditionally on every frame.
    pub fn run(self, view: impl FnMut(&mut Ui)) -> Result<()> {
        let events = EventLoop::new()?;
        events.set_control_flow(ControlFlow::Wait);
        let mut app = App {
            config: self.0,
            view,
            screen: None,
            ui: Context::default(),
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
    ime: bool,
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
            ime: false,
        })
    }

    fn draw(&mut self, ui: &mut Context, view: impl FnOnce(&mut Ui)) -> Result<()> {
        let w = &self.window;
        let size = w.inner_size();
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return Ok(());
        };
        if self
            .pixels
            .as_ref()
            .is_none_or(|p| (p.width(), p.height()) != (size.width, size.height))
        {
            self.surface.resize(width, height)?;
            self.pixels = Pixmap::new(size.width, size.height);
        }
        let pixels = self.pixels.as_mut().ok_or("invalid frame dimensions")?;
        if ui.render(pixels, w.scale_factor() as f32, view) {
            w.request_redraw();
        }

        let mut frame = self.surface.buffer_mut()?;
        for (pixel, dst) in pixels.pixels().iter().zip(frame.iter_mut()) {
            *dst = u32::from_be_bytes([0, pixel.red(), pixel.green(), pixel.blue()]);
        }
        w.pre_present_notify();
        frame.present()?;
        if self.ime != ui.input.ime.is_some() {
            self.ime = ui.input.ime.is_some();
            w.set_ime_allowed(self.ime);
        }
        if let Some(r) = ui.input.ime {
            w.set_ime_cursor_area(LogicalPosition::new(r.x, r.y), LogicalSize::new(r.w, r.h));
        }
        w.set_cursor(match ui.input.hovered() {
            Some(Kind::Edit) => CursorIcon::Text,
            Some(Kind::Slider) => CursorIcon::EwResize,
            Some(Kind::Button) => CursorIcon::Pointer,
            None => CursorIcon::Default,
        });
        Ok(())
    }
}

struct App<F> {
    config: WindowAttributes,
    view: F,
    ui: Context,
    screen: Option<Screen>,
    mods: ModifiersState,
    error: Option<Box<dyn Error>>,
}

impl<F: FnMut(&mut Ui)> ApplicationHandler for App<F> {
    fn new_events(&mut self, events: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            events.set_control_flow(ControlFlow::Wait);
            if let Some(screen) = &self.screen {
                screen.window.request_redraw();
            }
        }
    }

    fn resumed(&mut self, events: &ActiveEventLoop) {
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

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        use WindowEvent::*;
        let Some(screen) = &mut self.screen else {
            return;
        };
        let window = &screen.window;
        let event = match event {
            CloseRequested => return events.exit(),
            Resized(_) | ScaleFactorChanged { .. } => return window.request_redraw(),
            RedrawRequested => {
                if let Err(e) = screen.draw(&mut self.ui, &mut self.view) {
                    self.error = Some(e);
                    events.exit();
                }
                events.set_control_flow(
                    self.ui
                        .redraw_after()
                        .map_or(ControlFlow::Wait, ControlFlow::wait_duration),
                );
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
                match event.logical_key {
                    WKey::Named(NamedKey::Tab) => Event::Tab {
                        reverse: self.mods.shift_key(),
                    },
                    WKey::Named(NamedKey::Escape) => Event::Key(Key::Escape),
                    WKey::Named(NamedKey::Enter) => Event::Key(Key::Enter),
                    WKey::Named(NamedKey::Space) => Event::Key(Key::Space),
                    WKey::Named(NamedKey::ArrowLeft | NamedKey::ArrowDown) => Event::Key(Key::Left),
                    WKey::Named(NamedKey::ArrowRight | NamedKey::ArrowUp) => Event::Key(Key::Right),
                    WKey::Named(NamedKey::Home) => Event::Key(Key::Home),
                    WKey::Named(NamedKey::End) => Event::Key(Key::End),
                    WKey::Named(NamedKey::Backspace) => Event::Key(Key::Backspace),
                    WKey::Named(NamedKey::Delete) => Event::Key(Key::Delete),
                    WKey::Character(c) if shortcut && c.eq_ignore_ascii_case("a") => {
                        Event::Key(Key::SelectAll)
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

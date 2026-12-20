//! Transient desktop picking. All capture resources live only for this gesture.
use super::{App, Result, Screen};
use crate::{Context, Event, Rect, color_picker::Rgba, eyedropper::Magnifier};
#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
use crate::{Pixmap, viewport::ScaleMode};
use std::time::Instant;
use winit::{
    dpi::PhysicalSize,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow},
    keyboard::{Key, NamedKey},
    window::{CursorIcon, Window, WindowId, WindowLevel},
};

mod capture;
#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
mod portal;

pub(super) fn use_portal(_events: &ActiveEventLoop) -> bool {
    #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
    {
        use winit::platform::wayland::ActiveEventLoopExtWayland;
        // XWayland cannot see native Wayland windows either.
        _events.is_wayland()
            || std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland")
                && std::env::var_os("WAYLAND_DISPLAY").is_some()
    }
    #[cfg(not(all(target_os = "linux", not(target_env = "ohos"))))]
    false
}

enum Mode {
    Live {
        capture: Box<capture::Capture>,
        monitors: Vec<Rect>,
        origin: Rect,
        next: Instant,
        last: Option<Rect>,
    },
    #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
    Waiting(std::sync::mpsc::Receiver<std::result::Result<Option<Pixmap>, String>>),
    #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
    Still {
        image: Pixmap,
        pressed: bool,
        focused: bool,
    },
}

pub(super) struct Session {
    owner: usize,
    mode: Mode,
    popup: Option<Screen>,
    ui: Context,
    cursor: [i32; 2],
    previous: Option<Magnifier>,
}

pub(super) enum Action {
    Continue,
    End(Option<Rgba>),
}

impl<F> App<F> {
    pub(super) fn pick_event(
        &mut self,
        events: &ActiveEventLoop,
        id: WindowId,
        event: &WindowEvent,
    ) -> bool {
        let Some(main) = &self.screen else {
            return false;
        };
        let window = &main.window;
        if let Some(session) = self.picker.as_mut() {
            // Windows underneath the lens need to repaint on uncomposited X11.
            if id == window.id()
                && matches!(
                    event,
                    WindowEvent::CloseRequested
                        | WindowEvent::RedrawRequested
                        | WindowEvent::ModifiersChanged(_)
                )
            {
                return false;
            }
            if id != window.id() && !session.popup.as_ref().is_some_and(|p| p.window.id() == id) {
                return true;
            }
            let progress = session.event(window, id, event);
            self.finish_pick(events, progress);
            return true;
        }
        if id != window.id()
            || !matches!(
                event,
                WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    button: MouseButton::Left,
                    ..
                }
            )
        {
            return false;
        }
        let Some((owner, origin, pos)) = self.ui.input.eyedropper() else {
            return false;
        };
        self.ui.event(Event::Blur);
        self.ui.input.pick.failed = None;
        match Session::start(events, window, owner, origin, pos) {
            Ok(mut session) => {
                session.ui.set_style(self.ui.style());
                self.ui.input.pick.pending = Some(owner);
                if self.ui.input.pick.portal {
                    window.request_redraw();
                }
                self.picker = Some(Box::new(session));
                events.set_control_flow(ControlFlow::Wait);
            }
            Err(error) => {
                eprintln!("Luma screen picker: {error}");
                self.ui.input.pick.failed = Some(owner);
                window.request_redraw();
            }
        }
        true
    }

    pub(super) fn finish_pick(&mut self, events: &ActiveEventLoop, progress: Result<Action>) {
        if matches!(progress, Ok(Action::Continue)) {
            return;
        }
        let Some(session) = self.picker.take() else {
            return;
        };
        let pick = &mut self.ui.input.pick;
        pick.pending = None;
        match progress {
            Ok(Action::End(Some(color))) => pick.picked = Some((session.owner, color)),
            Err(error) => {
                eprintln!("Luma screen picker: {error}");
                pick.failed = Some(session.owner);
            }
            _ => {}
        }
        drop(session);
        if let Some(main) = &mut self.screen {
            main.cursor = CursorIcon::Default;
            main.window.set_cursor(main.cursor);
            main.window.request_redraw();
        }
        events.set_control_flow(ControlFlow::Wait);
    }
}

impl Session {
    fn start(
        events: &ActiveEventLoop,
        window: &Window,
        owner: usize,
        button: Rect,
        pos: [f32; 2],
    ) -> Result<Self> {
        #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
        if use_portal(events) {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::Builder::new()
                .name("luma-portal".into())
                .spawn(move || {
                    let _ = tx.send(portal::screenshot().map_err(|e| e.to_string()));
                })?;
            return Ok(Self {
                owner,
                mode: Mode::Waiting(rx),
                popup: None,
                ui: Context::default(),
                cursor: [-1, -1],
                previous: None,
            });
        }

        let at = window.inner_position()?;
        let scale = window.scale_factor() as f32;
        let origin = Rect::new(
            at.x as f32 + button.x * scale,
            at.y as f32 + button.y * scale,
            button.w * scale,
            button.h * scale,
        );
        let cursor = [
            at.x + (pos[0] * scale) as i32,
            at.y + (pos[1] * scale) as i32,
        ];
        let capture = capture::Capture::new()?;
        let props = Window::default_attributes()
            .with_title("Luma eyedropper")
            .with_decorations(false)
            .with_resizable(false)
            .with_active(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_visible(false)
            .with_inner_size(winit::dpi::LogicalSize::<u32>::from(Magnifier::SIZE));
        #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
        let props =
            winit::platform::x11::WindowAttributesExtX11::with_override_redirect(props, true);
        #[cfg(target_os = "windows")]
        let props =
            winit::platform::windows::WindowAttributesExtWindows::with_skip_taskbar(props, true);
        let popup = Screen::open(events, props, [0; 2])?;
        popup.window.set_cursor_hittest(false)?;
        window.set_cursor(CursorIcon::Crosshair);
        Ok(Self {
            owner,
            mode: Mode::Live {
                capture: Box::new(capture),
                monitors: monitor_bounds(events),
                origin,
                next: Instant::now(),
                last: None,
            },
            popup: Some(popup),
            ui: Context::default(),
            cursor,
            previous: None,
        })
    }

    fn event(&mut self, window: &Window, id: WindowId, event: &WindowEvent) -> Result<Action> {
        use WindowEvent::*;
        if matches!(
            event,
            CloseRequested
                | MouseInput {
                    button: MouseButton::Right,
                    ..
                }
        ) || matches!(event,KeyboardInput{event,..} if event.logical_key==Key::Named(NamedKey::Escape))
        {
            return Ok(Action::End(None));
        }
        match &mut self.mode {
            Mode::Live {
                capture,
                origin,
                next,
                ..
            } if id == window.id() => match event {
                CursorMoved { position, .. } => {
                    *next = (*next).min(Instant::now() + crate::motion::FRAME);
                    let at = window.inner_position()?;
                    self.cursor = [
                        at.x + position.x.floor() as i32,
                        at.y + position.y.floor() as i32,
                    ];
                }
                MouseInput {
                    state: ElementState::Released,
                    button: MouseButton::Left,
                    ..
                } => {
                    let point = capture.point(self.cursor)?;
                    let released = if cfg!(target_os = "macos") {
                        self.cursor
                    } else {
                        point
                    };
                    if origin.contains(released.map(|v| v as f32)) {
                        return Ok(Action::End(None));
                    }
                    // Remove the lens before the final read, even after a fast jump.
                    if let Some(popup) = self.popup.take() {
                        popup.window.set_visible(false);
                    }
                    return Ok(Action::End(Some(capture.sample(point)?.color())));
                }
                Focused(false) | Occluded(true) => return Ok(Action::End(None)),
                _ => {}
            },
            Mode::Live { .. }
                if matches!(
                    event,
                    RedrawRequested | Resized(_) | ScaleFactorChanged { .. }
                ) =>
            {
                self.previous = None;
            }
            #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
            Mode::Still {
                image,
                pressed,
                focused,
            } if id != window.id() => {
                let popup = self.popup.as_mut().unwrap();
                let size = popup.window.inner_size();
                let area = Rect::new(0., 0., size.width as f32, size.height as f32);
                let view = crate::viewport::Viewport::new(
                    area,
                    [image.width(), image.height()],
                    ScaleMode::Fit,
                    1.,
                );
                match event {
                    CursorMoved { position, .. } => {
                        self.cursor = [position.x.floor() as i32, position.y.floor() as i32];
                        popup.window.request_redraw();
                    }
                    CursorLeft { .. } => self.cursor = [-1, -1],
                    Focused(false) if *focused => return Ok(Action::End(None)),
                    Focused(active) => *focused = *active,
                    MouseInput {
                        state,
                        button: MouseButton::Left,
                        ..
                    } => {
                        if state.is_pressed() {
                            *pressed = true;
                        } else if *pressed {
                            return Ok(Action::End(
                                still_sample(image, view, self.cursor).map(|s| s.color()),
                            ));
                        }
                    }
                    RedrawRequested => {
                        let sample = still_sample(image, view, self.cursor);
                        popup.draw(&mut self.ui, &mut |ui: &mut crate::Ui| {
                            let scale = ui.paint.scale();
                            let logical = |r: Rect| {
                                Rect::new(r.x / scale, r.y / scale, r.w / scale, r.h / scale)
                            };
                            ui.clear(ui.style().dark.background);
                            ui.paint.image_fit(logical(view.image), image);
                            if let Some(sample) = &sample {
                                let pos = Magnifier::position(
                                    logical(area),
                                    self.cursor.map(|n| n as f32 / scale),
                                    1.,
                                );
                                sample.paint(&mut ui.paint, pos);
                            }
                        })?;
                        popup.window.set_cursor(CursorIcon::Crosshair);
                    }
                    Resized(_) | ScaleFactorChanged { .. } => popup.window.request_redraw(),
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(Action::Continue)
    }

    pub(super) fn update(&mut self, events: &ActiveEventLoop) -> Result<Action> {
        match &mut self.mode {
            Mode::Live {
                capture,
                monitors,
                next,
                last,
                ..
            } => {
                let now = Instant::now();
                if now >= *next {
                    let point = capture.point(self.cursor)?;
                    let popup = self.popup.as_mut().unwrap();
                    let pt = point.map(|i| i as f32);
                    let area = monitors
                        .iter()
                        .copied()
                        .find(|r| r.contains(pt))
                        .ok_or("pointer outside all displays")?;
                    let scale = popup.window.scale_factor() as f32;
                    let unit = if cfg!(target_os = "macos") { 1. } else { scale };
                    let [x, y] = Magnifier::position(area, pt, unit);
                    let rect = Rect::new(
                        x,
                        y,
                        Magnifier::SIZE[0] as f32 * unit,
                        Magnifier::SIZE[1] as f32 * unit,
                    );
                    let covered = last.is_some_and(|r| r.inset(-8.).contains(pt));
                    let moved = *last != Some(rect);
                    if moved {
                        #[cfg(target_os = "macos")]
                        popup
                            .window
                            .set_outer_position(winit::dpi::LogicalPosition::new(x, y));
                        #[cfg(not(target_os = "macos"))]
                        popup
                            .window
                            .set_outer_position(winit::dpi::PhysicalPosition::new(
                                x as i32, y as i32,
                            ));
                    }
                    let size = PhysicalSize::new(
                        (scale * Magnifier::SIZE[0] as f32).round() as u32,
                        (scale * Magnifier::SIZE[1] as f32).round() as u32,
                    );
                    if popup.window.inner_size() != size {
                        let _ = popup.window.request_inner_size(size);
                    }
                    // If the old window covered the new sampling point, let the
                    // compositor finish moving it before reading that location.
                    if !covered {
                        let lens = capture.sample(point)?;
                        if self.previous.as_ref() != Some(&lens) {
                            popup.draw(&mut self.ui, &mut |ui: &mut crate::Ui| {
                                lens.paint(&mut ui.paint, [0., 0.])
                            })?;
                            self.previous = Some(lens);
                        }
                    }
                    if last.is_none() {
                        popup.window.set_visible(true);
                    }
                    *last = Some(rect);
                    *next = now
                        + if moved {
                            crate::motion::FRAME
                        } else {
                            std::time::Duration::from_millis(80)
                        };
                }
                events.set_control_flow(ControlFlow::WaitUntil(*next));
            }
            #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
            Mode::Waiting(rx) => match rx.try_recv() {
                Ok(Ok(Some(image))) => {
                    let props = Window::default_attributes()
                        .with_title("Luma · 屏幕取色")
                        .with_fullscreen(Some(winit::window::Fullscreen::Borderless(None)))
                        .with_decorations(false);
                    self.popup = Some(Screen::open(events, props, [0; 2])?);
                    self.mode = Mode::Still {
                        image,
                        pressed: false,
                        focused: false,
                    };
                    events.set_control_flow(ControlFlow::Wait);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => events.set_control_flow(
                    ControlFlow::WaitUntil(Instant::now() + std::time::Duration::from_millis(50)),
                ),
                Ok(Ok(None)) => return Ok(Action::End(None)),
                Ok(Err(e)) => return Err(e.into()),
                Err(_) => return Err("screen portal unavailable".into()),
            },
            #[cfg(all(target_os = "linux", not(target_env = "ohos")))]
            Mode::Still { .. } => {}
        }
        Ok(Action::Continue)
    }
}

#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
fn still_sample(
    image: &Pixmap,
    view: crate::viewport::Viewport,
    cursor: [i32; 2],
) -> Option<Magnifier> {
    let [u, v] = view.pick(cursor.map(|i| i as f32))?;
    Magnifier::at_uv(image, [u, v])
}

fn monitor_bounds(events: &ActiveEventLoop) -> Vec<Rect> {
    events
        .available_monitors()
        .map(|m| {
            let p = m.position();
            let s = m.size();
            let unit = if cfg!(target_os = "macos") {
                m.scale_factor() as f32
            } else {
                1.
            };
            Rect::new(
                p.x as f32 / unit,
                p.y as f32 / unit,
                s.width as f32 / unit,
                s.height as f32 / unit,
            )
        })
        .collect()
}

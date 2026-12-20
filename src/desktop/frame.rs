//! Native move and resize gestures for a client-drawn application toolbar.
use super::{NativeWindow, WindowApp};
use crate::{Rect, Ui, mix};
use std::time::{Duration, Instant};
use winit::window::{CursorIcon, ResizeDirection};

pub(super) const HEIGHT: f32 = 58.;
const BUTTON: f32 = 38.;
const EDGE: f32 = 8.;

#[derive(Default)]
pub(super) struct Frame {
    last_press: Option<(Instant, [f32; 2])>,
    pending_drag: Option<[f32; 2]>,
    maximized: bool,
    size: [f32; 2],
    fit: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Action {
    Minimize,
    Maximize,
    Close,
}

fn edge([x, y]: [f32; 2], w: f32, h: f32) -> Option<ResizeDirection> {
    use ResizeDirection::*;
    if x < 0. || y < 0. || x >= w || y >= h {
        return None;
    }
    let left = x < EDGE;
    let right = x >= w - EDGE;
    let top = y < EDGE;
    let bottom = y >= h - EDGE;
    match (left, right, top, bottom) {
        (true, _, true, _) => Some(NorthWest),
        (_, true, true, _) => Some(NorthEast),
        (true, _, _, true) => Some(SouthWest),
        (_, true, _, true) => Some(SouthEast),
        (true, _, _, _) => Some(West),
        (_, true, _, _) => Some(East),
        (_, _, true, _) => Some(North),
        (_, _, _, true) => Some(South),
        _ => None,
    }
}

pub(super) fn cursor(direction: ResizeDirection) -> CursorIcon {
    use ResizeDirection::*;
    match direction {
        West | East => CursorIcon::EwResize,
        North | South => CursorIcon::NsResize,
        NorthEast | SouthWest => CursorIcon::NeswResize,
        NorthWest | SouthEast => CursorIcon::NwseResize,
    }
}

impl Frame {
    pub fn update(&mut self, bounds: Rect, maximized: bool, fit: f32) {
        self.fit = fit;
        self.maximized = maximized;
        self.size = [bounds.w, bounds.h];
    }
    pub fn edge(&self, p: [f32; 2]) -> Option<ResizeDirection> {
        if self.maximized {
            return None;
        }
        edge(
            p.map(|v| v * self.fit),
            self.size[0] * self.fit,
            self.size[1] * self.fit,
        )
    }
    pub fn release(&mut self) {
        self.pending_drag = None;
    }
    pub fn moved(&mut self, window: &NativeWindow, p: [f32; 2]) {
        if let Some(origin) = self.pending_drag
            && (p[0] - origin[0]).hypot(p[1] - origin[1]) >= 3.
        {
            self.pending_drag = None;
            self.last_press = None;
            let _ = window.drag_window();
        }
    }
    pub fn press(&mut self, window: &NativeWindow, p: [f32; 2], over_control: bool) -> bool {
        self.pending_drag = None;
        if let Some(side) = self.edge(p)
            && window.is_resizable()
        {
            self.last_press = None;
            return window.drag_resize_window(side).is_ok();
        }
        if p[1] >= HEIGHT || over_control {
            self.last_press = None;
            return false;
        }
        let now = Instant::now();
        if let Some((when, last)) = self.last_press.take()
            && now.duration_since(when) <= Duration::from_millis(420)
            && (last[0] - p[0]).hypot(last[1] - p[1]) < 5.
        {
            window.set_maximized(!window.is_maximized());
            window.request_redraw();
        } else {
            // Starting a native drag on pointer down can consume the second
            // click. Wait for real movement before handing off to the OS.
            self.last_press = Some((now, p));
            self.pending_drag = Some(p);
        }
        true
    }
}

pub(super) fn draw(
    ui: &mut Ui,
    app: &mut impl WindowApp,
    maximized: bool,
    fit: f32,
) -> Option<Action> {
    let b = ui.bounds();
    let r = ui.content;
    if !app.overlay_toolbar() {
        ui.content = Rect::new(r.x, r.y + HEIGHT, r.w, (r.h - HEIGHT).max(0.));
    }
    ui.area = ui.content.inset(20.);
    app.draw(ui);
    if app.covers_toolbar() {
        return None;
    }

    // Paint last so that full-bleed backgrounds and clear() stay under the toolbar.
    let t = ui.theme;
    let bar = Rect::new(0., 0., b.w, HEIGHT);
    if !app.overlay_toolbar() {
        ui.paint.rounded(bar, 0., t.surface);
        ui.paint
            .rounded(Rect::new(0., HEIGHT - 1., b.w, 1.), 0., t.border);
    }
    let button = BUTTON / fit;
    let left = b.w - 3. * button - 12. / fit;
    app.toolbar(
        ui,
        Rect {
            w: left.max(0.),
            ..bar
        },
    );
    let mut action = None;
    for (i, cmd) in [Action::Minimize, Action::Maximize, Action::Close]
        .into_iter()
        .enumerate()
    {
        let h = (36. / fit).min(HEIGHT - 2.);
        let rect = Rect::new(left + button * i as f32, bar.cy() - h * 0.5, button, h);
        if ui.clickable_at(rect, |p, hover, down| {
            let (x, y) = (rect.cx(), rect.cy());
            let c = if hover && cmd == Action::Close {
                0xd34a40
            } else {
                t.text
            };
            if hover {
                p.circle(x, y, 15., mix(t.surface, c, if down { 0.25 } else { 0.1 }));
            }
            match cmd {
                Action::Minimize => p.line(&[(x - 5.5, y + 3.), (x + 5.5, y + 3.)], 1.5, c),
                Action::Maximize => {
                    let d = if maximized { 1.5 } else { 0. };
                    if maximized {
                        p.line(
                            &[(x - 3., y - 6.), (x + 6., y - 6.), (x + 6., y + 3.)],
                            1.3,
                            c,
                        );
                    }
                    let rect = Rect::new(x - 5., y - 5. + d, 10. - d, 10. - d);
                    if let Some(path) = rect.rounded_path(1.6) {
                        p.stroke(&path, 1.4, c);
                    }
                }
                Action::Close => {
                    p.line(&[(x - 5., y - 5.), (x + 5., y + 5.)], 1.5, c);
                    p.line(&[(x - 5., y + 5.), (x + 5., y - 5.)], 1.5, c);
                }
            }
        }) {
            action = Some(cmd);
        }
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges_corners_and_client_content_are_distinct() {
        use ResizeDirection::*;
        for (x, y, side) in [
            (0., 0., NorthWest),
            (499., 2., NorthEast),
            (0., 399., SouthWest),
            (499., 399., SouthEast),
            (180., 0., North),
            (180., 399., South),
            (0., 140., West),
            (499., 140., East),
        ] {
            assert_eq!(edge([x, y], 500., 400.), Some(side));
        }
        assert_eq!(edge([30., 25.], 500., 400.), None);
        assert_eq!(edge([300., 200.], 500., 400.), None);
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    use crate::{Context, Event, Pixmap};
    #[test]
    fn toolbar_does_not_cover_content_and_controls_are_clickable() {
        let mut ctx = Context::default();
        let mut pixels = Pixmap::new(600, 400).unwrap();
        let mut render = |ctx: &mut Context| {
            let mut action = None;
            ctx.render(&mut pixels, 1., |ui| {
                action = draw(
                    ui,
                    &mut |ui: &mut Ui| {
                        assert_eq!(
                            ui.content_bounds(),
                            Rect::new(0., HEIGHT, 600., 400. - HEIGHT)
                        );
                        assert_eq!(ui.available(), ui.content_bounds().inset(20.));
                        ui.clear(0x102030);
                    },
                    false,
                    1.,
                );
            });
            action
        };
        assert_eq!(render(&mut ctx), None);
        for (x, command) in [
            (493., Action::Minimize),
            (531., Action::Maximize),
            (569., Action::Close),
        ] {
            ctx.event(Event::Move(x, 29.));
            ctx.event(Event::Down);
            ctx.event(Event::Up);
            assert_eq!(render(&mut ctx), Some(command));
        }
    }
}

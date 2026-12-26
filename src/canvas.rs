//! Direct manipulation of a two-dimensional surface. Gesture capture is
//! scoped to the canvas hit on press, even when a pointer leaves its bounds.
use crate::{
    Event, Rect, TouchPhase, Ui,
    input::{Input, Kind},
};

#[derive(Clone, Copy, Debug, Default)]
pub struct CanvasInput {
    pub pan: [f32; 2],
    /// Natural logarithm of the scale factor. Zero means no change.
    pub zoom: f32,
    pub anchor: Option<[f32; 2]>,
    pub hover: Option<[f32; 2]>,
    /// Single touch before it turns into a pan or pinch.
    pub contact: Option<[f32; 2]>,
    /// Latest captured position, including when outside the visible canvas.
    pub drag_position: Option<[f32; 2]>,
    pub tapped: Option<[f32; 2]>,
    pub held: bool,
    pub released: bool,
    pub cancelled: bool,
}

#[derive(Default)]
pub(crate) struct Tracker {
    owner: Option<usize>,
    fingers: [Option<(Option<u64>, [f32; 2])>; 2],
    start: [f32; 2],
    moved: bool,
    frame: CanvasInput,
}
impl Tracker {
    pub(crate) fn drag(&self) -> ([f32; 2], Option<[f32; 2]>) {
        (
            self.start,
            self.fingers.iter().flatten().next().map(|v| v.1),
        )
    }
    fn pair(&self) -> Option<([f32; 2], f32)> {
        let [Some((_, a)), Some((_, b))] = self.fingers else {
            return None;
        };
        Some((
            [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5],
            (a[0] - b[0]).hypot(a[1] - b[1]).max(4.),
        ))
    }
    fn delta(&mut self, d: [f32; 2]) {
        for (sum, v) in self.frame.pan.iter_mut().zip(d) {
            *sum += v;
        }
    }
    fn motion(&mut self, i: usize, p: [f32; 2]) {
        let pair = self.pair();
        self.frame.drag_position = Some(p);
        let f = self.fingers[i].as_mut().unwrap();
        let old = std::mem::replace(&mut f.1, p);
        if let Some((mid, dist)) = pair {
            let (to, new) = self.pair().unwrap();
            self.frame.zoom += (new / dist).ln();
            self.frame.anchor = Some(to);
            self.delta([to[0] - mid[0], to[1] - mid[1]]);
        } else {
            let origin = if self.moved { old } else { self.start };
            let d = [p[0] - origin[0], p[1] - origin[1]];
            if self.moved || d[0].hypot(d[1]) > 4. {
                self.moved = true;
                self.delta(d);
            }
        }
    }
    pub fn end(&mut self, hits: &[(Rect, Kind)]) {
        if self.fingers == [None; 2]
            || !self
                .owner
                .is_some_and(|i| hits.get(i).is_some_and(|(_, k)| *k == Kind::Canvas))
        {
            *self = Self::default();
        } else {
            self.frame = CanvasInput::default();
        }
    }
}
impl Input {
    pub(crate) fn canvas_event(&mut self, event: &Event) -> Option<bool> {
        use TouchPhase::*;
        let (key, phase, p) = match event {
            Event::Touch { id, phase, x, y } if self.finger.is_none() => {
                (Some(*id), *phase, [*x, *y])
            }
            Event::Down => (None, Start, self.pointer?),
            Event::Move(x, y) => (None, Move, [*x, *y]),
            Event::Up => (None, End, self.pointer.unwrap_or(self.canvas.start)),
            Event::Blur if self.canvas.owner.is_some() => {
                self.canvas.fingers = [None; 2];
                self.canvas.frame.cancelled = true;
                return None;
            }
            Event::Pan(..) | Event::Zoom(_) => {
                let under_cursor = self.hit().filter(|&i| self.hits[i].1 == Kind::Canvas);
                let i = match (under_cursor, event) {
                    (Some(i), _) => i,
                    (None, Event::Zoom(_)) => {
                        let mut list = self
                            .hits
                            .iter()
                            .enumerate()
                            .filter(|(_, (_, k))| *k == Kind::Canvas);
                        let i = list.next()?.0;
                        if list.next().is_some() {
                            return None;
                        }
                        i
                    }
                    _ => return None,
                };
                self.canvas.owner = Some(i);
                match *event {
                    Event::Pan(x, y) if x.is_finite() && y.is_finite() => self.canvas.delta([x, y]),
                    Event::Zoom(z) if z.is_finite() => {
                        self.canvas.frame.zoom += z;
                        self.canvas.frame.anchor = under_cursor.and(self.pointer);
                    }
                    _ => {}
                }
                return Some(true);
            }
            _ => return None,
        };
        if phase == Start {
            if self.canvas.fingers == [None; 2] {
                if self.active.is_some()
                    || self.sliding.is_some_and(|r| r.contains(p))
                    || self.bars.dragging()
                {
                    return None;
                }
                let i = self.hits.iter().rposition(|(r, _)| r.contains(p))?;
                if self.hits[i].1 != Kind::Canvas {
                    return None;
                }
                self.focus = None;
                self.keyboard = false;
                self.canvas = Tracker {
                    owner: Some(i),
                    start: p,
                    ..Default::default()
                };
            } else {
                if key.is_none()
                    || self
                        .canvas
                        .fingers
                        .iter()
                        .flatten()
                        .any(|(id, _)| id.is_none() || *id == key)
                {
                    return Some(false);
                }
                self.canvas.moved = true;
            }
            if let Some(slot) = self.canvas.fingers.iter_mut().find(|f| f.is_none()) {
                *slot = Some((key, p));
            }
        } else {
            let i = self
                .canvas
                .fingers
                .iter()
                .position(|v| v.is_some_and(|(id, _)| id == key))?;
            if phase == Cancel {
                self.canvas.fingers = [None; 2];
                self.canvas.frame.cancelled = true;
            } else {
                if phase == Move || self.pointer.is_some() || key.is_some() {
                    self.canvas.motion(i, p);
                }
                if phase == End {
                    self.canvas.fingers[i] = None;
                    if self.canvas.fingers == [None; 2] {
                        self.canvas.frame.released = true;
                        if !self.canvas.moved && (key.is_some() || self.pointer.is_some()) {
                            self.canvas.frame.tapped = Some(p);
                        }
                    }
                }
            }
        }
        self.pointer = key.is_none().then_some(p);
        Some(true)
    }
}
impl Ui<'_> {
    /// Press/drag, two-finger pan and pinch, or wheel zoom at the cursor.
    pub fn canvas_input(&mut self, area: Rect) -> CanvasInput {
        let hit = self.input.register(area, Kind::Canvas);
        let track = &self.input.canvas;
        let mut out = CanvasInput::default();
        if track.owner == Some(hit.id) {
            out = track.frame;
            out.held = track.fingers != [None; 2];
            if out.held && !track.moved {
                out.contact = Some(track.start);
            }
            out.tapped = out.tapped.filter(|p| area.contains(*p));
        }
        if hit.hover {
            out.hover = self.input.pointer;
            if self.input.scroll != 0. {
                out.zoom += self.input.scroll * 0.13;
                out.anchor = out.hover;
            }
        }
        out
    }
}

/// Snapshot of a non-interactive backdrop while the foreground canvas has
/// exclusive pointer capture. Hit IDs remain stable for the drag owner.
pub struct DragBackdrop {
    pixels: crate::Pixmap,
    hits: Vec<(Rect, Kind)>,
    scale: f32,
}
impl Ui<'_> {
    pub fn canvas_press(&self) -> Option<[f32; 2]> {
        let c = &self.input.canvas;
        (c.owner.is_some() && c.fingers != [None; 2]).then_some(c.start)
    }
    pub fn capture_backdrop(&mut self) -> DragBackdrop {
        DragBackdrop {
            pixels: self.paint.snapshot(),
            hits: self.input.hits.clone(),
            scale: self.paint.scale(),
        }
    }
    pub fn restore_backdrop(&mut self, layer: &DragBackdrop) -> bool {
        if self.canvas_press().is_none()
            || layer.scale != self.paint.scale()
            || layer.pixels.width() != self.paint.target.width()
            || layer.pixels.height() != self.paint.target.height()
        {
            return false;
        }
        self.paint.background(&layer.pixels);
        self.input.hits.clone_from(&layer.hits);
        true
    }
}

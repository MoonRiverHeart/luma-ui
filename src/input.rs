use crate::{Rect, dock::Drag};
use std::{collections::HashMap, path::PathBuf, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Key {
    Enter,
    Space,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Backspace,
    Delete,
    SelectAll,
    Copy,
    Escape,
}

#[derive(Debug, Clone)]
pub enum Event {
    Move(f32, f32),
    /// Primary-finger capture. Coordinates are in logical pixels.
    Touch {
        id: u64,
        phase: TouchPhase,
        x: f32,
        y: f32,
    },
    Scroll(f32),
    Pan(f32, f32),
    Zoom(f32),
    Drop(PathBuf),
    Leave,
    Down,
    Up,
    Blur,
    Tab {
        reverse: bool,
    },
    Key(Key),
    Text(String),
    Preedit(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchPhase {
    Start,
    Move,
    End,
    Cancel,
}

/// Pointer positions in logical window coordinates, including outside the text area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextDrag {
    pub start: [f32; 2],
    pub end: [f32; 2],
    /// True on the first frame, even if the pointer has already been released.
    pub started: bool,
    /// True only on the final frame of a completed drag.
    pub released: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    #[cfg(feature = "screen-picker")]
    Eyedropper,
    Button,
    Slider,
    Drag,
    Viewport,
    Canvas,
    Edit,
    Multiline,
    Text,
}

impl Kind {
    pub(crate) fn is_editor(self) -> bool {
        matches!(self, Self::Edit | Self::Multiline)
    }
}

#[derive(Default)]
pub(crate) struct Input {
    #[cfg(feature = "screen-picker")]
    pub pick: crate::eyedropper::PickState,
    pub bars: crate::Scrollbars,
    pub hits: Vec<(Rect, Kind)>,
    pub activation: Option<Rect>,
    // While the body is in flight, a press there settles the transition.
    // Navigation outside this region stays live even during rapid taps.
    pub sliding: Option<Rect>,
    pub settle_page: bool,
    pub pointer: Option<[f32; 2]>,
    pub drags: Vec<(usize, Drag)>,
    pub finger: Option<u64>,
    pub canvas: crate::canvas::Tracker,
    pub active: Option<usize>,
    pub focus: Option<usize>,
    pub keyboard: bool,
    clicks: Vec<usize>,
    drag: Option<(usize, f32)>,
    pub text_drag: Option<(usize, TextDrag)>,
    pub keys: Vec<(usize, Key)>,
    pub edits: Vec<(usize, Edit)>,
    pub copied_text: Option<String>,
    pub editors: HashMap<usize, Editor>,
    pub ime: Option<Rect>,
    pub redraw: bool,
    pub delay: Option<Duration>,
    pub files: Vec<PathBuf>,
    pub scroll: f32,
    pub shortcuts: Vec<Key>,
    pub pressed: Vec<Key>,
}

#[derive(Default)]
pub(crate) struct Editor {
    pub caret: usize,
    pub offset: f32,
    pub first: usize,
    pub anchor: Option<usize>,
    pub copied: Option<String>,
    pub autoscroll: bool,
    pub preedit: String,
}

// Editor pointer and keyboard events share one queue. A complete drag, copy
// and replacement can all arrive before the next frame.
pub(crate) enum Edit {
    Press([f32; 2]),
    Extend([f32; 2]),
    Input(Event),
}

pub(crate) struct Response {
    pub id: usize,
    pub hover: bool,
    pub pressed: bool,
    pub clicked: bool,
    pub focused: bool,
    pub ring: bool,
    pub drag: Option<f32>,
}

impl Input {
    #[cfg(feature = "screen-picker")]
    pub fn eyedropper(&self) -> Option<(usize, Rect, [f32; 2])> {
        let id = self.hit()?;
        let (rect, kind) = self.hits[id];
        (kind == Kind::Eyedropper).then_some((id, rect, self.pointer?))
    }

    pub fn hit(&self) -> Option<usize> {
        let pos = self.pointer?;
        if self.sliding.is_some_and(|r| r.contains(pos)) {
            return None;
        }
        let exact = self.hits.iter().rposition(|(r, _)| r.contains(pos));
        if exact.is_some() || self.finger.is_none() {
            return exact;
        }
        // Only expand touch targets into empty space. Prefer the nearest
        // control when two hit areas share a gap.
        self.hits
            .iter()
            .enumerate()
            .filter_map(|(id, (r, kind))| {
                // The image boundary also defines which pixels are pickable.
                if *kind == Kind::Viewport {
                    return None;
                }
                let dx = (pos[0] - r.cx()).abs();
                let dy = (pos[1] - r.cy()).abs();
                (r.w > 0. && r.h > 0. && dx <= r.w.max(44.) / 2. && dy <= r.h.max(44.) / 2.)
                    .then_some((id, dx * dx + dy * dy))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }

    #[cfg(feature = "desktop")]
    pub fn hovered(&self) -> Option<Kind> {
        if self.text_drag.is_some_and(|(_, d)| !d.released) {
            return Some(Kind::Text);
        }
        self.hit().map(|i| self.hits[i].1)
    }

    #[cfg(feature = "desktop")]
    pub fn multiline(&self) -> bool {
        self.focus
            .is_some_and(|i| self.hits[i].1 == Kind::Multiline)
    }

    fn focus(&mut self, id: Option<usize>, keyboard: bool) {
        if let Some(i) = id
            && self.hits[i].1.is_editor()
        {
            // Keep the previous editing state until queued input is consumed.
            self.editors.entry(i).or_insert_with(|| Editor {
                caret: usize::MAX,
                ..Editor::default()
            });
        }
        self.keyboard = keyboard;
        self.focus = id;
    }

    // 记录两次绘制之间的完整拖动，释放点即使移出起始区域也交给原控件。
    fn push_drag(&mut self, event: Drag) -> bool {
        if let Some(id) = self.active
            && matches!(self.hits[id].1, Kind::Drag | Kind::Viewport)
        {
            self.drags.push((id, event));
            return true;
        }
        false
    }

    fn drag_to_pointer(&mut self) -> bool {
        if let (Some((_, drag)), Some(point)) = (&mut self.text_drag, self.pointer)
            && !drag.released
        {
            drag.end = point;
            return true;
        }
        if let (Some(i), Some(point)) = (self.active, self.pointer)
            && self.hits[i].1.is_editor()
        {
            if let Some((id, Edit::Extend(last))) = self.edits.last_mut()
                && *id == i
            {
                *last = point;
            } else if !matches!(self.edits.last(),Some((id,Edit::Press(start))) if *id==i && *start==point)
            {
                self.edits.push((i, Edit::Extend(point)));
            }
            return true;
        }
        if let (Some(i), Some([x, _])) = (self.active, self.pointer)
            && self.hits[i].1 == Kind::Slider
        {
            self.drag = Some((i, x));
            return true;
        }
        false
    }

    // Route events against the last displayed layout. A complete click can
    // arrive between redraws, so release must not depend on a pressed frame.
    pub fn event(&mut self, event: Event) -> bool {
        if let Some(redraw) = self.canvas_event(&event) {
            return redraw;
        }
        match event {
            Event::Pan(..) | Event::Zoom(_) => return false,
            Event::Touch { id, phase, x, y } => {
                match phase {
                    TouchPhase::Start if self.finger.is_none() => {
                        self.finger = Some(id);
                        self.pointer = Some([x, y]);
                        return self.event(Event::Down);
                    }
                    _ if self.finger != Some(id) => return false,
                    TouchPhase::Start => return false,
                    TouchPhase::Move => return self.event(Event::Move(x, y)),
                    TouchPhase::End => {
                        self.pointer = Some([x, y]);
                        self.event(Event::Up);
                    }
                    TouchPhase::Cancel => {
                        self.push_drag(Drag::Cancel);
                        self.bars.cancel();
                        self.active = None;
                        self.drag = None;
                        self.text_drag = None;
                    }
                }
                self.finger = None;
                self.pointer = None;
            }
            Event::Drop(file) => self.files.push(file),
            Event::Scroll(lines) => self.scroll += lines,
            Event::Move(x, y) => {
                let old = self.hit();
                self.pointer = Some([x, y]);
                return self.bars.motion(y)
                    || self.push_drag(Drag::Move([x, y]))
                    || self.drag_to_pointer()
                    || old != self.hit()
                    || old.is_some_and(|id| {
                        matches!(self.hits[id].1, Kind::Drag | Kind::Viewport | Kind::Canvas)
                    });
            }
            Event::Leave => {
                self.pointer = None;
            }
            Event::Down => {
                if let (Some(r), Some(pos)) = (self.sliding, self.pointer)
                    && r.contains(pos)
                {
                    self.active = None;
                    self.settle_page = true;
                    return true;
                }
                if self.pointer.is_some_and(|p| self.bars.press(p)) {
                    self.active = None;
                    return true;
                }
                self.active = self.hit();
                if let Some(point) = self.pointer {
                    self.push_drag(Drag::Press(point));
                }
                if let (Some(i), Some(start)) = (self.active, self.pointer)
                    && self.hits[i].1 == Kind::Text
                {
                    self.active = None;
                    self.focus(None, false);
                    self.text_drag = Some((
                        i,
                        TextDrag {
                            start,
                            end: start,
                            started: true,
                            released: false,
                        },
                    ));
                    return true;
                }
                self.focus(self.active, false);
                if let (Some(i), Some(point)) = (self.active, self.pointer)
                    && self.hits[i].1.is_editor()
                {
                    self.edits.push((i, Edit::Press(point)));
                } else {
                    self.drag_to_pointer();
                }
            }
            Event::Up => {
                if self.bars.dragging() {
                    if let Some([_, y]) = self.pointer {
                        self.bars.motion(y);
                    }
                    return self.bars.release();
                }
                self.drag_to_pointer();
                self.push_drag(self.pointer.map_or(Drag::Cancel, Drag::Release));
                if let Some((_, drag)) = &mut self.text_drag {
                    drag.released = true;
                }
                if let Some(i) = self.active.take()
                    && Some(i) == self.hit()
                {
                    let (rect, kind) = self.hits[i];
                    self.activation = Some(rect);
                    if kind == Kind::Button {
                        self.clicks.push(i);
                    }
                }
            }
            Event::Blur => {
                self.push_drag(Drag::Cancel);
                self.bars.cancel();
                self.finger = None;
                self.drag = None;
                self.text_drag = None;
                self.active = None;
                self.focus(None, false);
                self.pointer = None;
            }
            Event::Tab { reverse } => {
                let n = self.hits.len();
                let origin = self
                    .focus
                    .unwrap_or(if reverse { 0 } else { n.saturating_sub(1) });
                let mut next = (1..=n).map(|d| {
                    if reverse {
                        (origin + n - d) % n
                    } else {
                        (origin + d) % n
                    }
                });
                let Some(i) = next.find(|&i| self.hits[i].1 != Kind::Text) else {
                    return false;
                };
                self.focus(Some(i), true);
            }
            Event::Key(Key::Escape) => {
                if self.shortcuts.contains(&Key::Escape) && self.ime.is_none() {
                    self.pressed.push(Key::Escape);
                }
                self.focus(None, false);
            }
            Event::Key(key)
                if self.shortcuts.contains(&key)
                    && self.focus.is_none_or(|id| {
                        let kind = self.hits[id].1;
                        !kind.is_editor()
                            && (matches!(key, Key::Copy | Key::SelectAll)
                                || (!self.keyboard
                                    && (!matches!(kind, Kind::Slider | Kind::Drag)
                                        || key == Key::Space)))
                    }) =>
            {
                self.pressed.push(key)
            }
            Event::Key(_) | Event::Text(_) | Event::Preedit(_) => {
                let Some(i) = self.focus else {
                    return false;
                };
                match (self.hits[i].1, &event) {
                    (kind, _) if kind.is_editor() => {
                        if matches!(event, Event::Key(Key::Enter)) {
                            self.focus(None, false);
                        }
                        self.edits.push((i, Edit::Input(event)));
                    }
                    (Kind::Button, Event::Key(Key::Enter | Key::Space)) => {
                        self.activation = Some(self.hits[i].0);
                        self.clicks.push(i);
                    }
                    (Kind::Slider | Kind::Drag, Event::Key(k)) => self.keys.push((i, *k)),
                    _ => return false,
                }
            }
        }
        true
    }

    pub fn begin(&mut self) {
        self.bars.begin(self.pointer.unwrap_or([f32::NAN; 2]));
        if self.edits.is_empty()
            && let (Some(i), Some(point)) = (self.active, self.pointer)
            && self.editors.get(&i).is_some_and(|e| e.autoscroll)
        {
            self.edits.push((i, Edit::Extend(point)));
        }
        self.hits.clear();
        self.shortcuts.clear();
        self.delay = None;
        self.ime = None;
        self.redraw = false;
    }

    pub fn register(&mut self, rect: Rect, kind: Kind) -> Response {
        let id = self.hits.len();
        self.hits.push((rect, kind));
        let focused = self.focus == Some(id);
        let clicked = self.clicks.iter().position(|&target| target == id);
        if let Some(index) = clicked {
            self.clicks.swap_remove(index);
        }
        Response {
            id,
            hover: self
                .pointer
                .is_some_and(|p| rect.contains(p) && !self.sliding.is_some_and(|r| r.contains(p))),
            pressed: self.active == Some(id),
            clicked: clicked.is_some(),
            focused,
            ring: self.keyboard && focused,
            drag: self.drag.filter(|(i, _)| *i == id).map(|(_, x)| x),
        }
    }

    pub fn end(&mut self) -> bool {
        // A completed pick belongs to this frame's requesting widget only.
        #[cfg(feature = "screen-picker")]
        {
            self.pick.picked = None;
        }
        if self
            .focus
            .is_some_and(|i| i >= self.hits.len() || self.hits[i].1 == Kind::Text)
        {
            self.focus(None, false);
        }
        if let Some((i, drag)) = &mut self.text_drag {
            if drag.released || self.hits.get(*i).is_none_or(|(_, k)| *k != Kind::Text) {
                self.text_drag = None;
            } else {
                drag.started = false;
            }
        }
        self.active = self.active.filter(|i| *i < self.hits.len());
        self.editors
            .retain(|id, _| Some(*id) == self.focus && self.hits[*id].1.is_editor());
        self.clicks
            .retain(|&id| id < self.hits.len() && self.hits[id].1 == Kind::Button);
        self.activation = None;
        self.settle_page = false;
        self.canvas.end(&self.hits);
        self.drags.clear();
        self.keys.clear();
        self.files.clear();
        self.pressed.clear();
        self.scroll = 0.;
        self.edits.clear();
        self.drag = None;
        self.redraw
    }
}

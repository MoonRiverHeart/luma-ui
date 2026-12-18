use crate::{Rect, dock::Drag};
use std::{collections::HashMap, path::PathBuf, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Key {
    Enter,
    Space,
    Left,
    Right,
    Home,
    End,
    Backspace,
    Delete,
    SelectAll,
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    Button,
    Slider,
    Drag,
    Viewport,
    Edit,
}

#[derive(Default)]
pub(crate) struct Input {
    pub bars: crate::Scrollbars,
    hits: Vec<(Rect, Kind)>,
    pub pointer: Option<[f32; 2]>,
    pub drags: Vec<(usize, Drag)>,
    finger: Option<u64>,
    active: Option<usize>,
    focus: Option<usize>,
    keyboard: bool,
    clicks: Vec<usize>,
    drag: Option<(usize, f32)>,
    pub keys: Vec<(usize, Key)>,
    pub edits: Vec<(usize, Event)>,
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
    pub selected: bool,
    pub click: Option<f32>,
    pub preedit: String,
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
    fn hit(&self) -> Option<usize> {
        let pos = self.pointer?;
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
        self.hit().map(|i| self.hits[i].1)
    }

    fn focus(&mut self, id: Option<usize>, keyboard: bool) {
        if let Some(i) = id
            && self.hits[i].1 == Kind::Edit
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
        match event {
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
                    || old
                        .is_some_and(|id| matches!(self.hits[id].1, Kind::Drag | Kind::Viewport));
            }
            Event::Leave => {
                self.pointer = None;
            }
            Event::Down => {
                if self.pointer.is_some_and(|p| self.bars.press(p)) {
                    self.active = None;
                    return true;
                }
                self.active = self.hit();
                if let Some(point) = self.pointer {
                    self.push_drag(Drag::Press(point));
                }
                self.focus(self.active, false);
                if let Some(i) = self.active
                    && let Some(editor) = self.editors.get_mut(&i)
                {
                    editor.click = self.pointer.map(|p| p[0]);
                }
                self.drag_to_pointer();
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
                if let Some(i) = self.active.take()
                    && Some(i) == self.hit()
                    && self.hits[i].1 == Kind::Button
                {
                    self.clicks.push(i);
                }
            }
            Event::Blur => {
                self.push_drag(Drag::Cancel);
                self.bars.cancel();
                self.finger = None;
                self.drag = None;
                self.active = None;
                self.focus(None, false);
                self.pointer = None;
            }
            Event::Tab { reverse } => {
                let n = self.hits.len();
                if n == 0 {
                    return false;
                }
                let next = if reverse {
                    (self.focus.unwrap_or(0) + n - 1) % n
                } else {
                    self.focus.map_or(0, |i| (i + 1) % n)
                };
                self.focus(Some(next), true);
            }
            Event::Key(Key::Escape) => self.focus(None, false),
            Event::Key(key)
                if self.shortcuts.contains(&key)
                    && self.focus.is_none_or(|id| {
                        !self.keyboard
                            && self.hits[id].1 != Kind::Edit
                            && (!matches!(self.hits[id].1, Kind::Slider | Kind::Drag)
                                || key == Key::Space)
                    }) =>
            {
                self.pressed.push(key)
            }
            Event::Key(_) | Event::Text(_) | Event::Preedit(_) => {
                let Some(i) = self.focus else {
                    return false;
                };
                match (self.hits[i].1, &event) {
                    (Kind::Edit, Event::Key(Key::Enter)) => self.focus(None, false),
                    (Kind::Edit, _) => self.edits.push((i, event)),
                    (Kind::Button, Event::Key(Key::Enter | Key::Space)) => self.clicks.push(i),
                    (Kind::Slider | Kind::Drag, Event::Key(k)) => self.keys.push((i, *k)),
                    _ => return false,
                }
            }
        }
        true
    }

    pub fn begin(&mut self) {
        self.bars.begin(self.pointer.unwrap_or([f32::NAN; 2]));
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
            hover: self.pointer.is_some_and(|p| rect.contains(p)),
            pressed: self.active == Some(id),
            clicked: clicked.is_some(),
            focused,
            ring: self.keyboard && focused,
            drag: self.drag.filter(|(i, _)| *i == id).map(|(_, x)| x),
        }
    }

    pub fn end(&mut self) -> bool {
        if self.focus.is_some_and(|i| i >= self.hits.len()) {
            self.focus(None, false);
        }
        self.active = self.active.filter(|i| *i < self.hits.len());
        self.editors
            .retain(|id, _| Some(*id) == self.focus && self.hits[*id].1 == Kind::Edit);
        self.clicks
            .retain(|&id| id < self.hits.len() && self.hits[id].1 == Kind::Button);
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

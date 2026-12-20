use luma_ui::{Context, EditResponse, Event, Key, Pixmap, Rect, Text};

struct Field {
    ctx: Context,
    image: Pixmap,
    rect: Rect,
    value: String,
    multiline: bool,
}
impl Field {
    fn new(s: &str, w: f32, lines: usize) -> Self {
        let mut field = Self {
            ctx: Context::default(),
            image: Pixmap::new(720, 240).unwrap(),
            rect: Rect::new(10., 10., w, lines as f32 * 23.),
            value: s.into(),
            multiline: lines > 1,
        };
        field.frame();
        field
    }
    fn frame(&mut self) -> EditResponse {
        let mut edit = EditResponse::default();
        self.ctx.render(&mut self.image, 2., |ui| {
            edit = if self.multiline {
                ui.input_multiline(self.rect, &mut self.value, "")
            } else {
                ui.input_line(self.rect, &mut self.value, "")
            };
        });
        edit
    }
    fn x(&mut self, prefix: &str) -> f32 {
        let mut width = 0.;
        self.ctx.render(&mut self.image, 2., |ui| {
            width = ui.paint.measure(prefix, Text::new(15., 0));
            if self.multiline {
                ui.input_multiline(self.rect, &mut self.value, "");
            } else {
                ui.input_line(self.rect, &mut self.value, "");
            }
        });
        self.rect.x + 13. + width
    }
    fn drag(&mut self, a: [f32; 2], b: [f32; 2]) {
        for e in [
            Event::Move(a[0], a[1]),
            Event::Down,
            Event::Move(b[0], b[1]),
            Event::Up,
        ] {
            self.ctx.event(e);
        }
    }
}

#[test]
fn backward_drag_copies_only_the_selected_graphemes_before_same_frame_replacement() {
    let part = "中文e\u{301}👩‍💻";
    let mut f = Field::new(&format!("a{part}z"), 320., 1);
    let a = f.x("a");
    let b = f.x(&format!("a{part}"));
    f.drag([b, 21.], [a, 21.]);
    f.ctx.event(Event::Key(Key::Copy));
    f.ctx.event(Event::Text("好".into()));
    let e = f.frame();
    assert!(e.changed && e.copied && e.selection.is_none());
    assert_eq!(f.ctx.take_copied_text().as_deref(), Some(part));
    assert_eq!(f.value, "a好z");
    assert_eq!(f.ctx.take_copied_text(), None);
}

#[test]
fn selection_crosses_newline_and_keeps_its_anchor_when_direction_changes() {
    let mut f = Field::new("abc\nDEF\nghi", 250., 3);
    let a = f.x("a");
    let b = f.x("D");
    let c = f.x("gh");
    f.ctx.event(Event::Move(b, 44.));
    f.ctx.event(Event::Down);
    f.frame();
    f.ctx.event(Event::Move(c, 67.));
    assert_eq!(f.frame().selection, Some((5, 10)));
    f.ctx.event(Event::Move(a, 21.));
    f.ctx.event(Event::Up);
    f.ctx.event(Event::Key(Key::Copy));
    assert_eq!(f.frame().selection, Some((1, 5)));
    assert_eq!(f.ctx.take_copied_text().as_deref(), Some("bc\nD"));
    f.ctx.event(Event::Key(Key::Backspace));
    assert!(f.frame().changed);
    assert_eq!(f.value, "aEF\nghi");
}

#[test]
fn soft_wrap_selection_and_ime_replace_exactly_one_range() {
    let mut f = Field::new("WWWWWW", 220., 3);
    let x = f.x("W");
    f.rect.w = 26. + 2. * (x - 23.) + 2.;
    f.frame();
    f.drag([x, 21.], [x, 67.]);
    assert_eq!(f.frame().selection, Some((1, 5)));
    f.ctx.event(Event::Preedit("输入".into()));
    assert_eq!(f.frame().selection, Some((1, 5)));
    assert_eq!(f.value, "WWWWWW");
    f.ctx.event(Event::Text("输".into()));
    assert!(f.frame().changed);
    assert_eq!(f.value, "W输W");
}

#[test]
fn held_drag_scrolls_both_kinds_of_editor_and_release_stops_the_timer() {
    for (s, lines) in [("abc".repeat(40), 1), ("ab\n".repeat(8), 2)] {
        let mut f = Field::new(&s, 95., lines);
        f.ctx.event(Event::Move(23., 21.));
        f.ctx.event(Event::Down);
        f.ctx
            .event(Event::Move(115., if lines > 1 { 100. } else { 21. }));
        let first = f.frame().selection.unwrap();
        assert!(first.1 < s.len() && f.ctx.redraw_after().is_some());
        for _ in 0..140 {
            if f.ctx.redraw_after().is_none() {
                break;
            }
            f.frame();
        }
        f.ctx.event(Event::Up);
        assert_eq!(f.frame().selection, Some((0, s.len())));
        assert_eq!(f.ctx.redraw_after(), None);
        f.ctx.event(Event::Key(Key::Delete));
        assert!(f.frame().changed);
        assert!(f.value.is_empty());
    }
}

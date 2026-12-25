use super::*;
use crate::{Context, Event, Pixmap, TouchPhase};
use std::{
    collections::HashSet,
    hash::{DefaultHasher, Hash, Hasher},
};

// Exercise actual hit testing and paint code against a deterministic frame clock.
struct Scene {
    ctx: Context,
    buffer: Pixmap,
    start: Instant,
}
impl Scene {
    fn new() -> Self {
        Self {
            ctx: Context::default(),
            buffer: Pixmap::new(240, 124).unwrap(),
            start: Instant::now(),
        }
    }
    fn at<T>(&mut self, ms: u64, view: impl FnOnce(&mut Ui, Rect) -> T) -> T {
        let r = Rect::new(0., 0., 240., 124.);
        let layout = self
            .ctx
            .motion
            .begin(r, self.start + Duration::from_millis(ms));
        let mut out = None;
        self.ctx
            .paint_frame(&mut self.buffer, 1., layout, None, |ui| {
                out = Some(view(ui, r));
            });
        out.unwrap()
    }
    fn touch(&mut self, phase: TouchPhase, x: f32, y: f32) {
        self.ctx.event(Event::Touch { id: 1, phase, x, y });
    }
    fn click(&mut self, x: f32, y: f32) {
        self.ctx.event(Event::Move(x, y));
        self.ctx.event(Event::Down);
        self.ctx.event(Event::Up);
    }
    fn hash(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.buffer.data().hash(&mut h);
        h.finish()
    }
}

#[test]
fn spring_is_time_based_and_continuous_at_reversal() {
    fn run(step: u64) -> f32 {
        let mut scene = Scene::new();
        let mut spring = Spring::default();
        scene.at(0, |ui, _| spring.place(ui, 0.));
        for ms in (0..=100).step_by(step as usize) {
            scene.at(ms, |ui, _| spring.follow(ui, 1., 21., 0.63));
        }
        let x = spring.x();
        assert!(x > 0.5 && x < 1.);
        assert_eq!(scene.at(100, |ui, _| spring.follow(ui, 0., 21., 0.63)), x);
        assert!(scene.at(105, |ui, _| spring.follow(ui, 0., 21., 0.63)) > x);
        assert_eq!(scene.at(2100, |ui, _| spring.follow(ui, 0., 21., 0.63)), 0.);
        assert!(scene.ctx.redraw_after().is_none());
        x
    }
    assert!((run(5) - run(50)).abs() < 0.00001);
}

#[test]
fn switch_animates_then_sleeps_and_respects_reduced_motion() {
    let mut s = Scene::new();
    let mut ink = InkSwitch::default();
    s.at(0, |ui, r| ink.show(ui, r));
    let off = s.hash();
    s.click(120., 62.);
    assert!(s.at(10, |ui, r| ink.show(ui, r)));
    assert!(ink.on && s.ctx.redraw_after().is_some());
    s.at(80, |ui, r| ink.show(ui, r));
    let middle = s.hash();
    s.at(2010, |ui, r| ink.show(ui, r));
    assert_ne!(middle, off);
    assert_ne!(middle, s.hash());
    assert!(s.ctx.redraw_after().is_none());
    s.ctx.set_motion_mode(MotionMode::Reduced);
    s.ctx.event(Event::Key(Key::Enter));
    assert!(s.at(2100, |ui, r| ink.show(ui, r)));
    assert!(!ink.on && s.ctx.redraw_after().is_none());
}

#[test]
fn hold_requires_uninterrupted_contact_and_commits_once() {
    use TouchPhase::*;
    let mut s = Scene::new();
    let mut hold = HoldConfirm::default();
    let mut draw = |ui: &mut Ui, r| hold.show(ui, r);
    s.at(0, &mut draw);
    s.touch(Start, 120., 62.);
    assert!(!s.at(10, &mut draw));
    s.touch(Cancel, 120., 62.);
    assert!(!s.at(1080, &mut draw));
    s.touch(Start, 121., 60.);
    assert!(!s.at(1100, &mut draw));
    assert!(!s.at(2199, &mut draw));
    assert!(s.at(2200, &mut draw));
    assert!(!s.at(2400, &mut draw));
    s.touch(End, 121., 60.);
    assert!(!s.at(2510, &mut draw));
}

#[test]
fn swipe_rejects_track_taps_and_cancelled_drags() {
    use TouchPhase::*;
    let mut s = Scene::new();
    let mut swipe = SwipeConfirm::default();
    let mut draw = |ui: &mut Ui, r| swipe.show(ui, r);
    s.at(0, &mut draw);
    s.click(202., 60.);
    assert!(!s.at(10, &mut draw));
    s.touch(Start, 43., 62.);
    s.touch(Move, 200., 62.);
    s.touch(Cancel, 200., 62.);
    assert!(!s.at(20, &mut draw));
    s.touch(Start, 42., 62.);
    s.touch(Move, 185., 62.);
    assert!(!s.at(30, &mut draw));
    s.touch(End, 198., 62.);
    assert!(s.at(40, &mut draw));
    assert!(!s.at(41, &mut draw));
}

#[test]
fn bounded_controls_and_keyboard_snap() {
    let mut s = Scene::new();
    let mut counter = OdometerStepper::default();
    counter.value = 98;
    s.at(0, |ui, r| counter.show(ui, r));
    s.ctx.event(Event::Move(201., 62.));
    s.ctx.event(Event::Down);
    assert!(s.at(1, |ui, r| counter.show(ui, r)));
    assert!(!s.at(450, |ui, r| counter.show(ui, r)));
    s.ctx.event(Event::Up);
    s.at(451, |ui, r| counter.show(ui, r));
    assert_eq!(counter.value, 99);
    let mut snap = SnapGrid::default();
    s.at(500, |ui, r| snap.show(ui, r));
    s.click(201., 62.);
    assert!(s.at(501, |ui, r| snap.show(ui, r)));
    assert_eq!(snap.cell, [4, 1]);
    s.ctx.event(Event::Key(Key::Left));
    assert!(s.at(502, |ui, r| snap.show(ui, r)));
    assert_eq!(snap.cell, [3, 1]);
}

#[test]
fn verification_filters_paste_shakes_resets_and_retries() {
    let mut s = Scene::new();
    let mut code = CodeShake::default();
    let check = |v: &str| v == "2468";
    code.entry.send(Event::Text("错12-35".into()));
    assert!(!s.at(0, |ui, r| code.show(ui, r, check)));
    assert_eq!(code.entry.text, "1235");
    assert!(!s.at(550, |ui, r| code.show(ui, r, check)));
    assert!(code.entry.text.is_empty());
    for n in ["2", "4", "6", "8"] {
        code.entry.send(Event::Text(n.to_owned()));
    }
    assert!(s.at(600, |ui, r| code.show(ui, r, check)));
    assert!(code.verified);
    assert!(!s.at(601, |ui, r| {
        code.show(ui, r, |_| panic!("already verified"))
    }));
}

#[test]
fn tags_accept_composition_and_remove_a_whole_grapheme() {
    let mut s = Scene::new();
    let mut chips = ChipInput::default();
    s.at(0, |ui, r| chips.show(ui, r));
    s.click(40., 84.);
    s.ctx.event(Event::Preedit("pin".into()));
    assert!(!s.at(1, |ui, r| chips.show(ui, r)));
    assert_eq!(chips.entry.text, "");
    s.ctx.event(Event::Text("拼音👨‍💻".into()));
    s.ctx.event(Event::Key(Key::Backspace));
    s.ctx.event(Event::Key(Key::Enter));
    assert!(s.at(2, |ui, r| chips.show(ui, r)));
    assert_eq!(chips.tags, ["拼音"]);
    chips.entry.send(Event::Text("拼音".into()));
    chips.entry.send(Event::Key(Key::Enter));
    assert!(!s.at(3, |ui, r| chips.show(ui, r)));
    assert_eq!(chips.tags, ["拼音"]);
    chips.entry.send(Event::Key(Key::SelectAll));
    chips.entry.send(Event::Key(Key::Delete));
    chips.entry.send(Event::Key(Key::Backspace));
    assert!(s.at(4, |ui, r| chips.show(ui, r)));
    assert!(chips.tags.is_empty());
}

#[test]
fn only_explicit_non_private_copy_reaches_host() {
    let mut s = Scene::new();
    let mut field = StrengthMeter::default();
    s.at(0, |ui, r| field.show(ui, r));
    s.click(70., 52.);
    for event in [
        Event::Text("aB!测试012345".into()),
        Event::Key(Key::SelectAll),
        Event::Key(Key::Copy),
    ] {
        s.ctx.event(event);
    }
    assert!(s.at(1, |ui, r| field.show(ui, r)));
    assert_eq!(field.score(), 4);
    assert!(s.ctx.take_copied_text().is_none());
    let mut copy = CopyButton::default();
    s.at(2, |ui, r| copy.show(ui, r, "旧值"));
    s.click(120., 62.);
    assert!(s.at(3, |ui, r| copy.show(ui, r, "新值🙂")));
    assert_eq!(s.ctx.take_copied_text().as_deref(), Some("新值🙂"));
    assert!(s.ctx.take_copied_text().is_none());
}

#[test]
fn loader_clock_stays_still_while_paused_or_reduced() {
    let mut s = Scene::new();
    let mut clock = LoaderClock::default();
    let sec = Duration::from_secs(1);
    let mut phase = |s: &mut Scene, ms, d| s.at(ms, |ui, _| clock.phase(ui, d));
    assert_eq!(phase(&mut s, 0, sec), 0.);
    assert_eq!(phase(&mut s, 250, sec), 0.25);
    assert_eq!(phase(&mut s, 750, Duration::ZERO), 0.25);
    assert!(s.ctx.redraw_after().is_none());
    assert_eq!(phase(&mut s, 950, sec), 0.25);
    assert_eq!(phase(&mut s, 1200, sec), 0.5);
    s.ctx.set_motion_mode(MotionMode::Reduced);
    assert_eq!(phase(&mut s, 1400, sec), 0.5);
    assert!(s.ctx.redraw_after().is_none());
}

#[test]
fn every_loader_is_distinct_visible_and_changes_with_time() {
    let mut s = Scene::new();
    s.at(0, |_, _| {});
    let empty = s.hash();
    let mut posters = HashSet::new();
    for loader in Loader::ALL {
        s.at(0, |ui, r| loader.draw(ui, r, 0., ui.theme.accent));
        let start = s.hash();
        assert_ne!(start, empty, "{loader:?}");
        assert!(posters.insert(start), "{loader:?}");
        s.at(1, |ui, r| loader.draw(ui, r, 0.311, ui.theme.accent));
        assert_ne!(start, s.hash(), "{loader:?}");
        s.at(2, |ui, r| loader.draw(ui, r, 1., ui.theme.accent));
        assert_eq!(start, s.hash(), "{loader:?}");
    }
}

use luma_ui::{Context, Event, MobileSurface, Rect, TouchPhase::*, Ui};
use std::time::Duration;

fn surface() -> MobileSurface {
    let font = include_bytes!("../mobile/assets/LumaSubset.ttf");
    MobileSurface::new(Context::with_font(font.to_vec()).unwrap())
}

fn tap_target(ui: &mut Ui) -> bool {
    ui.clickable(Rect::new(30., 30., 10., 10.), |_, _, _| {})
}

#[test]
fn physical_touch_expands_small_controls_and_ignores_the_second_finger() {
    let mut s = surface();
    let draw = |s: &mut MobileSurface| {
        let mut clicked = false;
        let frame = s
            .render(320, 200, 2., |ui| {
                assert_eq!(ui.bounds(), Rect::new(0., 0., 160., 100.));
                clicked = tap_target(ui);
            })
            .unwrap();
        assert_eq!(frame.len(), 320 * 200 * 4);
        clicked
    };
    assert!(!draw(&mut s));
    assert!(s.touch(8, Start, 104., 70.));
    assert!(!s.touch(9, Start, 70., 70.));
    assert!(!s.touch(9, End, 70., 70.));
    assert!(s.touch(8, End, 104., 70.));
    assert!(draw(&mut s));
    assert_eq!(s.redraw_after(), Some(Duration::ZERO));
    assert!(!draw(&mut s));
    assert_eq!(s.redraw_after(), None);
    s.event(Event::Move(52., 35.));
    s.event(Event::Down);
    s.event(Event::Up);
    assert!(!draw(&mut s));
}

#[test]
fn cancel_suspend_and_rotation_discard_stale_input() {
    let mut s = surface();
    let frame = |ui: &mut Ui| assert!(!tap_target(ui));
    assert!(!s.touch(0, Start, 35., 35.));
    s.render(100, 200, 1., frame).unwrap();
    s.touch(0, Start, 35., 35.);
    s.touch(0, Cancel, 35., 35.);
    assert!(!s.touch(0, End, 35., 35.));
    s.render(100, 200, 1., frame).unwrap();
    s.touch(0, Start, 35., 35.);
    s.touch(0, End, 35., 35.);
    s.render(200, 100, 1., frame).unwrap();
    s.touch(0, Start, 35., 35.);
    s.suspend();
    s.render(200, 100, 1., frame).unwrap();
    assert!(!s.touch(0, End, 35., 35.));
}

#[test]
fn slider_keeps_primary_capture_outside_view() {
    let mut s = surface();
    let mut value = 0.5;
    let mut draw = |s: &mut MobileSurface| {
        s.render(400, 200, 2., |ui| {
            ui.slider(&mut value, 0.0..=1.);
        })
        .unwrap();
        value
    };
    draw(&mut s);
    s.touch(1, Start, 120., 60.);
    s.touch(1, Move, 500., 340.);
    assert_eq!(draw(&mut s), 1.);
    s.touch(1, End, -10., -35.);
    assert_eq!(draw(&mut s), 0.);
}

#[test]
fn invalid_frames_stop_timers_and_never_draw() {
    assert!(Context::with_font(vec![]).is_none());
    let mut s = surface();
    let delay = Duration::from_millis(50);
    s.render(100, 200, 2., |ui| ui.request_redraw_after(delay))
        .unwrap();
    assert_eq!(s.redraw_after(), Some(delay));
    for (w, h, scale) in [
        (0, 1, 1.),
        (1, 1, 0.),
        (10, 10, f32::NAN),
        (8192, 8192, 2.),
        (u32::MAX, 1, 1.),
    ] {
        assert!(s.render(w, h, scale, |_| panic!()).is_none());
        assert_eq!(s.redraw_after(), None);
    }
}

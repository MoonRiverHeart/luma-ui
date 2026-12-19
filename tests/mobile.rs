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
fn safe_insets_move_controls_but_preserve_the_frame_and_touch_origin() {
    let mut s = surface();
    s.set_safe_insets(24, 80, 16, 40);
    let draw = |s: &mut MobileSurface| {
        let mut clicked = false;
        let frame = s
            .render(720, 1440, 2., |ui| {
                let safe = Rect::new(12., 40., 340., 660.);
                assert_eq!(ui.bounds(), Rect::new(0., 0., 360., 720.));
                assert_eq!(ui.content_bounds(), safe);
                assert_eq!(ui.available(), safe.inset(20.));
                ui.clear(0x123456);
                let rect = ui.take(44.);
                clicked = ui.clickable(rect, |_, _, _| {});
            })
            .unwrap();
        assert_eq!(frame.len(), 720 * 1440 * 4);
        assert_eq!(&frame[..4], &[0x12, 0x34, 0x56, 255]);
        assert_eq!(&frame[frame.len() - 4..], &frame[..4]);
        clicked
    };
    assert!(!draw(&mut s));
    assert!(s.touch(1, Start, 100., 164.));
    // An unchanged native inset report during a gesture must preserve capture.
    s.set_safe_insets(24, 80, 16, 40);
    assert!(s.touch(1, End, 100., 164.));
    assert!(draw(&mut s));
    assert!(s.touch(2, Start, 100., 164.));
    s.set_safe_insets(0, 0, 0, 0);
    assert_eq!(s.redraw_after(), Some(Duration::ZERO));
    assert!(!s.touch(2, End, 100., 164.));
    s.render(720, 1440, 2., |ui| {
        assert_eq!(ui.content_bounds(), ui.bounds())
    })
    .unwrap();
}

#[test]
fn stale_insets_after_rotation_cannot_underflow() {
    let mut s = surface();
    s.set_safe_insets(u32::MAX, 120, 40, u32::MAX);
    s.render(140, 80, 2., |ui| {
        assert_eq!(ui.content_bounds(), Rect::new(70., 40., 0., 0.));
    })
    .unwrap();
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

#[test]
fn retained_mobile_surface_repaints_after_suspend_and_rotation() {
    let mut s = surface();
    s.set_incremental(true);
    let view = |ui: &mut Ui| {
        ui.clear(0x123456);
        ui.paint
            .rounded(Rect::new(8., 10., 70., 36.), 5., ui.theme.accent);
    };
    let expected = s.render(512, 640, 2., view).unwrap().to_vec();
    assert_eq!(s.render(512, 640, 2., view).unwrap(), expected);
    s.suspend();
    assert_eq!(s.render(512, 640, 2., view).unwrap(), expected);
    let rotated = s.render(640, 512, 2., view).unwrap().to_vec();
    s.set_incremental(false);
    assert_eq!(s.render(640, 512, 2., view).unwrap(), rotated);
}

#[test]
fn native_animation_wakes_on_display_callback_and_preserves_explicit_cadence() {
    let mut s = surface();
    s.render(100, 100, 1., |ui| {
        ui.request_redraw_after(Duration::from_millis(80));
        ui.request_animation_frame();
    })
    .unwrap();
    assert_eq!(s.redraw_after(), Some(Duration::ZERO));
    s.render(100, 100, 1., |_| {}).unwrap();
    assert_eq!(s.redraw_after(), None);

    let mut ctx = Context::default();
    let step = Duration::from_millis(8);
    ctx.set_frame_interval(Some(step));
    let mut s = MobileSurface::new(ctx);
    s.suspend();
    s.render(100, 100, 1., |ui| ui.request_animation_frame())
        .unwrap();
    assert_eq!(s.redraw_after(), Some(step));
}

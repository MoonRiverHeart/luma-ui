use luma_ui::{Context, Event, Key, Pixmap, Rect, Text, Theme, Ui};

fn surface() -> (Context, Pixmap) {
    (Context::default(), Pixmap::new(320, 180).unwrap())
}

fn click(ctx: &mut Context, x: f32, y: f32) {
    ctx.event(Event::Move(x, y));
    ctx.event(Event::Down);
    ctx.event(Event::Up);
}

#[test]
fn fast_click_is_delivered_once_and_release_outside_cancels() {
    let (mut ctx, mut pic) = surface();
    let mut n = 0;
    let mut view = |ui: &mut Ui| {
        if ui.button("click") {
            n += 1;
        }
    };
    assert!(!ctx.render(&mut pic, 1., &mut view));
    assert!(ctx.event(Event::Move(30., 30.)));
    assert!(!ctx.event(Event::Move(40., 40.)));
    click(&mut ctx, 40., 40.);
    assert!(ctx.render(&mut pic, 1., &mut view));
    assert!(!ctx.render(&mut pic, 1., &mut view));
    ctx.event(Event::Down);
    ctx.event(Event::Move(0., 0.));
    ctx.event(Event::Up);
    assert!(!ctx.render(&mut pic, 1., &mut view));
    click(&mut ctx, 40., 40.);
    click(&mut ctx, 40., 40.);
    assert!(ctx.render(&mut pic, 1., &mut view));
    assert!(ctx.render(&mut pic, 1., &mut view));
    assert!(!ctx.render(&mut pic, 1., &mut view));
    assert_eq!(n, 3);
}

#[test]
fn layout_restores_the_parent_and_respects_dpi() {
    let (mut ctx, mut pic) = surface();
    ctx.render(&mut pic, 2., |ui| {
        assert_eq!(ui.bounds(), Rect::new(0., 0., 160., 90.));
        ui.gap = 4.;
        ui.row(20., |ui| {
            assert_eq!(ui.take(42.), Rect::new(20., 20., 42., 20.));
            assert_eq!(ui.take(42.), Rect::new(66., 20., 42., 20.));
            ui.gap = 75.;
        });
        assert_eq!(ui.gap, 4.);
        assert_eq!(ui.take(99.), Rect::new(20., 44., 120., 26.));
        assert_eq!(ui.take(12.).h, 0.);
    });
}

#[test]
fn slider_keeps_capture_and_clamps_keyboard_input() {
    let (mut ctx, mut pic) = surface();
    let mut value = 0.;
    let mut draw = |ctx: &mut Context| {
        ctx.render(&mut pic, 1., |ui| {
            ui.slider(&mut value, -10.0..=10.);
        });
        value
    };
    assert_eq!(draw(&mut ctx), 0.);
    ctx.event(Event::Move(40., 32.));
    ctx.event(Event::Down);
    ctx.event(Event::Move(500., 90.));
    assert_eq!(draw(&mut ctx), 10.);
    ctx.event(Event::Move(-10., 90.));
    ctx.event(Event::Up);
    assert_eq!(draw(&mut ctx), -10.);
    ctx.event(Event::Key(Key::Left));
    assert_eq!(draw(&mut ctx), -10.);
    ctx.event(Event::Key(Key::Right));
    assert!((draw(&mut ctx) + 9.8).abs() < 1e-5);
    ctx.event(Event::Blur);
    assert!(!ctx.event(Event::Key(Key::Right)));
}

#[test]
fn ime_composition_is_temporary_and_edits_are_utf8_safe() {
    let (mut ctx, mut pic) = surface();
    let mut text = String::from("山🌙");
    let mut draw = |ctx: &mut Context| {
        ctx.render(&mut pic, 1., |ui| {
            ui.input(&mut text, "title");
        });
        text.clone()
    };
    draw(&mut ctx);
    ctx.event(Event::Tab { reverse: false });
    ctx.event(Event::Preedit("gu".into()));
    assert_eq!(draw(&mut ctx), "山🌙");
    ctx.event(Event::Text("谷".into()));
    ctx.event(Event::Key(Key::Left));
    ctx.event(Event::Key(Key::Backspace));
    assert_eq!(draw(&mut ctx), "山谷");
    ctx.event(Event::Key(Key::Home));
    ctx.event(Event::Key(Key::Delete));
    assert_eq!(draw(&mut ctx), "谷");
    ctx.event(Event::Key(Key::SelectAll));
    ctx.event(Event::Text("A\n中\r文".into()));
    assert_eq!(draw(&mut ctx), "A中文");
    ctx.event(Event::Key(Key::Left));
    assert_eq!(draw(&mut ctx), "A中文");
    ctx.event(Event::Text("B".into()));
    ctx.event(Event::Key(Key::Enter));
    assert_eq!(draw(&mut ctx), "A中B文");
    assert!(!ctx.event(Event::Text("x".into())));
}

#[test]
fn keyboard_focus_wraps_in_both_directions() {
    let (mut ctx, mut pic) = surface();
    let (mut on, mut checked, mut selected) = (false, false, 0);
    let mut draw = |ctx: &mut Context| {
        ctx.render(&mut pic, 1., |ui| {
            ui.switch("power", &mut on);
            ui.checkbox("check", &mut checked);
            ui.segmented(&["one", "two"], &mut selected);
        });
        (on, checked, selected)
    };
    draw(&mut ctx);
    for (reverse, expected) in [
        (true, (false, false, 1)),
        (false, (true, false, 1)),
        (false, (true, true, 1)),
    ] {
        ctx.event(Event::Tab { reverse });
        ctx.event(Event::Key(Key::Space));
        assert_eq!(draw(&mut ctx), expected);
    }
}

#[test]
fn images_clip_and_blend_over_the_opaque_surface() {
    let (mut ctx, mut pic) = surface();
    let mut image = Pixmap::new(8, 8).unwrap();
    image.fill(tiny_skia::Color::from_rgba8(255, 0, 0, 128));
    ctx.render(&mut pic, 1., |ui| {
        ui.clear(0x0000ff);
        ui.paint.image(-6., -6., &image);
        ui.paint.image(319., 179., &image);
        ui.paint.image(900., 900., &image);
        ui.paint.text(
            Rect::new(-90., -30., 30., 21.),
            "clip",
            Text::new(15., Theme::LIGHT.text),
        );
    });
    assert_eq!(&pic.data()[0..4], &[128, 0, 127, 255]);
    assert_eq!(&pic.data()[8..12], &[0, 0, 255, 255]);
    assert_eq!(&pic.data()[pic.data().len() - 4..], &[128, 0, 127, 255]);
}

#[test]
fn timers_shortcuts_and_drag_events_expire_after_one_frame() {
    use std::{path::PathBuf, time::Duration};
    let (mut ctx, mut pic) = surface();
    ctx.render(&mut pic, 1., |ui| {
        ui.request_redraw_after(Duration::from_millis(80));
        ui.request_redraw_after(Duration::from_secs(1));
        assert!(!ui.shortcut(Key::Space));
    });
    assert_eq!(ctx.redraw_after(), Some(Duration::from_millis(80)));
    assert!(ctx.event(Event::Key(Key::Space)));
    ctx.event(Event::Drop("sample.wav".into()));
    ctx.event(Event::Scroll(0.25));
    ctx.event(Event::Scroll(0.75));
    ctx.render(&mut pic, 1., |ui| {
        assert_eq!(ui.dropped_files(), &[PathBuf::from("sample.wav")]);
        assert_eq!(ui.scroll_delta(), 1.);
        assert!(ui.shortcut(Key::Space));
    });
    assert_eq!(ctx.redraw_after(), None);
    ctx.render(&mut pic, 1., |ui| {
        assert!(ui.dropped_files().is_empty());
        assert_eq!(ui.scroll_delta(), 0.);
        assert!(!ui.shortcut(Key::Space));
    });
}

#[test]
fn app_shortcuts_do_not_steal_spaces_from_text_fields() {
    let (mut ctx, mut pic) = surface();
    let mut title = String::new();
    let mut view = |ui: &mut Ui| {
        assert!(!ui.shortcut(Key::Space));
        ui.input(&mut title, "");
    };
    ctx.render(&mut pic, 1., &mut view);
    click(&mut ctx, 30., 30.);
    ctx.event(Event::Key(Key::Space));
    ctx.render(&mut pic, 1., &mut view);
    assert_eq!(title, " ");
}

#[test]
fn scaled_layers_clip_and_interpolate_premultiplied_pixels() {
    let mut ctx = Context::default();
    let mut frame = Pixmap::new(3, 2).unwrap();
    let mut source = Pixmap::new(2, 1).unwrap();
    source
        .data_mut()
        .copy_from_slice(&[255, 0, 0, 255, 0, 0, 255, 255]);
    ctx.render(&mut frame, 1., |ui| {
        ui.paint.image_fit(Rect::new(0., 0., 3., 2.), &source);
    });
    for row in frame.data().as_chunks::<12>().0 {
        assert_eq!(row, &[255, 0, 0, 255, 128, 0, 128, 255, 0, 0, 255, 255]);
    }
    source.data_mut()[4..].fill(0);
    ctx.render(&mut frame, 1., |ui| {
        ui.clear(0x00ff00);
        ui.paint.image_fit(Rect::new(-1., -1., 3., 3.), &source);
    });
    assert_eq!(&frame.data()[..8], &[128, 127, 0, 255, 0, 255, 0, 255]);
}

#[test]
fn resize_defers_expensive_work_and_schedules_a_final_frame() {
    let (mut ctx, mut frame) = surface();
    ctx.render(&mut frame, 1., |ui| assert!(!ui.paint.is_resizing()));
    let mut larger = Pixmap::new(326, 182).unwrap();
    ctx.render(&mut larger, 1., |ui| {
        assert!(ui.paint.is_resizing());
        assert_eq!(ui.content_bounds(), ui.bounds());
    });
    assert!(ctx.redraw_after().is_some());
}

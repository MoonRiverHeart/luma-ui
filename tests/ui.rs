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

#[test]
fn input_line_submits_the_focused_value_once_including_pending_edits() {
    let (mut ctx, mut pic) = surface();
    let mut fields = [String::new(), String::new()];
    let mut submitted = Vec::new();
    let mut frame = |ctx: &mut Context| {
        ctx.render(&mut pic, 1., |ui| {
            for (i, value) in fields.iter_mut().enumerate() {
                let area = ui.take(40.);
                let edit = ui.input_line(area, value, "");
                if edit.submitted {
                    submitted.push((i, value.clone()));
                }
            }
        });
    };
    frame(&mut ctx);
    click(&mut ctx, 44., 84.);
    ctx.event(Event::Text("你好".into()));
    ctx.event(Event::Key(Key::Enter));
    frame(&mut ctx);
    frame(&mut ctx);
    assert_eq!(submitted, [(1, "你好".to_string())]);
}

#[test]
fn multiline_edits_track_the_visible_rows_and_submit_once() {
    let (mut ctx, mut pic) = surface();
    let mut value = String::new();
    let mut frame = |ctx: &mut Context| {
        let mut response = luma_ui::EditResponse::default();
        ctx.render(&mut pic, 1., |ui| {
            response = ui.input_multiline(Rect::new(0., 0., 185., 46.), &mut value, "message");
            assert!(!ui.shortcut(Key::Copy));
        });
        (response, value.clone())
    };
    frame(&mut ctx);
    click(&mut ctx, 15., 8.);
    ctx.event(Event::Preedit("ni".into()));
    assert_eq!(frame(&mut ctx).1, "");
    ctx.event(Event::Text("甲\r\n乙".into()));
    ctx.event(Event::Text("\n".into()));
    ctx.event(Event::Text("丙".into()));
    let (response, text) = frame(&mut ctx);
    assert!(response.changed && response.focused && !response.submitted);
    assert_eq!(text, "甲\n乙\n丙");
    // With two visible lines, the top left now hits the second logical line.
    click(&mut ctx, 5., 10.);
    ctx.event(Event::Text("a".into()));
    assert_eq!(frame(&mut ctx).1, "甲\na乙\n丙");
    ctx.event(Event::Key(Key::SelectAll));
    ctx.event(Event::Key(Key::Copy));
    assert!(frame(&mut ctx).0.copied);
    ctx.event(Event::Text("first\nsecond".into()));
    ctx.event(Event::Key(Key::Enter));
    let (response, text) = frame(&mut ctx);
    assert!(response.changed && response.submitted && !response.focused);
    assert_eq!(text, "first\nsecond");
    assert!(!frame(&mut ctx).0.submitted);
}

#[test]
fn multiline_clicks_and_arrows_use_proportional_soft_wraps() {
    let (mut ctx, mut pic) = surface();
    let mut value = "WWWW".to_owned();
    let mut frame = |ctx: &mut Context| {
        ctx.render(&mut pic, 1., |ui| {
            let w = ui.paint.measure("WW", Text::new(15., 0)) + 28.;
            ui.input_multiline(Rect::new(0., 0., w, 46.), &mut value, "");
        });
        value.clone()
    };
    frame(&mut ctx);
    click(&mut ctx, 5., 34.);
    ctx.event(Event::Key(Key::Up));
    ctx.event(Event::Key(Key::Down));
    ctx.event(Event::Text("!".into()));
    assert_eq!(frame(&mut ctx), "WW!WW");
    ctx.event(Event::Key(Key::Home));
    frame(&mut ctx);
    click(&mut ctx, 5., 12.);
    ctx.event(Event::Text("X".into()));
    assert_eq!(frame(&mut ctx), "XWW!WW");
}

#[test]
fn text_drag_captures_outside_and_preserves_fast_release() {
    let (mut ctx, mut pic) = surface();
    let mut frame = |ctx: &mut Context| {
        let mut drag = None;
        ctx.render(&mut pic, 1., |ui| {
            drag = ui.text_drag(Rect::new(10., 10., 220., 100.));
        });
        drag
    };
    assert!(frame(&mut ctx).is_none());
    assert!(ctx.event(Event::Move(20., 20.)));
    assert!(!ctx.event(Event::Move(30., 25.)));
    ctx.event(Event::Down);
    let d = frame(&mut ctx).unwrap();
    assert!(d.started && !d.released);
    assert_eq!(d.start, d.end);
    assert!(!frame(&mut ctx).unwrap().started);
    assert!(ctx.event(Event::Move(45., 25.)));
    assert!(ctx.event(Event::Move(-30., 150.)));
    ctx.event(Event::Leave);
    ctx.event(Event::Up);
    let d = frame(&mut ctx).unwrap();
    assert!(!d.started && d.released);
    assert_eq!((d.start, d.end), ([30., 25.], [-30., 150.]));
    assert!(frame(&mut ctx).is_none());

    ctx.event(Event::Move(80., 80.));
    ctx.event(Event::Down);
    ctx.event(Event::Move(40., 20.));
    ctx.event(Event::Up);
    ctx.event(Event::Move(20., 20.));
    let d = frame(&mut ctx).unwrap();
    assert!(d.started && d.released);
    assert_eq!((d.start, d.end), ([80., 80.], [40., 20.]));
    ctx.event(Event::Down);
    ctx.event(Event::Blur);
    assert!(frame(&mut ctx).is_none());
}

#[test]
fn text_drag_respects_touch_cancel_overlaid_buttons_and_scrollbars() {
    use luma_ui::TouchPhase;
    let (mut ctx, mut pic) = surface();
    let mut frame = |ctx: &mut Context| {
        let mut result = (None, false, 0);
        ctx.render(&mut pic, 1., |ui| {
            let area = ui.bounds();
            result.0 = ui.text_drag(area);
            result.1 = ui.clickable(Rect::new(10., 10., 50., 30.), |_, _, _| {});
            result.2 = ui.scroll_position(area, 0, 100, 10);
        });
        result
    };
    frame(&mut ctx);
    click(&mut ctx, 20., 15.);
    assert_eq!(frame(&mut ctx), (None, true, 0));
    click(&mut ctx, 317., 179.);
    assert_eq!(frame(&mut ctx), (None, false, 90));
    let touch = |phase, x| Event::Touch {
        id: 2,
        phase,
        x,
        y: 80.,
    };
    ctx.event(touch(TouchPhase::Start, 22.));
    ctx.event(touch(TouchPhase::Move, 30.));
    ctx.event(touch(TouchPhase::Cancel, 36.));
    assert_eq!(frame(&mut ctx), (None, false, 0));
    ctx.event(touch(TouchPhase::Start, 22.));
    ctx.event(touch(TouchPhase::End, 90.));
    let d = frame(&mut ctx).0.unwrap();
    assert_eq!((d.start, d.end), ([22., 80.], [90., 80.]));
    assert!(d.started && d.released);
}

#[test]
fn selection_skips_tab_and_focused_editor_owns_copy() {
    let (mut ctx, mut pic) = surface();
    let mut value = String::from("选中");
    let mut frame = |ctx: &mut Context| {
        let mut flags = (false, false, false, false);
        ctx.render(&mut pic, 1., |ui| {
            ui.text_drag(ui.bounds());
            let edit = ui.input_line(Rect::new(10., 10., 130., 40.), &mut value, "");
            flags = (
                edit.focused,
                edit.copied,
                ui.shortcut(Key::SelectAll),
                ui.shortcut(Key::Copy),
            );
        });
        flags
    };
    frame(&mut ctx);
    ctx.event(Event::Tab { reverse: false });
    ctx.event(Event::Key(Key::Copy));
    assert_eq!(frame(&mut ctx), (true, false, false, false));
    ctx.event(Event::Key(Key::SelectAll));
    ctx.event(Event::Key(Key::Copy));
    assert_eq!(frame(&mut ctx), (true, true, false, false));
    assert_eq!(frame(&mut ctx), (true, false, false, false));
    ctx.event(Event::Text("替换".into()));
    click(&mut ctx, 200., 100.);
    ctx.event(Event::Key(Key::SelectAll));
    ctx.event(Event::Key(Key::Copy));
    assert_eq!(frame(&mut ctx), (false, false, true, true));
    assert_eq!(value, "替换");
}

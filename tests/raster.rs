use luma_ui::{
    Context, Event, Pixmap, Rect, Text,
    viewport::{CachedImage, ScaleMode},
};

#[test]
fn clears_clip_and_replace_all_earlier_work_even_without_following_draws() {
    let mut ctx = Context::default();
    let mut image = Pixmap::new(16, 12).unwrap();
    ctx.render(&mut image, 2., |ui| {
        ui.clear(0x0f1d29);
        ui.paint.rounded(Rect::new(-1., -1., 4., 2.), 0., 0x334455);
        ui.paint.rounded(Rect::new(7., 5., 8., 6.), 0., 0x778899);
        ui.paint
            .text(Rect::new(-3., 1., 0.01, 0.1), "a", Text::new(14., 0xffffff));
    });
    for (i, p) in image.data().as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (i % 16, i / 16);
        let expected = if x < 6 && y < 2 {
            [51, 68, 85, 255]
        } else if x >= 14 && y >= 10 {
            [119, 136, 153, 255]
        } else {
            [15, 29, 41, 255]
        };
        assert_eq!(*p, expected);
    }
    ctx.render(&mut image, 1., |ui| {
        ui.paint.circle(5., 5., 4., 0xff0000);
        ui.clear(0x030405);
    });
    assert!(
        image
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [3, 4, 5, 255])
    );
}

#[test]
fn cached_masks_match_path_coverage_for_different_sizes_and_colours() {
    let mut ctx = Context::default();
    let mut pic = Pixmap::new(260, 206).unwrap();
    for d in [4, 5, 7, 16, 19, 32, 45, 76, 110, 192] {
        let w = d as f32 + 53.;
        let h = d as f32 + 8.;
        let area = Rect::new(3., 3., w, h);
        let mut reference = pic.clone();
        ctx.render(&mut reference, 1., |ui| {
            ui.paint
                .path(&area.rounded_path(d as f32 / 2.).unwrap(), 0x203040);
        });
        ctx.render(&mut pic, 1., |ui| {
            ui.paint.rounded(area, d as f32 / 2., 0x203040)
        });
        let diff = pic
            .data()
            .iter()
            .zip(reference.data())
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap();
        assert!(diff <= 2, "diameter {d}, channel difference {diff}");
    }
}

#[test]
fn cached_viewport_matches_alpha_cropping_and_live_lens_reads_the_source() {
    let mut ctx = Context::default();
    let mut pic = Pixmap::new(360, 300).unwrap();
    let mut original = Pixmap::new(2, 1).unwrap();
    original
        .data_mut()
        .copy_from_slice(&[255, 0, 0, 255, 0, 0, 64, 64]);
    let mut cached = CachedImage::new(original.clone());
    let area = Rect::new(12., 20., 164., 115.);
    for (mode, scale) in [
        (ScaleMode::Fit, 1.),
        (ScaleMode::Fill, 1.),
        (ScaleMode::Stretch, 1.),
        (ScaleMode::Fit, 2.),
        (ScaleMode::Fit, 1.),
    ] {
        ctx.render(&mut pic, scale, |ui| {
            ui.image_viewport(area, &original, mode);
        });
        let expected = pic.clone();
        ctx.render(&mut pic, scale, |ui| {
            ui.cached_image_viewport(area, &mut cached, mode);
        });
        assert!(pic == expected);
    }
    ctx.event(Event::Move(32., 70.));
    ctx.event(Event::Down);
    for (x, rgb) in [(32., 0xff0000), (157., 0x0000ff)] {
        ctx.event(Event::Move(x, 70.));
        ctx.render(&mut pic, 1., |ui| {
            let v = ui.cached_image_viewport(area, &mut cached, ScaleMode::Fit);
            assert_eq!(
                ui.magnify_image(v, cached.pixels(), true).unwrap().rgb(),
                rgb
            );
        });
    }
}

#[test]
fn custom_frame_cadence_is_local_and_does_not_wake_idle_views() {
    use std::time::Duration;
    let mut ctx = Context::default();
    let mut pic = Pixmap::new(40, 40).unwrap();
    let paint = |ctx: &mut Context, image: &mut Pixmap, goal| {
        ctx.render(image, 1., |ui| {
            ui.animate(goal, Duration::from_secs(1));
        });
        ctx.redraw_after()
    };
    ctx.set_frame_interval(Some(Duration::from_millis(4)));
    assert_eq!(paint(&mut ctx, &mut pic, 0.), None);
    assert_eq!(
        paint(&mut ctx, &mut pic, 1.),
        Some(Duration::from_millis(4))
    );
    ctx.set_frame_interval(None);
    assert_eq!(
        paint(&mut ctx, &mut pic, 1.),
        Some(Duration::from_millis(16))
    );
}

#[test]
fn fractional_hairlines_and_partially_clipped_discs_do_not_escape_the_canvas() {
    let mut ctx = Context::default();
    let mut image = Pixmap::new(32, 32).unwrap();
    for scale in [1., 1.25, 1.5, 2.] {
        ctx.render(&mut image, scale, |ui| {
            ui.paint.rounded(Rect::new(1.5, 1.5, 1., 3.), 0., 0);
            ui.paint.rounded(Rect::new(-1.1, -1., 2.6, 4.), 0., 0);
            ui.paint.circle(1., 0., 2., 0xff0000);
            ui.paint.circle(6.25, 6.5, 2., 0x0000ff);
        });
        assert_eq!(image.pixel(1, 0).unwrap().red(), 255);
        assert_eq!(
            image
                .pixel((scale * 6.) as u32, (scale * 6.) as u32)
                .unwrap()
                .blue(),
            255
        );
        assert!(image.pixels().iter().all(|x| x.alpha() == 255));
    }
}

#[test]
fn incremental_pixels_match_full_raster_across_edits_overlaps_and_dpi_changes() {
    use luma_ui::{RetainedFrame, Style, Ui};
    let mut ctx = Context::default();
    let mut retained = RetainedFrame::new(485, 319).unwrap();
    let mut full = Pixmap::new(485, 319).unwrap();
    let mut source = Pixmap::new(34, 19).unwrap();
    source.fill(tiny_skia::Color::from_rgba8(233, 100, 29, 150));
    let mut cached = CachedImage::new(source.clone());
    for step in 0..65 {
        if step == 28 {
            ctx.set_style(Style::CLASSIC);
        }
        if step == 52 {
            ctx = Context::default();
        }
        let scale = [1., 1.25, 1.5, 2., 1.][step / 13];
        let mut view = |ui: &mut Ui| {
            let t = ui.theme;
            let a = Rect::new(-1.25, 14., 105., 85.);
            ui.cached_image_viewport(a, &mut cached, ScaleMode::Fit);
            ui.paint.panel(Rect::new(112., 5., 125., 139.), t);
            let x = (step % 13) as f32 * 14.75;
            ui.paint.text(
                Rect::new(135., 20., 76., 24.),
                if step % 3 == 0 { "Change" } else { "A星" },
                Text::new(14., t.text),
            );
            if step % 5 != 0 {
                ui.paint.circle(x, 43., 8.25, t.accent);
            }
            if step % 2 == 0 {
                ui.paint
                    .rounded(Rect::new(7.5 + x, 55.5, 64., 30.), 12., 0x22ba82);
            }
            ui.paint
                .line(&[(73., 95.), (x, 104.25), (188., 78.)], 2.6, 0x112233);
            if step % 8 == 0 {
                ui.paint.image(12., 85., &source);
            }
            if step % 9 == 0 {
                ui.clear(0x456789);
            }
            ui.paint.circle(94., 92., 6., 0x552244);
        };
        retained.render(&mut ctx, scale, &mut view);
        ctx.render(&mut full, scale, &mut view);
        if let Some((i, (a, b))) = retained
            .pixels()
            .pixels()
            .iter()
            .zip(full.pixels())
            .enumerate()
            .find(|(_, (a, b))| a != b)
        {
            panic!(
                "step {step} at {scale}x [{},{}] {a:?} vs {b:?}",
                i % 485,
                i / 485
            )
        }
    }
}

#[test]
fn incremental_frames_keep_hit_testing_and_remove_previous_content() {
    use luma_ui::RetainedFrame;
    let mut ctx = Context::default();
    let mut frame = RetainedFrame::new(300, 150).unwrap();
    let mut count = 0;
    for i in 0..7 {
        if i > 0 {
            ctx.event(Event::Move(50., 38.));
            ctx.event(Event::Down);
            ctx.event(Event::Up);
        }
        frame.render(&mut ctx, 1., |ui| {
            if i < 6 && ui.button("Increment") {
                count += 1;
            }
        });
    }
    assert_eq!(count, 5);
    assert!(
        frame
            .pixels()
            .pixels()
            .iter()
            .all(|p| *p == frame.pixels().pixels()[0])
    );
}

#[test]
fn opaque_background_replaces_retained_commands_and_invalidates_history() {
    let mut ctx = Context::default();
    let mut frame = luma_ui::RetainedFrame::new(96, 64).unwrap();
    let mut img = Pixmap::new(96, 64).unwrap();
    img.fill(tiny_skia::Color::from_rgba8(20, 80, 190, 255));
    for wall in [false, true, false] {
        frame.render(&mut ctx, 1., |ui| {
            ui.clear(0x020304);
            ui.paint.rounded(Rect::new(0., 0., 64., 64.), 0., 0xff0000);
            if wall {
                ui.paint.background(&img);
            }
        });
        let px = frame.pixels().pixel(16, 16).unwrap();
        assert_eq!(px.red(), if wall { 20 } else { 255 });
        assert_eq!(
            frame.pixels().pixel(90, 48).unwrap().blue(),
            if wall { 190 } else { 4 }
        );
    }
}

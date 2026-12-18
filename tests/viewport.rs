use luma_ui::{
    Context, Event, Pixmap, Rect,
    viewport::{ScaleMode, Viewport},
};

#[test]
fn logical_positions_and_physical_extent_use_one_mapping() {
    let v = Viewport::new(
        Rect::new(15., 20., 160., 140.),
        [16, 9],
        ScaleMode::Fit,
        1.5,
    );
    assert_eq!(v.extent, [240, 135]);
    assert_eq!(v.image, Rect::new(15., 20. + 37. / 1.5, 160., 90.));
    assert_eq!(v.pick([16., 40.]), None);
    assert_eq!(v.pick([175., 90.]), None);
    assert_eq!(v.pick([32., v.image.bottom()]), None);
    assert_eq!(v.pick([v.image.x, v.image.y]), Some([0., 0.]));
    for p in [[0.1, 0.1], [0.5, 0.5], [0.99, 0.75]] {
        let uv = v.pick(v.project(p).unwrap()).unwrap();
        assert!(uv.iter().zip(p).all(|(a, b)| (a - b).abs() < 1e-5));
    }
}

#[test]
fn filling_crops_source_and_stretch_uses_the_whole_texture() {
    let area = Rect::new(2., 3., 100., 100.);
    let fill = Viewport::new(area, [200, 100], ScaleMode::Fill, 2.);
    assert_eq!(fill.image, area);
    assert_eq!(fill.uv, Rect::new(0.25, 0., 0.5, 1.));
    assert_eq!(fill.pick([2., 3.]), Some([0.25, 0.]));
    assert_eq!(fill.project([0.125, 0.5]), None);
    assert_eq!(
        Viewport::new(area, [100, 200], ScaleMode::Fill, 2.).uv,
        Rect::new(0., 0.25, 1., 0.5)
    );
    let stretch = Viewport::new(area, [200, 100], ScaleMode::Stretch, 1.);
    assert_eq!(stretch.image, area);
    assert_eq!(stretch.uv, Rect::new(0., 0., 1., 1.));
    assert_eq!(stretch.pick([2., 3.]), Some([0., 0.]));
}

#[test]
fn invalid_or_collapsed_viewports_have_no_target() {
    for (width, source, scale) in [
        (0., [16, 9], 1.),
        (0.25, [16, 9], 2.),
        (60., [0, 9], 1.),
        (60., [4, 3], 0.),
        (60., [1, 1], f32::NAN),
        (f32::INFINITY, [1, 1], 1.),
    ] {
        let v = Viewport::new(Rect::new(0., 0., width, 90.), source, ScaleMode::Fit, scale);
        assert_eq!(v.extent, [0, 0]);
        assert_eq!(v.pick([0., 0.]), None);
        assert_eq!(v.project([0., 0.]), None);
    }
}

#[test]
fn native_images_crop_without_painting_neighbours_and_black_bars_ignore_pointer() {
    let mut ctx =
        Context::with_font(include_bytes!("../mobile/assets/LumaSubset.ttf").to_vec()).unwrap();
    let mut image = Pixmap::new(12, 12).unwrap();
    let mut source = Pixmap::new(8, 4).unwrap();
    for (i, pixel) in source
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        pixel.copy_from_slice(&[(i % 8 * 20) as u8, 50, 30, 255]);
    }
    let mut render = |mode, events: &[Event]| {
        for e in events {
            ctx.event(e.clone());
        }
        let mut response = None;
        ctx.render(&mut image, 1., |ui| {
            ui.clear(0x334455);
            response = Some(ui.image_viewport(Rect::new(4., 4., 4., 4.), &source, mode));
        });
        let pixel = |x, y| image.pixel(x, y).unwrap().red();
        (
            response.unwrap(),
            [pixel(3, 4), pixel(4, 4), pixel(7, 4), pixel(8, 4)],
        )
    };
    let (_, row) = render(ScaleMode::Fill, &[]);
    assert_eq!(row, [0x33, 40, 100, 0x33]);
    let (_, row) = render(ScaleMode::Fit, &[]);
    assert_eq!(row, [0x33, 0, 0, 0x33]);
    let (bar, _) = render(
        ScaleMode::Fit,
        &[
            Event::Move(5., 4.),
            Event::Down,
            Event::Up,
            Event::Scroll(1.),
        ],
    );
    assert_eq!((bar.released, bar.hover, bar.scroll), (None, None, 0.));
    let (center, _) = render(
        ScaleMode::Fit,
        &[
            Event::Move(6., 6.),
            Event::Down,
            Event::Up,
            Event::Scroll(1.),
        ],
    );
    assert_eq!(center.released, Some([0.5, 0.5]));
    assert_eq!(center.hover, center.released);
    assert_eq!(center.scroll, 1.);
    let (drag, _) = render(ScaleMode::Fit, &[Event::Down, Event::Move(2., 2.)]);
    assert!(drag.pressed);
    assert_eq!(drag.hover, None);
    assert_eq!(render(ScaleMode::Fit, &[Event::Up]).0.released, None);
    let touch = |phase, y| Event::Touch {
        id: 1,
        phase,
        x: 6.,
        y,
    };
    let (bar_to_center, _) = render(
        ScaleMode::Fit,
        &[
            touch(luma_ui::TouchPhase::Start, 4.),
            touch(luma_ui::TouchPhase::End, 6.),
        ],
    );
    assert_eq!(bar_to_center.released, None);
}

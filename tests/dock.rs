use luma_ui::{
    Context, Event, Key, Pixmap, Rect,
    dock::{Axis, Drag, Split, TabAction, Tabs},
};

#[test]
fn panes_partition_even_a_collapsed_or_tiny_area() {
    let mut split = Split::new(Axis::Vertical, 0.25);
    let area = Rect::new(5., 15., 120., 200.);
    let panes = split.layout(area);
    assert_eq!(panes.first, Rect::new(5., 15., 120., 48.));
    assert_eq!(panes.second, Rect::new(5., 67., 120., 148.));
    assert!(split.handle(area, Drag::Press([30., 66.])));
    assert!(split.handle(area, Drag::Move([30., 106.])));
    assert_eq!(split.split_ratio, 0.45);
    assert!(split.handle(area, Drag::Cancel));
    assert!(!split.handle(area, Drag::Release([30., 555.])));
    split.set_limits(0., 0.);
    split.set_ratio(0.3);
    for h in [0., 2., 4., 99.] {
        let p = split.layout(Rect::new(5., 15., 120., h));
        assert_eq!(p.first.h, 0.);
        assert_eq!(p.divider.h + p.second.h, h);
        assert_eq!(p.second.bottom(), 15. + h);
    }
}

#[test]
fn transfer_moves_metadata_without_disturbing_source_selection() {
    let mut source = Tabs::default();
    let mut target = Tabs::default();
    source.add(1, "One", false);
    source.add(2, "Two", true);
    source.add(3, "Three", false);
    target.add(1, "Local", false);
    source.select(2);
    assert!(!source.transfer_to(&mut target, &1, 0));
    assert!(!source.transfer_to(&mut target, &99, 0));
    assert!(source.transfer_to(&mut target, &2, usize::MAX));
    assert_eq!(source.active(), Some(&3));
    assert_eq!(source.active_index(), 1);
    assert_eq!(target.active(), Some(&2));
    assert_eq!(target.items()[1].title, "Two");
    assert!(target.items()[1].closable);
    source.remove(1);
    assert_eq!(source.active(), Some(&1));
    source.remove(0);
    assert_eq!(source.active(), None);
}

#[test]
fn close_requires_matching_press_and_release_and_is_only_a_request() {
    let area = Rect::new(10., 20., 310., 400.);
    let mut tabs = Tabs::default();
    tabs.add(1, "First", true);
    tabs.add(2, "Second", false);
    let close = [98., 35.];
    assert_eq!(tabs.hit(area, [9., 35.]), None);
    assert_eq!(tabs.hit(area, [210., 35.]), None);
    tabs.handle(area, Drag::Press(close));
    assert_eq!(tabs.handle(area, Drag::Release([50., 35.])), None);
    tabs.handle(area, Drag::Press(close));
    assert_eq!(
        tabs.handle(area, Drag::Release(close)),
        Some(TabAction::Close(0))
    );
    assert_eq!(tabs.items().len(), 2);
}

#[test]
fn native_dock_handles_same_frame_gestures_and_keyboard() {
    let mut ctx =
        Context::with_font(include_bytes!("../mobile/assets/LumaSubset.ttf").to_vec()).unwrap();
    let mut image = Pixmap::new(500, 200).unwrap();
    let mut split = Split::new(Axis::Horizontal, 0.5);
    let mut tabs = Tabs::default();
    tabs.add(1, "A", false);
    tabs.add(2, "B", false);
    tabs.reorderable = true;
    let mut frame = |events: &[Event]| {
        for event in events {
            ctx.event(event.clone());
        }
        let mut action = None;
        ctx.render(&mut image, 1., |ui| {
            let panes = ui.dock_split(ui.bounds(), &mut split);
            let (content, result) = ui.dock_tabs(panes.first, &mut tabs);
            assert_eq!(content.y, 30.);
            action = result;
        });
        (action, tabs.active().copied(), split.split_ratio)
    };
    frame(&[]);
    let result = frame(&[
        Event::Move(250., 60.),
        Event::Down,
        Event::Move(300., 100.),
        Event::Up,
    ]);
    assert_eq!(result.2, 0.6);
    let result = frame(&[
        Event::Move(120., 15.),
        Event::Down,
        Event::Move(40., 15.),
        Event::Up,
    ]);
    assert_eq!(result.0, Some(TabAction::Reorder { from: 1, to: 0 }));
    assert_eq!(result.1, Some(1));
    assert_eq!(frame(&[Event::Key(Key::Home)]).1, Some(2));
    assert_eq!(
        frame(&[Event::Move(140., 15.), Event::Down, Event::Up]).0,
        Some(TabAction::Select(1))
    );
    assert_eq!(
        frame(&[Event::Down, Event::Move(450., 150.), Event::Up]).0,
        Some(TabAction::Drop {
            index: 1,
            point: [450., 150.]
        })
    );
    assert_eq!(
        frame(&[Event::Move(15., 15.), Event::Down, Event::Blur, Event::Up]).0,
        None
    );
}

#[test]
fn compact_tabs_share_font_size_and_leave_room_for_two_full_width_glyphs() {
    use luma_ui::{Theme, controls::ControlPainter, dock::tab_text_size};
    struct Recorder;
    impl ControlPainter for Recorder {
        fn rounded(&mut self, _: Rect, _: f32, _: u32) {}
        fn line(&mut self, _: &[(f32, f32)], _: f32, _: u32) {}
    }
    let mut tabs = Tabs::default();
    for id in 0..11 {
        tabs.add(id, "资源", false);
    }
    for width in [320., 360., 460., 920.] {
        let area = Rect::new(0., 0., width, 240.);
        let mut next = 0;
        tabs.paint(&mut Recorder, area, Theme::LIGHT, None, |_, label, _, _| {
            let em = tab_text_size(label);
            assert!((12.0..=15.0).contains(&em));
            assert!(label.w >= 2. * em);
            assert_eq!(tabs.hit(area, [label.cx(), label.cy()]), Some(next));
            next += 1;
        });
        assert_eq!(next, 11);
    }
}

#[test]
fn overflow_pages_use_actual_indices_and_keep_selection_visible() {
    let area = Rect::new(10., 5., 248., 100.);
    let mut tabs = Tabs::default();
    tabs.min_width = 38.;
    for id in 0..11 {
        tabs.add(id, "面板", false);
    }
    let left = [16., 15.];
    let right = [250., 15.];
    assert_eq!(tabs.visible_range(area), 0..5);
    assert_eq!(tabs.hit(area, right), None);
    tabs.handle(area, Drag::Press(right));
    assert!(tabs.dragging());
    assert_eq!(tabs.handle(area, Drag::Release(left)), None);
    assert!(!tabs.dragging());
    for expected in [5, 10] {
        tabs.handle(area, Drag::Press(right));
        assert_eq!(
            tabs.handle(area, Drag::Release(right)),
            Some(TabAction::Select(expected))
        );
        assert_eq!(tabs.hit(area, [42., 20.]), Some(expected));
        assert_eq!(tabs.active(), Some(&expected));
    }
    assert_eq!(tabs.hit(area, [120., 20.]), None);
    tabs.handle(area, Drag::Press(left));
    assert_eq!(
        tabs.handle(area, Drag::Release(left)),
        Some(TabAction::Select(9))
    );
    assert_eq!(tabs.visible_range(area), 5..10);
    assert_eq!(tabs.visible_range(Rect::new(0., 0., 500., 100.)), 0..11);
    tabs.select(0);
    assert_eq!(tabs.visible_range(area), 0..5);
}

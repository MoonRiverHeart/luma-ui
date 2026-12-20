use super::*;
use luma_ui::{Context, Event, MotionMode, TouchPhase};

pub(super) fn fixture() -> VideoMap {
    let mut map = VideoMap {
        page: 1,
        preview: true,
        ..Default::default()
    };
    for (j, group) in map.groups.iter_mut().enumerate() {
        for i in 0..20 {
            let mut cover = Pixmap::new(224, 224).unwrap();
            for (k, px) in cover
                .data_mut()
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .enumerate()
            {
                *px = [(k / 224) as u8, (k % 224) as u8, (i * 10) as u8, 255];
            }
            group.items.push(Item {
                video: Video {
                    title: format!("Luma · Traveler {i}"),
                    author: String::from("Luma"),
                    duration: "1:07".into(),
                    views: "8392".into(),
                    pic: String::new(),
                    bv: format!("BV1{j}{i:08}"),
                },
                layers: Layers {
                    cover: Some(art::disc(cover)),
                    ..Default::default()
                },
            });
        }
    }
    map
}

#[test]
fn camera_edges_and_pinch_are_continuous() {
    let r = Rect::new(0., 0., 600., 440.);
    let mut ctx = Context::default().with_motion_mode(MotionMode::Expressive);
    let mut image = Pixmap::new(600, 440).unwrap();
    let mut map = fixture();
    let mut frame =
        |ctx: &mut Context, map: &mut VideoMap| ctx.render(&mut image, 1., |ui| map.show(ui, r));
    frame(&mut ctx, &mut map);
    for (id, phase, x) in [
        (1, TouchPhase::Start, 250.),
        (2, TouchPhase::Start, 350.),
        (2, TouchPhase::Move, 450.),
    ] {
        ctx.event(Event::Touch {
            id,
            phase,
            x,
            y: 220.,
        });
    }
    frame(&mut ctx, &mut map);
    assert!((map.camera.zoom - 2.).abs() < 0.001);
    assert!((map.camera.project(r, [0., 0.])[0] - 350.).abs() < 0.01);
    for id in [1, 2] {
        ctx.event(Event::Touch {
            id,
            phase: TouchPhase::End,
            x: if id == 1 { 250. } else { 450. },
            y: 220.,
        });
    }
    frame(&mut ctx, &mut map);
    assert!(map.take_player().is_none());
    ctx.event(Event::Move(350., 220.));
    ctx.event(Event::Down);
    ctx.event(Event::Up);
    frame(&mut ctx, &mut map);
    assert!(map.expanded());
    assert!(map.take_player().is_none());
    ctx.set_motion_mode(MotionMode::Reduced);
    frame(&mut ctx, &mut map);
    assert_eq!(map.take_player().unwrap().id(), "BV1000000000");
    assert!(map.take_player().is_none());
}

#[test]
fn player_only_accepts_canonical_identifiers() {
    for id in [
        "",
        "BV/../../foo",
        "BV1X?cmd=1",
        "https://other",
        "bv1234567890",
    ] {
        assert!(VideoPlayer::bilibili(id).is_none());
    }
    let v = VideoPlayer::bilibili("BV1234567890").unwrap();
    assert_eq!(v.id(), "BV1234567890");
}

#[test]
#[ignore = "release-mode canvas raster benchmark"]
fn canvas_benchmark() {
    let mut ctx = Context::default().with_motion_mode(MotionMode::Expressive);
    for (width, height, scale) in [(1280, 800, 1.), (1920, 1080, 1.), (2560, 1600, 2.)] {
        let mut image = Pixmap::new(width, height).unwrap();
        for mode in ["pan", "zoom", "large"] {
            let mut map = fixture();
            if mode == "large" {
                map.camera.zoom = 2.15;
                map.camera.halt();
            }
            ctx.render(&mut image, scale, |ui| map.show(ui, ui.bounds()));
            map.preview = false;
            let mut samples = Vec::with_capacity(240);
            let mut draws = 0;
            let mut previous = 0;
            for i in 0..280 {
                ctx.event(Event::Move(280., 320.));
                if mode == "zoom" {
                    ctx.event(Event::Zoom(if (i / 38) % 2 == 0 { -0.021 } else { 0.021 }));
                } else {
                    ctx.event(Event::Pan(if (i / 40) % 2 == 0 { 4. } else { -4. }, -1.));
                }
                let at = Instant::now();
                ctx.render(&mut image, scale, |ui| map.show(ui, ui.bounds()));
                let cost = at.elapsed().as_secs_f64() * 1000.;
                if i >= 40 {
                    samples.push(cost);
                    let signature = image
                        .data()
                        .iter()
                        .step_by(2029)
                        .fold(0_u64, |s, &b| s.wrapping_mul(31) + b as u64);
                    if signature != previous {
                        draws += 1;
                    }
                    previous = signature;
                }
            }
            samples.sort_by(f64::total_cmp);
            println!(
                "{width}x{height} {:4} avg {:.0} fps | p95 {:.2} ms p99 {:.2} ms max {:.2} ms >5ms {} | changed {draws}/240",
                mode,
                240000. / samples.iter().sum::<f64>(),
                samples[228],
                samples[237],
                samples[239],
                samples.iter().filter(|&&x| x > 5.).count()
            );
        }
    }
}

#[test]
fn touch_opens_one_view_below_safe_header_then_escape_restores_the_camera() {
    let mut ctx = Context::default().with_motion_mode(MotionMode::Reduced);
    let mut image = Pixmap::new(400, 800).unwrap();
    let mut map = fixture();
    let mut frame = |ctx: &mut Context, map: &mut VideoMap| {
        ctx.render(&mut image, 1., |ui| {
            map.set_player_safe_area(Rect::new(0., 30., 400., 760.));
            map.show(ui, Rect::new(8., 80., 384., 620.));
        })
    };
    frame(&mut ctx, &mut map);
    assert!(ctx.event(Event::Zoom(-0.3)));
    frame(&mut ctx, &mut map);
    assert!(map.camera.zoom < 0.8);
    let pose = (map.camera.center, map.camera.zoom);
    for phase in [TouchPhase::Start, TouchPhase::End] {
        ctx.event(Event::Touch {
            id: 44,
            phase,
            x: 200.,
            y: 390.,
        });
    }
    frame(&mut ctx, &mut map);
    assert_eq!(map.player_area().unwrap(), Rect::new(8., 126., 384., 574.));
    assert_eq!(map.player_bottom(), 148.);
    assert_eq!(map.take_player().unwrap().id(), "BV1000000000");
    frame(&mut ctx, &mut map);
    assert!(map.take_player().is_none());
    ctx.event(Event::Key(luma_ui::Key::Escape));
    frame(&mut ctx, &mut map);
    assert!(map.player_area().is_none());
    frame(&mut ctx, &mut map);
    assert!(!map.expanded());
    assert_eq!((map.camera.center, map.camera.zoom), pose);
}

#[test]
fn interrupted_open_never_queues_a_player() {
    let mut ctx = Context::default().with_motion_mode(MotionMode::Expressive);
    let mut image = Pixmap::new(600, 440).unwrap();
    let mut map = fixture();
    let mut frame = |ctx: &mut Context, map: &mut VideoMap| {
        ctx.render(&mut image, 1., |ui| map.show(ui, ui.bounds()))
    };
    frame(&mut ctx, &mut map);
    for event in [Event::Move(300., 220.), Event::Down, Event::Up] {
        ctx.event(event);
    }
    frame(&mut ctx, &mut map);
    assert!(map.expanded() && map.covers_canvas());
    map.close_player();
    frame(&mut ctx, &mut map);
    assert!(!map.expanded() && map.take_player().is_none());
}

fn tap(ctx: &mut Context, target: Rect, touch: bool) {
    let (x, y) = (target.cx(), target.cy());
    if touch {
        for phase in [TouchPhase::Start, TouchPhase::End] {
            ctx.event(Event::Touch { id: 8, phase, x, y });
        }
    } else {
        for e in [Event::Move(x, y), Event::Down, Event::Up] {
            ctx.event(e);
        }
    }
}

fn visible(map: &VideoMap) -> Vec<Group> {
    Group::ALL
        .into_iter()
        .filter(|g| {
            map.groups[*g as usize]
                .items
                .iter()
                .any(|i| i.layers.stamp == map.frame)
        })
        .collect()
}

#[test]
fn source_buttons_filter_every_slot_and_toggle_back_to_mixed() {
    for (w, h, touch) in [(1000, 630, false), (390, 620, true)] {
        let mut ctx = Context::default().with_motion_mode(MotionMode::Reduced);
        let mut image = Pixmap::new(w, h).unwrap();
        let area = Rect::new(0., 0., w as f32, h as f32);
        let controls = layout::Controls::new(area);
        let mut map = fixture();
        map.user = Some("Luma".into());
        map.groups[Group::Likes as usize].items.truncate(1);
        map.groups[Group::Following as usize].items.clear();
        let mut render = |ctx: &mut Context, map: &mut VideoMap| {
            ctx.render(&mut image, 1., |ui| map.show(ui, area));
        };
        render(&mut ctx, &mut map);
        for g in Group::ALL {
            tap(&mut ctx, controls.feeds[g as usize], touch);
            render(&mut ctx, &mut map);
            render(&mut ctx, &mut map);
            assert_eq!(map.filter, Some(g));
            if g == Group::Following {
                assert!(visible(&map).is_empty() && map.cells.is_empty());
            } else {
                assert_eq!(visible(&map), [g]);
            }
        }
        tap(&mut ctx, controls.feeds[3], touch);
        render(&mut ctx, &mut map);
        render(&mut ctx, &mut map);
        assert_eq!(map.filter, None);
        assert_eq!(visible(&map), Group::ALL[..3]);
        tap(&mut ctx, controls.feeds[1], touch);
        render(&mut ctx, &mut map);
        ctx.event(Event::Zoom(0.18));
        render(&mut ctx, &mut map);
        assert_eq!(visible(&map), [Group::Popular]);
        assert!(map.camera.zoom > 1.);
        tap(&mut ctx, area, touch);
        render(&mut ctx, &mut map);
        assert_eq!(map.take_player().unwrap().id(), "BV1100000000");
    }
}

#[test]
fn blank_hold_temporarily_replaces_covers_and_cancels_on_drag() {
    let area = Rect::new(0., 0., 600., 540.);
    let mut image = Pixmap::new(600, 540).unwrap();
    let mut map = fixture();
    let mut ctx = Context::default().with_motion_mode(MotionMode::Reduced);
    let mut render = |ctx: &mut Context, map: &mut VideoMap| {
        ctx.render(&mut image, 1., |ui| map.show(ui, area));
        image.pixel(300, 270).unwrap()
    };
    let before = render(&mut ctx, &mut map);
    let (x, y) = (4., 270.);
    let touch = |phase, x| Event::Touch { id: 1, phase, x, y };
    for mouse in [false, true] {
        if mouse {
            ctx.event(Event::Move(x, y));
            ctx.event(Event::Down);
        } else {
            ctx.event(touch(TouchPhase::Start, x));
        }
        assert_eq!(render(&mut ctx, &mut map), before);
        *map.blank_since.as_mut().unwrap() -= Duration::from_millis(410);
        let during = render(&mut ctx, &mut map);
        assert_ne!(during, before);
        assert!(map.groups[0].items[0].layers.caption.is_some());
        ctx.event(if mouse {
            Event::Up
        } else {
            touch(TouchPhase::End, x)
        });
        assert_eq!(render(&mut ctx, &mut map), before);
        assert!(!map.expanded() && map.blank_since.is_none());
        assert!(map.groups[0].items[0].layers.caption.is_none());
    }
    ctx.event(touch(TouchPhase::Start, x));
    render(&mut ctx, &mut map);
    ctx.event(touch(TouchPhase::Move, x + 24.));
    render(&mut ctx, &mut map);
    assert!(map.blank_since.is_none() && map.camera.center[0] < 0.);
    ctx.event(touch(TouchPhase::End, x + 24.));
    render(&mut ctx, &mut map);
    assert!(!map.expanded());
    ctx.event(touch(TouchPhase::Start, area.cx()));
    render(&mut ctx, &mut map);
    assert!(map.blank_since.is_none());
}

#[test]
fn pending_and_failed_covers_keep_titles_and_follow_the_theme() {
    let mut image = Pixmap::new(400, 640).unwrap();
    let mut map = fixture();
    map.groups[0].items[0].layers = Layers::default();
    let mut ctx = Context::default().with_motion_mode(MotionMode::Reduced);
    for dark in [false, true] {
        map.groups[0].items[0].layers.failed = dark;
        ctx.render(&mut image, 1., |ui| {
            ui.dark_mode(dark);
            map.show(ui, ui.bounds())
        });
        let layers = &map.groups[0].items[0].layers;
        assert!(layers.dial.is_none() && layers.cover.is_none());
        let face = layers.caption.as_ref().unwrap();
        assert_eq!(face.pixel(112, 18).unwrap().red() < 128, dark);
    }
}

#[test]
fn drag_directions_bias_only_available_sources_and_keep_the_same_world_slots() {
    let mut prefs = mix::Preferences::default();
    let bounds = Rect::new(0., 0., 1220., 750.);
    let mut cells = Vec::new();
    let mut cam = Camera::default();
    let mut counts_at = |offset, prefs: &mix::Preferences, lengths, filter| {
        cam.grid_offset = offset;
        layout::pack(&cam, bounds, &[], &mut cells);
        prefs.assign(&mut cells, filter, lengths, true)
    };
    let base = counts_at([0, 0], &prefs, [20; 4], None);
    for (i, offset) in [[0, -16], [0, 16], [20, 0], [-20, 0]]
        .into_iter()
        .enumerate()
    {
        let weighted = counts_at(offset, &prefs, [20; 4], None);
        let sum = weighted.iter().sum::<usize>();
        assert!(
            weighted[i] > base[i] && weighted[i] * 2 > sum,
            "{weighted:?}"
        );
        let filtered = counts_at(offset, &prefs, [20; 4], Some(Group::Likes));
        assert_eq!(filtered, [0, 0, sum, 0]);
        let public = counts_at(offset, &prefs, [20, 20, 0, 0], None);
        assert_eq!(public[2..], [0, 0]);
    }
    prefs.cycle(0);
    assert_eq!(
        prefs.directions,
        [
            Group::Popular,
            Group::Recommend,
            Group::Likes,
            Group::Following
        ]
    );
    let custom = counts_at([0, -16], &prefs, [20; 4], None);
    assert!(custom[1] > custom[0]);
    prefs.directional = false;
    assert_eq!(
        counts_at([0, 0], &prefs, [20; 4], None),
        counts_at([0, -16], &prefs, [20; 4], None)
    );
}

#[test]
fn settings_can_disable_every_effect_and_dismiss_without_starting_playback() {
    let area = Rect::new(0., 0., 390., 640.);
    let mut ctx = Context::default().with_motion_mode(MotionMode::Reduced);
    let mut image = Pixmap::new(390, 640).unwrap();
    let mut map = fixture();
    let mut render = |ctx: &mut Context, map: &mut VideoMap| {
        ctx.render(&mut image, 1., |ui| map.show(ui, area));
        image.pixel(0, 0).unwrap()
    };
    let tinted = render(&mut ctx, &mut map);
    assert!(map.preferences.effects);
    tap(&mut ctx, layout::Controls::new(area).settings, true);
    render(&mut ctx, &mut map);
    assert!(map.settings_open);
    tap(&mut ctx, Rect::new(82., 76., 2., 2.), true);
    render(&mut ctx, &mut map);
    assert!(!map.preferences.effects);
    tap(&mut ctx, Rect::new(190., 470., 10., 10.), true);
    render(&mut ctx, &mut map);
    assert!(!map.settings_open && !map.expanded());
    let flat = render(&mut ctx, &mut map);
    assert_ne!(flat, tinted);
    assert_eq!(
        flat.red(),
        (luma_ui::Style::PAPER.light.background >> 16) as u8
    );
}

#[test]
fn playback_releases_hidden_frames_and_preserves_visible_thumbnails() {
    let mut ctx = Context::default().with_motion_mode(MotionMode::Reduced);
    let mut image = Pixmap::new(600, 480).unwrap();
    let mut map = fixture();
    let area = Rect::new(0., 0., 600., 480.);
    ctx.render(&mut image, 1., |ui| map.show(ui, area));
    assert!(map.groups[0].items[0].layers.dial.is_some());
    tap(&mut ctx, area, false);
    ctx.render(&mut image, 1., |ui| map.show(ui, area));
    assert!(map.take_player().is_some());
    for item in map.groups.iter().flat_map(|g| &g.items) {
        let l = &item.layers;
        assert!(l.dial.is_none() && l.caption.is_none() && l.detail.is_none());
        assert_eq!(l.cover.is_some(), l.stamp == map.frame);
    }
}

#[test]
fn switching_to_the_qr_scanner_keeps_the_poll_but_explicit_navigation_cancels_it() {
    let mut map = VideoMap {
        login: Login::Pending,
        pending: true,
        after_login: Some(Group::Likes),
        ..Default::default()
    };
    map.background();
    assert!(matches!(map.login, Login::Pending) && map.pending);
    assert_eq!(map.after_login, Some(Group::Likes));
    map.suspend();
    assert!(matches!(map.login, Login::Closed) && !map.pending);
    assert!(map.after_login.is_none());
}

#[test]
fn logout_drops_private_rows_and_filters_before_the_next_frame() {
    let mut map = fixture();
    map.user = Some("Luma".into());
    map.login = Login::Account;
    map.filter = Some(Group::Following);
    map.logout();
    assert!(map.groups.iter().all(|g| g.items.is_empty()));
    assert!(map.user.is_none() && map.filter.is_none() && map.net.is_none());
    assert!(matches!(map.login, Login::Closed));
}

fn sample(n: usize) -> Video {
    Video {
        bv: format!("BV{n:010}"),
        title: n.to_string(),
        author: String::new(),
        duration: String::new(),
        views: String::new(),
        pic: String::new(),
    }
}

#[test]
fn pagination_keeps_existing_pins_and_never_repeats_a_bv() {
    use std::collections::{HashMap, HashSet};
    let mut map = VideoMap::default();
    let bounds = Rect::new(0., 0., 1080., 740.);
    map.groups[0].receive(Ok((0..12).map(sample).collect()), false, true);
    map.groups[1].receive(Ok((6..20).map(sample).collect()), false, true);
    let arrange = |map: &mut VideoMap| {
        layout::pack(&map.camera, bounds, &[], &mut map.cells);
        let (counts, short) = map.unique_cells(bounds);
        let positions: HashMap<_, _> = map
            .cells
            .iter()
            .map(|c| {
                (
                    c.grid,
                    map.groups[c.group as usize].items[c.rank].video.bv.clone(),
                )
            })
            .collect();
        assert_eq!(positions.len(), counts.iter().sum::<usize>());
        assert_eq!(
            positions.values().collect::<HashSet<_>>().len(),
            positions.len()
        );
        (positions, short)
    };
    map.camera.zoom = 0.52;
    let (first, short) = arrange(&mut map);
    assert!(short);
    assert_eq!(first.len(), 20);
    map.groups[0].receive(Ok((10..360).map(sample).collect()), true, true);
    assert_eq!(map.groups[0].items.len(), 360);
    let (next, _) = arrange(&mut map);
    assert!(next.len() > first.len());
    assert!(first.iter().all(|(grid, bv)| next.get(grid) == Some(bv)));
    map.camera.grid_offset[0] = 100;
    let (other, _) = arrange(&mut map);
    assert!(!other.is_empty());
    assert!(other.values().all(|v| !next.values().any(|seen| seen == v)));
    map.camera.grid_offset[0] = 0;
    assert_eq!(arrange(&mut map).0, next);
    map.groups[0].receive(Ok((360..535).map(sample).collect()), true, true);
    map.slots
        .trim(Group::Recommend, &mut map.groups[0], &map.cells);
    assert!(map.groups[0].more && map.groups[0].items.len() < 512);
    let (rolled, _) = arrange(&mut map);
    assert!(next.iter().all(|(grid, bv)| rolled.get(grid) == Some(bv)));
    map.apply_filter(Some(Group::Popular));
    assert_eq!(arrange(&mut map).0.len(), 14);
    assert!(map.cells.iter().all(|c| c.group == Group::Popular));
}

#[test]
fn repeated_pages_or_errors_stop_automatic_fetches_but_preserve_current_results() {
    let mut feed = Collection::default();
    feed.receive(Ok(vec![sample(1), sample(1)]), false, true);
    feed.receive(Ok(vec![sample(1)]), true, true);
    assert!(feed.more);
    feed.receive(Ok(vec![sample(1)]), true, true);
    assert!(!feed.more);
    assert_eq!(feed.items.len(), 1);
    feed.receive(Ok(vec![sample(2)]), false, true);
    assert!(feed.more);
    feed.receive(Err("offline"), true, true);
    assert!(!feed.more);
    assert_eq!(feed.items[0].video.bv, sample(2).bv);
}

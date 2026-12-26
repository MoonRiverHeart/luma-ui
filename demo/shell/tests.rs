use super::*;
use luma_ui::{Context, Event, TouchPhase};

fn render(desk: &mut Desktop, ctx: &mut Context, screen: &mut Pixmap, mobile: bool) -> bool {
    ctx.render(screen, 1., |ui| desk.show(ui, mobile))
}
fn touch(ctx: &mut Context, phase: TouchPhase, x: f32, y: f32) {
    ctx.event(Event::Touch { id: 1, phase, x, y });
}
#[test]
fn multi_instance_split_survives_resize_and_minimize() {
    let mut desk = Desktop::new(None);
    desk.store.data.reduce = true;
    desk.open(App::Notes);
    desk.tasks[0].state.text = "甲".into();
    desk.act(Action::Panel(Panel::Split(1)));
    desk.open(App::Notes);
    desk.tasks[1].state.text = "乙".into();
    assert_eq!(desk.split, Some([1, 2]));
    let mut ctx = Context::default();
    let mut screen = Pixmap::new(320, 672).unwrap();
    render(&mut desk, &mut ctx, &mut screen, true);
    let before = desk.tasks[0].last_layout.unwrap().2;
    let y = before.bottom() + 7.;
    touch(&mut ctx, TouchPhase::Start, 160., y);
    render(&mut desk, &mut ctx, &mut screen, true);
    touch(&mut ctx, TouchPhase::Move, 160., y + 42.);
    render(&mut desk, &mut ctx, &mut screen, true);
    touch(&mut ctx, TouchPhase::End, 160., y + 42.);
    render(&mut desk, &mut ctx, &mut screen, true);
    assert!(desk.ratio > 0.54);
    let mut wide = Pixmap::new(690, 350).unwrap();
    render(&mut desk, &mut ctx, &mut wide, true);
    let a = desk.tasks[0].last_layout.unwrap().2;
    let b = desk.tasks[1].last_layout.unwrap().2;
    assert!(a.right() < b.x && a.w > b.w);
    desk.act(Action::Home);
    assert_eq!(desk.front(), None);
    desk.act(Action::Raise(1));
    assert_eq!(desk.split, Some([1, 2]));
    assert_eq!(desk.tasks.last().unwrap().state.text, "甲");
    desk.act(Action::Close(1));
    assert_eq!(desk.split, None);
    assert_eq!(desk.tasks[0].state.text, "乙");
}
#[test]
fn native_keyboard_resolves_to_requesting_window() {
    let mut desk = Desktop::new(None);
    desk.open(App::Notes);
    desk.open(App::Notes);
    desk.act(Action::Edit(1));
    assert_eq!(desk.take_intent().as_deref(), Some("edit:"));
    desk.finish_edit("今天的计划");
    assert_eq!(desk.tasks[0].state.text, "今天的计划");
    assert_eq!(desk.tasks[1].state.text, "");
    desk.act(Action::Edit(2));
    desk.act(Action::Close(2));
    desk.finish_edit("stale");
    assert_eq!(desk.tasks[0].state.text, "今天的计划");
}
#[test]
fn storage_round_trip_and_cache_release() {
    let name = format!(
        "luma-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let root = std::env::temp_dir().join(name);
    let mut store = Store::new(Some(root.clone()));
    let id = store.data.add(Kind::Note, "本地备忘录".into());
    store.data.items.last_mut().unwrap().deleted = true;
    let photo = store.add_photo(Pixmap::new(32, 24).unwrap()).unwrap();
    store.data.wall = photo;
    store.save();
    let mut again = Store::new(Some(root.clone()));
    assert_eq!(again.data.wall, photo);
    assert!(again.data.item(id).unwrap().deleted);
    assert_eq!(again.data.item(id).unwrap().text, "本地备忘录");
    assert_eq!(again.photo(photo).unwrap().width(), 32);
    again.release();
    assert_eq!(again.cache_bytes(), 0);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn clock_and_calendar_boundaries() {
    let feb = Date {
        y: 2024,
        m: 2,
        d: 29,
        ..Default::default()
    };
    assert_eq!(feb.days(), 29);
    assert_eq!(feb.weekday(), 3);
    assert_eq!(feb.month(-2).y, 2023);
    assert_eq!(feb.month(12).days(), 28);
}
#[test]
fn every_app_fits_a_compact_window() {
    let mut desk = Desktop::new(None);
    desk.store.data.reduce = true;
    let mut ctx = Context::default();
    let mut screen = Pixmap::new(280, 368).unwrap();
    assert_eq!(APPS.len(), 32);
    for app in APPS {
        desk.open(*app);
        render(&mut desk, &mut ctx, &mut screen, true);
        desk.act(Action::Close(desk.serial));
    }
}
#[test]
fn idle_home_sleeps_until_the_next_minute() {
    let mut desk = Desktop::new(None);
    let mut ctx = Context::default();
    let mut screen = Pixmap::new(298, 454).unwrap();
    for _ in 0..3 {
        render(&mut desk, &mut ctx, &mut screen, true);
    }
    assert!(!render(&mut desk, &mut ctx, &mut screen, true));
    assert!(
        ctx.redraw_after()
            .is_some_and(|delay| delay >= Duration::from_millis(800))
    );
}
#[test]
#[ignore = "release timing sample"]
fn benchmark_desktop() {
    let mut desk = Desktop::new(Some(
        std::env::temp_dir().join(format!("luma-bench-{}", std::process::id())),
    ));
    for (w, h) in [(1360, 850), (1920, 1080)] {
        let mut ctx = Context::default();
        let mut screen = Pixmap::new(w, h).unwrap();
        for mode in ["home", "dual", "solid"] {
            desk.store.data.solid = mode == "solid";
            if mode == "dual" {
                desk.open(App::Calendar);
                desk.open(App::Calc);
                desk.split_last()
            }
            for _ in 0..4 {
                render(&mut desk, &mut ctx, &mut screen, false);
            }
            for t in &mut desk.tasks {
                t.transition = None;
            }
            let mut elapsed = Vec::with_capacity(100);
            for i in 0..100 {
                desk.ratio = 0.46 + i as f32 * 0.0008;
                let start = Instant::now();
                render(&mut desk, &mut ctx, &mut screen, false);
                elapsed.push(start.elapsed());
            }
            elapsed.sort();
            println!(
                "{w}x{h} {mode} median={:?} p95={:?} image-cache={}",
                elapsed[50],
                elapsed[94],
                desk.store.cache_bytes()
            );
        }
        desk.tasks.clear();
        desk.split = None;
    }
}

#[test]
fn join_running_windows_instead_of_creating_a_third() {
    let mut desk = Desktop::new(None);
    desk.open(App::Calc);
    desk.open(App::Notes);
    desk.act(Action::Min(2));
    desk.act(Action::Panel(Panel::Split(1)));
    desk.act(Action::Panel(Panel::Pair(1)));
    desk.act(Action::Raise(2));
    assert_eq!(desk.tasks.len(), 2);
    assert_eq!(desk.split, Some([1, 2]));
    assert!(!desk.tasks.iter().any(|w| w.min));
}
#[test]
fn swipe_releases_to_next_page_and_taps_are_local() {
    let mut desk = Desktop::new(None);
    desk.store.data.reduce = true;
    let mut ctx = Context::default();
    let mut screen = Pixmap::new(400, 800).unwrap();
    render(&mut desk, &mut ctx, &mut screen, true);
    for (x, phase) in [
        (288., TouchPhase::Start),
        (100., TouchPhase::Move),
        (80., TouchPhase::End),
    ] {
        touch(&mut ctx, phase, x, 340.);
        render(&mut desk, &mut ctx, &mut screen, true);
    }
    assert_eq!(desk.page, 1);
    for phase in [TouchPhase::Start, TouchPhase::End] {
        touch(&mut ctx, phase, 55., 240.);
        render(&mut desk, &mut ctx, &mut screen, true);
    }
    assert_eq!(desk.tasks[0].app, APPS[16]);
}

#[test]
fn foreground_drag_keeps_capture_until_release() {
    let mut desk = Desktop::new(None);
    desk.store.data.reduce = true;
    desk.open(App::Files);
    desk.open(App::Calc);
    let mut ctx = Context::default();
    let mut pixels = Pixmap::new(1120, 720).unwrap();
    render(&mut desk, &mut ctx, &mut pixels, false);
    let b = desk.front_bounds().unwrap();
    let (x, y) = (b.cx(), b.y + 21.);
    touch(&mut ctx, TouchPhase::Start, x, y);
    render(&mut desk, &mut ctx, &mut pixels, false);
    assert!(desk.backdrop.is_some());
    for i in 1..=5 {
        touch(
            &mut ctx,
            TouchPhase::Move,
            x - 10. * i as f32,
            y + 3. * i as f32,
        );
        render(&mut desk, &mut ctx, &mut pixels, false);
        let current = desk.front_bounds().unwrap();
        assert!((current.x - (b.x - 10. * i as f32)).abs() < 0.1);
        assert!(desk.backdrop.is_some());
    }
    touch(&mut ctx, TouchPhase::End, x - 50., y + 15.);
    render(&mut desk, &mut ctx, &mut pixels, false);
    assert!(desk.backdrop.is_none());
}
#[test]
fn sparse_pointer_events_advance_between_samples_and_settle() {
    let mut motion = DragMotion::default();
    let t = Instant::now();
    let area = r(0., 0., 300., 240.);
    let goal = r(100., 0., 300., 240.);
    motion.sample(t, area, area, true);
    let mut prev = 0.;
    for i in 0..4 {
        let next = motion.sample(
            t + Duration::from_millis(33) + Duration::from_micros(i * 8333),
            area,
            goal,
            i == 0,
        );
        assert!(next.x > prev && next.x <= 100.);
        prev = next.x;
    }
    assert_eq!(prev, 100.);
    assert!(motion.segment.is_none());
}
#[test]
fn recipient_and_message_are_local_and_independent() {
    let mut desk = Desktop::new(None);
    desk.open(App::Mail);
    desk.open(App::Messages);
    for (action, value) in [
        (Action::Recipient(1), "example@example.org"),
        (Action::Edit(1), "正文"),
    ] {
        desk.act(action);
        assert_eq!(desk.take_intent().as_deref(), Some("edit:"));
        desk.finish_edit(value)
    }
    let first = &desk.tasks[0].state;
    assert_eq!(first.recipient, "example@example.org");
    assert_eq!(first.text, "正文");
    assert_eq!(desk.tasks[1].state.recipient, "");
    let doc = desk
        .store
        .data
        .add(Kind::Mail, "example@example.org\n邮件\n正文".into());
    let draft = State::new(App::Mail, doc, &desk.store.data);
    assert_eq!(draft.recipient, "example@example.org");
    assert_eq!(draft.text, "邮件\n正文");
    assert_eq!(desk.take_intent(), None);
}

use luma_retained::*;
use luma_ui::{inspector::ActionRow, MotionMode};
use parking_lot::Mutex;
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

#[test]
fn action_groups_give_peers_equal_width_and_keep_fields_flexible() {
    for count in 1..=3 {
        for w in 0..512 {
            let r = ActionRow::balanced(w as f32, count);
            for cell in &r.slots[..count] {
                assert!((cell.w - r.slots[0].w).abs() < 0.001);
                assert!(cell.right() <= w as f32 + 0.001 && cell.bottom() <= r.height);
            }
            assert!(r.slots[..count]
                .windows(2)
                .all(|p| p[0].right() <= p[1].x || p[0].bottom() <= p[1].y));
        }
    }
    let edit = ActionRow::new(300., 2);
    assert!(edit.slots[0].w > edit.slots[1].w);
}

#[test]
fn one_tap_produces_one_handler_and_one_deferred_signal() {
    let calls = Arc::new(AtomicUsize::new(0));
    let mut tree = WidgetTree::new();
    let mut root = Panel::new();
    root.set_layout(Layout::new(0., 0., 300., 150.));
    let parent = root.id();
    tree.set_root(Box::new(root));
    let mut button = Button::new("Open");
    button.set_layout(Layout::new(40., 30., 120., 30.));
    let id = button.id();
    let handler = calls.clone();
    button.set_on_click(Box::new(move || {
        handler.fetch_add(1, Ordering::SeqCst);
    }));
    tree.add_widget(Box::new(button), parent);
    let handle = Arc::new(Mutex::new(tree));
    let mut dispatcher = EventDispatcher::new();
    dispatcher.set_widget_tree(handle.clone());
    for (t, kind) in [(10, EventType::TouchBegin), (55, EventType::TouchEnd)] {
        dispatcher.dispatch_event(
            &mut Event::new(kind, t).with_data(EventData::Touch(TouchData::new(60., 40., 1))),
        );
    }
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let signals = signals::take_pending_callbacks();
    assert!(
        matches!(signals.as_slice(),[signals::PendingCallback::ButtonClick {widget_id}] if *widget_id==id.id)
    );
    handle.try_lock().unwrap().remove_widget(id);
    assert!(signals::take_pending_callbacks().is_empty());
}

#[test]
fn interaction_samples_one_frame_clock_and_can_disable_motion() {
    let mut tree = WidgetTree::new();
    let mut button = Button::new("Action");
    button.set_state(WidgetState::Hovered);
    tree.set_root(Box::new(button));
    let atlas = FontAtlas::new();
    let now = Instant::now();
    let face = |tree: &mut WidgetTree, ms| {
        let data = tree.render_at(&atlas, now + Duration::from_millis(ms));
        let DrawCommand::Rect { fill_color, .. } = &data[0].draw_commands[0] else {
            panic!()
        };
        theme::pack_rgba(*fill_color)
    };
    let start = face(&mut tree, 0);
    assert!(tree.needs_redraw());
    let half = face(&mut tree, 50);
    assert_ne!(start, half);
    assert_eq!(half, face(&mut tree, 50));
    assert_eq!(
        face(&mut tree, 1000),
        theme::pack_rgba(theme::colors().button_primary_hover)
    );
    assert!(!tree.needs_redraw());
    tree.motion_mode = MotionMode::Reduced;
    let root = tree.root().unwrap();
    tree.get_widget_mut(root)
        .unwrap()
        .set_state(WidgetState::Normal);
    assert_eq!(face(&mut tree, 1001), start);
    assert!(!tree.needs_redraw());
}

#[test]
fn pixel_art_spans_are_rebuilt_when_the_thumbnail_changes() {
    let mut grid = GridView::new();
    grid.set_layout(Layout::new(0., 0., 200., 200.));
    grid.add_item("tile".into(), 1);
    let mut spans = |color: &str| {
        grid.set_item_thumbnail(0, Some(format!("pixels:{}", color.repeat(64))));
        let mut canvas = Canvas::new();
        grid.draw(&mut canvas);
        canvas.get_commands().iter().filter(|cmd| matches!(cmd,DrawCommand::Rect {fill_color,..} if theme::pack_rgba(*fill_color)>>8 == 0x12f3a1)).count()
    };
    assert_eq!(spans("12f3a1"), 8);
    assert_eq!(spans("00f314"), 0);
}

#[test]
fn command_row_reserves_space_for_the_shortcut() {
    let mut button = Button::new("保存当前工程\tCtrl+S");
    button.set_layout(Layout::new(0., 0., 180., 32.));
    let mut canvas = Canvas::new();
    button.draw(&mut canvas);
    let parts: Vec<_> = canvas
        .get_commands()
        .iter()
        .filter_map(|cmd| match cmd {
            DrawCommand::Text {
                bounds,
                width,
                text,
                ..
            } => Some((bounds.x, *width, text.as_slice())),
            _ => None,
        })
        .collect();
    assert_eq!(parts.len(), 2);
    assert!(parts[0].0 + parts[0].1 <= parts[1].0);
    assert_eq!(parts[1].2, b"Ctrl+S");
}

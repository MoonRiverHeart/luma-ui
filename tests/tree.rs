use luma_ui::{
    Context, Event, Pixmap, Rect,
    tree::{Tree, TreeAction},
};

#[test]
fn topology_and_marks_survive_collapse_but_not_removal() {
    let mut tree = Tree::default();
    assert!(!tree.insert("ghost", Some("missing")));
    assert!(tree.insert("root", None));
    assert!(!tree.insert("root", Some("root")));
    assert!(tree.insert("folder", Some("root")));
    assert!(tree.insert("file", Some("folder")));
    assert!(tree.insert("other", None));
    assert_eq!(tree.parent("file"), Some("folder"));
    assert_eq!(tree.depth("file"), Some(2));
    assert_eq!(tree.roots(), &["root", "other"]);
    assert_eq!(tree.visible(), &[("root", 0), ("other", 0)]);
    tree.set_expanded("folder", true);
    assert_eq!(
        tree.activate("root", true),
        Some(TreeAction::Toggled("root", true))
    );
    assert_eq!(
        tree.visible(),
        &[("root", 0), ("folder", 1), ("file", 2), ("other", 0)]
    );
    assert_eq!(
        tree.range("other", "folder"),
        &[("folder", 1), ("file", 2), ("other", 0)]
    );
    assert_eq!(tree.range("folder", "folder"), &[("folder", 1)]);
    tree.set_expanded("folder", false);
    assert_eq!(
        tree.range("folder", "other"),
        &[("folder", 1), ("other", 0)]
    );
    assert!(tree.range("file", "other").is_empty());
    tree.set_expanded("folder", true);
    // 叶节点的图标区域也允许选择，按需加载的空目录可以先展开。
    assert_eq!(
        tree.activate("file", true),
        Some(TreeAction::Selected("file"))
    );
    tree.set_branch("other", true);
    assert_eq!(
        tree.activate("other", true),
        Some(TreeAction::Toggled("other", true))
    );
    tree.set_marked("other", true);
    tree.set_expanded("root", false);
    tree.set_selected(Some("missing"));
    assert_eq!(tree.selected(), Some("file"));
    assert!(tree.is_marked("file"));
    assert_eq!(tree.remove("folder"), vec!["folder", "file"]);
    assert!(!tree.is_branch("root"));
    assert!(tree.range("root", "folder").is_empty());
    assert!(!tree.contains("file"));
    assert_eq!(tree.selected(), None);
    assert!(tree.is_marked("other"));
    assert!(!tree.is_marked("file"));
    tree.set_selected(None);
    assert!(!tree.is_marked("other"));
}

#[test]
fn deep_branches_have_bounded_rows_and_iterative_removal() {
    let mut tree = Tree::default();
    for id in 0usize..10_000 {
        tree.insert(id, id.checked_sub(1));
        tree.set_expanded(id, true);
    }
    tree.scroll_by(100_000);
    let area = Rect::new(10., 20., 100., 48.);
    let layout = tree.layout(area, |r, _, total, cap| {
        assert_eq!(r.right() + 4., area.right());
        assert_eq!((total, cap), (10_000, 2));
    });
    assert!(layout.scrollable);
    assert_eq!(layout.width, 88.);
    assert_eq!(layout.rows.len(), 2);
    assert_eq!(layout.rows[0].id, 9998);
    assert_eq!(layout.rows[1].depth, 9999);
    for row in layout.rows {
        assert!(row.rect.x >= area.x);
        assert!(row.rect.w >= 40.);
        assert!(row.rect.right() <= area.right() - 12.);
        assert!(row.rect.bottom() <= area.bottom());
    }
    tree.set_expanded(0, false);
    let layout = tree.layout(area, |_, _, _, _| panic!("折叠后无需滚动"));
    assert_eq!(layout.rows[0].rect, Rect::new(10., 20., 100., 24.));
    assert_eq!(tree.remove(0).len(), 10_000);
    assert!(tree.visible().is_empty());
}

#[test]
fn standard_ui_expands_scrolls_and_selects_by_stable_key() {
    let mut ctx = Context::default();
    let mut pix = Pixmap::new(200, 128).unwrap();
    let area = Rect::new(10., 20., 180., 48.);
    let mut tree = Tree::default();
    tree.insert(0, None);
    for id in 1..=7 {
        tree.insert(id, Some(0));
    }
    let mut draw = |events: &[Event]| {
        for event in events {
            ctx.event(event.clone());
        }
        let mut action = None;
        ctx.render(&mut pix, 1., |ui| {
            action = ui.tree(area, &mut tree, |id| format!("Node {id}"));
        });
        action
    };
    assert_eq!(draw(&[]), None);
    assert_eq!(
        draw(&[Event::Move(18., 30.), Event::Down, Event::Up]),
        Some(TreeAction::Toggled(0, true))
    );
    assert_eq!(draw(&[]), None);
    assert_eq!(draw(&[Event::Move(72., 56.), Event::Scroll(-1.)]), None);
    assert_eq!(
        draw(&[Event::Down, Event::Up]),
        Some(TreeAction::Selected(4))
    );
    assert_eq!(tree.selected(), Some(4));
}

#[test]
fn decorated_rows_keep_text_clear_of_icons_badges_and_scrollbars() {
    use luma_ui::{
        Theme,
        controls::ControlPainter,
        tree::{ICON_SPACE, TreeIcon},
    };

    #[derive(Default)]
    struct Paint(Vec<u32>);
    impl ControlPainter for Paint {
        fn rounded(&mut self, _: Rect, _: f32, _: u32) {}
        fn line(&mut self, _: &[(f32, f32)], _: f32, color: u32) {
            self.0.push(color);
        }
    }

    let mut tree = Tree::default();
    tree.insert(0, None);
    tree.insert(1, Some(0));
    tree.set_expanded(0, true);
    tree.set_selected(Some(0));
    let icon = TreeIcon {
        segments: &[(0., 0., 1., 1.)],
        color: 0x112233,
    };
    for (width, show_icon, show_badge) in [
        (244., true, true),
        (120., true, false),
        (84., false, false),
        (15., false, false),
    ] {
        let bounds = Rect::new(8., 16., width, 24.);
        let row = tree.layout(bounds, |_, _, _, _| {}).rows[0];
        let mut p = Paint::default();
        let plain = row.paint(&mut p, Theme::DARK, false, false);
        let content = row.paint_content(&mut p, Theme::DARK, false, false, Some(icon), 20.);
        assert_eq!(content.badge.is_some(), show_badge);
        assert_eq!(p.0.contains(&icon.color), show_icon);
        assert_eq!(
            content.label.x - plain.x,
            if show_icon { ICON_SPACE } else { 0. }
        );
        assert!(content.label.w >= 0.);
        assert!(content.label.right() <= row.rect.right());
        if let Some(badge) = content.badge {
            assert!(content.label.right() < badge.x);
            assert!(badge.right() < bounds.right() - 12.);
        }
    }
}

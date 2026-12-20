use super::*;
use luma_ui::{Context, Event, Key};
use std::env;
use std::{fs, time::Duration};

struct Workspace(PathBuf);

impl Workspace {
    fn new() -> Self {
        let path = env::temp_dir().join(format!("luma-agent-{}", Session::new(false).id));
        fs::create_dir(&path).unwrap();
        fs::write(path.join("README.md"), "# Luma UI\n用 Rust 写的 UI\n").unwrap();
        Self(path)
    }
    fn app(&self) -> App {
        App::with_store(self.0.clone(), Store(self.0.join(".memory")))
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn finish(app: &mut App) {
    let start = Instant::now();
    while app.job.is_some() {
        assert!(start.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(2));
        app.poll();
    }
}

#[test]
fn one_off_tasks_and_cancellation_leave_no_context() {
    let root = Workspace::new();
    let mut app = root.app();
    app.draft = "概览项目结构".into();
    app.start().unwrap();
    finish(&mut app);
    assert!(app.current().turns[0].answer.contains("Luma UI"));
    assert!(!app.store.0.exists());
    app.open(None, true);
    app.draft = "读取 README.md".into();
    app.start().unwrap();
    app.job.as_ref().unwrap().cancel();
    finish(&mut app);
    assert!(app.current().turns[0].cancelled);
    assert!(!app.store.0.exists());
}

#[test]
fn chat_recovers_pins_summary_and_subsequent_external_edits() {
    let root = Workspace::new();
    let mut app = root.app();
    app.open(None, true);
    app.view.note = "使用 Rust".to_owned();
    app.save_note().unwrap();
    app.draft = "读取 README.md".into();
    app.start().unwrap();
    finish(&mut app);
    let id = app.current().id;
    assert!(app.document.contains("使用 Rust") && app.document.contains("README.md"));
    drop(app);
    let mut app = root.app();
    app.open(Some(1), true);
    assert_eq!(app.current().id, id);
    assert_eq!(app.current().turns.len(), 1);
    let path = app.store.path(id);
    fs::write(&path, add_note(&app.document, "用中文")).unwrap();
    assert!(app.store.write_doc(id, &app.document, "覆盖").is_err());
    app.draft = "查看记忆".into();
    app.start().unwrap();
    finish(&mut app);
    assert!(app.current().turns[1].answer.contains("用中文"));
    let prompt = app
        .current()
        .prompt(Engine::Models([true; 3]), "继续", &app.document);
    assert!(!prompt.contains("用 Rust 写的 UI"));
    assert!(
        prompt.contains("使用 Rust")
            && prompt.contains("用中文")
            && prompt.contains("读取 README.md")
    );
    app.open(None, true);
    assert!(app.document.is_empty());
    assert!(
        !app.current()
            .prompt(Engine::Codex, "继续", &app.document)
            .contains("使用 Rust")
    );
}

#[test]
fn generated_summary_replaces_only_the_automatic_section() {
    let (answer, summary) = split_answer("已更新\n\n<luma-memory>新的决定</luma-memory>\n");
    assert_eq!(answer, "已更新");
    let doc = add_note("", "固定要点 A");
    let doc = update_doc(&doc, &Turn::default(), Some("旧的决定"));
    let doc = update_doc(&doc, &Turn::default(), summary);
    assert!(doc.contains("固定要点 A") && doc.contains("新的决定") && !doc.contains("旧的决定"));
    assert_eq!(split_answer("只有回答"), ("只有回答", None));
    assert!(split_answer("回答\n<luma-memory>未闭合").1.is_none());
}

#[test]
fn only_recent_successes_enter_model_context() {
    let mut session = Session::new(true);
    for i in 1..=8 {
        session.turns.push(Turn {
            engine: Engine::Codex,
            question: format!("问题{i}"),
            answer: "答复".into(),
            failed: i == 7,
            cancelled: i == 8,
            ..Default::default()
        });
    }
    let p = session.prompt(Engine::Codex, "本轮", "文档");
    for i in 1..=8 {
        assert_eq!(p.contains(&format!("问题{i}")), (2..=6).contains(&i));
    }
    assert_eq!(session.prompt(Engine::Local, "本轮", "文档"), "本轮");
    session.chat = false;
    assert_eq!(
        session.prompt(Engine::Models([true; 3]), "本轮", "文档"),
        "本轮"
    );
}

#[test]
fn clicks_select_a_team_then_enter_runs_a_local_task_and_expands_its_trace() {
    let root = Workspace::new();
    let mut app = root.app();
    let mut ctx = Context::default();
    let mut pic = Pixmap::new(SIZE[0], SIZE[1]).unwrap();
    let mut render = |app: &mut App, events: Vec<Event>| {
        for e in events {
            ctx.event(e);
        }
        ctx.render(&mut pic, 1., |ui| app.show(ui));
    };
    let click = |x, y| vec![Event::Move(x, y), Event::Down, Event::Up];
    render(&mut app, vec![]);
    for y in [318., 361., 404.] {
        render(&mut app, click(80., y));
    }
    assert_eq!(app.engine, Engine::Models([true; 3]));
    render(&mut app, click(75., 190.));
    assert_eq!(app.engine, Engine::Local);
    let mut edit = click(438., 451.);
    edit.extend([Event::Text("读取 README.md".into()), Event::Key(Key::Enter)]);
    render(&mut app, edit);
    finish(&mut app);
    render(&mut app, vec![]);
    assert_eq!(app.current().turns.len(), 1);
    assert!(app.current().turns[0].answer.contains("Luma UI"));
    render(&mut app, click(440., 150.));
    assert_eq!(app.view.expanded, Some(0));
    render(&mut app, vec![]);
    render(&mut app, click(419., 33.));
    assert!(app.chat());
    render(&mut app, vec![]);
    render(&mut app, click(883., 33.));
    assert!(app.view.page == Page::Document);
    render(&mut app, vec![]);
    let mut edit = click(442., 225.);
    edit.extend([Event::Text("记住这条".into()), Event::Key(Key::Enter)]);
    render(&mut app, edit);
    assert!(app.document.contains("记住这条"));
    render(&mut app, vec![]);
    render(&mut app, click(378., 385.));
    assert_eq!(app.view.note, "- 记住这条");
    render(&mut app, vec![]);
    app.view.note = "- 修改后的要点".into();
    render(&mut app, click(878., 224.));
    assert!(app.document.contains("修改后的要点") && !app.document.contains("记住这条"));
}

#[test]
fn stale_windows_and_invalid_transcripts_do_not_discard_other_chats() {
    let root = Workspace::new();
    let mut a = root.app();
    a.open(None, true);
    a.view.note = "一直保留".into();
    a.save_note().unwrap();
    let mut b = root.app();
    b.open(Some(1), true);
    for query in ["读取 ../outside", "统计代码行数"] {
        a.draft = query.into();
        a.start().unwrap();
        finish(&mut a);
    }
    b.draft = "读取 README.md".into();
    assert!(b.start().is_err());
    assert!(b.store.save(&mut b.sessions[0]).is_err());
    fs::write(a.store.0.join("1.json"), "broken").unwrap();
    let restored = root.app();
    assert!(restored.message.contains("1.json"));
    assert_eq!(restored.sessions.len(), 2);
    assert_eq!(restored.sessions[1].turns.len(), 1);
    assert_eq!(restored.sessions[1].turns[0].question, "统计代码行数");
}

#[test]
fn a_pending_stop_click_cannot_submit_the_next_draft() {
    let root = Workspace::new();
    let mut app = root.app();
    let mut ctx = Context::default();
    let mut pic = Pixmap::new(SIZE[0], SIZE[1]).unwrap();
    app.sessions[0].turns.push(Turn::default());
    let (tx, rx) = mpsc::channel();
    app.job = Some(Job {
        started: Instant::now(),
        approval: None,
        stop: Arc::default(),
        steps: mpsc::channel().1,
        handle: Some(thread::spawn(move || {
            rx.recv().unwrap();
            Ok("完成".into())
        })),
    });
    app.draft = "还没写完".into();
    ctx.render(&mut pic, 1., |ui| app.show(ui));
    for event in [Event::Move(973., 675.), Event::Down, Event::Up] {
        ctx.event(event);
    }
    tx.send(()).unwrap();
    while !app
        .job
        .as_ref()
        .unwrap()
        .handle
        .as_ref()
        .unwrap()
        .is_finished()
    {
        thread::yield_now();
    }
    ctx.render(&mut pic, 1., |ui| app.show(ui));
    assert!(app.job.is_none());
    assert_eq!(app.current().turns.len(), 1);
    assert_eq!(app.draft, "还没写完");
}

#[test]
fn the_team_inspector_shows_both_directions_and_lead_is_selectable() {
    let root = Workspace::new();
    let mut app = root.app();
    let mut ctx = Context::default();
    let mut pic = Pixmap::new(SIZE[0], SIZE[1]).unwrap();
    let mut frame = |app: &mut App, click: Option<(f32, f32)>| {
        if let Some((x, y)) = click {
            for e in [Event::Move(x, y), Event::Down, Event::Up] {
                ctx.event(e);
            }
        }
        ctx.render(&mut pic, 1., |ui| app.show(ui));
    };
    app.engine = Engine::Models([true; 3]);
    app.view.page = Page::Models;
    frame(&mut app, None);
    frame(&mut app, Some((987., 499.)));
    assert_eq!(app.engine.lead(app.lead), 2);
    app.view.page = Page::Main;
    let turn = Turn {
        engine: app.engine,
        lead: app.lead,
        question: "请设计索引".into(),
        answer: "已完成".into(),
        steps: vec![
            ("DeepSeek → Gemini · 分派".into(), "工程师\n设计索引".into()),
            ("OpenAI → Gemini · 退回".into(), "补充验证".into()),
            ("Gemini → DeepSeek · 修订稿".into(), "已修订".into()),
        ],
        ..Default::default()
    };
    assert_eq!(
        team::member_status(&turn.steps, "Gemini", false),
        ("工程师", "已修订")
    );
    app.sessions[0].turns.push(turn);
    frame(&mut app, None);
    frame(&mut app, Some((862., 193.)));
    assert_eq!(app.view.member, Some(1));
    assert_eq!(app.view.expanded, Some(0));
    frame(&mut app, None);
    frame(&mut app, Some((862., 193.)));
    assert_eq!(app.view.expanded, None);
}

#[test]
fn profiles_survive_restart_and_are_isolated_by_model_and_workspace() {
    let a = Workspace::new();
    let b = Workspace::new();
    let mut first = a.app();
    let mut stale = a.app();
    first.view.profiles = session::Identity::examples();
    first.save_profiles().unwrap();
    let expected = first.identities.clone();
    assert_eq!(expected, a.app().identities);
    assert_eq!(b.app().identities, Identities::default());
    assert!(stale.save_profiles().is_err());
    let mut keys = first.model_keys.clone();
    keys[1].push_str("-other");
    let other = first.store.identities(&keys).unwrap();
    assert_eq!(other[1], session::Identity::default());
    assert_eq!(other[2], expected[2]);
    first.view.profiles[1].role = "文".repeat(25);
    assert!(first.save_profiles().is_err());
    assert_eq!(a.app().identities, expected);
    first.view.profiles[1] = session::Identity::default();
    first.save_profiles().unwrap();
    assert_eq!(a.app().identities, other);
}

#[test]
fn old_conversations_default_to_automatic_roles() {
    let json = r#"{"engine":"Local","question":"hi","answer":"ok","steps":[],"elapsed_ms":0,"failed":false,"cancelled":false}"#;
    let turn: Turn = serde_json::from_str(json).unwrap();
    assert!(turn.roles.iter().all(String::is_empty));
}

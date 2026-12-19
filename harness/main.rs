//! Luma Agent. Run with cargo run --features agent-harness --bin agent-harness.
mod cloud;
mod codex;
mod icons;
mod local;
mod scene;
mod session;
mod team;
#[cfg(test)]
mod tests;
mod view;

use luma_ui::{Context, Pixmap, Window};
use session::{Engine, Identities, Session, Store, Turn, add_note, split_answer, update_doc};
use std::{
    env,
    error::Error,
    io,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::Instant,
};

const SIZE: [u32; 2] = [1120, 748];
const MIN: [u32; 2] = [852, 624];

fn main() -> Result<(), Box<dyn Error>> {
    let mut root = env::current_dir()?;
    let mut snapshot = None;
    let mut dark = false;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--snapshot") => snapshot = Some(args.next().ok_or("请提供 PNG 文件名")?),
            Some("--dark") => dark = true,
            Some("--workspace") => root = args.next().ok_or("请提供工作区路径")?.into(),
            _ => {
                return Err(
                    "用法：agent-harness [--workspace 目录] [--dark] [--snapshot 文件.png]".into(),
                );
            }
        }
    }
    let mut app = App::new(root)?;
    app.dark = dark;
    if let Some(path) = snapshot {
        let mut image = Pixmap::new(SIZE[0], SIZE[1]).unwrap();
        Context::default().render(&mut image, 1., |ui| app.show(ui));
        image.save_png(path)?;
        return Ok(());
    }
    Window::new("Luma Agent", SIZE)
        .with_style_switch()
        .min_size(MIN)
        .run(move |ui| app.show(ui))
}

struct Job {
    started: Instant,
    approval: Option<mpsc::Sender<()>>,
    stop: Arc<AtomicBool>,
    steps: mpsc::Receiver<(String, String)>,
    handle: Option<JoinHandle<Result<String, String>>>,
}

impl Job {
    fn start(
        root: PathBuf,
        engine: Engine,
        lead: usize,
        identities: Identities,
        prompt: String,
        document: Option<String>,
        confirm: bool,
    ) -> io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let (tx, steps) = mpsc::channel();
        let approval = confirm.then(mpsc::channel);
        let (sender, receiver) = approval.unzip();
        let handle = thread::Builder::new().name("agent".into()).spawn(move || {
            let mut report = |title: &str, detail: &str| {
                let _ = tx.send((title.to_owned(), detail.to_owned()));
            };
            match engine {
                Engine::Local if document.is_some() && prompt == "查看记忆" => {
                    report("读取上下文", "当前会话的 Markdown 文档");
                    let document = document.unwrap_or_default();
                    Ok(if document.is_empty() {
                        "还没有保存要点。".into()
                    } else {
                        document
                    })
                }
                Engine::Local => local::run(&root, &prompt, &flag, &mut report),
                Engine::Codex => codex::run(&root, &prompt, &flag, &mut report),
                Engine::Models(team) => cloud::run(
                    team,
                    lead,
                    identities,
                    &prompt,
                    &flag,
                    &mut report,
                    receiver.as_ref(),
                ),
            }
        })?;
        Ok(Self {
            started: Instant::now(),
            approval: sender,
            stop,
            steps,
            handle: Some(handle),
        })
    }

    fn cancel(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            self.cancel();
            let _ = handle.join();
        }
    }
}

#[derive(Default, PartialEq, Clone, Copy)]
enum Page {
    #[default]
    Main,
    Document,
    Models,
}

#[derive(Default)]
struct View {
    mono: luma_ui::rich::Mono,
    page: Page,
    first: usize,
    expanded: Option<usize>,
    member: Option<usize>,
    selection: luma_ui::rich::Selection,
    profiles: Identities,
    board: bool,
    board_top: usize,
    board_tab: usize,
    confirm: bool,
    searching: bool,
    search: String,
    history_top: usize,
    note: String,
    editing: Option<std::ops::Range<usize>>,
    clipboard: Option<arboard::Clipboard>,
}

struct App {
    root: PathBuf,
    store: Store,
    sessions: Vec<Session>, // active session first
    engine: Engine,
    lead: usize,
    model_keys: [String; 3],
    identities: Identities,
    draft: String,
    document: String,
    job: Option<Job>,
    view: View,
    message: String,
    dark: bool,
}

impl App {
    fn new(root: PathBuf) -> io::Result<Self> {
        let root = root.canonicalize()?;
        if !root.is_dir() {
            return Err(io::Error::other("请指定工作区文件夹"));
        }
        let store = Store::workspace(&root)?;
        Ok(Self::with_store(root, store))
    }

    fn with_store(root: PathBuf, store: Store) -> Self {
        let mut sessions = vec![Session::new(false)];
        let mut message = String::new();
        match store.load(&mut message) {
            Ok(history) => sessions.extend(history),
            Err(e) => message = format!("读取会话记录失败，{e}"),
        }
        let model_keys = cloud::providers().map(|p| format!("{}/{}", p.name, p.model));
        let identities = store.identities(&model_keys).unwrap_or_else(|e| {
            message = format!("读取身份配置失败，{e}");
            Identities::default()
        });
        let view = View {
            profiles: identities.clone(),
            ..Default::default()
        };
        Self {
            root,
            store,
            sessions,
            engine: Engine::Local,
            lead: 0,
            model_keys,
            identities,
            draft: String::new(),
            document: String::new(),
            job: None,
            view,
            message,
            dark: false,
        }
    }

    fn current(&self) -> &Session {
        &self.sessions[0]
    }

    fn save_profiles(&mut self) -> io::Result<()> {
        self.identities = self.store.save_identities(
            &self.model_keys,
            &self.identities,
            self.view.profiles.clone(),
        )?;
        self.view.profiles.clone_from(&self.identities);
        self.message = "已保存到当前工作区，下一轮生效".into();
        Ok(())
    }

    fn chat(&self) -> bool {
        self.current().chat
    }

    fn awaiting_approval(&self) -> bool {
        self.job
            .as_ref()
            .is_some_and(|j| j.approval.is_some() && !j.stop.load(Ordering::Relaxed))
            && self
                .current()
                .turns
                .last()
                .and_then(|t| t.steps.last())
                .is_some_and(|(s, _)| s == "等待确认")
    }

    fn open(&mut self, index: Option<usize>, chat: bool) {
        if self.job.is_some() {
            return;
        }
        if index == Some(0) {
            self.view.page = Page::Main;
            return;
        }
        let session = match index {
            Some(i) => self.sessions.remove(i),
            None => Session::new(chat),
        };
        if self
            .sessions
            .first()
            .is_some_and(|s| s.turns.is_empty() && self.document.is_empty())
        {
            self.sessions.remove(0);
        }
        self.sessions.insert(0, session);
        self.view.page = Page::Main;
        self.view.history_top = 0;
        self.view.board = false;
        self.view.search.clear();
        self.view.searching = false;
        self.view.expanded = None;
        self.view.member = None;
        self.view.selection.clear();
        self.view.first = usize::MAX;
        self.view.note.clear();
        self.draft.clear();
        self.message.clear();
        self.document.clear();
        if self.chat()
            && let Err(e) = self.reload()
        {
            self.message = e.to_string();
        }
    }

    fn reload(&mut self) -> io::Result<()> {
        self.document = self.store.document(self.current().id)?;
        self.view.editing = None;
        self.view.note.clear();
        Ok(())
    }

    fn save_note(&mut self) -> io::Result<()> {
        if self.view.note.trim().is_empty() && self.view.editing.is_none() {
            return Ok(());
        }
        let next = if let Some(mut range) = self.view.editing.clone() {
            let mut text = self.document.clone();
            let value = self.view.note.trim();
            if value.is_empty() && text[range.end..].starts_with('\n') {
                range.end += 1;
            }
            text.replace_range(range, value);
            text
        } else {
            add_note(&self.document, &self.view.note)
        };
        if self.current().turns.iter().all(|t| t.failed || t.cancelled) {
            self.store.save(&mut self.sessions[0])?;
        }
        self.store
            .write_doc(self.current().id, &self.document, &next)?;
        self.document = next;
        self.view.editing = None;
        self.view.note.clear();
        self.view.first = 0;
        self.message = "已保存到当前会话的 Markdown 文档".into();
        Ok(())
    }

    fn start(&mut self) -> io::Result<()> {
        if self.job.is_some() || self.draft.trim().is_empty() {
            return Ok(());
        }
        if self.chat() {
            self.store.check_revision(self.current())?;
            self.reload()?;
        }
        let question = self.draft.trim().to_owned();
        let engine = self.engine;
        let prompt = self.current().prompt(engine, &question, &self.document);
        let lead = self.engine.lead(self.lead);
        let selected = engine.models();
        let identities: Identities = std::array::from_fn(|i| {
            if selected[i] {
                self.identities[i].clone()
            } else {
                Default::default()
            }
        });
        let roles = identities.each_ref().map(|id| id.role.clone());
        let job = Job::start(
            self.root.clone(),
            engine,
            lead,
            identities,
            prompt,
            self.chat().then(|| self.document.clone()),
            engine.is_team() && self.view.confirm,
        )?;
        self.sessions[0].turns.push(Turn {
            engine,
            lead,
            roles,
            question,
            ..Default::default()
        });
        self.job = Some(job);
        self.view.board &= engine.is_team();
        self.view.board_tab = 0;
        self.view.board_top = 0;
        self.draft.clear();
        self.message.clear();
        self.view.expanded = None;
        self.view.member = None;
        self.view.selection.clear();
        self.view.first = usize::MAX;
        Ok(())
    }

    fn poll(&mut self) {
        let Some(job) = &mut self.job else { return };
        let turn = self.sessions[0].turns.last_mut().unwrap();
        turn.elapsed_ms = job.started.elapsed().as_millis() as u64;
        for step in job.steps.try_iter() {
            if step.0 == "等待确认" {
                self.view.board = true;
                self.view.board_tab = 0;
                self.view.board_top = 0;
            }
            turn.steps.push(step);
        }
        if !job.handle.as_ref().unwrap().is_finished() {
            return;
        }
        let result = job
            .handle
            .take()
            .unwrap()
            .join()
            .unwrap_or_else(|_| Err("后台任务异常退出".into()));
        turn.steps.extend(job.steps.try_iter());
        turn.cancelled = job.stop.load(Ordering::Relaxed);
        self.job = None;
        self.view.first = usize::MAX;
        if turn.cancelled {
            turn.answer = "已停止运行".into();
            return;
        }
        let answer = match result {
            Err(e) => {
                turn.failed = true;
                turn.answer = e;
                return;
            }
            Ok(s) => s,
        };
        if !self.sessions[0].chat {
            self.sessions[0].turns.last_mut().unwrap().answer = answer;
            return;
        }
        let turn = self.sessions[0].turns.last_mut().unwrap();
        let (answer, summary) = if turn.engine == Engine::Local {
            (answer.as_str(), None)
        } else {
            split_answer(&answer)
        };
        turn.answer = answer.to_owned();
        let read_only = turn.engine == Engine::Local && turn.question == "查看记忆";
        let next = update_doc(&self.document, turn, summary);
        if let Err(e) = self.store.save(&mut self.sessions[0]) {
            self.message = format!("会话保存失败，{e}");
        } else if !read_only {
            match self
                .store
                .write_doc(self.current().id, &self.document, &next)
            {
                Ok(()) => self.document = next,
                Err(e) => self.message = format!("上下文未更新，{e}"),
            }
        }
    }

    fn copy(&mut self, value: String) {
        if self.view.clipboard.is_none() {
            self.view.clipboard = arboard::Clipboard::new().ok();
        }
        self.message = if self
            .view
            .clipboard
            .as_mut()
            .is_some_and(|c| c.set_text(value).is_ok())
        {
            "已复制到剪贴板"
        } else {
            "无法访问剪贴板"
        }
        .into();
    }
}

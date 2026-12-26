#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#[allow(dead_code)]
mod mpv;
#[path = "../demo/shell/mod.rs"]
mod shell;
use luma_ui::{Pixmap, Ui, Window, WindowApp};
use luma_video::{PlaybackState, PlayerCommand};
use shell::{APPS, Desktop};
use std::{
    env,
    error::Error,
    path::PathBuf,
    sync::mpsc::{self, Receiver},
};

struct Host {
    desk: Desktop,
    probe: Option<DragProbe>,
    incoming: Option<Receiver<Result<Pixmap, String>>>,
}
impl WindowApp for Host {
    fn before_frame(&mut self, ctx: &mut luma_ui::Context) {
        if let Some(probe) = &self.probe {
            probe.input(ctx)
        }
        ctx.set_frame_interval(Some(std::time::Duration::from_nanos(8_200_000)));
    }
    fn overlay(&mut self, ui: &mut Ui) {
        ui.paint.rounded_frame(ui.bounds(), 24., 0x0d1425);
    }
    fn presented(&mut self, timing: luma_ui::FrameTiming) -> std::ops::ControlFlow<()> {
        if let Some(probe) = &mut self.probe {
            return probe.report(timing);
        }
        std::ops::ControlFlow::Continue(())
    }
    fn overlay_toolbar(&self) -> bool {
        true
    }
    fn draw(&mut self, ui: &mut Ui) {
        if let Some(channel) = &self.incoming {
            match channel.try_recv() {
                Ok(Ok(image)) => {
                    self.incoming = None;
                    self.desk.import(image)
                }
                Ok(Err(msg)) => {
                    self.incoming = None;
                    self.desk.store.message = msg
                }
                Err(mpsc::TryRecvError::Disconnected) => self.incoming = None,
                Err(mpsc::TryRecvError::Empty) => {
                    ui.request_redraw_after(std::time::Duration::from_millis(120))
                }
            }
        }
        self.desk.show(ui, false);
        if let Some(probe) = &mut self.probe {
            let mut current = self.desk.front_bounds().unwrap();
            current.x = current.x.round();
            current.y = current.y.round();
            if (65..=304).contains(&probe.frames.len()) && probe.previous != Some(current) {
                probe.moved += 1
            }
            probe.previous = Some(current);
            ui.request_animation_frame()
        }
        ui.theme.text = 0xffffff;
        let request = self.desk.take_image_request();
        debug_assert!(self.desk.take_intent().is_none());
        let path = ui.dropped_files().first().cloned();
        if self.incoming.is_none() && (request != 0 || path.is_some()) {
            let (tx, rx) = mpsc::channel();
            self.incoming = Some(rx);
            std::thread::spawn(move || {
                let file = if request == 2 {
                    match capture() {
                        Ok(p) => Some(p),
                        Err(e) => {
                            let _ = tx.send(Err(e));
                            return;
                        }
                    }
                } else {
                    path.or_else(|| {
                        rfd::FileDialog::new()
                            .add_filter("图片", &["jpg", "jpeg", "png"])
                            .pick_file()
                    })
                };
                if let Some(file) = file {
                    let result = read_image(&file);
                    if request == 2 {
                        let _ = std::fs::remove_file(file);
                    }
                    let _ = tx.send(result.map_err(|_| "无法打开图片".into()));
                }
            });
            ui.request_redraw()
        }
    }
}
fn read_image(file: &std::path::Path) -> Result<Pixmap, Box<dyn Error>> {
    let mut reader = image::ImageReader::open(file)?.with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(96 << 20);
    reader.limits(limits);
    let mut raw = reader.decode()?;
    if raw.width().max(raw.height()) > 1920 {
        raw = raw.thumbnail(1920, 1920)
    }
    let raw = raw.to_rgba8();
    let mut img = Pixmap::new(raw.width(), raw.height()).ok_or("empty")?;
    for (dst, src) in img.pixels_mut().iter_mut().zip(raw.pixels()) {
        *dst = tiny_skia::ColorU8::from_rgba(src[0], src[1], src[2], src[3]).premultiply()
    }
    Ok(img)
}
fn capture() -> Result<PathBuf, String> {
    let out = env::temp_dir().join(format!(
        "luma-capture-{}-{}.jpg",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut command = std::process::Command::new("ffmpeg");
    command.args(["-nostdin", "-loglevel", "error", "-n"]);
    if cfg!(target_os = "macos") {
        command.args(["-f", "avfoundation", "-i", "0:none"]);
    } else if cfg!(windows) {
        let list = std::process::Command::new("ffmpeg")
            .args(["-list_devices", "true", "-f", "dshow", "-i", "dummy"])
            .output()
            .map_err(|_| "需要安装 FFmpeg")?;
        let name = String::from_utf8_lossy(&list.stderr)
            .lines()
            .find(|s| s.contains("(video)"))
            .and_then(|v| v.split('"').nth(1))
            .ok_or("没有找到摄像头")?
            .to_string();
        command.args(["-f", "dshow", "-i", &format!("video={name}")]);
    } else {
        command.args(["-f", "v4l2", "-i", "/dev/video0"]);
    }
    let mut child = command
        .args(["-frames:v", "1"])
        .arg(&out)
        .spawn()
        .map_err(|_| "拍照需要 FFmpeg 和摄像头")?;
    for _ in 0..100 {
        if let Ok(Some(status)) = child.try_wait() {
            return if status.success() {
                Ok(out)
            } else {
                Err("相机不可用，请检查设备和权限".into())
            };
        }
        std::thread::sleep(std::time::Duration::from_millis(100))
    }
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_file(out);
    Err("相机响应超时".into())
}
fn user_data() -> Option<PathBuf> {
    let base = env::var_os("LOCALAPPDATA")
        .or_else(|| env::var_os("XDG_DATA_HOME"))
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("HOME").map(|h| {
                PathBuf::from(h).join(if cfg!(target_os = "macos") {
                    "Library/Application Support"
                } else {
                    ".local/share"
                })
            })
        });
    base.map(|d| d.join("luma-desktop"))
}
fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let mut snapshot = None;
    let mut size = [1360, 850];
    let mut open = Vec::new();
    let mut split = false;
    let mut dark = false;
    let mut profile = false;
    let mut sparse = false;
    while let Some(s) = args.next() {
        match s.as_str() {
            "--snapshot" => snapshot = Some(args.next().ok_or("missing filename")?),
            "--size" => {
                let dims = args.next().ok_or("missing size")?;
                let (w, h) = dims.split_once('x').ok_or("WIDTHxHEIGHT")?;
                size = [w.parse()?, h.parse()?];
            }
            "--open" => {
                for name in args.next().ok_or("missing app")?.split(',') {
                    open.push(
                        *APPS
                            .iter()
                            .find(|a| a.id().eq_ignore_ascii_case(name) || a.name() == name)
                            .ok_or("unknown app")?,
                    )
                }
            }
            "--split" => split = true,
            "--dark" => dark = true,
            "--profile-drag" => profile = true,
            "--profile-sparse" => {
                profile = true;
                sparse = true
            }
            "--help" => {
                println!(
                    "desktop_app [--size 1280x800] [--open Files,Calc] [--split] [--dark] [--snapshot file.png] [--profile-drag | --profile-sparse]"
                );
                return Ok(());
            }
            _ => return Err("unknown option".into()),
        }
    }
    let mut desk = Desktop::new(if snapshot.is_some() || profile {
        None
    } else {
        user_data()
    });
    desk.store.player = Some(Local::pick);
    if dark {
        desk.store.data.dark = true
    }
    for app in open {
        desk.open(app)
    }
    if split {
        desk.split_last()
    }
    if profile {
        desk.open(shell::App::Files);
        desk.open(shell::App::Calc);
    }
    let mut host = Host {
        probe: profile.then(|| DragProbe {
            size,
            frames: Vec::new(),
            sparse,
            moved: 0,
            previous: None,
        }),
        desk,
        incoming: None,
    };
    let window = Window::new("Luma Desktop", size)
        .frameless()
        .min_size([320, 360])
        .with_icon(&Pixmap::decode_png(include_bytes!("../icons/desktop.png"))?);
    if let Some(name) = snapshot {
        host.desk.store.data.reduce = true;
        window.render_app_once(&mut host)?.save_png(name)?;
        host.desk.release_images();
        return Ok(());
    }
    window.run_app(host)
}

struct Local {
    decoder: mpv::Decoder,
    name: String,
    audio: bool,
}
impl Local {
    fn pick(audio: bool) -> Option<Box<dyn shell::Player>> {
        let ext: &[&str] = if audio {
            &["mp3", "flac", "m4a", "wav", "ogg"]
        } else {
            &["mp4", "webm", "mov", "mkv"]
        };
        let path = rfd::FileDialog::new().add_filter("媒体", ext).pick_file()?;
        if !path.is_file()
            || !path
                .extension()?
                .to_str()
                .is_some_and(|s| ext.iter().any(|x| x.eq_ignore_ascii_case(s)))
        {
            return None;
        }
        Some(Box::new(Self {
            name: path.file_name()?.to_string_lossy().into_owned(),
            audio,
            decoder: mpv::Decoder::start(path.to_str()?.to_owned(), [320, 180]),
        }))
    }
}
impl shell::Player for Local {
    fn title(&self) -> &str {
        &self.name
    }
    fn frame(&self) -> Option<&Pixmap> {
        self.decoder.frame.as_ref()
    }
    fn poll(&mut self, size: [u32; 2]) -> Result<Option<(f64, f64, PlaybackState)>, &'static str> {
        let (stamp, error) = self.decoder.poll(size, self.audio);
        error.map_or(Ok(stamp), Err)
    }
    fn command(&self, c: PlayerCommand) {
        self.decoder.command(c)
    }
}

struct DragProbe {
    sparse: bool,
    moved: usize,
    previous: Option<luma_ui::Rect>,
    size: [u32; 2],
    frames: Vec<luma_ui::FrameTiming>,
}
impl DragProbe {
    fn input(&self, ctx: &mut luma_ui::Context) {
        use luma_ui::Event;
        let i = self.frames.len();
        if i < 64 || (self.sparse && i > 64 && i % 4 != 1) {
            return;
        }
        let i = if self.sparse && i > 64 { i + 3 } else { i };
        let t = (i - 64) as f32 * std::f32::consts::TAU / 120.;
        let x = self.size[0] as f32 * 0.705 - 42. + t.sin() * 175.;
        let y = self.size[1] as f32 * 0.5 - 260. + (1. - t.cos()) * 74.;
        ctx.event(Event::Move(x, y));
        if i == 64 {
            ctx.event(Event::Down);
        }
        if self.frames.len() == 305 {
            ctx.event(Event::Up);
        }
    }
    fn report(&mut self, t: luma_ui::FrameTiming) -> std::ops::ControlFlow<()> {
        self.frames.push(t);
        if self.frames.len() < 307 {
            return std::ops::ControlFlow::Continue(());
        }
        let slice = &self.frames[65..306];
        let mut gaps = Vec::new();
        let mut costs = Vec::new();
        for pair in slice.windows(2) {
            gaps.push((pair[1].submitted_at - pair[0].submitted_at).as_secs_f64() * 1000.);
            costs.push((pair[1].render + pair[1].submit).as_secs_f64() * 1000.);
        }
        gaps.sort_by(f64::total_cmp);
        costs.sort_by(f64::total_cmp);
        println!("Window geometry changed on {}/240 drag samples", self.moved);
        println!(
            "size={:?} 240 drag intervals, {:.1} submissions/s, interval ms p50={:.2} p95={:.2} render+submit ms p50={:.2} p95={:.2}",
            t.physical_size,
            240000. / gaps.iter().sum::<f64>(),
            gaps[120],
            gaps[227],
            costs[120],
            costs[227]
        );
        std::ops::ControlFlow::Break(())
    }
}

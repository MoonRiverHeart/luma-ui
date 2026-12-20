#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod mpv;
mod playback;
use luma_ui::{Context, NativeFullscreen, NativeWindow, Pixmap, Ui, Window, WindowApp};
use luma_video::VideoMap;
use std::{env, error::Error, time::Duration};

#[derive(Default)]
struct VideoApp {
    map: VideoMap,
    playback: playback::Inline,
    fullscreen: bool,
}

impl WindowApp for VideoApp {
    fn before_frame(&mut self, ctx: &mut Context) {
        ctx.set_frame_interval(Some(Duration::from_millis(5)));
    }
    fn overlay_toolbar(&self) -> bool {
        true
    }
    fn covers_toolbar(&self) -> bool {
        self.map.fullscreen()
    }
    fn draw(&mut self, ui: &mut Ui) {
        self.map.show_app(ui, true);
        self.playback.draw(ui, &mut self.map);
    }
    fn native_views(&mut self, window: &NativeWindow, _: f32) {
        if self.fullscreen != self.map.fullscreen() {
            self.fullscreen = self.map.fullscreen();
            window.set_fullscreen(
                self.fullscreen
                    .then_some(NativeFullscreen::Borderless(None)),
            );
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    if env::var_os("MALLOC_MMAP_THRESHOLD_").is_none() && env::var_os("GLIBC_TUNABLES").is_none() {
        // SAFETY: set this process-wide allocation policy before starting workers.
        unsafe {
            libc::mallopt(libc::M_MMAP_THRESHOLD, 256 * 1024);
        }
    }
    let mut app = VideoApp::default();
    let mut snapshot = None;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--dark") => app.map.set_dark(true),
            Some("--snapshot") => snapshot = Some(args.next().ok_or("missing PNG filename")?),
            Some("--help" | "-h") => {
                println!("video_app [--dark] [--snapshot FILE.png]");
                return Ok(());
            }
            _ => return Err("unknown option, see --help".into()),
        }
    }
    let window = Window::new("Luma Video", [1280, 876])
        .min_size([760, 460])
        .frameless()
        .with_style_switch()
        .with_icon(&Pixmap::decode_png(include_bytes!("../icons/video.png"))?);
    if let Some(path) = snapshot {
        app.map.load_preview(Duration::from_secs(10));
        window.render_app_once(&mut app)?.save_png(path)?;
        return Ok(());
    }
    window.run_app(app)
}

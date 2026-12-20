#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! One native window, one event loop and one long-lived state per demo.
#[path = "../examples/activity.rs"]
mod activity;
#[path = "../harness/main.rs"]
mod agent;
#[path = "../examples/atlas/main.rs"]
mod atlas;
#[path = "../examples/counter.rs"]
mod counter;
#[path = "../demo/main.rs"]
mod gallery;
mod mpv;
#[path = "../demo/navigation.rs"]
mod navigation;
mod playback;
#[path = "../player/main.rs"]
mod player;
#[path = "../demo/rgba/main.rs"]
mod rgba;
#[path = "../demo/shared.rs"]
mod shared;
#[path = "../examples/workbench.rs"]
mod workbench;

use luma_ui::{Context, FrameTiming, Rect, Text, Ui, Window, WindowApp, mix};
use navigation::{DEMOS, Page};
use std::{env, error::Error, ops::ControlFlow, path::PathBuf, time::Instant};

const SIZE: [u32; 2] = [1280, 876];
const NAMES: [&str; 10] = [
    "gallery",
    "rgba",
    "player",
    "atlas",
    "workbench",
    "activity",
    "counter",
    "agent",
    "motion",
    "video",
];

struct Suite {
    page: Page,
    next: Option<Page>,
    gallery: gallery::Gallery,
    rgba: rgba::Preview,
    music: Option<player::App>,
    atlas: Option<atlas::Atlas>,
    studio: Option<workbench::Workbench>,
    activity: Box<dyn FnMut(&mut Ui)>,
    count: i64,
    agent: Option<Result<agent::App, String>>,
    root: PathBuf,
    probe: shared::Probe,
    video: luma_video::VideoMap,
    playback: playback::Inline,
}

impl Suite {
    fn new(page: Page, root: PathBuf) -> Self {
        Self {
            page,
            next: None,
            gallery: gallery::Gallery::default(),
            rgba: rgba::Preview::default(),
            music: None,
            atlas: None,
            studio: None,
            activity: Box::new(activity::view()),
            count: 0,
            agent: None,
            root,
            probe: shared::Probe::default(),
            video: Default::default(),
            playback: Default::default(),
        }
    }
    fn atlas(&mut self) -> &mut atlas::Atlas {
        self.atlas.get_or_insert_with(|| {
            let mut atlas = atlas::Atlas::new(120);
            atlas.set_dark(self.gallery.dark);
            atlas
        })
    }
    fn draw_body(&mut self, ui: &mut Ui) {
        let r = ui.content_bounds();
        // The launcher is left of the tabs on desktop, last on mobile.
        let index = DEMOS
            .iter()
            .position(|&p| p == self.page)
            .map_or(0, |i| i + 1);
        ui.transition_page(index, r);
        match self.page {
            Page::Gallery => self.gallery.show(ui),
            Page::Rgba => {
                ui.dark_mode(self.gallery.dark);
                self.rgba.show(ui, r.inset(28.));
            }
            Page::Music => self.music.get_or_insert_with(player::App::new).show(ui),
            Page::Workbench => self.studio.get_or_insert_with(Default::default).view(ui),
            Page::Activity => (self.activity)(ui),
            Page::Atlas => (&mut *self.atlas()).draw(ui),
            Page::Counter => {
                ui.dark_mode(self.gallery.dark);
                counter::show(ui, &mut self.count);
            }
            Page::Agent => {
                match self.agent.get_or_insert_with(|| {
                    agent::App::new(self.root.clone())
                        .map(|mut app| {
                            app.dark = self.gallery.dark;
                            app
                        })
                        .map_err(|e| e.to_string())
                }) {
                    Ok(app) => app.show(ui),
                    Err(message) => {
                        ui.paint
                            .text(r, message, Text::new(16., ui.theme.text).center())
                    }
                }
            }
            Page::Video => {
                ui.dark_mode(self.gallery.dark);
                self.video.show_canvas(ui, r);
            }
            Page::Motion => {
                ui.dark_mode(self.gallery.dark);
                let w = r.w.min(720.);
                self.probe
                    .show(ui, Rect::new(r.cx() - w / 2., r.cy() - 150., w, 300.));
            }
            Page::All => {
                ui.dark_mode(self.gallery.dark);
                let w = r.w.min(784.);
                if let Some(page) =
                    navigation::launcher(ui, Rect::new(r.cx() - w / 2., r.cy() - 242., w, 500.))
                {
                    self.next = Some(page);
                }
            }
        }
    }
}

impl WindowApp for Suite {
    fn overlay(&mut self, ui: &mut Ui) {
        if self.page == Page::Video {
            self.video.show_player(ui, self.video.video_ready());
            self.playback.draw(ui, &mut self.video);
        }
    }
    fn incremental(&self) -> bool {
        self.page == Page::Atlas
    }
    fn before_frame(&mut self, ctx: &mut Context) {
        if let Some(page) = self.next.take()
            && page != self.page
        {
            if self.page == Page::Music
                && let Some(app) = &mut self.music
            {
                app.pause();
            }
            if self.page == Page::Video {
                self.video.suspend();
                self.playback = Default::default();
            }
            if self.page == Page::Motion {
                self.probe = shared::Probe::default();
            }
            self.page = page;
            ctx.reset_page();
            ctx.set_frame_interval(None);
        }
        if self.page == Page::Video {
            ctx.set_frame_interval(Some(std::time::Duration::from_millis(5)));
        } else if self.page == Page::Atlas {
            (&mut *self.atlas()).before_frame(ctx);
        }
    }
    fn draw(&mut self, ui: &mut Ui) {
        self.draw_body(ui);
    }
    fn presented(&mut self, t: FrameTiming) -> ControlFlow<()> {
        if self.page == Page::Atlas {
            return (&mut *self.atlas()).presented(t);
        }
        ControlFlow::Continue(())
    }
    fn toolbar(&mut self, ui: &mut Ui, bar: Rect) {
        let t = ui.theme;
        let locked =
            self.page == Page::Atlas && self.atlas.as_ref().is_some_and(atlas::Atlas::running);
        let brand = Rect::new(14., bar.cy() - 19., 105., 38.);
        if ui.clickable(brand, |p, hot, _| {
            let x = brand.x + 19.;
            let y = brand.cy();
            p.circle(x, y, 16., if hot { t.hover } else { t.accent });
            Page::All.icon(p, x, y, t.on_accent());
            p.text(
                Rect::new(x + 24., brand.y, 64., brand.h),
                "Luma",
                p.style().heading(19., t.text),
            );
        }) && !locked
        {
            self.next = Some(Page::All);
        }
        let video = self.page == Page::Video;
        let width = (bar.w - if video { 374. } else { 278. }).min(870.);
        let pitch = width / DEMOS.len() as f32;
        let tab = |i| Rect::new(137. + pitch * i as f32, bar.cy() - 18., pitch - 3., 36.);
        let expressive = ui.motion_mode() == luma_ui::MotionMode::Expressive;
        if expressive && let Some(i) = DEMOS.iter().position(|&page| page == self.page) {
            let r = ui.animate_rect("desktop.navigation", tab(i));
            ui.paint.control(r, 9., mix(t.surface, t.accent, 0.14));
        }
        for (i, page) in DEMOS.iter().copied().enumerate() {
            let slot = tab(i);
            let active = self.page == page;
            if ui.clickable(slot, |p, hot, down| {
                let ink = if active {
                    t.accent
                } else if hot {
                    t.text
                } else {
                    t.muted
                };
                if (active && !expressive) || (hot && !active) || down {
                    p.control(
                        slot,
                        9.,
                        if active || down {
                            mix(t.surface, t.accent, 0.14)
                        } else {
                            t.soft
                        },
                    );
                }
                let style = Text::new(14., ink).bold();
                let label = page.title();
                let tw = p.measure(label, style);
                if slot.w < tw + 5. {
                    page.icon(p, slot.cx(), slot.cy(), ink);
                } else if slot.w > tw + 35. {
                    let x = slot.cx() - (tw + 28.) / 2.;
                    page.icon(p, x + 10., slot.cy(), ink);
                    p.text(Rect::new(x + 28., slot.y, tw + 4., slot.h), label, style);
                } else {
                    p.text(slot, label, style.center());
                }
            }) && !locked
            {
                self.next = Some(page);
            }
        }
        if video {
            ui.at(
                Rect::new(bar.right() - 178., bar.cy() - 14., 90., 28.),
                |ui| {
                    ui.switch("深色", &mut self.gallery.dark);
                },
            );
        }
        shared::motion_button(ui, Rect::new(bar.right() - 82., bar.cy() - 17., 76., 34.));
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    // glibc otherwise raises its mmap threshold after freeing a large
    // framebuffer. Subsequent video buffers can stay in per-thread heaps
    // for the lifetime of the app. Respect explicit allocator tunings.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    if env::var_os("MALLOC_MMAP_THRESHOLD_").is_none() && env::var_os("GLIBC_TUNABLES").is_none() {
        // SAFETY: process-wide glibc setting, before starting any workers.
        unsafe {
            libc::mallopt(libc::M_MMAP_THRESHOLD, 256 * 1024);
        }
    }
    let mut args = env::args_os().skip(1);
    if env::args_os()
        .skip(1)
        .any(|v| v == "--bench" || v == "--window-bench")
    {
        return atlas::benchmark();
    }
    let mut page = Page::Gallery;
    let mut root = env::current_dir()?;
    let mut headless = false;
    let mut dark = false;
    let mut files = Vec::new();
    let mut snapshot = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--demo") => {
                let name = args.next().ok_or("missing demo name")?;
                page = if name == "all" {
                    Page::All
                } else {
                    DEMOS[NAMES
                        .iter()
                        .position(|&s| name == s)
                        .ok_or("unknown demo, see --help")?]
                };
            }
            Some("--workspace") => root = args.next().ok_or("missing workspace")?.into(),
            Some("--dark") => dark = true,
            Some("--window") => headless = false,
            Some("--headless") => headless = true,
            Some("--snapshot") => snapshot = Some(args.next().ok_or("missing PNG filename")?),
            Some("--help" | "-h") => {
                println!(
                    "luma [--demo all|{}] [--dark] [--workspace DIR] [--headless | --snapshot FILE.png]\nluma --bench | --window-bench [--frames N] [--check]",
                    NAMES.join("|")
                );
                return Ok(());
            }
            Some(s) if s.starts_with('-') => return Err(format!("unknown option {s}").into()),
            _ => files.push(PathBuf::from(arg)),
        }
    }
    let mut suite = Suite::new(page, root);
    suite.gallery.dark = dark;
    if !files.is_empty() {
        suite.page = Page::Music;
        suite
            .music
            .get_or_insert_with(player::App::new)
            .import(&files);
    }
    let window = Window::new("Luma UI", SIZE)
        .fit_layout([1080, 764])
        .min_size([720, 480])
        .frameless()
        .with_style_switch();
    if headless || snapshot.is_some() {
        if suite.page == Page::Video {
            suite.video.load_preview(std::time::Duration::from_secs(12));
        }
        let start = Instant::now();
        let image = window.render_app_once(&mut suite)?;
        if let Some(path) = snapshot {
            image.save_png(path)?;
        }
        println!(
            "{}  {}x{}  {:.2} ms",
            suite.page.title(),
            image.width(),
            image.height(),
            start.elapsed().as_secs_f64() * 1000.
        );
        return Ok(());
    }
    window.run_app(suite)
}

#[cfg(test)]
mod tests {
    use super::*;
    use luma_ui::{Event, Pixmap};

    #[test]
    fn toolbar_switches_in_place_and_keeps_each_page_state() {
        let mut suite = Suite::new(Page::Counter, env::current_dir().unwrap());
        let mut ctx = Context::default();
        let mut pixels = Pixmap::new(1280, 70).unwrap();
        let mut tick = |app: &mut Suite, point: Option<f32>| {
            if let Some(x) = point {
                ctx.event(Event::Move(x, 28.));
                ctx.event(Event::Down);
                ctx.event(Event::Up);
            }
            app.before_frame(&mut ctx);
            ctx.render(&mut pixels, 1., |ui| {
                app.toolbar(ui, Rect::new(0., 0., 1154., 58.))
            });
        };
        suite.count = 42;
        tick(&mut suite, None);
        tick(&mut suite, Some(1100.));
        for (i, page) in DEMOS.into_iter().enumerate() {
            tick(
                &mut suite,
                Some(137. + (i as f32 + 0.5) * 870. / DEMOS.len() as f32),
            );
            tick(&mut suite, None);
            assert_eq!(suite.page, page);
        }
        tick(&mut suite, Some(50.));
        tick(&mut suite, None);
        assert_eq!(suite.page, Page::All);
        tick(&mut suite, Some(704.));
        tick(&mut suite, None);
        assert_eq!(suite.page, Page::Counter);
        assert_eq!(suite.count, 42);
        assert_eq!(ctx.motion_mode(), luma_ui::MotionMode::Expressive);
        assert!(suite.music.is_none() && suite.agent.is_none() && suite.studio.is_none());
    }
}

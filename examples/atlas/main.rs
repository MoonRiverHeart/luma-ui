//! A million-record desktop application and a per-control frame benchmark.
mod bench;
mod catalog;

use bench::{Case, Run};
use catalog::Catalog;
use luma_ui::{
    Context, FrameTiming, Painter, Rect as R, RetainedFrame, Text, Ui, Window, WindowApp,
};
use std::{
    error::Error,
    ops::ControlFlow,
    time::{Duration, Instant},
};

const MIN: [u32; 2] = [1120, 800];

#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Interactive,
    Render,
    Window,
    Snapshot,
}
struct Options {
    mode: Mode,
    size: [u32; 2],
    scale: f32,
    frames: usize,
    check: bool,
    path: String,
}

impl Options {
    fn parse() -> Result<Self, String> {
        let mut o = Self {
            mode: Mode::Interactive,
            size: [1280, 840],
            scale: 1.,
            frames: 120,
            check: false,
            path: String::new(),
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = || {
                args.next()
                    .ok_or_else(|| format!("missing value for {arg}"))
            };
            match arg.as_str() {
                "--bench" => o.mode = Mode::Render,
                "--window-bench" => o.mode = Mode::Window,
                "--snapshot" => {
                    o.mode = Mode::Snapshot;
                    o.path = value()?;
                }
                "--check" => o.check = true,
                "--frames" => o.frames = value()?.parse().map_err(|_| "invalid frame count")?,
                "--scale" => o.scale = value()?.parse().map_err(|_| "invalid scale")?,
                "--size" => {
                    let size = value()?;
                    let (w, h) = size.split_once('x').ok_or("use WIDTHxHEIGHT")?;
                    o.size = [
                        w.parse().map_err(|_| "invalid width")?,
                        h.parse().map_err(|_| "invalid height")?,
                    ];
                }
                "--help" | "-h" => {
                    println!(
                        "atlas [--bench | --window-bench | --snapshot FILE] [--size 1280x840] [--scale 1] [--frames 120] [--check]\nUse --scale for offscreen rendering only. --check fails on any frame over 5 ms. Snapshot requires --features snapshot."
                    );
                    std::process::exit(0);
                }
                _ => return Err(format!("unknown option {arg}")),
            }
        }
        if !(1..=100000).contains(&o.frames)
            || !(1.0..=4.0).contains(&o.scale)
            || o.size
                .into_iter()
                .zip(MIN)
                .any(|(n, min)| n < min || n as f32 * o.scale > 8192.)
        {
            return Err("expected 1..100000 frames, scale 1..4, at least 1120x800 logical and at most 8192 pixels per axis".into());
        }
        if matches!(o.mode, Mode::Window | Mode::Interactive) && o.scale != 1. {
            return Err("window scale is set by the desktop".into());
        }
        if o.check && !matches!(o.mode, Mode::Window | Mode::Render) {
            return Err("use --check with --bench or --window-bench".into());
        }
        Ok(o)
    }
}

struct Atlas {
    catalog: Catalog,
    saved: Option<(Catalog, Context)>,
    frames: usize,
    run: Option<Run>,
    results: Option<Run>,
    last: Option<FrameTiming>,
    show_results: bool,
    start: bool,
    exit_on_finish: bool,
}

impl Atlas {
    fn new(frames: usize) -> Self {
        Self {
            catalog: Catalog::new(),
            saved: None,
            frames,
            run: None,
            results: None,
            last: None,
            show_results: false,
            start: false,
            exit_on_finish: false,
        }
    }

    fn header(&mut self, ui: &mut Ui, r: R) {
        let t = ui.theme;
        let at = |x, w| R::new(x, r.y, w, 44.);
        let x = r.x + 20.;
        let y = r.y + 22.;
        ui.paint.circle(x, y, 20., t.accent);
        for i in 0..4 {
            let (a, b) = (std::f32::consts::FRAC_PI_4 * i as f32).sin_cos();
            ui.paint.line(
                &[(x - a * 11., y - b * 11.), (x + a * 11., y + b * 11.)],
                2.,
                t.on_accent(),
            );
        }
        ui.paint
            .text(at(x + 34., 120.), "Atlas", ui.style().heading(29., t.text));
        ui.paint.text(
            at(x + 124., 200.),
            "1,000,000  颗模拟恒星",
            Text::new(15., t.muted),
        );
        let button = at(r.right() - 158., 158.);
        let night = R::new(button.x - 134., r.y + 8., 120., 28.);
        self.catalog.hits[Case::Night as usize] = night;
        ui.at(night, |ui| ui.switch("夜间", &mut self.catalog.dark));
        let status = at(x + 335., night.x - x - 355.);
        let msg = match &self.run {
            Some(run) => format!(
                "{:02} / {}    {}     ·     {}",
                run.rows.len() + 1,
                Case::ALL.len(),
                run.case().label(),
                run.live()
            ),
            None => match self.last {
                Some(t) => format!(
                    "上帧绘制  {:.2} ms     提交  {:.2} ms",
                    t.render.as_secs_f64() * 1000.,
                    t.submit.as_secs_f64() * 1000.
                ),
                None => "逐帧预算   5.00 ms     /     200 FPS".into(),
            },
        };
        ui.paint.text(status, &msg, Text::new(14., t.muted).right());
        fn pulse(p: &mut Painter, x: f32, y: f32, c: u32) {
            p.line(
                &[
                    (x - 9., y),
                    (x - 5., y),
                    (x - 2., y - 7.),
                    (x + 2., y + 7.),
                    (x + 5., y),
                    (x + 9., y),
                ],
                1.8,
                c,
            );
        }
        if ui.at(button, |ui| {
            ui.icon_button(
                if self.show_results {
                    "返回星图"
                } else {
                    "逐项压测"
                },
                pulse,
            )
        }) && self.run.is_none()
        {
            if self.show_results {
                self.show_results = false;
            } else {
                self.start = true;
            }
        }
        ui.paint
            .rounded(R::new(r.x, r.y + 59., r.w, 1.), 0., t.border);
    }

    fn report(&self, ui: &mut Ui, r: R) {
        let results = self.results.as_ref().unwrap();
        let t = ui.theme;
        let row = |y, h| R::new(r.x, r.y + y, r.w, h);
        let total = results.frames * results.rows.len();
        let heading = format!(
            "窗口提交帧率    /    {} 项操作    ·    {} 帧",
            results.rows.len(),
            total
        );
        ui.paint
            .text(row(0., 36.), &heading, ui.style().heading(22., t.text));
        let status = format!(
            "超出 5 ms    {} 帧      无效操作    {} 次",
            results.misses(),
            results.invalid()
        );
        ui.paint.text(
            row(0., 36.),
            &status,
            Text::new(16., t.accent).bold().right(),
        );
        let height = ((r.h - 78.) / results.rows.len() as f32).floor().min(36.);
        let cell = |i: usize, y| {
            R::new(
                r.x + 10. + r.w * [0., 0.155, 0.28, 0.405, 0.51, 0.62, 0.73, 0.83, 0.92][i],
                r.y + y,
                0.14 * r.w,
                height,
            )
        };
        for (i, name) in [
            "控件操作",
            "平均 FPS",
            "最低 FPS",
            "P50 ms",
            "P95 ms",
            "P99 ms",
            "最慢 ms",
            "超时帧",
            "无效",
        ]
        .iter()
        .enumerate()
        {
            ui.paint
                .text(cell(i, 44.), name, Text::new(13., t.muted).bold());
        }
        for (j, res) in results.rows.iter().enumerate() {
            let y = 44. + (j + 1) as f32 * height;
            if j % 2 == 0 {
                ui.paint.rounded(row(y, height), 5., t.soft);
            }
            let s = &res.frames;
            let ink = if s.over + res.invalid > 0 {
                t.accent
            } else {
                t.text
            };
            for (i, text) in [
                res.case.label().to_string(),
                format!("{:.1}", s.avg),
                format!("{:.1}", s.min),
                format!("{:.2}", s.p50),
                format!("{:.2}", s.p95),
                format!("{:.2}", s.p99),
                format!("{:.3}", s.worst),
                s.over.to_string(),
                res.invalid.to_string(),
            ]
            .iter()
            .enumerate()
            {
                ui.paint.text(
                    cell(i, y),
                    text,
                    Text::new(14., if matches!(i, 2 | 6..=8) { ink } else { t.text }),
                );
            }
        }
    }
}

impl WindowApp for &mut Atlas {
    fn incremental(&self) -> bool {
        true
    }
    fn before_frame(&mut self, ctx: &mut Context) {
        if self.start {
            self.start = false;
            // Isolate synthetic hover, focus, motion and editors as well as the data.
            let fresh = Context::default().with_style(ctx.style());
            let replay = self.catalog.fresh_view();
            self.saved = Some((
                std::mem::replace(&mut self.catalog, replay),
                std::mem::replace(ctx, fresh),
            ));
            self.run = Some(Run::new(self.frames, true));
        } else if self.show_results
            && let Some((catalog, context)) = self.saved.take()
        {
            self.catalog = catalog;
            *ctx = context;
        }
        ctx.set_frame_interval(Some(Duration::from_millis(4)));
        if let Some(run) = &mut self.run {
            run.prepare(ctx, &mut self.catalog);
        }
    }

    fn draw(&mut self, ui: &mut Ui) {
        ui.dark_mode(self.catalog.dark);
        let r = ui.content_bounds().inset(22.);
        self.header(ui, r);
        let body = R::new(r.x, r.y + 78., r.w, r.h - 78.);
        if self.show_results {
            self.report(ui, body);
        } else {
            self.catalog.draw(ui, body);
        }
        if self.run.is_some() {
            ui.request_redraw();
        }
    }

    fn presented(&mut self, t: FrameTiming) -> ControlFlow<()> {
        self.last = Some(t);
        if let Some(run) = &mut self.run
            && run.record(&self.catalog, t)
        {
            self.results = self.run.take();
            if self.exit_on_finish {
                return ControlFlow::Break(());
            }
            self.show_results = true;
        }
        ControlFlow::Continue(())
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let o = Options::parse()?;
    let mut app = Atlas::new(o.frames);
    if matches!(o.mode, Mode::Render | Mode::Window) {
        app.exit_on_finish = true;
        app.run = Some(Run::new(o.frames, o.mode == Mode::Window));
    }
    match o.mode {
        Mode::Render | Mode::Snapshot => {
            let mut ctx = Context::default();
            let size = o.size.map(|d| (d as f32 * o.scale).round() as u32);
            let mut image = RetainedFrame::new(size[0], size[1]).ok_or("invalid canvas")?;
            let mut view = &mut app;
            loop {
                let start = Instant::now();
                view.before_frame(&mut ctx);
                image.render(&mut ctx, o.scale, |ui| view.draw(ui));
                let now = Instant::now();
                if o.mode == Mode::Snapshot {
                    #[cfg(feature = "snapshot")]
                    {
                        image.pixels().save_png(o.path)?;
                        return Ok(());
                    }
                    #[cfg(not(feature = "snapshot"))]
                    return Err("enable --features snapshot".into());
                }
                if view
                    .presented(FrameTiming {
                        render: now - start,
                        submit: Duration::ZERO,
                        submitted_at: now,
                        physical_size: size,
                    })
                    .is_break()
                {
                    break;
                }
            }
        }
        _ => Window::new("Luma Atlas · 百万星表", o.size)
            .min_size(MIN)
            .with_style_switch()
            .run_app(&mut app)?,
    }
    if app.exit_on_finish {
        let results = app.results.ok_or("benchmark interrupted")?;
        results.print(app.last.unwrap().physical_size);
        if results.invalid() > 0 {
            return Err("invalid interaction samples".into());
        }
        if o.check && results.misses() > 0 {
            return Err("200 FPS budget exceeded".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_changes_each_control_and_preserves_the_user_catalog() {
        let mut ctx = Context::default();
        let mut image = RetainedFrame::new(MIN[0], MIN[1]).unwrap();
        let mut app = Atlas::new(2);
        app.catalog.dark = true;
        ctx.event(luma_ui::Event::Move(1000., 40.));
        app.start = true;
        let mut view = &mut app;
        for _ in 0..Case::ALL.len() * 20 {
            view.before_frame(&mut ctx);
            image.render(&mut ctx, 1., |ui| view.draw(ui));
            assert!(
                view.presented(FrameTiming {
                    render: Duration::from_millis(2),
                    submit: Duration::ZERO,
                    submitted_at: Instant::now(),
                    physical_size: MIN
                })
                .is_continue()
            );
            if view.show_results {
                break;
            }
        }
        view.before_frame(&mut ctx);
        let run = view.results.as_ref().unwrap();
        assert_eq!(run.rows.len(), Case::ALL.len());
        for row in &run.rows {
            assert_eq!(row.invalid, 0, "{:?}", row.case);
        }
        assert!(view.catalog.dark);
        assert_eq!(view.catalog.value(Case::Next), 0);
        image.render(&mut ctx, 1., |ui| view.draw(ui));
        ctx.event(luma_ui::Event::Down);
        ctx.event(luma_ui::Event::Up);
        image.render(&mut ctx, 1., |ui| view.draw(ui));
        assert!(!view.show_results);
    }
}

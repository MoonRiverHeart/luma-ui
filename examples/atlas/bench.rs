use super::catalog::Catalog;
use luma_ui::{Context, Event, FrameTiming, Key};
use std::time::{Duration, Instant};

const WARM: usize = 12;
pub const BUDGET: Duration = Duration::from_millis(5);

macro_rules! cases {
    ($($key:ident => $label:literal),+ $(,)?) => {
        #[derive(Clone,Copy,Debug,PartialEq)]
        pub enum Case { $($key),+ }
        impl Case {
            pub const ALL: &'static [Self] = &[$(Self::$key),+];
            pub fn label(self)-> &'static str { match self {$(Self::$key => $label),+} }
        }
    }
}

cases! {
    Branch=>"树节点展开", Leaf=>"树节点选择", Timeline=>"时间线选择",
    Wheel=>"百万行滚动", Thumb=>"滚动条拖动", Row=>"表格行选择",
    Tab=>"切换标签页", Tile=>"网格选择", Lens=>"放大镜取色", Map=>"视口拖动",
    Toggle=>"开关", Check=>"复选框", Segment=>"分段控件",
    Slide=>"滑块", Inspector=>"属性滑块", Red=>"红色通道", Green=>"绿色通道",
    Blue=>"蓝色通道", Alpha=>"透明度", Line=>"单行输入", Multi=>"多行输入",
    Next=>"按钮翻页", Splitter=>"拖动分栏", Night=>"深浅模式",
}

impl Case {
    fn send(self, ctx: &mut Context, app: &Catalog, step: usize) {
        use Case::*;
        let r = app.hits[self as usize];
        let odd = (step % 2) as f32;
        let ramp = (step % 31) as f32 / 30.;
        let drag = matches!(
            self,
            Lens | Thumb | Slide | Inspector | Red | Green | Blue | Alpha | Map | Splitter
        );
        let (x, y) = match self {
            Leaf => (r.cx(), r.cy() + odd * 24.),
            Timeline => (r.cx(), r.cy() + odd * 51.),
            Row => (r.cx(), r.cy() + odd * r.h),
            Tile => (r.cx() + odd * (r.w + 8.), r.cy()),
            Tab => (r.cx() + odd * r.w, r.cy()),
            Segment => (r.x + r.w * (1. + odd * 2.) / 6., r.cy()),
            Thumb => (r.cx(), r.y + r.h * (0.15 + 0.7 * ramp)),
            Splitter => (
                r.cx()
                    + if (step / 10).is_multiple_of(2) {
                        2.
                    } else {
                        -2.
                    },
                r.cy(),
            ),
            Lens => (r.x + r.w * (0.38 + 0.24 * ramp), r.cy()),
            _ if drag => (r.x + r.w * (0.2 + 0.6 * ramp), r.cy()),
            _ => (r.cx(), r.cy()),
        };
        if step == 0 && drag {
            ctx.event(Event::Move(r.cx(), r.cy()));
            ctx.event(Event::Down);
        }
        ctx.event(Event::Move(x, y));
        match self {
            Wheel => {
                ctx.event(Event::Scroll(if step % 2048 < 1024 { -1. } else { 1. }));
            }
            Line | Multi => {
                if step == 0 {
                    ctx.event(Event::Down);
                    ctx.event(Event::Up);
                }
                ctx.event(if step.is_multiple_of(2) {
                    Event::Text("星".into())
                } else {
                    Event::Key(Key::Backspace)
                });
            }
            _ if drag => {}
            _ => {
                ctx.event(Event::Down);
                ctx.event(Event::Up);
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Stats {
    pub avg: f64,
    pub min: f64,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub worst: f64,
    pub over: usize,
}

impl Stats {
    fn new(mut samples: Vec<Duration>) -> Self {
        samples.sort_unstable();
        let n = samples.len();
        let ms = |d: Duration| d.as_secs_f64() * 1000.;
        let p = |percent: usize| ms(samples[(n * percent).div_ceil(100) - 1]);
        Self {
            avg: n as f64 / samples.iter().sum::<Duration>().as_secs_f64(),
            min: 1000. / p(100),
            p50: p(50),
            p95: p(95),
            p99: p(99),
            worst: p(100),
            over: samples.iter().filter(|&&d| d > BUDGET).count(),
        }
    }
}

pub struct ResultRow {
    pub case: Case,
    pub invalid: usize,
    pub render: Stats,
    pub frames: Stats,
    pub submit_p95: f64,
}

pub struct Run {
    pub frames: usize,
    pub rows: Vec<ResultRow>,
    step: usize,
    previous: Option<Instant>,
    value: u64,
    invalid: usize,
    samples: Vec<[Duration; 3]>,
    window: bool,
}

impl Run {
    pub fn new(frames: usize, window: bool) -> Self {
        Self {
            frames,
            window,
            rows: Vec::new(),
            step: 0,
            previous: None,
            value: 0,
            invalid: 0,
            samples: Vec::with_capacity(frames),
        }
    }

    pub fn live(&self) -> String {
        let latest = self.samples.iter().rev().take(24);
        let count = latest.len();
        if count == 0 {
            return "预热中".into();
        }
        let elapsed: Duration = latest.map(|s| s[0]).sum();
        format!("{:.0} FPS", count as f64 / elapsed.as_secs_f64())
    }

    pub fn case(&self) -> Case {
        Case::ALL[self.rows.len()]
    }

    pub fn prepare(&mut self, ctx: &mut Context, app: &mut Catalog) {
        let case = self.case();
        // First frame builds the hit map, then the same operation warms the renderer.
        if self.step == 0 {
            ctx.event(Event::Blur);
            app.setup(case);
        } else {
            self.value = app.value(case);
            case.send(ctx, app, self.step - 1);
            if self.step == self.frames + WARM {
                ctx.event(Event::Up);
            }
        }
    }

    pub fn record(&mut self, app: &Catalog, t: FrameTiming) -> bool {
        let case = self.case();
        let last = self.previous.replace(t.submitted_at);
        if self.step > WARM {
            self.invalid += usize::from(self.value == app.value(case));
            let elapsed = if self.window {
                t.submitted_at - last.unwrap()
            } else {
                t.render
            };
            self.samples.push([elapsed, t.render, t.submit]);
        }
        self.step += 1;
        if self.samples.len() == self.frames {
            let stats =
                |column: usize| Stats::new(self.samples.iter().map(|s| s[column]).collect());
            self.rows.push(ResultRow {
                case,
                invalid: self.invalid,
                frames: stats(0),
                render: stats(1),
                submit_p95: stats(2).p95,
            });
            self.step = 0;
            self.invalid = 0;
            self.samples.clear();
        }
        self.rows.len() == Case::ALL.len()
    }

    pub fn print(&self, size: [u32; 2]) {
        let mode = if self.window { "window" } else { "render" };
        eprintln!(
            "{mode}  {}x{} px  {} records  {} controls  {WARM} warm-up actions each",
            size[0],
            size[1],
            super::catalog::COUNT,
            self.rows.len()
        );
        println!(
            "mode,control,frames,invalid,avg_fps,min_fps,p50_ms,p95_ms,p99_ms,max_ms,over_5ms,render_p95_ms,submit_p95_ms"
        );
        for row in &self.rows {
            let s = &row.frames;
            println!(
                "{mode},{:?},{},{},{:.2},{:.2},{:.4},{:.4},{:.4},{:.6},{},{:.4},{:.4}",
                row.case,
                self.frames,
                row.invalid,
                s.avg,
                s.min,
                s.p50,
                s.p95,
                s.p99,
                s.worst,
                s.over,
                row.render.p95,
                row.submit_p95
            );
        }
        eprintln!(
            "{} / {} frames over 5 ms, {} invalid interactions",
            self.misses(),
            self.frames * self.rows.len(),
            self.invalid()
        );
    }

    pub fn misses(&self) -> usize {
        self.rows.iter().map(|r| r.frames.over).sum()
    }
    pub fn invalid(&self) -> usize {
        self.rows.iter().map(|r| r.invalid).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_slow_frame_fails_even_with_high_average() {
        let mut times = vec![BUDGET; 99];
        times.push(BUDGET + Duration::from_nanos(1));
        times.push(Duration::from_millis(1));
        let s = Stats::new(times);
        assert!(s.avg > 200. && s.min < 200.);
        assert_eq!(s.over, 1);
        assert_eq!(s.p99, 5.);
    }
}

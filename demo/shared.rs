use luma_ui::{Context, Event, MotionMode, Pixmap, Rect as R, Text, Ui};
use std::time::Instant;
pub fn row(r: R, offset: f32, h: f32) -> R {
    R::new(r.x, r.y + offset, r.w, h)
}
pub fn motion_button(ui: &mut Ui, r: R) {
    let on = ui.motion_mode() == MotionMode::Expressive;
    let t = ui.theme;
    if ui.pressable(r, |p, r, hot, down| {
        let down = down > 0.55;
        let hot = hot > 0.5;
        let ink = if on || down {
            t.on_accent()
        } else if hot {
            t.accent
        } else {
            t.text
        };
        p.control(
            r,
            10.,
            if down {
                t.pressed
            } else if on {
                t.accent
            } else {
                t.soft
            },
        );
        p.text(r, "高动效", Text::new(14., ink).bold().center());
    }) {
        ui.set_motion_mode(if on {
            MotionMode::Standard
        } else {
            MotionMode::Expressive
        });
    }
}
#[track_caller]
pub fn button(ui: &mut Ui, r: R, label: &str, active: bool) -> bool {
    let t = ui.theme;
    ui.pressable(r, |p, r, _, down| {
        let down = down > 0.55;
        p.control(
            r,
            10.,
            if down {
                t.pressed
            } else if active {
                t.accent
            } else {
                t.soft
            },
        );
        p.text(
            r,
            label,
            Text::new(
                15.,
                if active || down {
                    t.on_accent()
                } else {
                    t.text
                },
            )
            .bold()
            .center(),
        );
    })
}
/// Put the preview beside its controls on short landscape screens.
pub fn split(r: R, controls: f32) -> (R, R) {
    if r.w >= 410. && r.w > r.h {
        let w = (r.w * 0.48).clamp(218., 390.);
        (
            R::new(r.x, r.y, r.w - w - 12., r.h),
            R::new(r.right() - w, r.y, w, r.h),
        )
    } else {
        let h = controls.min(r.h * 0.59);
        (row(r, 0., r.h - h - 12.), row(r, r.h - h, h))
    }
}
pub fn task_layout(r: R, top: f32, bottom: f32) -> (R, R) {
    if r.w >= 410. && r.w > r.h {
        return split(r, bottom);
    }
    let h = top.min((r.h - 12.) * 0.42);
    let body = (r.h - h - 12.).min(bottom);
    let y = ((r.h - h - body - 12.) * 0.33).max(0.);
    (row(r, y, h), row(r, y + h + 12., body))
}
#[derive(Default)]
pub struct Probe {
    kind: usize,
    run: Option<Box<Sample>>,
    frames: u32,
    changed: u32,
    max_gap: f32,
}
struct Sample {
    ctx: Context,
    pixels: Pixmap,
    last: Instant,
    previous: Vec<u8>,
    on: bool,
    selected: usize,
}
impl Sample {
    fn new(kind: usize, style: luma_ui::Style, mode: MotionMode) -> Self {
        let mut ctx =
            Context::with_font(include_bytes!("../mobile/assets/LumaSubset.ttf").to_vec()).unwrap();
        ctx.set_style(style);
        ctx.set_motion_mode(mode);
        let mut s = Self {
            ctx,
            pixels: Pixmap::new(240, 82).unwrap(),
            last: Instant::now(),
            previous: vec![],
            on: false,
            selected: 0,
        };
        s.frame(kind);
        s.previous = s.pixels.data().to_vec();
        s.ctx.event(Event::Move(190., 34.));
        s.ctx.event(Event::Down);
        s.ctx.event(Event::Up);
        s
    }
    fn frame(&mut self, kind: usize) -> bool {
        let again = self.ctx.render(&mut self.pixels, 1., |ui| match kind {
            0 => {
                ui.checkbox("Check", &mut self.on);
            }
            1 => {
                ui.switch("Switch", &mut self.on);
            }
            _ => {
                ui.segmented(&["A", "B", "C"], &mut self.selected);
            }
        });
        again || self.ctx.redraw_after().is_some()
    }
}
impl Probe {
    pub fn show(&mut self, ui: &mut Ui, r: R) {
        let t = ui.theme;
        let (a, b) = task_layout(r, 154., 278.);
        ui.at(row(a, 0., 42.), |ui| {
            if ui.segmented(&["复选框", "开关", "分段"], &mut self.kind) {
                self.run = None;
                self.frames = 0;
            }
        });
        if a.h >= 132. {
            ui.paint.text(
                row(a, 55., 28.),
                "逐帧比较画面变化",
                Text::new(15., t.muted).center(),
            );
        }
        let start = button(ui, row(a, (a.h - 42.).min(110.), 42.), "检测一次", true);
        if start {
            self.run = Some(Box::new(Sample::new(
                self.kind,
                ui.style(),
                ui.motion_mode(),
            )));
            self.frames = 0;
            self.changed = 0;
            self.max_gap = 0.;
        }
        if let Some(s) = &mut self.run
            && (start || s.ctx.redraw_after().is_some())
        {
            let more = s.frame(self.kind);
            self.frames += 1;
            if s.previous != s.pixels.data() {
                let now = Instant::now();
                if self.changed > 0 {
                    self.max_gap = self.max_gap.max((now - s.last).as_secs_f32() * 1000.);
                }
                self.changed += 1;
                s.last = now;
                s.previous.copy_from_slice(s.pixels.data());
            }
            if more {
                ui.request_animation_frame();
            }
        }
        ui.paint.panel(b, t);
        {
            let h = (b.h / 4.).min(72.);
            if let Some(s) = &self.run {
                let w = (h * 240. / 82.).min(b.w - 12.);
                ui.paint
                    .image_fit(R::new(b.cx() - w / 2., b.y + 2., w, h), &s.pixels);
            } else {
                ui.paint.text(
                    row(b, 0., h),
                    "RGBA   /   240 × 82",
                    Text::new(14., t.muted).center(),
                );
            }
            for (i, (label, value)) in [
                ("重绘帧数", self.frames.to_string()),
                ("画面变化", self.changed.to_string()),
                ("最长间隔", format!("{:.1} ms", self.max_gap)),
            ]
            .into_iter()
            .enumerate()
            {
                let line = row(b, (i + 1) as f32 * h, h).inset(7.);
                let line = R {
                    x: line.x + 8.,
                    w: line.w - 16.,
                    ..line
                };
                ui.paint.text(line, label, Text::new(15., t.text));
                ui.paint
                    .text(line, &value, Text::new(16., t.accent).bold().right());
            }
        }
    }
}

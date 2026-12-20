//! Only the embedded public-domain scores from player/assets/SOURCES.md.
//! The native output consumes PCM independently of the view's render lock.
use crate::{
    demos::{button, row, split},
    piano::{GAINS, PIECES, Piano, RATE},
};
use luma_ui::{Rect as R, Text, Ui, mix};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

#[derive(Default)]
pub struct Music {
    pub output: Arc<Mutex<Output>>,
    liked: [bool; 6],
    queue: bool,
}
#[derive(Default)]
pub struct Output {
    piano: Option<Piano>,
    index: usize,
    frame: u32,
    pub playing: bool,
    pub failed: bool,
}
impl Output {
    fn select(&mut self, index: usize) {
        self.index = index;
        self.frame = 0;
        self.piano = Some(Piano::score(PIECES[index].3));
    }
    pub fn fill(&mut self, buf: &mut [i16]) {
        if !self.playing {
            return;
        }
        if let Some(piano) = &mut self.piano {
            let gain = GAINS[self.index] * i16::MAX as f32;
            for sample in buf {
                let Some(v) = piano.next() else {
                    self.playing = false;
                    self.frame = 0;
                    piano.seek(Duration::ZERO);
                    break;
                };
                *sample = (v * gain) as i16;
                self.frame += 1;
            }
        }
    }
}

fn clock(time: f32) -> String {
    let s = time as u32;
    format!("{}:{:02}", s / 60, s % 60)
}
impl Music {
    pub fn pause(&mut self) {
        self.output.lock().unwrap().playing = false;
    }
    pub fn show(&mut self, ui: &mut Ui, r: R) {
        let (id, playing, failed, mut pos, end) = {
            let mut out = self.output.lock().unwrap();
            if out.piano.is_none() {
                out.select(0);
            }
            (
                out.index,
                out.playing,
                out.failed,
                out.frame as f32 / RATE as f32,
                out.piano.as_ref().unwrap().duration().as_secs_f32(),
            )
        };
        let t = ui.theme;
        let (art, controls) = split(r, 246.);
        let (title, artist, _, _) = PIECES[id];
        if self.queue {
            let height = (art.h / 6.).min(58.);
            for (i, piece) in PIECES.iter().enumerate() {
                let item = row(art, i as f32 * height, height - 2.);
                if button(ui, item, piece.0, id == i) {
                    self.output.lock().unwrap().select(i);
                    self.queue = false;
                }
            }
        } else {
            let colors = [0xc5744e, 0x8072a2, 0x547c97, 0x479286, 0xba767c, 0xb99a59];
            let color = colors[id];
            let size = art.w.min(art.h);
            let cx = art.cx();
            let cy = art.cy();
            ui.paint.panel(art, t);
            for i in (1..=9).rev() {
                let rad = size * 0.049 * i as f32;
                ui.paint.circle(
                    cx,
                    cy,
                    rad,
                    mix(0x292526, color, if i % 2 == 1 { 0.23 } else { 0.12 }),
                );
            }
            ui.paint.circle(cx, cy, size * 0.193, color);
            ui.paint.circle(cx, cy, size * 0.033, t.surface);
            let angle = pos * 0.85;
            ui.paint.circle(
                cx + angle.sin() * size * 0.14,
                cy - angle.cos() * size * 0.14,
                size * 0.014,
                0xffeddb,
            );
        }
        let h = controls.h.min(250.);
        let at = |f: f32, ht: f32| row(controls, f * h - ht * 0.5, ht);
        ui.paint.text(
            at(0.075, 26.),
            title,
            ui.style().heading(19., t.text).center(),
        );
        ui.paint.text(
            at(0.215, 20.),
            if failed {
                "音频设备不可用"
            } else {
                artist
            },
            Text::new(13., t.muted).center(),
        );
        if ui.at(at(0.365, 28.), |ui| ui.slider(&mut pos, 0.0..=end)) {
            let mut out = self.output.lock().unwrap();
            out.frame = (pos * RATE as f32).round() as u32;
            out.piano
                .as_mut()
                .unwrap()
                .seek(Duration::from_secs_f32(pos));
        }
        ui.paint.text(
            at(0.486, 18.),
            &format!("{}   /   {}", clock(pos), clock(end)),
            Text::new(12., t.muted).center(),
        );
        let w = (controls.w - 12.) / 3.;
        for (i, name) in ["上一首", if playing { "暂停" } else { "播放" }, "下一首"]
            .iter()
            .enumerate()
        {
            if button(
                ui,
                R {
                    x: controls.x + i as f32 * (w + 6.),
                    w,
                    ..at(0.674, (h * 0.22).min(48.))
                },
                name,
                i == 1,
            ) {
                let mut out = self.output.lock().unwrap();
                out.failed = false;
                if i == 1 {
                    out.playing = !out.playing;
                } else {
                    out.select((id + if i == 0 { 5 } else { 1 }) % 6);
                }
            }
        }
        let w = (controls.w - 8.) / 2.;
        let foot = at(0.906, (h * 0.18).min(40.));
        if button(
            ui,
            R { w, ..foot },
            if self.liked[id] {
                "已收藏"
            } else {
                "收藏"
            },
            self.liked[id],
        ) {
            self.liked[id] = !self.liked[id];
        }
        if button(
            ui,
            R {
                x: controls.x + w + 8.,
                w,
                ..foot
            },
            if self.queue { "封面" } else { "曲目" },
            self.queue,
        ) {
            self.queue = !self.queue;
        }
        if playing {
            ui.request_redraw_after(Duration::from_millis(66));
        }
    }
}

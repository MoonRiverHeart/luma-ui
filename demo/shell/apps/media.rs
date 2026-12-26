use super::*;
use luma_video::{PlaybackState, PlayerCommand};

pub trait Player: Send {
    fn title(&self) -> &str;
    fn frame(&self) -> Option<&Pixmap>;
    fn poll(&mut self, size: [u32; 2]) -> Result<Option<(f64, f64, PlaybackState)>, &'static str>;
    fn command(&self, c: PlayerCommand);
}
#[derive(Default)]
pub(super) struct Media {
    player: Option<Box<dyn Player>>,
    state: PlaybackState,
    time: f64,
    duration: f64,
}
fn stamp(seconds: f64) -> String {
    let s = seconds as u64;
    format!("{}:{:02}", s / 60, s % 60)
}
impl Media {
    pub fn show(&mut self, ui: &mut Ui, b: Rect, app: App, store: &mut Store, _id: u64) {
        let audio = app == Music;
        let t = ui.theme;
        let cover = r(b.x, b.y, b.w, (b.h - 98.).max(24.));
        let foot = r(b.x, b.bottom() - 36., b.w, 36.);
        let active = self.player.is_some();
        let open = if active { cell(foot, 0, 2) } else { foot };
        if button(
            ui,
            open,
            if active {
                "更换文件"
            } else if audio {
                "选择音乐"
            } else {
                "选择视频"
            },
            !active,
        ) {
            if let Some(pick) = store.player {
                if let Some(player) = pick(audio) {
                    *self = Self {
                        player: Some(player),
                        ..Default::default()
                    };
                    ui.request_redraw()
                }
            } else {
                store.intent = Some(if audio { "audio" } else { "video" }.into())
            }
        }
        if let Some(player) = &mut self.player {
            let scale = ui.paint.scale().min(1280. / cover.w).min(900. / cover.h);
            match player.poll([(cover.w * scale) as u32, (cover.h * scale) as u32]) {
                Ok(Some((p, d, s))) => {
                    self.time = p;
                    self.duration = d;
                    self.state = s
                }
                Ok(None) => {}
                Err(e) => {
                    store.message = e.into();
                    self.player = None;
                    ui.request_redraw();
                    return;
                }
            }
            let playing = self.state == PlaybackState::Playing;
            if button(
                ui,
                cell(foot, 1, 2),
                if playing { "暂停" } else { "播放" },
                true,
            ) {
                player.command(if playing {
                    PlayerCommand::Pause
                } else {
                    PlayerCommand::Play
                });
                self.state = PlaybackState::Loading;
            }
            if matches!(self.state, PlaybackState::Playing | PlaybackState::Loading) {
                ui.request_redraw_after(Duration::from_millis(if audio { 66 } else { 16 }));
            }
            let seek = r(b.x, foot.y - 25., b.w, 20.);
            let track = r(seek.x, seek.cy() - 2., seek.w, 4.);
            let touch = ui.canvas_input(seek);
            if self.duration > 0.
                && let Some([x, _]) = touch.drag_position.or(touch.tapped)
            {
                self.time = (((x - seek.x) / seek.w).clamp(0., 1.) as f64) * self.duration;
                player.command(PlayerCommand::Seek(self.time));
                ui.request_redraw_after(Duration::from_millis(100))
            }
            let played = seek.w * (self.time / self.duration.max(0.01)).clamp(0., 1.) as f32;
            ui.paint.rounded(track, 2., t.soft);
            ui.paint
                .rounded(r(track.x, track.y, played, 4.), 2., t.accent);
            ui.paint.circle(track.x + played, track.cy(), 5., t.accent);
            title(
                &mut ui.paint,
                r(b.x, cover.bottom() + 1., b.w - 110., 28.),
                player.title(),
                15.,
                t.text,
            );
            center(
                &mut ui.paint,
                r(b.right() - 110., cover.bottom(), 110., 28.),
                &format!("{} / {}", stamp(self.time), stamp(self.duration)),
                12.,
                t.muted,
            );
            if let Some(img) = player.frame() {
                ui.paint.image_fit(cover, img);
                return;
            }
        } else {
            center(
                &mut ui.paint,
                r(b.x, cover.bottom(), b.w, 52.),
                if audio {
                    "MP3   ·   FLAC   ·   M4A   ·   WAV"
                } else {
                    "MP4   ·   MOV   ·   WEBM   ·   MKV"
                },
                13.,
                t.muted,
            );
        }
        let (x, y, radius) = (cover.cx(), cover.cy(), cover.w.min(cover.h) * 0.46);
        ui.paint
            .smooth_rect(cover, 20., mix(t.surface, t.accent, 0.10));
        if audio {
            for (f, c) in [
                (1., INK),
                (0.87, 0x354266),
                (0.84, INK),
                (0.75, 0x354266),
                (0.72, INK),
                (0.4, t.accent),
                (0.09, t.surface),
            ] {
                ui.paint.circle(x, y, radius * f, c)
            }
            let phase = self.time as f32 * 2.;
            ui.paint.circle(
                x + phase.cos() * radius * 0.25,
                y + phase.sin() * radius * 0.25,
                3.,
                WHITE,
            )
        } else {
            icon(
                &mut ui.paint,
                Video,
                r(x - radius * 0.5, y - radius * 0.5, radius, radius),
                Date::default(),
            )
        }
    }
}

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod art;
mod audio;
mod piano;

use art::{Art, Icon, PINK};
use audio::{Music, Repeat};
use luma_ui::{Key, Rect, Text, Theme, Ui, Window};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

const SIZE: [u32; 2] = [1040, 720];
const FORMATS: &[&str] = &["mp3", "flac", "wav", "ogg", "m4a", "mp4"];

fn clock(seconds: f32) -> String {
    let t = seconds as u32;
    format!("{:02}:{:02}", t / 60, t % 60)
}

fn duration(time: Option<f32>) -> String {
    time.map(clock).unwrap_or_else(|| "--:--".into())
}

struct App {
    music: Music,
    art: Art,
    offset: usize,
    scroll: f32,
    reveal: bool,
    notice: Option<(String, Instant)>,
}

impl App {
    fn new() -> Self {
        Self {
            music: Music::new(),
            art: Art::new(),
            offset: 0,
            scroll: 0.,
            reveal: false,
            notice: None,
        }
    }

    fn import(&mut self, paths: &[PathBuf]) {
        if !paths.is_empty() && self.music.import(paths) > 0 {
            self.offset = self.music.tracks.len().saturating_sub(6);
            if !self.music.playing() {
                self.offset = self.offset.min(self.music.current);
            }
            self.reveal = false;
        }
    }

    fn show(&mut self, ui: &mut Ui) {
        let old = self.music.current;
        self.music.tick();
        self.import(ui.dropped_files());
        if ui.shortcut(Key::Space) {
            self.music.toggle();
        }
        if ui.shortcut(Key::Left) {
            self.music.seek(self.music.position - 5.);
        }
        if ui.shortcut(Key::Right) {
            self.music.seek(self.music.position + 5.);
        }
        self.reveal |= old != self.music.current;
        let screen = ui.content_bounds();
        let width = (screen.w - 88.).min(1250.);
        let x = screen.x + (screen.w - width) * 0.5;
        let h = (screen.h - 242.).clamp(390., 620.);
        let top = screen.y + (screen.h - h - 48.) * 0.5;
        let body = Rect::new(x, top, width, h);
        let col = (width * 0.417).min(h - 85.).round();
        let gap = (width * 0.068).round();
        let cover = Rect::new(x, body.cy() - (col + 85.) / 2., col, col);
        let list = Rect::new(cover.right() + gap, body.y, body.w - col - gap, body.h);

        if ui.style() == luma_ui::Style::CLASSIC {
            ui.theme = Theme {
                accent: art::ACCENT,
                hover: 0xe5daff,
                pressed: 0xaf9ced,
                text: art::INK,
                muted: art::DIM,
                soft: 0x413f54,
                ..Theme::DARK
            };
            self.art.backdrop(&mut ui.paint, self.music.track().cover);
        } else {
            ui.theme = ui.style().dark;
            ui.clear(ui.theme.background);
        }
        self.header(ui, x);
        self.now_playing(ui, cover);
        self.queue(ui, list);
        self.transport(ui, Rect::new(x, screen.bottom() - 134., width, 134.));
        if self.music.playing() {
            ui.request_redraw_after(Duration::from_millis(80));
        }
    }

    fn header(&mut self, ui: &mut Ui, x: f32) {
        let t = ui.theme;
        let classic = ui.style() == luma_ui::Style::CLASSIC;
        let y = 43.;
        let w = ui.bounds().w;
        let p = &mut ui.paint;
        for (i, h) in [11., 23., 32., 19., 10.].iter().enumerate() {
            let cx = x + 2. + i as f32 * 6.4;
            p.rounded(
                Rect::new(cx - 2.2, y - h * 0.5, 4.4, *h),
                2.2,
                if classic {
                    [0x9986fa, 0xb09aff, 0xcaacff, 0xe3b0e0, 0xffb8ce][i]
                } else {
                    luma_ui::mix(t.accent, t.text, i as f32 / 7.)
                },
            );
        }
        p.text(
            Rect::new(x + 43., y - 18., 190., 36.),
            "Luma Music",
            p.style().heading(23., t.text),
        );
        let add = Rect::new(w - x - 130., y - 19., 130., 38.);
        if ui.clickable(add, |p, hover, down| {
            let fill = if classic && !hover && !down {
                0xd2c5ff
            } else {
                luma_ui::controls::button_color(t, hover, down)
            };
            p.control(add, 19., fill);
            Icon::Plus.draw(p, add.x + 28., y, t.on_accent());
            p.text(
                Rect::new(add.x + 45., add.y, 82., add.h),
                "添加音乐",
                Text::new(14., t.on_accent()).bold(),
            );
        }) && let Some(paths) = rfd::FileDialog::new()
            .set_title("添加本地音乐")
            .add_filter("音频", FORMATS)
            .pick_files()
        {
            self.import(&paths);
        }
        let now = Instant::now();
        if !self.music.notice.is_empty() {
            self.notice = Some((
                std::mem::take(&mut self.music.notice),
                now + Duration::from_secs(4),
            ));
        }
        if let Some((message, until)) = &self.notice {
            if *until > now {
                ui.paint.text(
                    Rect::new(x + 205., y - 15., add.x - x - 225., 30.),
                    message,
                    Text::new(14., if classic { 0xe3cbef } else { t.muted }).right(),
                );
                ui.request_redraw_after(*until - now);
            } else {
                self.notice = None;
            }
        }
    }

    fn now_playing(&mut self, ui: &mut Ui, cover: Rect) {
        let t = ui.theme;
        let classic = ui.style() == luma_ui::Style::CLASSIC;
        let m = &mut self.music;
        let song = m.track();
        let p = &mut ui.paint;
        self.art.album(p, song.cover, cover);
        let y = cover.bottom() + 38.;
        p.text(
            Rect::new(cover.x, y - 21., cover.w - 46., 42.),
            &song.title,
            p.style().heading(28., t.text),
        );
        p.text(
            Rect::new(cover.x, y + 18., cover.w, 28.),
            &song.artist,
            Text::new(16., if classic { 0xc1bdd6 } else { t.muted }),
        );
        let liked = song.liked;
        if Icon::Heart(liked).button(
            ui,
            cover.right() - 17.,
            y + 3.,
            if liked { PINK } else { t.text },
        ) {
            m.tracks[m.current].liked = !liked;
        }
    }

    fn queue(&mut self, ui: &mut Ui, area: Rect) {
        let t = ui.theme;
        let classic = ui.style() == luma_ui::Style::CLASSIC;
        let m = &mut self.music;
        let y = area.y + 17.;
        let filter = Rect::new(area.right() - 98., area.y, 98., 34.);
        if ui.clickable(filter, |p, hover, _| {
            let c = if m.likes_only {
                PINK
            } else if hover {
                t.text
            } else {
                t.muted
            };
            Icon::Heart(m.likes_only).draw(p, filter.x + 20., y, c);
            p.text(
                Rect::new(filter.x + 40., filter.y, 58., 34.),
                "我喜欢",
                Text::new(14., c),
            );
        }) {
            m.likes_only = !m.likes_only;
            self.offset = 0;
        }
        let ids: Vec<_> = m
            .tracks
            .iter()
            .enumerate()
            .filter_map(|(id, song)| (!m.likes_only || song.liked).then_some(id))
            .collect();
        let p = &mut ui.paint;
        p.text(
            Rect::new(area.x, area.y, 96., 34.),
            "播放列表",
            p.style().heading(21., t.text),
        );
        let count = Rect::new(area.x + 98., y - 11., 38., 22.);
        p.rounded(count, 11., if classic { 0x333047 } else { t.soft });
        p.text(
            count,
            &ids.len().to_string(),
            Text::new(13., if classic { 0xd6cffa } else { t.accent })
                .bold()
                .center(),
        );
        if ids.is_empty() {
            Icon::Heart(false).draw(p, area.cx(), area.cy() - 12., t.accent);
            p.text(
                Rect::new(area.x, area.cy() + 10., area.w, 28.),
                "点亮歌曲旁的爱心来收藏",
                Text::new(15., t.muted).center(),
            );
        }
        let rows = 6;
        if self.reveal {
            if let Some(at) = ids.iter().position(|&i| i == m.current) {
                self.offset = self.offset.min(at).max((at + 1).saturating_sub(rows));
            }
            self.reveal = false;
        }
        if ids.len() > rows {
            self.scroll -= ui.scroll_delta();
            let motion = self.scroll.trunc() as isize;
            self.scroll -= motion as f32;
            self.offset = self.offset.saturating_add_signed(motion);
            for d in [-1, 1] {
                let x = area.cx() + d as f32 * 20.;
                if ui.clickable(Rect::new(x - 15., y - 15., 30., 30.), |p, hover, _| {
                    let dy = d as f32 * 3.;
                    p.line(
                        &[(x - 5., y - dy), (x, y + dy), (x + 5., y - dy)],
                        1.8,
                        if hover { t.text } else { t.muted },
                    );
                }) {
                    self.offset = self.offset.saturating_add_signed(rows as isize * d);
                }
            }
        }
        self.offset = self.offset.min(ids.len().saturating_sub(rows));
        let highlight = if classic { 0xd4c4ff } else { t.accent };
        let pitch = (area.h - 45.) / rows as f32;
        for (i, &id) in ids.iter().skip(self.offset).take(rows).enumerate() {
            let r = Rect::new(area.x, area.y + 47. + pitch * i as f32, area.w, pitch - 4.);
            let cy = r.cy();
            let active = id == m.current;
            let song = &m.tracks[id];
            let play = Rect::new(r.x, r.y, r.w - 51., r.h);
            let like = Rect::new(r.right() - 51., r.y, 51., r.h);
            let chosen = ui.clickable(play, |p, hover, _| {
                if active || hover {
                    let bg = match (classic, active, hover) {
                        (true, true, true) => 0x433761,
                        (true, true, false) => 0x352e52,
                        (true, false, _) => 0x28263c,
                        (false, true, _) => {
                            luma_ui::mix(t.soft, t.accent, if hover { 0.24 } else { 0.11 })
                        }
                        (false, false, _) => t.soft,
                    };
                    p.control(r, 13., bg);
                }
                let number = Rect::new(r.x + 4., cy - 12., 40., 24.);
                if active {
                    for (i, h) in [10., 18., 13., 7.].iter().enumerate() {
                        let h = if m.playing() {
                            11. + 7. * (m.position * 8. + i as f32 * 2.).sin()
                        } else {
                            *h
                        };
                        p.rounded(
                            Rect::new(number.cx() - 9. + i as f32 * 5., cy - h * 0.5, 3., h),
                            1.5,
                            t.accent,
                        );
                    }
                } else {
                    p.text(
                        number,
                        &format!("{:02}", i + self.offset + 1),
                        Text::new(13., t.muted).center(),
                    );
                }
                let size = (r.h - 14.).clamp(36., 48.);
                self.art.thumb(
                    p,
                    song.cover,
                    Rect::new(r.x + 47., cy - size / 2., size, size),
                );
                let tx = r.x + 47. + size + 15.;
                let tw = r.right() - tx - 118.;
                p.text(
                    Rect::new(tx, cy - 23., tw, 24.),
                    &song.title,
                    Text::new(16., if active { highlight } else { t.text }).bold(),
                );
                p.text(
                    Rect::new(tx, cy + 2., tw, 21.),
                    &song.artist,
                    Text::new(13., t.muted),
                );
                p.text(
                    Rect::new(r.right() - 114., cy - 12., 50., 24.),
                    &duration(song.duration),
                    Text::new(14., if active { highlight } else { t.muted }).right(),
                );
            });
            let liked = song.liked;
            if ui.clickable(like, |p, hover, _| {
                Icon::Heart(liked).draw(
                    p,
                    like.cx() - 2.,
                    cy,
                    if liked {
                        PINK
                    } else if hover {
                        t.text
                    } else {
                        if classic { 0x9996b1 } else { t.muted }
                    },
                );
            }) {
                m.tracks[id].liked = !liked;
            }
            if chosen {
                m.select(id);
            }
        }
    }

    fn transport(&mut self, ui: &mut Ui, r: Rect) {
        let t = ui.theme;
        let classic = ui.style() == luma_ui::Style::CLASSIC;
        let m = &mut self.music;
        let y = r.y + 23.;
        let center = r.cx();
        ui.paint.text(
            Rect::new(r.x, y - 12., 54., 24.),
            &clock(m.position),
            Text::new(14., t.text),
        );
        if let Some(total) = m.track().duration {
            let mut seconds = m.position.min(total);
            let seek = ui.at(Rect::new(r.x + 46., y - 14., r.w - 92., 28.), |ui| {
                ui.slider(&mut seconds, 0.0..=total)
            });
            if seek {
                m.seek(seconds);
            }
        } else {
            ui.paint.rounded(
                Rect::new(r.x + 56., y - 2., r.w - 112., 4.),
                2.,
                ui.theme.soft,
            );
        }
        ui.paint.text(
            Rect::new(r.right() - 54., y - 12., 54., 24.),
            &duration(m.track().duration),
            Text::new(14., t.muted).right(),
        );

        let y = r.y + 81.;
        Icon::Headphones.draw(&mut ui.paint, r.x + 10., y, t.muted);
        ui.paint.text(
            Rect::new(r.x + 34., y - 14., 185., 28.),
            &m.track().info,
            Text::new(14., t.muted),
        );
        if Icon::Shuffle.button(
            ui,
            center - 147.,
            y,
            if m.shuffle { t.accent } else { t.muted },
        ) {
            m.reshuffle();
            m.notice = if m.shuffle {
                "随机播放"
            } else {
                "顺序播放"
            }
            .into();
        }
        if m.shuffle {
            ui.paint.circle(center - 147., y + 16., 2., t.accent);
        }
        if Icon::Skip(-1.).button(ui, center - 79., y, t.text) {
            m.step(true);
            self.reveal = true;
        }
        if ui.clickable(
            Rect::new(center - 30., y - 30., 60., 60.),
            |p, hover, down| {
                p.circle(
                    center,
                    y,
                    if down { 28. } else { 30. },
                    if hover {
                        t.hover
                    } else {
                        if classic { 0xc4afff } else { t.accent }
                    },
                );
                let icon = if m.playing() { Icon::Pause } else { Icon::Play };
                icon.draw(p, center, y, t.on_accent());
            },
        ) {
            m.toggle();
        }
        if Icon::Skip(1.).button(ui, center + 79., y, t.text) {
            m.step(false);
            self.reveal = true;
        }
        if Icon::Repeat(m.repeat == Repeat::One).button(
            ui,
            center + 147.,
            y,
            if m.repeat != Repeat::Off {
                t.accent
            } else {
                t.muted
            },
        ) {
            m.repeat.cycle();
            m.notice = match m.repeat {
                Repeat::All => "列表循环",
                Repeat::One => "单曲循环",
                Repeat::Off => "循环已关闭",
            }
            .into();
        }
        if m.repeat != Repeat::Off {
            ui.paint.circle(center + 147., y + 16., 2., t.accent);
        }

        let vol_width = (r.w * 0.128).clamp(90., 140.);
        if Icon::Speaker(m.muted || m.volume == 0.).button(
            ui,
            r.right() - vol_width - 20.,
            y,
            t.text,
        ) {
            m.muted = !m.muted;
            if m.volume == 0. {
                m.volume = 0.5;
                m.muted = false;
            }
            m.apply_volume();
        }
        let mut v = if m.muted { 0. } else { m.volume };
        if ui.at(
            Rect::new(r.right() - vol_width + 8., y - 14., vol_width, 28.),
            |ui| ui.slider(&mut v, 0.0..=1.),
        ) {
            m.volume = v;
            m.muted = false;
            m.apply_volume();
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new();
    let mut args = std::env::args_os().skip(1).peekable();
    if args.next_if(|arg| arg == "--snapshot").is_some() {
        let file = args.next().ok_or("missing output PNG path")?;
        let mut pixels = luma_ui::Pixmap::new(SIZE[0] * 2, SIZE[1] * 2).unwrap();
        luma_ui::Context::default().render(&mut pixels, 2., |ui| app.show(ui));
        pixels.save_png(file)?;
        return Ok(());
    }
    app.import(&args.map(PathBuf::from).collect::<Vec<_>>());
    Window::new("Luma Music", SIZE)
        .with_style_switch()
        .min_size([860, 640])
        .run(|ui| app.show(ui))
}

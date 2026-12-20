//! Public progressive streams and time-indexed comments. Never pass the
//! account cookie to a decoder or a CDN. Each selection owns its own inbox.
use super::{VideoMap, VideoPlayer, feed};
use luma_ui::{Key, Pixmap, Rect, Text, Ui};
use std::{
    collections::VecDeque,
    io::Read,
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlaybackState {
    #[default]
    Loading,
    Playing,
    Paused,
    Ended,
    Failed,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlayerCommand {
    Play,
    Pause,
    Seek(f64),
}

const LIMIT: usize = 4096;
fn stream_url(s: &str) -> Option<String> {
    if s.len() >= LIMIT || !s.bytes().all(|b| b.is_ascii_graphic()) || s.contains(['\\', '#']) {
        return None;
    }
    let url = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))?;
    let (host, path) = url.split_once('/')?;
    if !host.ends_with(".bilivideo.com")
        || !host
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.'))
        || !path.split('?').next()?.ends_with(".mp4")
    {
        return None;
    }
    let https = format!("https://{url}");
    (https.len() < LIMIT).then_some(https)
}
#[derive(Default)]
struct Sources {
    primary: Option<String>,
    backups: VecDeque<String>,
}

impl Sources {
    fn from_part(part: &serde_json::Value) -> Result<Self, &'static str> {
        let mut urls = VecDeque::new();
        for url in std::iter::once(&part["url"])
            .chain(part["backup_url"].as_array().into_iter().flatten())
            .filter_map(serde_json::Value::as_str)
            .filter_map(stream_url)
        {
            if !urls.contains(&url) {
                urls.push_back(url);
                if urls.len() == 3 {
                    break;
                }
            }
        }
        let primary = urls.pop_front().ok_or("视频地址不可用")?;
        Ok(Self {
            primary: Some(primary),
            backups: urls,
        })
    }
}

fn resolve(video: VideoPlayer) -> Result<(Sources, u64, f32), &'static str> {
    let bv = video.id();
    let agent = feed::client();
    let (info, _) = feed::get(
        &agent,
        &format!("https://api.bilibili.com/x/web-interface/view?bvid={bv}"),
        None,
    )?;
    let cid = info["cid"]
        .as_u64()
        .filter(|n| *n > 0)
        .ok_or("没有可播放的分集")?;
    let (play, _) = feed::get(
        &agent,
        &format!(
            "https://api.bilibili.com/x/player/playurl?bvid={bv}&cid={cid}&fnval=1&fnver=0&qn=64"
        ),
        None,
    )?;
    let parts = play["durl"]
        .as_array()
        .filter(|p| p.len() == 1)
        .ok_or("该视频不提供公开的单段 MP4")?;
    let sources = Sources::from_part(&parts[0])?;
    let dims = &info["dimension"];
    let width = dims["width"].as_u64().unwrap_or(16) as f32;
    let height = dims["height"].as_u64().unwrap_or(9) as f32;
    let aspect = if dims["rotate"] == 1 {
        height / width.max(1.)
    } else {
        width / height.max(1.)
    };
    Ok((sources, cid, aspect.clamp(0.25, 4.)))
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Scroll,
    Top,
    Bottom,
}
struct Comment {
    time: f64,
    mode: Mode,
    color: u32,
    text: String,
    lane: usize,
    width: f32,
}
fn parse_comments(data: &str) -> Vec<Comment> {
    let Ok(doc) = roxmltree::Document::parse_with_options(
        data,
        roxmltree::ParsingOptions {
            nodes_limit: 30000,
            ..Default::default()
        },
    ) else {
        return vec![];
    };
    let mut result: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("d"))
        .filter_map(|n| {
            let mut p = n.attribute("p")?.split(',');
            let time = p.next()?.parse::<f64>().ok()?;
            if !(0.0..=86400.).contains(&time) {
                return None;
            }
            let mode = match p.next()? {
                "1" | "2" | "3" => Mode::Scroll,
                "4" => Mode::Bottom,
                "5" => Mode::Top,
                _ => return None,
            };
            let color = p.nth(1)?.parse::<u32>().ok()? & 0xffffff;
            let text: String = n
                .text()?
                .trim()
                .chars()
                .filter(|c| !c.is_control())
                .take(64)
                .collect();
            if text.is_empty() {
                return None;
            }
            Some(Comment {
                time,
                mode,
                color,
                text,
                lane: 0,
                width: 0.,
            })
        })
        .take(4000)
        .collect();
    result.sort_by(|a, b| a.time.total_cmp(&b.time));
    result
}
fn comments(cid: u64) -> Option<Vec<Comment>> {
    let mut res = feed::client()
        .get(format!(
            "https://api.bilibili.com/x/v1/dm/list.so?oid={cid}"
        ))
        .header("Referer", "https://www.bilibili.com/")
        .call()
        .ok()?;
    let deflate = res
        .headers()
        .get("content-encoding")
        .is_some_and(|v| v == "deflate");
    let bytes = res
        .body_mut()
        .with_config()
        .limit(2_000_000)
        .read_to_vec()
        .ok()?;
    let mut xml = String::new();
    if deflate {
        flate2::read::DeflateDecoder::new(bytes.as_slice())
            .take(4_000_000)
            .read_to_string(&mut xml)
            .ok()?;
    } else {
        xml = String::from_utf8(bytes).ok()?;
    }
    Some(parse_comments(&xml))
}

enum Reply {
    Media(Result<(Sources, f32), &'static str>),
    Comments(Vec<Comment>),
}

#[derive(Default)]
struct Timeline {
    items: Vec<Comment>,
    size: [f32; 2],
    speed: f32,
    font: f32,
}
impl Timeline {
    fn arrange(&mut self, rect: Rect) {
        self.size = [rect.w, rect.h];
        self.font = (rect.w * 0.025).clamp(16., 26.);
        self.speed = (rect.w / 6.).max(105.);
        let rows = ((rect.h * 0.55 / (self.font + 7.)) as usize).clamp(1, 12);
        let mut free = vec![0.; rows + 1];
        for c in &mut self.items {
            c.width = c.text.chars().count() as f32 * self.font * 1.1 + 8.;
            let range = match c.mode {
                Mode::Bottom => rows..rows + 1,
                Mode::Top => 0..1,
                Mode::Scroll => usize::from(rows > 1)..rows,
            };
            c.lane = usize::MAX;
            if let Some(lane) = range.into_iter().find(|&j| free[j] <= c.time) {
                c.lane = lane;
                free[lane] = c.time
                    + if c.mode == Mode::Scroll {
                        (c.width + 28.) as f64 / self.speed as f64
                    } else {
                        4.
                    };
            }
        }
    }
    fn draw(&mut self, ui: &mut Ui, rect: Rect, time: f64) {
        if self.size != [rect.w, rect.h] {
            self.arrange(rect);
        }
        let speed = self.speed;
        let font = self.font;
        let a = self.items.partition_point(|c| c.time < time - 26.);
        let b = self.items.partition_point(|c| c.time <= time);
        for c in &self.items[a..b] {
            if c.lane == usize::MAX {
                continue;
            }
            let age = (time - c.time) as f32;
            if c.mode != Mode::Scroll && age >= 4. {
                continue;
            }
            let x = if c.mode == Mode::Scroll {
                rect.right() - age * speed
            } else {
                rect.cx() - ui.paint.measure(&c.text, Text::new(font, c.color).bold()) / 2.
            };
            if x + c.width < rect.x {
                continue;
            }
            let y = if c.mode == Mode::Bottom {
                rect.bottom() - font - 15.
            } else {
                rect.y + 6. + (font + 7.) * c.lane as f32
            };
            if y + font + 6. > rect.bottom() {
                continue;
            }
            let line = Rect::new(rect.x, y, rect.w, font + 6.);
            let outline = if c.color < 0x333333 {
                0xffffff
            } else {
                0x181818
            };
            ui.paint.text_at(
                Rect { y: y + 1.4, ..line },
                &c.text,
                Text::new(font, outline).bold(),
                x - rect.x + 1.4,
            );
            ui.paint
                .text_at(line, &c.text, Text::new(font, c.color).bold(), x - rect.x);
        }
    }
}

pub(super) struct Session {
    rx: mpsc::Receiver<Reply>,
    sources: Sources,
    error: Option<&'static str>,
    timeline: Timeline,
    enabled: bool,
    state: PlaybackState,
    aspect: f32,
    position: f64,
    duration: f64,
    updated: Instant,
    command: Option<PlayerCommand>,
}
impl Session {
    fn start(video: VideoPlayer) -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || match resolve(video) {
            Ok((sources, cid, aspect)) => {
                if tx.send(Reply::Media(Ok((sources, aspect)))).is_ok()
                    && let Some(comments) = comments(cid)
                {
                    let _ = tx.send(Reply::Comments(comments));
                }
            }
            Err(e) => {
                let _ = tx.send(Reply::Media(Err(e)));
            }
        });
        Self {
            rx,
            sources: Sources::default(),
            error: None,
            timeline: Default::default(),
            enabled: true,
            state: PlaybackState::Loading,
            aspect: 16. / 9.,
            position: 0.,
            duration: 0.,
            updated: Instant::now(),
            command: None,
        }
    }
    fn clock(&self) -> f64 {
        let drift = if self.state == PlaybackState::Playing {
            self.updated.elapsed().as_secs_f64().min(1.)
        } else {
            0.
        };
        (self.position + drift).min(self.duration.max(self.position))
    }
    fn draw(&mut self, ui: &mut Ui, stage: Rect, frame: Option<&Pixmap>, bottom: f32) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Reply::Media(Ok((sources, aspect))) => {
                    self.sources = sources;
                    self.aspect = aspect;
                }
                Reply::Media(Err(e)) => self.error = Some(e),
                Reply::Comments(items) => {
                    self.timeline = Timeline {
                        items,
                        ..Default::default()
                    }
                }
            }
        }
        if self.state == PlaybackState::Loading && self.updated.elapsed().as_secs() > 25 {
            self.error = Some("视频加载超时，请返回重试");
        }
        if let Some(e) = self.error {
            ui.paint.rounded(stage, 0., 0x141414);
            ui.paint.text(stage, e, Text::new(15., 0xffffff).center());
            return;
        }
        if self.state == PlaybackState::Loading {
            ui.request_redraw_after(Duration::from_millis(25));
            let msg = Rect::new(stage.cx() - 72., stage.cy() - 20., 144., 40.);
            ui.paint.control(msg, 14., 0x202020);
            ui.paint
                .text(msg, "正在加载视频", Text::new(15., 0xffffff).center());
            return;
        }
        let area = Rect::new(stage.x, stage.y, stage.w, (stage.h - 48. - bottom).max(1.));
        let bar = Rect::new(stage.x, area.bottom(), stage.w, 48. + bottom);
        ui.paint.rounded(bar, 0., 0x161616);
        if let Some(image) = frame {
            ui.paint.sprite(area, area, image, true);
        } else {
            ui.paint.transparent_rect(area);
        }
        let time = self.clock();
        if self.enabled {
            // Keep comments on the picture even in a portrait viewport.
            let height = (area.w / self.aspect).min(area.h);
            let picture = Rect::new(area.x, area.cy() - height * 0.5, area.w, height);
            self.timeline.draw(ui, picture, time);
        }
        let playing = self.state == PlaybackState::Playing;
        let btn = Rect::new(bar.x + 8., bar.y + 5., 57., 38.);
        let dm = Rect::new(bar.right() - 71., bar.y + 5., 63., 38.);
        let toggle = |ui: &mut Ui, r: Rect, title: &str, on: bool| {
            ui.clickable_at(r, |p, over, _| {
                p.control(
                    r,
                    13.,
                    if on {
                        0xb95136
                    } else if over {
                        0x494949
                    } else {
                        0x2e2d2b
                    },
                );
                p.text(r, title, Text::new(14., 0xffffff).center());
            })
        };
        if toggle(
            ui,
            btn,
            if playing {
                "暂停"
            } else if self.state == PlaybackState::Ended {
                "重播"
            } else {
                "播放"
            },
            false,
        ) || ui.clickable_at(area, |_, _, _| {})
            || ui.shortcut(Key::Space)
        {
            self.command = Some(if playing {
                PlayerCommand::Pause
            } else {
                PlayerCommand::Play
            });
            ui.request_redraw();
        }
        if toggle(ui, dm, "弹幕", self.enabled) {
            self.enabled = !self.enabled;
            ui.request_redraw();
        }
        let label_width = if stage.w >= 480. { 116. } else { 0. };
        let seek = Rect::new(
            btn.right() + 13.,
            btn.y,
            dm.x - btn.right() - 26. - label_width,
            btn.h,
        );
        let input = ui.canvas_input(seek);
        let mut pct = (time / self.duration.max(0.01)).clamp(0., 1.) as f32;
        if let Some([x, _]) = input.tapped.or(input.drag_position).or(input.contact)
            && self.duration > 0.
        {
            pct = ((x - seek.x) / seek.w).clamp(0., 1.);
            if input.released || input.tapped.is_some() {
                self.command = Some(PlayerCommand::Seek(pct as f64 * self.duration));
                ui.request_redraw();
            }
        }
        let track = Rect::new(seek.x, seek.cy() - 2., seek.w, 4.);
        ui.paint.rounded(track, 2., 0x5a5958);
        ui.paint.rounded(
            Rect {
                w: seek.w * pct,
                ..track
            },
            2.,
            0xe38060,
        );
        ui.paint
            .circle(seek.x + seek.w * pct, seek.cy(), 5., 0xffffff);
        if label_width > 0. {
            let stamp = |t: f64| format!("{:02}:{:02}", t as u64 / 60, t as u64 % 60);
            ui.paint.text(
                Rect::new(seek.right(), btn.y, label_width, btn.h),
                &format!("{} / {}", stamp(time), stamp(self.duration)),
                Text::new(13., 0xffffff).center(),
            );
        }
        if playing {
            if self.enabled && !self.timeline.items.is_empty() {
                ui.request_animation_frame();
            } else {
                // Native video continues independently when comments are off.
                // Desktop needs frame copies, mobile only needs the progress bar.
                ui.request_redraw_after(Duration::from_millis(if frame.is_some() {
                    16
                } else {
                    90
                }));
            }
        }
    }
}
impl VideoMap {
    pub fn native_player(&mut self, ui: &mut Ui, frame: Option<&Pixmap>) {
        let Some(stage) = self.player_area() else {
            return;
        };
        if let Some(request) = self.take_player() {
            self.media = Some(Session::start(request));
        }
        if let Some(s) = &mut self.media {
            let bottom = self
                .player_safe
                .map_or(0., |r| (stage.bottom() - r.bottom()).max(0.));
            s.draw(ui, stage, frame, bottom);
        }
    }
    pub fn take_stream(&mut self) -> Option<String> {
        self.media.as_mut()?.sources.primary.take()
    }
    /// The normal stream stays one-shot for hosts that poll it every frame.
    pub fn take_backup_stream(&mut self) -> Option<String> {
        self.media.as_mut()?.sources.backups.pop_front()
    }
    pub fn take_command(&mut self) -> Option<PlayerCommand> {
        self.media.as_mut()?.command.take()
    }
    pub fn video_ready(&self) -> bool {
        self.media
            .as_ref()
            .is_some_and(|s| s.state != PlaybackState::Loading || s.error.is_some())
    }
    pub fn playback(&mut self, position: f64, duration: f64, state: PlaybackState) {
        if let Some(s) = &mut self.media {
            if state == PlaybackState::Failed {
                s.error = Some("视频播放失败，请返回重试");
            }
            if position.is_finite() && duration.is_finite() {
                s.position = position.max(0.);
                s.duration = duration.max(0.);
                s.state = state;
                if state != PlaybackState::Loading {
                    s.updated = Instant::now();
                }
            }
        }
    }
    pub fn playback_error(&mut self, error: &'static str) {
        if let Some(s) = &mut self.media {
            s.error = Some(error);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fallbacks_are_validated_distinct_and_bounded() {
        let sources = Sources::from_part(&serde_json::json!({
            "url": "http://a.bilivideo.com/v.mp4?sig=%2F",
            "backup_url": [
                "https://a.bilivideo.com/v.mp4?sig=%2F",
                "https://untrusted.example/v.mp4",
                "http://b.bilivideo.com/v.mp4",
                "https://c.bilivideo.com/v.mp4",
                "https://d.bilivideo.com/v.mp4"
            ]
        }))
        .unwrap();
        assert_eq!(
            sources.primary.as_deref(),
            Some("https://a.bilivideo.com/v.mp4?sig=%2F")
        );
        assert_eq!(
            sources.backups,
            [
                "https://b.bilivideo.com/v.mp4",
                "https://c.bilivideo.com/v.mp4"
            ]
        );
        assert!(Sources::from_part(&serde_json::json!({"url":"file:///v.mp4"})).is_err());
    }

    #[test]
    fn rejects_non_media_and_untrusted_hosts() {
        for bad in [
            "file:///tmp/x.mp4",
            "https://evilbilivideo.com/test.mp4",
            "https://a.bilivideo.com@evil.com/x.mp4",
            "https://a.bilivideo.com/site.html",
            "https://trusted:443.bilivideo.com/x.mp4",
            "https://a.bilivideo.com/x.mp4\n",
        ] {
            assert!(stream_url(bad).is_none());
        }
        assert_eq!(
            stream_url("http://a.bilivideo.com/movie.mp4?x=1").unwrap(),
            "https://a.bilivideo.com/movie.mp4?x=1"
        );
    }
    #[test]
    fn scrolling_comments_cannot_cross_the_side_navigation() {
        let mut timeline = Timeline {
            items: parse_comments(r#"<i><d p="0,1,25,16777215">Luma video canvas</d></i>"#),
            ..Default::default()
        };
        let mut ctx = luma_ui::Context::default();
        let mut image = Pixmap::new(640, 320).unwrap();
        ctx.render(&mut image, 1., |ui| {
            ui.clear(0);
            timeline.draw(ui, Rect::new(76., 40., 520., 200.), 5.5);
        });
        let mut visible = false;
        for (i, p) in image.data().as_chunks::<4>().0.iter().enumerate() {
            if p[0] != 0 {
                assert!((76..596).contains(&(i % 640)));
                visible = true;
            }
        }
        assert!(visible);
    }
    #[test]
    fn timed_comments_relayout_and_rewind_without_replaying_expired_rows() {
        let items = parse_comments(
            r#"<i>
           <d p="4,4,25,16777215">Bottom</d>
           <d p="0.8,1,25,256">A &amp; B</d>
           <d p="0.7,5,25,123">Title</d>
           <d p="0.8,1,25,256">Next</d>
           <d p="0.9,7,25,0">Ignore advanced animation</d>
           <d p="NaN,1,25,0">Invalid</d>
        </i>"#,
        );
        assert_eq!(items.len(), 4);
        assert_eq!(items[1].text, "A & B");
        let mut t = Timeline {
            items,
            ..Default::default()
        };
        let mut ctx = luma_ui::Context::default();
        let mut image = Pixmap::new(600, 320).unwrap();
        let mut frame = |time| {
            ctx.render(&mut image, 1., |ui| {
                ui.clear(0);
                t.draw(ui, ui.bounds(), time);
            });
            image.data().to_owned()
        };
        let first = frame(2.);
        assert_eq!(first, frame(2.));
        assert_ne!(first, frame(5.));
        assert_eq!(frame(0.), frame(40.));
        assert_eq!(frame(2.), first);
        assert_ne!(t.items[1].lane, t.items[2].lane);
        t.arrange(Rect::new(0., 0., 300., 160.));
        assert_eq!(t.size, [300., 160.]);
    }
    #[test]
    #[ignore = "queries public metadata and timed comments only"]
    fn live_stream_metadata() {
        let client = feed::client();
        let (items, _) = feed::get(
            &client,
            "https://api.bilibili.com/x/web-interface/popular?pn=1&ps=20",
            None,
        )
        .unwrap();
        let p = VideoPlayer::bilibili(items["list"][0]["bvid"].as_str().unwrap()).unwrap();
        let (sources, cid, aspect) = resolve(p).unwrap();
        assert!(stream_url(&sources.primary.unwrap()).is_some());
        let items = comments(cid).expect("comments");
        println!(
            "Public MP4 metadata, ratio {aspect:.2}, {} comments",
            items.len()
        );
    }
}

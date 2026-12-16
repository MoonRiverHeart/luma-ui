use crate::piano::Piano;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use std::{
    fs::File,
    hash::{BuildHasher, RandomState},
    path::{Path, PathBuf},
    time::Duration,
};

type Audio = Box<dyn Source + Send>;

enum Origin {
    Score(Piano, f32),
    Local(PathBuf),
}

pub struct Track {
    pub title: String,
    pub artist: String,
    pub cover: usize,
    pub duration: Option<f32>,
    pub info: String,
    pub liked: bool,
    origin: Origin,
}

fn decode(path: &Path) -> Option<Audio> {
    if !path.is_file() {
        return None;
    }
    Some(Box::new(Decoder::try_from(File::open(path).ok()?).ok()?))
}

impl Track {
    fn local(path: PathBuf, cover: usize) -> Option<Self> {
        let audio = decode(&path)?;
        let stem = path.file_stem()?.to_string_lossy();
        let (artist, title) = stem.split_once(" - ").unwrap_or(("本地音乐", &stem));
        let format = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_uppercase();
        Some(Self {
            title: title.to_string(),
            artist: artist.to_string(),
            cover,
            duration: audio.total_duration().map(|d| d.as_secs_f32()),
            info: format!("{}   ·   {} Hz", format, audio.sample_rate()),
            liked: false,
            origin: Origin::Local(path),
        })
    }

    fn open(&self) -> Option<Audio> {
        match &self.origin {
            Origin::Score(score, gain) => Some(Box::new(score.clone().amplify(*gain))),
            Origin::Local(path) => decode(path),
        }
    }
}

fn scores() -> Vec<Track> {
    // Trim the louder scores to reduce jumps between solo and chordal passages.
    let gains = [1., 0.70, 0.64, 0.95, 0.70, 0.46];
    let pieces: [(&str, &str, &str, &[u8]); 6] = [
        (
            "致爱丽丝",
            "Ludwig van Beethoven",
            "WoO 59",
            include_bytes!("assets/931.mid"),
        ),
        (
            "梦幻曲",
            "Robert Schumann",
            "Op. 15, No. 7",
            include_bytes!("assets/504.mid"),
        ),
        (
            "E 小调前奏曲",
            "Frédéric Chopin",
            "Op. 28, No. 4",
            include_bytes!("assets/468.mid"),
        ),
        (
            "C 大调前奏曲",
            "Johann Sebastian Bach",
            "BWV 846",
            include_bytes!("assets/2206.mid"),
        ),
        (
            "第一号阿拉伯风格曲",
            "Claude Debussy",
            "L. 66, No. 1",
            include_bytes!("assets/1777.mid"),
        ),
        (
            "枫叶拉格",
            "Scott Joplin",
            "1899",
            include_bytes!("assets/23.mid"),
        ),
    ];
    pieces
        .iter()
        .enumerate()
        .map(|(cover, &(title, artist, info, data))| {
            let piano = Piano::score(data);
            Track {
                title: title.into(),
                artist: artist.into(),
                cover,
                info: format!("合成钢琴  ·  {info}"),
                liked: false,
                duration: piano.total_duration().map(|d| d.as_secs_f32()),
                origin: Origin::Score(piano, gains[cover]),
            }
        })
        .collect()
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Repeat {
    Off,
    #[default]
    All,
    One,
}

impl Repeat {
    pub fn cycle(&mut self) {
        *self = match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        };
    }
}

pub struct Music {
    pub tracks: Vec<Track>,
    pub current: usize,
    pub position: f32,
    pub volume: f32,
    pub muted: bool,
    pub repeat: Repeat,
    pub shuffle: bool,
    pub likes_only: bool,
    pub notice: String,
    order: Vec<usize>,
    player: Option<Player>,
    device: Option<MixerDeviceSink>,
}

impl Music {
    pub fn new() -> Self {
        let tracks = scores();
        Self {
            order: (0..tracks.len()).collect(),
            tracks,
            current: 0,
            position: 0.,
            volume: 0.62,
            muted: false,
            repeat: Repeat::default(),
            shuffle: false,
            likes_only: false,
            notice: String::new(),
            player: None,
            device: None,
        }
    }

    pub fn playing(&self) -> bool {
        self.player.as_ref().is_some_and(|p| !p.is_paused())
    }

    pub fn track(&self) -> &Track {
        &self.tracks[self.current]
    }

    pub fn import(&mut self, paths: &[PathBuf]) -> usize {
        let old = self.tracks.len();
        for file in paths {
            let Ok(path) = file.canonicalize() else {
                continue;
            };
            if self
                .tracks
                .iter()
                .any(|t| matches!(&t.origin,Origin::Local(p) if p==&path))
            {
                continue;
            }
            if let Some(track) = Track::local(path, self.tracks.len() % 6) {
                self.order.push(self.tracks.len());
                self.tracks.push(track);
            }
        }
        let added = self.tracks.len() - old;
        self.notice = if added == 0 {
            "未添加，文件重复或无法解码".into()
        } else {
            self.likes_only = false;
            if !self.playing() {
                self.player = None;
                self.current = old;
                self.position = 0.;
            }
            match paths.len() - added {
                0 => format!("已添加 {added} 首本地音乐"),
                skipped => format!("已添加 {added} 首，跳过 {skipped} 首"),
            }
        };
        added
    }

    pub fn reshuffle(&mut self) {
        self.shuffle = !self.shuffle;
        self.order.sort_unstable();
        if self.shuffle {
            let seed = RandomState::new();
            self.order
                .sort_by_cached_key(|id| (*id != self.current, seed.hash_one(id)));
        }
    }

    // A fixed permutation makes Previous retrace the same shuffled queue.
    fn next(&self, backward: bool, automatic: bool) -> Option<usize> {
        if automatic && self.repeat == Repeat::One {
            return Some(self.current);
        }
        let at = self.order.iter().position(|&id| id == self.current)?;
        let n = self.order.len();
        let filter = self.likes_only && self.tracks.iter().any(|t| t.liked);
        for step in 1..=n {
            if automatic && self.repeat == Repeat::Off && at + step >= n {
                break;
            }
            let index = if backward {
                (at + n - step) % n
            } else {
                (at + step) % n
            };
            let id = self.order[index];
            if !filter || self.tracks[id].liked {
                return Some(id);
            }
        }
        None
    }

    pub fn step(&mut self, backward: bool) {
        if let Some(id) = self.next(backward, false) {
            self.start(id, 0.);
        }
    }

    pub fn toggle(&mut self) {
        if let Some(player) = &self.player
            && !player.empty()
        {
            if player.is_paused() {
                player.play();
            } else {
                player.pause();
                self.position = player.get_pos().as_secs_f32();
            }
        } else {
            let at = if self.track().duration.is_some_and(|d| self.position >= d) {
                0.
            } else {
                self.position
            };
            self.start(self.current, at);
        }
    }

    pub fn select(&mut self, id: usize) {
        if id == self.current {
            self.toggle();
        } else {
            self.start(id, 0.);
        }
    }

    fn start(&mut self, id: usize, at: f32) {
        self.notice.clear();
        let Some(source) = self.tracks[id].open() else {
            self.notice = "文件已移动或无法解码".into();
            return;
        };
        if self.device.is_none() {
            let Ok(mut device) = DeviceSinkBuilder::open_default_sink() else {
                self.notice = "无法打开音频设备，请检查系统输出".into();
                return;
            };
            device.log_on_drop(false);
            self.device = Some(device);
        }
        let output = Player::connect_new(self.device.as_ref().unwrap().mixer());
        output.pause();
        output.append(source);
        self.player = Some(output);
        self.apply_volume();
        self.current = id;
        self.position = 0.;
        if at > 0. {
            self.seek(at);
        }
        self.player.as_ref().unwrap().play();
    }

    pub fn apply_volume(&self) {
        if let Some(player) = &self.player {
            player.set_volume(if self.muted {
                0.
            } else {
                self.volume * self.volume
            });
        }
    }

    pub fn seek(&mut self, pos: f32) {
        let Some(duration) = self.track().duration else {
            return;
        };
        let seconds = pos.clamp(0., duration);
        if let Some(player) = &self.player
            && !player.empty()
            && player.try_seek(Duration::from_secs_f32(seconds)).is_err()
        {
            self.notice = "当前文件不支持定位".into();
            return;
        }
        self.position = seconds;
    }

    pub fn tick(&mut self) {
        let Some(player) = &self.player else {
            return;
        };
        if player.is_paused() {
            return;
        }
        if player.empty() {
            self.player = None;
            self.position = 0.;
            if let Some(id) = self.next(false, true) {
                self.start(id, 0.);
            }
        } else {
            self.position = player.get_pos().as_secs_f32();
        }
    }
}

#[cfg(test)]
mod tests;

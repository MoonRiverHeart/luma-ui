//! A zoomable Bilibili library and a host-independent playback request.
//! Native decoders play the public media stream. Rust owns the clocked overlay.
mod art;
mod camera;
mod discussion;
mod expand;
mod feed;
mod layout;
mod media;
mod mix;
mod river;
mod session;
mod settings;
pub use media::{PlaybackState, PlayerCommand};
use session::Store;
mod view;
use camera::Camera;
use feed::{Network, Request, Update};
use luma_ui::{Pixmap, Rect, Ui};
use qrcodegen::QrCode;
use std::{
    thread,
    time::{Duration, Instant},
};

fn valid_bv(s: &str) -> bool {
    s.len() == 12 && s.starts_with("BV") && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// A public video selection, independent of the private feed session.
#[derive(Debug, Clone)]
pub struct VideoPlayer(String);
impl VideoPlayer {
    pub fn bilibili(bv: &str) -> Option<Self> {
        valid_bv(bv).then(|| Self(bv.into()))
    }
    pub fn id(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
enum Group {
    #[default]
    Recommend,
    Popular,
    Likes,
    Following,
}
impl Group {
    const ALL: [Self; 4] = [Self::Recommend, Self::Popular, Self::Likes, Self::Following];
    fn private(self) -> bool {
        matches!(self, Self::Likes | Self::Following)
    }
    fn name(self) -> &'static str {
        ["系统推荐", "当前热门", "我喜欢的", "我的关注"][self as usize]
    }
    fn short(self) -> &'static str {
        ["推荐", "热门", "喜欢", "关注"][self as usize]
    }
    fn color(self) -> u32 {
        [0x527eb7, 0xd67b3a, 0xc95380, 0x278c79][self as usize]
    }
}

struct Video {
    bv: String,
    title: String,
    author: String,
    pic: String,
    duration: String,
    views: String,
}
#[derive(Default)]
struct Layers {
    cover: Option<art::Cover>,
    detail: Option<art::Cover>,
    detail_failed: bool,
    dial: Option<art::Cover>,
    caption: Option<Pixmap>,
    loading: bool,
    failed: bool,
    stamp: u64,
    fx: f32,
    velocity: f32,
    appearance: Option<Instant>,
    hot: bool,
    last: Option<Instant>,
}
impl Layers {
    fn emphasis(&mut self, hot: bool, now: Instant) -> f32 {
        let dt = self
            .last
            .replace(now)
            .map_or(0., |v| now.duration_since(v).as_secs_f32())
            .min(0.033);
        self.hot = hot;
        let target = u8::from(hot) as f32;
        let k = 30.;
        let delta = self.fx - target;
        let drift = (self.velocity + k * delta) * dt;
        let decay = (-k * dt).exp();
        self.fx = target + (delta + drift) * decay;
        self.velocity = (self.velocity - k * drift) * decay;
        if (self.fx - target).abs() < 0.005 && self.velocity.abs() < 0.15 {
            self.velocity = 0.;
            self.fx = target;
        }
        self.fx
    }
    fn animated(&self) -> bool {
        self.fx != u8::from(self.hot) as f32
    }
}
struct Item {
    video: Video,
    layers: Layers,
}
#[derive(Default)]
struct Collection {
    items: Vec<Item>,
    badge: Option<(String, u32, Pixmap)>,
    error: Option<&'static str>,
    more: bool,
    stale_pages: u8,
}
impl Collection {
    fn receive(&mut self, result: Result<Vec<Video>, &'static str>, append: bool, more: bool) {
        let videos = match result {
            Err(e) => {
                self.error = Some(e);
                self.more = false;
                return;
            }
            Ok(videos) => videos,
        };
        self.error = None;
        let mut old = if append {
            Vec::new()
        } else {
            std::mem::take(&mut self.items)
        };
        let before = self.items.len();
        let empty = videos.is_empty();
        for video in videos {
            if self.items.iter().any(|i| i.video.bv == video.bv) {
                continue;
            }
            let cover = old
                .iter()
                .position(|i| i.video.bv == video.bv && i.video.pic == video.pic)
                .and_then(|i| old.swap_remove(i).layers.cover);
            self.items.push(Item {
                video,
                layers: Layers {
                    cover,
                    ..Default::default()
                },
            });
        }
        // Recommendations can echo the previous page once. Never spin on a stale feed.
        self.stale_pages = if append && before == self.items.len() {
            self.stale_pages + 1
        } else {
            0
        };
        self.more = more && !empty && self.stale_pages < 2;
    }
}

#[derive(Default)]
enum Login {
    #[default]
    Closed,
    Pending,
    Scan(Box<QrCode>, bool),
    Failed(&'static str),
    Account,
    Removing(thread::JoinHandle<bool>),
    RemoveFailed,
}
#[derive(Default)]
pub struct VideoMap {
    net: Option<Network>,
    page: u32,
    slots: mix::Slots,
    next_fetch: Option<Instant>,
    groups: [Collection; 4],
    camera: Camera,
    cells: Vec<layout::Cell>,
    group: Group,
    filter: Option<Group>,
    preferences: mix::Preferences,
    settings_open: bool,
    river: river::River,
    after_login: Option<Group>,
    blank_since: Option<Instant>,
    pending: bool,
    login: Login,
    user: Option<String>,
    saved: bool,
    expansion: Option<expand::Expansion>,
    media: Option<media::Session>,
    player_safe: Option<Rect>,
    frame: u64,
    theme: u32,
    preview: bool,
    placeholder: [Option<Pixmap>; 4],
    last_volume: Option<f32>,
    desktop: bool,
    dark: bool,
    discussion: discussion::Discussion,
}
impl VideoMap {
    /// Keep the pending QR poll alive while the phone switches to Bilibili
    /// for confirmation. Leaving the video page still cancels it.
    pub fn background(&mut self) {
        if matches!(self.login, Login::Pending | Login::Scan(..)) {
            self.river = Default::default();
            self.drop_layers();
        } else {
            self.suspend();
        }
    }
    pub fn suspend(&mut self) {
        self.blank_since = None;
        self.discussion = Default::default();
        self.settings_open = false;
        self.river = Default::default();
        self.expansion = None;
        self.media = None;
        self.cancel_login();
        self.drop_layers();
        if self.user.is_none() {
            self.net = None;
            self.page = 0;
        } else if let Some(n) = &self.net {
            n.cancel();
        }
        if self.pending {
            self.page = 0;
            self.pending = false;
        }
    }
    fn release_decorations(&mut self) {
        for item in self.groups.iter_mut().flat_map(|g| &mut g.items) {
            item.layers.dial = None;
            item.layers.caption = None;
            item.layers.detail = None;
            if item.layers.stamp != self.frame {
                item.layers.cover = None;
            }
        }
        self.river = Default::default();
    }
    fn drop_layers(&mut self) {
        for g in &mut self.groups {
            for item in &mut g.items {
                item.layers = Layers::default();
            }
        }
    }
    fn begin(&mut self, job: Request) {
        for group in &mut self.groups {
            for item in &mut group.items {
                item.layers.loading = false;
            }
        }
        let net = self.net.get_or_insert_with(|| Network::new(self.preview));
        self.pending = net.request(job);
        if !self.pending {
            self.login = Login::Failed("请求繁忙，请重试");
        }
    }
    pub fn refresh(&mut self) {
        self.next_fetch = None;
        self.page = self.page % 100 + 1;
        self.begin(Request::Refresh(self.page));
    }
    fn sign_in(&mut self) {
        self.login = Login::Pending;
        self.begin(Request::Login);
    }
    fn cancel_login(&mut self) {
        if matches!(self.login, Login::Removing(_) | Login::RemoveFailed) {
            return;
        }
        self.after_login = None;
        if !matches!(self.login, Login::Closed | Login::Account) && self.user.is_none() {
            self.net = None;
            self.page = 0;
            self.pending = false;
        }
        self.login = Login::Closed;
    }
    fn logout(&mut self) {
        // Detach the old worker immediately, including queued private results.
        self.net = None;
        self.groups = Default::default();
        self.slots = Default::default();
        self.discussion = Default::default();
        self.user = None;
        self.after_login = None;
        self.pending = false;
        if self.filter.is_some_and(Group::private) {
            self.filter = None;
        }
        self.page = 0;
        self.login = if self.saved {
            Login::Removing(thread::spawn(|| session::Device.write(None).is_ok()))
        } else {
            Login::Closed
        };
    }
    fn poll_logout(&mut self) {
        if let Login::Removing(job) = &self.login
            && job.is_finished()
            && let Login::Removing(job) = std::mem::take(&mut self.login)
        {
            if job.join().unwrap_or(false) {
                self.saved = false;
            } else {
                self.login = Login::RemoveFailed;
            }
        }
    }
    fn drain(&mut self) {
        while let Some(msg) = self.net.as_ref().and_then(Network::next) {
            match msg {
                Update::List(group, list, append, more) => {
                    if !append && list.is_ok() {
                        self.slots.clear();
                    }
                    let feed = &mut self.groups[group as usize];
                    feed.receive(list, append, more);
                    if append {
                        self.slots.trim(group, feed, &self.cells);
                    }
                }
                Update::Cover(group, bv, detail, pic) => {
                    if let Some(item) = self.groups[group as usize]
                        .items
                        .iter_mut()
                        .find(|i| i.video.bv == bv && i.layers.loading)
                    {
                        item.layers.loading = false;
                        if detail {
                            // Keep the existing thumbnail if the large request fails.
                            item.layers.detail_failed = pic.is_none();
                            item.layers.detail = pic;
                        } else {
                            item.layers.failed = pic.is_none();
                            item.layers.cover = pic;
                            item.layers.dial = None;
                        }
                    }
                }
                Update::Done => self.pending = false,
                Update::Code(code) => self.login = Login::Scan(code, false),
                Update::Scanned => {
                    if let Login::Scan(_, seen) = &mut self.login {
                        *seen = true;
                    }
                }
                Update::Error(e) => self.login = Login::Failed(e),
                Update::Expired => {
                    self.saved = true;
                    self.logout();
                    break;
                }
                Update::Restored(name) => {
                    self.user = Some(name);
                    self.saved = true;
                }
                Update::SignedIn(name, saved) => {
                    self.saved = saved;
                    self.user = Some(name);
                    if let Some(source) = self.after_login.take() {
                        self.apply_filter(Some(source));
                    }
                    self.login = Login::Closed;
                    self.page = 0;
                    self.refresh();
                }
            }
        }
    }
    /// For CLI snapshots only. The interactive path never waits for I/O.
    pub fn load_preview(&mut self, budget: Duration) {
        self.preview = true;
        self.refresh();
        let end = Instant::now() + budget;
        while Instant::now() < end {
            self.drain();
            let mut ready = true;
            for (group, item) in
                self.groups
                    .iter_mut()
                    .take(2)
                    .enumerate()
                    .flat_map(|(index, g)| {
                        g.items
                            .iter_mut()
                            .map(move |item| (Group::ALL[index], item))
                    })
            {
                if item.layers.cover.is_none() && !item.layers.failed {
                    ready = false;
                    if !item.layers.loading {
                        item.layers.loading =
                            self.net
                                .as_ref()
                                .unwrap()
                                .picture(group, &item.video, false);
                    }
                }
            }
            if ready && !self.pending {
                break;
            }
            thread::sleep(Duration::from_millis(15));
        }
    }
    pub fn set_dark(&mut self, dark: bool) {
        self.dark = dark;
    }
    pub fn show_app(&mut self, ui: &mut Ui, desktop: bool) {
        self.desktop = desktop;
        ui.dark_mode(self.dark || self.player_area().is_some());
        self.set_player_safe_area(ui.content_bounds());
        self.show(ui, ui.bounds());
    }
    pub fn show(&mut self, ui: &mut Ui, r: Rect) {
        self.show_canvas(ui, r);
        self.show_player(ui, self.video_ready());
    }
    /// Split drawing for hosts that paint their own navigation between layers.
    pub fn show_canvas(&mut self, ui: &mut Ui, r: Rect) {
        if let Some(e) = &mut self.expansion {
            e.layout(r, ui.bounds(), ui.paint.scale());
        }
        if self.covers_canvas() || r.w < 220. || r.h < 120. {
            self.blank_since = None;
            return;
        }
        self.poll_logout();
        if self.page == 0 && matches!(self.login, Login::Closed) {
            self.refresh()
        }
        self.frame += 1;
        self.drain();
        if self.theme != ui.theme.surface {
            self.theme = ui.theme.surface;
            self.placeholder = Default::default();
            for g in &mut self.groups {
                for i in &mut g.items {
                    i.layers.dial = None;
                    i.layers.caption = None;
                }
            }
        }
        if matches!(self.login, Login::Closed) {
            self.map(ui, r)
        } else {
            self.blank_since = None;
            self.account(ui, r)
        }
        if self.pending
            || matches!(self.login, Login::Removing(_))
            || self
                .groups
                .iter()
                .flat_map(|g| &g.items)
                .any(|i| i.layers.loading)
        {
            let delay = if matches!(self.login, Login::Scan(..)) {
                250
            } else {
                50
            };
            ui.request_redraw_after(Duration::from_millis(delay));
        }
    }
}

#[cfg(test)]
mod tests;

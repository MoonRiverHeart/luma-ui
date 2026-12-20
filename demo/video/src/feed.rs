//! Read-only Bilibili feeds. Only the account worker sees a session cookie.
//! Cover requests never carry credentials or follow a redirect.
use crate::{
    Group, Video,
    session::{self, Account, Device, EXPIRED, Session},
};
use image::{ImageReader, Limits};
use qrcodegen::{QrCode, QrCodeEcc};
use serde_json::Value;
use std::{
    io::Cursor,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};
use tiny_skia::Pixmap;
use ureq::Agent;

const API: &str = "https://api.bilibili.com";
const QR: &str = "https://passport.bilibili.com/x/passport-login/web/qrcode";
type Result<T> = std::result::Result<T, &'static str>;

pub enum Request {
    Refresh(u32),
    More([bool; 4]),
    Login,
}
pub enum Update {
    List(Group, Result<Vec<Video>>, bool, bool),
    Code(Box<QrCode>),
    Scanned,
    SignedIn(String, bool),
    Restored(String),
    Expired,
    Error(&'static str),
    Cover(Group, String, bool, Option<crate::art::Cover>),
    Done,
}
type Reply = (u64, Update);
type Cover = (u64, Group, String, String, bool);
pub struct Network {
    calls: SyncSender<(u64, Request)>,
    pictures: SyncSender<Cover>,
    updates: Receiver<Reply>,
    epoch: Arc<AtomicU64>,
}
impl Drop for Network {
    fn drop(&mut self) {
        self.cancel();
    }
}
impl Network {
    pub fn new(preview: bool) -> Self {
        let epoch = Arc::new(AtomicU64::new(0));
        let (tx, updates) = mpsc::sync_channel(12);
        let (calls, rx) = mpsc::sync_channel::<(u64, Request)>(2);
        let (pictures, jobs) = mpsc::sync_channel::<Cover>(4);
        let jobs = Arc::new(Mutex::new(jobs));
        let agent = client();
        for _ in 0..2 {
            let (tx, epoch, jobs, client) =
                (tx.clone(), epoch.clone(), jobs.clone(), agent.clone());
            thread::spawn(move || {
                loop {
                    let job = jobs.lock().unwrap().recv();
                    let Ok((id, group, bv, url, detail)) = job else {
                        break;
                    };
                    if id != epoch.load(Ordering::Relaxed) {
                        continue;
                    }
                    let picture = cover(&client, &url, detail).map(crate::art::disc);
                    if tx
                        .send((id, Update::Cover(group, bv, detail, picture)))
                        .is_err()
                    {
                        break;
                    }
                }
            });
        }
        let current = epoch.clone();
        thread::spawn(move || {
            let mut auth = Session::new(Device, preview);
            let mut pages = [0; 4];
            let mut offset = None;
            for (id, request) in rx {
                let live = || id == current.load(Ordering::Relaxed);
                let send = |v| live() && tx.send((id, v)).is_ok();
                if !live() {
                    continue;
                }
                let restored = auth.restore(|token| verify(&agent, token));
                if !live() {
                    continue;
                }
                if restored == Err(EXPIRED) {
                    send(Update::Expired);
                    continue;
                }
                match request {
                    Request::Login => {
                        // A click while restoring must not start a second QR flow.
                        if let Err(error) = restored {
                            send(Update::Error(error));
                        } else {
                            if auth.account.is_none() {
                                match login(&agent, &send, &live) {
                                    Ok(account) if live() => auth.accept(account),
                                    Err(error) => {
                                        send(Update::Error(error));
                                    }
                                    _ => continue,
                                }
                            }
                            if let Some(a) = &auth.account {
                                send(Update::SignedIn(a.name.clone(), auth.saved));
                            }
                        }
                    }
                    Request::Refresh(_) | Request::More(_) => {
                        let (mask, append) = match request {
                            Request::Refresh(page) => {
                                pages = [page, page, 1, 1];
                                offset = None;
                                ([true; 4], false)
                            }
                            Request::More(mask) => (mask, true),
                            Request::Login => unreachable!(),
                        };
                        if let Some(a) = &auth.account
                            && auth.saved
                        {
                            send(Update::Restored(a.name.clone()));
                        }
                        for group in Group::ALL {
                            if !live() {
                                break;
                            }
                            let index = group as usize;
                            if !mask[index] || (group.private() && auth.account.is_none()) {
                                continue;
                            }
                            let page = pages[index];
                            let list =
                                list(&agent, group, auth.account.as_ref(), page, &mut offset);
                            pages[index] += 1;
                            let more = match group {
                                Group::Likes => false,
                                Group::Following => offset.is_some(),
                                _ => true,
                            };
                            if auth.account.is_some() && matches!(list, Err(EXPIRED)) {
                                send(Update::Expired);
                                break;
                            }
                            if !send(Update::List(group, list, append, more)) {
                                break;
                            }
                        }
                    }
                }
                send(Update::Done);
            }
        });
        Self {
            calls,
            pictures,
            updates,
            epoch,
        }
    }
    pub fn cancel(&self) {
        self.epoch.fetch_add(1, Ordering::Relaxed);
    }
    pub fn request(&self, job: Request) -> bool {
        // Pagination leaves in-flight thumbnails and their replies intact.
        if !matches!(job, Request::More(_)) {
            self.cancel();
        }
        self.calls
            .try_send((self.epoch.load(Ordering::Relaxed), job))
            .is_ok()
    }
    pub fn picture(&self, group: Group, v: &Video, detail: bool) -> bool {
        self.pictures
            .try_send((
                self.epoch.load(Ordering::Relaxed),
                group,
                v.bv.clone(),
                v.pic.clone(),
                detail,
            ))
            .is_ok()
    }
    pub fn next(&self) -> Option<Update> {
        while let Ok((id, v)) = self.updates.try_recv() {
            if id == self.epoch.load(Ordering::Relaxed) {
                return Some(v);
            }
        }
        None
    }
}
// Use the portable ring backend for Android and OHOS as well as desktop.
#[allow(deprecated)]
pub(super) fn client() -> Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    Agent::config_builder()
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(9)))
        .user_agent(concat!("Mozilla/5.0 LumaUI/", env!("CARGO_PKG_VERSION")))
        .tls_config(tls)
        .build()
        .into()
}
fn request_json(
    agent: &Agent,
    path: &str,
    session: Option<&str>,
) -> Result<(Value, Option<String>)> {
    let mut call = agent
        .get(path)
        .header("Referer", "https://www.bilibili.com/");
    if let Some(session) = session {
        if !path.starts_with("https://api.bilibili.com/") || !session::valid(session) {
            return Err("地址错误");
        }
        call = call.header("Cookie", format!("SESSDATA={session}"));
    }
    let mut response = call.call().map_err(|_| "连接失败，请刷新")?;
    let token = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|h| h.to_str().ok())
        .find_map(|v| v.strip_prefix("SESSDATA=")?.split(';').next())
        .filter(|v| session::valid(v))
        .map(str::to_owned);
    let body = response
        .body_mut()
        .with_config()
        .limit(2 * 1024 * 1024)
        .read_to_vec()
        .map_err(|_| "读取失败")?;
    let data: Value = serde_json::from_slice(&body).map_err(|_| "响应格式变化")?;
    Ok((data, token))
}

pub(super) fn public_nav(agent: &Agent) -> Option<Value> {
    // The guest navigation response contains public WBI parameters even
    // though the account portion reports "not signed in".
    let (mut json, _) = request_json(agent, &format!("{API}/x/web-interface/nav"), None).ok()?;
    matches!(json["code"].as_i64(), Some(0 | -101)).then(|| json["data"]["wbi_img"].take())
}

pub(super) fn get(
    agent: &Agent,
    path: &str,
    session: Option<&str>,
) -> Result<(Value, Option<String>)> {
    let (mut data, token) = request_json(agent, path, session)?;
    match data["code"].as_i64() {
        Some(0) => Ok((data["data"].take(), token)),
        Some(-101) => Err(EXPIRED),
        Some(-352 | -412) => Err("访问受限，请稍后刷新"),
        _ => Err("暂时无法获取"),
    }
}

fn verify(agent: &Agent, session: String) -> Result<Account> {
    let (user, _) = get(agent, &format!("{API}/x/web-interface/nav"), Some(&session))?;
    if user["isLogin"].as_bool() == Some(false) {
        return Err(EXPIRED);
    }
    let mid = user["mid"]
        .as_u64()
        .filter(|n| *n != 0)
        .ok_or("账号验证失败")?;
    let name = user["uname"].as_str().unwrap_or("已登录").to_owned();
    Ok(Account { session, mid, name })
}

fn login(
    agent: &Agent,
    send: &impl Fn(Update) -> bool,
    live: &impl Fn() -> bool,
) -> Result<Account> {
    let (data, _) = get(agent, &format!("{QR}/generate"), None)?;
    let url = data["url"]
        .as_str()
        .filter(|s| {
            s.starts_with("https://account.bilibili.com/")
                || s.starts_with("https://passport.bilibili.com/")
                || s.starts_with("https://www.bilibili.com/")
        })
        .ok_or("登录地址无效")?;
    let key = data["qrcode_key"]
        .as_str()
        .filter(|k| !k.is_empty() && k.len() < 128 && k.bytes().all(|c| c.is_ascii_alphanumeric()))
        .ok_or("无法创建二维码")?;
    let code = QrCode::encode_text(url, QrCodeEcc::Medium).map_err(|_| "无法创建二维码")?;
    if !send(Update::Code(Box::new(code))) {
        return Err("已取消");
    }
    let until = Instant::now() + Duration::from_secs(180);
    let mut scanned = false;
    while live() && Instant::now() < until {
        for _ in 0..20 {
            thread::sleep(Duration::from_millis(100));
            if !live() {
                return Err("已取消");
            }
        }
        let (data, token) = get(agent, &format!("{QR}/poll?qrcode_key={key}"), None)?;
        match data["code"].as_i64() {
            Some(86101) => continue,
            Some(86090) => {
                if !scanned {
                    send(Update::Scanned);
                    scanned = true;
                }
            }
            Some(86038) => break,
            Some(0) => {
                let session = token.ok_or("未收到登录凭据")?;
                return verify(agent, session);
            }
            _ => return Err("扫码确认失败"),
        }
    }
    Err("二维码已过期")
}

fn list(
    agent: &Agent,
    group: Group,
    account: Option<&Account>,
    page: u32,
    offset: &mut Option<String>,
) -> Result<Vec<Video>> {
    let path = match group {
        Group::Recommend => format!(
            "/x/web-interface/index/top/feed/rcmd?ps=20&fresh_idx={page}&fresh_idx_1h={page}"
        ),
        Group::Popular => format!("/x/web-interface/popular?pn={page}&ps=20"),
        Group::Likes => format!(
            "/x/space/like/video?vmid={}",
            account.ok_or("请先登录")?.mid
        ),
        Group::Following => format!(
            "/x/polymer/web-dynamic/v1/feed/all?type=video&page={page}&offset={}",
            offset.as_deref().unwrap_or("")
        ),
    };
    let (data, _) = get(
        agent,
        &format!("{API}{path}"),
        account.map(|a| a.session.as_str()),
    )?;
    if group == Group::Following {
        *offset = data["offset"]
            .as_str()
            .filter(|s| {
                data["has_more"].as_bool() != Some(false)
                    && !s.is_empty()
                    && s.len() <= 32
                    && s.bytes().all(|b| b.is_ascii_digit())
                    && Some(*s) != offset.as_deref()
            })
            .map(str::to_owned);
    }
    parse(group, &data)
}
fn parse(group: Group, data: &Value) -> Result<Vec<Video>> {
    let items = match group {
        Group::Recommend => &data["item"],
        Group::Popular => &data["list"],
        Group::Likes => data,
        Group::Following => &data["items"],
    }
    .as_array()
    .ok_or("列表格式变化")?;
    let mut videos = vec![];
    for item in items {
        let dynamic = group == Group::Following;
        let modules = &item["modules"];
        let v = if dynamic {
            &modules["module_dynamic"]["major"]["archive"]
        } else {
            item
        };
        let Some(bv) = v["bvid"].as_str().filter(|s| crate::valid_bv(s)) else {
            continue;
        };
        if videos.iter().any(|other: &Video| other.bv == bv) {
            continue;
        }
        let Some(title) = v["title"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let owner = if dynamic {
            &modules["module_author"]
        } else {
            &v["owner"]
        };
        let author = owner["name"].as_str().unwrap_or("UP主");
        let views = match &v["stat"]["view"] {
            Value::Number(n) => format_count(n.as_u64().unwrap_or_default()),
            Value::String(s) => s.chars().take(8).collect(),
            _ => String::new(),
        };
        let seconds = v["duration"].as_u64().unwrap_or_default();
        let duration = if let Some(d) = v["duration_text"].as_str() {
            d.chars().take(9).collect()
        } else if seconds >= 3600 {
            format!(
                "{}:{:02}:{:02}",
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60
            )
        } else {
            format!("{}:{:02}", seconds / 60, seconds % 60)
        };
        videos.push(Video {
            bv: bv.into(),
            title: title.chars().take(128).collect(),
            author: author.chars().take(48).collect(),
            views,
            duration,
            pic: v[if dynamic { "cover" } else { "pic" }]
                .as_str()
                .unwrap_or_default()
                .chars()
                .take(512)
                .collect(),
        });
        if videos.len() >= 20 {
            break;
        }
    }
    if !items.is_empty() && videos.is_empty() {
        return Err("没有可展示的视频");
    }
    Ok(videos)
}
fn format_count(n: u64) -> String {
    if n >= 100_000_000 {
        format!("{:.1}亿", n as f64 / 100_000_000.)
    } else if n >= 10_000 {
        format!("{:.1}万", n as f64 / 10_000.)
    } else {
        n.to_string()
    }
}
fn cover_url(url: &str, detail: bool) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .or_else(|| url.strip_prefix("//"))?;
    let (host, path) = rest.split_once('/')?;
    if !matches!(host, "i0.hdslb.com" | "i1.hdslb.com" | "i2.hdslb.com")
        || !path.starts_with("bfs/")
        || !path
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"/._-".contains(&c))
    {
        return None;
    }
    let size = if detail { 640 } else { 224 };
    Some(format!("https://{host}/{path}@{size}w_{size}h_1c.jpg"))
}
fn cover(agent: &Agent, url: &str, detail: bool) -> Option<Pixmap> {
    let url = cover_url(url, detail)?;
    let bytes = agent
        .get(url)
        .header("Referer", "https://www.bilibili.com/")
        .call()
        .ok()?
        .body_mut()
        .with_config()
        .limit(512 * 1024)
        .read_to_vec()
        .ok()?;
    let mut reader = ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Jpeg);
    let mut limits = Limits::default();
    limits.max_image_height = Some(640);
    limits.max_image_width = Some(640);
    limits.max_alloc = Some(8 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?.into_rgba8();
    if image.width() < 2 || image.height() < 2 {
        return None;
    }
    let size = tiny_skia::IntSize::from_wh(image.width(), image.height())?;
    Pixmap::from_vec(image.into_raw(), size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn cover_requests_are_restricted_to_the_image_cdn() {
        assert!(
            cover_url("http://i2.hdslb.com/bfs/archive/0123.jpg", false)
                .unwrap()
                .starts_with("https://i2.hdslb.com/")
        );
        assert_eq!(
            cover_url("//i0.hdslb.com/bfs/a.jpg", true).as_deref(),
            Some("https://i0.hdslb.com/bfs/a.jpg@640w_640h_1c.jpg")
        );
        for bad in [
            "https://i0.hdslb.com@elsewhere/bfs/a",
            "http://127.0.0.1/bfs/a",
            "https://i1.hdslb.com/x",
            "file:///etc/passwd",
        ] {
            assert!(cover_url(bad, false).is_none() && cover_url(bad, true).is_none())
        }
    }
    #[test]
    fn recommendation_and_personal_feed_formats_are_distinct() {
        let item = json!({"bvid":"BV1234567890","owner":{"name":"up"},"title":"sample","duration":71,"stat":{"view":12020}});
        let data = json!({"item":[item.clone(),item.clone(),{"goto":"ad"}]});
        let rec = parse(Group::Recommend, &data).unwrap();
        assert_eq!(rec.len(), 1);
        assert_eq!(rec[0].duration, "1:11");
        assert_eq!(rec[0].views, "1.2万");
        assert_eq!(parse(Group::Likes, &json!([item])).unwrap()[0].author, "up");
        let dynamic = json!({"items":[{"modules":{"module_author":{"name":"artist"},"module_dynamic":{"major":{"archive":{"bvid":"BV1234567890","title":"sample","duration_text":"00:22","stat":{"view":"2万"}}}}}}]});
        let follow = parse(Group::Following, &dynamic).unwrap();
        assert_eq!(follow[0].author, "artist");
        assert_eq!(follow[0].duration, "00:22");
        assert_eq!(follow[0].views, "2万");
    }
}

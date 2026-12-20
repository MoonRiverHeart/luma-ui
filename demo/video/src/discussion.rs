//! Hold previews are separate from the timed comments in the player.
//! At most one public request worker and one short-lived result per canvas.
use super::feed;
use luma_ui::{MotionMode, Rect, Text, Ui};
use serde_json::Value;
use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const HOLD: Duration = Duration::from_millis(380);
type Rows = [Vec<String>; 2];

fn messages(data: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for item in data["replies"].as_array().into_iter().flatten() {
        if let Some(raw) = item["content"]["message"].as_str() {
            let line = raw.split_whitespace().collect::<Vec<_>>().join(" ");
            let text: String = line.chars().take(96).collect();
            if !text.is_empty() && !out.contains(&text) {
                out.push(text);
            }
        }
        if out.len() == 6 {
            break;
        }
    }
    out
}

// Public WBI comment queries use an ordered, percent-encoded query and
// a timestamp. Never attach the account cookie to these requests.
fn comment_key(images: &Value) -> Option<String> {
    const ORDER: [usize; 32] = [
        46, 47, 18, 2, 53, 8, 23, 32, 15, 50, 10, 31, 58, 3, 45, 35, 27, 43, 5, 49, 33, 9, 42, 19,
        29, 28, 14, 39, 12, 38, 41, 13,
    ];
    let mut raw = String::with_capacity(64);
    for field in ["img_url", "sub_url"] {
        let stem = images[field]
            .as_str()?
            .rsplit('/')
            .next()?
            .split_once('.')?
            .0;
        if stem.len() != 32 || !stem.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        raw.push_str(stem);
    }
    Some(
        ORDER
            .map(|i| raw.as_bytes()[i] as char)
            .into_iter()
            .collect(),
    )
}

fn query(aid: u64, mode: u8, time: u64, key: &str) -> String {
    let q = format!(
        "mode={mode}&oid={aid}&pagination_str=%7B%22offset%22%3A%22%22%7D&plat=1&seek_rpid=&type=1&web_location=1315875&wts={time}"
    );
    let digest = md5::compute(format!("{q}{key}"));
    format!("https://api.bilibili.com/x/v2/reply/wbi/main?{q}&w_rid={digest:x}")
}

fn fetch(bv: &str) -> Option<Rows> {
    if !crate::valid_bv(bv) {
        return None;
    }
    let client = feed::client();
    let (info, _) = feed::get(
        &client,
        &format!("https://api.bilibili.com/x/web-interface/view?bvid={bv}"),
        None,
    )
    .ok()?;
    let aid = info["aid"].as_u64()?;
    let key = comment_key(&feed::public_nav(&client)?)?;
    let mut ok = false;
    let rows = [2, 3].map(|mode| {
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        match feed::get(&client, &query(aid, mode, time, &key), None) {
            Ok((data, _)) if data.get("replies").is_some() => {
                ok = true;
                messages(&data)
            }
            _ => Vec::new(),
        }
    });
    ok.then_some(rows)
}

struct Hold {
    bv: String,
    since: Instant,
    point: [f32; 2],
    diameter: f32,
}

struct ResultSet {
    bv: String,
    since: Instant,
    rows: Option<Rows>,
}

#[derive(Default)]
pub(super) struct Discussion {
    hold: Option<Hold>,
    pending: Option<mpsc::Receiver<ResultSet>>,
    cache: Option<ResultSet>,
}

impl Discussion {
    pub fn update(&mut self, ui: &mut Ui, hit: Option<(&str, [f32; 2], f32)>) -> bool {
        let now = ui.frame_time();
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(data) => {
                    self.cache = Some(data);
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.pending = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let Some((bv, point, diameter)) = hit else {
            return self
                .hold
                .take()
                .is_some_and(|h| now.saturating_duration_since(h.since) >= HOLD);
        };
        if self.hold.as_ref().is_none_or(|h| h.bv != bv) {
            self.hold = Some(Hold {
                bv: bv.into(),
                since: now,
                point,
                diameter,
            });
        }
        let h = self.hold.as_mut().unwrap();
        h.point = point;
        h.diameter = diameter;
        let wait = HOLD.saturating_sub(now.saturating_duration_since(h.since));
        if !wait.is_zero() {
            ui.request_redraw_after(wait);
            return false;
        }
        let cached = self.cache.as_ref().is_some_and(|c| {
            c.bv == bv && now.saturating_duration_since(c.since) < Duration::from_secs(30)
        });
        if !cached && self.pending.is_none() {
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            self.cache = None;
            let bv = bv.to_owned();
            thread::spawn(move || {
                let rows = fetch(&bv);
                let _ = tx.send(ResultSet {
                    bv,
                    rows,
                    since: Instant::now(),
                });
            });
        }
        if self.pending.is_some() {
            ui.request_redraw_after(Duration::from_millis(60));
        }
        true
    }

    pub fn draw(&self, ui: &mut Ui, bounds: Rect, launch: bool) {
        let Some(h) = &self.hold else { return };
        let now = ui.frame_time();
        if now.saturating_duration_since(h.since) < HOLD {
            return;
        }
        let ready = self.cache.as_ref().filter(|c| c.bv == h.bv);
        let rows = ready.and_then(|v| v.rows.as_ref());
        let b = bounds.inset(4.);
        if b.h < 40. || b.w < 128. {
            return;
        }
        let [x, y] = h.point;
        let n = rows.map_or(0, |rows| rows.iter().map(Vec::len).sum::<usize>());
        if n == 0 {
            let s = if ready.is_none() {
                "正在加载评论"
            } else if rows.is_none() {
                "评论暂不可用"
            } else {
                "暂无公开评论"
            };
            let w = 134f32.min(b.w);
            let ty = if y > b.cy() {
                y - h.diameter * 0.5 - 46.
            } else {
                y + h.diameter * 0.5 + 8.
            };
            let r = Rect::new(
                (x - w * 0.5).clamp(b.x, b.right() - w),
                ty.clamp(b.y, b.bottom() - 36.),
                w,
                36.,
            );
            ui.paint.control(r, 16., ui.theme.surface);
            ui.paint.text(r, s, Text::new(14., ui.theme.text).center());
            return;
        }
        let rows = rows.unwrap();
        let start = (h.since + HOLD).max(ready.unwrap().since);
        let elapsed = now.saturating_duration_since(start).as_secs_f32();
        let reduced = ui.motion_mode() == MotionMode::Reduced;
        let limit = if b.h >= 290. {
            6
        } else {
            ((b.h / 43.) as usize).max(1)
        };
        let mut used = Vec::<Rect>::new();
        for index in 0..12 {
            let kind = index % 2;
            let Some(message) = rows[kind].get(index / 2) else {
                continue;
            };
            let k = used.len();
            if k >= limit {
                break;
            }
            let font = Text::new(13., 0xffffff);
            let width = (ui.paint.measure(message, font) + 68.).clamp(114., b.w.min(262.));
            let Some(target) = place(b, h, width, &used) else {
                continue;
            };
            used.push(target);
            let delay = k as f32 * if launch { 0.081 } else { 0.036 };
            let p = if reduced {
                1.
            } else {
                ((elapsed - delay) / if launch { 0.38 } else { 0.32 }).clamp(0., 1.)
            };
            if p < 1. {
                ui.request_animation_frame();
            }
            if p <= 0. {
                continue;
            }
            let t = 1. - (1. - p).powi(3);
            let dx = target.cx() - x;
            let dy = target.cy() - y;
            let curve = if launch { 0. } else { (1. - t) * 1.12 };
            let (sin, cos) = curve.sin_cos();
            let f = if launch { t } else { 0.65 + 0.35 * t };
            let w = width * (0.25 + 0.75 * t);
            let height = 35. * (0.5 + 0.5 * t);
            let r = Rect::new(
                (x + f * (dx * cos - dy * sin) - w / 2.).clamp(b.x, (b.right() - w).max(b.x)),
                (y + f * (dy * cos + dx * sin) - height / 2.)
                    .clamp(b.y, (b.bottom() - height).max(b.y)),
                w,
                height,
            );
            let ink = if kind == 0 { 0x126963 } else { 0xa34620 };
            ui.paint.rounded(r, height / 2., ink);
            if t > 0.7 {
                ui.paint.text(
                    Rect::new(r.x + 8., r.y, 36., r.h),
                    if kind == 0 { "最新" } else { "最热" },
                    Text::new(12., 0xffffff).bold().center(),
                );
                let label = Rect::new(r.x + 48., r.y, r.w - 60., r.h);
                let text = super::art::lines(&mut ui.paint, message, font, label.w, 1);
                ui.paint.text(label, &text, font);
            }
        }
    }
}

fn place(b: Rect, h: &Hold, w: f32, used: &[Rect]) -> Option<Rect> {
    let [x, y] = h.point;
    let radius = h.diameter / 2.;
    for ring in 0..9 {
        for slot in [0, 4, 1, 5, 7, 3, 2, 6] {
            let angle = slot as f32 * std::f32::consts::FRAC_PI_4;
            let d = radius + 28. + ring as f32 * 42.;
            let cx = x + (d + w * 0.5) * angle.sin();
            let cy = y - d * angle.cos();
            let r = Rect::new(
                (cx - w * 0.5).clamp(b.x, (b.right() - w).max(b.x)),
                (cy - 17.5).clamp(b.y, b.bottom() - 35.),
                w,
                35.,
            );
            let dist = (x - x.clamp(r.x, r.right())).hypot(y - y.clamp(r.y, r.bottom()));
            if dist >= radius + 4.
                && used.iter().all(|a| {
                    a.right() + 5. < r.x
                        || a.x > r.right() + 5.
                        || a.y > r.bottom() + 5.
                        || a.bottom() + 5. < r.y
                })
            {
                return Some(r);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comment_queries_validate_key_lengths_and_sign_the_selected_order() {
        let mut v = serde_json::json!({"img_url":"https://example.org/00000000000000000000000000000000.png",
           "sub_url":"https://example.org/11111111111111111111111111111111.png"});
        let key = comment_key(&v).unwrap();
        assert_eq!(key.len(), 32);
        assert_ne!(
            query(42, 2, 12, &key).split("w_rid=").last(),
            query(42, 3, 12, &key).split("w_rid=").last()
        );
        v["sub_url"] = Value::String("x".into());
        assert!(comment_key(&v).is_none());
    }
    #[test]
    fn public_messages_are_short_unique_and_single_line() {
        let data = serde_json::json!({"replies":[{"content":{"message":" hello\nthere "}},{"content":{"message":"hello there"}},{"content":{"message":""}}]});
        assert_eq!(messages(&data), ["hello there"]);
    }
    #[test]
    fn comments_fit_around_a_disc_without_overlap() {
        for (w, h) in [(358., 620.), (984., 560.), (740., 250.)] {
            let b = Rect::new(0., 0., w, h);
            let hold = Hold {
                bv: String::new(),
                point: [b.cx(), b.cy()],
                diameter: 158.,
                since: Instant::now(),
            };
            let mut used = vec![];
            for _ in 0..4 {
                let r = place(b, &hold, 192., &used).unwrap();
                assert!(r.right() <= w && r.bottom() <= h);
                used.push(r);
            }
        }
    }
}

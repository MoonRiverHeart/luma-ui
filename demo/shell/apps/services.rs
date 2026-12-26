use super::*;
use serde_json::Value;
use std::sync::{Arc, mpsc};

type Answer = Result<Page, &'static str>;
#[derive(Default)]
pub(super) struct Service {
    rx: Option<mpsc::Receiver<Answer>>,
    page: Option<Page>,
    error: Option<&'static str>,
    atlas: Option<Pixmap>,
    zoom: f32,
    pos: [f32; 2],
    line: usize,
    loader: moments::LoaderClock,
}
enum Page {
    Article(String, String),
    City(String, [f32; 2]),
    Forecast(String, f64, f64, f64, f64),
}
fn address(input: &str) -> Option<url::Url> {
    let raw = if input.contains("://") {
        input.to_owned()
    } else {
        format!("https://{input}")
    };
    let url = url::Url::parse(&raw).ok()?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    let host = url.domain()?;
    if !host.contains('.') || host.ends_with(".local") || host.ends_with(".localhost") {
        return None;
    }
    Some(url)
}
fn extract(body: &str) -> String {
    let mut text = String::new();
    let mut hidden = 0usize;
    for part in body.split('<') {
        if let Some((tag, tail)) = part.split_once('>') {
            let tag = tag
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            match tag.as_str() {
                "script" | "style" | "noscript" | "svg" => hidden += 1,
                "/script" | "/style" | "/noscript" | "/svg" => hidden = hidden.saturating_sub(1),
                "p" | "br" | "h1" | "h2" | "li" | "article" if hidden == 0 => text.push('\n'),
                _ => {}
            }
            if hidden == 0 {
                for word in tail.split_whitespace() {
                    text.push_str(word);
                    text.push(' ');
                }
            }
        }
    }
    if !body.contains('<') {
        return body.into();
    }
    text.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}
#[allow(deprecated)]
fn load(app: App, q: String) -> Answer {
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    let agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(9)))
        .tls_config(tls)
        .build()
        .new_agent();
    let fetch = |url: &str| {
        let mut response = agent.get(url).call().map_err(|_| "网络不可用或地址错误")?;
        if !response.status().is_success() {
            return Err("请使用最终的 HTTPS 地址");
        }
        response
            .body_mut()
            .with_config()
            .limit(1024 * 1024)
            .read_to_string()
            .map_err(|_| "页面过大或格式不支持")
    };
    if app == Web {
        let url = address(&q).ok_or("请输入 HTTPS 网站地址")?;
        let text = extract(&fetch(url.as_str())?);
        if text.trim().is_empty() {
            return Err("页面没有可提取的文字");
        }
        return Ok(Page::Article(url.domain().unwrap_or("").to_owned(), text));
    }
    let get = |url: &str| -> Result<Value, &'static str> {
        serde_json::from_str(&fetch(url)?).map_err(|_| "数据格式错误")
    };
    let query: String = url::form_urlencoded::byte_serialize(q.as_bytes()).collect();
    let places = get(&format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={query}&count=1&language=zh"
    ))?;
    let city = &places["results"][0];
    let lat = city["latitude"].as_f64().ok_or("没有找到这座城市")?;
    let lon = city["longitude"].as_f64().ok_or("没有找到这座城市")?;
    let name = city["name"].as_str().unwrap_or(&q).to_owned();
    if app == Maps {
        return Ok(Page::City(name, [lon as f32, lat as f32]));
    }
    let data = get(&format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,relative_humidity_2m,wind_speed_10m,precipitation"
    ))?;
    let value = |key: &str| data["current"][key].as_f64().ok_or("天气数据不完整");
    Ok(Page::Forecast(
        name,
        value("temperature_2m")?,
        value("relative_humidity_2m")?,
        value("wind_speed_10m")?,
        value("precipitation")?,
    ))
}
fn world() -> Pixmap {
    use tiny_skia::*;
    let mut out = Pixmap::new(1024, 512).unwrap();
    out.fill(Color::from_rgba8(194, 220, 241, 255));
    let mut points = include_bytes!("../assets/land.bin")
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&n| i16::from_le_bytes(n));
    let mut path = PathBuilder::new();
    while let Some(n) = points.next() {
        for i in 0..n {
            let x = 512. + points.next().unwrap() as f32 * 1024. / 57600.;
            let y = 256. - points.next().unwrap() as f32 * 512. / 28800.;
            if i == 0 {
                path.move_to(x, y)
            } else {
                path.line_to(x, y)
            }
        }
        path.close()
    }
    let mut paint = Paint::default();
    paint.set_color_rgba8(247, 247, 227, 255);
    out.fill_path(
        &path.finish().unwrap(),
        &paint,
        FillRule::EvenOdd,
        Transform::identity(),
        None,
    );
    out
}
impl Service {
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut Ui,
        b: Rect,
        app: App,
        id: u64,
        text: &mut String,
        mobile: bool,
        cmd: &mut Action,
    ) {
        let t = ui.theme;
        let top = r(b.x, b.y, b.w, 39.);
        let q = r(b.x, b.y, b.w - 70., 39.);
        let hint = if app == Web {
            "https://example.org"
        } else {
            "输入城市名称"
        };
        let enter = field(ui, q, text, mobile, false, hint, id, cmd);
        if (button(
            ui,
            r(q.right() + 6., b.y, 64., 39.),
            if app == Web { "阅读" } else { "查询" },
            true,
        ) || enter)
            && self.rx.is_none()
        {
            let query = text.trim().to_owned();
            if !query.is_empty() {
                self.error = None;
                self.line = 0;
                let (tx, rx) = mpsc::channel();
                self.rx = Some(rx);
                std::thread::spawn(move || {
                    let _ = tx.send(load(app, query));
                });
            } else {
                self.error = Some("请输入查询内容")
            }
        }
        let area = r(b.x, top.bottom() + 9., b.w, b.h - 50.);
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(Ok(page)) => {
                    if let Page::City(_, p) = &page {
                        self.pos = *p;
                        self.zoom = 3.
                    }
                    self.page = Some(page);
                    self.rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    let a = r(area.cx() - 22., area.cy() - 22., 44., 44.);
                    let progress = self.loader.phase(ui, Duration::from_secs(2));
                    moments::Loader::TideRing.draw(ui, a, progress, t.accent);
                    ui.request_redraw_after(Duration::from_millis(120));
                    return;
                }
                other => {
                    self.error = Some(match other {
                        Ok(Err(msg)) => msg,
                        _ => "查询中断",
                    });
                    self.rx = None;
                }
            }
        }
        if let Some(msg) = self.error {
            center(&mut ui.paint, area, msg, 14., t.muted);
            return;
        }
        match app {
            Maps => {
                let map = r(area.x, area.y, area.w, area.h - 36.);
                let input = ui.canvas_input(map);
                self.zoom = (self.zoom * input.zoom.exp()).clamp(1., 7.);
                let zoom = ui
                    .animate_crop(("atlas", id), r(0., 0., 1. / self.zoom, 1.))
                    .w
                    .clamp(1. / 7., 1.);
                let span = [
                    (map.w / (2. * map.h)).min(1.) * zoom,
                    (2. * map.h / map.w).min(1.) * zoom,
                ];
                self.pos[0] -= input.pan[0] * span[0] * 360. / map.w;
                self.pos[1] += input.pan[1] * span[1] * 180. / map.h;
                let uv = r(
                    (0.5 + self.pos[0] / 360. - span[0] * 0.5).clamp(0., 1. - span[0]),
                    (0.5 - self.pos[1] / 180. - span[1] * 0.5).clamp(0., 1. - span[1]),
                    span[0],
                    span[1],
                );
                self.pos = [(uv.cx() - 0.5) * 360., (0.5 - uv.cy()) * 180.];
                ui.paint
                    .image_region(map, self.atlas.get_or_insert_with(world), uv);
                if let Some(Page::City(name, loc)) = &self.page {
                    let x = map.x + (0.5 + loc[0] / 360. - uv.x) * map.w / uv.w;
                    let y = map.y + (0.5 - loc[1] / 180. - uv.y) * map.h / uv.h;
                    if map.inset(8.).contains([x, y]) {
                        ui.paint.circle(x, y, 8., WHITE);
                        ui.paint.circle(x, y, 5., 0xe1644b)
                    }
                    title(
                        &mut ui.paint,
                        r(area.x, map.bottom(), area.w - 90., 34.),
                        name,
                        14.,
                        t.text,
                    )
                } else {
                    center(
                        &mut ui.paint,
                        r(area.x, map.bottom(), area.w - 90., 34.),
                        "Natural Earth",
                        12.,
                        t.muted,
                    )
                }
                for (i, k) in ["-", "+"].iter().enumerate() {
                    if button(
                        ui,
                        r(b.right() - 84. + i as f32 * 44., b.bottom() - 30., 40., 30.),
                        k,
                        false,
                    ) {
                        self.zoom = (self.zoom * if i == 1 { 1.35 } else { 0.74 }).clamp(1., 7.);
                        ui.request_redraw()
                    }
                }
            }
            Weather => {
                let card = r(area.x, area.y, area.w, (area.h - 26.).max(1.));
                ui.paint.smooth_rect(card, 24., 0x315782);
                let (name, temp, summary) =
                    if let Some(Page::Forecast(name, t, h, w, p)) = &self.page {
                        (
                            name.as_str(),
                            format!("{t:.0}°"),
                            format!("湿度 {h:.0}%    风速 {w:.0} km/h    降水 {p:.1} mm"),
                        )
                    } else {
                        ("城市天气", "—°".into(), "查询城市获取实时天气".into())
                    };
                let s = (card.w * 0.29).min(card.h * 0.37);
                if card.h > 100. {
                    title(
                        &mut ui.paint,
                        r(card.x + 20., card.y + 11., card.w - 40., 33.),
                        name,
                        18.,
                        WHITE,
                    );
                    let x = card.right() - s * 0.68;
                    let y = card.cy();
                    ui.paint.circle(x, y, s * 0.32, 0xffd58d);
                    for (dx, dy, rad) in
                        [(-0.36, 0.17, 0.16), (-0.15, 0.08, 0.25), (0.04, 0.18, 0.15)]
                    {
                        ui.paint.circle(x + dx * s, y + dy * s, s * rad, 0xdceaff)
                    }
                    title(
                        &mut ui.paint,
                        r(card.x + 18., card.y, card.w * 0.65, card.h),
                        &temp,
                        s,
                        WHITE,
                    )
                }
                center(
                    &mut ui.paint,
                    r(card.x + 7., card.bottom() - 38., card.w - 14., 32.),
                    &summary,
                    13.,
                    WHITE,
                );
                center(
                    &mut ui.paint,
                    r(b.x, b.bottom() - 24., b.w, 24.),
                    "Open-Meteo  ·  GeoNames",
                    11.,
                    t.muted,
                );
            }
            _ => {
                if let Some(Page::Article(site, txt)) = &self.page {
                    title(
                        &mut ui.paint,
                        r(area.x, area.y, area.w, 27.),
                        site,
                        15.,
                        t.accent,
                    );
                    let cols = (area.w / 15.).max(1.) as usize;
                    let lines = ((area.h - 66.) / 24.).max(1.) as usize;
                    let mut ch = txt.chars().skip(self.line * cols);
                    for i in 0..lines {
                        let line = ch.by_ref().take(cols).collect::<String>();
                        ui.paint.text(
                            r(area.x, area.y + 30. + i as f32 * 24., area.w, 24.),
                            &line,
                            Text::new(15., t.text),
                        )
                    }
                    for (i, k) in ["起始页", "上一页", "下一页"].iter().enumerate() {
                        if button(ui, cell(r(b.x, b.bottom() - 32., b.w, 32.), i, 3), k, false) {
                            if i == 0 {
                                self.page = None;
                                break;
                            }
                            if i == 1 {
                                self.line = self.line.saturating_sub(lines)
                            } else if ch.next().is_some() {
                                self.line += lines
                            }
                            ui.request_redraw();
                        }
                    }
                } else {
                    let q = r(area.x, area.y, area.w, area.h * 0.53);
                    ui.paint.smooth_rect(q, 20., t.soft);
                    center(&mut ui.paint, q, "网页阅读", 24., t.text);
                    center(
                        &mut ui.paint,
                        r(b.x, q.bottom(), b.w, 34.),
                        "HTTPS  ·  仅提取页面正文",
                        13.,
                        t.muted,
                    );
                    if area.h > 151. {
                        for (i, link) in ["www.rust-lang.org", "example.org"].iter().enumerate() {
                            if button(
                                ui,
                                cell(r(b.x, b.bottom() - 34., b.w, 34.), i, 2),
                                link,
                                false,
                            ) {
                                *text = link.to_string();
                                ui.request_redraw()
                            }
                        }
                    }
                }
            }
        }
    }
}

impl State {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn comms(
        &mut self,
        ui: &mut Ui,
        b: Rect,
        app: App,
        id: u64,
        store: &mut Store,
        cmd: &mut Action,
        mobile: bool,
    ) {
        let t = ui.theme;
        let foot = r(b.x, b.bottom() - 37., b.w, 37.);
        if app == Phone {
            let h = ((b.h - 89.) / 4.).min(74.);
            let w = (b.w / 3.).min(h * 1.45);
            let y = foot.y - 6. - 4. * h;
            center(
                &mut ui.paint,
                r(b.x, b.y, b.w, y - b.y),
                if self.text.is_empty() {
                    "输入号码"
                } else {
                    &self.text
                },
                if self.text.is_empty() { 18. } else { 26. },
                t.text,
            );
            for (i, key) in ["1", "2", "3", "4", "5", "6", "7", "8", "9", "+", "0", "⌫"]
                .iter()
                .enumerate()
            {
                let d = (h - 5.).min(w - 4.);
                let q = r(
                    b.cx() + w * ((i % 3) as f32 - 1.) - d / 2.,
                    y + (i / 3) as f32 * h,
                    d,
                    d,
                );
                if ui.pressable_at(q, |p, a, hot, down| {
                    p.rounded(
                        a,
                        a.h / 2.,
                        mix(t.soft, t.accent, 0.07 + hot * 0.18 + down * 0.35),
                    );
                    center(
                        p,
                        a,
                        if i == 11 { "删除" } else { key },
                        if i == 11 { 13. } else { 20. },
                        t.text,
                    );
                }) {
                    if i == 11 {
                        self.text.pop();
                    } else if self.text.len() < 22 {
                        self.text.push_str(key)
                    }
                    ui.request_redraw()
                }
            }
            let add = button(ui, cell(foot, 0, 2), "存入通讯录", false);
            let write = button(ui, cell(foot, 1, 2), "写信息", true);
            if (add || write) && !self.text.is_empty() {
                let kind = if add { Kind::Contact } else { Kind::Message };
                let doc = store.data.add(kind, format!("{}\n", self.text));
                store.dirty = true;
                *cmd = Action::Open(kind.app(), doc)
            }
            return;
        }
        let mail = app == Mail;
        let header = if b.h > 200. { 44. } else { 0. };
        if header > 0. {
            icon(&mut ui.paint, app, r(b.x, b.y, 34., 34.), Date::default());
            title(
                &mut ui.paint,
                r(b.x + 44., b.y, b.w - 44., 34.),
                if mail { "写邮件" } else { "新信息" },
                19.,
                t.text,
            );
        }
        let to = r(b.x, b.y + header, b.w, 39.);
        field(
            ui,
            to,
            &mut self.recipient,
            mobile,
            false,
            if mail {
                "收件人邮箱"
            } else {
                "联系人或号码"
            },
            id,
            cmd,
        );
        if matches!(cmd, Action::Edit(_)) {
            *cmd = Action::Recipient(id)
        }
        let mut body = r(b.x, to.bottom() + 10., b.w, foot.y - to.bottom() - 20.);
        if !mail && body.h > 110. {
            let h = (body.h * 0.40).clamp(60., 145.);
            let prev = store.data.items.iter().rev().find(|v| {
                !v.deleted
                    && v.kind == Kind::Message
                    && v.id != self.doc
                    && v.text
                        .split_once('\n')
                        .is_some_and(|(addr, _)| addr == self.recipient)
            });
            if let Some((_, draft)) = prev.and_then(|it| it.text.split_once('\n')) {
                let bubble = r(body.x + body.w * 0.16, body.y, body.w * 0.84, 42.);
                ui.paint.rounded(bubble, 20., t.accent);
                center(&mut ui.paint, bubble.inset(7.), draft, 14., WHITE);
            } else {
                center(
                    &mut ui.paint,
                    r(body.x, body.y, body.w, body.h - h),
                    "在本机撰写和保存",
                    14.,
                    t.muted,
                );
            }
            body.y = body.bottom() - h;
            body.h = h;
        }
        field(
            ui,
            body,
            &mut self.text,
            mobile,
            true,
            if mail {
                "主题和正文"
            } else {
                "写一条信息"
            },
            id,
            cmd,
        );
        title(&mut ui.paint, cell(foot, 0, 2), "本地草稿", 14., t.muted);
        if button(ui, cell(foot, 1, 2), "保存草稿", true) {
            let text = format!(
                "{}\n{}",
                self.recipient.replace(['\n', '\r'], " "),
                self.text
            );
            if let Some(item) = store.data.items.iter_mut().find(|it| it.id == self.doc) {
                item.text = text;
                item.deleted = false;
            } else {
                self.doc = store
                    .data
                    .add(if mail { Kind::Mail } else { Kind::Message }, text)
            }
            store.dirty = true;
            store.message = "草稿已存入文件".into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reader_discards_active_content_and_ignores_external_schemes() {
        let page =
            extract("<p>正文</p><script>window.open()</script><style>p{}</style><p>结尾</p>");
        assert!(page.contains("正文") && page.contains("结尾"));
        assert!(!page.contains("window") && !page.contains("p{}"));
        assert_eq!(
            address("example.org").unwrap().as_str(),
            "https://example.org/"
        );
        for link in [
            "file:///etc/passwd",
            "tel:123",
            "javascript:alert(1)",
            "http://example.org",
            "https://user:pass@example.org",
            "https://127.0.0.1",
        ] {
            assert!(address(link).is_none(), "{link}")
        }
    }
}

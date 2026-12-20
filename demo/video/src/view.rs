use super::*;
use camera::smooth;
use layout::{FULL, MIN, OVERVIEW};
use luma_ui::{MotionMode, Rect as R, Text, mix};
use unicode_segmentation::UnicodeSegmentation;

#[track_caller]
pub(super) fn button(ui: &mut Ui, r: R, title: &str, active: bool) -> bool {
    let t = ui.theme;
    ui.pressable(r, |p, r, hot, down| {
        let bg = if active {
            mix(t.accent, t.pressed, down)
        } else {
            mix(t.soft, t.accent, 0.14 * hot + 0.18 * down)
        };
        let fg = if active {
            t.on_accent()
        } else {
            mix(t.text, t.accent, hot)
        };
        p.control(r, 9., bg);
        p.text(
            r,
            title,
            Text::new(if r.w < 54. { 12.5 } else { 14. }, fg)
                .bold()
                .center(),
        );
    })
}
fn square([x, y]: [f32; 2], side: f32) -> R {
    R::new(x - side * 0.5, y - side * 0.5, side, side)
}
fn inside(r: R, p: [f32; 2]) -> bool {
    (p[0] - r.cx()).hypot(p[1] - r.cy()) < r.w * 0.5
}
impl Collection {
    fn badge(&mut self, ui: &mut Ui, g: Group, locked: bool, pending: bool) -> &Pixmap {
        let t = ui.theme;
        let info = if locked {
            "扫码登录".into()
        } else if let Some(reason) = self.error {
            reason.to_owned()
        } else if pending && self.items.is_empty() {
            "正在获取".into()
        } else {
            format!("{} 个视频", self.items.len())
        };
        if self
            .badge
            .as_ref()
            .is_none_or(|(label, c, _)| label != &info || *c != t.surface)
        {
            let picture = art::badge(&mut ui.paint, g.name(), &info, t, g.color());
            self.badge = Some((info, t.surface, picture));
        }
        &self.badge.as_ref().unwrap().2
    }
}

impl VideoMap {
    pub(super) fn apply_filter(&mut self, source: Option<Group>) {
        self.slots.clear();
        self.filter = source;
        if let Some(g) = source {
            self.group = g;
        }
        if self.camera.zoom < FULL {
            self.camera.focus(Some(Group::Recommend));
        } else {
            // Filtering changes the content in place, not the user's viewpoint.
            self.camera.halt();
        }
    }
    fn select_source(&mut self, ui: &mut Ui, source: Group, toggle: bool) {
        if toggle && self.filter == Some(source) {
            self.apply_filter(None);
        } else if source.private() && self.user.is_none() {
            self.after_login = Some(source);
            self.sign_in();
        } else {
            self.apply_filter(Some(source));
        }
        ui.request_redraw();
    }
    pub(super) fn map(&mut self, ui: &mut Ui, r: R) {
        let t = ui.theme;
        let area = r;
        let safe = self.safe_canvas(r);
        let controls = layout::Controls::for_window(safe, self.desktop);
        let wide = controls.title.is_some();
        let mut input = ui.canvas_input(area);
        if self.expanded() || self.settings_open {
            input = Default::default();
        }
        let moving = !self.expanded() && self.camera.update(ui, area, input);
        let zoom = self.camera.zoom;
        let overview = zoom < OVERVIEW;
        let reveal = smooth(MIN, FULL, zoom);
        let now = ui.frame_time();
        let mut nearest = f32::MAX;
        let mut focus = None;
        let mut hovered = None;
        let mut open = None;
        let mut baked = 0;
        let mut batch = Vec::new();
        let mut legends = Vec::new();
        let mut rings = Vec::new();
        let mut play = None;
        let mut dirty = false;
        let mut cache_keys = Vec::new();
        let mut inactive = Vec::new();
        let mut near = Vec::new();
        let mut detail = Vec::new();
        let empty = self
            .filter
            .filter(|g| self.groups[*g as usize].items.is_empty());
        if reveal > 0. && empty.is_none() {
            layout::pack(&self.camera, area, &controls.obstacles, &mut self.cells);
        } else {
            self.cells.clear();
        }
        let (counts, short) = self.unique_cells(area);
        if !overview {
            self.fill_canvas(ui, short);
        }
        self.river.draw(
            ui,
            area,
            &self.preferences,
            &self.cells,
            counts,
            self.filter,
        );
        // A contact disappears as soon as the gesture becomes a pan or
        // pinch. Do not poll during the hold or turn its release into a tap.
        let over_disc = input.contact.and_then(|[x, y]| {
            if overview || self.settings_open {
                return None;
            }
            self.cells.iter().find_map(|c| {
                if (x - c.point[0]).hypot(y - c.point[1]) > c.diameter * 0.5 {
                    return None;
                }
                let v = &self.groups[c.group as usize].items.get(c.rank)?.video;
                Some((v.bv.as_str(), c.point, c.diameter))
            })
        });
        let reviewing = self.discussion.update(ui, over_disc);
        if reviewing {
            input.tapped = None;
        }
        let held = input.contact.filter(|&p| {
            !overview
                && !self.cells.is_empty()
                && area.contains(p)
                && !controls.obstacles.iter().any(|r| r.contains(p))
                && !self
                    .cells
                    .iter()
                    .any(|c| inside(square(c.point, c.diameter), p))
        });
        let peek = if held.is_some() {
            let since = *self.blank_since.get_or_insert(now);
            let wait =
                Duration::from_millis(360).saturating_sub(now.saturating_duration_since(since));
            if !wait.is_zero() {
                ui.request_redraw_after(wait);
            }
            wait.is_zero()
        } else {
            if self.blank_since.take().is_some() {
                input.tapped = None;
            }
            false
        };
        let labels = ui.animate(u8::from(peek) as f32, Duration::from_millis(120));
        for &cell in &self.cells {
            let point = cell.point;
            let hit = square(point, cell.diameter);
            let g = cell.group;
            if self.groups[g as usize].items.is_empty() {
                let badge = self.groups[g as usize].badge(
                    ui,
                    g,
                    g.private() && self.user.is_none(),
                    self.pending,
                );
                ui.paint.sprite_alpha(hit, area, badge, moving, reveal);
                if !overview && input.tapped.is_some_and(|p| inside(hit, p)) {
                    focus = Some(g);
                }
                let distance = (point[0] - area.cx()).hypot(point[1] - area.cy());
                if distance < nearest {
                    nearest = distance;
                    self.group = g;
                }
                continue;
            }
            let index = g as usize;
            let list = &mut self.groups[index];
            let i = cell.rank;
            let item = &mut list.items[i];
            let ink = g.color();
            let scale = cell.diameter / art::SIDE;
            let text = smooth(0.43, 0.62, scale);
            let target = hit;
            let layers = &mut item.layers;
            let first = layers.stamp != self.frame;
            layers.stamp = self.frame;
            let d = (point[0] - area.cx()).hypot(point[1] - area.cy());
            if d < nearest {
                nearest = d;
                self.group = g;
            }
            if first && layers.cover.is_none() && !layers.failed && !layers.loading {
                near.push((d, g, i));
            }
            let over = !overview
                && input
                    .hover
                    .or(input.contact)
                    .is_some_and(|p| inside(hit, p));
            if over {
                hovered = Some((g, i));
            }

            let bump = if ui.motion_mode() == MotionMode::Reduced || (!first && !over) {
                0.
            } else {
                layers.emphasis(over, now)
            };
            if ui.motion_mode() != MotionMode::Reduced && layers.animated() {
                ui.request_animation_frame();
            }
            let room = (layout::edge_clearance(area, point) - target.w * 0.5 - 1.).max(0.);
            let target = target.inset(-(bump * (target.w * 0.012).min(3.)).min(room));
            let large = target.w > art::SIDE;
            let face = target.inset(art::BAND);
            if large && face.w * ui.paint.scale() > 224. && layers.cover.is_some() {
                detail.push((d, g, i));
            }
            let label_alpha = if item.layers.cover.is_none() {
                1.
            } else {
                labels
            };
            if !large
                && scale > 0.42
                && item.layers.dial.is_none()
                && let Some(cover) = &item.layers.cover
            {
                if self.preview || (!moving && baked < 2) {
                    item.layers.dial = Some(art::dial(&mut ui.paint, &item.video, cover, t));
                    item.layers.appearance =
                        (!self.preview && ui.motion_mode() != MotionMode::Reduced).then_some(now);
                    baked += 1;
                } else {
                    dirty = true;
                }
            }
            let mut opacity = text;
            if let Some(start) = item.layers.appearance {
                let fade = smooth(0., 0.16, now.saturating_duration_since(start).as_secs_f32());
                opacity *= fade;
                if fade < 1. {
                    ui.request_animation_frame();
                } else {
                    item.layers.appearance = None;
                }
            }
            // The cover grows into the space vacated by the disappearing
            // legend. Keep the same outer footprint through the whole blend.
            if label_alpha < 1.
                && let Some(pic) = &item.layers.cover
            {
                if large {
                    let image = item.layers.detail.as_ref().unwrap_or(pic);
                    ui.paint
                        .disc_outline(target, area, t.surface, art::BAND + 1., 1.);
                    if moving && label_alpha == 0. {
                        batch.push((index, i, target, opacity));
                        legends.push((index, i, target));
                    } else {
                        ui.paint.sprite(face, area, &image.image, false);
                        art::legend(&mut ui.paint, &item.video, target, t);
                    }
                    rings.push((target, ink));
                } else if moving && reveal >= 1. && label_alpha == 0. {
                    batch.push((index, i, target, opacity));
                } else {
                    rings.push((target, ink));
                    match item.layers.dial.as_ref().map(|d| &d.image) {
                        Some(dial) if opacity >= 1. => {
                            ui.paint.sprite_alpha(target, area, dial, moving, reveal)
                        }
                        Some(dial) if opacity > 0. => {
                            ui.paint.circular_sprites(
                                area,
                                &[luma_ui::CircularSprite {
                                    rect: target,
                                    face: &pic.image,
                                    outline: None,
                                    rim: Some((dial, 74. / 104., opacity)),
                                }],
                            );
                        }
                        _ => ui
                            .paint
                            .sprite_alpha(target, area, &pic.image, moving, reveal),
                    }
                }
            }
            if label_alpha > 0. {
                let face = if target.w < 92. {
                    self.placeholder[index]
                        .get_or_insert_with(|| art::caption(&mut ui.paint, None, g, t))
                } else {
                    item.layers
                        .caption
                        .get_or_insert_with(|| art::caption(&mut ui.paint, Some(&item.video), g, t))
                };
                ui.paint
                    .sprite_alpha(target, area, face, moving, label_alpha * reveal);
                if label_alpha >= 1. {
                    rings.push((target, ink));
                }
            } else {
                item.layers.caption = None;
            }
            if !overview && let Some(tap) = input.tapped.filter(|p| inside(hit, *p)) {
                open = expand::Expansion::new(item, tap, area, now);
            }
            if over
                && !reviewing
                && label_alpha == 0.
                && open.is_none()
                && hit.w > 35.
                && area.inset(20.).contains(point)
            {
                play = Some((point, bump, ink));
            }
        }
        if !batch.is_empty() {
            let images: Vec<_> = batch
                .into_iter()
                .map(|(group, index, rect, alpha)| {
                    let layers = &self.groups[group].items[index].layers;
                    let pic = layers.cover.as_ref().unwrap();
                    if rect.w > art::SIDE {
                        return luma_ui::CircularSprite {
                            rect: rect.inset(art::BAND),
                            face: &layers.detail.as_ref().unwrap_or(pic).image,
                            rim: None,
                            outline: None,
                        };
                    }
                    let face = if rect.w * ui.paint.scale() <= 142. {
                        &pic.small
                    } else {
                        &pic.image
                    };
                    let dial = layers.dial.as_ref().map(|d| {
                        if rect.w * ui.paint.scale() <= 176. {
                            &d.small
                        } else {
                            &d.image
                        }
                    });
                    let (face, rim) = match dial {
                        Some(dial) if alpha >= 1. => (dial, None),
                        Some(dial) if alpha > 0. => (face, Some((dial, 74. / 104., alpha))),
                        _ => (face, None),
                    };
                    luma_ui::CircularSprite {
                        rect,
                        face,
                        rim,
                        outline: Some((
                            Group::ALL[group].color(),
                            (rect.w * 0.022).clamp(1.6, 3.6),
                        )),
                    }
                })
                .collect();
            ui.paint.circular_sprites(area, &images);
        }
        for (g, i, target) in legends {
            art::legend(&mut ui.paint, &self.groups[g].items[i].video, target, t);
        }
        for (target, ink) in rings {
            ui.paint.disc_outline(
                target,
                area,
                ink,
                (target.w * 0.022).clamp(1.6, 3.6),
                reveal,
            );
        }
        if let Some((point, bump, ink)) = play {
            ui.paint.circle(point[0], point[1], 17. + bump, t.surface);
            art::play(&mut ui.paint, point[0], point[1], 13., ink);
        }
        for (index, list) in self.groups.iter_mut().enumerate() {
            let g = Group::ALL[index];
            if (reveal < 1. || empty.is_some()) && self.filter.is_none_or(|selected| selected == g)
            {
                let badge = list.badge(ui, g, g.private() && self.user.is_none(), self.pending);
                let target = if self.filter.is_some() {
                    let b = controls.badges;
                    square([b.cx(), b.cy()], b.w.min(b.h).min(240.))
                } else {
                    layout::badge(controls.badges, g)
                };
                let opacity = if empty.is_some() { 1. } else { 1. - reveal };
                ui.paint.sprite_alpha(target, area, badge, moving, opacity);
                if (overview || empty.is_some()) && input.tapped.is_some_and(|p| inside(target, p))
                {
                    focus = Some(g);
                }
            }
            for (i, item) in list.items.iter_mut().enumerate() {
                if item.layers.stamp != self.frame {
                    item.layers.caption = None;
                    if item.layers.cover.is_some() {
                        inactive.push((item.layers.stamp, index, i));
                    }
                }
                if item.layers.dial.is_some() {
                    cache_keys.push((item.layers.stamp, index, i))
                }
            }
        }
        // Never queue a long tail of off-screen work. Visible centers win.
        if let Some(net) = &self.net {
            near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            for (_, g, i) in near {
                let item = &mut self.groups[g as usize].items[i];
                if !net.picture(g, &item.video, false) {
                    break;
                }
                item.layers.loading = true;
            }
        }
        // Only the six nearest large covers can retain a second image.
        // Defer upgrades while navigating. The thumbnail stays visible.
        detail.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        detail.truncate(6);
        for (index, list) in self.groups.iter_mut().enumerate() {
            for (i, item) in list.items.iter_mut().enumerate() {
                if item.layers.detail.is_some()
                    && !detail
                        .iter()
                        .any(|&(_, g, n)| g as usize == index && n == i)
                {
                    item.layers.detail = None;
                }
            }
        }
        if !moving && let Some(net) = &self.net {
            for (_, g, i) in detail {
                let item = &mut self.groups[g as usize].items[i];
                let l = &mut item.layers;
                if !l.loading && !l.detail_failed && l.detail.is_none() {
                    l.loading = net.picture(g, &item.video, true);
                }
            }
        }
        // Pagination retains metadata, not a decoded cover for every page.
        if inactive.len() > 24 {
            inactive.sort_unstable();
            let count = inactive.len() - 24;
            for (_, g, i) in inactive.into_iter().take(count) {
                let layers = &mut self.groups[g].items[i].layers;
                layers.cover = None;
                layers.dial = None;
            }
        }
        if cache_keys.len() > 28 {
            cache_keys.sort_unstable();
            let count = cache_keys.len() - 28;
            for (stamp, g, i) in cache_keys.into_iter().take(count) {
                if stamp != self.frame {
                    self.groups[g].items[i].layers.dial = None;
                }
            }
        }
        if dirty {
            ui.request_animation_frame();
        }
        if let Some(g) = focus {
            if overview || (g.private() && self.user.is_none()) {
                self.select_source(ui, g, false);
            } else if !self.pending {
                self.refresh();
            }
            ui.request_redraw();
        }
        if let Some(player) = open {
            self.expansion = Some(player);
            self.camera.halt();
            ui.request_redraw();
        }
        // The filters, actions and zoom sit on the same moving field as the discs.
        let pill = |p: &mut luma_ui::Painter, first: R, last: R| {
            let r = R::new(
                first.x - 4.,
                first.y - 3.,
                last.right() - first.x + 8.,
                first.h + 6.,
            );
            p.rounded(r, r.h / 2., t.surface);
        };
        pill(&mut ui.paint, controls.feeds[0], controls.feeds[3]);
        pill(&mut ui.paint, controls.refresh, controls.settings);
        pill(&mut ui.paint, controls.minus, controls.plus);
        pill(&mut ui.paint, controls.overview, controls.status);
        if let Some(title) = controls.title {
            ui.paint.circle(title.x + 14., title.cy(), 14., 0x06494c);
            art::play(&mut ui.paint, title.x + 15., title.cy(), 12., 0xfff1d8);
            ui.paint.text(
                R::new(title.x + 35., title.y, title.w - 35., title.h),
                "Luma Video",
                ui.style().heading(17., t.text),
            );
        }
        for (i, g) in Group::ALL.into_iter().enumerate() {
            let title = if wide { g.name() } else { g.short() };
            let ink = g.color();
            let active = self.filter == Some(g);
            if ui.pressable(controls.feeds[i], |p, slot, hot, down| {
                let bg = if active {
                    mix(ink, 0x181817, 0.20 + 0.13 * down - 0.08 * hot)
                } else {
                    mix(t.surface, ink, 0.03 + 0.11 * hot + 0.12 * down)
                };
                p.control(slot, 9., bg);
                let fg = if active { 0xffffff } else { t.text };
                let font = Text::new(if slot.w < 53. { 12. } else { 14. }, fg)
                    .bold()
                    .center();
                if slot.w < 39. {
                    p.text(slot, title, font);
                    return;
                }
                let dot = if slot.w < 48. { 6. } else { 9. };
                let offset = (p.measure(title, font) + dot + 4.) * 0.5;
                let x = slot.cx() - offset + dot * 0.5;
                if active {
                    let y = slot.cy();
                    p.line(
                        &[
                            (x - dot * 0.5, y),
                            (x - dot * 0.13, y + dot * 0.34),
                            (x + dot * 0.55, y - dot * 0.42),
                        ],
                        1.7,
                        fg,
                    );
                } else {
                    p.circle(x, slot.cy(), dot * 0.5, ink);
                }
                p.text(
                    R::new(slot.x + dot + 4., slot.y, slot.w - dot - 4., slot.h),
                    title,
                    font,
                );
            }) {
                self.select_source(ui, g, true);
            }
        }
        let refresh = controls.refresh;
        let auth = controls.account;
        if button(
            ui,
            refresh,
            if self.pending { "加载" } else { "刷新" },
            false,
        ) && !self.pending
        {
            self.refresh();
        }
        if button(
            ui,
            auth,
            if self.user.is_some() {
                "账号"
            } else {
                "登录"
            },
            false,
        ) {
            if self.user.is_some() {
                self.login = Login::Account;
            } else {
                self.sign_in();
            }
        }
        if button(ui, controls.settings, "设置", self.settings_open) {
            self.settings_open = true;
            self.camera.halt();
            ui.request_redraw();
        }
        if button(ui, controls.overview, "总览", overview) {
            self.slots.clear();
            self.filter = None;
            self.camera.focus(None);
            ui.request_redraw();
        }
        for (rect, title, amount) in [(controls.minus, "-", -0.28), (controls.plus, "+", 0.28)] {
            if button(ui, rect, title, false) {
                self.camera.zoom_by(area, [area.cx(), area.cy()], amount);
            }
        }
        let pct = controls.percent;
        if ui.clickable_at(pct, |p, _, _| {
            p.text(
                pct,
                &format!("{:.0}%", zoom * 100.),
                Text::new(13., t.text).center(),
            )
        }) {
            self.camera.focus(Some(if self.filter.is_some() {
                Group::Recommend
            } else {
                self.group
            }));
            ui.request_redraw();
        }
        let status = controls.status;
        let g = &self.groups[self.group as usize];
        let caption = if peek {
            "松开恢复封面".into()
        } else if let Some((id, i)) = hovered {
            let v = &self.groups[id as usize].items[i].video;
            format!(
                "{} · {}   /   {}   /   {}   {}",
                id.name(),
                v.title,
                v.author,
                v.views,
                v.duration
            )
        } else if overview && self.filter.is_none() {
            "选择分区".into()
        } else if let Some(reason) = g.error {
            reason.to_string()
        } else if self.pending && g.items.is_empty() {
            "正在获取".into()
        } else if let Some(selected) = self.filter {
            let n = self.groups[selected as usize].items.len();
            if wide {
                format!("{}  ·  {n} 个视频      再点选中项恢复混排", selected.name())
            } else {
                format!("{} · {n}", selected.name())
            }
        } else {
            let count: usize = counts.iter().sum();
            if wide {
                format!("混合浏览  ·  当前 {count} 个视频      长按封面看评论")
            } else {
                format!("混合浏览 · {count}")
            }
        };
        if status.w > 28. {
            ui.paint.text(status, &caption, Text::new(13., t.text));
        }
        self.discussion
            .draw(ui, controls.badges, self.preferences.launch);
        if self.settings_open {
            let panel = if self.desktop {
                R::new(safe.x, safe.y + 56., safe.w, safe.h - 56.)
            } else {
                safe
            };
            self.settings(ui, panel, counts);
        }
    }

    pub(super) fn account(&mut self, ui: &mut Ui, r: R) {
        let t = ui.theme;
        let r = self.safe_canvas(r);
        let back = R::new(r.x + 10., r.y + 10., 64., 36.);
        if !matches!(self.login, Login::Removing(_) | Login::RemoveFailed)
            && button(ui, back, "返回", false)
        {
            self.cancel_login();
            return;
        }
        let center = |y, h| R::new(r.x + 4., r.cy() + y, r.w - 8., h);
        let action = R::new(r.cx() - 68., r.cy() + 15., 136., 39.);
        match &self.login {
            Login::Closed => {}
            Login::Pending => ui.paint.text(
                center(-16., 32.),
                "正在获取二维码",
                Text::new(16., t.text).center(),
            ),
            Login::Failed(error) => {
                ui.paint
                    .text(center(-47., 32.), error, Text::new(16., t.text).center());
                if button(ui, action, "重新扫码", true) {
                    self.sign_in();
                }
            }
            Login::Removing(_) => ui.paint.text(
                center(-16., 32.),
                "正在清除登录记录",
                Text::new(16., t.text).center(),
            ),
            Login::RemoveFailed => {
                ui.paint.text(
                    center(-47., 32.),
                    "未能清除登录记录，请解锁系统凭据库后重试",
                    Text::new(14., t.text).center(),
                );
                if button(ui, action, "重试退出", true) {
                    self.logout();
                    ui.request_redraw();
                }
            }
            Login::Account => {
                let name = self
                    .user
                    .as_deref()
                    .unwrap_or_default()
                    .graphemes(true)
                    .take(16)
                    .collect::<String>();
                ui.paint.text(
                    center(-49., 32.),
                    &name,
                    Text::new(20., t.text).bold().center(),
                );
                ui.paint.text(
                    center(-17., 26.),
                    if self.saved {
                        "已记住登录，下次自动登录"
                    } else {
                        "系统未能保存凭据，仅本次登录有效"
                    },
                    Text::new(13., t.text).center(),
                );
                if button(ui, action, "退出登录", true) {
                    self.logout();
                    ui.request_redraw();
                }
            }
            Login::Scan(code, seen) => {
                let scale = ui.paint.scale();
                let side = (r.h - 72.).min(r.w - 20.).min(256.);
                let unit = (side * scale / (code.size() + 8) as f32).floor().max(1.) / scale;
                let square = (code.size() + 8) as f32 * unit;
                let x = ((r.cx() - square / 2.) * scale).round() / scale;
                let y = ((r.cy() - square / 2.) * scale).round() / scale;
                ui.paint.rounded(R::new(x, y, square, square), 0., 0xffffff);
                for j in 0..code.size() {
                    for i in 0..code.size() {
                        if code.get_module(i, j) {
                            ui.paint.rounded(
                                R::new(
                                    x + (i + 4) as f32 * unit,
                                    y + (j + 4) as f32 * unit,
                                    unit,
                                    unit,
                                ),
                                0.,
                                0x141414,
                            );
                        }
                    }
                }
                let label = if *seen {
                    "已扫码，请在手机确认"
                } else {
                    "使用哔哩哔哩客户端扫码"
                };
                ui.paint.text(
                    center(square / 2. + 3., 30.),
                    label,
                    Text::new(14., t.text).center(),
                );
            }
        }
    }
}

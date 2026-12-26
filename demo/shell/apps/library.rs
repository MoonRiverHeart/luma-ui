use super::*;
impl State {
    #[allow(clippy::too_many_arguments)]
    pub fn library(
        &mut self,
        ui: &mut Ui,
        b: Rect,
        app: App,
        id: u64,
        now: Date,
        store: &mut Store,
        cmd: &mut Action,
        mobile: bool,
    ) {
        let t = ui.theme;
        let row = r(b.x, b.y, b.w, 35.);
        let bottom = r(b.x, b.bottom() - 35., b.w, 35.);
        match app {
            Files | Trash | Tasks | Contacts if self.doc == 0 => {
                let mut area = r(b.x, b.y + 44., b.w, b.h - 87.);
                if app == Files {
                    if button(ui, cell(row, 0, 3), "新建文档", true) {
                        store.origin = Some(r(cell(row, 0, 3).cx() - 17., row.y, 34., 34.));
                        *cmd = Action::New(Notes)
                    }
                    if button(ui, cell(row, 1, 3), "导入图片", false) {
                        store.image_request = 1
                    }
                    if button(ui, cell(row, 2, 3), "回收站", false) {
                        *cmd = Action::New(Trash)
                    }
                } else if app == Trash {
                    area.y -= 43.;
                    area.h += 43.;
                } else {
                    let submit = field(
                        ui,
                        r(b.x, b.y, b.w - 68., 35.),
                        &mut self.text,
                        mobile,
                        false,
                        if app == Tasks {
                            "添加待办事项"
                        } else {
                            "姓名及联系方式"
                        },
                        id,
                        cmd,
                    );
                    if (button(ui, r(b.right() - 60., b.y, 60., 35.), "添加", true) || submit)
                        && !self.text.trim().is_empty()
                    {
                        store.data.add(
                            if app == Tasks {
                                Kind::Task
                            } else {
                                Kind::Contact
                            },
                            std::mem::take(&mut self.text),
                        );
                        store.dirty = true;
                        self.index = 0;
                        ui.request_redraw();
                    }
                }
                let pitch = if area.h < 112. { 43. } else { 60. };
                if area.h >= 154. {
                    let heading = match app {
                        Files => "最近项目",
                        Contacts => "全部联系人",
                        Tasks => "我的清单",
                        _ => "最近移除",
                    };
                    title(
                        &mut ui.paint,
                        r(area.x + 6., area.y, area.w - 12., 35.),
                        heading,
                        19.,
                        t.text,
                    );
                    area.y += 39.;
                    area.h -= 39.;
                }
                let rows = ((area.h / pitch) as usize).max(1);
                let items = store.data.items.iter_mut().rev().filter(|v| {
                    v.deleted == (app == Trash)
                        && (app == Trash || app == Files || v.kind.app() == app)
                });
                let mut n = 0usize;
                for (i, item) in items.enumerate() {
                    n += 1;
                    if i < rows * self.index || i >= rows * (self.index + 1) {
                        continue;
                    }
                    let q = r(
                        area.x,
                        area.y + (i % rows) as f32 * pitch,
                        area.w,
                        pitch - 3.,
                    );
                    let name = item
                        .text
                        .lines()
                        .next()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("无标题");
                    let action = if app == Trash { "还原" } else { "移除" };
                    let symbol = r(q.x + 7., q.cy() - 16., 32., 32.);
                    let label = r(q.x + 48., q.y, q.w - 110., q.h);
                    let mark = item.kind == Kind::Task && app != Trash;
                    let hit = r(
                        if mark { label.x } else { q.x },
                        q.y,
                        label.w + if mark { 0. } else { 48. },
                        q.h,
                    );
                    if ui.pressable_at(hit, |p, v, h, d| {
                        if h > 0. || d > 0. {
                            p.tint(v, 14., t.accent, (h * 21. + d * 22.) as u8)
                        }
                        let tall = q.h > 45.;
                        let x = label.x + 3. * h;
                        title(
                            p,
                            r(
                                x,
                                label.y + if tall { 4. } else { 0. },
                                label.w,
                                if tall { 26. } else { label.h },
                            ),
                            name,
                            15.,
                            if item.done { t.muted } else { t.text },
                        );
                        if tall {
                            let detail = match item.kind {
                                Kind::Mail | Kind::Message => "本地草稿",
                                Kind::Task if item.done => "已完成",
                                Kind::Task => "待办",
                                _ => item.kind.app().name(),
                            };
                            p.text(
                                r(x, label.y + 29., label.w, 21.),
                                detail,
                                Text::new(12., t.muted),
                            )
                        }
                    }) && app != Trash
                    {
                        store.origin = Some(symbol);
                        *cmd = Action::Open(item.kind.app(), item.id)
                    }
                    if button(
                        ui,
                        r(q.right() - 54., q.cy() - 15., 54., 30.),
                        action,
                        false,
                    ) {
                        item.deleted = !item.deleted;
                        if item.id == store.data.wall {
                            store.data.wall = 0
                        }
                        store.dirty = true;
                        ui.request_redraw()
                    }
                    if mark {
                        if ui.pressable_at(symbol, |p, v, h, _| {
                            let (x, y) = (v.cx(), v.cy());
                            let rad = 11. + h * 1.8;
                            p.circle(x, y, rad, t.accent);
                            if item.done {
                                p.line(
                                    &[(x - 5., y), (x - 1., y + 4.), (x + 6., y - 4.)],
                                    2.,
                                    WHITE,
                                )
                            } else {
                                p.circle(x, y, rad - 2., t.surface)
                            }
                        }) {
                            item.done = !item.done;
                            store.dirty = true;
                            ui.request_redraw()
                        }
                    } else if item.kind == Kind::Contact {
                        ui.paint.circle(symbol.cx(), symbol.cy(), 16., t.accent);
                        center(
                            &mut ui.paint,
                            symbol,
                            &name.chars().take(1).collect::<String>(),
                            15.,
                            WHITE,
                        )
                    } else {
                        icon(&mut ui.paint, item.kind.app(), symbol, now)
                    }
                }
                if n == 0 {
                    let size = ((area.h - 38.) * 0.48).clamp(0., 60.);
                    if size > 16. {
                        icon(
                            &mut ui.paint,
                            app,
                            r(area.cx() - size / 2., area.cy() - size * 0.7, size, size),
                            now,
                        )
                    }
                    let hint = match app {
                        Trash => "回收站是空的",
                        Contacts => "添加第一位联系人",
                        Tasks => "今天的清单已清空",
                        _ => "新建文档或导入照片",
                    };
                    center(
                        &mut ui.paint,
                        r(area.x, area.cy() + size * 0.36 - 4., area.w, 30.),
                        hint,
                        14.,
                        t.muted,
                    )
                }
                let pages = n.div_ceil(rows).max(1);
                self.index = self.index.min(pages - 1);
                center(
                    &mut ui.paint,
                    bottom,
                    &format!("{} 项  ·  {} / {pages}", n, self.index + 1),
                    13.,
                    t.muted,
                );
                if pages > 1 {
                    if button(ui, r(b.x, bottom.y, 48., 35.), "‹", false) {
                        self.index = (self.index + pages - 1) % pages;
                        ui.request_redraw()
                    }
                    if button(ui, r(b.right() - 48., bottom.y, 48., 35.), "›", false) {
                        self.index = (self.index + 1) % pages;
                        ui.request_redraw()
                    }
                }
            }
            Notes | Journal | Contacts | Tasks => {
                if app == Journal && self.text.is_empty() && self.doc == 0 && self.index == 0 {
                    self.index = 1;
                    self.text = format!("{} 年 {}\n", now.y, now.label())
                }
                let pad = if b.h >= 205. { 40. } else { 0. };
                if pad > 0. {
                    icon(&mut ui.paint, app, r(b.x, b.y, 30., 30.), now);
                    title(
                        &mut ui.paint,
                        r(b.x + 40., b.y, b.w - 40., 30.),
                        &format!("{}    ·    {} 字", now.label(), self.text.chars().count()),
                        14.,
                        t.muted,
                    );
                }
                field(
                    ui,
                    r(b.x, b.y + pad, b.w, b.h - 45. - pad),
                    &mut self.text,
                    mobile,
                    true,
                    "写点什么…",
                    id,
                    cmd,
                );
                if button(ui, cell(bottom, 0, 3), "保存", true) && !self.text.trim().is_empty() {
                    if let Some(item) = store
                        .data
                        .items
                        .iter_mut()
                        .find(|v| v.id == self.doc && !v.deleted)
                    {
                        item.text = self.text.clone()
                    } else {
                        self.doc = store.data.add(
                            match app {
                                Journal => Kind::Journal,
                                Contacts => Kind::Contact,
                                Tasks => Kind::Task,
                                _ => Kind::Note,
                            },
                            self.text.clone(),
                        )
                    }
                    store.dirty = true;
                    store.message = "已保存到文件".into()
                }
                if button(ui, cell(bottom, 1, 3), "文件", false) {
                    *cmd = Action::New(Files)
                }
                if button(ui, cell(bottom, 2, 3), "阅读", false) && self.doc != 0 {
                    *cmd = Action::Open(Reader, self.doc)
                }
            }
            Reader => {
                let docs: Vec<_> = store
                    .data
                    .items
                    .iter()
                    .filter(|v| !v.deleted && matches!(v.kind, Kind::Note | Kind::Journal))
                    .collect();
                let i = docs
                    .iter()
                    .position(|d| d.id == self.doc)
                    .unwrap_or_default();
                let Some(doc) = docs.get(i) else {
                    center(&mut ui.paint, b, "暂无文档", 15., t.text);
                    return;
                };
                let size = 16. + self.choice as f32 * 3.;
                let page = r(b.x, b.y, b.w, b.h - 45.);
                ui.paint
                    .smooth_rect(page, 18., mix(t.surface, 0xe9be80, 0.12));
                let content = page.inset(14.);
                let cols = (content.w / size).max(1.) as usize;
                let rows = ((content.h - 22.) / (size * 1.5)).max(1.) as usize;
                let mut lines = Vec::new();
                for line in doc.text.lines() {
                    let ch: Vec<char> = line.chars().collect();
                    if ch.is_empty() {
                        lines.push(String::new())
                    }
                    for chunk in ch.chunks(cols) {
                        lines.push(chunk.iter().collect())
                    }
                }
                let pages = lines.len().div_ceil(rows).max(1);
                self.index = self.index.min(pages - 1);
                center(
                    &mut ui.paint,
                    r(content.x, content.bottom() - 19., content.w, 19.),
                    &format!("{}    /    {pages}", self.index + 1),
                    12.,
                    t.muted,
                );
                for (i, line) in lines.iter().skip(self.index * rows).take(rows).enumerate() {
                    ui.paint.text(
                        r(
                            content.x,
                            content.y + i as f32 * size * 1.5,
                            content.w,
                            size * 1.5,
                        ),
                        line,
                        if i == 0 && self.index == 0 {
                            Text::new(size + 1., t.text).bold()
                        } else {
                            Text::new(size, t.text).serif()
                        },
                    )
                }
                if button(ui, cell(bottom, 0, 3), "换文档", false) {
                    self.doc = docs[(i + 1) % docs.len()].id;
                    self.index = 0;
                    ui.request_redraw()
                }
                if button(ui, cell(bottom, 1, 3), "字号", false) {
                    self.choice = (self.choice + 1) % 3;
                    self.index = 0;
                    ui.request_redraw()
                }
                if button(ui, cell(bottom, 2, 3), "下一页", true) {
                    self.index = (self.index + 1) % lines.len().div_ceil(rows).max(1);
                    ui.request_redraw()
                }
            }
            Camera | Photos => {
                let mut photos = vec![0];
                photos.extend(
                    store
                        .data
                        .items
                        .iter()
                        .filter(|i| i.kind == Kind::Photo && !i.deleted)
                        .map(|i| i.id),
                );
                let index = photos.iter().position(|i| *i == self.doc).unwrap_or(0);
                self.doc = photos[index];
                let a = r(b.x, b.y, b.w, b.h - 48.);
                if app == Camera {
                    ui.paint.smooth_rect(a, 19., 0x131b2e);
                    for dx in [-1., 1.] {
                        for dy in [-1., 1.] {
                            let x = a.cx() + dx * (a.w * 0.5 - 21.);
                            let y = a.cy() + dy * (a.h * 0.5 - 21.);
                            ui.paint.line(
                                &[(x - dx * 14., y), (x, y), (x, y - dy * 14.)],
                                2.,
                                0xecf3ff,
                            );
                        }
                    }
                    let h = (a.w.min(a.h) * 0.31).min(91.);
                    icon(
                        &mut ui.paint,
                        app,
                        r(a.cx() - h * 0.5, a.cy() - h * 0.8, h, h),
                        now,
                    );
                    center(
                        &mut ui.paint,
                        r(a.x, a.cy() + h * 0.3, a.w, 32.),
                        "轻点拍照启用镜头",
                        14.,
                        WHITE,
                    );
                    if button(ui, cell(bottom, 0, 2), "拍照", true) {
                        store.image_request = 2
                    }
                    if button(ui, cell(bottom, 1, 2), "从相册导入", false) {
                        store.image_request = 1
                    }
                } else {
                    if let Some(img) = store.photo(self.doc) {
                        let input = ui.canvas_input(a);
                        self.zoom = (self.zoom.max(1.) * input.zoom.exp()).clamp(1., 8.);
                        let ratio = (a.w / img.width() as f32).min(a.h / img.height() as f32);
                        let (w, h) = (img.width() as f32 * ratio, img.height() as f32 * ratio);
                        let reset = r(a.right() - 72., a.y + 7., 65., 28.);
                        if input.tapped.is_some() {
                            self.zoom = if self.zoom > 1.01 { 1. } else { 2. }
                        }
                        let goal = 1. / self.zoom;
                        let span = ui
                            .animate_crop(("photos", id, self.doc), r(0., 0., goal, goal))
                            .w
                            .clamp(0.125, 1.);
                        let edge = (1. - span) * 0.5;
                        self.pan[0] = (self.pan[0] - input.pan[0] * span / w).clamp(-edge, edge);
                        self.pan[1] = (self.pan[1] - input.pan[1] * span / h).clamp(-edge, edge);
                        let uv = r(edge + self.pan[0], edge + self.pan[1], span, span);
                        ui.paint
                            .image_region(r(a.cx() - w / 2., a.cy() - h / 2., w, h), img, uv);
                        ui.paint.liquid(reset, 14., INK, 140);
                        center(
                            &mut ui.paint,
                            reset,
                            &format!("{:.0}%", 100. / span),
                            13.,
                            WHITE,
                        );
                    }
                    let name = format!("{} / {}", index + 1, photos.len());
                    let tag = r(a.x + 6., a.y + 6., 67., 27.);
                    ui.paint.tint(tag, 14., INK, 160);
                    center(&mut ui.paint, tag, &name, 13., WHITE);
                    if button(ui, cell(bottom, 0, 4), "‹", false) {
                        self.doc = photos[(index + photos.len() - 1) % photos.len()];
                        ui.request_redraw()
                    }
                    if button(ui, cell(bottom, 1, 4), "›", false) {
                        self.doc = photos[(index + 1) % photos.len()];
                        ui.request_redraw()
                    }
                    if self.doc != photos[index] {
                        self.pan = [0.; 2];
                        self.zoom = 1.;
                    }
                    if button(ui, cell(bottom, 2, 4), "导入", false) {
                        store.image_request = 1
                    }
                    if button(ui, cell(bottom, 3, 4), "设壁纸", true) {
                        store.data.wall = self.doc;
                        store.dirty = true;
                        store.message = "桌面壁纸已更新".into();
                        ui.request_redraw()
                    }
                }
            }
            Sketch => {
                let paper = r(b.x, b.y, b.w, b.h - 48.);
                let palette = [INK, BLUE, 0xf56665, 0xffb336, 0x31b786, 0xa955da, WHITE];
                let input = ui.canvas_input(paper);
                if let Some([x, y]) = input.contact.or(input.drag_position) {
                    let pt = (
                        ((x - paper.x) / paper.w).clamp(0., 1.),
                        ((y - paper.y) / paper.h).clamp(0., 1.),
                    );
                    if self.offset == 0 {
                        self.strokes.push((palette[self.choice], vec![pt]));
                        self.offset = 1;
                    }
                    if let Some((_, stroke)) = self.strokes.last_mut()
                        && stroke.last() != Some(&pt)
                    {
                        stroke.push(pt)
                    }
                }
                if input.released || input.cancelled {
                    self.offset = 0
                }
                let draw = |this: &Self, p: &mut Painter, a: Rect| {
                    p.rounded(a, 4., WHITE);
                    for (c, stroke) in &this.strokes {
                        let points = stroke
                            .iter()
                            .map(|(x, y)| (a.x + x * a.w, a.y + y * a.h))
                            .collect::<Vec<_>>();
                        if points.len() == 1 {
                            p.circle(points[0].0, points[0].1, 2., *c)
                        } else {
                            p.line(&points, if *c == WHITE { 16. } else { 4. }, *c)
                        }
                    }
                };
                draw(self, &mut ui.paint, paper);
                let w = (b.w - 111.) / 7.;
                for (i, c) in palette.iter().enumerate() {
                    let q = r(b.x + i as f32 * w, bottom.y, w, 35.);
                    if i == self.choice {
                        ui.paint
                            .circle(q.cx(), q.cy(), (w * 0.49).min(15.), 0x93b2d8)
                    }
                    ui.paint.circle(q.cx(), q.cy(), (w * 0.36).min(11.), *c);
                    if ui.clickable_at(q, |_, _, _| {}) {
                        self.choice = i;
                        ui.request_redraw()
                    }
                }
                if button(ui, r(b.right() - 109., bottom.y, 51., 35.), "撤销", false) {
                    self.strokes.pop();
                    ui.request_redraw()
                }
                if button(ui, r(b.right() - 54., bottom.y, 54., 35.), "保存", true) {
                    let s = (1200. / paper.w.max(paper.h)).min(2.);
                    if let Some(mut image) = Pixmap::new((paper.w * s) as u32, (paper.h * s) as u32)
                    {
                        ui.paint.layer(&mut image, s, |p| {
                            draw(self, p, r(0., 0., paper.w, paper.h))
                        });
                        store.add_photo(image);
                    }
                }
            }
            _ => {}
        }
    }
}

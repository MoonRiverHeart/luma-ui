use crate::{music::Music, nav::Page, scene, stages, stars};
use luma_ui::{Pixmap, Rect as R, Text, TimelineItem, Ui, mix, viewport::ScaleMode};

#[derive(Default)]
pub struct Demos {
    atlas: Atlas,
    pub music: Music,
    pub video: luma_video::VideoMap,
    studio: Studio,
    activity: Activity,
    count: i64,
    task: usize,
    result: Option<usize>,
    probe: Probe,
}

impl Demos {
    pub fn leave(&mut self, page: Page) {
        match page {
            Page::Workbench => self.studio.image = None,
            Page::Music => self.music.pause(),
            Page::Video => self.video.suspend(),
            Page::Motion => self.probe = Probe::default(),
            _ => {}
        }
    }
    pub fn suspend(&mut self) {
        self.studio.image = None;
        self.atlas.data = Vec::new();
        self.music.pause();
        self.video.background();
        self.probe = Probe::default();
    }
    pub fn show(&mut self, page: Page, ui: &mut Ui, r: R) {
        match page {
            Page::Atlas => self.atlas.show(ui, r),
            Page::Workbench => self.studio.show(ui, r),
            Page::Activity => self.activity.show(ui, r),
            Page::Music => self.music.show(ui, r),
            Page::Video => self.video.show(ui, r),
            Page::Counter => counter(ui, r, &mut self.count),
            Page::Agent => agent(ui, r, &mut self.task, &mut self.result),
            Page::Motion => self.probe.show(ui, r),
            _ => unreachable!(),
        }
    }
}

pub use crate::shared::split;
use crate::shared::{Probe, task_layout};
pub use crate::shared::{button, row};
fn counter(ui: &mut Ui, r: R, count: &mut i64) {
    let t = ui.theme;
    let card = R {
        y: r.cy() - r.h.min(346.) / 2.,
        h: r.h.min(346.),
        ..r
    };
    ui.paint.panel(card, t);
    let h = (card.h * 0.24).min(52.);
    let n = R::new(card.x + 10., card.y + 4., r.w - 20., card.h - h - 24.);
    ui.paint.text(
        n,
        &count.to_string(),
        ui.style().heading((n.h * 0.6).min(76.), t.accent).center(),
    );
    let w = (r.w - 44.) / 3.;
    for (i, label) in ["- 1", "重置", "+ 1"].iter().enumerate() {
        if button(
            ui,
            R::new(
                r.x + 14. + i as f32 * (w + 8.),
                card.bottom() - h - 14.,
                w,
                h,
            ),
            label,
            i == 2,
        ) {
            *count = match i {
                0 => count.saturating_sub(1),
                1 => 0,
                _ => count.saturating_add(1),
            };
        }
    }
}

#[derive(Default)]
struct Atlas {
    data: Vec<stars::Star>,
    first: usize,
    selected: usize,
    anchor: usize,
    marked: std::collections::HashSet<usize>,
    grid: bool,
}
impl Atlas {
    fn show(&mut self, ui: &mut Ui, r: R) {
        if self.data.is_empty() {
            self.data = stars::generate();
        }
        let (sky, list) = split(r, r.h * 0.55);
        let t = ui.theme;
        let header = row(sky, 0., 32.);
        ui.paint
            .text(header, "1,000,000", ui.style().heading(19., t.text));
        ui.at(R::new(header.right() - 86., header.y, 86., 28.), |ui| {
            ui.switch("网格", &mut self.grid);
        });
        let map = row(sky, 37., sky.h - 37.);
        let start = self.selected / 1000 * 1000;
        let field = &self.data[start..start + 1000];
        let point = |s: &stars::Star| {
            [
                map.x + 6. + (map.w - 12.) * s.x as f32 / 65535.,
                map.y + 6. + (map.h - 12.) * s.y as f32 / 65535.,
            ]
        };
        let hit = ui.viewport_with_background(map, [1, 1], ScaleMode::Stretch, 0x192339, |p, _| {
            if self.grid {
                for i in 1..6 {
                    p.rounded(
                        R::new(map.x + map.w * i as f32 / 6., map.y, 1., map.h),
                        0.,
                        0x2f3952,
                    );
                    p.rounded(
                        R::new(map.x, map.y + map.h * i as f32 / 6., map.w, 1.),
                        0.,
                        0x2f3952,
                    );
                }
            }
            for star in field {
                let [x, y] = point(star);
                let side = if star.magnitude() < 1.8 { 2. } else { 1. };
                p.rounded(
                    R::new(x.round(), y.round(), side, side),
                    0.,
                    mix(0x192339, 0xe8edff, 1. - star.magnitude() / 11.),
                );
            }
            let [x, y] = point(&self.data[self.selected]);
            p.circle(x, y, 6., 0xffb980);
            p.circle(x, y, 3.5, 0x192339);
            p.circle(x, y, 1.8, 0xffffff);
        });
        if let Some([u, v]) = hit.released {
            let dist = |s: &stars::Star| {
                let [x, y] = point(s);
                (map.x + u * map.w - x).powi(2) + (map.y + v * map.h - y).powi(2)
            };
            self.selected = start
                + field
                    .iter()
                    .enumerate()
                    .min_by(|a, b| dist(a.1).total_cmp(&dist(b.1)))
                    .unwrap()
                    .0;
            self.first = self.selected;
            ui.request_redraw();
        }
        let mut marked = self.marked.contains(&self.selected);
        ui.at(row(list, 0., 28.), |ui| {
            if ui.checkbox(&format!("标记 LX-{:07}", self.selected + 1), &mut marked) {
                if marked {
                    self.marked.insert(self.selected);
                } else {
                    self.marked.remove(&self.selected);
                }
            }
        });
        let body = row(list, 34., list.h - 72.);
        let cap = ((body.h / 36.) as usize).max(1);
        let mut seek = self.first as f32;
        ui.at(row(list, list.h - 28., 28.), |ui| {
            if ui.slider(&mut seek, 0.0..=(stars::COUNT - cap) as f32) {
                self.first = seek.round() as usize;
            }
        });
        let hit = R {
            w: body.w - 12.,
            ..body
        };
        if let Some(d) = ui.text_drag(hit) {
            if d.started {
                self.anchor = self.first;
            }
            let delta = d.start[1] - d.end[1];
            self.first = self
                .anchor
                .saturating_add_signed((delta / 36.).round() as isize)
                .min(stars::COUNT - cap);
            if d.released && delta.abs() < 9. && hit.contains(d.end) {
                let i = ((d.end[1] - hit.y) / 36.) as usize;
                if i < cap {
                    self.selected = self.first + i;
                    ui.request_redraw();
                }
            }
        }
        ui.scroll_list(body, &mut self.first, stars::COUNT, cap);
        for (i, s) in self.data[self.first..self.first + cap].iter().enumerate() {
            let id = self.first + i;
            let line = row(hit, i as f32 * 36., 34.);
            if id == self.selected {
                ui.paint.control(line, 8., mix(t.surface, t.accent, 0.15));
            }
            let (class, c) = stars::CLASSES[s.class as usize];
            ui.paint.circle(line.x + 12., line.cy(), 4.5, c);
            ui.paint.text(
                R {
                    x: line.x + 25.,
                    w: line.w - 93.,
                    ..line
                },
                &format!("LX-{:07}   {}", id + 1, class),
                Text::new(14., t.text),
            );
            ui.paint.text(
                R {
                    w: line.w - 16.,
                    ..line
                },
                &format!("{:.2}", s.magnitude()),
                Text::new(14., t.muted).right(),
            );
            if self.marked.contains(&id) {
                ui.paint.circle(line.right() - 5., line.cy(), 3., t.accent);
            }
        }
    }
}

struct Studio {
    planets: [scene::Planet; 8],
    id: usize,
    wire: bool,
    image: Option<Pixmap>,
    material: [usize; 8],
    swatches: Vec<Pixmap>,
}
impl Default for Studio {
    fn default() -> Self {
        Self {
            planets: scene::OBJECTS.map(|(_, _, position, radius, m)| scene::Planet {
                position,
                radius,
                tilt: 22.,
                rings: radius == 125.,
                bands: radius >= 30.,
                tint: scene::tint(m),
            }),
            id: 0,
            wire: false,
            image: None,
            material: scene::OBJECTS.map(|v| v.4),
            swatches: Vec::new(),
        }
    }
}
impl Studio {
    fn show(&mut self, ui: &mut Ui, r: R) {
        let t = ui.theme;
        let (art, panel) = split(r, 274.);
        let h = (panel.h / 5.5).clamp(29., 48.);
        let head = row(panel, 0., h);
        if button(ui, R { w: 46., ..head }, "<", false) {
            self.id = (self.id + 7) % 8;
        }
        if button(
            ui,
            R {
                x: head.right() - 46.,
                w: 46.,
                ..head
            },
            ">",
            false,
        ) {
            self.id = (self.id + 1) % 8;
        }
        ui.paint.text(
            head,
            scene::OBJECTS[self.id].0,
            ui.style().heading(17., t.text).center(),
        );
        let p = &mut self.planets[self.id];
        let mut dirty = false;
        for (i, (name, v, range)) in [
            ("半径", &mut p.radius, 5.0..=160.),
            ("倾角", &mut p.tilt, -70.0..=70.),
        ]
        .into_iter()
        .enumerate()
        {
            let line = row(panel, h + (panel.h - h) * (i as f32 + 0.48) / 4. - 14., 28.);
            ui.paint.text(line, name, Text::new(14., t.muted));
            dirty |= ui.at(
                R {
                    x: line.x + 46.,
                    w: line.w - 46.,
                    ..line
                },
                |ui| ui.slider(v, range),
            );
        }
        let y = panel.y + h + (panel.h - h) * 0.625;
        for (i, (label, v)) in [("光环", &mut p.rings), ("线框", &mut self.wire)]
            .into_iter()
            .enumerate()
        {
            dirty |= ui.at(
                R::new(
                    panel.x + i as f32 * panel.w * 0.5,
                    y - 14.,
                    panel.w * 0.5 - 8.,
                    28.,
                ),
                |ui| ui.switch(label, v),
            );
        }
        if self.swatches.is_empty() {
            self.swatches = (0..6).map(scene::swatch).collect();
        }
        let side = (panel.w / 6. - 6.).min((panel.h - h) / 4. - 4.).min(46.);
        for (i, img) in self.swatches.iter().enumerate() {
            let cx = panel.x + (i as f32 + 0.5) * panel.w / 6.;
            let cy = panel.bottom() - side / 2. - 2.;
            let tile = R::new(cx - side / 2., cy - side / 2., side, side);
            if ui.clickable(tile, |paint, _, _| {
                if self.material[self.id] == i {
                    paint.circle(cx, cy, side * 0.5 + 2., t.accent);
                }
                paint.image_fit(tile, img);
            }) {
                p.tint = scene::tint(i);
                self.material[self.id] = i;
                dirty = true;
            }
        }
        let scale = ui.paint.scale().min(640. / art.w.max(art.h));
        let w = (art.w * scale).round().max(1.) as u32;
        let h = (art.h * scale).round().max(1.) as u32;
        if dirty
            || self
                .image
                .as_ref()
                .is_none_or(|p| p.width() != w || p.height() != h)
        {
            self.image = Some(scene::render(w, h, &self.planets, self.wire));
        }
        if let Some([u, v]) = ui
            .image_viewport(art, self.image.as_ref().unwrap(), ScaleMode::Stretch)
            .released
        {
            let area = R::new(0., 0., w as f32, h as f32);
            if let Some(id) = self.planets.iter().rposition(|p| {
                let b = p.bounds(area);
                (u * area.w - b.cx()).hypot(v * area.h - b.cy()) <= b.w * 0.5 + 5.
            }) {
                self.id = id;
                ui.request_redraw();
            }
        }
    }
}

#[derive(Default)]
struct Activity {
    selected: usize,
    folded: std::collections::HashSet<usize>,
    first: usize,
    accent: usize,
}
impl Activity {
    fn show(&mut self, ui: &mut Ui, r: R) {
        let (timeline, logs) = if r.w > r.h && r.w >= 360. {
            let w = r.w * 0.40;
            (
                R { w, ..r },
                R {
                    x: r.x + w + 10.,
                    w: r.w - w - 10.,
                    ..r
                },
            )
        } else {
            let h = (r.h * 0.52).min(204.);
            (row(r, 0., h), row(r, h + 10., r.h - h - 10.))
        };
        let old = ui.theme;
        ui.theme.accent = [old.accent, 0x589a92, 0x9980be][self.accent];
        let t = ui.theme;
        let compact = timeline.h < 184.;
        let height = if compact { timeline.h / 4. } else { 50. };
        for (i, &(stamp, title)) in stages::STAGES.iter().enumerate() {
            let item = TimelineItem {
                stamp,
                title,
                selected: i == self.selected,
                muted: false,
            };
            let line = row(timeline, i as f32 * height, height);
            let clicked = if compact {
                button(ui, line.inset(1.), title, item.selected)
            } else {
                ui.timeline_item(line, item, i == 0, i == 2).clicked
            };
            if clicked {
                self.selected = i;
                self.first = 0;
                self.folded.remove(&i);
            }
        }
        let line = row(timeline, 3. * height, timeline.h - 3. * height);
        ui.paint.text(line, "强调色", Text::new(14., t.text));
        for (i, c) in [old.accent, 0x589a92, 0x9980be].into_iter().enumerate() {
            let target = R::new(
                line.right() - 3. * 32. + i as f32 * 32.,
                line.y,
                32.,
                line.h,
            );
            if ui.clickable(target, |p, _, _| {
                if i == self.accent {
                    p.circle(target.cx(), target.cy(), 13., t.text);
                    p.circle(target.cx(), target.cy(), 11., t.background);
                }
                p.circle(target.cx(), target.cy(), 9., c);
            }) {
                self.accent = i;
            }
        }
        let header = row(logs, 0., 38.);
        ui.fold_header(
            header,
            self.selected,
            &mut self.folded,
            Default::default(),
            |p| {
                p.text(
                    R {
                        x: header.x + 34.,
                        w: header.w - 40.,
                        ..header
                    },
                    stages::STAGES[self.selected].1,
                    Text::new(15., t.text).bold(),
                );
            },
        );
        if !self.folded.contains(&self.selected) {
            let body = row(logs, 44., logs.h - 44.);
            let cap = (body.h / 32.) as usize;
            ui.scroll_list(body, &mut self.first, 24, cap);
            for i in 0..cap.min(24) {
                let n = self.first + i + 1;
                let text = stages::batch(self.selected, n);
                ui.paint.text(
                    row(body, i as f32 * 32., 32.),
                    &text,
                    Text::new(
                        14.,
                        if n.is_multiple_of(7) {
                            t.accent
                        } else {
                            t.text
                        },
                    ),
                );
            }
        }
        ui.theme = old;
    }
}

// Sample workspace is part of the binary. A demo never needs access to the
// phone's files, a desktop executable, or a network credential.
const WORKSPACE: [(&str, &str); 5] = [
    ("counter.rs", include_str!("../../examples/counter.rs")),
    ("activity.rs", include_str!("../../examples/activity.rs")),
    ("workbench.rs", include_str!("../../examples/workbench.rs")),
    (
        "atlas/main.rs",
        include_str!("../../examples/atlas/main.rs"),
    ),
    (
        "motion_probe.rs",
        include_str!("../../examples/motion_probe.rs"),
    ),
];
fn agent(ui: &mut Ui, r: R, task: &mut usize, result: &mut Option<usize>) {
    let (a, b) = task_layout(r, 178., 300.);
    let t = ui.theme;
    ui.paint.text(
        row(a, 0., 24.),
        "本地工具   /   examples",
        ui.style().heading(16., t.text),
    );
    let h = (a.h / 3.6).min(44.);
    ui.at(row(a, 31., h), |ui| {
        ui.segmented(&["概览", "行数", "搜索"], task);
    });
    if a.h >= 170. {
        ui.paint.text(
            row(a, 84., 26.),
            ["列出示例文件", "统计代码行数", "搜索 ui.button"][*task],
            Text::new(14., t.muted),
        );
    }
    if button(ui, row(a, (a.h - h).min(128.), h), "运行", true) {
        *result = Some(*task);
    }
    ui.paint.panel(b, t);
    if let Some(mode) = *result {
        let height = ((b.h - 12.) / 6.).min(46.);
        let mut sum = 0;
        for (i, (name, source)) in WORKSPACE.iter().enumerate() {
            let line = row(b, 6. + height * i as f32, height);
            let line = R {
                x: line.x + 10.,
                w: line.w - 20.,
                ..line
            };
            let count = match mode {
                0 => source.len(),
                1 => source.lines().count(),
                _ => source.matches("ui.button").count(),
            };
            sum += count;
            ui.paint.text(line.inset(8.), name, Text::new(14., t.text));
            ui.paint.text(
                line.inset(8.),
                &count.to_string(),
                Text::new(14., t.accent).bold().right(),
            );
        }
        ui.paint.text(
            row(b, 6. + 5. * height, height),
            &format!("合计   {sum} {}", ["bytes", "行", "处匹配"][mode]),
            Text::new(14., t.accent).bold().center(),
        );
    } else {
        let step = (b.h / 6.).min(50.);
        for (i, (file, _)) in WORKSPACE.iter().enumerate() {
            let line = row(b, (i as f32 + 0.5) * step, step);
            ui.paint.circle(line.x + 24., line.cy(), 3.5, t.accent);
            ui.paint.text(
                R {
                    x: line.x + 42.,
                    w: line.w - 54.,
                    ..line
                },
                file,
                Text::new(15., t.text),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app::App, navigation::DEMOS};
    use luma_ui::{Context, MobileSurface, TouchPhase::*};

    struct Phone {
        app: App,
        screen: MobileSurface,
    }
    impl Phone {
        fn new() -> Self {
            let ctx =
                Context::with_font(include_bytes!("../assets/LumaSubset.ttf").to_vec()).unwrap();
            let mut phone = Self {
                app: App::default(),
                screen: MobileSurface::new(ctx),
            };
            phone.draw();
            phone
        }
        fn draw(&mut self) {
            self.screen
                .render(400, 800, 1., |ui| self.app.show(ui))
                .unwrap();
        }
        fn tap(&mut self, x: f32, y: f32) {
            self.screen.touch(1, Start, x, y);
            self.screen.touch(1, End, x, y);
            self.draw();
            self.draw();
        }
    }

    #[test]
    fn expressive_motion_survives_navigation_and_resume() {
        use luma_ui::MotionMode;
        let mut p = Phone::new();
        assert_eq!(p.screen.motion_mode(), MotionMode::Standard);
        p.tap(177., 28.);
        assert_eq!(p.screen.motion_mode(), MotionMode::Expressive);
        p.tap(125., 758.);
        assert_eq!(p.app.page, Page::Rgba);
        assert!(p.screen.redraw_after().is_some());
        p.screen.suspend();
        p.draw();
        assert_eq!(p.screen.motion_mode(), MotionMode::Expressive);
        p.tap(177., 28.);
        assert_eq!(p.screen.motion_mode(), MotionMode::Standard);
    }

    #[test]
    fn launcher_reaches_every_demo_and_preserves_state_on_rotation() {
        let mut p = Phone::new();
        // This test taps the next page immediately without advancing time.
        p.screen.set_motion_mode(luma_ui::MotionMode::Reduced);
        for (i, page) in DEMOS.into_iter().enumerate() {
            p.tap(350., 758.);
            assert_eq!(p.app.page, Page::All);
            if page == Page::Video {
                p.tap(195., 680.);
            } else {
                p.tap(75. + (i % 3) as f32 * 125., 190. + (i / 3) as f32 * 168.);
            }
            assert_eq!(p.app.page, page);
            if page == Page::Counter {
                p.tap(306., 524.);
                assert_eq!(p.app.demos.count, 1);
            }
        }
        p.screen.set_safe_insets(30, 20, 24, 16);
        p.screen.render(800, 400, 1., |ui| p.app.show(ui)).unwrap();
        for phase in [Start, End] {
            p.screen.touch(2, phase, 70., 60.);
        }
        p.screen.render(800, 400, 1., |ui| p.app.show(ui)).unwrap();
        assert_eq!(p.app.page, Page::Gallery);
        assert_eq!(p.app.demos.count, 1);
        p.app.release_images();
        assert!(p.app.demos.atlas.data.is_empty());
    }

    #[test]
    fn taps_during_transition_settle_the_page_without_triggering_hidden_tiles() {
        let mut p = Phone::new();
        p.tap(350., 758.);
        p.tap(75., 198.);
        assert_eq!(p.app.page, Page::All);
        p.tap(75., 198.);
        assert_eq!(p.app.page, Page::Gallery);
        p.tap(125., 758.);
        assert_eq!(p.app.page, Page::Rgba);
        p.tap(350., 758.);
        assert_eq!(p.app.page, Page::All);
    }

    #[test]
    fn image_picker_is_modal_and_returns_to_rgba() {
        let mut p = Phone::new();
        p.tap(125., 758.);
        assert_eq!(p.app.page, Page::Rgba);
        p.tap(64., 28.);
        assert!(p.app.request_image);
        p.app.image = Pixmap::new(32, 32);
        p.draw();
        p.tap(350., 28.);
        assert!(p.app.image.is_none());
        assert_eq!(p.app.page, Page::Rgba);
    }
}

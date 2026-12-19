use super::bench::Case::{self, *};
use luma_ui::{
    Color, Pixmap, Rect as R, Text, TimelineItem, Ui,
    color_picker::{ColorPicker, PickerLayout, Rgba},
    dock::{Axis, Split, Tabs},
    grid::Grid,
    inspector::{Property, Value},
    mix,
    tree::{Tree, TreeAction},
    viewport::{CachedImage, ScaleMode},
};
use std::{collections::HashMap, rc::Rc};

pub const COUNT: usize = 1_000_000;
const CLASSES: [(&str, Color); 6] = [
    ("A", 0x699ac2),
    ("B", 0x817fc4),
    ("F", 0x4b9996),
    ("G", 0xc79736),
    ("K", 0xda8352),
    ("M", 0xb65c72),
];

struct Star {
    x: u16,
    y: u16,
    class: u8,
    raw_magnitude: u16,
}

impl Star {
    fn magnitude(&self) -> f32 {
        self.raw_magnitude as f32 / 8192. + 1.
    }
}

pub struct Catalog {
    stars: Rc<Vec<Star>>,
    // Each view owns only its editable flags, one bit per record.
    marks: Vec<u64>,
    sectors: Tree<usize>,
    split: Split,
    tabs: Tabs<usize>,
    first: usize,
    selected: usize,
    session: usize,
    grid: bool,
    zoom: f32,
    channel: usize,
    palette: ColorPicker,
    exposure: Property,
    notes: HashMap<usize, String>,
    observer: String,
    cursor: [f32; 2],
    spectrum: CachedImage,
    pub dark: bool,
    pub hits: [R; Case::ALL.len()],
}

impl Catalog {
    pub fn new() -> Self {
        let mut seed = 314159u32;
        let mut random = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 16) as u16
        };
        let stars = (0..COUNT)
            .map(|_| Star {
                x: random(),
                y: random(),
                class: (random() as usize % CLASSES.len()) as u8,
                raw_magnitude: random(),
            })
            .collect();
        Self::with_stars(Rc::new(stars))
    }

    pub fn fresh_view(&self) -> Self {
        Self::with_stars(Rc::clone(&self.stars))
    }

    fn marked(&self, id: usize) -> bool {
        self.marks[id / 64] & (1 << (id % 64)) != 0
    }

    fn with_stars(stars: Rc<Vec<Star>>) -> Self {
        let mut marks = vec![0; COUNT.div_ceil(64)];
        for id in (0..COUNT).step_by(13) {
            marks[id / 64] |= 1 << (id % 64);
        }
        let mut sectors = Tree::default();
        for i in 0..10 {
            let root = 1000 + i;
            sectors.insert(root, None);
            for j in 0..100 {
                sectors.insert(i * 100 + j, Some(root));
            }
            sectors.set_expanded(root, true);
        }
        sectors.set_selected(Some(0));
        let mut tabs = Tabs::default();
        tabs.bar_height = 36.;
        for (i, name) in ["星表", "图集", "取色"].iter().enumerate() {
            tabs.add(i, *name, false);
        }
        tabs.select(0);
        let mut spectrum = Pixmap::new(512, 256).unwrap();
        for (i, pixel) in spectrum
            .data_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            let x = (i % 512) as f32 / 512.;
            let y = (i / 512) as f32 / 256.;
            let c = mix(mix(0x2a4078, 0xfd8359, x), mix(0x80cdd1, 0xffdf96, x), y);
            pixel.copy_from_slice(&((c << 8) | 255).to_be_bytes());
        }
        Self {
            stars,
            marks,
            sectors,
            tabs,
            split: Split::new(Axis::Horizontal, 0.235),
            first: 0,
            selected: 0,
            session: 0,
            grid: true,
            zoom: 0.55,
            channel: 0,
            palette: ColorPicker::new(Rgba::from_packed(0xf6ac72ff)),
            exposure: Property::new("曝光补偿", Value::Float(0.42)).slider(0.0..=1.0),
            notes: HashMap::new(),
            observer: "Luma Lab".into(),
            cursor: [0.62, 0.52],
            spectrum: CachedImage::new(spectrum),
            dark: false,
            hits: [R::default(); Case::ALL.len()],
        }
    }

    pub fn setup(&mut self, case: Case) {
        self.tabs.select(match case {
            Tile => 1,
            Lens => 2,
            _ => 0,
        });
        self.first = 0;
        self.sectors.set_expanded(1000, true);
    }

    // A missed hit, stalled scroll or an unfocused editor is a failed sample.
    pub fn value(&self, case: Case) -> u64 {
        let bits = |v: f32| v.to_bits() as u64;
        match case {
            Branch => self.sectors.is_expanded(1000) as u64,
            Leaf => self.sectors.selected().unwrap_or(usize::MAX) as u64,
            Splitter => bits(self.split.split_ratio),
            Wheel | Thumb => self.first as u64,
            Row | Next | Tile => self.selected as u64,
            Tab => self.tabs.active_index() as u64,
            Timeline => self.session as u64,
            Map => bits(self.cursor[0]),
            Toggle => self.grid as u64,
            Check => self.marked(self.selected) as u64,
            Segment => self.channel as u64,
            Slide => bits(self.zoom),
            Inspector => bits(self.exposure()),
            Line => self.observer.len() as u64,
            Multi => self.notes.get(&self.selected).map_or(0, String::len) as u64,
            Red | Green | Blue | Alpha | Lens => self.palette.color().packed() as u64,
            Night => self.dark as u64,
        }
    }

    fn exposure(&self) -> f32 {
        match self.exposure.value() {
            Value::Float(v) => *v,
            _ => unreachable!(),
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, body: R) {
        let right = R::new(body.right() - 320., body.y, 320., body.h);
        let left = R::new(body.x, body.y, body.w - 338., body.h);
        self.split.set_limits(174. / left.w, 0.31);
        let panes = ui.dock_split(left, &mut self.split);
        self.hits[Splitter as usize] = panes.divider;
        let mut r = panes.first;
        r.w = r.w.round() - 12.;
        self.navigation(ui, r);
        let mut center = panes.second;
        center.x = center.x.round() + 14.;
        center.w = center.w.round() - 14.;
        self.browse(ui, center);
        self.inspector(ui, right);
    }

    fn navigate(&mut self, id: usize) {
        self.first = id;
        self.selected = id;
        self.tabs.select(0);
    }

    fn navigation(&mut self, ui: &mut Ui, r: R) {
        let t = ui.theme;
        let title = ui.style().heading(19., t.text);
        let at = |y, h| R::new(r.x, y, r.w, h);
        ui.paint.text(at(r.y, 30.), "观测分区", title);
        ui.paint.text(
            at(r.y + 32., 20.),
            "1,000 分区   /   每区 1,000",
            Text::new(13., t.muted),
        );
        let area = at(r.y + 64., r.h - 272.);
        self.hits[Branch as usize] = R::new(area.x, area.y, 20., 24.);
        self.hits[Leaf as usize] = at(area.y + 24., 24.);
        let action = ui.tree(area, &mut self.sectors, |id| {
            if id >= 1000 {
                format!("天区   {:02}", id - 999)
            } else {
                format!("Field   {:04}", id + 1)
            }
        });
        if let Some(TreeAction::Selected(id)) = action {
            self.navigate(if id >= 1000 {
                (id - 1000) * 100000
            } else {
                id * 1000
            });
        }
        let y = r.bottom() - 199.;
        ui.paint.rounded(at(y, 1.), 0., t.border);
        ui.paint.text(at(y + 10., 28.), "观测记录", title);
        for (i, (time, name, id)) in [
            ("22:18", "北天巡测", 0),
            ("20:42", "黄道天区", 408000),
            ("19:06", "南天深场", 917000),
        ]
        .iter()
        .enumerate()
        {
            let row = at(y + 47. + 51. * i as f32, 50.);
            if i == 0 {
                self.hits[Timeline as usize] = row;
            }
            if ui
                .timeline_item(
                    row,
                    TimelineItem {
                        stamp: time,
                        title: name,
                        selected: self.session == i,
                        muted: false,
                    },
                    i == 0,
                    i == 2,
                )
                .clicked
            {
                self.session = i;
                self.navigate(*id);
                self.sectors.set_selected(Some(*id / 1000));
            }
        }
    }

    fn sky(&mut self, ui: &mut Ui, r: R) {
        self.hits[Map as usize] = r;
        let ink = self.palette.color().over(0x20293a);
        let exposure = self.exposure();
        let bg = [0x202938, 0x293031, 0x352a32][self.channel];
        let response = ui.viewport_with_background(r, [1, 1], ScaleMode::Stretch, bg, |p, _| {
            if self.grid {
                for i in 1..8 {
                    p.rounded(
                        R::new(r.x + (r.w * i as f32 / 8.).round(), r.y, 1., r.h),
                        0.,
                        mix(bg, 0xffffff, 0.065),
                    );
                }
                for i in 1..3 {
                    p.rounded(
                        R::new(r.x, r.y + (r.h * i as f32 / 3.).round(), r.w, 1.),
                        0.,
                        mix(bg, 0xffffff, 0.065),
                    );
                }
            }
            let point = |s: &Star| {
                (
                    r.x + 6. + s.x as f32 / 65535. * (r.w - 12.),
                    r.y + 6. + s.y as f32 / 65535. * (r.h - 12.),
                )
            };
            let field = self.selected / 1000 * 1000;
            for s in &self.stars[field..field + 1000] {
                let (x, y) = point(s);
                let side = if s.magnitude() < 1.4 { 2. } else { 1. };
                p.rounded(
                    R::new(x.round(), y.round(), side, side),
                    0.,
                    mix(
                        bg,
                        0xf5f5ff,
                        (0.95 - s.magnitude() / 10.) * (0.5 + exposure),
                    ),
                );
            }
            let mut last = None;
            for s in &self.stars[field..field + 7] {
                let pos = point(s);
                if let Some(start) = last {
                    p.line(&[start, pos], 1., mix(bg, ink, 0.6));
                }
                last = Some(pos);
                p.circle(pos.0, pos.1, 2.8, ink);
            }
            let (x, y) = point(&self.stars[self.selected]);
            p.circle(x, y, 4. + self.zoom * 4., ink);
            p.circle(x, y, 2.6, 0xffffff);
            p.control(R::new(r.x + 12., r.y + 12., 138., 30.), 8., 0x111a28);
            p.text(
                R::new(r.x + 12., r.y + 12., 138., 30.),
                &format!(
                    "FIELD  {:04}    /   {:03}%",
                    field / 1000 + 1,
                    (self.zoom * 100.) as u32
                ),
                Text::new(13., 0xfaf9f5).bold().center(),
            );
        });
        if let Some(uv) = response
            .released
            .or(response.hover.filter(|_| response.pressed))
        {
            self.cursor = uv;
        }
        let x = r.x + self.cursor[0] * r.w;
        let y = r.y + self.cursor[1] * r.h;
        ui.paint.line(&[(x - 8., y), (x + 8., y)], 1.5, 0xffffff);
        ui.paint.line(&[(x, y - 8.), (x, y + 8.)], 1.5, 0xffffff);
    }

    fn browse(&mut self, ui: &mut Ui, r: R) {
        let t = ui.theme;
        let title = ui.style().heading(23., t.text);
        ui.paint
            .text(R::new(r.x, r.y, 152., 32.), "星图浏览", title);
        ui.paint.text(
            R::new(r.x + 152., r.y, r.w - 152., 32.),
            &format!(
                "RA  {:05.1}°     DEC  {:+05.1}°",
                self.cursor[0] * 360.,
                90. - self.cursor[1] * 180.
            ),
            Text::new(14., t.muted).right(),
        );
        let sky = R::new(r.x, r.y + 46., r.w, (r.h * 0.25).round());
        self.sky(ui, sky);
        let y = sky.bottom() + 16.;
        let area = R::new(r.x, y, r.w, r.bottom() - y);
        self.hits[Tab as usize] = R::new(area.x, area.y, self.tabs.max_width, self.tabs.bar_height);
        let (content, action) = ui.dock_tabs(area, &mut self.tabs);
        if action.is_some() {
            self.first = 0;
        }
        let data = R::new(content.x, content.y + 8., content.w, content.h - 8.);
        match self.tabs.active_index() {
            0 => self.table(ui, data),
            1 => self.tiles(ui, data),
            _ => {
                self.hits[Lens as usize] = data;
                let response = ui.cached_image_viewport(data, &mut self.spectrum, ScaleMode::Fit);
                if let Some(c) = ui.magnify_image(response, self.spectrum.pixels(), true) {
                    self.palette.set_color(c);
                    ui.request_redraw();
                }
            }
        }
    }

    fn table(&mut self, ui: &mut Ui, r: R) {
        let t = ui.theme;
        let body = R::new(r.x, r.y + 30., r.w, r.h - 30.);
        let cap = (body.h / 32.) as usize;
        ui.scroll_list(body, &mut self.first, COUNT, cap);
        self.hits[Wheel as usize] = body;
        self.hits[Thumb as usize] = R::new(body.right() - 6., body.y, 6., body.h);
        let width = body.w - 14.;
        let col = |i: usize, y| {
            let x = [0., 0.28, 0.42, 0.61, 0.81, 1.];
            R::new(
                body.x + 8. + x[i] * width,
                y + 5.,
                (x[i + 1] - x[i]) * width - 8.,
                22.,
            )
        };
        for (j, name) in ["天体编号", "光谱", "赤经", "赤纬", "星等"]
            .iter()
            .enumerate()
        {
            ui.paint.text(col(j, r.y), name, Text::new(13., t.muted));
        }
        for i in 0..cap {
            let id = self.first + i;
            let s = &self.stars[id];
            let row = R::new(body.x, body.y + 32. * i as f32, width, 32.);
            if i == 0 {
                self.hits[Row as usize] = row;
            }
            let (name, c) = CLASSES[s.class as usize];
            let selected = self.selected == id;
            if ui.clickable(row, |p, hot, down| {
                if selected || hot {
                    p.control(
                        row,
                        6.,
                        if selected || down {
                            mix(t.background, t.accent, 0.14)
                        } else {
                            t.soft
                        },
                    );
                }
                let text = Text::new(14., t.text);
                let cell = |j| col(j, row.y);
                p.text(cell(0), &format!("LX-{:07}", id + 1), text.bold());
                let tag = R::new(cell(1).x, row.y + 5., 38., 22.);
                p.control(tag, 5., mix(t.surface, c, 0.22));
                p.text(tag, name, Text::new(13., t.text).bold().center());
                p.text(
                    cell(2),
                    &format!("{:.2}°", s.x as f32 / 65535. * 360.),
                    text,
                );
                p.text(
                    cell(3),
                    &format!("{:+.2}°", s.y as f32 / 65535. * 180. - 90.),
                    text,
                );
                p.text(cell(4), &format!("{:.2}", s.magnitude()), text);
                if self.marked(id) {
                    p.circle(row.right() - 13., row.cy(), 3.5, t.accent);
                }
            }) {
                self.selected = id;
            }
        }
    }

    fn tiles(&mut self, ui: &mut Ui, r: R) {
        let t = ui.theme;
        let cols = ((r.w - 16.) / 128.).floor().max(1.) as usize;
        let rows = (r.h / 86.).floor().max(1.) as usize;
        let size = [((r.w - 16.) / cols as f32).floor() - 8., 78.];
        ui.scroll_list(r, &mut self.first, COUNT.div_ceil(cols), rows);
        let grid = Grid::new(R::new(r.x, r.y, r.w - 16., r.h), cols * rows, size, 8., 0.);
        for i in grid.visible() {
            let id = self.first * cols + i;
            if id >= COUNT {
                break;
            }
            let cell = grid.cell(i);
            if i == 0 {
                self.hits[Tile as usize] = cell;
            }
            let s = &self.stars[id];
            if ui.clickable(cell, |p, hot, _| {
                let tile = grid.paint_tile(p, i, t, hot, id == self.selected);
                p.circle(
                    cell.cx(),
                    cell.y + 28.,
                    15. - s.magnitude(),
                    CLASSES[s.class as usize].1,
                );
                p.text(
                    tile.label,
                    &format!("LX-{:07}", id + 1),
                    Text::new(13., t.text).center(),
                );
            }) {
                self.selected = id;
            }
        }
    }

    fn inspector(&mut self, ui: &mut Ui, r: R) {
        let t = ui.theme;
        ui.paint.panel(r, t);
        let r = r.inset(18.);
        let line = |y, h| R::new(r.x, r.y + y, r.w, h);
        ui.paint
            .text(line(0., 29.), "观测参数", ui.style().heading(19., t.text));
        ui.paint.text(
            line(0., 29.),
            &format!("LX-{:07}", self.selected + 1),
            Text::new(14., t.accent).bold().right(),
        );
        let mut marked = self.marked(self.selected);
        let mut at = |case: Case, y, h| {
            let rect = line(y, h);
            self.hits[case as usize] = rect;
            rect
        };
        ui.at(at(Line, 40., 38.), |ui| {
            ui.input(&mut self.observer, "观测员")
        });
        ui.at(at(Segment, 90., 42.), |ui| {
            ui.segmented(&["可见光", "红外", "紫外"], &mut self.channel)
        });
        ui.at(at(Toggle, 144., 28.), |ui| {
            ui.switch("显示坐标网格", &mut self.grid)
        });
        if ui.at(at(Check, 179., 28.), |ui| {
            ui.checkbox("标记当前天体", &mut marked)
        }) {
            self.marks[self.selected / 64] ^= 1 << (self.selected % 64);
        }
        ui.paint
            .text(line(216., 21.), "标记大小", Text::new(14., t.muted));
        ui.paint.text(
            line(216., 21.),
            &format!("{:.0} %", self.zoom * 100.),
            Text::new(14., t.text).right(),
        );
        ui.at(at(Slide, 239., 28.), |ui| {
            ui.slider(&mut self.zoom, 0.0..=1.0)
        });
        let row = line(275., 28.);
        let slider = self.exposure.field().layout(row.w).editors[0];
        ui.at(row, |ui| ui.property(&mut self.exposure));
        let next = at(Next, r.h - 44., 44.);
        let notes = at(Multi, 495., r.h - 552.);
        self.hits[Inspector as usize] =
            R::new(row.x + slider.x, row.y + slider.y, slider.w, slider.h);
        let picker = line(317., 162.);
        for (case, slider) in [Red, Green, Blue, Alpha]
            .into_iter()
            .zip(PickerLayout::new(picker).sliders)
        {
            self.hits[case as usize] = slider;
        }
        ui.at(picker, |ui| ui.rgba_picker(&mut self.palette));
        ui.paint.control(notes, 8., t.soft);
        self.hits[Multi as usize] = notes.inset(10.);
        let mut note = self.notes.remove(&self.selected).unwrap_or_default();
        ui.input_multiline(notes.inset(10.), &mut note, "记录观测笔记…");
        if !note.is_empty() {
            self.notes.insert(self.selected, note);
        }
        if ui.at(next, |ui| ui.button("下一个天体")) {
            self.navigate((self.selected + 1) % COUNT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_shares_the_catalog_but_not_user_edits() {
        let original = Catalog::new();
        let mut replay = original.fresh_view();
        assert!(Rc::ptr_eq(&original.stars, &replay.stars));
        assert_eq!(original.stars.len(), COUNT);
        assert!(std::mem::size_of::<Star>() <= 8);
        replay.marks[0] ^= 1;
        assert!(original.marked(0) && !replay.marked(0));
        assert_eq!(original.stars[0].magnitude(), replay.stars[0].magnitude());
    }
}

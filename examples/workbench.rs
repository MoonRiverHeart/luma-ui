//! cargo run --example workbench
//! cargo run --example workbench --features snapshot -- --snapshot workbench.png
#[path = "workbench/scene.rs"]
mod scene;

use luma_ui::{
    Pixmap, Rect, Text, Theme, Ui, Window,
    dock::{Axis, Split, Tabs},
    inspector::{Property, Value},
    tree::Tree,
};
use scene::{MATERIALS, Planet};

const SIZE: [u32; 2] = [1280, 800];
const THEME: Theme = Theme {
    background: scene::SKY,
    surface: 0x191c24,
    soft: 0x252b38,
    border: 0x343945,
    text: 0xf3f5fa,
    muted: 0xa1aabb,
    accent: 0x789fff,
    hover: 0x92b2ff,
    pressed: 0x5179dc,
};

struct Object {
    fields: [Property; 7],
    material: usize,
}

impl Object {
    fn new(name: &str, position: [f32; 3], radius: f32, material: usize, rings: bool) -> Self {
        Self {
            fields: [
                Property::new("Name", Value::Text(name.into())),
                Property::new("Visible", Value::Bool(true)),
                Property::new("Position", Value::Vector3(position)),
                Property::new("Radius", Value::Float(radius)).slider(5.0..=160.0),
                Property::new("Tilt", Value::Float(22.)).slider(-70.0..=70.0),
                Property::new("Rings", Value::Bool(rings)),
                Property::new("Bands", Value::Bool(radius >= 30.)),
            ],
            material,
        }
    }

    fn name(&self) -> &str {
        match self.fields[0].value() {
            Value::Text(name) => name,
            _ => unreachable!(),
        }
    }

    fn planet(&self) -> Option<Planet> {
        let [
            _,
            Value::Bool(true),
            Value::Vector3(position),
            Value::Float(radius),
            Value::Float(tilt),
            Value::Bool(rings),
            Value::Bool(bands),
        ] = self.fields.each_ref().map(Property::value)
        else {
            return None;
        };
        Some(Planet {
            position: *position,
            radius: *radius,
            tilt: *tilt,
            rings: *rings,
            bands: *bands,
            material: self.material,
        })
    }
}

struct Workbench {
    left: Split,
    right: Split,
    tabs: Tabs<bool>,
    tree: Tree<usize>,
    objects: Vec<Object>,
    swatches: Vec<Pixmap>,
    preview: Option<Pixmap>,
    guides: bool,
}

impl Default for Workbench {
    fn default() -> Self {
        let mut tree = Tree::default();
        let mut objects = Vec::new();
        for (name, parent, xyz, radius, material) in [
            ("Astra", None, [0., 0., 0.], 125., 0),
            ("Lyra", Some(0), [143., 196., 4.], 26., 3),
            ("Echo", Some(0), [238., -24., 9.], 13., 2),
            ("Solis", None, [-190., 161., -20.], 46., 1),
            ("Io", Some(3), [-106., 205., 12.], 10., 5),
            ("Nysa", None, [140., -179., -8.], 49., 2),
            ("Ember", Some(5), [220., -171., 24.], 9., 1),
            ("Koru", None, [-159., -201., 0.], 23., 4),
        ] {
            let id = objects.len();
            tree.insert(id, parent);
            tree.set_expanded(id, true);
            objects.push(Object::new(name, xyz, radius, material, id == 0));
        }
        tree.set_selected(Some(0));
        let mut tabs = Tabs::default();
        tabs.add(false, "Scene", false);
        tabs.add(true, "Wireframe", false);
        tabs.reorderable = true;
        tabs.bar_height = 42.;
        tabs.max_width = 116.;
        let mut left = Split::new(Axis::Horizontal, 0.19);
        let mut right = Split::new(Axis::Horizontal, 0.675);
        left.divider_thickness = 2.;
        right.divider_thickness = 2.;
        Self {
            left,
            right,
            tabs,
            tree,
            objects,
            swatches: (0..MATERIALS.len()).map(scene::swatch).collect(),
            preview: None,
            guides: true,
        }
    }
}

fn title(ui: &mut Ui, rect: Rect, text: &str) {
    ui.paint
        .text(rect.inset(4.), text, Text::new(13., THEME.muted).bold());
}

fn section(ui: &mut Ui, text: &str) {
    let row = ui.take(28.);
    ui.paint.text(row, text, Text::new(13., THEME.muted).bold());
}

impl Workbench {
    fn view(&mut self, ui: &mut Ui<'_>) {
        ui.theme = THEME;
        ui.clear(THEME.surface);
        let r = ui.content_bounds();
        let header = Rect::new(r.x, r.y, r.w, 60.);
        let main = Rect::new(r.x, header.bottom() + 1., r.w, r.h - 93.);
        let footer = Rect::new(r.x, main.bottom() + 1., r.w, 31.);
        self.header(ui, header);
        for y in [header.bottom(), main.bottom()] {
            ui.paint.line(&[(r.x, y), (r.right(), y)], 1., THEME.border);
        }
        self.left.set_limits(192. / r.w, 0.30);
        let sides = ui.dock_split(main, &mut self.left);
        self.right
            .set_limits(0.42, 1. - 252. / sides.second.w.max(1.));
        let body = ui.dock_split(sides.second, &mut self.right);
        self.outliner(ui, sides.first);
        self.inspector(ui, body.second);
        let (area, action) = ui.dock_tabs(body.first, &mut self.tabs);
        if action.is_some() {
            self.preview = None;
        }
        self.viewport(ui, area);
        let selected = self.tree.selected().unwrap();
        let status = format!(
            "{} objects    /    {}",
            self.objects.len(),
            self.objects[selected].name()
        );
        ui.paint.circle(20., footer.cy(), 3.5, 0x62caa5);
        ui.paint.text(
            Rect::new(33., footer.y, footer.w * 0.4, footer.h),
            &status,
            Text::new(13., THEME.muted),
        );
        ui.paint.text(
            footer.inset(7.),
            "Select a planet to edit   ·   Drag the dividers or tabs   ",
            Text::new(13., THEME.muted).right(),
        );
    }

    fn header(&mut self, ui: &mut Ui<'_>, r: Rect) {
        for (i, color) in [THEME.accent, 0x98c4ff, 0xc0e0ff].into_iter().enumerate() {
            let x = 21. + i as f32 * 8.;
            ui.paint
                .line(&[(x, r.cy() + 8.), (x + 8., r.cy() - 8.)], 5., color);
        }
        ui.paint.text(
            Rect::new(59., r.y, 79., r.h),
            "Luma",
            Text::new(21., THEME.text).bold(),
        );
        ui.paint.line(&[(137., 19.), (137., 41.)], 1., THEME.border);
        ui.paint.text(
            Rect::new(158., r.y, 300., r.h),
            "Orbit study",
            Text::new(16., THEME.text),
        );
        ui.at(Rect::new(r.right() - 260., r.y + 16., 108., 28.), |ui| {
            ui.switch("Guides", &mut self.guides);
        });
        let reset = Rect::new(r.right() - 133., r.y + 13., 113., 34.);
        if ui.clickable(reset, |p, hover, down| {
            p.rounded(
                reset,
                8.,
                if down {
                    THEME.pressed
                } else if hover {
                    THEME.border
                } else {
                    THEME.soft
                },
            );
            p.text(
                reset,
                "Reset scene",
                Text::new(14., THEME.text).bold().center(),
            );
        }) {
            *self = Self::default();
        }
    }

    fn outliner(&mut self, ui: &mut Ui<'_>, area: Rect) {
        let r = area.inset(14.);
        title(ui, Rect::new(r.x, r.y, r.w, 28.), "OUTLINER");
        let library_y = r.bottom() - 210.;
        let tree_area = Rect::new(r.x, r.y + 42., r.w, library_y - r.y - 54.);
        ui.tree(tree_area, &mut self.tree, |id| self.objects[id].name());
        let active = self.tree.selected().unwrap();
        ui.paint.line(
            &[(area.x, library_y), (area.right(), library_y)],
            1.,
            THEME.border,
        );
        title(ui, Rect::new(r.x, library_y + 11., r.w, 28.), "MATERIALS");
        let palette = luma_ui::grid::Grid::new(
            Rect::new(r.x, library_y + 46., r.w, 164.),
            MATERIALS.len(),
            [r.w / 3., 82.],
            0.,
            0.,
        );
        for i in palette.visible() {
            let (label, _) = &MATERIALS[i];
            let cell = palette.cell(i).inset(3.);
            let selected = self.objects[active].material == i;
            if ui.clickable(cell, |p, hover, down| {
                p.rounded(
                    cell,
                    8.,
                    if hover || down {
                        THEME.border
                    } else {
                        THEME.soft
                    },
                );
                if selected {
                    p.stroke(
                        &cell.inset(0.8).rounded_path(8.).unwrap(),
                        1.6,
                        THEME.accent,
                    );
                }
                p.image_fit(
                    Rect::new(cell.cx() - 19., cell.y + 8., 38., 38.),
                    &self.swatches[i],
                );
                p.text(
                    Rect::new(cell.x, cell.y + 48., cell.w, 22.),
                    label,
                    Text::new(12., THEME.text).center(),
                );
            }) {
                self.objects[active].material = i;
                self.preview = None;
            }
        }
    }

    fn inspector(&mut self, ui: &mut Ui<'_>, area: Rect) {
        let r = area.inset(20.);
        let id = self.tree.selected().unwrap();
        let object = &mut self.objects[id];
        ui.at(r, |ui| {
            ui.gap = if r.w < 280. && r.h < 680. { 3. } else { 10. };
            section(ui, "INSPECTOR");
            let head = ui.take(46.);
            ui.paint.image_fit(
                Rect::new(head.x, head.y + 2., 42., 42.),
                &self.swatches[object.material],
            );
            ui.paint.text(
                Rect::new(head.x + 54., head.y, head.w - 54., head.h),
                object.name(),
                Text::new(20., THEME.text).bold(),
            );
            ui.space(4.);
            let identity = ui.inspector(&mut object.fields[..2]);
            let mut changed = identity == Some(1);
            ui.separator();
            section(ui, "TRANSFORM");
            changed |= ui.inspector(&mut object.fields[2..5]).is_some();
            ui.separator();
            section(ui, "SURFACE");
            let material = MATERIALS[object.material].0;
            ui.property(&mut Property::new("Material", Value::Text(material.into())).read_only());
            changed |= ui.inspector(&mut object.fields[5..]).is_some();
            if changed {
                self.preview = None;
            }
            if changed || identity.is_some() {
                ui.request_redraw();
            }
        });
    }

    fn viewport(&mut self, ui: &mut Ui<'_>, area: Rect) {
        let mut planets: Vec<_> = self
            .objects
            .iter()
            .enumerate()
            .filter_map(|(id, o)| Some((id, o.planet()?)))
            .collect();
        planets.sort_by(|a, b| a.1.position[2].total_cmp(&b.1.position[2]));
        // Use four samples per pixel on a standard display. While resizing,
        // stretch the previous frame and recompute once the dividers settle.
        let scale = 2.0_f32.min(2048. / area.w.max(area.h));
        let resizing = ui.paint.is_resizing() || self.left.dragging() || self.right.dragging();
        let w = (area.w * scale).round().max(1.) as u32;
        let h = (area.h * scale).round().max(1.) as u32;
        if self
            .preview
            .as_ref()
            .is_none_or(|p| !resizing && (p.width() != w || p.height() != h))
        {
            let bodies: Vec<_> = planets.iter().map(|(_, p)| *p).collect();
            self.preview = Some(scene::render(w, h, &bodies, *self.tabs.active().unwrap()));
        }
        ui.paint.image_fit(area, self.preview.as_ref().unwrap());
        for (id, planet) in planets {
            let bounds = planet.bounds(area);
            if bounds.x < area.x
                || bounds.y < area.y
                || bounds.right() > area.right()
                || bounds.bottom() > area.bottom()
            {
                continue;
            }
            let selected = self.tree.selected() == Some(id);
            if ui.clickable(bounds, |p, hover, _| {
                if hover || (self.guides && selected) {
                    for dx in [-1., 1.] {
                        for dy in [-1., 1.] {
                            let d = (bounds.w / 2. + 8.).min(area.w / 2.);
                            let x = bounds.cx() + d * dx;
                            let y = bounds.cy() + d * dy;
                            p.line(
                                &[(x - dx * 12., y), (x, y), (x, y - dy * 12.)],
                                1.5,
                                THEME.accent,
                            );
                        }
                    }
                }
            }) {
                if let Some(parent) = self.tree.parent(id) {
                    self.tree.set_expanded(parent, true);
                }
                self.tree.set_selected(Some(id));
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = Workbench::default();
    #[cfg(feature = "snapshot")]
    if std::env::args().nth(1).as_deref() == Some("--snapshot") {
        let path = std::env::args_os()
            .nth(2)
            .ok_or("--snapshot needs a PNG path")?;
        let mut image = Pixmap::new(SIZE[0], SIZE[1]).unwrap();
        luma_ui::Context::default().render(&mut image, 1., |ui| app.view(ui));
        image.save_png(path)?;
        return Ok(());
    }
    Window::new("Luma · Orbit study", SIZE)
        .min_size([960, 750])
        .run(move |ui| app.view(ui))
}

#[cfg(test)]
mod tests {
    use super::*;
    use luma_ui::{Context, Event, Key};

    #[test]
    fn edit_the_selected_planet_and_switch_views() {
        let mut context = Context::default();
        let mut image = Pixmap::new(SIZE[0], SIZE[1]).unwrap();
        let mut app = Workbench::default();
        let mut render = |events: &[Event]| {
            for event in events {
                context.event(event.clone());
            }
            context.render(&mut image, 1., |ui| app.view(ui));
            let id = app.tree.selected().unwrap();
            (
                id,
                app.objects[id].name().to_owned(),
                *app.tabs.active().unwrap(),
            )
        };
        assert_eq!(render(&[]).0, 0);
        let click = |x, y| [Event::Move(x, y), Event::Down, Event::Up];
        assert_eq!(render(&click(95., 152.)).0, 1);
        render(&click(1180., 190.));
        let state = render(&[Event::Key(Key::SelectAll), Event::Text("Nova".into())]);
        assert_eq!(state.1, "Nova");
        assert!(render(&click(398., 81.)).2);
    }
}

//! A procedural illustration for the demo. No image assets or network access.
use luma_ui::Rect;
use tiny_skia::{
    BlendMode, Color, FillRule, GradientStop, LinearGradient, Mask, MaskType, Paint, Path,
    PathBuilder, Pixmap, PixmapPaint, Point, RadialGradient, Shader, SpreadMode, Transform,
};

#[derive(Clone, Copy, PartialEq)]
pub struct Scene {
    pub palette: usize,
    pub paper: bool,
    pub stars: bool,
    pub seed: u32,
    pub size: [u32; 2],
    pub radius: f32,
}

// Sky, horizon, sun, distant ridges, forest, foreground.
const COLORS: [[u32; 10]; 3] = [
    [
        0x4289b0, 0x81cbd0, 0xffdab1, 0xfff7d4, 0xa3b5bc, 0x6799a6, 0x467a86, 0x285560, 0x153844,
        0x0c242d,
    ],
    [
        0x493d98, 0x9e7ad8, 0xffab95, 0xffefc9, 0xe48aa4, 0xac6eac, 0x725596, 0x493d7e, 0x2d285b,
        0x171839,
    ],
    [
        0x0c164c, 0x314bae, 0x77bbed, 0xf0fcff, 0x5881cb, 0x3d64b0, 0x30498c, 0x213574, 0x162653,
        0x0c1535,
    ],
];

fn color(c: u32, a: u8) -> Color {
    Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, a)
}

fn paint(c: u32, a: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color(c, a));
    p
}

fn gradient(y1: f32, y2: f32, colors: &[(f32, u32)]) -> Paint<'static> {
    let stops = colors
        .iter()
        .map(|&(t, c)| GradientStop::new(t, color(c, 255)))
        .collect();
    let shader = LinearGradient::new(
        Point::from_xy(0., y1),
        Point::from_xy(0., y2),
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap();
    Paint {
        shader,
        ..Paint::default()
    }
}

fn glow(x: f32, y: f32, radius: f32, c: u32) -> Shader<'static> {
    let center = Point::from_xy(x, y);
    RadialGradient::new(
        center,
        center,
        radius,
        vec![
            GradientStop::new(0., color(c, 220)),
            GradientStop::new(0.46, color(c, 86)),
            GradientStop::new(1., color(c, 0)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap()
}

struct Random(u32);
impl Random {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16777216.
    }
}

fn fill(pic: &mut Pixmap, path: &Path, paint: &Paint) {
    pic.fill_path(path, paint, FillRule::Winding, Transform::identity(), None);
}

fn pine(p: &mut PathBuilder, x: f32, y: f32, h: f32, rng: &mut Random) {
    p.move_to(x, y - h);
    for side in [1., -1.] {
        for i in 0..14 {
            let t = if side > 0. { i } else { 13 - i } as f32 / 14.;
            let spread = (0.018 + t * 0.154) * h;
            let py = y - h + t * h;
            p.line_to(x + side * spread * (0.4 + rng.next() * 0.25), py);
            p.line_to(x + side * spread * (0.8 + rng.next() * 0.5), py + h * 0.088);
        }
        if side > 0. {
            p.line_to(x, y + h * 0.08);
        }
    }
    p.close();
}

/// Cache the landscape and expose only the sky to the moving light.
pub struct Landscape {
    pub scene: Scene,
    base: Pixmap,
    sky: Mask,
    sun: Pixmap,
    sun_x: i32,
    height: Option<u8>,
    frame: Pixmap,
}

impl Landscape {
    pub fn image(&mut self, height: u8) -> &Pixmap {
        if self.height != Some(height) {
            let y = (0.565 - height as f32 * 0.0042) * self.base.height() as f32;
            self.frame.data_mut().copy_from_slice(self.base.data());
            self.frame.draw_pixmap(
                self.sun_x,
                y.round() as i32 - self.sun.height() as i32 / 2,
                self.sun.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                Some(&self.sky),
            );
            self.height = Some(height);
        }
        &self.frame
    }
}

impl Scene {
    fn colors(self) -> [u32; 10] {
        const PAPER: [[u32; 10]; 3] = [
            [
                0x90b6ac, 0xdce6ce, 0xffdeb5, 0xfff7d4, 0xabae9c, 0x80a298, 0x66897d, 0x486960,
                0x294939, 0x17322c,
            ],
            [
                0xad6864, 0xe0a582, 0xffdab0, 0xfff3d1, 0xd49576, 0xb77761, 0x925849, 0x774b43,
                0x533e40, 0x38262c,
            ],
            [
                0x171e35, 0x435678, 0x98a4bb, 0xfff6de, 0x6b7691, 0x505d7c, 0x404e6c, 0x313f5d,
                0x192438, 0x101a29,
            ],
        ];
        if self.paper {
            PAPER[self.palette]
        } else {
            COLORS[self.palette]
        }
    }
    /// Re-rasterize only after resize settles or the illustration itself changes.
    pub fn draw(
        &self,
        painter: &mut luma_ui::Painter,
        cache: &mut Option<Landscape>,
        area: Rect,
        altitude: f32,
    ) {
        if cache.as_ref().is_none_or(|old| {
            let mut next = *self;
            if painter.is_resizing() {
                next.size = old.scene.size;
                next.radius = old.scene.radius;
            }
            next != old.scene
        }) {
            *cache = Some(self.render());
        }
        let image = cache.as_mut().unwrap().image(altitude.round() as u8);
        painter.image_fit(area, image);
    }

    pub fn swatches(&self) -> [u32; 6] {
        let c = self.colors();
        [c[9], c[7], c[1], c[4], c[2], c[3]]
    }

    pub fn render(&self) -> Landscape {
        let [width, height] = self.size;
        let (w, h) = (width as f32, height as f32);
        let mut pic = Pixmap::new(width, height).unwrap();
        let mut rng = Random(self.seed);
        let c = self.colors();
        let water = h * 0.652;
        let full = Rect::new(0., 0., w, h).rounded_path(0.).unwrap();
        fill(
            &mut pic,
            &full,
            &gradient(
                0.,
                water,
                &[(0., c[0]), (0.34, c[1]), (0.76, c[2]), (1., c[3])],
            ),
        );
        let sun_x = (0.54 + rng.next() * 0.16) * w;
        let radius = w.min(h) * 0.092;
        let light = if self.palette == 2 {
            0x9ccfff
        } else {
            0xffcf8e
        };
        let reach = (radius * 3.18).ceil();
        let size = reach as u32 * 2;
        let mut sun = Pixmap::new(size, size).unwrap();
        fill(
            &mut sun,
            &PathBuilder::from_circle(reach, reach, reach).unwrap(),
            &Paint {
                shader: glow(reach, reach, reach, light),
                ..Paint::default()
            },
        );
        fill(
            &mut sun,
            &PathBuilder::from_circle(reach, reach, radius).unwrap(),
            &paint(c[3], 255),
        );
        if self.stars {
            let mut stars = Random(73);
            for i in 0..105 {
                let (x, y) = (w * stars.next(), h * stars.next() * 0.4);
                let r = (0.00075 + stars.next() * 0.0019) * h;
                let a = (230. * (1. - y / h * 1.8)) as u8;
                if i % 14 == 3 {
                    let mut path = PathBuilder::new();
                    path.move_to(x, y - r * 5.);
                    path.quad_to(x + r * 0.3, y - r * 0.4, x + r * 3.7, y);
                    path.quad_to(x + r * 0.3, y + r * 0.4, x, y + r * 5.);
                    path.quad_to(x - r * 0.3, y + r * 0.4, x - r * 3.7, y);
                    path.quad_to(x - r * 0.3, y - r * 0.4, x, y - r * 5.);
                    fill(&mut pic, &path.finish().unwrap(), &paint(0xffffff, a));
                } else {
                    fill(
                        &mut pic,
                        &PathBuilder::from_circle(x, y, r).unwrap(),
                        &paint(0xffffff, a),
                    );
                }
            }
        }
        // Thin bands of sunlit cloud.
        for (x, y, len) in [
            (0.06, 0.326, 0.3),
            (0.22, 0.354, 0.19),
            (0.74, 0.29, 0.29),
            (0.71, 0.316, 0.17),
            (0.42, 0.41, 0.21),
        ] {
            let (x, y, l) = (x * w, y * h, len * w);
            let mut path = PathBuilder::new();
            path.move_to(x, y);
            path.cubic_to(
                x + l * 0.38,
                y - h * 0.008,
                x + l * 0.64,
                y + h * 0.002,
                x + l,
                y - h * 0.005,
            );
            path.quad_to(x + l * 0.56, y + h * 0.01, x, y);
            fill(&mut pic, &path.finish().unwrap(), &paint(c[3], 94));
        }

        // Layered ridges, with a valley around the light source.
        let background = pic;
        let mut pic = Pixmap::new(width, height).unwrap();
        let phase = rng.next() * 6.;
        for layer in 0..6 {
            if layer == 3 {
                let lake = Rect::new(0., water, w, h - water).rounded_path(0.).unwrap();
                fill(
                    &mut pic,
                    &lake,
                    &gradient(water, h, &[(0., c[2]), (0.42, c[5]), (1., c[7])]),
                );
                fill(
                    &mut pic,
                    &lake,
                    &Paint {
                        shader: glow(sun_x, water, h * 0.21, c[3]),
                        ..Paint::default()
                    },
                );
                for i in 0..125 {
                    let t = rng.next();
                    let x = if i < 60 {
                        sun_x + (rng.next() - 0.5) * (0.18 - t * 0.11) * w
                    } else {
                        rng.next() * w
                    };
                    let y = water + (h - water) * t * t;
                    let len = (0.01 + rng.next() * 0.06) * w;
                    let path = Rect::new(x - len / 2., y, len, h * (0.001 + t * 0.002))
                        .rounded_path(0.)
                        .unwrap();
                    fill(&mut pic, &path, &paint(c[3], if i < 60 { 175 } else { 54 }));
                }
            }
            let mut ridge = PathBuilder::new();
            let mut trees = PathBuilder::new();
            let l = layer as f32;
            ridge.move_to(-1., h + 1.);
            for i in 0..=420 {
                let x = i as f32 / 420.;
                let slope = (x - sun_x / w).abs() * 1.8;
                let a = phase + l * 4.;
                let peaks = (x * 13. + a).sin() * 0.062
                    + (x * 25. + a * 2.).sin() * 0.027
                    + (x * 56. + a).sin() * 0.01
                    + (x * 116. + a).sin() * 0.003;
                let base = [0.546, 0.615, 0.681, 0.85, 1.02, 1.285][layer];
                let y = base - slope * [0.145, 0.164, 0.166, 0.254, 0.34, 0.49][layer]
                    + peaks * (slope + 0.12).min(1.)
                    + rng.next() * 0.006;
                let (x, y) = (x * w, y * h);
                ridge.line_to(x, y);
                if layer >= 3 && i % (layer - 2) == 0 {
                    let size = [0., 0., 0., 0.032, 0.083, 0.246][layer];
                    let tree_h = h * size * (0.32 + rng.next() * 0.82);
                    pine(&mut trees, x, y + h * 0.01, tree_h, &mut rng);
                }
            }
            ridge.line_to(w + 1., h + 1.);
            ridge.close();
            let ink = paint(c[4 + layer], 255);
            fill(&mut pic, &ridge.finish().unwrap(), &ink);
            if let Some(path) = trees.finish() {
                fill(&mut pic, &path, &ink);
            }
        }
        let mut sky = Mask::from_pixmap(pic.as_ref(), MaskType::Alpha);
        sky.invert();
        pic.draw_pixmap(
            0,
            0,
            background.as_ref(),
            &PixmapPaint {
                blend_mode: BlendMode::DestinationOver,
                ..PixmapPaint::default()
            },
            Transform::identity(),
            None,
        );
        let mut mask = Mask::new(width, height).unwrap();
        mask.fill_path(
            &Rect::new(0., 0., w, h).rounded_path(self.radius).unwrap(),
            FillRule::Winding,
            true,
            Transform::identity(),
        );
        pic.apply_mask(&mask);
        Landscape {
            scene: *self,
            base: pic,
            sky,
            sun,
            sun_x: (sun_x - reach).round() as i32,
            height: None,
            frame: background,
        }
    }
}

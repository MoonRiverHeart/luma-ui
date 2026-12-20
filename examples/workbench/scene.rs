//! Standalone software preview. The scene owns its materials and coordinates.
//! All interaction and property input lives in the workbench.
use luma_ui::{Color, Pixmap, Rect, color_picker::Rgba, mix};

pub type ObjectSpec = (&'static str, Option<usize>, [f32; 3], f32, usize);
pub const OBJECTS: [ObjectSpec; 8] = [
    ("Astra", None, [0., 0., 0.], 125., 0),
    ("Lyra", Some(0), [143., 196., 4.], 26., 3),
    ("Echo", Some(0), [238., -24., 9.], 13., 2),
    ("Solis", None, [-190., 161., -20.], 46., 1),
    ("Io", Some(3), [-106., 205., 12.], 10., 5),
    ("Nysa", None, [140., -179., -8.], 49., 2),
    ("Ember", Some(5), [220., -171., 24.], 9., 1),
    ("Koru", None, [-159., -201., 0.], 23., 4),
];

pub const SKY: Color = 0x0b0f19;
pub const MATERIALS: [(&str, Color); 6] = [
    ("Glacier", 0x64bef5),
    ("Dawn", 0xff9165),
    ("Quartz", 0xc2adff),
    ("Pearl", 0xc8daee),
    ("Jade", 0x42cbb3),
    ("Ochre", 0xfbc56b),
];

#[derive(Clone, Copy)]
pub struct Planet {
    pub position: [f32; 3],
    pub radius: f32,
    pub tilt: f32,
    pub rings: bool,
    pub bands: bool,
    pub tint: Rgba,
}

pub fn tint(material: usize) -> Rgba {
    Rgba::from_packed(MATERIALS[material].1 << 8 | 255)
}

impl Planet {
    pub fn bounds(&self, area: Rect) -> Rect {
        let scale = area.w.min(area.h) / 640.;
        let [x, y, _] = self.position;
        let r = self.radius * scale;
        Rect::new(
            area.cx() + x * scale - r,
            area.cy() - y * scale - r,
            2. * r,
            2. * r,
        )
    }
}

fn rgba(color: Color) -> [u8; 4] {
    let [_, r, g, b] = color.to_be_bytes();
    [r, g, b, 255]
}

fn noise(x: u32, y: u32) -> u32 {
    let mut n = x.wrapping_mul(7919) ^ y.wrapping_mul(104729);
    n = (n ^ (n >> 16)).wrapping_mul(0x45d9f3b);
    (n ^ (n >> 16)).wrapping_mul(0x45d9f3b)
}

// Render each sphere in a local frame rotated around its viewing axis. A tilted
// ring crosses the near hemisphere only where its depth exceeds the surface.
fn paint_planet(image: &mut Pixmap, rect: Rect, planet: Planet, wire: bool) {
    let (w, h) = (image.width(), image.height());
    let radius = rect.w / 2.;
    let extent = radius * if planet.rings { 2.15 } else { 1. } + 1.;
    let (s, c) = planet.tilt.to_radians().sin_cos();
    let base = planet.tint.rgb();
    let alpha = planet.tint.channels()[3];
    if alpha == 0. {
        return;
    }
    let composite = |pixel: &mut [u8; 4], color: Color| {
        let dst = u32::from_be_bytes(*pixel) >> 8;
        *pixel = rgba(if alpha == 1. {
            color
        } else {
            mix(dst, color, alpha)
        });
    };
    let shadow = mix(0x090e25, base, 0.11);
    // Unit light vector, rotated into the plane of the ring.
    let (lx, ly, lz) = (-0.58 * c + 0.68 * s, -0.58 * s - 0.68 * c, 0.45);
    let slope = 3.4;
    let pixels = image.data_mut().as_chunks_mut::<4>().0;
    let x0 = (rect.cx() - extent) as u32;
    let x1 = ((rect.cx() + extent) as u32).min(w);
    for y in (rect.cy() - extent) as u32..((rect.cy() + extent) as u32).min(h) {
        for x in x0..x1 {
            let a = (x as f32 + 0.5 - rect.cx()) / radius;
            let b = (y as f32 + 0.5 - rect.cy()) / radius;
            let (u, v) = (a * c - b * s, a * s + b * c);
            let d2 = u * u + v * v;
            let z = (1. - d2).max(0.).sqrt();
            let pixel = &mut pixels[(y * w + x) as usize];
            let zr = v * slope;
            let ring = (d2 + zr * zr).sqrt();
            let band = match ring {
                1.27..1.34 => Some(0x71809c),
                1.36..1.65 => Some(0xb3c0d9),
                1.65..1.79 => Some(0xffe4bd),
                1.84..1.97 => Some(0xc2b7b7),
                2.02..2.04 => Some(0xf7dfbf),
                _ => None,
            };
            if planet.rings
                && (d2 > 1. || zr > z)
                && let Some(tint) = band
                && (!wire || (ring * 58.).cos() > 0.5)
            {
                // Closest approach of the ray to the sphere casts a soft shadow.
                let distance = -(u * lx + v * ly + zr * lz).min(0.);
                let shade = ((1.1 - ring * ring + distance * distance) * 4.).clamp(0., 0.75);
                let groove = (ring * 120.).sin() * 0.10 + (ring * 391.).cos() * 0.07;
                let light = (0.88 - a * 0.12 + groove) * (1. - shade);
                composite(pixel, mix(SKY, if wire { base } else { tint }, light));
            } else if d2 <= 1. {
                let lat = v * 0.96 + z * 0.28;
                if wire {
                    let longitude = u.atan2(z * 0.96 - v * 0.28);
                    let line = (lat * 18.).sin().abs().min((longitude * 12.).sin().abs());
                    let strength = (1. - line * radius / 16.).max(1. - z * 5.);
                    composite(pixel, mix(0x121a2a, base, strength.max(0.08)));
                    continue;
                }
                let bend =
                    lat + 0.014 * (u * 8. + lat * 14.).sin() + 0.008 * (u * 11. - z * 23.).cos();
                let stripes = if planet.bands {
                    0.12 * (bend * 22.).sin()
                        + 0.075 * (bend * 62.).cos()
                        + 0.035 * (bend * 280.).sin()
                } else {
                    0.
                };
                let grain = (noise(x, y) & 255) as f32 / 5500. - 0.024;
                let diffuse = -0.58 * a - 0.68 * b + 0.45 * z;
                let albedo = mix(base, 0xf7f4ff, (diffuse - 0.53) * 1.75 + stripes);
                // Intersect the ray towards the light with the plane z = slope * v.
                let distance = (zr - z) / (lz - slope * ly);
                let shade = if planet.rings && distance > 0. {
                    let hit = (1. + 2. * distance * diffuse + distance * distance).sqrt();
                    ((0.34 - (hit - 1.65).abs()) * 4.).clamp(0., 0.28)
                } else {
                    0.
                };
                let light = (diffuse + 0.25 + stripes) * (1. - shade);
                let shaded = mix(shadow, albedo, light + grain);
                let rim = (1. - z).powi(4) * (0.7 + 0.25 * diffuse);
                composite(pixel, mix(shaded, mix(base, 0xffffff, 0.48), rim));
            }
        }
    }
}

pub fn swatch(material: usize) -> Pixmap {
    let mut image = Pixmap::new(100, 100).unwrap();
    let planet = Planet {
        position: [0.; 3],
        radius: 1.,
        tilt: 22.,
        rings: false,
        bands: true,
        tint: tint(material),
    };
    paint_planet(&mut image, Rect::new(2., 2., 96., 96.), planet, false);
    image
}

pub fn render(w: u32, h: u32, planets: &[Planet], wire: bool) -> Pixmap {
    let mut image = Pixmap::new(w, h).unwrap();
    let area = Rect::new(0., 0., w as f32, h as f32);
    let scale = area.w.min(area.h) / 640.;
    for (i, pixel) in image
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let (x, y) = (i as u32 % w, i as u32 / w);
        let a = (x as f32 - area.cx()) / scale;
        let b = (y as f32 - area.cy()) / scale;
        let n = noise(x, y);
        let color = if wire {
            if a.abs() % 40. < 1. || b.abs() % 40. < 1. {
                0x202c41
            } else {
                SKY
            }
        } else if n & 1023 == 0 {
            mix(0x404e6b, 0xf5f4ff, (n >> 24) as f32 / 280.)
        } else {
            let haze = 1. / (1. + ((a - 35.) / 260.).powi(2) + ((b + a * 0.6) / 118.).powi(2));
            mix(SKY, 0x384674, haze + (n & 31) as f32 / 480.)
        };
        pixel.copy_from_slice(&rgba(color));
    }
    for &planet in planets {
        paint_planet(&mut image, planet.bounds(area), planet, wire);
    }
    image
}

use luma_ui::Color;
pub const COUNT: usize = 1_000_000;
pub const CLASSES: [(&str, Color); 6] = [
    ("A", 0x699ac2),
    ("B", 0x817fc4),
    ("F", 0x4b9996),
    ("G", 0xc79736),
    ("K", 0xda8352),
    ("M", 0xb65c72),
];

pub struct Star {
    pub x: u16,
    pub y: u16,
    pub class: u8,
    raw_magnitude: u16,
}

impl Star {
    pub fn magnitude(&self) -> f32 {
        self.raw_magnitude as f32 / 8192. + 1.
    }
}

pub fn generate() -> Vec<Star> {
    let mut seed = 314159u32;
    let mut random = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 16) as u16
    };
    (0..COUNT)
        .map(|_| Star {
            x: random(),
            y: random(),
            class: (random() as usize % CLASSES.len()) as u8,
            raw_magnitude: random(),
        })
        .collect()
}

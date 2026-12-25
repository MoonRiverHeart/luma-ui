//! Host-provided vector icons. Segment endpoints use normalized coordinates.
use std::sync::OnceLock;

pub struct IconDef {
    pub name: &'static str,
    pub segments: &'static [(f32, f32, f32, f32)],
}
static ICONS: OnceLock<&[IconDef]> = OnceLock::new();

pub fn set_icons(icons: &'static [IconDef]) {
    ICONS.get_or_init(|| icons);
}
pub fn icon(index: u32) -> Option<&'static IconDef> {
    ICONS.get()?.get(index as usize)
}

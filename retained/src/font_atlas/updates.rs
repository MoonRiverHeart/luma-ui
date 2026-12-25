//! 图集写入和上传的边界。字形与图标只在真正写入像素后标记更新。

use super::FontAtlas;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AtlasRegion {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl AtlasRegion {
    const INITIAL: Self = Self {
        x: 0,
        y: 0,
        width: 1,
        height: 1,
    };

    /// 双线性采样也会读取边缘外侧的像素。新图集未使用的区域没有上传。
    pub fn with_filter_border(self) -> Self {
        let x = self.x.saturating_sub(1);
        let y = self.y.saturating_sub(1);
        Self {
            x,
            y,
            width: (self.x + self.width + 1).min(FontAtlas::SIZE) - x,
            height: (self.y + self.height + 1).min(FontAtlas::SIZE) - y,
        }
    }

    fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Self {
            x,
            y,
            width: (self.x + self.width).max(other.x + other.width) - x,
            height: (self.y + self.height).max(other.y + other.height) - y,
        }
    }
}

pub(super) struct Updates {
    revision: u64,
    uploaded: u64,
    region: Option<AtlasRegion>,
    // 图集只追加。首次上传及跨窗口追帧只需覆盖曾写入的矩形。
    occupied: AtlasRegion,
}

impl Updates {
    pub(super) fn new() -> Self {
        Self {
            revision: 1,
            uploaded: 0,
            region: Some(AtlasRegion::INITIAL),
            occupied: AtlasRegion::INITIAL,
        }
    }

    fn write(&mut self, region: AtlasRegion) {
        if region.width != 0 && region.height != 0 {
            self.revision += 1;
            self.occupied = self.occupied.union(region);
            self.region = Some(self.region.map_or(region, |old| old.union(region)));
        }
    }

    fn since(&self, previous: Option<u64>) -> Option<AtlasRegion> {
        match previous {
            Some(v) if v == self.revision => None,
            Some(v) if v == self.uploaded => self.region,
            // 新设备或其他窗口已提交过中间版本，不能遗漏上次增量。
            _ => Some(self.occupied),
        }
    }

    fn clear(&mut self) {
        self.uploaded = self.revision;
        self.region = None;
    }
}

impl FontAtlas {
    pub const SIZE: u32 = 8192;

    pub fn revision(&self) -> u64 {
        self.updates.revision
    }

    pub fn changes_since(&self, revision: Option<u64>) -> Option<AtlasRegion> {
        self.updates.since(revision)
    }

    pub fn is_atlas_dirty(&self) -> bool {
        self.updates.region.is_some()
    }

    pub fn clear_atlas_dirty(&mut self) {
        self.updates.clear();
    }

    pub(super) fn mark_written(&mut self, width: u32, height: u32) {
        self.updates.write(AtlasRegion {
            x: self.current_x,
            y: self.current_y,
            width,
            height,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_devices_get_occupied_pixels_and_existing_ones_get_changes() {
        let mut changes = Updates::new();
        assert_eq!(changes.since(None), Some(AtlasRegion::INITIAL));
        changes.clear();
        let previous = Some(changes.revision);
        changes.write(AtlasRegion {
            x: 4,
            y: 3,
            width: 0,
            height: 8,
        });
        assert_eq!(changes.since(previous), None);
        changes.write(AtlasRegion {
            x: 16,
            y: 2,
            width: 7,
            height: 5,
        });
        changes.write(AtlasRegion {
            x: 5,
            y: 11,
            width: 4,
            height: 10,
        });
        assert_eq!(
            changes.since(previous),
            Some(AtlasRegion {
                x: 5,
                y: 2,
                width: 18,
                height: 19
            })
        );
        changes.clear();
        assert_eq!(changes.since(Some(changes.revision)), None);
        let occupied = AtlasRegion {
            x: 0,
            y: 0,
            width: 23,
            height: 21,
        };
        assert_eq!(changes.since(previous), Some(occupied));
        assert_eq!(changes.since(None), Some(occupied));
        assert_eq!(
            occupied.with_filter_border(),
            AtlasRegion {
                x: 0,
                y: 0,
                width: 24,
                height: 22
            }
        );
    }

    #[test]
    fn upload_filter_border_is_clamped_at_texture_edges() {
        let end = FontAtlas::SIZE;
        let last = AtlasRegion {
            x: end - 1,
            y: end - 1,
            width: 1,
            height: 1,
        };
        assert_eq!(
            last.with_filter_border(),
            AtlasRegion {
                x: end - 2,
                y: end - 2,
                width: 2,
                height: 2
            }
        );
    }
}

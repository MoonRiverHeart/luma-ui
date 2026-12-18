//! Bounded layout cache for stable labels, toolbars and other repeated text.
//! Retained backends clear the cache when glyph locations or font metrics change.
use crate::typography::{FontMetrics, LayoutOptions, TextLayout};
use std::collections::{HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

struct Entry {
    face: usize,
    size: f32,
    options: LayoutOptions,
    text: Box<str>,
    layout: Arc<TextLayout>,
}

/// A FIFO cache. Hits do not allocate or re-run grapheme segmentation.
/// Long strings bypass the cache to bound storage during document editing.
pub struct TextCache {
    slots: HashMap<u64, Entry>,
    order: VecDeque<u64>,
    capacity: usize,
}

impl TextCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            slots: HashMap::new(),
            order: VecDeque::new(),
            capacity,
        }
    }

    pub fn clear(&mut self) {
        self.slots.clear();
        self.order.clear();
    }

    /// Use a separate face key for each distinct font and style.
    pub fn layout(
        &mut self,
        face: usize,
        size: f32,
        text: &str,
        options: LayoutOptions,
        font: &mut impl FontMetrics,
    ) -> Arc<TextLayout> {
        if self.capacity == 0 || text.len() > 256 {
            return Arc::new(TextLayout::new(text, font, options));
        }
        let mut h = DefaultHasher::new();
        let r = options.bounds;
        (
            text,
            face,
            size.to_bits(),
            options.horizontal as u8,
            options.vertical as u8,
            [r.x, r.y, r.w, r.h].map(f32::to_bits),
            options.wrap_width.map(f32::to_bits),
        )
            .hash(&mut h);
        let key = h.finish();
        if let Some(entry) = self.slots.get(&key) {
            if entry.face == face
                && entry.size == size
                && entry.options == options
                && &*entry.text == text
            {
                return Arc::clone(&entry.layout);
            }
            // A hash collision must never display another label.
            return Arc::new(TextLayout::new(text, font, options));
        }
        if self.slots.len() == self.capacity
            && let Some(old) = self.order.pop_front()
        {
            self.slots.remove(&old);
        }
        let layout = Arc::new(TextLayout::new(text, font, options));
        self.slots.insert(
            key,
            Entry {
                face,
                size,
                options,
                text: text.into(),
                layout: layout.clone(),
            },
        );
        self.order.push_back(key);
        layout
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typography::{GlyphMetrics, LineMetrics};
    #[derive(Default)]
    struct Count(usize);
    impl FontMetrics for Count {
        fn line_metrics(&self) -> LineMetrics {
            LineMetrics {
                ascent: 10.,
                line_height: 16.,
            }
        }
        fn glyph(&mut self, _: char) -> GlyphMetrics {
            self.0 += 1;
            GlyphMetrics {
                advance_x: 6.,
                ..Default::default()
            }
        }
    }

    #[test]
    fn reuses_only_identical_layouts_and_evicts_old_items() {
        let mut cache = TextCache::new(2);
        let mut font = Count::default();
        let mut opts = LayoutOptions::default();
        let a = cache.layout(0, 12., "场景", opts, &mut font);
        let hits = font.0;
        assert!(Arc::ptr_eq(
            &a,
            &cache.layout(0, 12., "场景", opts, &mut font)
        ));
        assert_eq!(font.0, hits);
        assert!(!Arc::ptr_eq(
            &a,
            &cache.layout(1, 12., "场景", opts, &mut font)
        ));
        opts.bounds.x = 42.;
        let b = cache.layout(0, 12., "场景", opts, &mut font);
        assert_eq!(b.lines[0].x_start, 42.);
        assert_eq!(cache.slots.len(), 2);
        assert!(!Arc::ptr_eq(
            &a,
            &cache.layout(0, 12., "场景", Default::default(), &mut font)
        ));
        cache.clear();
        assert!(cache.slots.is_empty());
    }
}

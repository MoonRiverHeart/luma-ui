pub use crate::navigation::{Page, launcher};
use Page::*;
use luma_ui::Rect as R;
pub const TABS: [Page; 6] = [Gallery, Rgba, Video, Music, Atlas, All];
pub fn layout(b: R) -> (R, R) {
    if b.w >= 530. && b.w > b.h {
        let h = (b.h - 16.).min(410.);
        (
            R::new(b.x + 78., b.y, b.w - 78., b.h),
            R::new(b.x + 8., b.cy() - h / 2., 68., h),
        )
    } else {
        let gap = 10.;
        let h = if b.h < 460. { 50. } else { 62. };
        let w = (b.w - 24.).min(472.);
        (
            R::new(b.x, b.y, b.w, b.h - h - gap - 12.),
            R::new(b.cx() - w / 2., b.bottom() - gap - h, w, h),
        )
    }
}

/// The page fills the space between the fixed header and the tab bar.
/// The video controls still respect the system's safe area.
pub fn video_bounds(window: R, bar: R, top: f32) -> R {
    if bar.h > bar.w {
        R::new(
            bar.right(),
            top,
            window.right() - bar.right(),
            window.bottom() - top,
        )
    } else {
        R::new(window.x, top, window.w, bar.y - top)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn video_reaches_the_header_tabs_and_display_edges() {
        for (w, h) in [(390., 844.), (844., 390.)] {
            let window = R::new(0., 0., w, h);
            let safe = R::new(16., 26., w - 32., h - 46.);
            let (_, bar) = layout(safe);
            let video = video_bounds(window, bar, 66.);
            assert_eq!(video.y, 66.);
            assert_eq!(video.right(), w);
            if w > h {
                assert_eq!((video.x, video.bottom()), (bar.right(), h));
            } else {
                assert_eq!((video.x, video.bottom()), (0., bar.y));
            }
        }
    }
}

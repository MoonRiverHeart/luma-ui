pub use crate::navigation::{Page, launcher};
use Page::*;
use luma_ui::Rect as R;
pub const TABS: [Page; 5] = [Gallery, Rgba, Music, Atlas, All];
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

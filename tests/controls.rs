//! 验证自绘宿主无需窗口、事件循环或像素缓冲就能复用标准控件。
use luma_ui::{
    Rect, Scrollbars, Theme,
    controls::{self, ControlPainter, SliderTrack},
};

#[derive(Default)]
struct Recording {
    fills: Vec<(Rect, u32)>,
    lines: usize,
}

impl ControlPainter for Recording {
    fn rounded(&mut self, rect: Rect, _: f32, color: u32) {
        self.fills.push((rect, color));
    }
    fn line(&mut self, points: &[(f32, f32)], _: f32, _: u32) {
        self.lines += points.len() - 1;
    }
}

#[test]
fn painted_slider_inverts_hit_testing_even_in_narrow_panels() {
    for width in [16., 80., 201.5] {
        let area = Rect::new(35., 20., width, 28.);
        let track = SliderTrack::new(area);
        for fraction in [0., 0.25, 0.5, 1.] {
            let mut p = Recording::default();
            track.paint(&mut p, Theme::DARK, fraction, false);
            let (thumb, _) = p.fills[2];
            assert!((track.fraction_at(thumb.cx()) - fraction).abs() < 0.0001);
            assert_eq!(thumb.cy(), area.cy());
            assert!(thumb.x >= area.x && thumb.right() <= area.right());
        }
    }
}

#[test]
fn custom_host_respects_theme_and_scroll_geometry() {
    let area = Rect::new(10., 20., 300., 200.);
    for t in [Theme::LIGHT, Theme::DARK] {
        let mut p = Recording::default();
        assert_eq!(controls::button_color(t, false, true), t.accent);
        assert_eq!(controls::button_color(t, true, true), t.pressed);
        let text = controls::checkbox(&mut p, area, t, true, false, 1.);
        assert_eq!(p.lines, 2);
        assert_eq!(p.fills[0].1, t.accent);
        assert_eq!(text.right(), area.right());
        controls::input_frame(&mut p, area, t, false, true);
        assert_eq!(p.fills[1], (area, t.accent));
        assert_eq!(p.fills[2].1, t.surface);
        let mut bars = Scrollbars::default();
        bars.position(area, 10, 40, 20);
        let track = bars.tracks()[0];
        track.paint(&mut p, t, 1., 1.);
        let (thumb, color) = *p.fills.last().unwrap();
        assert_eq!(color, t.accent);
        assert_eq!((thumb.y, thumb.h), (track.top, track.height));
        assert!(track.hit.contains([thumb.cx(), thumb.cy()]));
    }
}

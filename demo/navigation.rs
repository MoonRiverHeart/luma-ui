use luma_ui::{Color, Painter, Rect as R, Text, Ui, mix};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Gallery,
    Rgba,
    Video,
    Music,
    Atlas,
    All,
    Workbench,
    Activity,
    Counter,
    Agent,
    Motion,
}
use Page::*;
pub const DEMOS: [Page; 10] = [
    Gallery, Rgba, Music, Atlas, Workbench, Activity, Counter, Agent, Motion, Video,
];
impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Gallery => "风景",
            Rgba => "RGBA",
            Video => "视频",
            Music => "音乐",
            Atlas => "星表",
            All => "全部",
            Workbench => "工作台",
            Activity => "时间线",
            Counter => "计数器",
            Agent => "Agent",
            Motion => "动效检测",
        }
    }
    pub fn icon(self, p: &mut Painter, x: f32, y: f32, c: Color) {
        let line = |p: &mut Painter, pts: &[(f32, f32)]| p.line(pts, 1.9, c);
        match self {
            Gallery => {
                line(p, &[(x - 9., y + 6.), (x - 2., y - 6.), (x + 5., y + 6.)]);
                line(p, &[(x + 2., y + 1.), (x + 5., y - 3.), (x + 10., y + 6.)]);
                p.circle(x + 5., y - 7., 1.8, c);
            }
            Rgba => {
                for (dx, dy) in [(0., -4.5), (-5., 4.), (5., 4.)] {
                    p.circle(x + dx, y + dy, 4., c);
                }
            }
            Video => {
                if let Some(path) = R::new(x - 10., y - 10., 20., 20.).rounded_path(10.) {
                    p.stroke(&path, 1.6, c);
                }
                line(
                    p,
                    &[
                        (x - 2.5, y - 4.),
                        (x + 4., y),
                        (x - 2.5, y + 4.),
                        (x - 2.5, y - 4.),
                    ],
                );
            }
            Music => {
                line(
                    p,
                    &[
                        (x - 4., y + 5.),
                        (x - 4., y - 6.),
                        (x + 7., y - 8.),
                        (x + 7., y + 3.),
                    ],
                );
                p.circle(x - 6., y + 5., 3.3, c);
                p.circle(x + 5., y + 3., 3.3, c);
            }
            Atlas => {
                line(p, &[(x - 9., y + 4.), (x - 1., y - 5.), (x + 8., y + 2.)]);
                for (dx, dy) in [(-9., 4.), (-1., -5.), (8., 2.)] {
                    p.circle(x + dx, y + dy, 2.4, c);
                }
                p.circle(x, y + 7., 1.6, c);
            }
            All => {
                for dx in [-5., 5.] {
                    for dy in [-5., 5.] {
                        p.circle(x + dx, y + dy, 3.5, c);
                    }
                }
            }
            Workbench => {
                p.circle(x, y, 6., c);
                line(p, &[(x - 11., y + 5.), (x + 11., y - 5.)]);
            }
            Activity => {
                line(p, &[(x - 6., y - 7.), (x - 6., y + 7.)]);
                for dy in [-6., 0., 6.] {
                    line(p, &[(x - 1., y + dy), (x + 7., y + dy)]);
                }
            }
            Counter => {
                line(p, &[(x - 8., y), (x + 8., y)]);
                line(p, &[(x, y - 8.), (x, y + 8.)]);
            }
            Agent => {
                line(p, &[(x - 8., y - 6.), (x - 2., y), (x - 8., y + 6.)]);
                line(p, &[(x + 1., y + 6.), (x + 8., y + 6.)]);
            }
            Motion => line(
                p,
                &[
                    (x - 10., y + 1.),
                    (x - 5., y + 1.),
                    (x - 2., y - 7.),
                    (x + 2., y + 7.),
                    (x + 5., y - 1.),
                    (x + 10., y - 1.),
                ],
            ),
        }
    }
}
pub fn launcher(ui: &mut Ui, r: R) -> Option<Page> {
    let t = ui.theme;
    let gap = if r.h < 310. { 6. } else { 12. };
    let w = (r.w - 2. * gap) / 3.;
    let extra = (r.h * 0.125).clamp(28., 54.);
    let last = R::new(r.x, r.bottom() - extra, r.w, extra);
    let r = R {
        h: r.h - extra - gap,
        ..r
    };
    let h = ((r.h - 2. * gap) / 3.).min(156.);
    let top = r.y + (r.h - 3. * h - 2. * gap) * 0.35;
    let mut picked = None;
    for (i, page) in DEMOS.into_iter().enumerate() {
        let cell = if page == Video {
            last
        } else {
            R::new(
                r.x + (i % 3) as f32 * (w + gap),
                top + (i / 3) as f32 * (h + gap),
                w,
                h,
            )
        };
        let h = cell.h;
        let w = cell.w;
        let colors = [
            t.accent, 0xb3714e, 0x8968aa, 0x477a9b, 0x58817e, 0x9a7f38, 0x4d7e59, 0x6174a4,
            0xab5368, 0x397a73,
        ];
        let ink = mix(colors[i], t.text, 0.17);
        if ui.clickable(cell, |p, _, down| {
            p.panel(cell, t);
            let cx = cell.cx();
            let cy = cell.cy();
            let compact = h < 74. && w > 125.;
            let ix = if compact { cx - 38. } else { cx };
            let iy = if compact {
                cy
            } else {
                cy - (h * 0.14).min(16.)
            };
            if h > 72. || compact {
                p.circle(
                    ix,
                    iy,
                    if compact { 17. } else { 22. },
                    mix(t.surface, ink, if down { 0.32 } else { 0.12 }),
                );
            }
            page.icon(p, ix, iy, ink);
            let text = if compact {
                R::new(cx - 15., cy - 11., 74., 22.)
            } else {
                R::new(cell.x, iy + if h > 72. { 24. } else { 9. }, cell.w, 21.)
            };
            p.text(text, page.title(), Text::new(14., t.text).bold().center());
        }) {
            picked = Some(page);
        }
    }
    picked
}

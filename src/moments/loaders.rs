use super::*;

macro_rules! loaders {
    ($($kind:ident => $label:literal),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Loader { $($kind),+ }
        impl Loader {
            pub const ALL:[Self;18]=[$(Self::$kind),+];
            pub const fn title(self)->&'static str {
                match self { $(Self::$kind => $label),+ }
            }
        }
    };
}
loaders! {
    PaperFold=>"纸张折叠", SignalReturn=>"信号回转", TideRing=>"潮环",
    StackBlocks=>"叠块", MetronomeDot=>"节拍弹跳", RisingWords=>"浮字",
    DotField=>"点阵波", SandTurn=>"翻转沙漏", DraftCard=>"文稿骨架",
    ClockHands=>"时针", OrbitPair=>"双星绕行", LevelBars=>"电平",
    SquareLap=>"绕方", Pendulum=>"摆锤", NestedSquares=>"回字",
    GapRing=>"缺环", PixelSnake=>"方阵蛇", FlipTile=>"翻块",
}

/// A shared clock for any number of loaders. Call once per visible frame.
#[derive(Default)]
pub struct LoaderClock {
    last: Option<Instant>,
    phase: f32,
}
impl LoaderClock {
    /// Zero period pauses. Use the returned fraction with `Loader::draw`.
    pub fn phase(&mut self, ui: &mut Ui, period: Duration) -> f32 {
        let now = ui.frame_time();
        if period.is_zero() || reduced(ui) {
            self.last = None;
        } else {
            if let Some(last) = self.last.replace(now) {
                self.phase = (self.phase
                    + now.duration_since(last).as_secs_f32() / period.as_secs_f32())
                .fract();
            }
            ui.request_animation_frame();
        }
        self.phase
    }
}
impl Loader {
    /// Render one cycle at an explicit normalized time, useful for synchronized
    /// loaders, custom animation clocks, static posters or reduced motion.
    pub fn draw(self, ui: &mut Ui, r: Rect, phase: f32, ink: Color) {
        let t = ui.theme;
        let size = r.w.min(r.h);
        let s = Stage::new(Rect::new(
            r.cx() - size,
            r.cy() - size / 2.,
            2. * size,
            size,
        ));
        let mut a = s.draw(ui);
        let p = phase.rem_euclid(1.).min(1. - f32::EPSILON);
        let angle = TAU * p;
        let faint = mix(t.surface, ink, 0.17);
        let center = [120., 62.];
        let pt = |r, a| polar(120., 62., r, a);
        let wave = |v: f32| 0.5 - 0.5 * (v * TAU).cos();
        let rotate = |x: f32, y: f32, u: f32| {
            let (v, w) = u.sin_cos();
            [120. + x * w - y * v, 62. + x * v + y * w]
        };
        let square = |x: f32, y: f32, d: f32| {
            [
                [x - d, y - d],
                [x + d, y - d],
                [x + d, y + d],
                [x - d, y + d],
                [x - d, y - d],
            ]
        };
        match self {
            Self::PaperFold => {
                for i in 0..4 {
                    let (x, y) = (
                        pt(48., i as f32 * FRAC_PI_2),
                        pt(48., (i + 1) as f32 * FRAC_PI_2),
                    );
                    let f = wave((p - i as f32 * 0.12).rem_euclid(1.));
                    let fold = rotate(26. * (1. - f), 26. * (1. - f), i as f32 * FRAC_PI_2);
                    let c = mix(ink, t.surface, 0.14 * i as f32);
                    a.poly(&[center, x, fold], c);
                    a.poly(&[center, fold, y], mix(c, t.surface, 0.5 * f));
                }
            }
            Self::SignalReturn => {
                let points = [
                    [66., 62.],
                    [85., 62.],
                    [98., 40.],
                    [114., 84.],
                    [132., 43.],
                    [144., 62.],
                    [174., 62.],
                    [174., 97.],
                    [66., 97.],
                    [66., 62.],
                ];
                a.line(&points, 4., faint);
                let i = (p * 9.) as usize;
                let q = (p * 9.).fract();
                let [x, y] = points[i];
                let [u, v] = points[i + 1];
                let dot = [x + (u - x) * q, y + (v - y) * q];
                a.line(&[points[(i + 8) % 9], points[i], dot], 4., ink);
                a.disc(dot[0], dot[1], 6.5, ink);
            }
            Self::TideRing => {
                a.ring(120., 62., 44., 6., faint);
                a.arc(center, 41., angle * 2., 0.7 + 4.65 * wave(p), 7., ink);
            }
            Self::StackBlocks => {
                let p = (p + 0.58).fract();
                for i in 0..3 {
                    let k = unit((p - i as f32 * 0.14) * 3.6);
                    let gone = ease((p - 0.73) * 3.7);
                    let y = 86. - i as f32 * 17. - (1. - k).powi(2) * 46.;
                    let x = 120. + gone * 17.;
                    let c = mix(t.surface, ink, (1. - 0.21 * i as f32) * k * (1. - gone));
                    a.poly(&[[x - 41., y], [x, y - 19.], [x + 41., y], [x, y + 19.]], c);
                    a.line(&[[x - 41., y], [x, y + 19.], [x + 41., y]], 2., t.surface);
                }
            }
            Self::MetronomeDot => {
                let hit = angle.cos().abs().powi(12);
                for x in [69., 171.] {
                    a.rect([x - 3., 36., 6., 52.], 3., ink);
                }
                a.oval(
                    120. - angle.cos() * 37.,
                    62. - 23. * angle.sin().abs(),
                    12. - 4. * hit,
                    12. + 5. * hit,
                    0.,
                    ink,
                );
            }
            Self::RisingWords => {
                for (i, ch) in ["L", "o", "a", "d", "i", "n", "g"].iter().enumerate() {
                    let k = wave(p - i as f32 * 0.08).powi(4);
                    a.text(
                        75. + i as f32 * 15.,
                        69. - k * 20.,
                        ch,
                        22.,
                        mix(ink, t.surface, 0.38 * (1. - k)),
                    );
                }
            }
            Self::DotField => {
                for i in 0..9 {
                    let (x, y) = ((i % 3) as f32, (i / 3) as f32);
                    let k = wave(p - (x + y) * 0.105);
                    a.disc(
                        90. + x * 30.,
                        32. + y * 30.,
                        6. + 7. * k,
                        mix(faint, ink, 0.28 + 0.72 * k),
                    );
                }
            }
            Self::SandTurn => {
                let q = ease(p / 0.75);
                let rot = PI * ease((p - 0.75) * 4.);
                let pt = |x, y| rotate(x, y, rot);
                for v in [-1., 1.] {
                    a.line(
                        &[
                            pt(-30., v * 38.),
                            pt(30., v * 38.),
                            pt(0., 0.),
                            pt(-30., v * 38.),
                        ],
                        4.,
                        ink,
                    );
                }
                let h = (1. - q).sqrt() * 29.;
                a.poly(&[pt(-h * 0.72, -h), pt(h * 0.72, -h), pt(0., 0.)], ink);
                a.poly(&[pt(-23., 32.), pt(23., 32.), pt(0., 32. - q * 30.)], ink);
                if q < 1. {
                    a.line(&[center, pt(0., 31. - q * 27.)], 2., ink);
                }
            }
            Self::DraftCard => {
                let c = |delay| mix(faint, ink, 0.6 * wave(p - delay).powi(3));
                a.disc(82., 61., 17., c(0.));
                for (i, w) in [57., 66., 40.].into_iter().enumerate() {
                    a.rect(
                        [107., 39. + i as f32 * 19., w, 8.],
                        4.,
                        c(0.09 + i as f32 * 0.1),
                    );
                }
            }
            Self::ClockHands => {
                for i in 0..12 {
                    let [x, y] = pt(44., TAU * i as f32 / 12. - FRAC_PI_2);
                    a.disc(x, y, 3., if i as f32 <= 12. * p { ink } else { faint });
                }
                a.line(
                    &[
                        pt(34., angle - FRAC_PI_2),
                        center,
                        pt(21., angle / 12. + 1.),
                    ],
                    4.2,
                    ink,
                );
                a.disc(120., 62., 4.8, ink);
            }
            Self::OrbitPair => {
                a.ring(120., 62., 40., 2., faint);
                for i in [1., -1.] {
                    let [x, y] = pt(39., angle * i);
                    a.disc(
                        x,
                        y,
                        6. + 8. * angle.sin().abs(),
                        if i > 0. {
                            ink
                        } else {
                            mix(ink, t.surface, 0.33)
                        },
                    );
                }
            }
            Self::LevelBars => {
                for i in 0..5 {
                    let h = 17. + 63. * wave(p - i as f32 * 0.16);
                    a.rect([74. + i as f32 * 20., 62. - h / 2., 12., h], 6., ink);
                }
            }
            Self::SquareLap => {
                let q = (p * 4.).fract();
                let corners = square(120., 62., 36.);
                a.line(&corners, 3., faint);
                let i = (4. * p) as usize;
                let [x, y] = corners[i];
                let [u, v] = corners[i + 1];
                let q = ease((q - 0.15) / 0.8);
                a.rect(
                    [x + (u - x) * q - 10., y + (v - y) * q - 10., 20., 20.],
                    5.,
                    ink,
                );
            }
            Self::Pendulum => {
                let end = polar(120., 22., 74., FRAC_PI_2 + angle.cos() * 0.63);
                a.line(&[[99., 20.], [141., 20.]], 5., ink);
                a.line(&[[120., 22.], end], 3., ink);
                a.disc(end[0], end[1], 12., ink);
            }
            Self::NestedSquares => {
                for i in 0..3 {
                    let k = (p + i as f32) / 3.;
                    a.line(
                        &square(120., 62., 4. + 46. * k),
                        4.,
                        mix(ink, t.surface, k.powi(2)),
                    );
                }
            }
            Self::GapRing => {
                for i in 0..16 {
                    let u = i as f32 / 16.;
                    let k = unit(5. * (u - 0.3 * wave(p)));
                    a.line(
                        &[pt(33., angle + TAU * u), pt(44., angle + TAU * u)],
                        5.,
                        mix(faint, ink, k),
                    );
                }
            }
            Self::PixelSnake => {
                for i in 0..16 {
                    let y = i / 4;
                    let x = if y % 2 == 0 { i % 4 } else { 3 - i % 4 };
                    let q = (16. * p - i as f32).rem_euclid(16.);
                    a.rect(
                        [77. + x as f32 * 23., 19. + y as f32 * 23., 17., 17.],
                        4.,
                        mix(ink, faint, q / 7.),
                    );
                }
            }
            Self::FlipTile => {
                let k = (PI * ease((p * 4.).fract())).cos().abs().max(0.08);
                let i = (4. * p) as usize;
                let [x, y] = square(120., 62., 21.)[i];
                let [u, v] = square(120., 62., 21.)[i + 1];
                let q = ease((p * 4.).fract());
                let w = if i.is_multiple_of(2) { k * 38. } else { 38. };
                let h = if i % 2 == 1 { k * 38. } else { 38. };
                a.rect(
                    [x + (u - x) * q - w / 2., y + (v - y) * q - h / 2., w, h],
                    5.,
                    ink,
                );
            }
        }
    }
}

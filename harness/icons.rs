use luma_ui::{Color, Painter, Rect as R};

// Icons share the same 20px grid as the labels in the sidebar.
#[derive(Clone, Copy)]
pub enum Icon {
    Plus,
    Local,
    Code,
    Chat,
    Tasks,
    Doc,
    Config,
    Folder,
    Moon,
    Sun,
    Send,
    Stop,
    Check,
    Copy,
    Search,
    Bars,
    Arrow,
    Models,
    Refresh,
    Close,
}

pub fn icon(p: &mut Painter, kind: Icon, x: f32, y: f32, c: Color) {
    let rect = |dx, dy, w, h| R::new(x + dx, y + dy, w, h);
    let line = |p: &mut Painter, points: &[(f32, f32)]| {
        let pts = points
            .iter()
            .map(|(a, b)| (a + x, b + y))
            .collect::<Vec<_>>();
        p.line(&pts, 1.65, c);
    };
    let outline = |p: &mut Painter, r: R, rad| p.stroke(&r.rounded_path(rad).unwrap(), 1.6, c);
    use Icon::*;
    match kind {
        Close => {
            line(p, &[(-5., -5.), (5., 5.)]);
            line(p, &[(-5., 5.), (5., -5.)]);
        }
        Plus => {
            line(p, &[(-6., 0.), (6., 0.)]);
            line(p, &[(0., -6.), (0., 6.)]);
        }
        Local => {
            outline(p, rect(-9., -7., 18., 14.), 3.);
            line(p, &[(-5., -2.5), (-2.5, 0.), (-5., 2.5)]);
            line(p, &[(0.5, 2.5), (4., 2.5)]);
        }
        Code => {
            line(p, &[(-5., -4.), (-9., 0.), (-5., 4.)]);
            line(p, &[(5., -4.), (9., 0.), (5., 4.)]);
            line(p, &[(2., -6.5), (-2., 6.5)]);
        }
        Chat => {
            outline(p, rect(-8., -7., 16., 13.), 4.);
            line(p, &[(-5., 5.5), (-6., 8.), (-1., 6.)]);
            for i in [-4., 0., 4.] {
                p.circle(x + i, y - 0.5, 0.95, c);
            }
        }
        Tasks => {
            line(p, &[(-9., -3.), (0., -8.), (9., -3.), (0., 2.), (-9., -3.)]);
            for dy in [1., 5.] {
                line(p, &[(-8., dy), (0., dy + 4.), (8., dy)]);
            }
        }
        Doc => {
            line(
                p,
                &[
                    (-6., -8.),
                    (2., -8.),
                    (6., -4.),
                    (6., 8.),
                    (-6., 8.),
                    (-6., -8.),
                ],
            );
            line(p, &[(1., -7.), (1., -3.), (5., -3.)]);
            for dy in [0., 3.5] {
                line(p, &[(-3., dy), (2.5, dy)]);
            }
        }
        Config => {
            for (dx, dy) in [(-3., -4.), (3., 4.)] {
                line(p, &[(-8., dy), (dx - 2., dy)]);
                line(p, &[(dx + 2., dy), (8., dy)]);
                outline(p, rect(dx - 2.3, dy - 2.3, 4.6, 4.6), 3.);
            }
        }
        Folder => {
            line(
                p,
                &[
                    (-9., 6.),
                    (-9., -7.),
                    (-3., -7.),
                    (0., -4.),
                    (9., -4.),
                    (9., 6.),
                    (-9., 6.),
                ],
            );
            line(p, &[(-8., -1.), (8., -1.)]);
        }
        Moon => {
            let mut path = tiny_skia::PathBuilder::new();
            path.move_to(x - 2., y - 8.);
            path.cubic_to(x - 13., y - 4., x - 5., y + 14., x + 7.5, y + 3.);
            path.cubic_to(x + 0.5, y + 4.5, x - 4., y - 2., x - 2., y - 8.);
            p.stroke(&path.finish().unwrap(), 1.7, c);
        }
        Sun => {
            outline(p, rect(-4., -4., 8., 8.), 4.);
            for i in 0..8 {
                let (a, b) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                line(p, &[(6.8 * a, 6.8 * b), (8.5 * a, 8.5 * b)]);
            }
        }
        Send => {
            line(p, &[(0., 7.), (0., -7.)]);
            line(p, &[(-6., -1.), (0., -7.), (6., -1.)]);
        }
        Stop => p.rounded(rect(-5., -5., 10., 10.), 2., c),
        Check => line(p, &[(-5., 0.), (-1.5, 3.5), (5., -3.5)]),
        Copy => {
            outline(p, rect(-3., -3., 10., 11.), 2.);
            line(p, &[(-6., 4.), (-7., 4.), (-7., -7.), (3., -7.), (3., -6.)]);
        }
        Search => {
            outline(p, rect(-8., -8., 12., 12.), 6.);
            line(p, &[(3., 3.), (8., 8.)]);
        }
        Bars => {
            for (i, h) in [7., 15., 11.].into_iter().enumerate() {
                p.rounded(rect(-7. + 6. * i as f32, 7. - h, 3., h), 1.5, c);
            }
        }
        Arrow => line(p, &[(-2., -4.), (2., 0.), (-2., 4.)]),
        Models => {
            line(p, &[(-7., 5.), (0., -6.), (7., 5.), (-7., 5.)]);
            for (a, b) in [(-7., 5.), (0., -6.), (7., 5.)] {
                p.circle(x + a, y + b, 2.8, c);
            }
        }
        Refresh => {
            line(
                p,
                &[
                    (-7., -2.),
                    (-4., -6.),
                    (2., -7.),
                    (6., -4.),
                    (7., 1.),
                    (4., 6.),
                    (-2., 7.),
                    (-6., 4.),
                ],
            );
            line(p, &[(-7., -7.), (-7., -2.), (-2., -2.)]);
        }
    }
}

pub fn bot(p: &mut Painter, x: f32, y: f32, c: Color) {
    p.rounded(R::new(x - 14., y - 12., 28., 26.), 8., c);
    p.rounded(R::new(x - 10., y - 6., 20., 14.), 5., 0xffffff);
    for dx in [-4., 4.] {
        p.rounded(R::new(x + dx - 1.5, y - 2., 3., 6.), 1.5, c);
    }
    for dx in [-16., 13.] {
        p.rounded(R::new(x + dx, y - 3., 3., 8.), 1.5, c);
    }
    p.rounded(R::new(x - 1., y - 16., 2., 6.), 1., c);
    p.circle(x, y - 16., 2., c);
}

pub fn model(p: &mut Painter, i: usize, x: f32, y: f32, ink: Color) {
    match i {
        0 => {
            for i in 0..6 {
                let (a, b) = (i as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
                let r = R::new(x + a * 4.8 - 4.6, y + b * 4.8 - 4.6, 9.2, 9.2);
                p.stroke(&r.rounded_path(5.).unwrap(), 1.55, ink);
            }
        }
        1 => {
            let mut path = tiny_skia::PathBuilder::new();
            path.move_to(x - 11., y);
            for (a, b) in [(1., -1.), (1., 1.), (-1., 1.), (-1., -1.)] {
                let (u, v) = if a == b { (a * 11., 0.) } else { (0., b * 11.) };
                path.quad_to(x, y, x + u, y + v);
            }
            p.path(&path.finish().unwrap(), 0x5988f9);
        }
        _ => {
            let mut path = tiny_skia::PathBuilder::new();
            path.move_to(x - 10., y - 4.);
            path.cubic_to(x - 2., y - 9., x + 2., y + 3., x + 5., y);
            path.line_to(x + 5., y - 6.);
            path.line_to(x + 9., y - 3.);
            path.line_to(x + 11., y - 5.);
            path.line_to(x + 10., y);
            path.line_to(x + 6., y + 2.);
            path.cubic_to(x + 1., y + 12., x - 10., y + 6., x - 10., y - 4.);
            p.path(&path.finish().unwrap(), 0x4379fe);
            p.circle(x - 6., y - 1., 1., 0xffffff);
        }
    }
}

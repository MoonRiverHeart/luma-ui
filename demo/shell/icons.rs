use super::*;

macro_rules! catalog {
    ($($k:ident => $name:literal, $color:literal, $glyph:literal;)+) => {
        #[derive(Clone,Copy,Debug,PartialEq,Eq)]
        pub enum App { $($k,)+ }
        pub const APPS:&[App]=&[$(App::$k,)+];
        impl App {
            pub fn name(self)->&'static str {match self {$(Self::$k=>$name,)+}}
            pub fn id(self)->&'static str {match self {$(Self::$k=>stringify!($k),)+}}
            pub fn color(self)->Color {match self {$(Self::$k=>$color,)+}}
            fn glyph(self)->&'static str {match self {$(Self::$k=>$glyph,)+}}
        }
    }
}
catalog! {
    Files=>"文件",0x388af5,"";
    Photos=>"图库",0xfffaf6,"";
    Camera=>"相机",0xc6cfde,"";
    Notes=>"备忘录",0xf3aa38,"";
    Calendar=>"日历",0xfa635a,"";
    Clock=>"时钟",0x172137,"";
    Calc=>"计算器",0x2e3446,"";
    Tasks=>"提醒事项",0xffffff,"";
    Sketch=>"画板",0x8163dc,"";
    ColorLab=>"调色盘",0xe74782,"";
    Focus=>"专注",0xf35a51,"";
    Settings=>"设置",0x7b8ba9,"";
    Contacts=>"通讯录",0x26a998,"";
    Journal=>"日记",0xb78159,"";
    Reader=>"阅读",0xff8834,"";
    Music=>"音乐",0xe9547a,"";
    Video=>"视频",0x231e49,"";
    Web=>"浏览器",0x237ae8,"";
    Maps=>"地图",0x50b586,"";
    Weather=>"天气",0x4396f4,"";
    Phone=>"电话",0x2eb977,"";
    Messages=>"信息",0x3ec776,"";
    Mail=>"邮件",0x3e91ea,"";
    Timer=>"倒计时",0x223657,"";
    World=>"世界时钟",0x3383cf,"";
    Units=>"单位换算",0x16aeab,"kg";
    Dice=>"骰子",0xf55272,"";
    Lights=>"点灯",0x6653cd,"";
    Monitor=>"活动监视器",0x183142,"";
    Terminal=>"终端",0x202639,">_";
    Trash=>"回收站",0x8a9ab5,"";
    Moments=>"动效实验室",0x6f5ed9,"";
}
pub fn emblem(p: &mut Painter, x: f32, y: f32, s: f32, c: Color) {
    for (u, v) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
        p.rounded(
            r(
                x + (u * 0.26 - 0.21) * s,
                y + (v * 0.26 - 0.21) * s,
                0.42 * s,
                0.42 * s,
            ),
            s * 0.14,
            if u + v == 2. { 0xffbd73 } else { c },
        );
    }
}

pub fn icon(p: &mut Painter, a: App, b: Rect, now: Date) {
    use App::*;
    let s = b.w / 60.;
    let (x, y) = (b.x, b.y);
    let white = 0xffffff;
    let rect = |u: f32, v: f32, w: f32, h: f32| r(x + u * s, y + v * s, w * s, h * s);
    let disc =
        |p: &mut Painter, u: f32, v: f32, d: f32, c| p.circle(x + u * s, y + v * s, d * s, c);
    let line = |p: &mut Painter, u: f32, v: f32, i: f32, j: f32, w: f32, c| {
        p.line(&[(x + u * s, y + v * s), (x + i * s, y + j * s)], w * s, c)
    };
    p.tint(rect(0., 2., 60., 60.), 15. * s, 0x091633, 65);
    p.tint(b, 15. * s, a.color(), 255);
    p.outline(b, 15. * s, s, white, 103);
    match a {
        Files => {
            p.rounded(rect(8., 13., 21., 16.), 5. * s, 0xc5eaff);
            p.rounded(rect(8., 17., 44., 29.), 5. * s, 0xa5dfff);
            p.rounded(rect(8., 22., 44., 25.), 5. * s, white);
            p.rounded(rect(13., 37., 15., 3.), s, 0x72beff);
        }
        Music => {
            for (u, v) in [(22., 43.), (42., 39.)] {
                disc(p, u - 5., v, 7., white);
                line(p, u, v, u, v - 26., 4., white);
            }
            line(p, 22., 17., 42., 13., 5., white)
        }
        Video => {
            for i in 0..21 {
                let d = i as f32;
                line(
                    p,
                    22. + d,
                    16. + d * 0.67,
                    22. + d,
                    44. - d * 0.67,
                    2.,
                    white,
                )
            }
        }
        Weather => {
            disc(p, 38., 21., 11., 0xffcc66);
            for (u, v, d) in [(18., 36., 9.), (30., 31., 14.), (43., 37., 8.)] {
                disc(p, u, v, d, white);
            }
        }
        Phone => {
            line(p, 17., 15., 17., 21., 11., white);
            line(p, 17., 21., 38., 42., 9., white);
            line(p, 38., 42., 45., 42., 11., white);
        }
        Mail => {
            p.rounded(rect(8., 14., 44., 32.), 5. * s, white);
            for u in [8., 52.] {
                line(p, u, 18., 30., 32., 2., a.color())
            }
        }
        Web => {
            disc(p, 30., 30., 22., white);
            disc(p, 30., 30., 19., 0x58b6f7);
            line(p, 30., 30., 40., 18., 6., 0xef6649);
            line(p, 30., 30., 20., 42., 6., white);
        }
        Maps => {
            line(p, 8., 40., 52., 20., 8., white);
            line(p, 15., 13., 44., 47., 6., 0xffd583);
            disc(p, 30., 26., 11., 0xf75851);
            disc(p, 30., 26., 4., white);
        }
        Messages => {
            p.rounded(rect(8., 12., 44., 32.), 15. * s, white);
            line(p, 14., 47., 22., 40., 4., white);
            for i in 0..3 {
                disc(p, 19. + 11. * i as f32, 28., 2.6, a.color())
            }
        }
        Camera => {
            p.rounded(rect(6., 15., 48., 32.), 8. * s, 0x303849);
            p.rounded(rect(20., 11., 20., 8.), 4. * s, 0x303849);
            for (d, c) in [
                (13., 0x9ba5ba),
                (11., 0x0e182d),
                (7., 0x33557d),
                (4., 0x142944),
            ] {
                disc(p, 30., 31., d, c)
            }
            disc(p, 33., 28., 2., 0x84eaff);
            disc(p, 47., 21., 2., 0xffcf66);
        }
        Photos | ColorLab => {
            for (i, c) in [
                0xffa526, 0xffd333, 0x89ca45, 0x23bbad, 0x4387fb, 0x8a63ec, 0xf955a7, 0xff6450,
            ]
            .into_iter()
            .enumerate()
            {
                let t = i as f32 * std::f32::consts::FRAC_PI_4;
                disc(p, 30. + 14. * t.sin(), 30. - 14. * t.cos(), 8., c);
            }
            disc(p, 30., 30., 7., white);
        }
        Notes | Calendar | Journal => {
            p.rounded(rect(6., 16., 48., 38.), 9. * s, white);
            if a == Calendar {
                p.text(
                    rect(3., 15., 54., 39.),
                    &now.d.to_string(),
                    Text::new(s * 28., 0x303a54).bold().center(),
                );
                for u in [17., 43.] {
                    p.rounded(rect(u, 6., 3., 7.), s, white)
                }
            } else {
                for i in 0..3 {
                    p.rounded(
                        rect(13., 24. + i as f32 * 9., if i == 2 { 20. } else { 34. }, 2.),
                        s,
                        0x9db0cc,
                    )
                }
                if a == Journal {
                    p.rounded(rect(39., 7., 6., 41.), s, 0xf5b965)
                }
            }
        }
        Clock | Timer | Focus => {
            if a == Timer {
                p.rounded(rect(24., 5., 12., 4.), s, white);
            }
            disc(p, 30., 31., 22., white);
            let (h, m) = if a == Clock {
                (now.h as f32 + now.min as f32 / 60., now.min as f32)
            } else {
                (10., 8.)
            };
            for (t, l) in [(h / 12., 11.), (m / 60., 16.)] {
                let a = t * std::f32::consts::TAU;
                line(
                    p,
                    30.,
                    31.,
                    30. + l * a.sin(),
                    31. - l * a.cos(),
                    3.,
                    0x23334e,
                );
            }
            disc(p, 30., 31., 2.5, 0xff743a);
        }
        Calc => {
            for (i, label) in ["+", "-", "×", "="].iter().enumerate() {
                let (u, v) = (19. + 22. * (i % 2) as f32, 19. + 22. * (i / 2) as f32);
                disc(p, u, v, 9.6, if i == 3 { 0xff9831 } else { 0x596782 });
                p.text(
                    rect(u - 10., v - 11., 20., 21.),
                    label,
                    Text::new(16. * s, white).bold().center(),
                );
            }
        }
        Settings | World => {
            for i in 0..10 {
                let t = i as f32 * std::f32::consts::TAU / 10.;
                disc(p, 30. + t.sin() * 18., 30. + t.cos() * 18., 4., white);
            }
            for (d, c) in [(18., white), (13., a.color()), (8., white)] {
                disc(p, 30., 30., d, c)
            }
            if a == World {
                line(p, 8., 30., 52., 30., 3., white);
                line(p, 30., 8., 30., 52., 3., white)
            }
        }
        Tasks => {
            for (i, c) in [0xff695f, 0xffb54d, 0x438eff].into_iter().enumerate() {
                let v = 17. + i as f32 * 13.;
                disc(p, 15., v, 4., c);
                p.rounded(rect(24., v - 1., 24., 2.), s, 0x8c9ab6);
            }
        }
        Sketch => {
            line(p, 16., 44., 44., 16., 10., white);
            line(p, 14., 46., 18., 42., 6., 0xffbe50);
        }
        Contacts => {
            disc(p, 30., 21., 10., white);
            p.rounded(rect(13., 34., 34., 15.), 8. * s, white);
        }
        Reader => {
            for u in [9., 31.] {
                p.rounded(rect(u, 14., 20., 33.), 4. * s, white)
            }
        }
        Dice | Lights => {
            for u in [17., 43.] {
                for v in [17., 43.] {
                    disc(p, u, v, 5., white)
                }
            }
            disc(p, 30., 30., 5., 0xffdd85);
        }
        Trash => {
            p.rounded(rect(16., 19., 28., 31.), 5. * s, white);
            p.rounded(rect(12., 12., 36., 4.), s, white);
            for u in [24., 33.] {
                line(p, u, 25., u, 43., 3., a.color())
            }
        }
        Monitor => {
            for (i, h) in [10., 24., 16., 34., 23.].into_iter().enumerate() {
                p.rounded(rect(11. + i as f32 * 8., 47. - h, 5., h), 2. * s, 0x52eab7);
            }
        }
        Moments => emblem(p, b.cx(), b.cy(), 33. * s, white),
        _ => p.text(b, a.glyph(), Text::new(25. * s, white).bold().center()),
    }
}

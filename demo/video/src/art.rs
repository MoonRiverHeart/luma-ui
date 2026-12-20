use crate::{Group, Video};
use luma_ui::{Painter, Pixmap, Rect as R, Text, Theme, mix};
use tiny_skia::PathBuilder;
use unicode_segmentation::UnicodeSegmentation;

pub struct Cover {
    pub image: Pixmap,
    pub small: Pixmap,
}

pub fn disc(mut image: Pixmap) -> Cover {
    let w = image.width() as usize;
    let h = image.height() as usize;
    let radius = w.min(h) as f32 * 0.5;
    for (i, p) in image
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let x = (i % w) as f32 + 0.5 - w as f32 * 0.5;
        let y = (i / w) as f32 + 0.5 - h as f32 * 0.5;
        let d = x * x + y * y;
        if d > (radius + 0.5).powi(2) {
            *p = [0; 4]
        } else if d > (radius - 0.5).powi(2) {
            let alpha = (radius + 0.5 - d.sqrt()).clamp(0., 1.);
            for c in p {
                *c = (*c as f32 * alpha) as u8;
            }
        }
    }
    with_mip(image)
}
fn with_mip(image: Pixmap) -> Cover {
    let w = image.width() as usize;
    let h = image.height() as usize;
    // Box filtering the premultiplied edges keeps the small disks clean during zoom.
    let mut small = Pixmap::new((w / 2) as u32, (h / 2) as u32).unwrap();
    let src = image.data().as_chunks::<4>().0;
    for (y, row) in small
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .chunks_exact_mut(w / 2)
        .enumerate()
    {
        for (x, v) in row.iter_mut().enumerate() {
            let i = (y * w + x) * 2;
            *v = std::array::from_fn(|c| {
                ((u16::from(src[i][c])
                    + u16::from(src[i + 1][c])
                    + u16::from(src[i + w][c])
                    + u16::from(src[i + w + 1][c])
                    + 2)
                    / 4) as u8
            });
        }
    }
    Cover { image, small }
}
fn ring(p: &mut Painter<'_>, x: f32, y: f32, r: f32, c: u32, weight: f32) {
    if let Some(path) = PathBuilder::from_circle(x, y, r) {
        p.stroke(&path, weight, c);
    }
}
pub fn play(p: &mut Painter<'_>, x: f32, y: f32, size: f32, ink: u32) {
    let mut b = PathBuilder::new();
    b.move_to(x - size * 0.4, y - size * 0.57);
    b.line_to(x + size * 0.6, y);
    b.line_to(x - size * 0.4, y + size * 0.57);
    b.close();
    if let Some(path) = b.finish() {
        p.path(&path, ink)
    }
}
// Wrap on grapheme boundaries, including emoji and combining marks. The
// final line reserves room for an ellipsis instead of clipping an ideograph.
pub(super) fn lines(
    p: &mut Painter<'_>,
    text: &str,
    font: Text,
    width: f32,
    count: usize,
) -> String {
    let mut out = String::new();
    let mut used = 0.;
    let mut line = 1;
    let end = p.measure("…", font);
    let mut chars = text.graphemes(true).peekable();
    while let Some(c) = chars.next() {
        let c = if c.trim().is_empty() { " " } else { c };
        let w = p.measure(c, font);
        if line == count && used + w + if chars.peek().is_some() { end } else { 0. } > width {
            out.push('…');
            break;
        }
        if used + w > width {
            out.push('\n');
            used = 0.;
            line += 1;
        }
        if used == 0. && c == " " {
            continue;
        }
        out.push_str(c);
        used += w;
    }
    out
}

pub fn caption(p: &mut Painter<'_>, video: Option<&Video>, g: Group, t: Theme) -> Pixmap {
    let mut img = Pixmap::new(224, 224).unwrap();
    let ink = g.color();
    p.layer(&mut img, 1., |p| {
        p.circle(112., 112., 112., mix(t.surface, ink, 0.085));
        let accent = mix(ink, t.text, 0.40);
        let Some(v) = video else {
            p.text(
                R::new(24., 64., 176., 96.),
                g.short(),
                Text::new(51., accent).bold().center(),
            );
            return;
        };
        p.text(
            R::new(42., 29., 140., 27.),
            g.name(),
            Text::new(16., accent).bold().center(),
        );
        let font = Text::new(19., t.text).bold().center();
        let title = lines(p, &v.title, font, 176., 3);
        p.text(R::new(20., 60., 184., 99.), &title, font);
        let font = Text::new(15., t.muted).center();
        let author = lines(p, &v.author, font, 122., 1);
        p.text(R::new(48., 165., 128., 26.), &author, font);
    });
    img
}

pub const SIDE: f32 = 208.;
pub const BAND: f32 = 30.;

// At and above the reference size the annulus is a fixed-width piece of
// UI. Extra circumference reveals more words, without scaling any glyphs.
pub fn legend(p: &mut Painter<'_>, v: &Video, r: R, t: Theme) {
    let center = [r.cx(), r.cy()];
    let radius = r.w * 0.5 - 17.;
    p.arc_text(
        center,
        radius,
        2.96,
        &v.title,
        Text::new(15.5, t.text).bold(),
    );
    let mut sub = v.author.clone();
    if !v.views.is_empty() {
        sub.push_str("  /  ");
        sub.push_str(&v.views);
    }
    p.arc_text(
        center,
        -radius,
        2.87,
        &sub,
        Text::new(13.5, mix(t.text, t.muted, 0.35)),
    );
    let duration = R::new(r.cx() - 27., r.bottom() - 60., 54., 19.);
    p.rounded(duration, 9.5, 0x262729);
    p.text(
        duration,
        &v.duration,
        Text::new(11.5, 0xffffff).bold().center(),
    );
}

// Only cache a composite for discs that can be downsampled from it.
pub fn dial(p: &mut Painter<'_>, v: &Video, cover: &Cover, t: Theme) -> Cover {
    let size = if p.scale() > 1.5 { 352 } else { 256 };
    let mut img = Pixmap::new(size, size).unwrap();
    p.layer(&mut img, size as f32 / SIDE, |p| {
        let r = R::new(0., 0., SIDE, SIDE);
        p.circle(r.cx(), r.cy(), r.w * 0.5 - 2., t.surface);
        p.image_fit(r.inset(BAND), &cover.image);
        legend(p, v, r, t);
    });
    with_mip(img)
}
pub fn badge(p: &mut Painter<'_>, name: &str, info: &str, t: Theme, ink: u32) -> Pixmap {
    let mut img = Pixmap::new(320, 320).unwrap();
    p.layer(&mut img, 2., |p| {
        p.circle(80., 80., 77., mix(t.background, ink, 0.12));
        ring(p, 80., 80., 76., ink, 2.4);
        p.circle(80., 80., 65., t.surface);
        for (dx, dy, r) in [(-10., 2., 4.), (0., -3., 6.), (10., 2., 4.)] {
            p.circle(80. + dx, 48. + dy, r, ink);
        }
        p.text(
            R::new(10., 58., 140., 31.),
            name,
            Text::new(18., t.text).bold().center(),
        );
        p.text(
            R::new(18., 90., 124., 24.),
            info,
            Text::new(12., t.muted).center(),
        );
    });
    img
}

use super::*;
use luma_ui::{Context, Event};
use std::time::Instant;

#[test]
fn interactions_update_the_preview_and_reset_preserves_theme() {
    let mut gallery = Gallery::default();
    let mut ctx = Context::default();
    let mut pixels = Pixmap::new(SIZE[0], SIZE[1]).unwrap();
    ctx.render(&mut pixels, 1., |ui| gallery.show(ui));
    let mut click = |app: &mut Gallery, x, y| {
        ctx.event(Event::Move(x, y));
        ctx.event(Event::Down);
        ctx.event(Event::Up);
        ctx.render(&mut pixels, 1., |ui| app.show(ui));
    };
    click(&mut gallery, 942., 36.);
    click(&mut gallery, 888., 333.);
    assert!(gallery.dark);
    assert_eq!(gallery.layer.as_ref().unwrap().scene.palette, 2);
    click(&mut gallery, 932., 433.);
    assert!(gallery.height > 95.);
    click(&mut gallery, 804., 583.);
    assert_ne!(gallery.seed, Gallery::default().seed);
    click(&mut gallery, 923., 142.);
    assert!(gallery.dark);
    assert_eq!(gallery.seed, Gallery::default().seed);
    assert_eq!(gallery.palette, 1);
}

#[test]
#[ignore = "release-mode rendering benchmark"]
fn frame_time() {
    let mut ctx = Context::default();
    let mut gallery = Gallery::default();
    for scale in [1, 2] {
        let mut pixels = Pixmap::new(SIZE[0] * scale, SIZE[1] * scale).unwrap();
        let mut frame = |app: &mut Gallery| {
            ctx.render(&mut pixels, scale as f32, |ui| app.show(ui));
            std::hint::black_box(pixels.data());
        };
        frame(&mut gallery);
        for dynamic in [false, true] {
            let mut timings = Vec::with_capacity(100);
            for i in 0..100 {
                if dynamic {
                    gallery.height = i as f32;
                }
                let start = Instant::now();
                frame(&mut gallery);
                timings.push(start.elapsed());
            }
            timings.sort_unstable();
            println!(
                "{scale}x, changed landscape = {dynamic}, median {:?}, p95 {:?}",
                timings[49], timings[94]
            );
        }
    }
}

#[test]
fn resizing_reuses_the_scene_but_palette_changes_do_not() {
    let mut ctx = Context::default();
    let mut app = Gallery::default();
    let mut pic = Pixmap::new(1000, 664).unwrap();
    ctx.render(&mut pic, 1., |ui| app.show(ui));
    let initial = app.layer.as_ref().unwrap().scene;
    let mut wider = Pixmap::new(1031, 679).unwrap();
    ctx.render(&mut wider, 1., |ui| app.show(ui));
    assert!(app.layer.as_ref().unwrap().scene == initial);
    app.palette = 2;
    ctx.render(&mut wider, 1., |ui| app.show(ui));
    assert_eq!(app.layer.as_ref().unwrap().scene.palette, 2);
}

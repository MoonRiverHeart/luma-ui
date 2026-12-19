use luma_ui::{Context, Event, MobileSurface, Pixmap, Rect, Style, Text, Theme, TouchPhase, Ui};

fn pixel(pic: &Pixmap, x: u32, y: u32) -> u32 {
    let c = pic.pixel(x, y).unwrap();
    u32::from_be_bytes([0, c.red(), c.green(), c.blue()])
}

#[test]
fn preset_switch_changes_shapes_and_palette_together_and_retains_edit_focus() {
    let mut ctx = Context::default();
    let mut pic = Pixmap::new(360, 240).unwrap();
    let mut text = String::new();
    let mut paint = |ctx: &mut Context, pic: &mut Pixmap| {
        ctx.render(pic, 1., |ui| {
            ui.input(&mut text, "Name");
            ui.style_button(Rect::new(200., 100., 96., 40.));
            ui.at(Rect::new(20., 160., 120., 44.), |ui| ui.button("Go"));
        })
    };
    paint(&mut ctx, &mut pic);
    assert_eq!(pixel(&pic, 24, 164), Style::PAPER.light.background);
    for e in [
        Event::Move(30., 40.),
        Event::Down,
        Event::Up,
        Event::Text("a".into()),
    ] {
        ctx.event(e);
    }
    paint(&mut ctx, &mut pic);
    ctx.set_style(Style::CLASSIC);
    ctx.event(Event::Text("b".into()));
    paint(&mut ctx, &mut pic);
    assert_eq!(pixel(&pic, 24, 164), Theme::LIGHT.accent);
    for e in [Event::Move(231., 118.), Event::Down, Event::Up] {
        ctx.event(e);
    }
    assert!(paint(&mut ctx, &mut pic));
    assert_eq!(ctx.style(), Style::PAPER);
    assert_eq!(pixel(&pic, 0, 0), Theme::LIGHT.background);
    paint(&mut ctx, &mut pic);
    assert_eq!(pixel(&pic, 0, 0), Style::PAPER.light.background);
    assert_eq!(text, "ab");
}

#[test]
fn custom_style_drives_dark_palette_and_host_geometry_without_leaking() {
    let custom = Style {
        dark: Theme {
            accent: 0x92eeee,
            ..Style::PAPER.dark
        },
        control_radius: Some(3.),
        ..Style::PAPER
    };
    let mut ctx = Context::default().with_style(custom);
    let mut pic = Pixmap::new(270, 160).unwrap();
    let draw = |ui: &mut Ui| {
        ui.dark_mode(true);
        assert_eq!(ui.style(), custom);
        assert_eq!(ui.theme, custom.dark);
        ui.button("OK");
        ui.set_style(custom);
    };
    ctx.render(&mut pic, 1., draw);
    assert!(!ctx.render(&mut pic, 1., draw));
    assert_eq!(pixel(&pic, 22, 22), custom.dark.accent);
    assert_eq!(Context::default().style(), Style::PAPER);
    assert_eq!(custom.name(), "Custom");
    assert_eq!(custom.toggled(), Style::PAPER);
}

#[test]
fn mobile_switch_survives_suspend_and_rotation() {
    let mut view = MobileSurface::new(Context::default());
    let draw = |ui: &mut Ui| ui.style_button(Rect::new(20., 20., 80., 40.));
    view.render(360, 720, 2., draw).unwrap();
    view.touch(1, TouchPhase::Start, 100., 82.);
    view.touch(1, TouchPhase::End, 100., 82.);
    view.render(360, 720, 2., draw).unwrap();
    assert_eq!(view.style(), Style::CLASSIC);
    assert_eq!(view.redraw_after(), Some(std::time::Duration::ZERO));
    view.suspend();
    view.render(720, 360, 2., draw).unwrap();
    assert_eq!(view.style(), Style::CLASSIC);
    view.set_style(Style::PAPER);
    assert_eq!(view.redraw_after(), Some(std::time::Duration::ZERO));
}

#[test]
fn typography_and_palette_switch_back_without_reusing_the_wrong_glyphs() {
    let mut context = Context::default();
    let mut image = Pixmap::new(300, 100).unwrap();
    let mut render = |style| {
        context.set_style(style);
        context.render(&mut image, 1., |ui| {
            ui.heading("Luma 纸墨");
            ui.text("Luma 纸墨", Text::new(21., ui.theme.text).bold());
        });
        image.data().to_vec()
    };
    let first = render(Style::PAPER);
    let sans = render(Style {
        serif_headings: false,
        ..Style::PAPER
    });
    assert_eq!(first, render(Style::PAPER));
    assert_eq!(
        sans,
        render(Style {
            serif_headings: false,
            ..Style::PAPER
        })
    );
}

//! Measure a single interaction followed only by the redraws the view asks for.
//! Compares actual RGBA pixels. No continuously running loop or FPS overlay.
use luma_ui::{Context, Event, RetainedFrame, Ui};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
enum Action {
    Switch,
    Checkbox,
    Segment,
    ButtonHover,
    SliderHover,
    SliderJump,
    SliderDrag,
}

fn measure(action: Action, hz: u32) {
    let mut ctx = Context::default();
    ctx.set_frame_interval(Some(Duration::from_secs_f64(1. / hz as f64)));
    let mut frame = RetainedFrame::new(300, 90).unwrap();
    let mut on = false;
    let mut index = 0;
    let mut value = 0.15;
    let mut draw = |ui: &mut Ui| match action {
        Action::Switch => {
            ui.switch("Switch", &mut on);
        }
        Action::Checkbox => {
            ui.checkbox("Check", &mut on);
        }
        Action::Segment => {
            ui.segmented(&["A", "B", "C"], &mut index);
        }
        Action::ButtonHover => {
            ui.button("Button");
        }
        _ => {
            ui.slider(&mut value, 0.0..=1.0);
        }
    };
    frame.render(&mut ctx, 1., &mut draw);
    let mut previous = frame.pixels().data().to_vec();
    let (mut changed, mut frames) = (0u32, 0u32);
    let mut last_change = None;
    let mut longest = Duration::ZERO;
    let mut first = None;
    let start = Instant::now();
    let mut due = start;
    let mut drag = matches!(action, Action::SliderDrag);
    ctx.event(Event::Move(if drag { 66. } else { 240. }, 34.));
    if !matches!(action, Action::ButtonHover | Action::SliderHover) {
        ctx.event(Event::Down);
        if !drag {
            ctx.event(Event::Up);
        }
    }
    loop {
        if drag && frames > 0 {
            ctx.event(Event::Move(66. + 174. * (frames.min(20) as f32 / 20.), 34.));
            if frames == 20 {
                ctx.event(Event::Up);
                drag = false;
            }
        }
        let again = frame.render(&mut ctx, 1., &mut draw);
        let now = Instant::now();
        let pixels = frame.pixels().data();
        if pixels != previous {
            changed += 1;
            previous.copy_from_slice(pixels);
            first.get_or_insert(now - start);
            if let Some(then) = last_change {
                longest = longest.max(now - then);
            }
            last_change = Some(now);
        }
        frames += 1;
        assert!(frames < 1000, "view never settled");
        let wait = if drag {
            Duration::from_secs_f64(1. / hz as f64)
        } else if again {
            Duration::ZERO
        } else if let Some(delay) = ctx.redraw_after() {
            delay
        } else {
            break;
        };
        due += wait;
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
    }
    println!(
        "{action:?},{hz},{frames},{changed},{:.2},{:.2},{:.2},{:.2}",
        first.unwrap_or_default().as_secs_f64() * 1000.,
        last_change
            .unwrap_or(start)
            .duration_since(start)
            .as_secs_f64()
            * 1000.,
        longest.as_secs_f64() * 1000.,
        start.elapsed().as_secs_f64() * 1000.
    );
}

fn main() {
    use Action::*;
    println!(
        "action,requested_hz,draws,changed_frames,first_change_ms,last_change_ms,max_change_gap_ms,settle_ms"
    );
    for hz in [60, 120, 200] {
        for action in [
            Switch,
            Checkbox,
            Segment,
            ButtonHover,
            SliderHover,
            SliderJump,
            SliderDrag,
        ] {
            measure(action, hz);
        }
    }
}

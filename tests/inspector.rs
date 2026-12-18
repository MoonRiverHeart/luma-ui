use luma_ui::{
    Context, Event, Key, Pixmap,
    inspector::{Property, Value},
};

#[test]
fn keyboard_skips_read_only_rows_and_only_commits_valid_components() {
    let mut context = Context::default();
    let mut picture = Pixmap::new(480, 220).unwrap();
    let mut properties = [
        Property::new("ID", Value::Integer(42)).read_only(),
        Property::new("位置", Value::Vector3([1., 2., 3.])),
        Property::new("可见", Value::Bool(false)),
        Property::new("名称", Value::Text("属性".into())),
    ];
    let mut frame = |events: Vec<Event>| {
        for event in events {
            context.event(event);
        }
        let mut changed = None;
        context.render(&mut picture, 1., |ui| {
            changed = ui.inspector(&mut properties);
        });
        changed
    };
    let tab = || Event::Tab { reverse: false };
    assert_eq!(frame(vec![]), None);
    assert_eq!(
        frame(vec![
            tab(),
            tab(),
            Event::Key(Key::SelectAll),
            Event::Text("-".into())
        ]),
        None
    );
    assert_eq!(frame(vec![Event::Text("4.5".into())]), Some(1));
    assert_eq!(frame(vec![tab(), tab(), Event::Key(Key::Space)]), Some(2));
    assert_eq!(
        frame(vec![
            tab(),
            Event::Key(Key::SelectAll),
            Event::Text("灯光".into())
        ]),
        Some(3)
    );
    assert_eq!(properties[0].value(), &Value::Integer(42));
    assert_eq!(properties[1].value(), &Value::Vector3([1., -4.5, 3.]));
    assert_eq!(properties[2].value(), &Value::Bool(true));
    assert_eq!(properties[3].value(), &Value::Text("灯光".into()));
}

#[test]
fn bounded_slider_applies_the_same_range_during_a_drag() {
    let mut context = Context::default();
    let mut picture = Pixmap::new(320, 170).unwrap();
    let mut property = Property::new("强度", Value::Float(0.)).slider(-2.0..=4.0);
    let mut render = |context: &mut Context| {
        let mut changed = false;
        context.render(&mut picture, 1., |ui| changed = ui.property(&mut property));
        (changed, property.value().clone())
    };
    assert_eq!(render(&mut context), (false, Value::Float(0.)));
    context.event(Event::Move(170., 34.));
    context.event(Event::Down);
    context.event(Event::Move(350., 34.));
    assert_eq!(render(&mut context), (true, Value::Float(4.)));
    context.event(Event::Move(0., 34.));
    context.event(Event::Up);
    assert_eq!(render(&mut context), (true, Value::Float(-2.)));
}

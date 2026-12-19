use luma_ui::Window;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut count = 0;
    Window::new("Counter", [320, 156])
        .with_style_switch()
        .run(move |ui| {
            ui.heading(&format!("Count   {count}"));
            ui.row(44., |ui| {
                if ui.button("− 1") {
                    count -= 1;
                }
                if ui.button("+ 1") {
                    count += 1;
                }
                if ui.button("Reset") {
                    count = 0;
                }
            });
        })
}

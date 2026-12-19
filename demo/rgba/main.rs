//! cargo run --release --features screen-picker --bin rgba
mod preview;

use luma_ui::Window;
use preview::Preview;

const SIZE: [u32; 2] = [1060, 572];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut demo = Preview::default();
    let view = move |ui: &mut luma_ui::Ui| demo.show(ui, ui.available());
    #[cfg(feature = "snapshot")]
    if std::env::args_os().nth(1).as_deref() == Some("--snapshot".as_ref()) {
        let path = std::env::args_os()
            .nth(2)
            .ok_or("--snapshot needs a PNG path")?;
        let mut image = luma_ui::Pixmap::new(SIZE[0], SIZE[1]).unwrap();
        luma_ui::Context::default().render(&mut image, 1., view);
        image.save_png(path)?;
        return Ok(());
    }
    Window::new("Luma · RGBA 颜色预览", SIZE)
        .with_style_switch()
        .min_size([680, 420])
        .run(view)
}

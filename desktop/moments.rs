#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../demo/moments.rs"]
mod moments;

use luma_ui::{Pixmap, Rect, Ui, Window, WindowApp};
use moments::Gallery;
use std::{env, error::Error};

impl WindowApp for Gallery {
    fn draw(&mut self, ui: &mut Ui) {
        ui.dark_mode(self.dark);
        self.show(ui, ui.content_bounds(), false);
    }
    fn toolbar(&mut self, ui: &mut Ui, bar: Rect) {
        self.draw_toolbar(ui, Rect::new(bar.x + 20., bar.y, bar.w - 28., bar.h));
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut gallery = Gallery::default();
    let mut snapshot = None;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--dark") => gallery.dark = true,
            Some("--snapshot") => snapshot = Some(args.next().ok_or("missing PNG filename")?),
            Some("--help" | "-h") => {
                println!("moments_app [--dark] [--snapshot FILE.png]");
                return Ok(());
            }
            _ => return Err("unknown option, see --help".into()),
        }
    }
    let window = Window::new("Luma Moments", [1180, 840])
        .fit_layout([1024, 744])
        .min_size([720, 480])
        .frameless()
        .with_style_switch()
        .with_icon(&Pixmap::decode_png(include_bytes!("../icons/moments.png"))?);
    if let Some(path) = snapshot {
        window.render_app_once(&mut gallery)?.save_png(path)?;
        return Ok(());
    }
    window.run_app(gallery)
}

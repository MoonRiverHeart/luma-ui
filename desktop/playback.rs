//! A single native video view. Rust composites libmpv frames, controls
//! and comments in the same surface as the originating video canvas.
use crate::mpv::Decoder;
use luma_ui::Ui;
use luma_video::VideoMap;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Inline {
    decoder: Option<Decoder>,
    pending: Option<Instant>,
    returning: bool,
    volume: Option<f32>,
}
impl Inline {
    pub fn draw(&mut self, ui: &mut Ui, map: &mut VideoMap) {
        let Some(area) = map.player_area() else {
            // Dropping the command sender stops the decoder on dismissal.
            self.decoder = None;
            self.volume = None;
            self.pending = None;
            if self.returning && !map.expanded() {
                self.returning = false;
                crate::mpv::trim_free_pages();
            }
            return;
        };
        self.returning = true;
        let controls = if map.fullscreen() { 0. } else { 48. };
        let s = ui
            .paint
            .scale()
            .min(1600. / area.w)
            .min(1080. / (area.h - controls).max(1.));
        let size = [
            (area.w * s).round().max(1.) as u32,
            ((area.h - controls) * s).round().max(1.) as u32,
        ];
        if let Some(view) = &mut self.decoder {
            view.sync(map, size);
        }
        map.native_player(ui, self.decoder.as_ref().and_then(|v| v.frame.as_ref()));
        if let Some(url) = map.take_stream() {
            self.decoder = Some(Decoder::start(url, size));
        }
        if let Some(view) = &self.decoder
            && self.volume != Some(map.volume())
        {
            view.set_volume(map.volume());
            self.volume = Some(map.volume());
        }
        if let Some(view) = &self.decoder
            && let Some(cmd) = map.take_command()
        {
            view.command(cmd);
            self.pending = Some(Instant::now());
        }
        if self
            .pending
            .is_some_and(|t| t.elapsed() < Duration::from_millis(800))
        {
            ui.request_redraw_after(Duration::from_millis(16));
        }
    }
}

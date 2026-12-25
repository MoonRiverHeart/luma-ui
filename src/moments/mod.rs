//! Interactive motion studies, adapted for Luma from Guanmo's UI Moments.
//! Keep one state per control. Call its `show` method in a stable order, with
//! a logical bounding rectangle. Controls share the timestamp from [`Ui::frame_time`].
//!
//! ```
//! use luma_ui::{Ui, Rect, moments::InkSwitch};
//! let mut ink = InkSwitch::default();
//! let mut view = move |ui: &mut Ui| {
//!     if ink.show(ui, Rect::new(0., 0., 240., 124.)) {
//!         println!("Enabled = {}", ink.on);
//!     }
//! };
//! ```
mod actions;
mod basic;
mod colors;
mod forms;
mod gestures;
mod graphics;
mod loaders;
mod stage;
pub use actions::*;
pub use basic::*;
pub use colors::*;
pub use forms::*;
pub use gestures::*;
pub use graphics::*;
pub use loaders::*;

use crate::{Color, Key, MotionMode, Painter, Rect, Text, Ui, mix};
use stage::*;
use std::{
    f32::consts::{FRAC_PI_2, PI, TAU},
    time::{Duration, Instant},
};

#[cfg(test)]
mod tests;

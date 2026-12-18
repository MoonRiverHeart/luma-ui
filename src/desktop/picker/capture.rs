use super::{Magnifier, Result};
use crate::eyedropper::SIDE;

#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
mod native {
    use super::*;
    use x11rb::{
        connection::Connection,
        protocol::xproto::{ConnectionExt, ImageFormat, ImageOrder},
        rust_connection::RustConnection,
    };

    pub struct Capture {
        connection: RustConnection,
        root: u32,
        size: [i32; 2],
        masks: [u32; 3],
    }

    impl Capture {
        pub fn new() -> Result<Self> {
            let (connection, index) = x11rb::connect(None)?;
            let screen = &connection.setup().roots[index];
            let visual = screen
                .allowed_depths
                .iter()
                .flat_map(|d| &d.visuals)
                .find(|v| v.visual_id == screen.root_visual)
                .ok_or("missing X11 visual")?;
            let masks = [visual.red_mask, visual.green_mask, visual.blue_mask];
            if masks.contains(&0) {
                return Err("X11 indexed visuals are unsupported".into());
            }
            Ok(Self {
                root: screen.root,
                size: [
                    screen.width_in_pixels.into(),
                    screen.height_in_pixels.into(),
                ],
                masks,
                connection,
            })
        }

        pub fn point(&self, _: [i32; 2]) -> Result<[i32; 2]> {
            let pos = self.connection.query_pointer(self.root)?.reply()?;
            if !pos.same_screen {
                return Err("pointer is on another X screen".into());
            }
            Ok([pos.root_x.into(), pos.root_y.into()])
        }

        pub fn sample(&self, point: [i32; 2]) -> Result<Magnifier> {
            let [x, y, width, height] = region(point, self.size);
            let reply = self
                .connection
                .get_image(
                    ImageFormat::Z_PIXMAP,
                    self.root,
                    x as i16,
                    y as i16,
                    width as u16,
                    height as u16,
                    u32::MAX,
                )?
                .reply()?;
            let setup = self.connection.setup();
            let bpp = setup
                .pixmap_formats
                .iter()
                .find(|f| f.depth == reply.depth)
                .ok_or("unknown X11 pixel format")?
                .bits_per_pixel as usize
                / 8;
            if !(2..=4).contains(&bpp) {
                return Err("unsupported X11 pixel format".into());
            }
            let stride = reply.data.len() / height as usize;
            let le = setup.image_byte_order == ImageOrder::LSB_FIRST;
            Magnifier::sample(point, |px, py| {
                if !(x..x + width).contains(&px) || !(y..y + height).contains(&py) {
                    return None;
                }
                let i = (py - y) as usize * stride + (px - x) as usize * bpp;
                let bytes = reply.data.get(i..i + bpp)?;
                let mut raw = 0u32;
                for n in 0..bpp {
                    raw = (raw << 8) | u32::from(bytes[if le { bpp - 1 - n } else { n }]);
                }
                let [r, g, b] = self.masks.map(|mask| {
                    let shift = mask.trailing_zeros();
                    (((raw & mask) >> shift) * 255 / (mask >> shift)) as u8
                });
                Some(u32::from_be_bytes([0, r, g, b]))
            })
            .ok_or_else(|| "pixel outside X screen".into())
        }
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
mod native {
    use super::*;

    pub struct Capture;
    impl Capture {
        pub fn new() -> Result<Self> {
            #[cfg(target_os = "macos")]
            {
                let access = core_graphics::access::ScreenCaptureAccess;
                if !access.preflight() && !access.request() {
                    return Err("screen recording permission required".into());
                }
            }
            Ok(Self)
        }

        #[cfg(target_os = "windows")]
        pub fn point(&self, cursor: [i32; 2]) -> Result<[i32; 2]> {
            // winit uses SetCapture for the duration of a left-button drag.
            Ok(cursor)
        }

        #[cfg(target_os = "macos")]
        pub fn point(&self, _: [i32; 2]) -> Result<[i32; 2]> {
            use core_graphics::{
                event::CGEvent,
                event_source::{CGEventSource, CGEventSourceStateID},
            };
            let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState)
                .map_err(|_| "no event source")?;
            let p = CGEvent::new(source)
                .map_err(|_| "no pointer position")?
                .location();
            Ok([p.x.floor() as i32, p.y.floor() as i32])
        }

        pub fn sample(&self, [x, y]: [i32; 2]) -> Result<Magnifier> {
            let m = xcap::Monitor::from_point(x, y)?;
            let point = [x - m.x()?, y - m.y()?];
            let [left, top, w, h] = region(point, [m.width()? as i32, m.height()? as i32]);
            let pixels = m.capture_region(left as u32, top as u32, w as u32, h as u32)?;
            // macOS reports display points, but the returned pixels may be Retina.
            let centre = [
                (point[0] - left) * pixels.width() as i32 / w,
                (point[1] - top) * pixels.height() as i32 / h,
            ];
            Magnifier::sample(centre, |i, j| {
                let [r, g, b, _] = pixels.get_pixel_checked(i as u32, j as u32)?.0;
                Some(u32::from_be_bytes([0, r, g, b]))
            })
            .ok_or_else(|| "empty capture".into())
        }
    }
}

// Clip the capture without shifting the selected pixel at monitor edges.
fn region([x, y]: [i32; 2], [width, height]: [i32; 2]) -> [i32; 4] {
    let radius = SIDE as i32 / 2;
    let left = (x - radius).max(0);
    let top = (y - radius).max(0);
    [
        left,
        top,
        (x + radius + 1).min(width) - left,
        (y + radius + 1).min(height) - top,
    ]
}

pub(super) use native::Capture;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_is_bounded_without_moving_the_pointer() {
        assert_eq!(region([0, 0], [1600, 900]), [0, 0, 7, 7]);
        assert_eq!(region([100, 200], [1600, 900]), [94, 194, 13, 13]);
        assert_eq!(region([1599, 899], [1600, 900]), [1593, 893, 7, 7]);
    }
}

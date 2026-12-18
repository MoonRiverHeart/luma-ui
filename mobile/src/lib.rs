//! Native bridge shared by the example hosts. Opaque numeric handles never
//! expose a Rust allocation as a JavaScript number or require a raw dereference.
mod app;
#[path = "../../demo/landscape.rs"]
mod landscape;
#[path = "../../demo/rgba/preview.rs"]
mod preview;

use app::App;
use luma_ui::{Context, MobileSurface, TouchPhase};
use std::{cell::RefCell, collections::HashMap, ptr};

struct View {
    surface: MobileSurface,
    app: App,
}

thread_local! {
    static VIEWS: RefCell<(u32, HashMap<u32, View>)> = RefCell::default();
}

fn with_view<T>(id: u32, f: impl FnOnce(&mut View) -> T) -> Option<T> {
    VIEWS.with_borrow_mut(|(_, views)| views.get_mut(&id).map(f))
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_create() -> u32 {
    let Some(ctx) = Context::with_font(include_bytes!("../assets/LumaSubset.ttf").to_vec()) else {
        return 0;
    };
    VIEWS.with_borrow_mut(|(counter, views)| {
        let Some(next) = counter.checked_add(1) else {
            return 0;
        };
        *counter = next;
        views.insert(
            *counter,
            View {
                surface: MobileSurface::new(ctx),
                app: App::default(),
            },
        );
        *counter
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_destroy(id: u32) {
    VIEWS.with_borrow_mut(|(_, views)| {
        views.remove(&id);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_suspend(id: u32) {
    with_view(id, |v| {
        v.surface.suspend();
        v.app.release_images();
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_set_safe_insets(id: u32, left: u32, top: u32, right: u32, bottom: u32) {
    with_view(id, |v| v.surface.set_safe_insets(left, top, right, bottom));
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_take_image_request(id: u32) -> i32 {
    with_view(id, |v| i32::from(std::mem::take(&mut v.app.request_image))).unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_image_buffer(id: u32, width: u32, height: u32) -> *mut u8 {
    with_view(id, |v| {
        if width > 16384 || height > 16384 || u64::from(width) * u64::from(height) > 16_777_216 {
            return ptr::null_mut();
        }
        v.app.image = luma_ui::Pixmap::new(width, height);
        v.app
            .image
            .as_mut()
            .map_or(ptr::null_mut(), |p| p.data_mut().as_mut_ptr())
    })
    .unwrap_or(ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_render(id: u32, width: u32, height: u32, scale: f32) -> *const u8 {
    with_view(id, |v| {
        v.surface
            .render(width, height, scale, |ui| v.app.show(ui))
            .map_or(ptr::null(), |data| data.as_ptr())
    })
    .unwrap_or(ptr::null())
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_delay(id: u32) -> i32 {
    with_view(id, |v| v.surface.redraw_after())
        .flatten()
        .map_or(-1, |d| d.as_millis().min(i32::MAX as u128) as i32)
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_touch(id: u32, phase: u32, finger: u32, x: f32, y: f32) -> i32 {
    let phase = match phase {
        0 => TouchPhase::Start,
        1 => TouchPhase::Move,
        2 => TouchPhase::End,
        3 => TouchPhase::Cancel,
        _ => return 0,
    };
    with_view(id, |v| {
        i32::from(v.surface.touch(finger.into(), phase, x, y))
    })
    .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_views_survive_resize_and_destroy() {
        let a = luma_create();
        let b = luma_create();
        assert_ne!(a, 0);
        assert_ne!(a, b);
        assert!(luma_render(a, 0, 0, 1.).is_null());
        assert!(!luma_render(a, 360, 720, 1.).is_null());
        assert_eq!(luma_delay(a), -1);
        assert_eq!(luma_touch(a, 9, 1, 310., 32.), 0);
        assert_eq!(luma_touch(a, 0, 1, 310., 32.), 1);
        assert_eq!(luma_touch(a, 2, 1, 310., 32.), 1);
        assert!(!luma_render(a, 360, 720, 1.).is_null());
        assert_eq!(luma_delay(a), 0);
        luma_suspend(a);
        assert_eq!(luma_delay(a), -1);
        assert!(!luma_render(a, 720, 360, 1.).is_null());
        luma_destroy(a);
        assert!(luma_render(a, 360, 720, 1.).is_null());
        assert_eq!(luma_touch(a, 0, 1, 0., 0.), 0);
        assert!(!luma_render(b, 320, 600, 1.).is_null());
        luma_destroy(b);
    }
}

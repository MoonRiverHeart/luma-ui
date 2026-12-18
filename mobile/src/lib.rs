//! Native bridge shared by the example hosts. Opaque numeric handles never
//! expose a Rust allocation as a JavaScript number or require a raw dereference.
mod app;
#[path = "../../demo/landscape.rs"]
mod landscape;
#[path = "../../demo/rgba/preview.rs"]
mod preview;

use app::App;
use luma_ui::{Context, MobileSurface, TouchPhase};
use std::{
    collections::HashMap,
    ffi::c_void,
    ptr,
    sync::{Arc, LazyLock, Mutex},
};

struct View {
    surface: MobileSurface,
    app: App,
}

#[derive(Default)]
struct Registry {
    next: u32,
    views: HashMap<u32, Arc<Mutex<View>>>,
}

// A Harmony frame can finish on an N-API worker after its page has closed.
// Keep that view alive only until the pixel copy finishes. Never lock other
// windows while running a frame.
static VIEWS: LazyLock<Mutex<Registry>> = LazyLock::new(Mutex::default);

fn with_view<T>(id: u32, f: impl FnOnce(&mut View) -> T) -> Option<T> {
    let view = VIEWS.lock().ok()?.views.get(&id)?.clone();
    let mut view = view.lock().ok()?;
    Some(f(&mut view))
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_create() -> u32 {
    let Some(ctx) = Context::with_font(include_bytes!("../assets/LumaSubset.ttf").to_vec()) else {
        return 0;
    };
    let Ok(mut registry) = VIEWS.lock() else {
        return 0;
    };
    let Some(id) = registry.next.checked_add(1) else {
        return 0;
    };
    registry.next = id;
    registry.views.insert(
        id,
        Arc::new(Mutex::new(View {
            surface: MobileSurface::new(ctx),
            app: App::default(),
        })),
    );
    id
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_destroy(id: u32) {
    if let Ok(mut registry) = VIEWS.lock() {
        registry.views.remove(&id);
    }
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
pub extern "C" fn luma_render_into(
    id: u32,
    width: u32,
    height: u32,
    scale: f32,
    target: *mut c_void,
    write: extern "C" fn(*mut c_void, *const u8, usize) -> i32,
) -> i32 {
    with_view(id, |v| {
        v.surface
            .render(width, height, scale, |ui| v.app.show(ui))
            .map_or(-1, |data| write(target, data.as_ptr(), data.len()))
    })
    .unwrap_or(-1)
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
    fn worker_frames_observe_ui_input_and_survive_teardown() {
        extern "C" fn present(_: *mut c_void, data: *const u8, len: usize) -> i32 {
            if data.is_null() { -1 } else { len as i32 }
        }
        let id = luma_create();
        let draw = move || {
            std::thread::spawn(move || luma_render_into(id, 360, 720, 1., ptr::null_mut(), present))
                .join()
                .unwrap()
        };
        luma_set_safe_insets(id, 0, 32, 0, 0);
        assert_eq!(draw(), 360 * 720 * 4);
        assert_eq!(luma_delay(id), -1);
        // Press the theme switch below the status bar and render on a new worker.
        assert_eq!(luma_touch(id, 0, 1, 310., 55.), 1);
        assert_eq!(luma_touch(id, 2, 1, 310., 55.), 1);
        assert_eq!(draw(), 360 * 720 * 4);
        assert_eq!(luma_delay(id), 0);
        luma_suspend(id);
        assert_eq!(luma_delay(id), -1);
        assert_eq!(draw(), 360 * 720 * 4);
        luma_destroy(id);
        assert_eq!(draw(), -1);
    }

    #[test]
    fn closing_a_page_does_not_wait_for_an_in_flight_frame() {
        let id = luma_create();
        let (ready, started) = std::sync::mpsc::channel();
        let (resume, paused) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            with_view(id, |v| {
                ready.send(()).unwrap();
                paused
                    .recv_timeout(std::time::Duration::from_secs(5))
                    .unwrap();
                v.surface.render(100, 100, 1., |_| {}).is_some()
            })
        });
        started.recv().unwrap();
        luma_destroy(id);
        assert!(with_view(id, |_| ()).is_none());
        resume.send(()).unwrap();
        assert_eq!(worker.join().unwrap(), Some(true));
    }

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

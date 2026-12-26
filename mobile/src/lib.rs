//! Native bridge shared by the example hosts. Opaque numeric handles never
//! expose a Rust allocation as a JavaScript number or require a raw dereference.
mod app;
mod demos;
#[path = "../../demo/landscape.rs"]
mod landscape;
#[path = "../../demo/moments.rs"]
mod moments;
mod music;
mod nav;
#[path = "../../demo/navigation.rs"]
mod navigation;
#[path = "../../player/piano.rs"]
mod piano;
#[path = "../../demo/rgba/preview.rs"]
mod preview;
#[path = "../../examples/workbench/scene.rs"]
mod scene;
#[path = "../../demo/shared.rs"]
mod shared;
#[path = "../../demo/shell/mod.rs"]
mod shell;
#[path = "../../examples/activity/stages.rs"]
mod stages;
#[path = "../../examples/atlas/stars.rs"]
mod stars;

use app::{App, Edition};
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
    audio: HashMap<u32, Arc<Mutex<music::Output>>>,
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
    create(Edition::Demo)
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_create_video() -> u32 {
    create(Edition::Video)
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_create_moments() -> u32 {
    create(Edition::Moments(Box::default()))
}

/// # Safety
/// If non-null, root must be a readable null-terminated UTF-8 directory path.
/// The host owns the string and may release it immediately after this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn luma_create_desktop(root: *const std::ffi::c_char) -> u32 {
    let path = if root.is_null() {
        None
    } else {
        unsafe { std::ffi::CStr::from_ptr(root) }
            .to_str()
            .ok()
            .filter(|s| !s.is_empty())
            .map(|s| std::path::PathBuf::from(s).join("LumaDesktop"))
    };
    create(Edition::Desktop(Box::new(shell::Desktop::new(path))))
}

fn create(edition: Edition) -> u32 {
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
    let mut app = App::default();
    app.edition = edition;
    registry.audio.insert(id, app.demos.music.output.clone());
    registry.views.insert(
        id,
        Arc::new(Mutex::new(View {
            surface: MobileSurface::new(ctx),
            app,
        })),
    );
    id
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_destroy(id: u32) {
    if let Ok(mut registry) = VIEWS.lock() {
        registry.views.remove(&id);
        registry.audio.remove(&id);
    }
}

fn audio(id: u32) -> Option<Arc<Mutex<music::Output>>> {
    VIEWS.lock().ok()?.audio.get(&id).cloned()
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_playing(id: u32) -> i32 {
    i32::from(audio(id).is_some_and(|out| out.lock().unwrap().playing))
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_audio_failed(id: u32) {
    if let Some(out) = audio(id) {
        let mut out = out.lock().unwrap();
        out.playing = false;
        out.failed = true;
    }
}

/// # Safety
/// The host must provide exclusive, aligned storage for `count` mono i16 samples.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn luma_audio_read(id: u32, dst: *mut i16, count: usize) {
    if dst.is_null() || count > isize::MAX as usize / 2 {
        return;
    }
    // SAFETY: the native audio backends provide their writable PCM buffer.
    let buf = unsafe { std::slice::from_raw_parts_mut(dst, count) };
    buf.fill(0);
    // Never wait for the UI from a native audio callback.
    let Some(out) = VIEWS
        .try_lock()
        .ok()
        .and_then(|v| v.audio.get(&id).cloned())
    else {
        return;
    };
    if let Ok(mut output) = out.try_lock() {
        output.fill(buf);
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
pub extern "C" fn luma_video_volume(id: u32) -> f32 {
    with_view(id, |v| v.app.demos.video.volume()).unwrap_or(1.)
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_video_fullscreen(id: u32) -> i32 {
    with_view(id, |v| i32::from(v.app.demos.video.fullscreen())).unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_video_left(id: u32) -> f32 {
    with_view(id, |v| v.app.demos.video.player_area().map_or(0., |a| a.x)).unwrap_or(0.)
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_video_top(id: u32) -> f32 {
    with_view(id, |v| v.app.demos.video.player_area().map_or(0., |a| a.y)).unwrap_or(0.)
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_video_bottom(id: u32) -> f32 {
    with_view(id, |v| v.app.demos.video.player_bottom()).unwrap_or(0.)
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_video_status(id: u32, time: f64, duration: f64, state: i32) {
    use luma_video::PlaybackState::*;
    let state = match state {
        1 => Playing,
        2 => Paused,
        3 => Ended,
        4 => Failed,
        _ => return,
    };
    with_view(id, |v| v.app.demos.video.playback(time, duration, state));
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_video_command(id: u32) -> i32 {
    use luma_video::PlayerCommand::*;
    match with_view(id, |v| v.app.demos.video.take_command()).flatten() {
        Some(Play) => -2,
        Some(Pause) => -1,
        Some(Seek(t)) => (1000. * t).round() as i32,
        None => -3,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_close_video(id: u32) -> i32 {
    with_view(id, |v| {
        let map = &mut v.app.demos.video;
        let active = map.expanded();
        if !map.leave_fullscreen() {
            map.close_player();
        }
        i32::from(active)
    })
    .unwrap_or(0)
}

/// # Safety
/// A non-null destination must be writable for capacity bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn luma_take_copy(id: u32, dst: *mut u8, capacity: usize) -> usize {
    if dst.is_null() || capacity < 4096 {
        return 0;
    }
    let Some(text) = with_view(id, |v| v.surface.take_copied_text()).flatten() else {
        return 0;
    };
    if text.len() > capacity {
        return 0;
    }
    // SAFETY: the entire UTF-8 string fits the caller's buffer.
    unsafe { ptr::copy_nonoverlapping(text.as_ptr(), dst, text.len()) };
    text.len()
}

/// # Safety
/// The buffer must contain `length` readable bytes of UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn luma_desktop_commit(id: u32, src: *const u8, length: usize) {
    if src.is_null() || length > 1024 * 1024 {
        return;
    }
    if let Ok(text) = std::str::from_utf8(unsafe { std::slice::from_raw_parts(src, length) }) {
        with_view(id, |v| {
            if let Edition::Desktop(desk) = &mut v.app.edition {
                desk.finish_edit(text)
            }
        });
    }
}

/// # Safety
/// A non-null destination must be writable for capacity bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn luma_take_desktop_intent(
    id: u32,
    dst: *mut std::ffi::c_char,
    capacity: usize,
) -> usize {
    if dst.is_null() || capacity < 4096 {
        return 0;
    }
    let Some(Some(target)) = with_view(id, |view| match &mut view.app.edition {
        Edition::Desktop(desk) => desk.take_intent(),
        _ => None,
    }) else {
        return 0;
    };
    if target.len() >= capacity {
        return 0;
    }
    unsafe {
        ptr::copy_nonoverlapping(target.as_ptr(), dst.cast(), target.len());
        dst.add(target.len()).write(0);
    }
    target.len()
}

/// # Safety
/// A non-null destination must be writable for capacity bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn luma_take_video(
    id: u32,
    dst: *mut std::ffi::c_char,
    capacity: usize,
) -> usize {
    // SAFETY: forwarded buffer and capacity have the same contract.
    unsafe { copy_video_url(id, dst, capacity, false) }
}

/// # Safety
/// A non-null destination must be writable for capacity bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn luma_take_video_backup(
    id: u32,
    dst: *mut std::ffi::c_char,
    capacity: usize,
) -> usize {
    // SAFETY: forwarded buffer and capacity have the same contract.
    unsafe { copy_video_url(id, dst, capacity, true) }
}

unsafe fn copy_video_url(
    id: u32,
    dst: *mut std::ffi::c_char,
    capacity: usize,
    backup: bool,
) -> usize {
    if dst.is_null() || capacity < 4096 {
        return 0;
    }
    let Some(Some(url)) = with_view(id, |v| {
        let map = &mut v.app.demos.video;
        if backup {
            map.take_backup_stream()
        } else {
            map.take_stream()
        }
    }) else {
        return 0;
    };
    if url.len() >= capacity {
        return 0;
    }
    // SAFETY: the validated ASCII URL and terminator fit the host buffer.
    unsafe {
        ptr::copy_nonoverlapping(url.as_ptr(), dst.cast(), url.len());
        dst.add(url.len()).write(0);
    }
    url.len()
}

#[unsafe(no_mangle)]
pub extern "C" fn luma_take_image_request(id: u32) -> i32 {
    with_view(id, |v| match &mut v.app.edition {
        Edition::Desktop(shell) => shell.take_image_request(),
        _ => i32::from(std::mem::take(&mut v.app.request_image)),
    })
    .unwrap_or(0)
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
    fn moments_starts_in_catalog_and_drains_copy_only_once() {
        let id = luma_create_moments();
        assert_ne!(id, 0);
        let frame = || assert!(!luma_render(id, 400, 800, 1.).is_null());
        let tap = |x, y| {
            luma_touch(id, 0, 1, x, y);
            luma_touch(id, 2, 1, x, y);
            frame();
            frame();
        };
        frame();
        tap(200., 69.); // Feedback tab
        tap(200., 248.); // CopyButton
        let mut buffer = [0_u8; 4096];
        // SAFETY: buffer is exclusively borrowed and capacity is its length.
        unsafe {
            assert_eq!(luma_take_copy(id, buffer.as_mut_ptr(), 1), 0);
            let n = luma_take_copy(id, buffer.as_mut_ptr(), buffer.len());
            assert_eq!(&buffer[..n], b"https://github.com/MoonRiverHeart/luma-ui");
            assert_eq!(luma_take_copy(id, buffer.as_mut_ptr(), buffer.len()), 0);
        }
        assert_eq!(luma_playing(id), 0);
        assert_eq!(luma_video_top(id), 0.);
        luma_destroy(id);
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

#[cfg(test)]
mod playback_tests {
    use super::*;
    #[test]
    fn audio_is_driven_by_the_music_tab_and_stops_on_navigation_and_suspend() {
        let id = luma_create();
        // Exercise audio without waiting for the new controls to slide in.
        with_view(id, |view| {
            view.surface.set_motion_mode(luma_ui::MotionMode::Reduced)
        })
        .unwrap();
        let render = || assert!(!luma_render(id, 400, 800, 1.).is_null());
        let tap = |x, y| {
            luma_touch(id, 0, 0, x, y);
            luma_touch(id, 2, 0, x, y);
            render();
            render();
        };
        render();
        let mut pcm = [1_i16; 8192];
        let read = |pcm: &mut [i16]| {
            // SAFETY: the slice remains exclusively borrowed for the complete call.
            unsafe {
                luma_audio_read(id, pcm.as_mut_ptr(), pcm.len());
            }
        };
        read(&mut pcm);
        assert!(pcm.iter().all(|v| *v == 0));
        tap(200., 758.);
        tap(200., 635.);
        assert_eq!(luma_playing(id), 1);
        for _ in 0..4 {
            read(&mut pcm);
            if pcm.iter().any(|v| *v != 0) {
                break;
            }
        }
        assert!(pcm.iter().any(|v| *v != 0));
        tap(50., 758.);
        assert_eq!(luma_playing(id), 0);
        tap(200., 758.);
        tap(200., 635.);
        assert_eq!(luma_playing(id), 1);
        luma_suspend(id);
        assert_eq!(luma_playing(id), 0);
        luma_destroy(id);
        read(&mut pcm);
        assert!(pcm.iter().all(|v| *v == 0));
    }
}

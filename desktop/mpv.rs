//! Minimal libmpv client/render API. A single worker owns the handle, performs
//! all FFI calls, and publishes only the most recent decoded frame.
use libloading::Library;
use luma_ui::Pixmap;
use luma_video::{PlaybackState, PlayerCommand};
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    ptr,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};
type Handle = *mut c_void;
#[repr(C)]
struct Param {
    kind: c_int,
    data: Handle,
}
#[repr(C)]
#[derive(Default)]
struct FrameInfo {
    flags: u64,
    target_time: i64,
}
impl Param {
    fn end() -> Self {
        Self {
            kind: 0,
            data: ptr::null_mut(),
        }
    }
}
type Result<T> = std::result::Result<T, &'static str>;
const LIBRARY: &str = "请安装 libmpv 2 播放组件";
const ERROR: &str = "无法播放该视频，请检查网络和解码器";
struct Api {
    create: unsafe extern "C" fn() -> Handle,
    initialize: unsafe extern "C" fn(Handle) -> c_int,
    terminate: unsafe extern "C" fn(Handle),
    option: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    command: unsafe extern "C" fn(Handle, u64, *const *const c_char) -> c_int,
    get: unsafe extern "C" fn(Handle, *const c_char, c_int, Handle) -> c_int,
    create_context: unsafe extern "C" fn(*mut Handle, Handle, *mut Param) -> c_int,
    free_context: unsafe extern "C" fn(Handle),
    update: unsafe extern "C" fn(Handle) -> u64,
    get_info: unsafe extern "C" fn(Handle, Param) -> c_int,
    render: unsafe extern "C" fn(Handle, *mut Param) -> c_int,
    _library: Library,
}
impl Api {
    fn load() -> Option<Self> {
        #[cfg(target_os = "windows")]
        let paths = {
            let dir = std::env::current_exe().ok()?.parent()?.to_owned();
            [dir.join("libmpv-2.dll"), dir.join("mpv-2.dll")]
        };
        #[cfg(target_os = "macos")]
        let paths = [
            "/opt/homebrew/lib/libmpv.2.dylib",
            "/usr/local/lib/libmpv.2.dylib",
            "libmpv.2.dylib",
        ];
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        let paths = ["libmpv.so.2"];
        // SAFETY: these are API v2's exported C signatures from mpv/client.h
        // and mpv/render.h. The library stays loaded for the lifetime of Api.
        unsafe {
            let lib = paths.into_iter().find_map(|p| Library::new(p).ok())?;
            Some(Self {
                create: *lib.get(b"mpv_create").ok()?,
                initialize: *lib.get(b"mpv_initialize").ok()?,
                terminate: *lib.get(b"mpv_terminate_destroy").ok()?,
                option: *lib.get(b"mpv_set_option_string").ok()?,
                command: *lib.get(b"mpv_command_async").ok()?,
                get: *lib.get(b"mpv_get_property").ok()?,
                create_context: *lib.get(b"mpv_render_context_create").ok()?,
                free_context: *lib.get(b"mpv_render_context_free").ok()?,
                render: *lib.get(b"mpv_render_context_render").ok()?,
                update: *lib.get(b"mpv_render_context_update").ok()?,
                get_info: *lib.get(b"mpv_render_context_get_info").ok()?,
                _library: lib,
            })
        }
    }
}
struct Player {
    api: Api,
    handle: Handle,
    render: Handle,
}
impl Drop for Player {
    fn drop(&mut self) {
        // SAFETY: each live native pointer is owned exactly once by this worker.
        unsafe {
            if !self.render.is_null() {
                (self.api.free_context)(self.render);
            }
            (self.api.terminate)(self.handle);
        }
    }
}
impl Player {
    fn open(url: &str) -> Result<Self> {
        // The worker owns the library until Drop has destroyed both the
        // render context and the last client handle.
        let api = Api::load().ok_or(LIBRARY)?;
        // SAFETY: an initialized session retains its own context and handle.
        // All option strings and the terminated parameter array live through the calls.
        unsafe {
            let handle = (api.create)();
            if handle.is_null() {
                return Err(ERROR);
            }
            let mut me = Self {
                api,
                handle,
                render: ptr::null_mut(),
            };
            for (name, value) in [
                (c"config", c"no"),
                (c"load-scripts", c"no"),
                (c"ytdl", c"no"),
                (c"vo", c"libmpv"),
                (c"keep-open", c"yes"),
                (c"audio-display", c"no"),
                (c"sub-auto", c"no"),
                (c"audio-file-auto", c"no"),
                (c"vd-lavc-threads", c"2"),
                (c"demuxer-max-bytes", c"6MiB"),
                (c"demuxer-max-back-bytes", c"1MiB"),
                (c"referrer", c"https://www.bilibili.com/"),
                (c"user-agent", c"Mozilla/5.0 LumaUI"),
                (c"network-timeout", c"12"),
            ] {
                if (me.api.option)(handle, name.as_ptr(), value.as_ptr()) < 0 {
                    return Err(ERROR);
                }
            }
            if (me.api.initialize)(handle) < 0 {
                return Err(ERROR);
            }
            let mut params = [
                Param {
                    kind: 1,
                    data: c"sw".as_ptr().cast_mut().cast(),
                },
                Param::end(),
            ];
            if (me.api.create_context)(&mut me.render, handle, params.as_mut_ptr()) < 0 {
                return Err(ERROR);
            }
            me.command(&["loadfile", url, "replace"])?;
            Ok(me)
        }
    }
    fn command(&self, args: &[&str]) -> Result<()> {
        let values = args
            .iter()
            .map(|s| CString::new(*s))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|_| ERROR)?;
        let mut ptrs: Vec<_> = values.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(ptr::null());
        // SAFETY: mpv copies this null-terminated argv before returning.
        if unsafe { (self.api.command)(self.handle, 0, ptrs.as_ptr()) } < 0 {
            Err(ERROR)
        } else {
            Ok(())
        }
    }
    fn flag(&self, name: &CStr) -> bool {
        let mut n: c_int = 0;
        // SAFETY: MPV_FORMAT_FLAG uses a C int output.
        unsafe {
            (self.api.get)(self.handle, name.as_ptr(), 3, ptr::from_mut(&mut n).cast()) >= 0
                && n != 0
        }
    }
    fn seconds(&self, name: &CStr) -> Option<f64> {
        let mut d = 0f64;
        // SAFETY: MPV_FORMAT_DOUBLE uses an f64 output.
        (unsafe { (self.api.get)(self.handle, name.as_ptr(), 5, ptr::from_mut(&mut d).cast()) }
            >= 0
            && d.is_finite())
        .then_some(d)
    }
    fn frame_queued(&self) -> bool {
        // mpv can request a surface clear before the first decoded frame.
        // Neither an update notification nor a playback timestamp suffices.
        const NEXT_FRAME_INFO: c_int = 11;
        const PRESENT: u64 = 1;
        const REDRAW: u64 = 2;
        let mut info = FrameInfo::default();
        let param = Param {
            kind: NEXT_FRAME_INFO,
            data: ptr::from_mut(&mut info).cast(),
        };
        // SAFETY: mpv_render_frame_info is written synchronously on the
        // render thread, while the context and output remain alive.
        let result = unsafe { (self.api.get_info)(self.render, param) };
        result >= 0 && info.flags & (PRESENT | REDRAW) == PRESENT
    }
    fn paint(&self, img: &mut Pixmap) -> Result<()> {
        let mut size = [img.width() as c_int, img.height() as c_int];
        let mut stride = img.width() as usize * 4;
        let mut params = [
            Param {
                kind: 17,
                data: size.as_mut_ptr().cast(),
            },
            Param {
                kind: 18,
                data: c"rgb0".as_ptr().cast_mut().cast(),
            },
            Param {
                kind: 19,
                data: ptr::from_mut(&mut stride).cast(),
            },
            Param {
                kind: 20,
                data: img.data_mut().as_mut_ptr().cast(),
            },
            Param::end(),
        ];
        // SAFETY: the SW renderer synchronously fills height * stride bytes.
        if unsafe { (self.api.render)(self.render, params.as_mut_ptr()) } < 0 {
            return Err(ERROR);
        }
        for pixel in img.data_mut().as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
        Ok(())
    }
}

#[derive(Default)]
struct Output {
    pending: Option<Pixmap>,
    dirty: bool,
    stamp: Option<(f64, f64, PlaybackState)>,
    error: Option<&'static str>,
}
pub struct Decoder {
    output: Arc<Mutex<Output>>,
    tx: mpsc::Sender<Message>,
    pub frame: Option<Pixmap>,
    size: [u32; 2],
}
enum Message {
    Resize([u32; 2]),
    Volume(f32),
    Action(PlayerCommand),
}
impl Decoder {
    pub fn start(url: String, size: [u32; 2]) -> Self {
        let (tx, rx) = mpsc::channel();
        let output = Arc::new(Mutex::new(Output::default()));
        let queue = output.clone();
        thread::spawn(move || {
            trim_free_pages();
            if let Err(e) = decode(&url, size, rx, &queue) {
                queue.lock().unwrap().error = Some(e);
            }
            drop(queue);
            trim_free_pages();
        });
        Self {
            output,
            tx,
            frame: None,
            size,
        }
    }
    pub fn sync(&mut self, map: &mut luma_video::VideoMap, size: [u32; 2]) {
        let (stamp, error) = self.poll(size, false);
        if let Some((p, d, state)) = stamp {
            map.playback(p, d, state)
        }
        if let Some(error) = error {
            map.playback_error(error)
        }
    }
    pub fn poll(
        &mut self,
        size: [u32; 2],
        audio: bool,
    ) -> (Option<(f64, f64, PlaybackState)>, Option<&'static str>) {
        if self.size != size {
            self.size = size;
            let _ = self.tx.send(Message::Resize(size));
        }
        let mut out = self.output.lock().unwrap();
        if std::mem::take(&mut out.dirty) {
            std::mem::swap(&mut self.frame, &mut out.pending);
        }
        // The worker can already be reusing the first pending buffer.
        // Keep the poster until sync has acquired an actual front buffer.
        let stamp = if audio || self.frame.is_some() {
            out.stamp.take()
        } else {
            None
        };
        (stamp, out.error.take())
    }
    pub fn set_volume(&self, volume: f32) {
        let _ = self.tx.send(Message::Volume(volume));
    }
    pub fn command(&self, cmd: PlayerCommand) {
        let _ = self.tx.send(Message::Action(cmd));
    }
}
fn decode(
    url: &str,
    mut size: [u32; 2],
    rx: mpsc::Receiver<Message>,
    output: &Mutex<Output>,
) -> Result<()> {
    let audio = std::path::Path::new(url)
        .extension()
        .and_then(|v| v.to_str())
        .is_some_and(|ext| {
            ["mp3", "flac", "m4a", "wav", "ogg"]
                .iter()
                .any(|a| a.eq_ignore_ascii_case(ext))
        });
    let p = Player::open(url)?;
    let start = Instant::now();
    let mut last = None;
    let mut redraw = true;
    let mut decoded = false;
    let mut delay = Duration::ZERO;
    loop {
        match rx.recv_timeout(delay) {
            Ok(Message::Resize(s)) => {
                size = s;
                redraw = true;
            }
            Ok(Message::Volume(v)) => {
                p.command(&["set", "volume", &(v * 100.).round().to_string()])?
            }
            Ok(Message::Action(action)) => match action {
                PlayerCommand::Play => {
                    if p.flag(c"eof-reached") {
                        p.command(&["seek", "0", "absolute"])?;
                    }
                    p.command(&["set", "pause", "no"])?;
                }
                PlayerCommand::Pause => p.command(&["set", "pause", "yes"])?,
                PlayerCommand::Seek(t) => p.command(&["seek", &t.to_string(), "absolute+exact"])?,
            },
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
        }
        // SAFETY: this thread exclusively owns the live render context.
        let changed = unsafe { (p.api.update)(p.render) } & 1 != 0;
        if !audio && (changed || (redraw && p.seconds(c"time-pos").is_some())) {
            let [w, h] = size;
            // Recycle the unpresented buffer. The UI owns only the front
            // buffer and never waits for the decoder to paint the back one.
            let spare = {
                let mut out = output.lock().unwrap();
                out.dirty = false;
                out.pending.take()
            };
            let mut image = spare
                .filter(|img: &Pixmap| img.width() == w && img.height() == h)
                .or_else(|| Pixmap::new(w, h))
                .ok_or(ERROR)?;
            decoded = decoded || p.frame_queued();
            p.paint(&mut image)?;
            if decoded && p.seconds(c"time-pos").is_some() {
                let mut out = output.lock().unwrap();
                out.pending = Some(image);
                out.dirty = true;
                redraw = false;
            } else {
                output.lock().unwrap().pending = Some(image);
            }
        }
        let paused = p.flag(c"pause");
        if (audio || !redraw)
            && let Some(time) = p.seconds(c"time-pos")
        {
            let duration = p.seconds(c"duration").unwrap_or(0.);
            let state = if p.flag(c"eof-reached") {
                PlaybackState::Ended
            } else if paused {
                PlaybackState::Paused
            } else {
                PlaybackState::Playing
            };
            let stamp = (time, duration, state);
            if last != Some(stamp) {
                output.lock().unwrap().stamp = Some(stamp);
                last = Some(stamp);
            }
        }
        if last.is_none() && start.elapsed().as_secs() > 18 {
            return Err(ERROR);
        }
        delay = Duration::from_millis(if paused {
            42
        } else if audio {
            65
        } else if last.is_none() {
            24
        } else {
            9
        });
    }
}

// glibc keeps freed pages in per-thread arenas after FFmpeg exits.
// Return those pages only on player teardown, never in the render loop.
pub(super) fn trim_free_pages() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // SAFETY: glibc synchronizes the arenas and releases only unused pages.
        unsafe {
            libc::malloc_trim(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timestamp_waits_for_a_presentable_frame() {
        let (tx, _) = mpsc::channel();
        let mut decoder = Decoder {
            output: Default::default(),
            tx,
            frame: None,
            size: [40, 32],
        };
        let mut map = luma_video::VideoMap::default();
        decoder.output.lock().unwrap().stamp = Some((0., 6., PlaybackState::Playing));
        decoder.sync(&mut map, [40, 32]);
        {
            let mut output = decoder.output.lock().unwrap();
            assert!(output.stamp.is_some());
            output.pending = Pixmap::new(40, 32);
            output.dirty = true;
        }
        decoder.sync(&mut map, [40, 32]);
        assert!(decoder.frame.is_some());
        assert!(decoder.output.lock().unwrap().stamp.is_none());
    }

    #[test]
    #[ignore = "requires libmpv and LUMA_TEST_VIDEO pointing at a local test clip longer than 3s"]
    fn native_decode_pause_and_seek() {
        let path = std::fs::canonicalize(std::env::var("LUMA_TEST_VIDEO").unwrap()).unwrap();
        let player = Decoder::start(path.to_str().unwrap().to_owned(), [640, 360]);
        let wait = |test: fn(f64, PlaybackState) -> bool| {
            let start = Instant::now();
            let mut last = None;
            while start.elapsed() < Duration::from_secs(6) {
                thread::sleep(Duration::from_millis(35));
                let mut out = player.output.lock().unwrap();
                assert!(out.error.is_none(), "{:?}", out.error);
                // As in Decoder::sync, a timestamp may arrive while the
                // worker owns the back buffer. Wait for publication.
                if !out.dirty {
                    continue;
                }
                if let Some((p, d, s)) = out.stamp.take() {
                    last = Some((p, d, s));
                    if test(p, s) {
                        let bytes = out.pending.as_ref().expect("published frame").data();
                        println!("native {s:?} {p:.2} / {d:.2}");
                        return bytes
                            .iter()
                            .step_by(97)
                            .fold(0_u64, |v, n| v.wrapping_mul(31) + *n as u64);
                    }
                }
            }
            panic!("native video stalled: {last:?}")
        };
        let early = wait(|p, s| p > 0.25 && s == PlaybackState::Playing);
        player.command(PlayerCommand::Pause);
        wait(|_, s| s == PlaybackState::Paused);
        player.command(PlayerCommand::Seek(2.5));
        wait(|p, s| p > 2.3 && s == PlaybackState::Paused);
        player.command(PlayerCommand::Play);
        let late = wait(|p, s| p > 2.8 && s == PlaybackState::Playing);
        assert_ne!(early, late);
    }
}

use super::*;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Date {
    pub y: i32,
    pub m: i32,
    pub d: i32,
    pub h: i32,
    pub min: i32,
    pub sec: i32,
}
impl Date {
    pub fn now() -> Self {
        #[cfg(unix)]
        {
            let mut local = std::mem::MaybeUninit::uninit();
            // SAFETY: localtime_r initializes caller-owned storage on success.
            unsafe {
                let t = libc::time(std::ptr::null_mut());
                if !libc::localtime_r(&t, local.as_mut_ptr()).is_null() {
                    let dt = local.assume_init();
                    return Self {
                        y: dt.tm_year + 1900,
                        m: dt.tm_mon + 1,
                        d: dt.tm_mday,
                        h: dt.tm_hour,
                        min: dt.tm_min,
                        sec: dt.tm_sec,
                    };
                }
            }
        }
        #[cfg(windows)]
        {
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn GetLocalTime(time: *mut [u16; 8]);
            }
            let mut values = [0u16; 8];
            // SAFETY: SYSTEMTIME has eight consecutive WORD fields.
            unsafe {
                GetLocalTime(&mut values);
            }
            let [y, m, _, d, h, min, sec, _] = values.map(i32::from);
            Self {
                y,
                m,
                d,
                h,
                min,
                sec,
            }
        }
        #[cfg(not(windows))]
        Self {
            y: 1970,
            m: 1,
            d: 1,
            ..Self::default()
        }
    }
    pub fn time(self) -> String {
        format!("{:02}:{:02}", self.h, self.min)
    }
    pub fn month(self, n: i32) -> Self {
        let k = self.m - 1 + n;
        Self {
            y: self.y + k.div_euclid(12),
            m: k.rem_euclid(12) + 1,
            d: 1,
            ..self
        }
    }
    pub fn days(self) -> i32 {
        let leap = self.y % 4 == 0 && (self.y % 100 != 0 || self.y % 400 == 0);
        match self.m {
            2 => 28 + i32::from(leap),
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }
    pub fn weekday(self) -> i32 {
        let y = self.y - i32::from(self.m < 3);
        (y + y / 4 - y / 100
            + y / 400
            + [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][self.m as usize - 1]
            + self.d
            + 6)
        .rem_euclid(7)
    }
    pub fn label(self) -> String {
        format!(
            "{}月{}日  星期{}",
            self.m,
            self.d,
            WEEK[self.weekday() as usize]
        )
    }
}
pub const WEEK: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
pub enum Kind {
    Note,
    Photo,
    Task,
    Contact,
    Journal,
    Mail,
    Message,
}
impl Kind {
    pub fn app(self) -> App {
        match self {
            Self::Photo => App::Photos,
            Self::Task => App::Tasks,
            Self::Contact => App::Contacts,
            Self::Journal => App::Journal,
            Self::Mail => App::Mail,
            Self::Message => App::Messages,
            Self::Note => App::Notes,
        }
    }
}
#[derive(Serialize, Deserialize)]
pub struct Item {
    pub id: u64,
    pub kind: Kind,
    pub text: String,
    pub deleted: bool,
    pub done: bool,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Data {
    next: u64,
    pub items: Vec<Item>,
    pub dark: bool,
    pub reduce: bool,
    pub solid: bool,
    pub wall: u64,
    pub night: bool,
}
impl Data {
    pub fn add(&mut self, kind: Kind, text: String) -> u64 {
        self.next += 1;
        self.items.push(Item {
            id: self.next,
            kind,
            text,
            deleted: false,
            done: false,
        });
        self.next
    }
    pub fn item(&self, id: u64) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }
}
#[derive(Clone, Copy, PartialEq)]
struct Backdrop {
    width: u32,
    height: u32,
    source: u64,
    night: bool,
    uv: Rect,
}

// A fixed focal point in the original photo stays at the same fractional
// screen position. Never rescale a previous crop or swap filters on release.
pub(super) fn crop(aspect: f32, source: f32, zoom: f32) -> Rect {
    let w = (aspect / source).min(1.) / zoom;
    let h = (source / aspect).min(1.) / zoom;
    r((1. - w) * 0.66, (1. - h) * 0.46, w, h)
}
type PlayerPicker = fn(bool) -> Option<Box<dyn Player>>;
pub struct Store {
    pub origin: Option<Rect>,
    dir: Option<PathBuf>,
    pub data: Data,
    pub dirty: bool,
    pub message: String,
    pub image_request: i32,
    pub intent: Option<String>,
    pub player: Option<PlayerPicker>,
    photos: Vec<(u64, Pixmap)>,
    wall: Option<(Backdrop, Pixmap)>,
}
impl Store {
    pub fn new(dir: Option<PathBuf>) -> Self {
        let mut store = Self {
            dir,
            data: Data::default(),
            dirty: false,
            message: String::new(),
            image_request: 0,
            origin: None,
            intent: None,
            player: None,
            photos: Vec::new(),
            wall: None,
        };
        if let Some(root) = &store.dir {
            let index = root.join("desktop.json");
            if index.exists() {
                match fs::read(index)
                    .ok()
                    .and_then(|buf| serde_json::from_slice(&buf).ok())
                {
                    Some(data) => {
                        store.data = data;
                        return store;
                    }
                    None => {
                        store.message = "资料库读取失败，已进入临时会话".into();
                        store.dir = None
                    }
                }
            }
        }
        store.data.add(Kind::Note,"欢迎使用 Luma Desktop\n\n从启动台打开应用，每次打开都会创建一个独立窗口。\n\n拖动标题栏移动窗口，拖到边缘贴靠。点分屏键再选另一款应用，拖中间的把手改变比例。\n\n从文件导入照片，或用画板创作一幅壁纸。".into());
        store.data.add(Kind::Task, "用画板画一张新壁纸".into());
        store
    }
    pub fn save(&mut self) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        if self.write().is_err() {
            self.message = "无法写入本地资料，请检查存储空间".into()
        }
    }
    fn write(&self) -> io::Result<()> {
        if let Some(root) = &self.dir {
            fs::create_dir_all(root)?;
            let tmp = root.join("desktop.tmp");
            fs::write(&tmp, serde_json::to_vec(&self.data)?)?;
            fs::rename(tmp, root.join("desktop.json"))?;
        }
        Ok(())
    }
    pub fn add_photo(&mut self, p: Pixmap) -> Option<u64> {
        let id = self.data.next + 1;
        if let Some(dir) = &self.dir
            && (fs::create_dir_all(dir).is_err()
                || p.save_png(dir.join(format!("{id}.png"))).is_err())
        {
            self.message = "图像保存失败".into();
            return None;
        }
        self.data.add(Kind::Photo, format!("图像 {id:04}.png"));
        self.cache_photo(id, p);
        self.dirty = true;
        self.message = "已存入图库".into();
        Some(id)
    }
    // A pair of galleries can show distinct images without decoding
    // them again on every pointer move. Evict non-visible images first.
    fn cache_photo(&mut self, id: u64, p: Pixmap) {
        if self.photos.len() >= 3 {
            let victim = self
                .photos
                .iter()
                .position(|v| v.0 != self.data.wall)
                .unwrap_or(0);
            self.photos.remove(victim);
        }
        self.photos.push((id, p))
    }
    pub fn photo(&mut self, id: u64) -> Option<&Pixmap> {
        if let Some(i) = self.photos.iter().position(|v| v.0 == id) {
            self.photos[i..].rotate_left(1);
        } else {
            let img = if id == 0 {
                let raw = image::load_from_memory(include_bytes!("assets/dawn.jpg"))
                    .ok()?
                    .to_rgba8();
                let size = tiny_skia::IntSize::from_wh(raw.width(), raw.height())?;
                Pixmap::from_vec(raw.into_raw(), size)?
            } else {
                Pixmap::load_png(self.dir.as_ref()?.join(format!("{id}.png"))).ok()?
            };
            self.cache_photo(id, img);
        }
        self.photos.last().map(|v| &v.1)
    }
    pub fn cache_bytes(&self) -> usize {
        self.wall.as_ref().map_or(0, |v| v.1.data().len())
            + self.photos.iter().map(|v| v.1.data().len()).sum::<usize>()
    }
    pub fn trim_photos(&mut self) {
        if self.dir.is_some() {
            self.photos.retain(|p| p.0 == self.data.wall);
        }
    }
    pub fn release(&mut self) {
        self.wall = None;
        self.photos.clear();
    }
    pub fn background(&mut self, ui: &mut Ui, zoom: f32) {
        let b = ui.bounds();
        let s = ui.paint.scale().min((3_000_000. / (b.w * b.h)).sqrt());
        let width = (b.w * s).round().max(1.) as u32;
        let height = (b.h * s).round().max(1.) as u32;
        let (source, night) = (self.data.wall, self.data.night);
        let Some(img) = self.photo(source) else {
            self.data.wall = 0;
            self.dirty = true;
            ui.request_redraw();
            return;
        };
        let aspect = img.width() as f32 / img.height() as f32;
        // Ease the entire field of view, including a single-event maximize.
        let goal = crop(
            b.w / b.h,
            aspect,
            zoom * (1. + 0.085 * (b.w / 1920.).min(1.)),
        );
        let uv = ui.animate_crop("wallpaper.camera", goal);
        let key = Backdrop {
            width,
            height,
            source,
            night,
            uv,
        };
        if self.wall.as_ref().is_none_or(|(old, _)| *old != key) {
            let mut out = self
                .wall
                .take()
                .filter(|(_, img)| img.width() == width && img.height() == height)
                .map(|(_, img)| img)
                .unwrap_or_else(|| Pixmap::new(width, height).unwrap());
            let img = self.photo(source).unwrap();
            ui.paint.layer(&mut out, 1., |p| {
                p.image_region(p.bounds(), img, uv);
                if night {
                    p.tint(p.bounds(), 0., 0x0b1531, 137)
                }
            });
            self.wall = Some((key, out));
        }
        ui.paint.background(&self.wall.as_ref().unwrap().1);
    }
}

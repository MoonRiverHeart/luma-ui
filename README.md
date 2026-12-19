# Luma UI

[![Build and release](https://github.com/MoonRiverHeart/luma-ui/actions/workflows/ci.yml/badge.svg)](https://github.com/MoonRiverHeart/luma-ui/actions/workflows/ci.yml) · [下载最新版本](https://github.com/MoonRiverHeart/luma-ui/releases/latest)

用 Rust 写的轻量即时模式 UI。桌面窗口和移动端视图共用一套控件、布局和绘制代码。状态保存在普通 Rust 变量里，控件接收可变引用，按钮在触发时返回 `true`。

![Luma UI 浅色预览](docs/preview.png)

[查看深色预览](docs/dark.png) · [最小示例](examples/counter.rs) · [桌面示例](demo/main.rs) · [百万星表压测](docs/atlas.md) · [RGBA 预览](#在视口中预览-rgba-颜色) · [Luma Agent](harness/README.md) · [移动端接入](mobile/README.md) · [版本记录](CHANGELOG.md)

**按 F6 切换 Paper / Classic** · [风格接口与自定义示例](#切换风格) · [下载最新版](https://github.com/MoonRiverHeart/luma-ui/releases/latest)

## Luma Agent

![Luma Agent 任务模式](docs/agent-harness.png)

```sh
cargo run --locked --release --features agent-harness --bin agent-harness
```

先点「项目概览」再点「运行」，无需密钥即可查看当前工作区。也可以选用已登录的 Codex CLI，或勾选 OpenAI、Gemini 和 DeepSeek 组成团队。在「模型配置」为各个模型设置身份和工作要求。组长按身份拆分任务，成员交接成果、互相审查并修订，最后由组长验收。勾选「先看分工」可以在成员执行前检查计划。点击「团队看板」查看分工、审查意见与成果。

「任务模式」每次独立执行。「长对话」按会话保存 Markdown 上下文和本地记录。打开「上下文文档」可以添加固定要点、修改自动摘要，重启后从「最近会话」继续。[模型配置、数据范围与操作说明](harness/README.md)

## 百万星表与 200 FPS 压测

[Atlas](docs/atlas.md) 在内存中加载 100 万条模拟恒星记录，支持星表、图集、树形目录、拖动取色和属性编辑。点击「逐项压测」回放 24 项交互，查看各项的平均与最低 FPS、P95、P99、最慢帧和超过 5 毫秒的帧数。

```sh
cargo run --locked --release --example atlas
cargo run --locked --release --example atlas -- --bench --check > render.csv
cargo run --locked --release --example atlas -- --window-bench --check > window.csv
```

`--bench` 计时至 CPU 绘制完成，`--window-bench` 测量相邻两次窗口提交的间隔。`--check` 要求每个正式样本都在 5 毫秒内完成。物理显示帧率还受屏幕刷新率与合成器限制。[测量方法与结果](docs/atlas.md)

## 可组合的工作台

[工作台示例](examples/workbench.rs)把场景树、分栏、标签和属性检查器组合起来。选中天体后，可以改名、移动、调整半径，用 RGBA 拾色器修改材质和透明度。拖动分栏改变工作区宽度，切换画幅后仍可在视口中点选天体。

![Luma 工作台](docs/workbench.png)

```sh
cargo run --locked --release --example workbench
cargo run --locked --features snapshot --example workbench -- --snapshot workbench.png
```

| 模块 | 即时模式入口 | 自绘宿主可直接使用的行为 |
| --- | --- | --- |
| [tree](src/tree.rs) | `Ui::tree` | 用稳定键管理层级、展开和标记，按可见顺序取范围，布局时仅生成视口内的行 |
| [dock](src/dock.rs) | `Ui::dock_split`、`Ui::dock_tabs` | 分栏约束、拖拽捕获、窄栏翻页、重排和跨标签组移动，内容按 ID 由应用持有 |
| [grid](src/grid.rs) | `Grid::visible`、`Grid::hit` | 按视口布局素材格子，滚动后绘制和指针命中共用坐标 |
| [workspace](src/workspace.rs) | `Fold::apply` | 分开保存展开比例与折叠状态，计算投放目标和浮窗边界 |
| [inspector](src/inspector.rs) | `Ui::property`、`Ui::inspector`、`Ui::inspector_section`、`Ui::empty_selection` | 字段分组、自适应分量布局、空状态和只读策略，编辑草稿通过校验后再提交 |
| [color_picker](src/color_picker.rs) | `Ui::rgba_picker` | 四通道滑轨、透明度棋盘预览、十六进制输入校验和 HSV 转换 |
| [viewport](src/viewport.rs) | `Ui::viewport`、`Ui::image_viewport` | 留边、裁剪、物理像素尺寸与屏幕点到源图 UV 的双向映射 |

这些模块可以关闭默认功能使用。应用负责模型的生命周期和业务操作，例如将一次有效的属性变更写入撤销栈。跨标签组移动时请为每个内容页提供唯一、稳定的键。标签栏空间不足时会显示翻页箭头，键盘和代码选择也会自动显示对应页面。宿主可设置逻辑宽度 `Tabs::min_width` 并用 `visible_range` 获取当前显示的标签索引。设为 0 可禁用翻页。分栏、树和绘制接口都使用逻辑坐标，宿主在输入与绘制边界处理缩放。

### 在自绘宿主中排版文字

[FontStack](src/font_stack.rs) 管理主字体、后备字体和字形栅格化。默认输出单通道遮罩，启用 `color-glyphs` 还可以读取彩色字形。宿主负责图集打包和纹理上传。

实现 [FontMetrics](src/typography.rs) 后，将文字、度量和 `LayoutOptions` 交给 `TextLayout`。测量、换行、对齐、选区和光标命中共用同一组字素边界。光标使用字素索引，每个字素另有原文的 UTF-8 字节范围。当前实现逐字符取字形，复杂文字塑形和双向排版尚未覆盖。

频繁出现的短标签可以通过 [TextCache](src/text_cache.rs) 复用布局。构造时指定容量，超过 256 字节的文本直接排版。字体、度量或图集坐标改变时调用 `clear()`。用法见[无窗口测试](tests/typography.rs)。

### 在视口中预览 RGBA 颜色

打开[发布页](https://github.com/MoonRiverHeart/luma-ui/releases/latest)，解压桌面包后运行 `rgba`，Windows 下运行 `rgba.exe`。在手机示例首页点 **RGBA**，点 **风景** 返回。也可以从源码运行[桌面入口](demo/rgba/main.rs)和[跨平台界面](demo/rgba/preview.rs)。

~~~sh
cargo run --locked --release --features screen-picker --bin rgba
# 无窗口时将第一帧保存为 PNG
cargo run --locked --release --features screen-picker --bin rgba -- --snapshot rgba.png
~~~

![RGBA 示例，左侧是带标记的 16:9 视口，右侧是四个通道、预设和合成结果](docs/rgba.png)

#### 从其他应用取色

桌面发布包已经开启 `screen-picker`。从源码编译时可按需开启这个功能。不开启时，原来的滑块、HEX 和视口示例仍可使用。

![从左侧 RGBA 调色板拖到另一个进程的风景窗口，在山脊上采样](docs/eyedropper.png)

| 平台 | 操作 |
| --- | --- |
| Windows、macOS、Linux X11 | 按住「拖动取色」，将指针拖到其他窗口，松开左键确认。Esc 或右键取消。macOS 首次使用时可能需要在系统设置中允许屏幕录制，然后重新打开应用。 |
| Linux Wayland | 点击「屏幕取色」，通过[系统截图门户](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Screenshot.html)选择并授权画面。在返回的静态画面上按住拖动、松开确认。Esc 可退出。需要桌面提供截图门户。 |
| Android、iOS、鸿蒙 | 先给目标应用截图。在 Luma 首页点「RGBA」→「图片取色」，选择截图或照片。按住图片拖动，松开确认，点「取消」退出。[手机示例截图](docs/eyedropper-android.png) |

放大镜显示指针附近的 **13 × 13 个像素**，黑白框标出中心像素。下方的 `#B77761FF` 与 `RGBA 183 119 97 255` 表示同一个颜色。桌面像素已合成，A 固定为 255，无法从中反推出源图层的不透明度。导入图片时可读取解码后的 Alpha。超大图片在手机上可能会缩小后再采样。

应用只在用户启动取色时读取屏幕或选择的图片，不上传采样内容。Wayland 门户可能按桌面设置在本地保存截图。受系统保护的窗口可能不提供像素。

在自己的界面中可直接复用[取色控件](src/eyedropper.rs)。`picker` 是保存在帧之间的 `ColorPicker`，只有确认选色后才会更新。

~~~rust
let button = ui.take(32.);
if let Some(color) = ui.eyedropper(button) {
    picker.set_color(color);
}
ui.rgba_picker(&mut picker);
~~~

已有 `Pixmap` 时，`ui.image_eyedropper(area, &image)` 负责等比显示、触摸和放大镜，关闭桌面功能后也能使用。自绘宿主可用 `Magnifier::from_image` 或 `Magnifier::sample` 提供像素，再用 `position` 选择避开边界的位置，调用 `paint` 绘制。

#### 先试三件事

1. **拖动 A 滑块**。拉到最左边只剩棋盘格，拉到最右边只剩纯色。点一枚彩色圆点可更换 RGB，保留当前不透明度。
2. **在桌面输入 `#FF000080`**。画面变成约 50% 不透明的红色。删掉末尾的 `80`，六位颜色会按完全不透明处理。输入不完整时会出现红色下划线，画面保留最近一次有效颜色。
3. **在 Fit 下点击图像左边缘附近，再把窗口拉高**。切换成 Fill 后，标记可能随左侧图像一起被裁掉。切回 Fit，标记就会重新出现。点「重置」恢复初始颜色、居中标记和 Fit 模式。

#### 一种颜色为什么能看到两种色块

RGBA 的前三个通道控制红、绿、蓝，最后一个通道 A 表示**不透明度**。默认色按 `#RRGGBBAA` 排列。每两位十六进制对应一个字节，除以 255 得到滑块使用的数值。

| 通道 | R 红 | G 绿 | B 蓝 | A 不透明度 |
| --- | ---: | ---: | ---: | ---: |
| `#64BEF5CC` | `64` | `BE` | `F5` | `CC` |
| 字节值 | 100 | 190 | 245 | 204 |
| `channels()` 约值 | 0.3922 | 0.7451 | 0.9608 | 0.8 |

`Rgba::parse_hex` 接受六位或八位十六进制，开头的 `#` 可省略。`Rgba::from_packed(0x64BEF5CC)` 可以从整数创建同一颜色。编辑时保留浮点通道，导出时再用 `hex()` 或 `packed()` 量化到字节。需要按色相调色时，可用 `hsva()` 和 `from_hsva()` 互转，色相以度为单位。

棋盘格用两种灰色模拟背景。[`Rgba::over`](src/color_picker.rs) 在每个 sRGB 通道上计算 `round(背景 × (1 − A) + 前景 × A)`。以红色通道为例，白底时是 `255 × 0.2 + 100 × 0.8 = 131`，黑底时是 `100 × 0.8 = 80`。三个通道一起算，分别得到示例中的 **白底 `#83CBF7`** 和 **黑底 `#5098C4`**。两个结果都是不透明的 RGB 色，原始 RGBA 值保持不变。

#### 最小实现

把下面的代码放进已依赖 `luma-ui` 且启用默认桌面功能的项目即可运行。这个版本只保留拾色器、Fit 视口和标记。

```rust
use luma_ui::{Window, color_picker::{ColorPicker, Rgba}, viewport::ScaleMode};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut tint = ColorPicker::new(Rgba::from_packed(0x64BEF5CC));
    let mut mark = [0.5, 0.5];
    Window::new("颜色预览", [420, 460]).run(move |ui| {
        ui.rgba_picker(&mut tint);
        let view = ui.viewport(ui.available(), [16, 9], ScaleMode::Fit, |p, frame| {
            tint.color().preview(p, frame.image);
            if let Some([x, y]) = frame.project(mark) {
                p.circle(x, y, 5., 0xffffff);
                p.circle(x, y, 3., 0x202231);
            }
        });
        if let Some(uv) = view.released {
            mark = uv;
            ui.request_redraw();
        }
    })
}
```

1. **保存状态**。在 `run` 外创建 `ColorPicker` 和 `mark`，由闭包跨帧持有。每帧重新创建会丢失输入草稿和标记。切换被编辑对象时可调用 `set_color`。
2. **先调色再绘制**。`ui.rgba_picker` 占用 162 个逻辑像素的高度，颜色有变化时返回 `true`。`tint.color()` 可立即读取新值。`preview` 将颜色合成到棋盘格上，直接使用 `rgb()` 绘制纯色会丢掉 A。
3. **分配视口**。`ui.available()` 给出剩余矩形。`[16, 9]` 只指定源图宽高比。`frame.area` 是整个容器，`frame.image` 是图像实际显示的部分，二者使用逻辑坐标。`frame.extent` 给出图像占用的物理像素尺寸，可用于分配渲染缓冲。
4. **记录点击**。在图像内按下并松开后，`view.released` 给出原图上的归一化坐标 `[u, v]`。U 向右增大，V 向下增大。原点在左上角，中心是 `[0.5, 0.5]`。在留边、右边界、下边界或图像外松开不会更新标记。
5. **重新定位标记**。`frame.project(mark)` 把原图坐标映射回当前窗口，裁剪范围外返回 `None`。短例子在绘制后才收到松开事件，所以更新标记后要调用 `ui.request_redraw()`。完整示例在收到事件后用 `response.view.project` 绘制标记，同一帧即可显示新位置。

#### 三种缩放模式怎样影响拾取

假设把 16∶9 的源图放在从 `(0, 0)` 开始、大小为 320 × 240 的容器中，屏幕缩放为 1 倍。

| 模式 | 屏幕上看到什么 | 可以拾取的原图范围 |
| --- | --- | --- |
| `Fit` | 图像为 320 × 180，上下各留 30 像素 | 整张图，留边没有 UV |
| `Fill` | 保持比例铺满容器，左右各裁掉 12.5% | U 从 0.125 到 0.875，V 覆盖全高 |
| `Stretch` | 宽高分别拉伸到 320 × 240，方格变成长方形 | 整张图，无留边 |

例如在 Fit 下点击 `(80, 75)`，先扣除顶部的 30 像素，再除以图像尺寸。得到 `U = 80 / 320 = 0.25`、`V = (75 − 30) / 180 = 0.25`。改成 Stretch 后，原图上的同一点会移到屏幕的 `(80, 60)`。保存 UV 就能让标记随图像移动。

自绘时按 `frame.uv` 取源图的可见矩形。完整示例用它裁剪 32 × 18 的棋盘格。若已有位图，调用 `ui.image_viewport(area, &pixels, ScaleMode::Fill)` 即可自动采样。[视口实现](src/viewport.rs) · [坐标映射测试](tests/viewport.rs)

## Android、iOS 和鸿蒙

移动端示例共用 [Rust 界面](mobile/src/app.rs)。背景铺满屏幕，顶部显示系统状态栏，图标颜色随深浅主题切换。控件避开状态栏、刘海和挖孔。顶部可切换风景和 [RGBA 调色板](docs/rgba-android.png)。竖屏时，风景画布随屏幕增高，设置面板靠近底部。横屏时，两者并排显示。下图来自 Android 15 模拟器。

<img src="docs/android.png" alt="竖屏浅色界面" width="22%"> <img src="docs/android-wide.png" alt="横屏深色界面" width="73%">

| 平台 | 入口 | 验证范围 |
| --- | --- | --- |
| Android 7.0+ | [Java View 和 JNI](mobile/android) | 双架构 APK，已在 x86_64 模拟器验证交互和旋转 |
| iOS 15+ | [UIKit 和 SwiftUI](mobile/ios) | 提供未签名 IPA、ARM64 模拟器应用和 Swift Package，未做真机测试 |
| HarmonyOS NEXT | [ArkUI 和 N-API](mobile/harmony) | 提供 DevEco 工程，已用 OpenHarmony API 15 编译未签名 HAP，未上机 |

[构建和嵌入指南](mobile/README.md)包含各平台的工具链、命令和限制。移动端目前演示基础控件，音乐播放器使用桌面音频和文件对话框。

## Luma Music 播放器

![播放器](docs/player.png)

```sh
cargo run --release --features player --bin player
```

启动后按空格试听。六首示范曲由 Rust 读取公版 MIDI 并实时合成，曲谱和封面都随程序打包，离线即可运行。[曲目、版本和封面来源](player/assets/SOURCES.md)

- 点击「添加音乐」可多选文件，也可以把文件拖到窗口，或在运行命令末尾加上 `-- 文件路径`。支持 MP3、FLAC、PCM WAV、Ogg Vorbis 和 AAC 编码的 M4A / MP4。
- 点击曲目直接播放。空格暂停或继续，左右方向键跳转 5 秒。滑块聚焦时方向键微调其值，Tab 聚焦的按钮可用空格或 Enter 激活。
- 拖动进度条定位，点击扬声器静音或取消静音。没有可用时长的文件只显示已播放时间。
- 点击爱心收藏，点「我喜欢」筛选。列表超过 6 首时可滚动或翻页。随机播放保留本轮顺序，上一步会回到上一首。循环按钮可切换列表循环、单曲循环和不循环。
- 播放列表和收藏仅保留在本次运行中。导入曲目按文件名显示，支持 `艺术家 - 曲名` 命名，封面从内置插画中轮换。

`player` 是可选功能，基础框架不会引入音频依赖。Linux 编译播放器需要 pkg-config 和 ALSA 开发包，Fedora 对应 `alsa-lib-devel`，Debian / Ubuntu 对应 `libasound2-dev`。使用系统文件选择器需要桌面文件选择门户或 Zenity。

[界面](player/main.rs) · [本地解码和播放队列](player/audio.rs) · [钢琴合成](player/piano.rs) · [封面与图标](player/art.rs)

## 运行

需要稳定版 Rust 和对应平台的链接器。Linux 桌面支持 Wayland 和 X11，使用系统字体显示中文。缺字时可以安装 Noto Sans CJK SC。Windows 和 macOS 优先匹配微软雅黑和苹方。

```sh
cargo run --release
cargo run --release --example counter
```

在右侧输入标题、切换配色、拖动滑块，左侧画布会同步更新。「随机风景」更换山形和光源高度，「重置」还原画面并保留深浅色偏好。

## 切换风格

默认使用纸墨（Paper）。胶囊按钮、圆形复选框、色板和分段选择共用轮廓规则。桌面标题优先使用系统衬线字体，缺字时回退。移动示例使用内嵌字体。风格和深浅色可以独立选择。

- **桌面**。在任意示例中按 **F6** 切换 Paper 和 [Classic](docs/classic.png)。也可点击组件预览顶部的风格按钮。
- **手机**。在风景首页点顶部的 **Paper** 或 **Classic**。风格随视图保留，旋转屏幕或切换 RGBA 页面时继续生效。重新启动应用后恢复 Paper。

### 定义自己的 Style

[Style](src/style.rs) 由浅色和深色两份 `Theme`、控件圆角、面板圆角与标题字体偏好组成。以下例子从 Paper 派生绿色风格。按钮可以在两种风格间来回切换，深色开关保留自己的状态。

```rust
use luma_ui::{Style, Theme, Window};

const MOSS: Style = Style {
    light: Theme {
        accent: 0x206550, hover: 0x195540, pressed: 0x144633,
        ..Style::PAPER.light
    },
    dark: Theme {
        accent: 0x91d8b6, hover: 0xa1ebca, pressed: 0x79bd9f,
        ..Style::PAPER.dark
    },
    control_radius: Some(12.),
    ..Style::PAPER
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut dark = false;
    Window::new("Style", [360, 220]).with_style(MOSS).run(move |ui| {
        ui.dark_mode(dark);
        ui.heading("Luma UI");
        ui.switch("深色模式", &mut dark);
        if ui.button("切换风格") {
            ui.set_style(if ui.style() == MOSS { Style::PAPER } else { MOSS });
        }
    })
}
```

- `Window::with_style`、`Context::with_style` 指定初始风格。每个窗口或视图独立保存。应用可选用 `Window::with_style_switch()` 启用 F6，默认不占用快捷键。
- `Ui::set_style` 请求下一帧统一切换，避免半帧混色。外部宿主可在绘制前调用 `Context::set_style` 或 `MobileSurface::set_style` 并安排重绘。
- `control_radius` 为 `None` 时使用各控件原本的半径。指定半径时限制在控件短边的一半。自绘按钮用 `Painter::control` 继承当前风格。普通 `rounded` 保留显式半径，图片、图表、取色网格和像素坐标不受影响。
- 自绘后端通过 `ControlPainter::style` 指定形状，并将同一风格的 `style.theme(dark)` 传给绘制函数。`Theme::LIGHT` 和 `Theme::DARK` 保留经典配色。新增框架内置风格可在 `Style::PRESETS` 登记名称和顺序，按钮和 F6 共用该列表。

## 在已有引擎中复用控件

已有窗口、事件循环和渲染器的应用可以用 `default-features = false` 依赖
Luma。实现 [`controls::ControlPainter`](src/controls.rs) 的 `rounded` 和
`line`，即可向自己的画布提交图形。圆形默认使用圆角矩形，也可以覆盖
`circle`。坐标使用逻辑像素，颜色使用 sRGB `0xRRGGBB`。

- `controls::checkbox` 返回标签可用区域，宿主可以继续用自己的字体排版。
- `controls::input_frame` 和 `controls::button_color` 使用宿主传入的主题与交互状态。
- `controls::SliderTrack` 由局部矩形创建。用 `fraction_at` 处理拖动，再用
  `paint` 绘制同一条轨道。宿主决定取值范围、步长和指针捕获。
- `Scrollbars::position` 计算可视区域和偏移，`ScrollTrack::paint` 提交滚动条。
  事件直接驱动的宿主可在应用最后一次移动后用 `cancel` 清除捕获，并重新登记轨道。

[自绘后端测试](tests/controls.rs) 展示了如何在无窗口环境下记录和验证这些命令。
常规 Luma 应用仍使用 `Ui` 的布局、动画、键盘和输入法处理。

## 在自己的应用里使用

在应用的 `Cargo.toml` 中添加本地路径依赖，按实际目录调整路径。

```toml
[dependencies]
luma-ui = { path = "../luma-ui" }
```

```rust
use luma_ui::Window;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut name = String::from("小林");
    let mut count = 0;
    Window::new("你好", [320, 200]).run(move |ui| {
        ui.input(&mut name, "你的名字");
        ui.heading(&format!("你好，{name}"));
        if ui.button(&format!("点击次数  {count}")) {
            count += 1;
        }
    })
}
```

默认从上到下排列。坐标、字号、间距都使用逻辑像素，框架根据窗口缩放比例绘制。

| 用途 | API |
| --- | --- |
| 文字与按钮 | `label`、`heading`、`text`、`button`、`icon_button` |
| 表单 | `input`、`input_line`、`input_multiline`、`checkbox`、`switch`、`slider`、`segmented` |
| 配色 | `rgba_picker`、`eyedropper`、`image_eyedropper`、`color_picker`、`color_picker_with`、`color_swatch`、`parse_hex` |
| 预览与拾取 | `viewport`、`image_viewport`、`Viewport::pick`、`Viewport::project` |
| 列表 | `scroll_list`、`scroll_position`、`StickyList`、`fold_header` |
| 时间线 | `timeline_item`、`timeline_card`、`HoverDelay` |
| 控件动效与窗口边框 | `control_motion`、`set_control_animations`、`window_frame` |
| 布局 | `row`、`panel`、`at`、`take`、`space`、`separator` |
| 自定义控件 | 用 `ui.take(高度)` 预留位置，用 `ui.clickable` 处理点击，用 `ui.paint` 绘制 |
| 风格 | `ui.style()`、`ui.set_style(style)`、`ui.dark_mode(dark)` |
| 主题 | 替换 `ui.theme`，用 `ui.clear(ui.theme.background)` 更新背景 |
| 窗口交互 | `ui.shortcut`、`ui.dropped_files`、`ui.scroll_delta`、`ui.request_redraw_after` |

用 Tab 或 Shift + Tab 切换焦点，Enter 或空格触发按钮，方向键调整滑块。输入框支持输入法预编辑和提交、左右移动、Home、End、删除及 Ctrl / Cmd + A 全选。

`ui.input_line(rect, value, placeholder)` 提供无边框的单行输入。`ui.input_multiline` 支持自动折行、上下移动、光标跟随与 Shift + Enter 换行。两者都返回 `EditResponse`，可读取 `changed`、`focused`、`submitted`。在全选后按 Ctrl / Cmd + C 时，`copied` 通知应用将当前字段值写入剪贴板。启用桌面可选特性 `clipboard` 后，可用 Ctrl / Cmd + V 粘贴，单行输入将换行和制表符转为空格。

在自绘文字区域调用 `ui.text_drag(rect)` 获取按下、拖动和释放位置，覆盖在上面的按钮应在其后注册。启用 `rich-text` 后，用 `rich::Selection::hit` 将横坐标转换为字素边界，用原文的字节偏移保存选区。通过 `highlight` 将其投影到换行后的各行，收到 `ui.shortcut(Key::Copy)` 时再提取原文。[对话选区示例](harness/view/transcript.rs)

## 分组列表和富文本

![纸墨风格的任务时间线和色板](docs/activity.png)

[任务记录示例](examples/activity.rs)把时间线、可拖动滚动条、吸顶分组、关键词高亮和配色盘组合在同一个窗口里。

```sh
cargo run --locked --example activity --features rich-text
```

- 普通窗口直接调用 `ui.scroll_list`，传入首行、总行数和可见行数。自定义窗口可用 `Scrollbars` 优先捕获鼠标拖动。每帧在布局前调用 `begin`，在内容上方调用 `paint`。
- 用 `StickyList` 包装筛选和折叠后的行索引。将 `capacity()` 传给滚动条，绘制 `window()` 返回的可选标题和可见切片。折叠状态由应用按分组 ID 保存。
- `rich-text` 为可选功能，支持关闭默认桌面依赖。用 `rich::ranges` 按显示列换行，保留中文、组合字符和表情的字素边界。每个逻辑行只需匹配一次关键词和正则搜索，所有样式区间都使用原文 UTF-8 字节偏移。
- `RichText::draw` 按基础样式、语法区间、关键词、搜索底色的顺序绘制。可直接填写 `syntax` 并跳过关键词匹配来保留原始格式。跨帧复用 `Mono` 字形缓存，应用通过 `SymbolFont` 补充私用区图标。
- `ui.control_motion` 为自绘控件提供悬停和按下的过渡值，状态按窗口和位置隔离。`ui.window_frame` 在客户区内绘制像素对齐的边框，不占用布局空间。

## 动画和窗口缩放

开关、复选框、分段选择和深浅主题会平滑过渡。按钮的悬停和按下、滑块的悬停都有过渡，滑块位置直接跟随指针。自定义控件可以用 `ui.animate(target, duration)` 插值，首次绘制直接显示目标值，中途反向时从当前位置继续。每帧保持调用顺序稳定。动画完成后停止请求新帧。

桌面窗口默认按当前显示器报告的刷新率请求动画帧，读取失败时使用 16 毫秒。移动端默认由宿主安排下一次屏幕刷新。可以用 `Context::set_frame_interval` 显式调整间隔。使用自定义时钟时，在动画仍需推进的帧调用 `ui.request_animation_frame()`。普通延时任务继续使用 `ui.request_redraw_after(delay)`。

### 怎样确认动画真的在动

运行 `cargo run --release --example motion_probe`，按 60、120、200 Hz 三档请求间隔离屏测量。除滑块拖动持续输入 20 次移动外，每项只注入一次点击或悬停，随后按控件请求的时间重绘，直到空闲。

- `draws` 统计重绘次数，`changed_frames` 统计与前一帧 RGBA 像素不同的次数，包含最初的交互反馈。
- `first_change_ms` 和 `last_change_ms` 表示从输入到第一次和最后一次画面变化的时间。`max_change_gap_ms` 是相邻两次变化之间的最长间隔，只有一次变化时记为 0。
- 如果 `last_change_ms` 很小，`settle_ms` 却很长，说明后续重绘可能没有可见变化。轻微的颜色和位置变化也可能被像素取整抵消。这个测试衡量控件输出，Atlas 压测衡量连续输入时的吞吐量，两者都无法直接测量物理屏幕实际显示的帧数。

### 窗口缩放

- 用 `ui.bounds()` 绘制铺满窗口的背景。用 `ui.content_bounds()` 布置需要跟随最大化和还原过渡的内容。原生窗口外框和最小化效果由操作系统控制。
- 高成本图层可在 `ui.paint.is_resizing()` 为真时通过 `ui.paint.image_fit(rect, &cached)` 复用。连续拖动过程中合并尺寸事件，停止约 100 毫秒后按实际尺寸精绘。大幅跳变的内容过渡持续约 180 毫秒。
- 桌面缩放系数达到 1.75 时，调整尺寸期间临时使用一半的横纵绘制分辨率。触摸或鼠标仍按窗口逻辑坐标命中。过渡结束后恢复原生分辨率。

## 渲染和边界

- `winit` 接收窗口事件，`softbuffer` 提交像素。空闲时事件循环等待，鼠标在普通控件内部移动不会重复触发绘制。
- `tiny-skia` 负责 CPU 矢量绘制，`fontdb` 和 `ab_glyph` 负责系统字体匹配和字形栅格化。框架复用帧缓冲并缓存字形。示例还缓存了山林、天空遮罩和光源。
- 只需要离屏绘制时，可以禁用默认的 `desktop` 特性。创建 `Context` 和 `Pixmap`，通过 `event` 传入事件，调用 `render` 绘制。返回 `true` 表示需要再绘制一帧。
- 桌面入口使用单窗口，移动端通过 `MobileSurface` 嵌入原生视图。焦点按可交互控件的调用顺序识别，动态增删控件时需留意顺序。文本编辑按字素边界移动光标，尚未实现复杂文字塑形。

## GitHub Actions 构建与发布

[工作流](.github/workflows/ci.yml) 对合入 `main` 的提交和目标为 `main` 的拉取请求执行格式检查、Clippy、全功能测试及无桌面依赖测试。发布时并行构建 Linux x86_64、Windows x86_64、macOS arm64、Android、iOS 和鸿蒙。本分支的桌面打包配置包含 `gallery`、`rgba`、`player`、`agent-harness`、`workbench`、`activity`、`counter` 和 `atlas`。

1. **试构建**。在 [Build and release](https://github.com/MoonRiverHeart/luma-ui/actions/workflows/ci.yml) 选择 **Run workflow**，保持 `publish` 关闭。默认构建所有平台。勾选 `mobile_only` 可单独生成移动端应用，从运行页面下载 `build-android`、`build-ios` 和 `build-harmonyos`。
2. **准备版本**。同步两个 Cargo 清单、锁文件、Android、iOS 和鸿蒙的版本号，递增三个移动端的版本代码。在 [CHANGELOG.md](CHANGELOG.md) 添加标题为 `# Luma UI vX.Y.Z` 的版本说明。
3. **发布**。从 `main` 手动运行并勾选 `publish`，全部检查通过后创建对应标签和正式版。也可以直接推送匹配版本的 `vX.Y.Z` 标签触发发布，两种方式任选其一。已有版本不会被覆盖。

发布任务使用 GitHub 内置的短期令牌。其余任务只有仓库读取权限。Android 使用临时测试密钥，iOS 提供模拟器应用、未签名 IPA 和开发包，OpenHarmony 提供未签名 HAP。下载同一版本的十个附件和校验文件后，执行 `sha256sum -c SHA256SUMS` 核对内容。

## 验证

```sh
cargo test --workspace --all-features --all-targets
cargo test --no-default-features
cargo test --release --bin gallery frame_time -- --ignored --nocapture
```

性能测试在预热后分别绘制 100 帧，输出中位数和第 95 百分位耗时。两组场景分别复用整幅风景、逐帧改变光源高度。结果只统计 CPU 离屏绘制，不含窗口呈现、首次加载字体或更换山形。

在没有桌面的环境中也可以用示例生成预览图。

```sh
cargo run --release --features snapshot -- preview.png
cargo run --release --features snapshot -- dark.png --dark
cargo run --release --features player --bin player -- --snapshot player.png
```

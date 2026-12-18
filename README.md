# Luma UI

[![Build and release](https://github.com/MoonRiverHeart/luma-ui/actions/workflows/ci.yml/badge.svg)](https://github.com/MoonRiverHeart/luma-ui/actions/workflows/ci.yml) · [下载最新版本](https://github.com/MoonRiverHeart/luma-ui/releases/latest)

用 Rust 写的轻量即时模式 UI。桌面窗口和移动端视图共用一套控件、布局和绘制代码。状态保存在普通 Rust 变量里，控件接收可变引用，按钮在触发时返回 `true`。

![Luma UI 浅色预览](docs/preview.png)

[查看深色预览](docs/dark.png) · [最小示例](examples/counter.rs) · [桌面示例](demo/main.rs) · [移动端接入](mobile/README.md) · [版本记录](CHANGELOG.md)

## 可组合的工作台

[工作台示例](examples/workbench.rs)把场景树、分栏、标签和属性检查器组合起来。选中天体后，可以改名、移动、调整半径、切换材质，也可以拖动分栏或在场景和线框之间切换。

![Luma 工作台](docs/workbench.png)

```sh
cargo run --locked --release --example workbench
cargo run --locked --features snapshot --example workbench -- --snapshot workbench.png
```

| 模块 | 即时模式入口 | 自绘宿主可直接使用的行为 |
| --- | --- | --- |
| [tree](src/tree.rs) | `Ui::tree` | 用稳定键管理层级、展开和标记，按可见顺序取范围，布局时仅生成视口内的行 |
| [dock](src/dock.rs) | `Ui::dock_split`、`Ui::dock_tabs` | 分栏约束、拖拽捕获、重排和跨标签组移动，内容按 ID 由应用持有 |
| [grid](src/grid.rs) | `Grid::visible`、`Grid::hit` | 按视口布局素材格子，滚动后绘制和指针命中共用坐标 |
| [workspace](src/workspace.rs) | `Fold::apply` | 分开保存展开比例与折叠状态，计算投放目标和浮窗边界 |
| [inspector](src/inspector.rs) | `Ui::property`、`Ui::inspector` | 字段类型、分量排列、只读状态和数字校验，编辑草稿与已提交值分离 |

这些模块可以关闭默认功能使用。应用负责模型的生命周期和业务操作，例如将一次有效的属性变更写入撤销栈。跨标签组移动时请为每个内容页提供唯一、稳定的键。分栏、树和绘制接口都使用逻辑坐标，宿主在输入与绘制边界处理缩放。

## Android、iOS 和鸿蒙

移动端示例共用 [Rust 界面](mobile/src/app.rs)。背景铺满屏幕，控件避开刘海和挖孔。竖屏时，风景画布随屏幕增高，设置面板靠近底部。横屏时，两者并排显示。可以切换晨曦、黄昏、月夜，拖动滑块调整光源高度。下图来自 Android 15 模拟器。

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
| 表单 | `input`、`checkbox`、`switch`、`slider`、`segmented` |
| 配色 | `color_picker`、`color_picker_with`、`color_swatch`、`parse_hex` |
| 列表 | `scroll_list`、`scroll_position`、`StickyList`、`fold_header` |
| 时间线 | `timeline_item`、`timeline_card`、`HoverDelay` |
| 控件动效与窗口边框 | `control_motion`、`set_control_animations`、`window_frame` |
| 布局 | `row`、`panel`、`at`、`take`、`space`、`separator` |
| 自定义控件 | 用 `ui.take(高度)` 预留位置，用 `ui.clickable` 处理点击，用 `ui.paint` 绘制 |
| 主题 | 替换 `ui.theme`，用 `ui.clear(ui.theme.background)` 更新背景 |
| 窗口交互 | `ui.shortcut`、`ui.dropped_files`、`ui.scroll_delta`、`ui.request_redraw_after` |

用 Tab 或 Shift + Tab 切换焦点，Enter 或空格触发按钮，方向键调整滑块。输入框支持输入法预编辑和提交、左右移动、Home、End、删除及 Ctrl / Cmd + A 全选。

## 分组列表和富文本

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

开关、分段选择和深浅主题会平滑过渡。自定义控件可以用 `ui.animate(target, duration)` 插值，首次绘制直接显示目标值，中途反向时从当前位置继续。每帧保持调用顺序稳定。动画完成后停止请求新帧。

- 用 `ui.bounds()` 绘制铺满窗口的背景。用 `ui.content_bounds()` 布置需要跟随最大化和还原过渡的内容。原生窗口外框和最小化效果由操作系统控制。
- 高成本图层可在 `ui.paint.is_resizing()` 为真时通过 `ui.paint.image_fit(rect, &cached)` 复用。连续拖动过程中合并尺寸事件，停止约 100 毫秒后按实际尺寸精绘。大幅跳变的内容过渡持续约 180 毫秒。
- 桌面缩放系数达到 1.75 时，调整尺寸期间临时使用一半的横纵绘制分辨率。触摸或鼠标仍按窗口逻辑坐标命中。过渡结束后恢复原生分辨率。

## 渲染和边界

- `winit` 接收窗口事件，`softbuffer` 提交像素。空闲时事件循环等待，鼠标在普通控件内部移动不会重复触发绘制。
- `tiny-skia` 负责 CPU 矢量绘制，`fontdb` 和 `ab_glyph` 负责系统字体匹配和字形栅格化。框架复用帧缓冲并缓存字形。示例还缓存了山林、天空遮罩和光源。
- 只需要离屏绘制时，可以禁用默认的 `desktop` 特性。创建 `Context` 和 `Pixmap`，通过 `event` 传入事件，调用 `render` 绘制。返回 `true` 表示需要再绘制一帧。
- 桌面入口使用单窗口，移动端通过 `MobileSurface` 嵌入原生视图。焦点按可交互控件的调用顺序识别，动态增删控件时需留意顺序。文本支持单行编辑，按 Unicode 码位移动光标，尚未实现复杂文字塑形、剪贴板和多行编辑。

## GitHub Actions 构建与发布

[工作流](.github/workflows/ci.yml) 对合入 `main` 的提交和目标为 `main` 的拉取请求执行格式检查、Clippy、全功能测试及无桌面依赖测试。发布时并行构建 Linux x86_64、Windows x86_64、macOS arm64、Android、iOS 和鸿蒙。桌面包包含 `gallery` 和 `player`。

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

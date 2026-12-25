# Luma UI v0.5.0

2026-12-25

### Luma Moments 独立动效图鉴

下载以 **`luma-moments-0.5.0-`** 开头的文件，启动后直接进入动效图鉴。新应用有独立的折扇图标和应用标识 `dev.luma.moments`，可与 Luma UI 和 Luma Video 同时安装。

- 新增 36 个 Rust 交互控件和 18 种加载动画，包含弹弦、果冻方块、滑动确认、标签输入、拉绳灯等。支持触摸、鼠标、深浅色和 Paper / Classic 风格。
- 加载动画可以调色、调速、调大小和暂停。点名称放大单项。验证码可试用 `2468`。下载、发送和波形播放使用本地模拟数据。
- 框架可通过 `luma_ui::moments` 单独使用控件。[预览和组件文档](https://github.com/MoonRiverHeart/luma-ui/blob/v0.5.0/docs/moments.md) · [设计参考 UI Moments](https://github.com/guanmo-ai/ui-moments)

### 选择安装包

| 平台 | Luma Moments |
| --- | --- |
| Windows x86_64、Linux x86_64、macOS Apple Silicon | 下载对应 ZIP，运行 `moments_app.exe`、`moments_app` 或 Luma Moments.app |
| Android | `luma-moments-0.5.0-android.apk`，临时测试签名 |
| iPhone / iPad | `luma-moments-0.5.0-ios-unsigned.ipa`，需自行签名。另有 ARM64 模拟器 ZIP |
| 鸿蒙 | `luma-moments-0.5.0-harmonyos.zip` 是 DevEco 工程。OpenHarmony 提供未签名 HAP |

控件示例和视频应用继续分别使用 `luma-ui-*` 和 `luma-video-*`。详见[移动端安装说明](https://github.com/MoonRiverHeart/luma-ui/blob/v0.5.0/mobile/README.md)。

# Luma UI v0.4.1

2026-12-20

### 两个独立应用

- **Luma Video**（`luma-video-*`）启动后直接进入视频画布。筛选、账号、设置和缩放控件与圆形封面共用一张画布。播放器增加音量、静音和手动全屏。
- **Luma UI**（`luma-ui-*`）保留九个控件示例，移除视频页。两个应用各有独立图标，桌面入口分别为 `video_app` 和 `demo_app`。
- 长按圆形封面查看最新评论（青绿）和最热评论（橙色），松开收起。在设置中选择环绕或发射。
- 推荐、热门、喜欢和关注按 BV 号去重。拖动画布或缩小时自动补充可用的新视频，保留已显示视频的位置，限制离屏封面缓存。

### iOS 视频播放修复

- 修复 iPhone 打开视频后提示“视频播放失败，请返回重试”的问题。首次加载和拖动进度条时，播放器都会附带应用标识和来源信息，按需读取 MP4 数据。
- 主播放地址不可用时，自动尝试同一视频的备用地址。播放器继续使用 AVFoundation，视频请求不携带登录凭据。
- 新增自动化播放测试。Apple 构建机使用本地静音测试片，验证主地址返回 403 后切换备用地址，并检查首帧、快进和回退。

### 安装说明

iPhone 看视频请下载 `luma-video-0.4.1-ios-unsigned.ipa`，查看控件请下载 `luma-ui-0.4.1-ios-unsigned.ipa`。两者均需签名。视频应用使用独立应用标识，首次使用个人列表需重新扫码。桌面视频播放需要 libmpv。另提供 ARM64 模拟器应用和 iOS 开发包。Android APK 使用临时测试签名，OpenHarmony HAP 未签名。[移动端安装说明](https://github.com/MoonRiverHeart/luma-ui/blob/v0.4.1/mobile/README.md)

# Luma UI v0.4.0

2026-12-20

### 统一的桌面和移动示例

- 桌面端改用无标题栏窗口，原有示例合并为一个 `luma` 应用。解压后运行 `luma`，或用 `luma --demo video` 直接打开视频画布。原来指向 `gallery`、`atlas` 等独立程序的脚本需要更新。[桌面操作指南](https://github.com/MoonRiverHeart/luma-ui/blob/v0.4.0/docs/desktop.md)
- 移动端新增底部和横屏侧边导航，保留系统状态栏。新增页面切换、按控件区分的高动效模式和鼠标拖选文字。

### 视频画布和账号

- 在[视频画布](https://github.com/MoonRiverHeart/luma-ui/blob/v0.4.0/README.md#视频画布)中拖动、缩放、按来源筛选，长按空白处临时查看标题。可切换深色模式、流动背景和阴影。
- 点击封面，播放器从点击位置以正圆扩散至整个画布。返回时收回原位，窗口和导航保持不变。支持原生播放、进度控制与弹幕。桌面需另装 libmpv，当前播放范围为可访问的公开单段 MP4。
- 扫码后默认记住本机登录，下次进入视频页自动验证。断网会保留登录记录。点 **账号 → 退出登录** 清除本机会话和个人列表。系统凭据库不可用时，账号页会提示仅本次登录有效。

### 安装说明

桌面包支持 Linux x86_64、Windows x86_64 和 macOS arm64。Android APK 使用临时测试签名，与旧版签名不一致时无法直接覆盖安装。iOS 提供模拟器应用、未签名真机 IPA 和开发包。OpenHarmony HAP 未签名，华为手机请用鸿蒙工程包配置签名。[移动端说明](https://github.com/MoonRiverHeart/luma-ui/blob/v0.4.0/mobile/README.md)

# Luma UI v0.3.1

2026-12-19

### 控件动画与刷新节奏

- 修复鼠标停在复选框上时勾选动画跳到终态的问题。开关、复选框和分段选择从点击当帧开始计时，按钮悬停与按下、滑块悬停都有过渡。拖动时滑块位置直接跟随指针。
- 桌面按显示器报告的刷新率安排动画，减少定时唤醒误差的累积。移动端默认请求下一次系统刷新。应用仍可显式设置帧间隔，自定义动画可调用 `ui.request_animation_frame()`。
- 新增[动画检测示例](https://github.com/MoonRiverHeart/luma-ui/blob/v0.3.1/README.md#怎样确认动画真的在动)。在源码目录运行 `cargo run --release --example motion_probe`，可比较重绘次数、画面变化次数和相邻变化的最长间隔。
- 本地 200 Hz 离屏测试中，复选框在 30 次重绘里有像素变化的次数从 2 次提高到 29 次。实际显示帧率还受屏幕刷新率和绘制负载影响，高分辨率场景仍可能超过每帧 5 毫秒的预算。

### 下载与安装

桌面包支持 Linux x86_64、Windows x86_64 和 macOS arm64。解压后运行 `gallery` 体验控件动画，运行 `atlas` 测试连续交互。

Android APK 使用临时测试签名。iOS 提供模拟器应用、未签名真机 IPA 和开发包。OpenHarmony HAP 未签名，华为手机请用鸿蒙工程包在 DevEco Studio 中配置签名。[移动端说明](https://github.com/MoonRiverHeart/luma-ui/blob/v0.3.1/mobile/README.md)

# Luma UI v0.3.0

2026-12-19

### Atlas 百万星表与高分辨率渲染

- 桌面包新增 `atlas`。点击「逐项压测」可回放 24 项控件操作，查看平均和最低 FPS、P95、P99、最慢帧及超时帧数。命令行运行 `atlas --window-bench --check` 检查 5 毫秒的逐帧预算。
- 新增 `RetainedFrame`、`WindowApp::incremental` 和 `MobileSurface::set_incremental`。可按需启用增量绘制，复用未变化的像素。桌面窗口合并零散的更新区域，减少高分屏下的像素转换和传输。
- 优化文字、圆角和图片缩放缓存。Atlas 的压测与浏览共享只读星表，编辑状态互相独立。窗口缩小后会回收过大的帧缓冲区。
- 本地 Linux Xvfb 测试中，1080p 窗口的 2,880 帧均在 5 毫秒内提交。4K 窗口平均提交 212 FPS，仍有 646 帧超时。实际表现取决于硬件、系统与缩放设置。[实测数据和复测方法](https://github.com/MoonRiverHeart/luma-ui/blob/v0.3.0/docs/atlas.md)

### 下载与安装

桌面包提供 Linux x86_64、Windows x86_64 和 macOS arm64 版本。解压后可运行 `atlas`、`gallery`、`rgba`、`player`、`agent-harness`、`workbench`、`activity` 和 `counter`，Windows 文件带有 .exe。

Android APK 使用临时测试签名。iOS 提供模拟器应用、未签名真机 IPA 和开发包。OpenHarmony HAP 未签名，华为手机请用鸿蒙工程包在 DevEco Studio 中配置签名。[移动端说明](https://github.com/MoonRiverHeart/luma-ui/blob/v0.3.0/mobile/README.md)

# Luma UI v0.2.0

2026-12-19

### 纸墨风格与运行时切换

- 全部示例默认使用 Paper，带来暖白底色、陶土橙操作按钮、胶囊输入框和圆形控件。桌面优先使用系统衬线标题，移动端继续使用内嵌字体。
- 桌面按 **F6** 切换 Paper / Classic。组件预览和手机风景首页也可点击顶部的风格名称。深浅色和风格分开控制。
- 新增按视图管理的 `Style`，允许用自定义配色、圆角和标题字体创建更多风格。[接口与示例](https://github.com/MoonRiverHeart/luma-ui/blob/v0.2.0/README.md#切换风格)
- 桌面压缩包包含七个程序。解压后运行 `gallery`、`rgba`、`player`、`agent-harness`、`activity`、`counter` 或 `workbench`。Windows 文件带 .exe。

Android APK 使用临时测试签名。iOS 真机 IPA、OpenHarmony HAP 未签名。华为手机请打开鸿蒙工程包，在 DevEco Studio 配置签名。[移动端说明](https://github.com/MoonRiverHeart/luma-ui/blob/v0.2.0/mobile/README.md)

# Luma UI v0.1.6

2026-12-19

### 移动端状态栏与鸿蒙绘制优化

- Android、iOS 和鸿蒙示例恢复顶部状态栏，图标颜色跟随深浅主题。背景仍铺满窗口，控件避开系统栏和屏幕开孔。
- 鸿蒙启动时并行加载页面和设置窗口，等首帧图像加载完成再移除启动画面，减少中间的白屏闪烁。
- 鸿蒙将绘制和像素写入移到后台线程。按屏幕刷新节奏合并连续移动事件，保留按下、松开和取消。同一尺寸交替使用两张 `PixelMap`，静止时停止绘制。

Android 15 模拟器已验证横竖屏、主题切换、刘海和角落开孔。切换到模拟器的 `hole` 开孔模式时，系统设置页和示例都出现过状态栏图标消失。iOS 和鸿蒙未做真机验证，鸿蒙启动和拖动流畅度仍需上机确认。

Android 使用临时测试签名，签名冲突时需先卸载旧示例。iOS 真机 IPA 和 OpenHarmony HAP 未签名。华为手机请用 `luma-ui-0.1.6-harmonyos.zip` 工程在 DevEco Studio 中签名运行。[移动端构建说明](https://github.com/MoonRiverHeart/luma-ui/blob/v0.1.6/mobile/README.md)

# Luma UI v0.1.5

2026-12-18

### 拖动取色和像素放大镜

- 桌面包运行 `rgba` 或 `rgba.exe`。Windows、macOS、Linux X11 上，按住「拖动取色」拖到其他窗口，松开确认。Esc 或右键取消。macOS 可能需要屏幕录制权限。
- Wayland 通过系统门户授权截图后，在静态画面上拖动取色。屏幕采样返回合成后的颜色，A 为 255。
- Android、iOS 和鸿蒙在「RGBA」→「图片取色」中打开其他应用的截图。拖动时放大镜下方显示 HEX 和四个通道，松开写回调色板。
- 新增可选功能 `screen-picker` 和框架接口 `Ui::eyedropper`、`Ui::image_eyedropper`、`Magnifier`。[操作说明和实测截图](https://github.com/MoonRiverHeart/luma-ui/blob/v0.1.5/README.md#从其他应用取色)

Android 使用临时测试签名，签名冲突时需先卸载旧示例。iOS 真机 IPA 和 OpenHarmony HAP 需要自行签名。

# Luma UI v0.1.4

2026-12-18

### RGBA 颜色预览

- 桌面包内运行 `rgba`，Windows 运行 `rgba.exe`。Android、iOS 和鸿蒙示例从首页顶部点 **RGBA** 进入。
- 调整四通道，比较颜色在棋盘、白底和黑底上的效果。桌面支持输入 HEX 和通道数值，手机可拖动滑块或选择预设。
- 在图像上放置标记，切换 Fit、Fill、Stretch 或旋转手机，观察 UV 坐标与可见区域的关系。新增 `Rgba::over` 计算颜色叠加到不透明底色后的 RGB 值。
- [图文教程和最小示例](https://github.com/MoonRiverHeart/luma-ui/blob/v0.1.4/README.md#在视口中预览-rgba-颜色) 讲解颜色合成、视口布局、拾取和投影。

本版源码还包含工作台、树视图、停靠布局、属性检查器、富文本和可选的 Luma Agent。桌面包提供 `rgba`、`gallery` 和 `player`。Android 使用临时测试签名，若签名冲突需先卸载旧示例。iOS 真机 IPA 和 OpenHarmony HAP 需要自行签名。

# Luma UI v0.1.3

2026-12-17

- Android、iOS 和鸿蒙示例默认全屏绘制，背景延伸到屏幕四边，控件避开刘海、挖孔和系统保留区。Android 可从屏幕边缘滑出系统栏。
- 移除风景画布的高度上限。长屏竖放时，风景会随屏幕增高，设置面板贴近底部。横放时两个面板等高。
- 新增 `MobileSurface::set_safe_insets` 和 `luma_set_safe_insets`。宿主用物理像素传入安全区边距，绘制和触摸共用完整视图的坐标系。

Android 安装包使用临时测试签名。如遇签名冲突，请先卸载旧版示例。iOS 可下载 Apple 芯片 Mac 的模拟器包。真机 IPA 和 OpenHarmony API 15 HAP 需要自行签名。HarmonyOS NEXT 用户可下载工程包，在 DevEco Studio 中配置签名。

# Luma UI v0.1.2

2026-12-16

- 桌面端合并连续的尺寸变化，复用帧缓冲、风景和专辑图层。高分屏缩放过程中使用临时预览，停止后恢复原生分辨率。
- 最大化和还原时增加内容过渡。开关、分段选择与主题也支持动画。自定义控件可调用 `ui.animate`。
- GitHub Actions 可选 `mobile_only` 单独构建移动应用。完整发布仍包括三个桌面包、移动开发包、源码和 SHA-256 校验清单。

| 移动端应用 | 使用方式 |
| --- | --- |
| `*-android.apk` | 临时测试签名，支持 ARM64 和 x86_64。若已有不同签名的版本，需要先卸载旧版。 |
| `*-ios-simulator.zip` | 解压后将 `LumaDemo.app` 安装到 Apple 芯片 Mac 的 iOS 模拟器。 |
| `*-ios-unsigned.ipa` | ARM64 真机包，安装前需要 Apple 开发者签名和描述文件。 |
| `*-openharmony-unsigned.hap` | OpenHarmony API 15 双架构应用，安装前需签名。华为真机请使用 HarmonyOS 工程在 DevEco Studio 中配置签名。 |

移动端示例是基础控件和风景画布。音乐播放器位于桌面包中。

# Luma UI v0.1.1

2026-12-16

本版由 GitHub Actions 构建。桌面包中有两个程序，`gallery` 展示基础控件，`player` 是本地音乐播放器。Windows 上运行对应的 `.exe`。

| 文件名后缀 | 内容 |
| --- | --- |
| `linux-x86_64.zip`、`windows-x86_64.zip`、`macos-arm64.zip` | Linux、Windows、Apple 芯片 Mac 的桌面程序。未做商业代码签名或公证。 |
| `android.apk` | ARM64 和 x86_64 示例，使用本次构建生成的临时演示签名。覆盖旧版时可能需要先卸载。 |
| `ios.zip` | 本地 Swift Package，含 XCFramework、UIKit 组件和 SwiftUI 示例。 |
| `harmonyos.zip` | 含预编译原生库的 DevEco Studio 工程，签名需自行配置。 |
| `openharmony-unsigned.hap` | OpenHarmony API 15 未签名应用。 |
| `source.zip` | 从发布提交导出的完整源码。 |
| `SHA256SUMS` | 八个附件的 SHA-256 校验值。 |

移动端示例呈现风景画布和触摸控件。CI 负责构建和静态检查，没有运行真机测试。

# Luma UI v0.1.0

2026-12-16

首次发布。Luma UI 用 Rust 编写，桌面窗口和移动端视图共用即时模式控件。运行 `cargo run --release` 查看桌面示例，运行 `cargo run --release --features player --bin player` 体验本地音乐播放器。

## 功能

- 提供按钮、输入框、开关、滑块、分段选择、主题、布局和自定义绘制接口。
- 提供 Android View、iOS UIKit / SwiftUI、鸿蒙 ArkUI 宿主及同一份 Rust 风景示例。支持屏幕密度换算、横竖屏布局、单指拖动和按需重绘。
- 桌面播放器默认关闭。启用后可播放本地文件和六首公版 MIDI 示范曲。

## 移动端附件和验证范围

| 附件 | 用途与验证 |
| --- | --- |
| Android APK | 仅用演示密钥签名。在 Android 15 x86_64 模拟器上验证安装、触控、旋转和后台恢复。另含 arm64-v8a。 |
| iOS Swift Package ZIP | 含 XCFramework 和 SwiftUI 示例。已检查架构、Swift 包清单和源文件语法，未在 Xcode 编译运行 UIKit。 |
| HarmonyOS 工程 ZIP | 含 ArkUI 源码和 arm64-v8a、x86_64 原生库，需要在 DevEco Studio 配置签名。 |
| OpenHarmony HAP | 用 API 15 编译，未签名。鸿蒙两种环境均未在设备上运行。 |
| SHA256SUMS | 可用 `sha256sum -c SHA256SUMS` 核对同目录下的发布附件。 |

移动端尚未接入系统软键盘、多指手势和辅助功能树。完整构建步骤见仓库中的 `mobile/README.md`。

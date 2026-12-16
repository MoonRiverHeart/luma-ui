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

# Luma UI 桌面示例

所有示例默认使用纸墨风格。按 **F6** 切换 Paper / Classic，或在 `gallery` 顶部点击当前风格名称。深浅色开关保持独立。

桌面包还提供 `counter` 计数器、`activity` 时间线与配色、`workbench` 场景工作台和 `agent-harness`。Luma Agent 默认在当前目录使用本地工具，切换到外部执行器前请查看[数据范围与设置](https://github.com/MoonRiverHeart/luma-ui/blob/v0.3.0/harness/README.md)。

解压后运行 `rgba` 预览颜色，运行 `gallery` 查看控件和实时风景，运行 `player` 体验音乐播放器。Windows 下文件名带有 `.exe`。

## Atlas 百万星表

运行 `atlas`，点击「逐项压测」可回放 24 项控件操作并显示每项的最低 FPS 和超时帧数。压测使用独立的编辑状态，点击「返回星图」继续浏览。命令行运行 `atlas --window-bench --size 1920x1080 --check` 检测窗口提交间隔，或运行 `atlas --bench --scale 2 --check` 检测 2 倍缩放离屏绘制。任一正式样本超过 5 ms 即返回非零退出码。

## RGBA 颜色预览

按住「拖动取色」并拖出窗口，放大镜下方实时显示 HEX 和 RGBA。松开左键确认，Esc 或右键取消。屏幕上的最终颜色已合成，Alpha 为 255。macOS 可能需要屏幕录制权限。Wayland 下点击「屏幕取色」，通过系统门户选择画面，再在截图上拖动取色。

1. 输入 `#64BEF5CC` 或拖动四条滑轨。R、G、B 分别代表红、绿、蓝，A 从 0 到 1 表示从透明到不透明。预设色只改变 RGB。
2. 在棋盘格上点击放置标记。切换 Fit（等比留边）、Fill（等比裁剪）和 Stretch（拉伸）观察标记的位置。图像外的留边不参与拾取。
3. 「重置」恢复初始颜色、Fit 和中心标记。命令行运行 `rgba --snapshot rgba.png` 可将默认画面保存到 PNG。

## 播放器和系统要求

- 在播放器里按空格开始播放，左右方向键快退或快进 5 秒。可拖入音频文件，也可点击「添加音乐」。
- Linux 需要图形桌面、ALSA 运行库和中文字体。文件选择器使用桌面门户或 Zenity。
- macOS 包适用于 Apple 芯片，未做开发者签名和公证。系统限制启动时也可以按照项目文档从源码构建。

示范曲与封面来源见桌面包中的 `credits/SOURCES.md`。[项目文档](https://github.com/MoonRiverHeart/luma-ui)

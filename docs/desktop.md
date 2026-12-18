# Luma UI 桌面示例

解压后运行 `rgba` 预览颜色，运行 `gallery` 查看控件和实时风景，运行 `player` 体验音乐播放器。Windows 下文件名带有 `.exe`。

## RGBA 颜色预览

1. 输入 `#64BEF5CC` 或拖动四条滑轨。R、G、B 分别代表红、绿、蓝，A 从 0 到 1 表示从透明到不透明。预设色只改变 RGB。
2. 在棋盘格上点击放置标记。切换 Fit（等比留边）、Fill（等比裁剪）和 Stretch（拉伸）观察标记的位置。图像外的留边不参与拾取。
3. 「重置」恢复初始颜色、Fit 和中心标记。命令行运行 `rgba --snapshot rgba.png` 可将默认画面保存到 PNG。

## 播放器和系统要求

- 在播放器里按空格开始播放，左右方向键快退或快进 5 秒。可拖入音频文件，也可点击「添加音乐」。
- Linux 需要图形桌面、ALSA 运行库和中文字体。文件选择器使用桌面门户或 Zenity。
- macOS 包适用于 Apple 芯片，未做开发者签名和公证。系统限制启动时也可以按照项目文档从源码构建。

示范曲与封面来源见桌面包中的 `credits/SOURCES.md`。[项目文档](https://github.com/MoonRiverHeart/luma-ui)

# Luma UI

控件示例包打开 `demo_app`，视频应用包打开 `video_app`，动效图鉴包打开 `moments_app`。Windows 文件名带 `.exe`，macOS 分别打开 Luma UI.app、Luma Video.app 和 Luma Moments.app。九个控件示例共用一个窗口。点左上角的四点图标查看全部示例，也可以直接用顶部导航切换。拖动导航空白处移动窗口，双击可最大化或还原。拖动边缘或四角调整大小。右上角依次为最小化、最大化或还原、关闭。

导航栏右侧的 **高动效** 控制悬停、点击反馈和弹簧动画。切页时导航栏固定，内容按前进或返回方向滑动。可在「风景」页的卡片标题中按住左键拖选文字，用 Ctrl / Cmd + C 复制。

按 **F6** 切换 Paper 和 Classic。风景页还可单独切换深浅色。页面切换后保留操作状态，离开音乐页会暂停播放。

| 页面 | 命令行入口 |
| --- | --- |
| 全部示例 | `demo_app --demo all` |
| 风景和基础控件 | `demo_app` |
| 颜色预览与取色 | `demo_app --demo rgba` |
| 音乐播放器 | `demo_app --demo player` |
| Atlas 百万星表 | `demo_app --demo atlas` |
| 行星工作台 | `demo_app --demo workbench` |
| 时间线与配色 | `demo_app --demo activity` |
| 计数器 | `demo_app --demo counter` |
| Luma Agent | `demo_app --demo agent` |
| B 站视频画布 | `video_app` |
| 动效检测 | `demo_app --demo motion` |
| [动效图鉴](https://github.com/MoonRiverHeart/luma-ui/blob/main/docs/moments.md) | `moments_app` |

Luma Moments 启动后直接展示动效图鉴。点击分类切换，点箭头或加载动效名称放大，按 Esc 返回。顶部可切换高动效、风格与深浅色。可用 `moments_app --dark --snapshot preview.png` 保存深色预览。

Linux 终端中运行 `./demo_app`、`./video_app` 或 `./moments_app`。控件示例指定 `--headless` 会离屏绘制一次后退出，`--snapshot preview.png` 可保存画面。Luma Agent 默认在当前目录使用本地工具，切换到外部执行器前请查看[数据范围与设置](https://github.com/MoonRiverHeart/luma-ui/blob/main/harness/README.md)。

## 视频画布

拖动平移、滚轮缩放。触控板双指平移，可用捏合手势、Ctrl 加滚动、Ctrl / Cmd 加 `+` 或 `-` 缩放。推荐（蓝）、热门（橙）、喜欢（玫红）和关注（青绿）交错排布。点顶部来源只看该类视频，再点恢复混排。长按空白处看标题，松开恢复封面。按住封面查看最新评论（青绿）和最热评论（橙色），松开收起。可在设置中选择环绕或发射、切换深色配色。画布按 BV 号去重，视频不足时自动加载后续页。点 **设置** 自定义水流光影、圆圈阴影和拖动方向。点击 **总览** 查看四个分区，点击 **刷新** 换一批。个人列表首次使用时需要扫码登录。

登录成功后，应用会把会话凭据存到当前用户的系统凭据库。Windows 使用凭据管理器，macOS 使用钥匙串，Linux 需要可用的 Secret Service。进入视频页时会自动验证，服务端确认会话失效后需要重新扫码。点 **账号** 可以查看保存状态，点 **退出登录** 可清除本机记录。

点击封面，播放器以点击位置为圆心扩散，直到覆盖整个视频画布。点扬声器静音或恢复，拖动音量条调节音量。点右下角全屏按钮切换全屏，Esc 优先退出全屏。点画面或按空格暂停、继续，拖动进度条定位，点 **弹幕** 开关弹幕。点 **返回** 或按 Esc 返回原来的画布位置。播放器只使用公开单段 MP4，使用 [libmpv](https://github.com/mpv-player/mpv/tree/master/include/mpv) 的原生渲染接口。应用包不附带解码库，缺少解码库时其余页面和画布仍可使用。

- Linux 需要系统动态库 `libmpv.so.2`，Debian / Ubuntu 对应 `libmpv2`。
- macOS 使用 `libmpv.2.dylib`，支持 Homebrew 在 Apple 芯片和 Intel 机器上的默认库目录。
- Windows 使用与程序架构匹配的 `libmpv-2.dll` 或 `mpv-2.dll`，与 `video_app.exe` 放在同一目录。

## Atlas 百万星表

进入星表页，点击「逐项压测」可回放 24 项控件操作并显示每项的最低 FPS 和超时帧数。压测使用独立的编辑状态，点击「返回星图」继续浏览。命令行运行 `demo_app --window-bench --size 1920x1080 --check` 检测窗口提交间隔，或运行 `demo_app --bench --scale 2 --check` 检测 2 倍缩放离屏绘制。任一正式样本超过 5 ms 即返回非零退出码。

## RGBA 颜色预览

按住「拖动取色」并拖出窗口，放大镜下方实时显示 HEX 和 RGBA。松开左键确认，Esc 或右键取消。屏幕上的最终颜色已合成，Alpha 为 255。macOS 可能需要屏幕录制权限。Wayland 下点击「屏幕取色」，通过系统门户选择画面，再在截图上拖动取色。

1. 输入 `#64BEF5CC` 或拖动四条滑轨。R、G、B 分别代表红、绿、蓝，A 从 0 到 1 表示从透明到不透明。预设色只改变 RGB。
2. 在棋盘格上点击放置标记。切换 Fit（等比留边）、Fill（等比裁剪）和 Stretch（拉伸）观察标记的位置。图像外的留边不参与拾取。
3. 「重置」恢复初始颜色、Fit 和中心标记。命令行运行 `demo_app --demo rgba --snapshot rgba.png` 可将默认画面保存到 PNG。

## 播放器和系统要求

- 在播放器里按空格开始播放，左右方向键快退或快进 5 秒。可拖入音频文件，也可点击「添加音乐」。
- Linux 需要图形桌面、ALSA 运行库和中文字体。文件选择器使用桌面门户或 Zenity。
- macOS 包适用于 Apple 芯片，未做开发者签名和公证。系统限制启动时也可以按照项目文档从源码构建。

示范曲与封面来源见桌面包中的 `credits/SOURCES.md`。[项目文档](https://github.com/MoonRiverHeart/luma-ui)

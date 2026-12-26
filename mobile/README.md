# 在移动端使用 Luma UI

当前源码可构建 **Luma UI**（`luma-ui-*`，`dev.luma.demo`）、**Luma Video**（`luma-video-*`，`dev.luma.video`）、**Luma Moments**（`luma-moments-*`，`dev.luma.moments`）和 **Luma Desktop**（`luma-desktop-*`，`dev.luma.desktop`）。四个应用可同时安装。视频应用使用独立存储，首次使用个人列表需重新扫码。

在控件示例点顶部 **Paper / Classic** 切换风格。右边的深色开关独立控制配色。自定义宿主可在构造 `MobileSurface` 前调用 `Context::with_style`，或在运行中调用 `MobileSurface::set_style` 并请求下一帧。[自定义风格示例](../README.md#切换风格)

Android、iOS 和鸿蒙共用 [App::show](src/app.rs)。先改这个函数里的普通 Rust 字段和控件，再运行对应平台的构建脚本。原生视图只负责传递触摸、提供可用区域、显示像素和安排重绘。构建脚本从仓库根目录执行，使用稳定版 Rust、Bash 和 Cargo 默认的 `target` 目录。

## 自适应桌面

[桌面示例](../docs/luma-desktop.md) 使用 `luma_create_desktop(root)` 创建实例。传入应用私有可写目录，Rust 在其下建立 LumaDesktop 资料库。宿主将相机和相册的结果交给 `luma_image_buffer`。文本编辑和本地音视频选择请求由 `luma_take_desktop_intent` 取出，文本结果通过 `luma_desktop_commit` 返回。Android、iOS、OpenHarmony 的原生示例包含实现。

Xcode 选择 `SWIFT_ACTIVE_COMPILATION_CONDITIONS = LUMA_DESKTOP`、`ASSETCATALOG_COMPILER_APPICON_NAME = desktop` 和应用标识 `dev.luma.desktop`。

## 独立动效图鉴

启动 **Luma Moments** 直接进入[动效图鉴](../docs/moments.md)。顶部切换分类，底部翻页。点卡片右上角或加载动效名称展开单项。验证码、标签和强度示例带触屏键盘。自定义宿主可以调用 `luma_create_moments()` 创建实例。

## 控件应用导航和示例

点顶部 **高动效** 开启触摸反馈和弹簧动画。超窄屏可在「全部」页左上角切换。切页时只有内容区滑动，连续点导航可以直接切换目标。自定义宿主可调用 `MobileSurface::set_motion_mode(MotionMode::Reduced)` 关闭动效。

导航栏在竖屏时固定于底部，宽横屏时固定于左侧。用「风景」「RGBA」「音乐」「星表」直接切换，点 **全部** 进入示例目录。在其他页面再次点 **全部** 就能返回示例目录。切换页面和旋转设备时保留当前应用内的编辑状态。进入后台会暂停音乐，释放大图和星表数据。

| 示例 | 手机操作 |
| --- | --- |
| 风景 | 切换晨曦、黄昏、月夜，调整太阳高度和星光，随机生成风景 |
| RGBA | 调色、切换适配模式、在视口标点、从系统相册选择图片取色 |
| 音乐 | 播放、暂停、切歌、拖进度、收藏和选曲。离开页面时暂停。内置[六首公版曲谱](../player/assets/SOURCES.md)，本地文件导入仅桌面提供 |
| 星表 | 浏览与桌面 Atlas 相同的一百万条模拟记录，点星图选择最近的天体，滑动列表、定位、标记、切换网格 |
| 工作台 | 在场景中点选星球，调整半径、倾角、材质、光环和线框 |
| 时间线 | 选择任务阶段、折叠记录、拖动滚动条和切换强调色 |
| 计数器 | 加一、减一或重置 |
| Agent | 在内置的五个 Rust 示例文件中运行概览、行数统计和 `ui.button` 搜索。无需文件权限，不调用桌面命令或网络模型 |
| 动效检测 | 选择复选框、开关或分段控件，点「检测一次」比较逐帧 RGBA 像素。显示重绘次数、变化次数和相邻变化最长间隔，不代表屏幕物理帧率 |

控件入口为 `ui.navigation_bar(rect, labels, selected, icon)`，返回本次点按的索引，重复点按选中项也会返回。导航和页面状态由 [App](src/app.rs) 管理。[布局和图标](src/nav.rs) 使用当前风格和主题。替换页面时在共享导航后调用 `ui.reset_page_motion()`，避免把旧控件的过渡套到新页面。

### 视频与手势

打开 Luma Video，单指拖动，双指在目标附近捏合，点 **总览** 进入分区。视频按来源交错排布，蓝色为推荐，橙色为热门，玫红为喜欢，青绿色为关注。上下控件固定，移动中的圆圈会避开它们。点来源筛选，再点取消。长按空白处临时查看文字。点 **设置** 调整光影、阴影和四个拖动方向的来源偏好。点选封面后，播放器从触点向外以正圆展开，铺满视频画布。默认保留系统状态栏。点扬声器调节音量，右下角切换全屏，返回时优先退出全屏。按住封面查看最新和最热评论，设置中可选环绕或发射。视频按 BV 号跨来源去重，数量不足时自动补量。点 **返回** 收回到原触点。Android 和鸿蒙也可以使用系统返回。详见[视频画布](../README.md#视频画布)。

扫码期间可以切换到哔哩哔哩确认，回到应用后继续登录。下次启动进入视频页时自动恢复有效会话。Android 使用 Android Keystore 管理密钥，以 AES-GCM 加密会话并将密文放在应用的免备份目录。iOS 使用钥匙串，鸿蒙使用资产存储服务。点 **账号 → 退出登录** 删除本机登录记录和个人列表。

Android 使用 VideoView / MediaPlayer，iOS 使用 AVPlayerLayer，鸿蒙使用 AVPlayer 和 XComponent。原生视频层在 Rust 绘制的透明区域下方。Rust 统一处理返回按钮、进度、播放状态和弹幕。Android 和鸿蒙需要网络权限。

1. `luma_create_video` 创建视频画布，`luma_create` 创建控件示例。每根手指的稳定 ID、物理屏幕坐标和阶段传给 `luma_touch`。绘制完成后调用 `luma_take_video`，用至少 4096 字节的缓冲接收一次性 HTTPS 媒体地址。
2. `luma_video_left`、`luma_video_top` 和 `luma_video_bottom` 分别是播放器距窗口左、上、下边缘的距离（逻辑像素）。右边缘与窗口对齐。全屏时上边距为零。通过 `luma_video_fullscreen` 同步全屏状态，`luma_video_volume` 返回播放器音量（0 到 1）。
3. 调用 `luma_video_status` 回报以秒计的播放位置、时长及状态。通过 `luma_video_command` 读取操作。返回非负值时定位到对应的毫秒位置，负值定义见 [C 接口](include/luma.h)。
4. 系统返回时调用 `luma_close_video` 并重绘。挂起和关闭时停止播放并释放解码器。

### 颜色预览

按导航栏的 **RGBA** 打开[颜色预览](../demo/rgba/preview.rs)。拖动四条滑轨或点选预设颜色，轻触棋盘格放置标记。横竖屏切换时保留原图位置，点 **风景** 可返回首页。小屏会优先显示拾色器和视口，空间允许时再显示合成色。手机示例尚未接入软键盘，手动输入 HEX 和通道数值可用桌面版。[操作说明和坐标示例](../README.md#在视口中预览-rgba-颜色)

### 从其他应用的截图取色

在「RGBA」页点击「图片取色」，用系统选择器打开目标截图。拖动时放大镜会跟随手指，底部显示中心像素的 HEX 和 RGBA。松开后颜色写回调色板，点「取消」可保留原色。选择器只读取用户选中的图片，无需常驻录屏或悬浮窗。

原生宿主在绘制后通过 `luma_take_image_request` 取出一次请求。图片解码成功后，在 UI 线程调用 `luma_image_buffer`，将预乘 Alpha 的 RGBA8 像素逐行写入返回的缓冲区，完成后重绘。返回空指针时停止写入。超大图片会在原生端缩小，取色值来自解码后的像素。Rust 端用 `Ui::image_eyedropper` 将手指位置映射到图片坐标。

### 音频输出

Android 使用 AudioTrack，iOS 使用 AVAudioEngine，鸿蒙使用 OHAudio。音频线程通过 `luma_audio_read` 读取 32 kHz 的单声道有符号 16 位 PCM，播放位置按已输出的样本推进。宿主通过 `luma_playing` 控制设备启停，无法初始化输出时调用 `luma_audio_failed`。音频回调与绘制分开，停止播放、挂起或销毁时释放设备。

## 直接下载应用包

打开 [GitHub Actions](https://github.com/MoonRiverHeart/luma-ui/actions/workflows/ci.yml)，选择 **Run workflow**，勾选 `mobile_only`，保持 `publish` 关闭。点击完成的运行记录下载三个构建附件并解压。正式版也可从 [Releases](https://github.com/MoonRiverHeart/luma-ui/releases/latest) 直接下载各个文件。

| CI 附件 | 文件及用途 |
| --- | --- |
| `build-android` | `*-android.apk` 使用临时演示签名，可以直接在支持的 Android 设备测试。 |
| `build-ios` | `*-ios-simulator.zip` 含 ARM64 模拟器应用，`*-ios-unsigned.ipa` 是待签名的真机包，`*-ios.zip` 含 Swift Package 和 Xcode 示例工程。 |
| `build-harmonyos` | `*-openharmony-unsigned.hap` 供 OpenHarmony API 15 签名测试，`*-harmonyos.zip` 是带原生库的 HarmonyOS NEXT 工程。 |

## 接入自己的界面

使用核心库时关闭桌面特性，不需要引入窗口、文件选择器和音频依赖。

```toml
[dependencies]
luma-ui = { path = "../luma-ui", default-features = false }
```

```rust
use luma_ui::{Context, MobileSurface, TouchPhase};

let font = include_bytes!("my-font.ttf");
let mut surface = MobileSurface::new(Context::with_font(font.to_vec()).unwrap());
// 从原生视图获取左、上、右、下四边的安全区边距，单位为物理像素。
surface.set_safe_insets(0, 48, 0, 32);
let mut enabled = true;
let mut draw = |ui: &mut luma_ui::Ui| { ui.switch("星光", &mut enabled); };

// 720 × 1280 物理像素，2 倍屏。绘制时使用 360 × 640 逻辑像素。
let frame = surface.render(720, 1280, 2., &mut draw).unwrap();
assert_eq!(frame.len(), 720 * 1280 * 4);
surface.touch(1, TouchPhase::Start, 100., 118.);
if surface.touch(1, TouchPhase::End, 100., 118.) {
    let _frame = surface.render(720, 1280, 2., &mut draw);
}
```

- 让原生视图占满窗口，给 `render` 传入完整尺寸。安全区变化时调用 `set_safe_insets` 或 C 接口 `luma_set_safe_insets`，随后重绘。边距默认为零。如果视图已约束到安全区，请勿重复扣除边距。
- 用 `ui.bounds()` 绘制全屏背景，用 `ui.content_bounds()` 布局需要避开挖孔和系统栏的内容。两者都使用逻辑像素。默认控件在安全区内再留 20 个逻辑像素的边距。
- 将 `MobileSurface` 和业务状态保存在视图的整个生命周期内。先绘制一次，后续触摸按上一帧控件位置命中。小控件在空白处扩展至至少 44 × 44 个逻辑像素，优先选择直接命中的控件。
- `touch` 接收相对视图原点的物理像素。也可向 `event` 传入逻辑坐标的 `Event::Touch`。一次只捕获第一根手指，系统中断时传 `Cancel`。
- `render` 返回按行排列、预乘 Alpha 的 RGBA8 数据，每行 `width * 4` 字节。宿主在下一次修改视图前完成拷贝。默认在创建视图的 UI 线程上调用 [C 接口](include/luma.h)。
- 后台绘制可用 `luma_render_into`。同一视图一次只提交一帧，完成前将触摸事件暂存在宿主端，除销毁外不要调用该视图的其他接口。写入回调须同步复制像素，不能保存像素指针或在回调内重入该视图。
- `redraw_after()` 返回 `None` 时等待输入或尺寸变化，零延迟请求下一帧。进入后台调用 `suspend()` 释放帧缓存，恢复时重新绘制。尺寸或密度变化会清除上一帧的触摸状态。
- 示例内嵌 [Noto Sans CJK SC 子集](assets/OFL.txt)，只含演示文本需要的字形和可打印 ASCII。新增文字时请替换为覆盖所需字符的授权字体，并同步更新随包提供的字体许可。首版没有接入系统软键盘、多指手势或原生辅助功能树。

## Android

[示例 Activity](android/src/dev/luma/demo/MainActivity.java) 使用[边到边布局](https://developer.android.com/develop/ui/views/layout/edge-to-edge)，保留透明状态栏，隐藏底部系统导航栏。从底部滑动可临时显示导航栏。`LumaView` 根据背景明暗切换系统图标颜色，并把可见系统栏和开孔的边距传给 Rust。

需要 Android SDK Platform 36、Build Tools 36.0.0、NDK r27d、JDK 17 或更高版本和 zip。设置 `ANDROID_HOME` 指向 SDK。使用其他安装目录时可分别设置 `ANDROID_NDK_HOME`、`ANDROID_BUILD_TOOLS` 和 `ANDROID_PLATFORM_JAR`。

```sh
rustup target add aarch64-linux-android x86_64-linux-android
mobile/android/build.sh
adb install -r target/android/luma-demo.apk
adb shell am start -n dev.luma.demo/.MainActivity
adb install -r target/android/luma-video.apk
adb shell am start -n dev.luma.video/dev.luma.demo.MainActivity
adb install -r target/android/luma-desktop.apk
adb shell am start -n dev.luma.desktop/dev.luma.demo.MainActivity

adb install -r target/android/luma-moments.apk
adb shell am start -n dev.luma.moments/dev.luma.demo.MainActivity
```

[Java View](android/src/dev/luma/demo/LumaView.java) 通过 JNI 调用 [NDK Bitmap API](https://developer.android.com/ndk/reference/group/bitmap)。APK 包含 arm64-v8a 和 x86_64，最低 API 24。首次构建会生成本机演示密钥 `target/android/demo.p12`，仅用于测试。不同机器或清理目标目录后生成的签名不同，覆盖安装时需使用原签名。正式分发请配置自己的签名。

## iOS

在 Apple 芯片 Mac 上启动 iOS 模拟器，解压模拟器包后运行以下命令。

```sh
xcrun simctl install booted LumaDemo.app
xcrun simctl launch booted dev.luma.demo
```

模拟器安装动效包时，使用 `dev.luma.moments`。Xcode 工程设置 `SWIFT_ACTIVE_COMPILATION_CONDITIONS = LUMA_MOMENTS` 和 `ASSETCATALOG_COMPILER_APPICON_NAME = moments`，使用相同的应用标识。模拟器安装视频包时，启动命令改用 `dev.luma.video`。在开发包的 Xcode 工程中构建视频版时，设置 `SWIFT_ACTIVE_COMPILATION_CONDITIONS = LUMA_VIDEO`、`ASSETCATALOG_COMPILER_APPICON_NAME = video`，并使用独立的应用标识。

真机 IPA 没有开发者签名，无法直接安装。调试真机时解压开发包，打开 `Example/LumaDemo.xcodeproj`，选择自己的开发团队和应用标识，按照 [Apple 设备分发指南](https://developer.apple.com/documentation/xcode/distributing-apps-to-your-development-devices) 配置签名。

从源码构建需要 macOS、Xcode 和 Python 3。

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
mobile/ios/build.sh
mobile/ios/package-app.sh
```

应用输出到 `target/ios/`。将框架集成到其他应用时可按以下步骤操作。

1. 在 Xcode 创建 iOS 15+ 的 SwiftUI App。选择 **File → Add Package Dependencies → Add Local**，选中含 `Package.swift` 的 `mobile/ios` 或已解压的包目录，添加 `LumaUI` 产品。
2. 用 [LumaDemoApp.swift](ios/Example/LumaDemoApp.swift) 替换默认应用入口。示例保留系统[状态栏](https://developer.apple.com/documentation/swiftui/view/statusbarhidden(_:))，通过 `onDarkModeChange` 同步 SwiftUI 配色。UIKit 项目可直接创建 `LumaView(frame: .zero)` 并约束到父视图的四条边。
3. 选择模拟器运行，或用自己的开发团队签名后在真机调试。

[Swift Package](ios/Package.swift) 包含真机 arm64 和模拟器 arm64 / x86_64 的 [XCFramework](https://developer.apple.com/documentation/Xcode/distributing-binary-frameworks-as-swift-packages)。脚本默认调用 `lipo`，也可用 `LIPO` 指定等效工具。设置 `LLVM_OBJCOPY` 可去掉静态库中附带的 LLVM 位码。发布包内置示例的 Rust 逻辑，修改 Rust 代码后需重建。

## HarmonyOS NEXT 和 OpenHarmony

[示例入口](harmony/entry/src/main/ets/entryability/EntryAbility.ets) 加载页面的同时通过[窗口接口](https://developer.huawei.com/consumer/cn/doc/harmonyos-references/arkts-apis-window-window/) 保留顶部状态栏，隐藏底部导航指示条。页面监听避让区变化，在系统保留导航栏的窗口模式下相应调整控件位置。

启动窗口与页面占位图使用相同的背景和图标。第一张界面图像加载完成后，页面调用 [`removeStartingWindow()`](https://developer.huawei.com/consumer/cn/doc/harmonyos-references/arkts-apis-window-windowstage/) 移除启动窗口。该功能需要保留 `module.json5` 中的 `enable.remove.starting.window` 配置。

连续拖动时，页面通过 [`postFrameCallback`](https://developer.huawei.com/consumer/cn/doc/harmonyos-references/arkts-apis-uicontext-uicontext) 合并移动事件，保留按下、松开和取消。后台线程将 Rust 渲染结果写入备用 `PixelMap`，完成后再交换显示。旋转屏幕时丢弃旧尺寸的绘制结果，进入后台时释放帧缓存。

[ArkUI 页面](harmony/entry/src/main/ets/pages/Index.ets) 通过 [N-API](harmony/bridge.c) 加载两种架构的 `libluma.so`。工程使用 Stage 模型。构建环境见 [Rust 的 OpenHarmony 目标说明](https://doc.rust-lang.org/stable/rustc/platform-support/openharmony.html)。

```sh
rustup target add aarch64-unknown-linux-ohos x86_64-unknown-linux-ohos
export OHOS_SDK_NATIVE=/path/to/sdk/openharmony/native
mobile/harmony/build.sh
```

**HarmonyOS NEXT** 使用 DevEco Studio 打开 `mobile/harmony`，或者打开解压后的鸿蒙工程包，后者已包含原生库。将工程放在不含中文和空格的路径，安装 [HarmonyOS 5.0.3 API 15](https://developer.huawei.com/consumer/en/doc/atomic-releases/atomic-releasenotes-503/) 对应的 SDK，等待依赖同步。按需修改应用标识，在 **Project Structure → Signing Configs** 配置自己的签名后运行。工程的 [产品配置](harmony/build-profile.json5) 使用 [HarmonyOS 运行环境](https://developer.huawei.com/consumer/en/doc/harmonyos-guides-V5/ide-hvigor-build-profile-V5)。

**OpenHarmony** 使用 Linux 上的 API 15 完整 SDK、Node.js、npm 和 JDK。以下命令在临时目录中构建，保留原 DevEco 配置。

```sh
export OHOS_BASE_SDK_HOME=/path/to/ohos-sdk   # 下有 15/native、15/ets、15/js、15/previewer、15/toolchains
npm install --prefix target/hvigor --registry=https://repo.harmonyos.com/npm/ \
    @ohos/hvigor@5.19.8 @ohos/hvigor-ohos-plugin@5.19.8
export NODE_PATH="$PWD/target/hvigor/node_modules"
mobile/harmony/assemble-openharmony.sh
```

输出为 `target/harmony/luma-demo-unsigned.hap`、`target/harmony/luma-video-unsigned.hap`、`target/harmony/luma-moments-unsigned.hap` 和 `target/harmony/luma-desktop-unsigned.hap`。此包使用 OpenHarmony SDK，未签名。华为设备调试请使用上面的 HarmonyOS 工程和对应签名。

# 动效图鉴

下载 [Luma Moments 独立应用](https://github.com/MoonRiverHeart/luma-ui/releases/latest) 的 `luma-moments-*` 包。启动后直接打开 **动效图鉴**，移动端应用标识为 `dev.luma.moments`。桌面端可直接运行以下命令。

```sh
cargo run --locked --release --bin moments_app
```

![用 Luma 原生控件录制的开关、长按、点赞、验证码和加载动效](moments.gif)

点卡片右上角的箭头放大，紧凑布局和加载卡片点名称。底部箭头翻页，在放大视图中切换单个示例。桌面按 Esc 返回图鉴。手机点输入框可打开示例键盘。验证码试用 `2468`，其他四位数字会触发摇晃反馈。下载、发送、波形播放均为本地演示。复制按钮会将 Luma 项目地址写到系统剪贴板。

<img src="moments-android.png" width="29%" alt="Android 图鉴入口"> <img src="moments-code.png" width="29%" alt="触屏输入验证码"> <img src="moments-loaders.png" width="29%" alt="深色模式下暂停加载动效">

## 在应用中使用

每个控件持有自己的状态。在视图外创建一次，每帧按稳定顺序调用 `show`，传入逻辑像素矩形。控件以 240 × 124 为设计尺寸，在矩形内居中等比缩放。缩放同时作用于绘制和命中区域。可以在首次绘制前设置 `on`、`value` 等初值。

```rust
use luma_ui::{Rect, Ui, moments::{InkSwitch, Loader, LoaderClock}};
use std::time::Duration;

#[derive(Default)]
struct Preview {
    active: InkSwitch,
    clock: LoaderClock,
}

impl Preview {
    fn show(&mut self, ui: &mut Ui) {
        let area = ui.content_bounds();
        let toggle = Rect::new(area.x, area.y, 240., 124.);
        if self.active.show(ui, toggle) {
            println!("运行状态 {:?}", self.active.on);
        }
        let period = if self.active.on {
            Duration::from_millis(1600)
        } else {
            Duration::ZERO
        };
        let phase = self.clock.phase(ui, period);
        let icon = Rect::new(area.x + 240., area.y + 32., 60., 60.);
        Loader::TideRing.draw(ui, icon, phase, ui.theme.accent);
    }
}
```

`LoaderClock` 用帧时间计算进度。多个加载器共用一次 `phase` 调用即可同步。周期为零时暂停，也可以直接给 `draw` 传入 0 到 1 之间的进度。自定义宿主需要遵守 `Context::render` 的重绘请求和 `Context::redraw_after()` 的定时唤醒。使用 `MotionMode::Reduced` 时，弹簧立即到达目标，循环加载静止，长按确认仍需按满规定时间。

## 交互控件

以下类型均从 `luma_ui::moments` 导入。完整用例见[图鉴源码](../demo/moments.rs)。

| 基础控件 | 类型 | 操作或状态 |
| --- | --- | --- |
| 墨滴开关 | `InkSwitch` | 切换 `on`，拨块和液面各自回弹 |
| 刻度旋钮 | `DetentDial` | 环形拖动或滚轮调节 `value`，范围 0 到 10 |
| 长按确认 | `HoldConfirm` | 按住 1.1 秒触发一次，移出取消 |
| 滚轮步进器 | `OdometerStepper` | 点按加减，长按加速，范围 0 到 99 |
| 翻页标签 | `LeafTabs` | 传入标签和各自的七个数据点，读取 `selected` |
| 潮汐进度 | `TideProgress` | `value` 范围 0 到 1，点按增加 0.25，满后再点归零 |

| 图形交互 | 类型 | 操作或状态 |
| --- | --- | --- |
| 磁吸点阵 | `MagnetGrid` | 指针或触摸位置吸引附近的点 |
| 果冻方块 | `JellyCube` | 拖动形变，松开回弹 |
| 融合水滴 | `MergeDrops` | 拖近时两滴相连，读取 `merged` |
| 涟漪画板 | `RipplePad` | 按住蓄力，在松开的位置扩散 |
| 花朵开关 | `BloomToggle` | `on` 控制花瓣依次开合 |

| 手势与物理 | 类型 | 操作或状态 |
| --- | --- | --- |
| 滑动确认 | `SwipeConfirm` | 从左侧圆钮开始，拖到右端再松开 |
| 下拉刷新 | `PullRefresh` | 达到阈值后松开，返回触发信号，更新 `count` |
| 弹弦 | `ElasticString` | 拉动弦的任意位置，松开后振幅逐渐减小 |
| 多米诺 | `DominoRow` | 点击依次倒下或反向复位，读取 `fallen` |
| 翘板开关 | `RockerSwitch` | 按压翻转，读取 `on` |
| 波形拖动 | `ScrubWave` | 传入振幅切片，读取 `playing` 和归一化的 `position` |
| 吸附网格 | `SnapGrid` | 拖放或悬停后按方向键，读取 `cell` 列和行 |
| 扇形菜单 | `RadialMenu` | 传入四个标签，选中后返回 `Some(索引)` |
| 步骤条 | `StepTrack` | 点击步骤或前进、后退，`step` 范围 0 到 3 |
| 呼吸球 | `BreathOrb` | 单击暂停或继续八秒呼吸周期 |

| 操作反馈 | 类型 | 操作或状态 |
| --- | --- | --- |
| 复制按钮 | `CopyButton` | 将传入的文本交给宿主。自定义宿主用 `take_copied_text()` 取出 |
| 点赞爆发 | `LikeBurst` | 切换 `liked`，同步更新 `count` |
| 纸飞机发送 | `PaperPlane` | 起飞时返回 `true`，业务层处理发送 |
| 下载进度环 | `DownloadRing` | 返回 `TransferAction::Start` 或 `Cancel`，由宿主更新 `progress` |
| 验证码输入 | `CodeShake` | 传入四位数字校验函数，成功时返回 `true` |
| 通知铃 | `BellToggle` | 切换 `on`，铃身摆动，徽标弹出 |

| 表单输入 | 类型 | 操作或状态 |
| --- | --- | --- |
| 划线清单 | `StrokeChecklist` | 三个任务标签，读取 `checked` |
| 石子评分 | `PebbleRating` | 悬停预览，点击写入 1 到 5 的 `rating` |
| 档位滑块 | `NotchSlider` | 拖动后吸附到五个档位之一，读取 `index` |
| 密码强度 | `StrengthMeter` | 按字符种类和长度演示四段评分，仅使用测试字符 |
| 标签输入 | `ChipInput` | 回车或加号添加，自动去重，输入为空时退格删末项 |
| 方案卡片 | `PlanPicker` | 传入三组名称和价格，读取 `index` |

| 多彩控件 | 类型 | 操作或状态 |
| --- | --- | --- |
| 色轮 | `HueOrbit` | 环形选择 12 种色相，通过 `color()` 取值 |
| 拉绳灯 | `PullCordLamp` | 下拉绳子后松开，切换 `on` |
| 抛硬币 | `FlipCoin` | 点击抛起，读取 `sun` 获取日月面，仅用于视觉演示 |

## 加载动效

图鉴可以调节颜色、大小、播放速度和暂停状态。在应用中用 `Loader::ALL` 遍历，`title()` 返回中文名称。

| 动效 | 枚举项 | 动效 | 枚举项 |
| --- | --- | --- | --- |
| 纸张折叠 | `PaperFold` | 时针 | `ClockHands` |
| 信号回转 | `SignalReturn` | 双星绕行 | `OrbitPair` |
| 潮环 | `TideRing` | 电平 | `LevelBars` |
| 叠块 | `StackBlocks` | 绕方 | `SquareLap` |
| 节拍弹跳 | `MetronomeDot` | 摆锤 | `Pendulum` |
| 浮字 | `RisingWords` | 回字 | `NestedSquares` |
| 点阵波 | `DotField` | 缺环 | `GapRing` |
| 翻转沙漏 | `SandTurn` | 方阵蛇 | `PixelSnake` |
| 文稿骨架 | `DraftCard` | 翻块 | `FlipTile` |

## 来源

交互设计参考观默维护的 [UI Moments](https://github.com/guanmo-ai/ui-moments) 原创系列，保留其 [MIT 许可](../src/moments/LICENSE.ui-moments)。Luma 用 Rust 原生绘制，沿用当前主题、输入和帧调度。范围为上述 54 项，未引入第三方示例合集或网页代码导出功能。

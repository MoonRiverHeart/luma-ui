# Atlas 百万星表与控件压测

[示例源码](../examples/atlas/main.rs) · [星表和布局](../examples/atlas/catalog.rs) · [回放和统计](../examples/atlas/bench.rs)

![Atlas 百万星表](atlas.png)

## 打开应用

```sh
cargo run --locked --release --example atlas
```

应用在内存中生成 1,000,000 条模拟恒星记录。左侧有 10 个天区、1,000 个分区和 3 条观测记录。每区包含 1,000 颗星。选择天区或记录可跳转，滚轮和滚动条可以跨区浏览。星表和图集只为可见内容创建控件。右侧可以编辑观测员、笔记、标记、曝光和颜色。按 F6 切换 Paper 和 Classic。数据只保存在当前进程中。

点击右上角的「逐项压测」，程序会在独立的星表和输入上下文中回放操作。压测期间保持窗口可见，避免移动鼠标、改变窗口大小或录屏。顶栏给出最近最多 24 个样本的帧率。完成后点击「返回星图」恢复之前的工作状态。

![逐项压测结果页](atlas-report.png)

## 自动运行与严格检查

从仓库根目录执行以下命令。使用 Release 构建，关闭调试器。将标准输出重定向为 CSV，终端仍会显示汇总和失败原因。

```sh
cargo run --locked --release --example atlas -- --bench --check > render.csv
cargo run --locked --release --example atlas -- --window-bench --check > window.csv
cargo run --locked --release --example atlas -- --bench --size 1920x1080 --frames 300 --check > fhd.csv
cargo run --locked --release --example atlas -- --bench --scale 2 --check > dense.csv
```

Windows、Linux、macOS 的桌面构建都支持这两个模式。窗口模式需要图形会话。默认逻辑尺寸为 1280 × 840，最小 1120 × 800。窗口模式采用系统缩放，离屏模式可通过 `--scale` 指定 1 到 4 倍缩放。每项默认采样 120 帧。用 `--frames` 调整采样量。

| 模式 | 每帧计时范围 | 适合回答的问题 |
| --- | --- | --- |
| `--bench` | 准备并派发输入、布局、命中注册、动画和全尺寸 CPU 像素绘制 | 框架和应用本身能在 5 ms 内完成一帧吗？ |
| `--window-bench`、界面按钮 | 上一次 `present()` 返回到本次返回，包含事件循环等待、回放、绘制、像素转换和窗口提交 | 窗口能以多快的节奏连续提交帧？ |

每项操作先用 1 帧建立命中区域，再以同一操作预热 12 帧，然后记录所有正式样本。初始化、预热和项目切换耗时单独排除，正式样本不丢弃慢帧。脚本从控件布局读取坐标，经 `Context::event` 发送鼠标、滚轮和键盘事件。每个正式样本都核对对应状态是否变化。无效操作、测试中断都会令命令失败。加上 `--check` 后，任何一帧超过 5,000,000 纳秒也会使进程返回非零退出码。

平均 FPS 采用样本数除以总秒数，最低 FPS 取最慢帧秒数的倒数。P50、P95 和 P99 使用向上取整的排序位置。门槛直接比较原始耗时，避免显示舍入造成误判。`over_5ms` 记录超时帧数，`invalid` 记录未改变状态的操作次数。窗口报告还给出绘制与提交两个阶段各自的 P95。两个分位数可能来自不同帧。

连续压测会请求下一帧。正常使用按需重绘，Atlas 的过渡动画请求间隔为 4 ms。屏幕刷新率、垂直同步、窗口合成器、硬件与系统调度都会影响实际显示。上述计时没有检测显示器物理扫描输出。

## 24 项交互

| CSV 标识 | 回放与校验 |
| --- | --- |
| Branch、Leaf、Timeline | 展开与折叠、切换树节点、选择观测记录 |
| Wheel、Thumb、Row | 滚轮移动列表、按住滚动条跨区域拖动、切换选中行 |
| Tab、Tile | 切换星表与图集、选择网格项 |
| Lens、Map | 拖动取色并画放大镜、拖动星图十字光标 |
| Toggle、Check、Segment | 切换坐标网格、星标与观测波段 |
| Slide、Inspector | 拖动普通滑块与属性检查器中的浮点滑块 |
| Red、Green、Blue、Alpha | 依次拖动 RGBA 的四个通道并校验颜色 |
| Line、Multi | 聚焦后交替插入汉字和退格，检查单行与多行编辑内容 |
| Next、Splitter、Night | 点击按钮翻页、拖动分栏、切换深浅模式 |

## 高分辨率与内存实测

2026 年 12 月 19 日在 Linux x86_64、Intel Core Ultra 5 338H、Rust 1.100 上，用同一套 Release 参数依次运行优化前后的程序。窗口测试使用 Xvfb，离屏测试按指定分辨率绘制全部物理像素。下表每行均为 24 项操作，每项预热 12 帧、采样 120 帧。所有操作都触发了预期的状态变化。

| 像素尺寸与场景 | 平均 FPS 前 → 后 | 优化后最低 FPS | 超时帧 前 → 后 | 峰值 RSS 前 → 后，MiB |
| --- | ---: | ---: | ---: | ---: |
| 1280 × 840 离屏 | 674.0 → 1470.7 | 409.4 | 0 → 0 | 25.0 → 20.8 |
| 1280 × 840 窗口 | 360.4 → 673.9 | 251.7 | 0 → 0 | 32.1 → 28.3 |
| 1920 × 1080 窗口 | 210.3 → 556.6 | 225.0 | 910 → 0 | 41.5 → 36.0 |
| 2560 × 1680 离屏，2 倍缩放 | 205.0 → 744.1 | 268.8 | 654 → 0 | 39.7 → 33.4 |
| 2560 × 1680 窗口，2 倍缩放 | 111.5 → 330.7 | 89.6 | 2880 → 497 | 59.8 → 53.1 |
| 3840 × 2160 离屏，2 倍缩放 | 116.8 → 529.2 | 154.7 | 2880 → 61 | 61.7 → 48.8 |
| 3840 × 2160 窗口，2 倍缩放 | 62.5 → 211.9 | 44.3 | 2880 → 646 | 96.8 → 83.5 |

[下载逐项数据](atlas-high-dpi.csv)。`run_max_rss_kib` 来自 Linux `/usr/bin/time` 的 `%M`，同一次运行的每行共享一个峰值。内存统计覆盖整个 Atlas 进程，包括启动和预热，不包含 Xvfb 服务。前后使用相同的百万条记录和测试顺序。优化后的默认画面与原图逐像素一致。

**2 倍缩放的窗口仍有超时。** 2560 × 1680 和 3840 × 2160 的窗口分别有 497 帧和 646 帧超过 5 ms。4K 窗口中，选择树节点、切换观测记录、切换标签和拖动分栏各有 120 帧超时。4K 离屏的 61 帧超时都发生在切换星表与图集时。另一次单独验证 Linux CI 脚本时，2560 × 1680 离屏有 1 帧用时 5.187 ms。单轮全通过不代表所有机器和负载下都能达标。

窗口测试各组均以系统缩放和逻辑窗口尺寸确定物理像素数。例如，2 倍缩放下的 1920 × 1080 窗口会提交 3840 × 2160 像素。对能复用上一帧的缓冲区，框架只转换变化区域。区域多于 64 个时，在 8 × 8 网格中分别合并，避免扫描整帧。优化前、后分别使用原版 Atlas 和增量渲染版本。报告中的窗口行包含区域合并，离屏模式不执行窗口提交。

```sh
cargo build --locked --release --example atlas --features snapshot
/usr/bin/time -f 'peak RSS %M KiB' target/release/examples/atlas --window-bench --size 1920x1080 --check
/usr/bin/time -f 'peak RSS %M KiB' target/release/examples/atlas --bench --size 1920x1080 --scale 2 --check
```

GitHub Actions 的 Linux 桌面打包任务会用 2560 × 1680 离屏模式运行 Atlas。任务摘要列出每项的 FPS、P95、最慢帧、超时帧及进程峰值 RSS。共享运行器上的超时会产生警告，操作无效或样本不完整会使任务失败。要对固定硬件执行逐帧硬性检查，请使用 `--check`。

### 第一轮基线

[第一轮数据](atlas-measurements.csv) 中的 `original` 为引入计时接口后的初始应用，`final` 为第一次优化后的应用。在 1280 × 840 窗口中，平均提交帧率从 145.4 FPS 提高到 357.0 FPS。上方截图来自独立的交互运行。高分辨率对照表使用同一台机器重新测量第一轮程序作为起点，避免跨轮次混算。

## 在自己的应用中启用增量绘制

对重复绘制相似内容的桌面应用，在 `WindowApp` 实现中让 `fn incremental(&self) -> bool` 返回 `true`。移动宿主可调用 `MobileSurface::set_incremental(true)`。离屏调用者可以持有一个 [`RetainedFrame`](../src/paint/retained.rs)。

```rust
use luma_ui::{Context, RetainedFrame};

let mut ctx = Context::default();
let mut frame = RetainedFrame::new(2560, 1680).unwrap();
let mut value = 0.5;
frame.render(&mut ctx, 2.0, |ui| {
    ui.slider(&mut value, 0.0..=1.0);
});
let rgba = frame.pixels().data();
```

每帧仍会运行界面闭包、布局、输入和动画。渲染器对照前后两次绘制操作，在发生变化的区域恢复背景并按原顺序绘制。窗口尺寸、缩放、风格或背景变化可以触发整帧更新。对可能被调用者修改的借用位图，渲染器回退到即时绘制。场景复杂且每帧整体变化时，可以继续使用普通的 `Context::render`，省去保存绘制操作的开销。

## 在自己的应用中测量

实现 [`WindowApp`](../src/desktop.rs)，用 `Window::run_app` 运行。可在 `before_frame` 注入事件并在 `draw` 绘制，在 `presented` 读取 `FrameTiming`。记录相邻两次 `submitted_at` 的差值可以得到窗口提交间隔。只在需要连续采样时调用 `ui.request_redraw()`。空闲期间没有输入的间隔会拉低连续帧率。

大列表使用 `Ui::scroll_list` 或 `Grid::visible` 限制可见行。静态图片可以交给 `viewport::CachedImage`，用 `cached_image_viewport` 复用最后一次缩放结果。`Ui::magnify_image` 始终从原始像素取样。替换源图时新建缓存。即时模式下单图额外栅格上限为 16 MiB，窗口拖动和超出上限时直接采样。增量模式保留原图，按需恢复覆盖区域，省去整张缩放副本。

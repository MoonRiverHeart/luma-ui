# Luma Retained

持有窗口与渲染循环的应用可用 `luma-retained` 管理稳定控件 ID、事件、布局和分层绘制列表。它与即时模式入口共用 `luma-ui` 的树、Dock、属性行、网格、排版和弹簧动效。仅使用即时模式时无需添加这个包。

## 最小接入

```rust
use luma_retained::{Button, FontAtlas, Layout, Panel, Widget, WidgetTree};

let mut tree = WidgetTree::new();
let mut root = Panel::new();
root.set_layout(Layout::new(0., 0., 640., 400.));
let parent = root.id();
tree.set_root(Box::new(root));

let mut save = Button::new("保存");
save.set_layout(Layout::new(16., 16., 96., 32.));
tree.add_widget(Box::new(save), parent);
let atlas = FontAtlas::new();
tree.perform_layout(&atlas);
let list = tree.generate_render_data(&atlas);
assert!(!list.is_empty());
```

示例只生成命令。要显示文字，先用 `font_atlas::initialize_atlas` 创建进程共享的字形图集，在初始化闭包内调用 `FontAtlas::try_add_font`。用 `icons::set_icons` 注册归一化线段图标，再用 `Button::set_icon` 添加前导图标。命令行按钮使用 `标题\t快捷键`，标题和快捷键单独测量和截断。

## 宿主循环

1. 用 `signals::ui_set_screen_size` 设置物理像素范围，用 `signals::ui_set_content_scale` 指定内容缩放。控件树持有物理坐标，`ScaledCanvas` 在调用共享控件时换算逻辑坐标。
2. 将 `Arc<parking_lot::Mutex<WidgetTree>>` 交给 `EventDispatcher::set_widget_tree`。输入事件先由 `dispatch_event` 路由。释放锁后调用 `signals::take_pending_callbacks`，再执行会重入 UI 的业务代码。控件的同步 Rust 回调只能用于不会重入控件树的本地状态修改。
3. 在一帧内依次调用 `perform_layout` 与 `render_at`。后者接收统一时钟，`needs_redraw` 表示是否仍有交互动效。设置 `motion_mode = luma_ui::MotionMode::Reduced` 可直接进入最终状态。
4. 依序解释裁剪和绘制命令，按图层、裁剪范围及纹理组织批次。用相同图集准备可见文字和采样数据。渲染、资源上传与应用持久化由宿主处理。

同一进程的窗口共用主题、焦点、图集、图标表和待处理事件队列。多个窗口由同一个事件循环集中派发，按控件 ID 找到目标。当前不会给每个窗口分配独立的 DPI 或聚焦上下文。

## 验证

```sh
cargo test --locked -p luma-retained
cargo clippy --locked -p luma-retained --all-targets -- -D warnings
```

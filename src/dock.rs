//! 可组合的停靠分栏和标签组。状态由应用持有，页面内容由稳定 ID 标识。
//! 使用 `Ui::dock_split`、`Ui::dock_tabs`，或直接向同一模型发送逻辑坐标事件。

use crate::{Key, Rect, Text, Theme, Ui, controls::ControlPainter, input::Kind};

/// 水平分栏按左右排列，垂直分栏按上下排列。
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal = 0,
    Vertical = 1,
}

/// 按下、移动和释放坐标都相对于同一画布，允许超出控件边界。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drag {
    Press([f32; 2]),
    Move([f32; 2]),
    Release([f32; 2]),
    Cancel,
}

#[derive(Clone, Copy, Debug)]
pub struct Panes {
    pub first: Rect,
    pub divider: Rect,
    pub second: Rect,
}

/// 分隔条与两侧的矩形共同覆盖传入区域，包括收起和极小窗口。
#[derive(Clone, Debug)]
pub struct Split {
    pub orientation: Axis,
    pub divider_thickness: f32,
    pub min_ratio: f32,
    pub max_ratio: f32,
    pub split_ratio: f32,
    grab: Option<f32>,
}

impl Split {
    pub fn new(orientation: Axis, ratio: f32) -> Self {
        let mut s = Self {
            orientation,
            divider_thickness: 4.,
            min_ratio: 0.1,
            max_ratio: 0.9,
            split_ratio: 0.5,
            grab: None,
        };
        s.set_ratio(ratio);
        s
    }

    pub fn set_limits(&mut self, min: f32, max: f32) {
        if min.is_finite() && max.is_finite() && min <= max {
            self.min_ratio = min.clamp(0., 1.);
            self.max_ratio = max.clamp(0., 1.);
            self.set_ratio(self.split_ratio);
        }
    }

    pub fn set_ratio(&mut self, ratio: f32) {
        if ratio.is_finite() {
            self.split_ratio = ratio.max(self.min_ratio).min(self.max_ratio).clamp(0., 1.);
        }
    }

    fn along(&self, [x, y]: [f32; 2]) -> f32 {
        match self.orientation {
            Axis::Horizontal => x,
            Axis::Vertical => y,
        }
    }

    pub fn layout(&self, area: Rect) -> Panes {
        let extent = self.along([area.w, area.h]);
        let size = self.divider_thickness.max(0.).min(extent);
        let start = (extent * self.split_ratio - size / 2.).clamp(0., extent - size);
        let end = start + size;
        let section = |offset: f32, size| match self.orientation {
            Axis::Horizontal => Rect::new(area.x + offset, area.y, size, area.h),
            Axis::Vertical => Rect::new(area.x, area.y + offset, area.w, size),
        };
        Panes {
            first: section(0., start),
            divider: section(start, size),
            second: section(end, extent - end),
        }
    }

    pub fn hit_area(&self, area: Rect) -> Rect {
        let d = self.layout(area).divider;
        let x = (d.x - 4.).max(area.x);
        let y = (d.y - 4.).max(area.y);
        Rect::new(
            x,
            y,
            (d.right() + 4.).min(area.right()) - x,
            (d.bottom() + 4.).min(area.bottom()) - y,
        )
    }

    pub fn dragging(&self) -> bool {
        self.grab.is_some()
    }

    /// 返回是否消费事件。保留按下时的抓取偏移，拖动首帧不会跳变。
    pub fn handle(&mut self, area: Rect, event: Drag) -> bool {
        let length = self.along([area.w, area.h]);
        let local = |[x, y]: [f32; 2]| self.along([x - area.x, y - area.y]);
        match event {
            Drag::Press(p) if length > 0. && self.hit_area(area).contains(p) => {
                self.grab = Some(local(p) - length * self.split_ratio);
            }
            Drag::Move(p) | Drag::Release(p) => {
                let Some(grab) = self.grab else { return false };
                if length > 0. {
                    self.set_ratio((local(p) - grab) / length);
                }
                if matches!(event, Drag::Release(_)) {
                    self.grab = None;
                }
            }
            Drag::Cancel => return self.grab.take().is_some(),
            _ => return false,
        }
        true
    }

    pub fn scroll(&mut self, delta: f32) {
        self.set_ratio(self.split_ratio - delta * 0.02);
    }

    pub fn paint(
        &self,
        p: &mut impl ControlPainter,
        area: Rect,
        theme: Theme,
        hover: bool,
    ) -> Panes {
        let panes = self.layout(area);
        let color = if self.dragging() {
            theme.accent
        } else if hover {
            theme.muted
        } else {
            theme.border
        };
        p.rounded(panes.divider, 0., color);
        panes
    }
}

#[derive(Clone, Debug)]
pub struct Tab<Id> {
    pub id: Id,
    pub title: String,
    pub closable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TabAction {
    Select(usize),
    /// 只请求关闭，宿主可以先确认是否保存。
    Close(usize),
    Reorder {
        from: usize,
        to: usize,
    },
    /// 离开标签栏释放，目标容器由宿主决定。
    Drop {
        index: usize,
        point: [f32; 2],
    },
}

#[derive(Clone, Copy, Debug)]
struct Grab {
    index: usize,
    start: [f32; 2],
    close: bool,
    reordered: bool,
}

/// 按页面标识切换内容，移动标签时保持当前显示的页面。
#[derive(Clone, Debug)]
pub struct Tabs<Id> {
    tabs: Vec<Tab<Id>>,
    active: usize,
    grab: Option<Grab>,
    page_press: Option<usize>,
    /// Minimum logical width per tab. Set to zero to always fit one row.
    pub min_width: f32,
    pub reorderable: bool,
    pub bar_height: f32,
    pub max_width: f32,
}

impl<Id> Default for Tabs<Id> {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active: 0,
            grab: None,
            page_press: None,
            min_width: 28.,
            reorderable: false,
            bar_height: 30.,
            max_width: 100.,
        }
    }
}

/// 在窄标签中优先保留两个全宽字的空间。实际省略仍按宿主字体的字形测量。
pub fn tab_text_size(label: Rect) -> f32 {
    (label.w * 0.5).floor().clamp(12., 15.)
}

impl<Id> Tabs<Id> {
    pub fn add(&mut self, id: Id, title: impl Into<String>, closable: bool) -> usize {
        let index = self.tabs.len();
        self.tabs.push(Tab {
            id,
            title: title.into(),
            closable,
        });
        index
    }

    pub fn items(&self) -> &[Tab<Id>] {
        &self.tabs
    }

    pub fn active(&self) -> Option<&Id> {
        self.tabs.get(self.active).map(|tab| &tab.id)
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn select(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() || index == self.active {
            return false;
        }
        self.active = index;
        true
    }

    pub fn remove(&mut self, index: usize) -> Option<Tab<Id>> {
        if index >= self.tabs.len() {
            return None;
        }
        self.grab = None;
        self.page_press = None;
        let removed = self.tabs.remove(index);
        if self.active > index {
            self.active -= 1;
        }
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
        Some(removed)
    }

    pub fn reorder(&mut self, from: usize, to: usize) -> bool {
        if from == to || from >= self.tabs.len() || to >= self.tabs.len() {
            return false;
        }
        let item = self.tabs.remove(from);
        self.tabs.insert(to, item);
        let remap = |i| {
            if i == from {
                to
            } else if from < i && i <= to {
                i - 1
            } else if to <= i && i < from {
                i + 1
            } else {
                i
            }
        };
        self.active = remap(self.active);
        if let Some(grab) = &mut self.grab {
            grab.index = remap(grab.index);
        }
        true
    }

    /// 在标签组之间转移页面，移动内容和元数据。重复目标 ID 或源缺失时不修改任何组。
    pub fn transfer_to(&mut self, destination: &mut Self, id: &Id, at: usize) -> bool
    where
        Id: PartialEq,
    {
        let Some(index) = self.tabs.iter().position(|tab| &tab.id == id) else {
            return false;
        };
        if destination.tabs.iter().any(|tab| &tab.id == id) {
            return false;
        }
        let tab = self.remove(index).unwrap();
        destination.grab = None;
        destination.page_press = None;
        destination.active = at.min(destination.tabs.len());
        destination.tabs.insert(destination.active, tab);
        true
    }

    pub fn bar(&self, area: Rect) -> Rect {
        Rect::new(area.x, area.y, area.w, self.bar_height.min(area.h))
    }

    pub fn content(&self, area: Rect) -> Rect {
        let bar = self.bar(area);
        Rect::new(area.x, bar.bottom(), area.w, area.h - bar.h)
    }

    // Page boundaries follow the selection. This keeps keyboard navigation,
    // programmatic selection, resize and page transfer on the same geometry.
    fn page(&self, area: Rect) -> (std::ops::Range<usize>, f32, f32) {
        let count = self.tabs.len();
        let min = self.min_width.clamp(0., self.max_width.max(0.));
        let paged = count > 1 && area.w < min * count as f32;
        let arrow = if paged { 22_f32.min(area.w * 0.25) } else { 0. };
        let space = (area.w - arrow * 2.).max(0.);
        let slots = if paged {
            ((space / min) as usize).max(1)
        } else {
            count.max(1)
        };
        let start = self.active / slots * slots;
        let width = self.max_width.max(0.).min(space / slots as f32);
        (start..(start + slots).min(count), arrow, width)
    }

    /// Indices with visible captions, in document order.
    pub fn visible_range(&self, area: Rect) -> std::ops::Range<usize> {
        self.page(area).0
    }

    fn page_target(&self, area: Rect, point: [f32; 2]) -> Option<usize> {
        let (range, arrow, _) = self.page(area);
        if arrow == 0. || !self.bar(area).contains(point) {
            return None;
        }
        if point[0] < area.x + arrow {
            range.start.checked_sub(1)
        } else if point[0] >= area.right() - arrow && range.end < self.tabs.len() {
            Some(range.end)
        } else {
            None
        }
    }

    fn cell(&self, area: Rect, index: usize) -> Rect {
        let (range, arrow, width) = self.page(area);
        Rect::new(
            area.x + arrow + (index - range.start) as f32 * width,
            area.y,
            width,
            self.bar(area).h,
        )
    }

    fn close_rect(cell: Rect) -> Rect {
        let size = 14_f32.min(cell.h).min((cell.w - 10.).max(0.));
        Rect::new(cell.right() - size - 5., cell.cy() - size * 0.5, size, size)
    }

    pub fn hit(&self, area: Rect, point: [f32; 2]) -> Option<usize> {
        let (range, arrow, width) = self.page(area);
        let x = point[0] - area.x - arrow;
        if width <= 0. || x < 0. || x >= area.w - 2. * arrow || !self.bar(area).contains(point) {
            return None;
        }
        let index = range.start + (x / width) as usize;
        range.contains(&index).then_some(index)
    }

    fn close_hit(&self, area: Rect, index: usize, point: [f32; 2]) -> bool {
        self.tabs[index].closable && Self::close_rect(self.cell(area, index)).contains(point)
    }

    pub fn dragging(&self) -> bool {
        self.grab.is_some() || self.page_press.is_some()
    }

    /// 按下和释放都位于关闭按钮才触发关闭。支持同帧内完成拖拽。
    pub fn handle(&mut self, area: Rect, event: Drag) -> Option<TabAction> {
        match event {
            Drag::Press(point) => {
                self.page_press = self.page_target(area, point);
                self.grab = self.hit(area, point).map(|index| Grab {
                    index,
                    start: point,
                    close: self.close_hit(area, index, point),
                    reordered: false,
                });
            }
            Drag::Move(point) | Drag::Release(point) => {
                if let Some(target) = self.page_press {
                    if matches!(event, Drag::Release(_)) {
                        self.page_press = None;
                        if self.page_target(area, point) == Some(target) && self.select(target) {
                            return Some(TabAction::Select(target));
                        }
                    }
                    return None;
                }
                let grab = self.grab?;
                let release = matches!(event, Drag::Release(_));
                if release {
                    self.grab = None;
                }
                let Some(index) = self.hit(area, point) else {
                    if release && !grab.close && !self.bar(area).contains(point) {
                        return Some(TabAction::Drop {
                            index: grab.index,
                            point,
                        });
                    }
                    return None;
                };
                if self.reorderable
                    && !grab.close
                    && index != grab.index
                    && (point[0] - grab.start[0]).abs() >= 8.
                {
                    self.reorder(grab.index, index);
                    if let Some(g) = &mut self.grab {
                        g.start = point;
                        g.reordered = true;
                    }
                    return Some(TabAction::Reorder {
                        from: grab.index,
                        to: index,
                    });
                }
                if release
                    && !grab.reordered
                    && index == grab.index
                    && grab.close == self.close_hit(area, index, point)
                {
                    if grab.close {
                        return Some(TabAction::Close(index));
                    }
                    if self.select(index) {
                        return Some(TabAction::Select(index));
                    }
                }
            }
            Drag::Cancel => {
                self.grab = None;
                self.page_press = None;
            }
        }
        None
    }

    /// 共享标签几何和装饰，回调交给宿主的字体系统排版。
    pub fn paint<P: ControlPainter>(
        &self,
        p: &mut P,
        area: Rect,
        t: Theme,
        hovered: Option<usize>,
        mut label: impl FnMut(&mut P, Rect, &str, bool),
    ) -> Rect {
        let content = self.content(area);
        p.rounded(self.bar(area), 0., t.surface);
        p.rounded(content, 0., t.background);
        let (range, arrow, _) = self.page(area);
        if arrow > 0. {
            let y = self.bar(area).cy();
            let d = (arrow * 0.2).min(self.bar(area).h * 0.25);
            for (x, direction, enabled) in [
                (area.x + arrow * 0.5, -1., range.start > 0),
                (area.right() - arrow * 0.5, 1., range.end < self.tabs.len()),
            ] {
                let dx = direction * d * 0.55;
                p.line(
                    &[(x - dx, y - d), (x + dx, y), (x - dx, y + d)],
                    1.6,
                    if enabled { t.text } else { t.border },
                );
            }
        }
        for index in range {
            let tab = &self.tabs[index];
            let cell = self.cell(area, index);
            let active = index == self.active;
            let face = if active {
                t.soft
            } else if hovered == Some(index) {
                t.border
            } else {
                t.surface
            };
            p.control(cell.inset(1.), 4., face);
            if active && p.style().control_radius.is_none() && cell.h >= 2. {
                let margin = 8_f32.min(cell.w * 0.2);
                p.rounded(
                    Rect::new(
                        cell.x + margin,
                        cell.bottom() - 2.,
                        cell.w - 2. * margin,
                        2.,
                    ),
                    1.,
                    t.accent,
                );
            }
            let margin = ((cell.w - 30.) * 0.5).clamp(2., 5.);
            let mut text = Rect::new(cell.x + margin, cell.y, cell.w - margin * 2., cell.h);
            if tab.closable {
                let r = Self::close_rect(cell);
                text.w = (r.x - text.x - 2.).max(0.);
                let d = r.w * 0.27;
                for sign in [-1., 1.] {
                    p.line(
                        &[
                            (r.cx() - d, r.cy() + d * sign),
                            (r.cx() + d, r.cy() - d * sign),
                        ],
                        1.5,
                        t.muted,
                    );
                }
            }
            if text.w > 0. {
                label(p, text, &tab.title, active);
            }
        }
        content
    }
}

impl Ui<'_> {
    /// 返回分隔条两侧的可用区域，子面板可继续递归分栏。
    pub fn dock_split(&mut self, area: Rect, split: &mut Split) -> Panes {
        let hit = split.hit_area(area);
        let response = self.input.register(hit, Kind::Drag);
        for &(_, event) in self.input.drags.iter().filter(|(id, _)| *id == response.id) {
            split.handle(area, event);
        }
        for &(_, key) in self.input.keys.iter().filter(|(id, _)| *id == response.id) {
            split.set_ratio(match key {
                Key::Left => split.split_ratio - 0.01,
                Key::Right => split.split_ratio + 0.01,
                Key::Home => split.min_ratio,
                Key::End => split.max_ratio,
                _ => continue,
            });
        }
        if response.hover {
            split.scroll(self.scroll_delta());
        }
        let panes = split.paint(
            &mut self.paint,
            area,
            self.theme,
            response.hover || response.ring,
        );
        if hit != split.hit_area(area) {
            self.request_redraw();
        }
        panes
    }

    /// 返回内容区域及本帧最后一次标签动作。宿主可通过 tabs.active() 选择页面。
    pub fn dock_tabs<Id>(&mut self, area: Rect, tabs: &mut Tabs<Id>) -> (Rect, Option<TabAction>) {
        let response = self.input.register(tabs.bar(area), Kind::Drag);
        let mut action = None;
        for &(_, event) in self.input.drags.iter().filter(|(id, _)| *id == response.id) {
            action = tabs.handle(area, event).or(action);
        }
        for &(_, key) in self.input.keys.iter().filter(|(id, _)| *id == response.id) {
            let index = match key {
                Key::Left => tabs.active.saturating_sub(1),
                Key::Right => tabs.active + 1,
                Key::Home => 0,
                Key::End => tabs.items().len().saturating_sub(1),
                _ => continue,
            };
            if tabs.select(index) {
                action = Some(TabAction::Select(index));
            }
        }
        let hovered = self.input.pointer.and_then(|point| tabs.hit(area, point));
        let t = self.theme;
        let content = tabs.paint(
            &mut self.paint,
            area,
            t,
            hovered,
            |p, rect, title, active| {
                p.text(
                    rect,
                    title,
                    Text::new(tab_text_size(rect), if active { t.text } else { t.muted }).center(),
                );
            },
        );
        if self.motion_mode() == crate::MotionMode::Expressive && tabs.active().is_some() {
            let r = self.animate_rect(("tab", response.id), tabs.cell(area, tabs.active));
            self.paint.rounded(
                Rect::new(r.x + 5., r.bottom() - 3., (r.w - 10.).max(0.), 2.),
                1.,
                t.accent,
            );
        }
        if response.ring
            && tabs.active().is_some()
            && let Some(path) = tabs.cell(area, tabs.active).inset(1.).rounded_path(
                self.style()
                    .radius(tabs.cell(area, tabs.active).inset(1.), 4.),
            )
        {
            self.paint.stroke(&path, 1.5, t.accent);
        }
        (content, action)
    }
}

//! 以稳定键标识节点的树视图。标签和业务数据留在宿主，树负责层级、
//! 展开状态、选择与可视行。即时界面可用 [Ui::tree]，保留式宿主可用
//! [Tree::layout]、[Tree::activate] 和 [TreeRow::paint] 连接自己的事件与文字系统。

use crate::{Rect, Text, Theme, Ui, controls::ControlPainter, mix};
use std::{
    collections::{HashMap, HashSet},
    hash::Hash,
};

pub const ROW_HEIGHT: f32 = 24.;
pub const INDENT: f32 = 20.;

struct Node<K> {
    parent: Option<K>,
    depth: usize,
    children: Vec<K>,
    // 允许节点在子项按需加载前显示展开按钮。
    branch: bool,
    expanded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeAction<K> {
    Selected(K),
    Toggled(K, bool),
}

/// 树维护主选中项和一组被标记的键。折叠保留选择，移除子树清理其中所有标记。
pub struct Tree<K> {
    roots: Vec<K>,
    nodes: HashMap<K, Node<K>>,
    selected: Option<K>,
    marked: HashSet<K>,
    visible: Vec<(K, usize)>,
    dirty: bool,
    first: usize,
}

impl<K> Default for Tree<K> {
    fn default() -> Self {
        Self {
            roots: Vec::new(),
            nodes: HashMap::new(),
            selected: None,
            marked: HashSet::new(),
            visible: Vec::new(),
            dirty: false,
            first: 0,
        }
    }
}

impl<K: Copy + Eq + Hash> Tree<K> {
    /// 父节点必须已存在，拒绝重复键、自引用和悬空的父子关系。
    pub fn insert(&mut self, id: K, parent: Option<K>) -> bool {
        if self.nodes.contains_key(&id) {
            return false;
        }
        let depth = if let Some(key) = parent {
            let Some(node) = self.nodes.get_mut(&key) else {
                return false;
            };
            node.children.push(id);
            node.depth + 1
        } else {
            self.roots.push(id);
            0
        };
        self.nodes.insert(
            id,
            Node {
                parent,
                depth,
                children: Vec::new(),
                branch: false,
                expanded: false,
            },
        );
        self.dirty = true;
        true
    }

    pub fn contains(&self, id: K) -> bool {
        self.nodes.contains_key(&id)
    }

    pub fn roots(&self) -> &[K] {
        &self.roots
    }

    pub fn children(&self, id: K) -> &[K] {
        self.nodes.get(&id).map_or(&[], |node| &node.children)
    }

    pub fn depth(&self, id: K) -> Option<usize> {
        Some(self.nodes.get(&id)?.depth)
    }

    pub fn parent(&self, id: K) -> Option<K> {
        self.nodes.get(&id)?.parent
    }

    /// 返回整棵已删除子树的键，便于释放宿主的标签、回调和绑定。
    pub fn remove(&mut self, id: K) -> Vec<K> {
        let Some(root) = self.nodes.remove(&id) else {
            return Vec::new();
        };
        let siblings = if let Some(key) = root.parent {
            &mut self.nodes.get_mut(&key).unwrap().children
        } else {
            &mut self.roots
        };
        siblings.retain(|key| *key != id);
        let mut removed = vec![id];
        let mut stack = root.children;
        while let Some(key) = stack.pop() {
            removed.push(key);
            stack.extend(self.nodes.remove(&key).unwrap().children);
        }
        for &key in &removed {
            self.marked.remove(&key);
            if self.selected == Some(key) {
                self.selected = None;
            }
        }
        self.dirty = true;
        removed
    }

    pub fn set_branch(&mut self, id: K, branch: bool) {
        if let Some(node) = self.nodes.get_mut(&id) {
            node.branch = branch;
        }
    }

    pub fn is_branch(&self, id: K) -> bool {
        self.nodes
            .get(&id)
            .is_some_and(|n| n.branch || !n.children.is_empty())
    }

    pub fn set_expanded(&mut self, id: K, expanded: bool) {
        if let Some(node) = self.nodes.get_mut(&id) {
            self.dirty |= node.expanded != expanded;
            node.expanded = expanded;
        }
    }

    pub fn is_expanded(&self, id: K) -> bool {
        self.nodes.get(&id).is_some_and(|n| n.expanded)
    }

    pub fn selected(&self) -> Option<K> {
        self.selected
    }

    pub fn set_selected(&mut self, id: Option<K>) {
        if id.is_some_and(|key| !self.contains(key)) {
            return;
        }
        self.selected = id;
        self.marked.clear();
        self.marked.extend(id);
    }

    /// 多选宿主可单独变更一个节点的标记。
    pub fn set_marked(&mut self, id: K, marked: bool) {
        if !self.contains(id) {
            return;
        }
        if marked {
            self.marked.insert(id);
        } else {
            self.marked.remove(&id);
            if self.selected == Some(id) {
                self.selected = None;
            }
        }
    }

    pub fn is_marked(&self, id: K) -> bool {
        self.marked.contains(&id)
    }

    /// disclosure 表示激活展开按钮。叶节点的整行都可以选中。
    pub fn activate(&mut self, id: K, disclosure: bool) -> Option<TreeAction<K>> {
        if !self.contains(id) {
            return None;
        }
        Some(if disclosure && self.is_branch(id) {
            let expanded = !self.is_expanded(id);
            self.set_expanded(id, expanded);
            TreeAction::Toggled(id, expanded)
        } else {
            self.set_selected(Some(id));
            TreeAction::Selected(id)
        })
    }

    /// 只在结构或展开状态改变时重建顺序。显式栈允许很深的目录树。
    pub fn visible(&mut self) -> &[(K, usize)] {
        if self.dirty {
            self.visible.clear();
            let mut stack: Vec<_> = self.roots.iter().rev().map(|&id| (id, 0)).collect();
            while let Some((id, depth)) = stack.pop() {
                self.visible.push((id, depth));
                let node = &self.nodes[&id];
                if node.expanded {
                    stack.extend(node.children.iter().rev().map(|&key| (key, depth + 1)));
                }
            }
            self.dirty = false;
        }
        &self.visible
    }

    /// 返回区间内所有未折叠的行（含端点），与视口位置无关。
    /// 无论点击方向如何始终按展示顺序返回；任意端点已移除或隐藏则返回空切片。
    pub fn range(&mut self, anchor: K, target: K) -> &[(K, usize)] {
        let rows = self.visible();
        let Some(a) = rows.iter().position(|&(id, _)| id == anchor) else {
            return &[];
        };
        let Some(b) = rows.iter().position(|&(id, _)| id == target) else {
            return &[];
        };
        &rows[a.min(b)..=a.max(b)]
    }

    /// 为保留式宿主构造局部坐标下的行，重用布局后的最新选择和展开状态。
    pub fn row(&self, id: K, rect: Rect) -> TreeRow<K> {
        TreeRow {
            id,
            depth: self.depth(id).unwrap_or(0),
            rect,
            branch: self.is_branch(id),
            expanded: self.is_expanded(id),
            selected: self.is_marked(id),
        }
    }

    /// 下一次布局会根据最新的可见节点数和视口大小限制滚动范围。
    pub fn scroll_by(&mut self, rows: isize) {
        self.first = self.first.saturating_add_signed(rows);
    }

    /// 滚动回调可使用 Ui::scroll_list 或自有事件循环中的 Scrollbars::position。
    /// 仅对当前窗口内的节点生成绘制数据，滚动条占据独立的命中区域。
    pub fn layout(
        &mut self,
        area: Rect,
        scroll: impl FnOnce(Rect, &mut usize, usize, usize),
    ) -> TreeLayout<K> {
        let total = self.visible().len();
        let capacity = if area.h > 0. && area.w > 0. {
            ((area.h / ROW_HEIGHT).floor() as usize).max(1)
        } else {
            0
        };
        let scrollable = total > capacity && capacity > 0;
        let mut width = area.w.max(0.);
        if scrollable && area.w >= 12. {
            let track = Rect::new(area.x, area.y, area.w - 4., area.h);
            scroll(track, &mut self.first, total, capacity);
            if area.h >= 12. {
                width -= 12.;
            }
        }
        self.first = self.first.min(total.saturating_sub(capacity));
        let rows = self.visible[self.first..]
            .iter()
            .take(capacity)
            .enumerate()
            .map(|(i, &(id, depth))| {
                let indent = (depth as f32 * INDENT).min((width - 2. * INDENT).max(0.));
                let rect = Rect::new(
                    area.x + indent,
                    area.y + i as f32 * ROW_HEIGHT,
                    width - indent,
                    area.h.min(ROW_HEIGHT),
                );
                self.row(id, rect)
            })
            .collect();
        TreeLayout {
            rows,
            width,
            scrollable,
        }
    }
}

pub struct TreeLayout<K> {
    pub rows: Vec<TreeRow<K>>,
    pub width: f32,
    pub scrollable: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct TreeRow<K> {
    pub id: K,
    pub depth: usize,
    pub rect: Rect,
    pub branch: bool,
    pub expanded: bool,
    pub selected: bool,
}

/// 归一化线段图标。坐标使用 0..1 的局部范围，与字体覆盖的字符无关。
#[derive(Clone, Copy)]
pub struct TreeIcon<'a> {
    pub segments: &'a [(f32, f32, f32, f32)],
    pub color: crate::Color,
}

pub const ICON_SPACE: f32 = 22.;

/// 宿主可将任意短标签放在行尾。过窄时优先留出节点名字的空间。
pub struct TreeContent {
    pub label: Rect,
    pub badge: Option<Rect>,
}

impl<K> TreeRow<K> {
    pub fn disclosure(&self) -> Rect {
        Rect::new(
            self.rect.x,
            self.rect.y,
            self.rect.w.min(INDENT),
            self.rect.h,
        )
    }

    /// 绘制选择、悬停和展开标识。返回标签区域，文字由宿主绘制。
    pub fn paint(&self, p: &mut impl ControlPainter, t: Theme, hover: bool, down: bool) -> Rect {
        self.paint_content(p, t, hover, down, None, 0.).label
    }

    /// 图标与尾注分别可选，badge_width 是尾注的文字宽度，不含内边距。
    pub fn paint_content(
        &self,
        p: &mut impl ControlPainter,
        t: Theme,
        hover: bool,
        down: bool,
        icon: Option<TreeIcon<'_>>,
        badge_width: f32,
    ) -> TreeContent {
        let r = self.rect;
        if self.selected || hover || down {
            let amount = if down {
                0.36
            } else if self.selected {
                0.28
            } else {
                0.10
            };
            p.control(r, 5., mix(t.surface, t.accent, amount));
        }
        if self.selected && p.style().control_radius.is_none() {
            let h = (r.h - 6.).max(0.);
            p.rounded(
                Rect::new(r.x, r.cy() - h / 2., r.w.min(3.), h),
                1.5,
                t.accent,
            );
        }
        if self.branch {
            let icon = self.disclosure();
            let (x, y) = (icon.cx(), icon.cy());
            let d = 4_f32.min(icon.w * 0.25).min(icon.h * 0.25);
            let points = if self.expanded {
                [(x - d, y - d / 2.), (x, y + d / 2.), (x + d, y - d / 2.)]
            } else {
                [(x - d / 2., y - d), (x + d / 2., y), (x - d / 2., y + d)]
            };
            p.line(&points, 1.6, if self.selected { t.text } else { t.muted });
        } else if self.depth > 0 && icon.is_some() && r.w >= INDENT {
            let x = self.disclosure().cx();
            p.line(
                &[(x, r.y), (x, r.bottom())],
                1.,
                mix(t.surface, t.border, 0.65),
            );
        }
        let offset = r.w.min(INDENT + 4.);
        let mut label = Rect::new(r.x + offset, r.y, r.w - offset, r.h);
        if let Some(icon) = icon.filter(|_| label.w >= ICON_SPACE + 28. && r.h >= 16.) {
            let x = label.x - 2.;
            let y = r.cy() - 8.;
            let at = |u: f32, v: f32| (x + 16. * u, y + 16. * v);
            for &(x1, y1, x2, y2) in icon.segments {
                p.line(&[at(x1, y1), at(x2, y2)], 1.4, icon.color);
            }
            label.x += ICON_SPACE;
            label.w -= ICON_SPACE;
        }
        let width = badge_width + 14.;
        let badge = if badge_width > 0. && label.w >= width + 90. && r.h >= 18. {
            let b = Rect::new(r.right() - width - 10., r.cy() - 9., width, 18.);
            p.control(b, 6., if self.selected { t.surface } else { t.soft });
            label.w = b.x - label.x - 6.;
            Some(b)
        } else {
            None
        };
        TreeContent { label, badge }
    }
}

impl Ui<'_> {
    /// 使用现有布局区域绘制可滚动的树。调用方按键提供标签并处理业务动作。
    #[track_caller]
    pub fn tree<K: Copy + Eq + Hash, S: AsRef<str>>(
        &mut self,
        area: Rect,
        tree: &mut Tree<K>,
        mut label: impl FnMut(K) -> S,
    ) -> Option<TreeAction<K>> {
        let window = tree.layout(area, |track, first, total, cap| {
            self.scroll_list(track, first, total, cap)
        });
        let theme = self.theme;
        let mut action = None;
        for mut row in window.rows {
            row.rect = self.animate_rect((std::panic::Location::caller(), row.id), row.rect);
            let mut hot = false;
            let mut down = false;
            let mut body = row.rect;
            if row.branch {
                let sign = row.disclosure();
                if self.clickable_at(sign, |_, h, d| {
                    hot = h;
                    down = d;
                }) {
                    action = tree.activate(row.id, true);
                }
                body.x += sign.w;
                body.w -= sign.w;
            }
            if self.clickable_at(body, |_, h, d| {
                hot |= h;
                down |= d;
            }) {
                action = tree.activate(row.id, false);
            }
            let (over, press) = self.react(crate::motion::Role::Row, body, hot, down, false);
            let shift = if self.motion_mode() == crate::MotionMode::Expressive {
                if !row.selected && over + press > 0. {
                    self.paint.control(
                        row.rect,
                        5.,
                        mix(theme.surface, theme.accent, over * 0.11 + press * 0.13),
                    );
                }
                3. * over - press
            } else {
                0.
            };
            let mut text = if self.motion_mode() == crate::MotionMode::Expressive {
                row.paint(&mut self.paint, theme, false, false)
            } else {
                row.paint(&mut self.paint, theme, hot, down)
            };
            text.x += shift;
            text.w -= shift;
            if text.w > 0. {
                self.paint
                    .text(text, label(row.id).as_ref(), Text::new(14., theme.text));
            }
        }
        action
    }
}

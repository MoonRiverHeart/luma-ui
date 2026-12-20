//! Assign each world position once. Scrolling admits more of the chosen
//! source from the leading edge without swapping videos under the pointer.
use crate::{Collection, Group, Request, VideoMap, layout::Cell};
use luma_ui::{Rect, Ui};
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

pub struct Preferences {
    pub effects: bool,
    pub launch: bool,
    pub flow: bool,
    pub shadows: bool,
    pub directional: bool,
    pub directions: [Group; 4],
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            effects: true,
            launch: false,
            flow: true,
            shadows: true,
            directional: true,
            directions: Group::ALL, // drag down, up, left, right
        }
    }
}

impl Preferences {
    pub fn cycle(&mut self, index: usize) {
        let next = (self.directions[index] as usize + 1) % 4;
        let other = self
            .directions
            .iter()
            .position(|g| *g as usize == next)
            .unwrap();
        self.directions.swap(index, other);
    }

    fn bias(&self, cell: &Cell, lengths: [usize; 4]) -> Option<Group> {
        if !self.directional {
            return None;
        }
        let [col, row] = cell.grid;
        let x = col as f32 + (row & 1) as f32 * 0.5;
        let y = row as f32 * 0.8660254;
        let distance = x.abs() + y.abs();
        if distance <= 1.5 {
            return None;
        }
        // Stable thresholds keep the central mix, then gradually favor
        // the source along each drag axis. Diagonal travel combines both.
        let seed = (col as u32).wrapping_mul(0x9e3779b9) ^ (row as u32).wrapping_mul(0x85ebca6b);
        let hash = (seed ^ (seed >> 16)).wrapping_mul(0x7feb352d);
        let sample = ((hash ^ (hash >> 15)) & 65535) as f32 / 65536.;
        let weight = 0.78 * (1. - (-0.23 * (distance - 1.5)).exp());
        if sample >= weight {
            return None;
        }
        let direction = if sample * distance < y.abs() * weight {
            usize::from(y > 0.)
        } else {
            2 + usize::from(x < 0.)
        };
        let g = self.directions[direction];
        (lengths[g as usize] != 0).then_some(g)
    }

    pub fn assign(
        &self,
        cells: &mut Vec<Cell>,
        filter: Option<Group>,
        lengths: [usize; 4],
        signed_in: bool,
    ) -> [usize; 4] {
        let mut counts = [0; 4];
        cells.retain_mut(|cell| {
            if let Some(g) = filter.or_else(|| self.bias(cell, lengths)) {
                cell.group = g;
                cell.rank = cell.single_rank;
            } else if cell.rank >= lengths[cell.group as usize] {
                let g = cell.group;
                // Keep at most one status badge per repeating tile.
                if cell.rank == 0 && (!g.private() || signed_in) && lengths[g as usize] == 0 {
                    return true;
                }
                let mut public = [Group::Recommend, Group::Popular];
                if matches!(g, Group::Following | Group::Recommend) {
                    public.reverse();
                }
                if let Some(source) = public.into_iter().find(|&p| lengths[p as usize] != 0) {
                    cell.group = source;
                    cell.rank = (cell.rank + 10) % 20;
                } else {
                    return cell.rank == 0;
                }
            }
            let index = cell.group as usize;
            if lengths[index] != 0 {
                cell.rank %= lengths[index];
                counts[index] += 1;
            }
            true
        });
        counts
    }
}

/// Pins belong to world coordinates, so offscreen discs keep their identities
/// on the return trip. A BV may belong to several feeds but owns just one pin.
#[derive(Default)]
pub(super) struct Slots {
    pins: HashMap<[i64; 2], (Group, usize)>,
    taken: HashSet<String>,
}

impl Slots {
    pub fn clear(&mut self) {
        self.pins.clear();
        self.taken.clear();
    }

    /// Roll the oldest pages out in batches. Visible ranks are remapped
    /// before input is handled, so a very long pan can keep loading pages.
    pub fn trim(&mut self, group: Group, feed: &mut Collection, cells: &[Cell]) {
        if feed.items.len() <= 512 {
            return;
        }
        let mut keep = vec![false; feed.items.len()];
        for c in cells.iter().filter(|c| c.group == group) {
            keep[c.rank] = true;
        }
        let mut ranks = vec![None; feed.items.len()];
        let mut count = 0;
        let mut removed = 0;
        for (i, pinned) in keep.into_iter().enumerate() {
            if !pinned && removed < 128 {
                removed += 1;
            } else {
                ranks[i] = Some(count);
                count += 1;
            }
        }
        self.pins.retain(|_, (source, rank)| {
            if *source != group {
                return true;
            }
            if let Some(next) = ranks[*rank] {
                *rank = next;
                true
            } else {
                self.taken.remove(&feed.items[*rank].video.bv);
                false
            }
        });
        let mut ranks = ranks.into_iter();
        feed.items.retain(|_| ranks.next().unwrap().is_some());
    }

    fn pin(
        &mut self,
        cell: &mut Cell,
        groups: &[Collection; 4],
        filter: Option<Group>,
        cursors: &mut [usize; 4],
    ) -> bool {
        if let Some(&(g, rank)) = self.pins.get(&cell.grid) {
            cell.group = g;
            cell.rank = rank;
            return true;
        }
        let first = cell.group as usize;
        for shift in 0..if filter.is_some() { 1 } else { 4 } {
            let i = (first + shift) % 4;
            let items = &groups[i].items;
            let mut rank = cell.rank;
            if rank >= items.len() || self.taken.contains(&items[rank].video.bv) {
                while cursors[i] < items.len() && self.taken.contains(&items[cursors[i]].video.bv) {
                    cursors[i] += 1;
                }
                rank = cursors[i];
            }
            if let Some(item) = items.get(rank) {
                self.taken.insert(item.video.bv.clone());
                cell.group = Group::ALL[i];
                cell.rank = rank;
                self.pins.insert(cell.grid, (cell.group, rank));
                return true;
            }
        }
        false
    }
}

impl VideoMap {
    pub(super) fn unique_cells(&mut self, area: Rect) -> ([usize; 4], bool) {
        let lengths = self.groups.each_ref().map(|g| g.items.len());
        self.preferences
            .assign(&mut self.cells, self.filter, lengths, self.user.is_some());
        let mut counts = [0; 4];
        let mut badge = [false; 4];
        let mut cursors = [0; 4];
        let mut short = false;
        if self
            .cells
            .iter()
            .any(|c| !self.slots.pins.contains_key(&c.grid))
        {
            let distance =
                |c: &Cell| (c.point[0] - area.cx()).powi(2) + (c.point[1] - area.cy()).powi(2);
            self.cells
                .sort_unstable_by(|a, b| distance(a).total_cmp(&distance(b)));
            // Once a finite feed ends, allow offscreen items to re-enter on
            // another edge. Never change a visible pin or duplicate its BV.
            if !self
                .groups
                .iter()
                .enumerate()
                .any(|(i, g)| g.more && self.filter.is_none_or(|f| f as usize == i))
                && !self.pending
                && !self.slots.pins.is_empty()
            {
                let visible: HashSet<_> = self.cells.iter().map(|c| c.grid).collect();
                self.slots.pins.retain(|grid, &mut (g, i)| {
                    if visible.contains(grid) {
                        return true;
                    }
                    self.slots
                        .taken
                        .remove(&self.groups[g as usize].items[i].video.bv);
                    false
                });
            }
        }
        self.cells.retain_mut(|cell| {
            let index = cell.group as usize;
            if lengths[index] == 0 && !self.slots.pins.contains_key(&cell.grid) {
                return !std::mem::replace(&mut badge[index], true);
            }
            if !self
                .slots
                .pin(cell, &self.groups, self.filter, &mut cursors)
            {
                short = true;
                return false;
            }
            counts[cell.group as usize] += 1;
            true
        });
        (counts, short)
    }

    pub(super) fn fill_canvas(&mut self, ui: &mut Ui, short: bool) {
        if self.pending
            || self.preview
            || self.net.is_none()
            || self.expanded()
            || (self.cells.is_empty() && !short)
        {
            return;
        }
        let mut available = 0;
        let mask = std::array::from_fn(|i| {
            if self.filter.is_some_and(|f| f as usize != i) {
                return false;
            }
            let group = &self.groups[i];
            available += group.items.len();
            group.more
        });
        if !mask.contains(&true) || (!short && available > self.slots.pins.len() + 6) {
            return;
        }
        let now = ui.frame_time();
        if let Some(next) = self.next_fetch
            && next > now
        {
            ui.request_redraw_after(next - now);
            return;
        }
        self.pending = self.net.as_ref().unwrap().request(Request::More(mask));
        self.next_fetch = Some(now + Duration::from_millis(750));
        if !self.pending {
            ui.request_redraw_after(Duration::from_millis(750));
        }
    }
}

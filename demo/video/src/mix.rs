//! Assign each world position once. Scrolling admits more of the chosen
//! source from the leading edge without swapping videos under the pointer.
use crate::{Group, layout::Cell};

pub struct Preferences {
    pub effects: bool,
    pub flow: bool,
    pub shadows: bool,
    pub directional: bool,
    pub directions: [Group; 4],
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            effects: true,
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

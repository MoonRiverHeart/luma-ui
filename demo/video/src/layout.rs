//! The four feeds alternate on a continuous staggered lattice. Controls
//! share its coordinates and divert nearby rows without consuming a whole strip.
use super::{Group, camera::Camera};
use luma_ui::Rect;

pub const PITCH: f32 = 216.;
const ROW: f32 = PITCH * 0.8660254;
pub const STEP: [f32; 2] = [5. * PITCH, 4. * ROW];
pub const OVERVIEW: f32 = 0.28;
pub const MIN: f32 = 0.22;
pub const FULL: f32 = 0.34;

#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub group: Group,
    pub grid: [i64; 2],
    pub rank: usize,
    pub single_rank: usize,
    pub point: [f32; 2],
    pub diameter: f32,
    fit: f32,
    radius: f32,
}

// In the central part of the screen the projection is 1:1. Integrate
// the falling magnification towards the edge to move centers *and* shrink
// their disks. A straight tail keeps new rows entering continuously.
const FLAT: f32 = 0.40;
const SPAN: f32 = 0.80;
const DROP: f32 = 0.44;
// When a viewport is only one or two disks wide, a strong lens would
// squeeze both visible neighbors against opposite edges, leaving a hole.
fn drop_at(half: f32, zoom: f32) -> f32 {
    DROP * (half / (1.35 * PITCH * zoom)).clamp(0.32, 1.)
}
fn lens(delta: f32, half: f32, zoom: f32) -> (f32, f32) {
    let drop = drop_at(half, zoom);
    let u = delta.abs() / half;
    let a = (u - FLAT).clamp(0., SPAN);
    let tail = (u - FLAT - SPAN).max(0.);
    let x = u - drop * (0.5 * a * a / SPAN + tail);
    ((half * x).copysign(delta), 1. - drop * a / SPAN)
}
pub fn unproject(delta: f32, half: f32, zoom: f32) -> f32 {
    let drop = drop_at(half, zoom);
    let d = delta.abs() / half - FLAT;
    if d <= 0. {
        return delta;
    }
    let edge = SPAN * (1. - 0.5 * drop);
    let u = if d >= edge {
        SPAN + (d - edge) / (1. - drop)
    } else {
        2. * d / (1. + (1. - 2. * drop * d / SPAN).sqrt())
    };
    ((FLAT + u) * half).copysign(delta)
}

// A two-by-two neighborhood contains one item from each feed. The
// 10-by-8 wrapping tile still visits 20 distinct indices per source.
fn address(col: i32, row: i32) -> (Group, usize) {
    let odd = row.rem_euclid(2);
    let group = 2 * odd + col.rem_euclid(2);
    let x = (col + odd).div_euclid(2).rem_euclid(5);
    let y = row.div_euclid(2).rem_euclid(4);
    (Group::ALL[group as usize], (x + y * 5) as usize)
}

pub fn home(g: Group) -> [f32; 2] {
    match g {
        Group::Recommend => [0., 0.],
        Group::Popular => [PITCH, 0.],
        Group::Likes => [PITCH * 0.5, ROW],
        Group::Following => [-PITCH * 0.5, ROW],
    }
}

/// The drawing, input, and exclusion rectangles all come from this layout.
pub struct Controls {
    pub title: Option<Rect>,
    pub feeds: [Rect; 4],
    pub refresh: Rect,
    pub account: Rect,
    pub settings: Rect,
    pub overview: Rect,
    pub status: Rect,
    pub minus: Rect,
    pub percent: Rect,
    pub plus: Rect,
    pub badges: Rect,
    pub obstacles: [Rect; 4],
}
impl Controls {
    #[cfg(test)]
    pub fn new(bounds: Rect) -> Self {
        Self::for_window(bounds, false)
    }
    pub fn for_window(bounds: Rect, desktop: bool) -> Self {
        let wide = bounds.w > 752.;
        // Only the controls need a touch margin. Do not inset the canvas.
        let dx = if wide { 14. } else { 8. };
        let dy = if desktop {
            11.
        } else if bounds.h < 190. {
            3.
        } else {
            8.
        };
        let r = Rect::new(
            bounds.x + dx,
            bounds.y + dy,
            bounds.w - 2. * dx,
            bounds.h - 2. * dy,
        );
        let h = if r.h < 290. { 30. } else { 36. };
        let gap = if wide { 10. } else { 5. };
        let header = if wide { 134. } else { 0. };
        let reserve = if desktop { 134. } else { 0. };
        let unit = ((r.w - reserve - header + gap) / 7.).min(101.);
        let top = |x, w| Rect::new(x, r.y, w, h);
        let title = wide.then(|| top(r.x + 5., 134.));
        let feeds = std::array::from_fn(|i| top(r.x + header + i as f32 * unit, unit - gap));
        let end = if wide {
            (unit - gap).min(92.)
        } else {
            unit - gap
        };
        let settings = top(r.right() - reserve - end, end);
        let account = top(settings.x - gap - end, end);
        let refresh = top(account.x - gap - end, end);
        let bottom = |x, w| Rect::new(x, r.bottom() - h, w, h);
        let overview = bottom(r.x, 58.);
        let z = if wide { 42. } else { 32. };
        let plus = bottom(r.right() - z, z);
        let percent = bottom(plus.x - 66., 66.);
        let minus = bottom(percent.x - z, z);
        let status = bottom(
            r.x + 68.,
            (minus.x - r.x - 80.).clamp(0., if wide { 366. } else { 154. }),
        );
        let obstacles = [
            top(r.x, feeds[3].right() - r.x),
            top(refresh.x, r.right() - refresh.x),
            bottom(r.x, status.right() - r.x),
            bottom(minus.x, plus.right() - minus.x),
        ];
        Self {
            title,
            feeds,
            refresh,
            account,
            settings,
            overview,
            status,
            minus,
            percent,
            plus,
            badges: Rect::new(r.x, r.y + h + 8., r.w, r.h - 2. * h - 16.),
            obstacles,
        }
    }
}

// Compress the last row/column towards the interior before clamping its
// radius. As a center leaves the viewport the circle shrinks continuously.
fn edge_position(v: f32, start: f32, size: f32, radius: f32) -> f32 {
    let delta = v - start - size * 0.5;
    let distance = size * 0.5 - delta.abs();
    let reach = (radius * 2.1).min(size * 0.49);
    if distance >= reach {
        return v;
    }
    let shift = (radius * 0.48).min(size * 0.145);
    v - shift.copysign(delta) * (1. - super::camera::smooth(0., reach, distance))
}

pub fn edge_clearance(area: Rect, [x, y]: [f32; 2]) -> f32 {
    (x - area.x)
        .min(area.right() - x)
        .min(y - area.y)
        .min(area.bottom() - y)
        .max(0.)
}

// Edge controls only deflect the rows near them. Use the strongest field
// on each side to avoid double repulsion where two controls almost touch.
fn avoid([x, y]: [f32; 2], d: f32, area: Rect, obstacles: &[Rect]) -> ([f32; 2], f32) {
    let radius = d * 0.5;
    let x = edge_position(x, area.x, area.w, radius);
    let top = y < area.cy();
    let distance = if top { y - area.y } else { area.bottom() - y };
    let reach = (radius * 2.7 + 55.).min(area.h * 0.49);
    let edge_y = edge_position(y, area.y, area.h, radius);
    let mut push = (edge_y - y).abs();
    for r in obstacles {
        if (r.cy() < area.cy()) != top {
            continue;
        }
        let dx = (r.x - x).max(x - r.right()).max(0.);
        let side = 1. - super::camera::smooth(0., radius * 1.45 + 12., dx);
        let depth = 1. - super::camera::smooth(0., reach, distance);
        let reserved = if top {
            r.bottom() - area.y
        } else {
            area.bottom() - r.y
        };
        let shift = (reserved + 7. + radius * 0.43).min(reach * 0.55);
        push = push.max(side * depth * shift);
    }
    let y = if top { y + push } else { y - push };
    ([x, y], 2. * radius.min(clearance(area, [x, y], obstacles)))
}

fn clearance(area: Rect, [x, y]: [f32; 2], obstacles: &[Rect]) -> f32 {
    let mut clearance = edge_clearance(area, [x, y]) + 6.;
    for r in obstacles {
        let dx = (r.x - x).max(x - r.right()).max(0.);
        let dy = (r.y - y).max(y - r.bottom()).max(0.);
        if dx < clearance && dy < clearance {
            clearance = clearance.min((dx * dx + dy * dy).sqrt());
        }
    }
    (clearance - 7.).max(0.)
}

// A short landscape window must still be able to show a row when the
// camera is halfway between rows. Ease into the limit, keeping the zoom
// and drag anchors in the same coordinate system as the projected discs.
pub fn scale(area: Rect, zoom: f32) -> f32 {
    let fit = (area.w / PITCH).min((area.h - 76.) / ROW).max(FULL);
    if zoom <= fit {
        return zoom;
    }
    let extra = zoom - fit;
    fit + extra / (1. + extra / (fit * 0.32))
}

pub fn pack(camera: &Camera, area: Rect, obstacles: &[Rect], out: &mut Vec<Cell>) {
    out.clear();
    let z = scale(area, camera.zoom);
    let hx = area.w * 0.5;
    let hy = area.h * 0.5;
    let [cx, cy] = camera.center;
    let reach_x = unproject(hx + PITCH * z * 0.55, hx, z) / z;
    let reach_y = unproject(hy + PITCH * z * 0.55 + 62., hy, z) / z;
    let x0 = ((cx - reach_x) / PITCH).floor() as i32 - 1;
    let x1 = ((cx + reach_x) / PITCH).ceil() as i32;
    let y0 = ((cy - reach_y) / ROW).floor() as i32;
    let y1 = ((cy + reach_y) / ROW).ceil() as i32;
    let project = |col: i32, row: i32| {
        let x = (col as f32 + 0.5 * (row & 1) as f32) * PITCH;
        let (dx, sx) = lens((x - cx) * z, hx, z);
        let (dy, sy) = lens((row as f32 * ROW - cy) * z, hy, z);
        let size = sx.min((0.25 * sx * sx + 0.75 * sy * sy).sqrt());
        let radius = size * 104. * z;
        let (point, d) = avoid(
            [area.cx() + dx, area.cy() + dy],
            radius * 2.,
            area,
            obstacles,
        );
        (point, d, radius)
    };
    for row in y0..=y1 {
        for col in x0..=x1 {
            let (point, d, radius) = project(col, row);
            if d < 1. {
                continue;
            }
            let (group, rank) = address(col, row);
            out.push(Cell {
                grid: [
                    camera.grid_offset[0] + i64::from(col),
                    camera.grid_offset[1] + i64::from(row),
                ],
                group,
                rank,
                // A filtered feed uses every lattice position, not every
                // fourth one. A full 5 x 4 tile visits its 20 videos once.
                single_rank: (col.rem_euclid(5) + 5 * row.rem_euclid(4)) as usize,
                point,
                diameter: d,
                fit: 1.,
                radius,
            });
        }
    }
    let max_d = 208. * z;
    separate(out, max_d);
    nest_edges(out, area, obstacles, max_d);
}

// Fill the space towards the inner row. A clipped circle moves farther
// than it grows, leaving breathing room on the window side. Measure from
// the actual inner discs after the controls and neighbors have moved them.
fn nest_edges(cells: &mut Vec<Cell>, area: Rect, obstacles: &[Rect], max_d: f32) {
    const GROW: f32 = 0.82;
    let mut moves = Vec::new();
    for (index, a) in cells.iter().enumerate() {
        let [x, y] = a.point;
        let r = a.diameter * 0.5;
        let missing = a.radius - r;
        if missing < 0.1 {
            continue;
        }
        let mut horizontal = (a.radius + 1. - (x - area.x).min(area.right() - x)).max(0.);
        let mut vertical = (a.radius + 1. - (y - area.y).min(area.bottom() - y)).max(0.);
        for target in obstacles {
            let dx = (target.x - x).max(x - target.right()).max(0.);
            let dy = (target.y - y).max(y - target.bottom()).max(0.);
            if dx < a.radius + 7. && dy < a.radius + 7. {
                vertical = vertical.max(a.radius + 7. - (dx * dx + dy * dy).sqrt());
            }
        }
        horizontal = horizontal.min((area.cx() - x).abs());
        vertical = vertical.min((area.cy() - y).abs());
        let length = (horizontal * horizontal + vertical * vertical).sqrt();
        if length < 0.1 {
            continue;
        }
        let ux = horizontal.copysign(area.cx() - x) / length;
        let uy = vertical.copysign(area.cy() - y) / length;
        // Vanish continuously without allowing a newly entering sliver
        // to displace a fully visible circle.
        let limit = (length.min(missing) / GROW).min(r * 4.5);
        let mut step = limit;
        let reach = max_d * 1.85;
        let first = cells.partition_point(|b| b.point[1] < y - reach);
        for b in &cells[first..] {
            let dx = b.point[0] - x;
            let dy = b.point[1] - y;
            if dy > reach {
                break;
            }
            let toward = ux * dx + uy * dy;
            if toward <= 0. || dx.abs() > reach {
                continue;
            }
            let dist = (dx * dx + dy * dy).sqrt();
            let gap = dist - (a.diameter + b.diameter) * 0.515;
            // The gap closes both through translation along the line of
            // centers and through the growing radius. Limit both together.
            let cos = toward / dist;
            let possible = gap.max(0.) / (cos + 1.03 * GROW);
            let weight = super::camera::smooth(0., 0.35, cos)
                * super::camera::smooth(0., 0.22 * b.radius, b.diameter);
            step = step.min(limit + (possible - limit) * weight);
        }
        if step < 0.1 {
            continue;
        }
        let p = [x + ux * step, y + uy * step];
        let next = (r + GROW * step).min(clearance(area, p, obstacles));
        moves.push((index, p, 2. * next));
    }
    if !moves.is_empty() {
        for (idx, p, d) in moves {
            cells[idx].point = p;
            cells[idx].diameter = d;
        }
        // Two moving corner discs may approach the same gap.
        separate(cells, max_d);
    }
}

fn separate(out: &mut Vec<Cell>, max_d: f32) {
    // Control deflection can bring non-adjacent rows together. Project
    // once, then sweep by actual y. Compute both limits from the original
    // diameters so changing the sort order never changes the result.
    out.sort_unstable_by(|a, b| {
        a.point[1]
            .total_cmp(&b.point[1])
            .then_with(|| a.point[0].total_cmp(&b.point[0]))
    });
    for i in 0..out.len() {
        let (prev, current) = out.split_at_mut(i);
        let a = &mut current[0];
        let reach = (a.diameter + max_d) * 0.515;
        for b in prev.iter_mut().rev() {
            let dy = a.point[1] - b.point[1];
            if dy >= reach {
                break;
            }
            let dx = a.point[0] - b.point[0];
            let combined = (a.diameter + b.diameter) * 0.515;
            let dist2 = dx * dx + dy * dy;
            if dist2 < combined * combined {
                let ratio = dist2.sqrt() / combined;
                a.fit = a.fit.min(ratio);
                b.fit = b.fit.min(ratio);
            }
        }
    }
    out.retain_mut(|c| {
        c.diameter *= c.fit;
        c.fit = 1.;
        c.diameter >= 1.
    });
}

pub fn badge(area: Rect, group: Group) -> Rect {
    let cols = if area.w > 1.84 * area.h {
        4
    } else if area.h > 1.95 * area.w {
        1
    } else {
        2
    };
    let rows = 4 / cols;
    let pitch = (area.w / cols as f32).min(area.h / rows as f32).min(330.) * 0.98;
    let index = group as usize;
    Rect::new(
        area.cx() + pitch * ((index % cols) as f32 - cols as f32 * 0.5),
        area.cy() + pitch * ((index / cols) as f32 - rows as f32 * 0.5),
        pitch,
        pitch,
    )
    .inset(pitch * 0.005)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lens_roundtrips_across_the_center_shoulder_and_tail() {
        for half in [97., 320., 960.] {
            for n in -160..=160 {
                let d = n as f32 * half / 100.;
                let (projected, slope) = lens(d, half, 1.);
                assert!((unproject(projected, half, 1.) - d).abs() < 0.001);
                assert!((0.55..=1.).contains(&slope));
            }
        }
    }

    #[test]
    fn staggered_disks_stay_close_and_do_not_overlap_at_group_seams() {
        let mut camera = Camera::default();
        let mut cells = Vec::new();
        for z in [0.29, 0.35, 0.72, 1., 1.65, 2.6] {
            camera.zoom = z;
            for center in [[0., 0.], [-116., 55.], [STEP[0] - 4., STEP[1] - 7.]] {
                camera.center = center;
                for (w, h) in [(1160., 680.), (380., 568.), (780., 180.)] {
                    let area = Rect::new(16., 84., w, h);
                    pack(&camera, area, &[], &mut cells);
                    assert!(!cells.is_empty());
                    for (i, a) in cells.iter().enumerate() {
                        let mut nearest = f32::INFINITY;
                        for (j, b) in cells.iter().enumerate() {
                            if i == j {
                                continue;
                            }
                            let dist = (a.point[0] - b.point[0]).hypot(a.point[1] - b.point[1]);
                            nearest = nearest.min(dist * 2. / (a.diameter + b.diameter));
                        }
                        assert!(nearest >= 1.02, "overlap at {z} {center:?}, {nearest}");
                        assert!(edge_clearance(area, a.point) >= a.diameter * 0.5 + 0.99);
                        // The last few pixels of an entering circle shrink to
                        // zero at the edge. Check density in the interior.
                        if cells.len() > 3
                            && edge_clearance(area, a.point) > scale(area, z) * PITCH * 0.6
                        {
                            assert!(
                                nearest < 1.22,
                                "gap at {z} {center:?}, {nearest}, {w}x{h} {:?}",
                                a.point
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn edge_disc_grows_against_the_inner_disc_instead_of_sticking_to_the_window() {
        let area = Rect::new(0., 0., 800., 800.);
        for [dx, dy] in [[1., 0.], [-1., 0.], [0., 1.], [0., -1.]] {
            let disk = |distance: f32, radius: f32| Cell {
                grid: [0, 0],
                group: Group::Recommend,
                rank: 0,
                single_rank: 0,
                fit: 1.,
                point: [area.cx() + dx * distance, area.cy() + dy * distance],
                radius: 140.,
                diameter: 2. * radius,
            };
            let mut cells = vec![disk(0., 140.), disk(373., 26.)];
            separate(&mut cells, 280.);
            nest_edges(&mut cells, area, &[], 280.);
            let c = cells
                .iter()
                .find(|c| c.point != [area.cx(), area.cy()])
                .unwrap();
            let distance = (c.point[0] - area.cx()).hypot(c.point[1] - area.cy());
            assert!(distance < 272. && c.diameter > 221., "{c:?}");
            assert!(edge_clearance(area, c.point) > c.diameter * 0.5 + 10.);
            assert!((distance - 1.03 * (140. + c.diameter * 0.5)).abs() < 0.1);
        }
    }

    #[test]
    fn edge_centers_converge_as_their_disks_shrink() {
        let mut camera = Camera::default();
        let area = Rect::new(0., 0., 1440., 900.);
        let mut cells = Vec::new();
        for z in [0.35, 0.65, 1.] {
            camera.zoom = z;
            pack(&camera, area, &[], &mut cells);
            let row: Vec<_> = cells
                .iter()
                .filter(|c| c.point[1] == area.cy() && c.point[0] >= area.cx())
                .collect();
            let first = row[1].point[0] - row[0].point[0];
            let last = row.last().unwrap();
            let end = last.point[0] - row[row.len() - 2].point[0];
            assert!((first - PITCH * z).abs() < 0.001);
            assert!(end < first * 0.86 && last.diameter < row[0].diameter * 0.8);
        }
    }
}

#[cfg(test)]
mod mixed_tests {
    use super::*;
    #[test]
    fn every_source_has_a_center_and_twenty_unique_slots_in_each_period() {
        let mut counts = [[0u8; 20]; 4];
        for y in -4..4 {
            for x in -5..5 {
                let (g, n) = address(x, y);
                counts[g as usize][n] += 1;
                assert_eq!(address(x + 10, y - 8), (g, n));
                assert_ne!(address(x + 1, y).0, g);
                assert_ne!(address(x, y + 1).0, g);
                assert_ne!(address(x - 1, y - 1).0, g);
            }
        }
        assert_eq!(counts, [[1; 20]; 4]);
        let r = Rect::new(0., 0., 640., 480.);
        let mut cells = vec![];
        let mut camera = Camera::default();
        for g in Group::ALL {
            camera.center = home(g);
            pack(&camera, r, &Controls::new(r).obstacles, &mut cells);
            let cell = cells.iter().find(|c| c.point == [r.cx(), r.cy()]).unwrap();
            assert_eq!((cell.group, cell.rank), (g, 0));
        }
    }
    #[test]
    fn circles_avoid_fixed_targets_while_entering_gaps() {
        let mut cells = Vec::new();
        let mut cam = Camera::default();
        let mut gap = false;
        for (w, h) in [(384., 626.), (720., 212.), (1248., 786.), (1900., 980.)] {
            let area = Rect::new(8., 74., w, h);
            let controls = Controls::new(area);
            for z in [0.29, 0.35, 0.65, 1., 1.6, 2.6] {
                cam.zoom = z;
                for i in 0..11 {
                    cam.center = [i as f32 * 23.5 - 17., i as f32 * 25.2 - 40.];
                    pack(&cam, area, &controls.obstacles, &mut cells);
                    assert!(!cells.is_empty(), "empty at {w} {h} {z} {i}");
                    for (j, a) in cells.iter().enumerate() {
                        assert!(edge_clearance(area, a.point) >= a.diameter * 0.5 + 0.99);
                        let [x, y] = a.point;
                        for r in controls.obstacles {
                            let dx = (r.x - x).max(x - r.right()).max(0.);
                            let dy = (r.y - y).max(y - r.bottom()).max(0.);
                            assert!(dx.hypot(dy) >= a.diameter * 0.5 + 6.9);
                        }
                        gap |= w > 1000. && area.contains(a.point) && y < controls.refresh.bottom();
                        for b in &cells[j + 1..] {
                            if b.point[1] - y > 2. * PITCH * z {
                                break;
                            }
                            let dist = (x - b.point[0]).hypot(y - b.point[1]);
                            assert!(
                                dist + 0.1 >= (a.diameter + b.diameter) * 0.5,
                                "overlap at {w} {z} {a:?} {b:?}"
                            );
                        }
                    }
                }
            }
        }
        assert!(gap);
    }
}

#[cfg(test)]
mod motion_tests {
    use super::*;
    #[test]
    fn edge_motion_stays_continuous_as_a_neighbor_passes_the_boundary() {
        let mut cam = Camera::default();
        let mut current = Vec::new();
        let mut previous: Vec<Cell> = Vec::new();
        let mut worst = 0.;
        let mut pair = None;
        for (w, h) in [(1238., 802.), (390., 640.), (720., 260.)] {
            let area = Rect::new(0., 0., w, h);
            let obstacles = Controls::new(area).obstacles;
            for z in [0.78, 1., 1.6, 2.18, 2.6] {
                cam.zoom = z;
                previous.clear();
                for i in 0..336 {
                    cam.center = [(i as f32 - 182.) / z, (i as f32 * 0.63 - 54.) / z];
                    pack(&cam, area, &obstacles, &mut current);
                    for a in &current {
                        if let Some(b) = previous.iter().find(|b| b.grid == a.grid)
                            && a.diameter.min(b.diameter) > 24.
                        {
                            let change = (a.point[0] - b.point[0])
                                .hypot(a.point[1] - b.point[1])
                                .max((a.diameter - b.diameter).abs());
                            if change > worst {
                                worst = change;
                                pair = Some((w, z, i, *a, *b));
                            }
                        }
                    }
                    std::mem::swap(&mut previous, &mut current);
                }
            }
        }
        assert!(worst < 14., "jump of {worst} at {pair:?}");
    }
}

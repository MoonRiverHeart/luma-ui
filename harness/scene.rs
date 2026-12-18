use luma_ui::{Painter, Pixmap, mix};

const ROBOT: &str = ".....................@@@
....................@fWg@
....................@fgg@
.....................@@@
......................@
.....................@@@
..............@@@@@@@@@@@@@@@@
...........@@@WWWWWWWWWWWWWWaa@@@
.........@@WWWWWWWWWWWWWWWWWWWWab@@
........@WWWWWWWWWWWWWWWWWWWWWWWaab@
.......@WWWWaaaaaaaaaaaaaaaaaaWWWaab@
......@WWWaabbbbbbbbbbbbbbbbbbaaWWaab@
.....@WWaab@@@@@@@@@@@@@@@@@@@@baWaabb@
.....@Waab@%%%%%%%%%%%%%%%%%%%%@baaabb@
.....@Wab@%%%bb%%%##############@baabb@
....@@Wab@%%bb%%################@baab@@@
...@Pp@ab@%b%###################@ba@@PPp@
..@Ppp@ab@%%##ggg#######ggg#####@b@PPpppv@
..@Ppv@ab@###gfWfg#####gfWfg####@b@Pppppv@
..@ppv@ab@###gfffg#####gfffg####@b@ppvvpp@
..@ppv@ab@###gfffg#####gfffg####@b@ppvfpp@
..@ppv@ab@####gfg#######gfg#####@b@ppvvpp@
...@vv@ab@#rrr####g###g#####rrr#@b@pvvvv@
....@@@aab@########gfg#########@baa@vvv@
......@aaab@##################@baabbb@@
.......@aaab@@@@@@@@@@@@@@@@@@baabbb@
........@baaabbbbbbbbbbbbbbbbaaabbb@
.........@@baaaaaaaaaaaaaaaaaabbb@@
...........@@@bbbbbbbbbbbbbbbb@@@
@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@
@Pbbbbbbbbbbbbbbbbbp@vvv@WWWWb@@
@bpppppppppppppppppv@fff@bWWWWab@
.@ppppppppWpppppppppv@vv@@@bWWaab@
.@pppppppWWWppppppppv@@@bWW@@aaab@
.@ppppppWWWWWpppppppv@bWWWWa@aab@
..@ppppppWWWpppppppppv@WWaaa@bb@
..@pppppppWppppppppppv@bbbb@b@@
..@vvvvvvvvvvvvvvvvvvv@@@@@@b@
...@PPbbbbbbbbbbbbbbbbbbbbbb@b@
....@@@@@@@@@@@@@@@@@@@@@@@@@@";

pub(super) fn draw(p: &mut Painter, x: f32, y: f32, dark: bool) {
    let mut grid = [[0u32; 160]; 52];
    let sky = if dark { 0x171821 } else { 0xffffff };
    let tint = |t| mix(sky, if dark { 0x9184e8 } else { 0x897ce9 }, t);

    // Distant peaks fade out into the background.
    for (cx, top) in [(35, 16), (113, 14), (128, 22), (49, 23)] {
        for (d, row) in grid[top..39].iter_mut().enumerate() {
            let w = d * 4 / 3 + 1;
            for i in 0..=2 * w {
                let shade = if i < w + d / 3 { 0.16 } else { 0.29 };
                let t = if d + i % 4 < 7 { shade * 0.45 } else { shade };
                row[cx + i - w] = tint(t * ((39 - top - d) as f32 / 11.).min(1.));
            }
        }
    }
    for (x, y) in [(9, 20), (41, 6), (126, 11), (137, 32)] {
        for (i, w) in [2, 3, 6, 9, 10].into_iter().enumerate() {
            grid[y + i][x + 10 - w..x + 10 + w].fill(tint(0.13));
        }
    }
    for (x, y, c) in [
        (27, 10, 0xffbd42),
        (59, 14, 0xb690ff),
        (108, 9, 0xffbc36),
        (149, 20, 0x87d5e4),
        (30, 28, 0xffffff),
    ] {
        grid[y][x - 2..x + 3].fill(c);
        for row in &mut grid[y - 2..y + 3] {
            row[x] = c;
        }
    }

    // A grass shelf with a pixelated, crumbling edge.
    for i in 34usize..126 {
        let n = (i * 137 + i * i * 31) % 73;
        let edge = (i.abs_diff(80) / 7).pow(2);
        let top = 36 + edge / 12;
        let end = 49 - edge / 6 + n % 3;
        for (j, row) in grid[top..end].iter_mut().enumerate() {
            row[i] = match j {
                0 => 0xacf368,
                1..=3 if i.abs_diff(80) < 21 => 0x41997f,
                1 if n % 6 < 2 => 0xacf368,
                2 if n % 8 == 3 => 0xd7f68f,
                1..=3 => 0x72d66e,
                4 => 0x46ac73,
                5..=7 if j < 6 + n % 3 => 0x357d69,
                _ if j + top + 1 == end => 0x4c406b,
                _ if (i / 3 + j / 2 + i * i / 25) % 3 == 1 => 0xad7593,
                _ => 0x81567c,
            };
        }
    }

    // Three tiers of foliage per pine.
    for (cx, size) in [(44, 4), (53, 6), (109, 5), (117, 3)] {
        for row in &mut grid[29..38] {
            row[cx - 1..cx + 2].fill(0x576064);
        }
        for j in 0..3 {
            let y = 35 - j * (size - 1);
            for d in 0..=size + 2 {
                let w = (d * (size - j) + 1) / (size + 2);
                let row = &mut grid[y - size - 2 + d];
                row[cx - w..cx + w + 1].fill(0x228779);
                row[cx - w..cx + 1].fill(0x43c68b);
                row[cx - w] = 0x79e695;
                if d == size + 2 {
                    row[cx - w + 1..cx + w].fill(0x27796d);
                }
                if d % 3 == 1 {
                    row[cx - w / 2] = 0x85ec95;
                }
            }
        }
    }
    for (i, c) in [
        (38, 0xffc331),
        (49, 0xff7996),
        (59, 0xffc331),
        (99, 0xff7498),
        (103, 0xffc331),
        (114, 0xffffff),
        (122, 0xff8490),
    ] {
        let y = 34 + i % 3;
        for row in &mut grid[y..39] {
            row[i] = 0x348b67;
        }
        grid[y][i - 1..i + 2].fill(c);
        grid[y - 1][i] = c;
        grid[y + 1][i] = c;
        grid[y][i] = 0xfff7c3;
    }

    for (x, y, c) in [
        (63, 6, 0x75d7e3),
        (118, 10, 0x9e99ff),
        (48, 15, 0xffcd7e),
        (103, 14, 0xffcc6e),
        (19, 15, 0xb3aefa),
        (136, 23, 0xffffff),
    ] {
        grid[y][x] = c;
    }
    let palette = [
        0x29245b, 0x131635, 0x353265, 0xffffff, 0xe2eaff, 0xa3b3ee, 0x5642cc, 0xb8aaff, 0x8368ff,
        0xff9cac, 0x93ffff, 0x12d4ee,
    ];
    for (row, line) in grid.iter_mut().zip(ROBOT.lines()) {
        for (pixel, ch) in row[60..].iter_mut().zip(line.bytes()) {
            if let Some(index) = b"@#%WabvPprfg".iter().position(|&k| k == ch) {
                *pixel = palette[index];
            }
        }
    }

    // Nearest-neighbor scaling keeps the pixel art crisp on high-DPI screens.
    let w = (480. * p.scale()).round() as u32;
    let h = (156. * p.scale()).round() as u32;
    let Some(mut image) = Pixmap::new(w, h) else {
        return;
    };
    let xx: [usize; 161] = std::array::from_fn(|i| (i * w as usize + 80) / 160);
    let (pixels, _) = image.data_mut().as_chunks_mut::<4>();
    for (j, row) in pixels.chunks_exact_mut(w as usize).enumerate() {
        let src = &grid[(2 * j + 1) * 26 / h as usize];
        for (i, &rgb) in src.iter().enumerate() {
            if rgb != 0 {
                row[xx[i]..xx[i + 1]].fill(((rgb << 8) | 255).to_be_bytes());
            }
        }
    }
    p.image(x - 240., y - 78., &image);
}

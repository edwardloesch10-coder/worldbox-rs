//! Full-screen insides (128x96 pixels) for: Library & Studio, Community Church, Victorian Inn,
//! Town Hall, Elementary School, Water Tower. The walls, plank floor and door come from the
//! 64x48 shell; everything else is drawn pixel by pixel and sized for people about 6 px wide
//! and 9 px tall, so each room holds a crowd of 20–30.

use super::{make_interior_shell_64, Canvas};

/// Small deterministic hash, for book spines and other scattered detail.
fn hsh(x: isize, y: isize) -> usize {
    let mut v = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    v ^= v >> 29;
    v = v.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    (v >> 32) as usize
}

/// A chair or stool seen from above: 4x4 with a dark rim.
fn seat(c: &mut Canvas, x: isize, y: isize, col: u8) {
    c.rect(x, y, 4, 4, 1);
    c.rect(x + 1, y + 1, 2, 2, col);
}

/// A pew or bench seen from above: dark rim, a back rail and a seat plank.
fn bench(c: &mut Canvas, x: isize, y: isize, w: isize, back: u8, plank: u8) {
    c.rect(x, y, w, 4, 1);
    c.hline(x + 1, x + w - 2, y + 1, back);
    c.hline(x + 1, x + w - 2, y + 2, plank);
}

/// A table seen from above: dark rim, its top, and a lit top edge.
fn table(c: &mut Canvas, x: isize, y: isize, w: isize, h: isize, top: u8, edge: u8) {
    c.rect(x, y, w, h, 1);
    c.rect(x + 1, y + 1, w - 2, h - 2, top);
    c.hline(x + 1, x + w - 2, y + 1, edge);
}

/// An armchair seen from above: 6x6, dark rim, arms and back in `frame`, cushion in `cushion`.
fn armchair(c: &mut Canvas, x: isize, y: isize, frame: u8, cushion: u8) {
    c.rect(x, y, 6, 6, 1);
    c.rect(x + 1, y + 1, 4, 4, frame);
    c.rect(x + 2, y + 2, 2, 3, cushion);
}

/// A potted plant seen from above.
fn plant(c: &mut Canvas, cx: f32, cy: f32, r: f32, leaf: u8, accent: u8) {
    c.circle(cx, cy, r + 1.0, r + 1.0, 1);
    c.circle(cx, cy, r, r, leaf);
    c.set(cx as isize - 1, cy as isize - 1, accent);
    c.set(cx as isize + 1, cy as isize + 1, accent);
}

/// Rows of upright book spines between `x0..=x1`: a shelf of height 4 starting at each of `ys`.
fn book_shelves(c: &mut Canvas, x0: isize, x1: isize, ys: &[isize], cols: &[u8], board: u8) {
    for &sy in ys {
        for x in x0..=x1 {
            let h = hsh(x, sy);
            if h % 11 == 0 {
                continue;
            }
            let tall = 2 + (h % 3 != 0) as isize;
            c.vline(x, sy + 3 - tall, sy + 2, cols[(h >> 4) % cols.len()]);
        }
        c.hline(x0, x1, sy + 3, board);
    }
}

/// Library & Studio: book-lined library on the left, librarian's desk under the skylight,
/// reading tables and an armchair nook, and an art studio with easels on the right.
pub(super) fn library_studio_room() -> String {
    // 1:#1d1b29 wall_dark  2:#dfd7c8 wall_crm   3:#5c4230 wainscot   4:#cfa674 floor_a
    // 5:#c29967 floor_b    6:#472d1c mahogany   7:#2d4f82 rug_blue   8:#ebc765 rug_gold
    // 9:#d14343 book_red   a:#3aa69b book_teal  b:#f7f4eb canvas_wh  c:#e67c3e paint_or
    // d:#9ad4ff win_sky    e:#734c31 oak_mid    f:#5c9e54 plant_grn
    let mut c = make_interior_shell_64(
        &[
            "#1d1b29", "#dfd7c8", "#5c4230", "#cfa674", "#c29967", "#472d1c", "#2d4f82",
            "#ebc765", "#d14343", "#3aa69b", "#f7f4eb", "#e67c3e", "#9ad4ff", "#734c31",
            "#5c9e54",
        ],
        1,
        2,
        3,
        4,
        5,
        7,
    );
    c.s = 1;
    let books: [u8; 6] = [9, 8, 10, 12, 7, 15];
    // Skylight studio window in the middle of the north wall
    c.rect(56, 2, 16, 13, 1);
    c.rect(57, 3, 14, 11, 13);
    c.vline(63, 3, 13, 1);
    c.vline(64, 3, 13, 1);
    c.hline(57, 70, 8, 1);
    for (x, y) in [(58isize, 4isize), (59, 5), (60, 6), (66, 10), (67, 11)] {
        c.set(x, y, 11);
    }
    // Two long mahogany bookcases packed with jewel-toned volumes along the north wall
    for (bx, bw) in [(6isize, 44isize), (78, 44)] {
        c.rect(bx, 3, bw, 15, 1);
        c.rect(bx + 1, 4, bw - 2, 13, 6);
        book_shelves(&mut c, bx + 1, bx + bw - 2, &[4, 8, 12], &books, 14);
    }
    // Library ladder leaning on the west bookcase
    c.vline(42, 5, 18, 8);
    c.vline(45, 5, 18, 8);
    for y in (6..18isize).step_by(3) {
        c.hline(43, 44, y, 8);
    }
    // West wall bookcase (4 deep, spines face the room)
    c.rect(4, 24, 5, 48, 1);
    for y in 25..71isize {
        if y % 6 == 0 {
            c.hline(5, 7, y, 14);
            continue;
        }
        let h = hsh(7, y);
        c.hline(5, 6 + (h % 2) as isize, y, books[(h >> 4) % books.len()]);
    }
    // Two free-standing double-sided book stacks (4 deep, spines on both faces)
    for sy in [32isize, 46] {
        c.rect(20, sy, 26, 4, 1);
        for x in 21..45isize {
            let h = hsh(x, sy);
            if h % 9 != 0 {
                c.set(x, sy + 1, books[h % books.len()]);
            }
            if h % 7 != 0 {
                c.set(x, sy + 2, books[(h >> 5) % books.len()]);
            }
        }
    }
    // Librarian's desk under the skylight: brass lamp, stacked books, the date stamp
    seat(&mut c, 62, 19, 9);
    table(&mut c, 57, 24, 14, 6, 14, 3);
    c.rect(58, 26, 3, 2, 9);
    c.hline(58, 60, 26, 10);
    c.rect(62, 26, 3, 2, 11);
    c.set(68, 26, 8);
    c.set(68, 27, 1);
    c.set(66, 27, 1);
    // Card catalogue beside the desk
    c.rect(80, 23, 6, 5, 1);
    c.rect(81, 24, 4, 3, 14);
    c.set(82, 25, 8);
    c.set(83, 25, 8);
    // Two reading tables for six, each with a green lamp
    for tx in [20isize, 36] {
        table(&mut c, tx, 61, 12, 8, 14, 3);
        c.set(tx + 3, 63, 15);
        c.set(tx + 3, 64, 8);
        c.rect(tx + 7, 64, 3, 2, 11);
        for sx in [tx, tx + 4, tx + 8] {
            seat(&mut c, sx, 56, 9);
            seat(&mut c, sx, 70, 9);
        }
    }
    // Reading nook: royal-blue & gold rug, crimson armchair, side table with a lamp
    c.rect(5, 78, 22, 11, 7);
    c.stroke_rect(6, 79, 20, 9, 8);
    armchair(&mut c, 8, 80, 9, 8);
    c.circle(19.5, 83.0, 2.0, 2.0, 1);
    c.circle(19.5, 83.0, 1.2, 1.2, 14);
    c.set(19, 83, 8);
    // East art studio: three easels with paintings and their stools
    for (i, ex) in [84isize, 95, 106].into_iter().enumerate() {
        c.rect(ex, 26, 8, 7, 1);
        c.rect(ex + 1, 27, 6, 5, 11);
        match i {
            0 => {
                c.hline(ex + 1, ex + 6, 28, 13);
                c.hline(ex + 1, ex + 6, 31, 15);
                c.set(ex + 5, 28, 8);
            }
            1 => {
                c.circle(ex as f32 + 4.0, 29.5, 1.6, 1.6, 12);
                c.set(ex + 4, 29, 8);
            }
            _ => {
                c.rect(ex + 2, 28, 2, 2, 9);
                c.rect(ex + 4, 29, 2, 2, 10);
            }
        }
        c.vline(ex + 1, 33, 34, 1);
        c.vline(ex + 6, 33, 34, 1);
        seat(&mut c, ex + 2, 37, 14);
    }
    // Two drafting tables with sheets of paper and paint pots, stools in front
    for dx in [86isize, 103] {
        table(&mut c, dx, 50, 12, 8, 14, 3);
        c.rect(dx + 2, 52, 5, 4, 11);
        c.hline(dx + 3, dx + 5, 54, 7);
        c.set(dx + 9, 52, 9);
        c.set(dx + 9, 54, 10);
        c.set(dx + 9, 56, 12);
        seat(&mut c, dx + 4, 60, 14);
    }
    // Low paint shelf on the east wall and canvases leaning on it
    c.rect(118, 44, 5, 30, 1);
    for y in (45..73isize).step_by(3) {
        c.hline(119, 121, y, [9u8, 10, 12, 8, 7, 15][(y as usize / 3) % 6]);
    }
    for (i, x) in (88..106isize).step_by(6).enumerate() {
        c.rect(x, 71, 5, 4, 1);
        c.rect(x + 1, 72, 3, 2, [11u8, 13, 8][i % 3]);
        c.set(x + 2, 72, [9u8, 15, 12][i % 3]);
    }
    // Potted ferns
    plant(&mut c, 116.5, 84.5, 2.6, 15, 8);
    plant(&mut c, 46.5, 85.5, 2.2, 15, 9);
    c.encode()
}

/// Community Church: stained glass and a gold cross, the altar with candles, the pulpit,
/// the organ, a font, and two banks of pews either side of the centre aisle.
pub(super) fn church_room() -> String {
    // 1 dark  2 cream  3 wainscot  4/5 floor  6 dark wood  7 banner red  8 pew wood
    // 9 white  a gold  b blue glass  c red glass  d yellow glass  e green  f pewter
    let mut c = make_interior_shell_64(
        &[
            "#2a1f1a", "#efe8d8", "#9c6a3e", "#c9a06c", "#bb925e", "#5a3a24", "#9a2a2a",
            "#7a5034", "#f8f4ec", "#d9a43a", "#3a78c2", "#d8402f", "#f2c23a", "#3f7a45",
            "#b6c2ca",
        ],
        1,
        2,
        3,
        4,
        5,
        7,
    );
    c.s = 1;
    // Four arched stained-glass windows with leaded panes
    for x in [10isize, 28, 92, 110] {
        c.rect(x, 3, 9, 13, 1);
        c.rect(x + 1, 2, 7, 1, 1);
        for y in 3..15isize {
            for xx in x + 1..x + 8 {
                let k = (((xx - x) + y) / 2 + ((xx - x) - y).rem_euclid(5)) as usize;
                c.set(xx, y, [11u8, 13, 12, 14, 11, 7][k % 6]);
            }
        }
        c.vline(x + 4, 3, 14, 1);
        c.hline(x + 1, x + 7, 9, 1);
        c.set(x + 1, 3, 1);
        c.set(x + 7, 3, 1);
        c.set(x + 4, 2, 13);
    }
    // Hymn board with the day's numbers
    c.rect(42, 4, 6, 10, 6);
    c.stroke_rect(42, 4, 6, 10, 1);
    for y in [6isize, 9] {
        c.hline(44, 45, y, 9);
    }
    // Gold cross between hanging banners
    c.rect(62, 2, 5, 14, 1);
    c.rect(58, 5, 13, 4, 1);
    c.vline(63, 3, 14, 10);
    c.vline(64, 3, 14, 13);
    c.vline(65, 3, 14, 10);
    c.hline(59, 69, 6, 13);
    c.hline(59, 69, 7, 10);
    for x in [52isize, 74] {
        c.rect(x, 3, 5, 9, 7);
        c.stroke_rect(x, 3, 5, 9, 1);
        c.hline(x + 1, x + 3, 4, 10);
        c.vline(x + 2, 6, 10, 13);
        c.hline(x + 1, x + 3, 7, 13);
        c.set(x + 2, 12, 7);
    }
    // Rose window
    c.circle(84.5, 9.0, 4.0, 4.0, 1);
    c.circle(84.5, 9.0, 3.0, 3.0, 11);
    c.circle(84.5, 9.0, 1.4, 1.4, 12);
    c.set(84, 9, 13);
    // Chancel step: one edge line, open at the aisle
    c.hline(16, 53, 33, 6);
    c.hline(74, 111, 33, 6);
    // Altar with its white cloth, gold runner, cross, candles and flowers
    table(&mut c, 54, 20, 20, 6, 9, 9);
    c.hline(55, 72, 24, 10);
    c.vline(63, 21, 23, 10);
    c.vline(64, 21, 23, 10);
    c.hline(62, 65, 22, 10);
    for x in [56isize, 71] {
        c.set(x, 21, 13);
        c.set(x, 22, 10);
    }
    for fx in [50.5f32, 77.5] {
        c.circle(fx, 23.0, 2.0, 2.0, 14);
        c.set(fx as isize, 22, 12);
        c.set(fx as isize + 1, 24, 13);
    }
    // Pulpit on the left with its open Bible
    c.rect(22, 21, 8, 8, 1);
    c.rect(23, 22, 6, 6, 8);
    c.rect(23, 23, 6, 3, 9);
    c.vline(26, 23, 25, 1);
    c.set(24, 24, 15);
    c.set(27, 24, 15);
    // Baptismal font
    c.circle(38.5, 25.0, 3.2, 3.2, 1);
    c.circle(38.5, 25.0, 2.3, 2.3, 15);
    c.circle(38.5, 25.0, 1.2, 1.2, 11);
    // Organ on the right with its pipes, keys and bench
    c.rect(102, 19, 14, 8, 1);
    c.rect(103, 20, 12, 6, 6);
    for (i, x) in (103..115isize).step_by(2).enumerate() {
        c.vline(x, 20 + [2isize, 1, 0, 0, 1, 2][i % 6], 23, 15);
    }
    c.hline(103, 114, 25, 9);
    for x in (104..115isize).step_by(3) {
        c.set(x, 25, 1);
    }
    bench(&mut c, 104, 28, 10, 6, 8);
    // Two banks of pews (20 wide, four to a pew) either side of the centre aisle
    for y in [38isize, 47, 56, 65, 74, 83] {
        for x in [6isize, 28, 80, 102] {
            bench(&mut c, x, y, 20, 6, 8);
        }
    }
    for (x, y) in [(12isize, 40isize), (32, 49), (90, 58), (106, 40), (40, 67), (96, 76)] {
        c.set(x, y, [7u8, 11][(x as usize) % 2]);
    }
    // Candle stands in the front corners
    for x in [8isize, 117] {
        c.rect(x, 22, 3, 3, 1);
        c.set(x + 1, 23, 10);
        c.set(x + 1, 21, 13);
    }
    c.encode()
}

/// Victorian Inn: front desk with key rack and bell, the stone hearth with armchairs, the tap
/// bar and its stools, round tables, the banquet table, three guest beds and the staircase.
pub(super) fn inn_room() -> String {
    // 1:#221712 wall_dark  2:#e3d0b1 plaster    3:#6e4427 wainscot   4:#cca16c floor_a
    // 5:#bf945f floor_b    6:#5c6069 stone_dk   7:#8b909c stone_hi   8:#e85822 fire_or
    // 9:#ffd954 fire_gold  a:#b83535 quilt_red  b:#f7f4ed pillow_wh  c:#4a2b17 oak_dark
    // d:#7d4e2b oak_mid    e:#a85d28 rug_amber  f:#3e8048 plant_grn
    let mut c = make_interior_shell_64(
        &[
            "#221712", "#e3d0b1", "#6e4427", "#cca16c", "#bf945f", "#5c6069", "#8b909c",
            "#e85822", "#ffd954", "#b83535", "#f7f4ed", "#4a2b17", "#7d4e2b", "#a85d28",
            "#3e8048",
        ],
        1,
        2,
        3,
        4,
        5,
        14,
    );
    c.s = 1;
    // Key rack behind the front desk, two rows of brass keys
    c.rect(8, 4, 15, 8, 1);
    c.rect(9, 5, 13, 6, 12);
    for x in (10..21isize).step_by(2) {
        for y in [5isize, 8] {
            c.set(x, y, 13);
            c.set(x, y + 1, 9);
        }
    }
    // Grandfather clock
    c.rect(32, 3, 6, 15, 1);
    c.rect(33, 4, 4, 13, 13);
    c.rect(33, 4, 4, 4, 11);
    c.set(34, 5, 1);
    c.set(35, 6, 1);
    c.vline(35, 9, 14, 9);
    c.set(35, 15, 9);
    // River-stone hearth & crackling fireplace in the middle of the north wall
    c.rect(50, 2, 28, 16, 1);
    for y in 3..17isize {
        for x in 51..77isize {
            let edge = (x + (y / 3) * 2) % 4 == 0 || y % 3 == 0;
            let h = hsh(x / 4 + (y / 3) * 7, y / 3);
            c.set(x, y, if edge { 1 } else if h % 3 == 0 { 7 } else { 6 });
        }
    }
    c.rect(49, 5, 30, 2, 13);
    c.hline(49, 78, 5, 3);
    c.set(54, 4, 9);
    c.set(73, 4, 11);
    c.rect(57, 9, 14, 9, 1);
    c.rect(58, 11, 12, 6, 8);
    for (x, h) in [(59isize, 3isize), (61, 4), (63, 5), (65, 4), (67, 3)] {
        c.vline(x, 16 - h, 15, 9);
    }
    c.hline(58, 69, 16, 12);
    c.rect(54, 18, 20, 2, 7);
    // Window with red curtains, and a framed landscape
    c.rect(88, 4, 9, 10, 1);
    c.rect(89, 5, 7, 8, 11);
    c.rect(89, 9, 7, 4, 15);
    c.vline(92, 5, 12, 1);
    c.hline(89, 95, 8, 1);
    c.vline(87, 3, 14, 10);
    c.vline(97, 3, 14, 10);
    c.rect(105, 5, 12, 8, 13);
    c.rect(106, 6, 10, 6, 11);
    c.rect(106, 9, 10, 3, 15);
    c.set(113, 7, 9);
    // Front desk with the guest book and the brass bell
    table(&mut c, 8, 22, 14, 6, 13, 12);
    c.rect(10, 24, 4, 2, 11);
    c.set(12, 24, 1);
    c.set(18, 24, 12);
    c.set(18, 25, 9);
    // Amber hearth rug with two armchairs facing the fire
    c.rect(56, 23, 16, 6, 14);
    c.stroke_rect(57, 24, 14, 4, 9);
    armchair(&mut c, 48, 23, 12, 10);
    armchair(&mut c, 74, 23, 12, 10);
    // Tap bar along the west wall, its taps and bottles, and the bar stools
    c.rect(10, 36, 5, 34, 1);
    c.rect(11, 37, 3, 32, 13);
    for (i, y) in (38..68isize).step_by(3).enumerate() {
        c.set(12, y, [9u8, 10, 15, 11, 7][i % 5]);
    }
    c.rect(4, 36, 4, 34, 12);
    for (i, y) in (37..69isize).step_by(2).enumerate() {
        c.set(5, y, [10u8, 15, 11, 9][i % 4]);
        c.set(6, y, [15u8, 9, 10, 11][i % 4]);
    }
    for y in (37..68isize).step_by(6) {
        seat(&mut c, 18, y, 12);
    }
    // Three round tables for four, staggered
    for (cx, cy) in [(34.5f32, 42.5f32), (34.5, 70.5), (50.5, 58.5)] {
        c.circle(cx, cy, 4.2, 4.2, 1);
        c.circle(cx, cy, 3.2, 3.2, 13);
        c.set(cx as isize - 1, cy as isize - 1, 11);
        c.set(cx as isize + 1, cy as isize, 9);
        let (x, y) = (cx as isize, cy as isize);
        seat(&mut c, x - 10, y - 2, 12);
        seat(&mut c, x + 6, y - 2, 12);
        seat(&mut c, x - 2, y - 10, 12);
        seat(&mut c, x - 2, y + 6, 12);
    }
    // Oak banquet table with a runner, plates and candles, benches either side
    table(&mut c, 76, 44, 20, 6, 13, 3);
    c.hline(77, 94, 46, 11);
    c.hline(77, 94, 47, 11);
    c.set(85, 46, 9);
    c.set(85, 47, 8);
    bench(&mut c, 76, 39, 20, 12, 13);
    bench(&mut c, 76, 51, 20, 12, 13);
    // A fourth round table by the banquet table
    c.circle(86.5, 66.5, 4.2, 4.2, 1);
    c.circle(86.5, 66.5, 3.2, 3.2, 13);
    c.set(86, 66, 9);
    for (sx, sy) in [(76isize, 64isize), (92, 64), (84, 72), (84, 56)] {
        seat(&mut c, sx, sy, 12);
    }
    // Three guest beds on the east side, each with a nightstand and lamp
    for by in [22isize, 40, 58] {
        c.rect(112, by, 9, 15, 1);
        c.rect(113, by + 1, 7, 13, 12);
        c.rect(113, by + 1, 7, 3, 11);
        c.rect(113, by + 5, 7, 9, 10);
        c.hline(113, 119, by + 5, 11);
        c.hline(113, 119, by + 8, 9);
        c.hline(113, 119, by + 11, 9);
        c.rect(107, by + 1, 4, 4, 1);
        c.rect(108, by + 2, 2, 2, 13);
        c.set(108, by + 2, 9);
    }
    // Staircase up to the guest rooms, with its banister
    c.rect(106, 75, 16, 15, 1);
    for (i, y) in (76..89isize).step_by(3).enumerate() {
        c.rect(108, y, 13, 3, if i % 2 == 0 { 13 } else { 12 });
        c.hline(108, 120, y, 3);
    }
    c.vline(107, 76, 88, 3);
    // Potted plants
    plant(&mut c, 8.5, 84.5, 2.6, 15, 9);
    plant(&mut c, 98.5, 84.5, 2.6, 15, 10);
    c.encode()
}

/// Town Hall: the council's desks on their dais under the seal and flags, the podium, the
/// clerk's desk and filing cabinets, the relic case, the notice board, the town map, and rows
/// of public benches.
pub(super) fn town_hall_room() -> String {
    // 1 dark  2 wall  3 wainscot  4/5 floor  6 green  7 gold  8 white  9 red  a blue
    // b dark wood  c grey  d wood mid  e plant green  f paper
    let mut c = make_interior_shell_64(
        &[
            "#241c18", "#e9e2cf", "#6e4a30", "#b8875a", "#a97a50", "#2d4f3e", "#e2b64c",
            "#f4f1e8", "#8a2f2a", "#2f5d8a", "#5a3a24", "#c8c2b4", "#87593a", "#4f7d45",
            "#d8cfb8",
        ],
        1,
        2,
        3,
        4,
        5,
        6,
    );
    c.s = 1;
    // Notice board with pinned papers
    c.rect(8, 4, 16, 10, 11);
    c.rect(9, 5, 14, 8, 13);
    for (x, y, w, h) in [(10isize, 6isize, 3isize, 4isize), (14, 7, 3, 3), (18, 6, 4, 5)] {
        c.rect(x, y, w, h, 8);
        c.set(x + 1, y, 9);
        c.hline(x, x + w - 1, y + 2, 12);
    }
    // Wall clock
    c.circle(34.5, 8.5, 3.6, 3.6, 1);
    c.circle(34.5, 8.5, 2.6, 2.6, 8);
    c.vline(34, 7, 8, 1);
    c.set(35, 8, 1);
    // Town seal between two flags
    c.circle(64.0, 9.0, 6.0, 6.0, 1);
    c.circle(64.0, 9.0, 5.0, 5.0, 7);
    c.circle(64.0, 9.0, 3.4, 3.4, 6);
    c.circle(64.0, 9.0, 1.4, 1.4, 7);
    c.vline(50, 3, 17, 12);
    c.rect(51, 4, 6, 4, 9);
    c.hline(51, 56, 5, 8);
    c.vline(78, 3, 17, 12);
    c.rect(72, 4, 6, 4, 10);
    c.set(74, 5, 8);
    // Framed map of the town: forest, the river, Main Street and the square
    c.rect(96, 3, 22, 12, 11);
    c.rect(97, 4, 20, 10, 14);
    for y in 4..14isize {
        for x in 97..117isize {
            if hsh(x, y) % 4 == 0 {
                c.set(x, y, 6);
            }
        }
    }
    c.line(101, 4, 105, 13, 10);
    c.hline(97, 116, 9, 15);
    c.rect(109, 7, 4, 4, 3);
    // The dais edge, open at the aisle
    c.hline(18, 55, 34, 3);
    c.hline(72, 109, 34, 3);
    // Four council desks in a row with name plates, two chairs behind each; the gavel
    for dx in [20isize, 42, 66, 88] {
        seat(&mut c, dx + 4, 19, 6);
        seat(&mut c, dx + 12, 19, 6);
        table(&mut c, dx, 24, 20, 6, 13, 11);
        c.rect(dx + 4, 27, 4, 1, 15);
        c.rect(dx + 12, 27, 4, 1, 15);
    }
    c.set(60, 26, 7);
    c.hline(58, 59, 26, 11);
    // Podium facing the councils
    c.rect(61, 38, 6, 5, 1);
    c.rect(62, 39, 4, 3, 13);
    c.hline(62, 65, 39, 15);
    // Clerk's desk with ledger and inkwell, and the clerk's chair
    table(&mut c, 98, 37, 12, 6, 13, 11);
    c.rect(100, 39, 4, 3, 15);
    c.set(106, 40, 1);
    c.set(107, 39, 8);
    seat(&mut c, 102, 44, 6);
    // Filing cabinets on the east wall
    for fy in (22..46isize).step_by(7) {
        c.rect(117, fy, 5, 6, 1);
        c.rect(118, fy + 1, 3, 4, 12);
        c.set(119, fy + 2, 1);
    }
    // Glass case of logging-days relics: a two-man crosscut saw and a peavey
    c.rect(4, 22, 7, 24, 1);
    c.rect(5, 23, 5, 22, 15);
    c.vline(6, 25, 42, 12);
    for y in (26..42isize).step_by(2) {
        c.set(7, y, 12);
    }
    c.vline(9, 25, 42, 13);
    c.set(8, 25, 12);
    // Public benches (20 wide, four to a bench) either side of the aisle to the door
    for y in [50isize, 59, 68, 77, 86] {
        for x in [6isize, 28, 80, 102] {
            bench(&mut c, x, y, 20, 11, 13);
        }
    }
    // Potted plants
    plant(&mut c, 15.5, 25.5, 2.6, 14, 7);
    plant(&mut c, 112.5, 25.5, 2.6, 14, 9);
    c.encode()
}

/// Elementary School: chalkboard and alphabet, Ms. Rhonda's desk with its apple, two blocks
/// of pupils' desks (24 of them) either side of the aisle, globe, bookcase, cubbies, a reading
/// rug and the crayon shelf.
pub(super) fn school_room() -> String {
    // 1 dark  2 wall  3 wainscot  4/5 floor  6 chalkboard  7 red  8 white  9 desk tan
    // a brown  b blue  c red  d blue  e green  f yellow
    let mut c = make_interior_shell_64(
        &[
            "#2a1f1a", "#efe3c4", "#9c6a3e", "#d9b98a", "#ccab7c", "#2f5a44", "#b53832",
            "#f4f4ee", "#c89a5c", "#6e4a30", "#3a78c2", "#d8402f", "#2f6fb0", "#3fa35a",
            "#f2c23a",
        ],
        1,
        2,
        3,
        4,
        5,
        7,
    );
    c.s = 1;
    // Chalkboard with the day's lesson
    c.rect(44, 2, 40, 14, 10);
    c.rect(45, 3, 38, 11, 6);
    c.text(47, 5, "ABC", 8);
    c.text(61, 5, "123", 8);
    c.hline(73, 80, 6, 8);
    c.hline(73, 78, 9, 8);
    c.hline(47, 58, 11, 8);
    c.rect(76, 13, 3, 1, 8);
    // Alphabet strip and the clock
    for (i, ch) in ["A", "B", "C", "D", "E"].into_iter().enumerate() {
        c.text(8 + i as isize * 4, 6, ch, [12u8, 11, 14, 15, 13][i]);
    }
    c.circle(35.5, 8.5, 3.6, 3.6, 1);
    c.circle(35.5, 8.5, 2.6, 2.6, 8);
    c.vline(35, 7, 8, 1);
    c.set(36, 8, 1);
    // The kids' drawings
    for (i, px) in [92isize, 100, 108].into_iter().enumerate() {
        c.rect(px, 5, 6, 7, 8);
        c.stroke_rect(px, 5, 6, 7, 3);
        c.circle(px as f32 + 2.5, 7.5, 1.2, 1.2, [15u8, 12, 14][i]);
        c.hline(px + 1, px + 4, 10, [14u8, 11, 13][i]);
    }
    // Ms. Rhonda's desk with an apple, papers and a pencil cup; her chair behind
    seat(&mut c, 62, 18, 11);
    table(&mut c, 58, 23, 12, 6, 9, 8);
    c.rect(59, 25, 3, 2, 8);
    c.set(67, 25, 12);
    c.set(67, 24, 14);
    c.set(64, 25, 13);
    c.set(64, 24, 15);
    // 24 pupils' desks with their chairs: two blocks of four columns, three rows
    for y in [34isize, 47, 60] {
        for x in [18isize, 28, 38, 48, 74, 84, 94, 104] {
            c.rect(x, y, 7, 5, 1);
            c.rect(x + 1, y + 1, 5, 3, 9);
            c.set(
                x + 2 + (hsh(x, y) % 3) as isize,
                y + 2,
                [8u8, 11, 12, 14, 15][hsh(y, x) % 5],
            );
            c.rect(x + 1, y + 6, 4, 3, 1);
            c.hline(x + 2, x + 3, y + 7, [11u8, 12, 14, 15][hsh(x, y + 1) % 4]);
        }
    }
    // Globe on a stand and a low bookcase on the west wall
    c.circle(9.5, 25.5, 3.2, 3.2, 1);
    c.circle(9.5, 25.5, 2.3, 2.3, 13);
    for (x, y) in [(8isize, 24isize), (9, 24), (10, 26), (8, 26)] {
        c.set(x, y, 14);
    }
    c.rect(4, 34, 5, 38, 1);
    for y in 35..71isize {
        if y % 6 == 4 {
            c.hline(5, 7, y, 10);
            continue;
        }
        let h = hsh(5, y);
        c.hline(5, 6 + (h % 2) as isize, y, [12u8, 13, 15, 14, 11][(h >> 4) % 5]);
    }
    // Cubbies with the kids' bags on the east wall
    c.rect(118, 24, 5, 46, 1);
    for y in (25..69isize).step_by(4) {
        c.rect(119, y, 3, 3, 10);
        if hsh(116, y) % 4 != 0 {
            c.rect(119, y, 3, 2, [12u8, 11, 15, 14, 13][hsh(y, 3) % 5]);
        }
    }
    // Reading rug with cushions in the south-east corner
    c.rect(90, 78, 26, 11, 13);
    c.stroke_rect(91, 79, 24, 9, 15);
    for (i, x) in (93..112isize).step_by(5).enumerate() {
        c.rect(x, 81, 3, 3, [12u8, 14, 15, 11][i % 4]);
    }
    // Supply shelf with crayons by the west wall
    c.rect(16, 84, 22, 4, 1);
    for x in 17..37isize {
        if x % 2 == 1 {
            c.vline(x, 85, 86, [12u8, 15, 14, 11, 13, 7][(x as usize / 2) % 6]);
        } else {
            c.vline(x, 85, 86, 10);
        }
    }
    plant(&mut c, 8.5, 83.5, 2.6, 14, 15);
    c.encode()
}

/// Water Tower: the pump room under the tank: riser, three pumps with valve wheels, two filter
/// tanks, the control panel and gauges, the ladder up, Buck's workbench and the chlorine drums.
pub(super) fn water_tower_room() -> String {
    // 1 dark  2 cinder  3 mortar  4/5 concrete  6 steel  7 dark steel  8 light steel  9 red
    // a blue  b wood  c white  d pipe dark  e yellow  f green
    let mut c = make_interior_shell_64(
        &[
            "#2a2c30", "#9a9c98", "#6e706c", "#b4b2aa", "#a8a69e", "#7c8790", "#3d4650",
            "#c4ccd2", "#c8322c", "#2f6fb0", "#87593a", "#f2efe4", "#4e5860", "#f2c23a",
            "#3fa35a",
        ],
        1,
        2,
        3,
        4,
        5,
        7,
    );
    c.s = 1;
    // Cinder-block coursing on the north wall
    for y in [4isize, 8, 12] {
        c.hline(4, 123, y, 3);
    }
    for (row, y0) in [5isize, 9, 13].into_iter().enumerate() {
        let off = if row % 2 == 0 { 0 } else { 5 };
        for x in (4 + off..124).step_by(10) {
            c.vline(x, y0, y0 + 2, 3);
        }
    }
    // Control panel with status lights and a readout, flanked by pressure gauges
    c.rect(20, 3, 22, 12, 1);
    c.rect(21, 4, 20, 10, 13);
    for (i, x) in (22..32isize).step_by(2).enumerate() {
        c.set(x, 6, [15u8, 15, 14, 9, 15][i]);
    }
    c.rect(33, 5, 6, 4, 7);
    for x in (34..38isize).step_by(2) {
        c.vline(x, 6, 7, 15);
    }
    for x in (22..40isize).step_by(3) {
        c.set(x, 11, 8);
    }
    for gx in [12.5f32, 48.5, 84.5] {
        c.circle(gx, 9.0, 3.2, 3.2, 1);
        c.circle(gx, 9.0, 2.3, 2.3, 12);
        c.set(gx as isize + 1, 8, 9);
        c.set(gx as isize, 9, 1);
    }
    // Ladder up into the tank, through its hatch
    c.rect(60, 1, 9, 2, 7);
    for x in [60isize, 67] {
        c.vline(x, 2, 20, 11);
    }
    for y in (4..18isize).step_by(3) {
        c.hline(61, 66, y, 11);
    }
    // Tool board over the workbench: wrench, hammer, saw, a coil of wire
    c.rect(98, 3, 22, 12, 11);
    c.rect(99, 4, 20, 10, 3);
    c.vline(101, 5, 12, 8);
    c.rect(100, 5, 3, 1, 8);
    c.vline(105, 7, 12, 11);
    c.rect(104, 5, 3, 2, 7);
    c.rect(108, 6, 5, 2, 8);
    c.hline(108, 112, 8, 1);
    c.circle(116.0, 9.0, 2.0, 2.0, 9);
    c.set(116, 9, 3);
    // Pipe run along the foot of the north wall
    c.rect(4, 18, 52, 3, 13);
    c.hline(4, 55, 19, 6);
    for x in (10..56isize).step_by(10) {
        c.vline(x, 18, 20, 8);
    }
    // The riser: a fat steel pipe coming down into the room, on a hazard-striped plinth
    c.rect(56, 36, 17, 17, 1);
    for i in 0..15isize {
        let col = if (i / 2) % 2 == 0 { 14 } else { 1 };
        c.set(57 + i, 37, col);
        c.set(57 + i, 51, col);
        c.set(57, 37 + i, col);
        c.set(71, 37 + i, col);
    }
    c.rect(58, 38, 13, 13, 3);
    c.circle(64.0, 44.0, 6.2, 6.2, 1);
    c.circle(64.0, 44.0, 5.2, 5.2, 13);
    c.circle(64.0, 44.0, 4.0, 4.0, 6);
    c.circle(62.5, 42.5, 1.6, 1.6, 8);
    for (x, y) in [(64isize, 39isize), (64, 49), (59, 44), (69, 44)] {
        c.set(x, y, 8);
    }
    // Three pumps with motors and red valve wheels on their outlets
    for py in [28isize, 44, 60] {
        c.rect(8, py, 14, 10, 1);
        c.rect(9, py + 1, 12, 8, 13);
        c.rect(10, py + 2, 6, 6, 6);
        for x in (11..16isize).step_by(2) {
            c.vline(x, py + 2, py + 7, 7);
        }
        c.circle(18.5, py as f32 + 4.5, 2.2, 2.2, 6);
        c.set(18, py + 4, 8);
        c.rect(22, py + 3, 7, 3, 1);
        c.hline(22, 28, py + 4, 6);
        c.circle(27.0, py as f32 + 4.5, 1.8, 1.8, 9);
        c.set(27, py + 4, 1);
    }
    // Two blue filter tanks plumbed off the riser's east side
    c.rect(73, 42, 26, 3, 1);
    c.hline(73, 98, 43, 6);
    for tx in [88.5f32, 104.5] {
        c.circle(tx, 44.0, 5.6, 5.6, 1);
        c.circle(tx, 44.0, 4.6, 4.6, 10);
        c.circle(tx - 1.5, 42.5, 1.4, 1.4, 8);
        c.set(tx as isize + 2, 46, 12);
    }
    c.set(104, 39, 9);
    // Workbench with tools and the red toolbox, Buck's stool
    table(&mut c, 102, 22, 14, 6, 11, 8);
    c.hline(104, 107, 24, 8);
    c.rect(110, 24, 4, 3, 9);
    c.hline(110, 113, 24, 1);
    seat(&mut c, 107, 30, 11);
    // Rack of spare pipe lengths
    c.rect(20, 80, 22, 6, 1);
    c.rect(21, 81, 20, 4, 13);
    c.hline(21, 40, 81, 8);
    c.hline(21, 40, 83, 6);
    // Electrical breaker box on the west wall
    c.rect(4, 76, 6, 10, 1);
    c.rect(5, 77, 4, 8, 6);
    for y in (78..84isize).step_by(2) {
        c.set(6, y, 7);
        c.set(7, y, [14u8, 15, 9][(y as usize / 2) % 3]);
    }
    // Chlorine drums on a pallet
    c.rect(96, 66, 25, 19, 1);
    c.rect(97, 67, 23, 17, 11);
    for y in (69..83isize).step_by(4) {
        c.hline(97, 119, y, 1);
    }
    for dy in [71.0f32, 79.5] {
        for dx in [101.5f32, 108.5, 115.5] {
            c.circle(dx, dy, 3.3, 3.3, 1);
            c.circle(dx, dy, 2.4, 2.4, 10);
            c.set(dx as isize - 1, dy as isize - 1, 12);
        }
    }
    c.encode()
}

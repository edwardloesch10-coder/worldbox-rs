//! Insides (128x96) for: Loggers Bar, Gun Shop, Car Dealership, Antique Shop, General Store, Redwood Coffee.
//! Each room fills the screen when it is opened. The shell (walls, plank floor, door) is drawn
//! on the 64x48 grid, then everything else pixel by pixel (`c.s = 1`), sized for people about
//! 6 pixels wide and 9 tall: chairs and stools 5 across, tables for two 8x6, counters 7 deep,
//! shelves 5 deep, walkways at least 10 wide, so each room holds a crowd of 20 to 30.

#[allow(unused_imports)]
use super::{make_interior_shell_64, Canvas};
#[allow(unused_imports)]
use super::town_extras as te;
#[allow(unused_imports)]
use super::*;

/// A piece of furniture seen from above at 3/4: dark outline, a lighter top, and a darker
/// front face along the bottom `front` rows.
#[allow(clippy::too_many_arguments)]
fn block(c: &mut Canvas, x: isize, y: isize, w: isize, h: isize, outline: u8, top: u8, face: u8, front: isize) {
    c.rect(x, y, w, h, outline);
    c.rect(x + 1, y + 1, w - 2, h - 2, top);
    if front > 0 {
        c.rect(x + 1, y + h - 1 - front, w - 2, front, face);
    }
}

/// A round stool 5 across centred on `(x, y)`.
fn stool(c: &mut Canvas, x: isize, y: isize, outline: u8, seat: u8) {
    c.rect(x - 2, y - 1, 5, 3, outline);
    c.rect(x - 1, y - 2, 3, 5, outline);
    c.rect(x - 1, y - 1, 3, 3, seat);
}

/// Which side of a chair its back is on.
#[derive(Clone, Copy)]
enum Back {
    Top,
    Bottom,
    Left,
    Right,
}

/// A small chair 5x5 with its top-left at `(x, y)`, the back drawn along one side.
fn chair(c: &mut Canvas, x: isize, y: isize, outline: u8, seat: u8, back_col: u8, back: Back) {
    c.rect(x, y, 5, 5, outline);
    c.rect(x + 1, y + 1, 3, 3, seat);
    match back {
        Back::Top => c.hline(x + 1, x + 3, y + 1, back_col),
        Back::Bottom => c.hline(x + 1, x + 3, y + 3, back_col),
        Back::Left => c.vline(x + 1, y + 1, y + 3, back_col),
        Back::Right => c.vline(x + 3, y + 1, y + 3, back_col),
    }
}

/// A round table for four (9 across) centred on `(cx, cy)` with a chair on each side, or only
/// east and west when `four` is false. Takes up 10 pixels either way.
#[allow(clippy::too_many_arguments)]
fn round_table(c: &mut Canvas, cx: isize, cy: isize, outline: u8, top: u8, seat: u8, back: u8, four: bool) {
    c.circle(cx as f32, cy as f32, 4.5, 4.0, outline);
    c.circle(cx as f32, cy as f32, 3.5, 3.0, top);
    chair(c, cx - 10, cy - 2, outline, seat, back, Back::Left);
    chair(c, cx + 6, cy - 2, outline, seat, back, Back::Right);
    if four {
        chair(c, cx - 2, cy - 10, outline, seat, back, Back::Top);
        chair(c, cx - 2, cy + 6, outline, seat, back, Back::Bottom);
    }
}

/// A little square table for two (8x6) centred near `(cx, cy)` with a chair either side;
/// takes up 20 across.
#[allow(clippy::too_many_arguments)]
fn table_for_two(c: &mut Canvas, cx: isize, cy: isize, outline: u8, top: u8, seat: u8, back: u8) {
    c.rect(cx - 4, cy - 3, 8, 6, outline);
    c.rect(cx - 3, cy - 2, 6, 4, top);
    chair(c, cx - 10, cy - 2, outline, seat, back, Back::Left);
    chair(c, cx + 5, cy - 2, outline, seat, back, Back::Right);
}

/// A car seen from above, nose up: 14 wide by 26 tall (wheels stick out one pixel each side).
#[allow(clippy::too_many_arguments)]
fn car(c: &mut Canvas, x: isize, y: isize, body: u8, shade: u8, glass: u8, light: u8, tyre: u8, outline: u8) {
    for (wy, wx) in [(y + 4, x - 1), (y + 4, x + 13), (y + 18, x - 1), (y + 18, x + 13)] {
        c.rect(wx, wy, 2, 5, tyre);
    }
    c.rect(x + 2, y, 10, 26, outline);
    c.rect(x, y + 2, 14, 22, outline);
    c.rect(x + 1, y + 1, 12, 24, outline);
    c.rect(x + 2, y + 1, 10, 24, body);
    c.rect(x + 1, y + 3, 12, 20, body);
    // Hood creases, windscreen, roof, back window and boot line
    c.vline(x + 4, y + 3, y + 7, shade);
    c.vline(x + 9, y + 3, y + 7, shade);
    c.rect(x + 2, y + 9, 10, 3, glass);
    c.set(x + 2, y + 9, body);
    c.set(x + 11, y + 9, body);
    c.rect(x + 2, y + 12, 10, 6, shade);
    c.hline(x + 3, x + 10, y + 13, body);
    c.rect(x + 2, y + 18, 10, 2, glass);
    c.hline(x + 2, x + 11, y + 22, shade);
    // Mirrors, headlights and tail lights
    c.set(x, y + 10, body);
    c.set(x + 13, y + 10, body);
    c.rect(x + 2, y + 1, 2, 1, light);
    c.rect(x + 10, y + 1, 2, 1, light);
    c.rect(x + 2, y + 24, 2, 1, outline);
    c.rect(x + 10, y + 24, 2, 1, outline);
}

/// A pickup truck seen from above, nose up: 16 wide by 30 tall, with an open ribbed bed.
#[allow(clippy::too_many_arguments)]
fn pickup(c: &mut Canvas, x: isize, y: isize, body: u8, shade: u8, glass: u8, light: u8, tyre: u8, outline: u8) {
    for (wy, wx) in [(y + 4, x - 1), (y + 4, x + 15), (y + 21, x - 1), (y + 21, x + 15)] {
        c.rect(wx, wy, 2, 6, tyre);
    }
    c.rect(x + 2, y, 12, 30, outline);
    c.rect(x, y + 2, 16, 26, outline);
    c.rect(x + 1, y + 1, 14, 28, outline);
    c.rect(x + 2, y + 1, 12, 28, body);
    c.rect(x + 1, y + 3, 14, 24, body);
    c.vline(x + 5, y + 3, y + 7, shade);
    c.vline(x + 10, y + 3, y + 7, shade);
    c.rect(x + 3, y + 9, 10, 3, glass);
    c.rect(x + 3, y + 12, 10, 3, shade);
    c.rect(x + 3, y + 15, 10, 2, glass);
    // The bed
    c.rect(x + 2, y + 17, 12, 12, outline);
    c.rect(x + 3, y + 18, 10, 10, shade);
    for bx in [x + 5, x + 8, x + 11] {
        c.vline(bx, y + 18, y + 27, outline);
    }
    c.rect(x + 2, y + 1, 2, 1, light);
    c.rect(x + 12, y + 1, 2, 1, light);
}

/// Loggers Bar: long back bar with seven stools, three booths, four round tables, a pool
/// table, kegs, a dartboard, an arcade game and a jukebox. Seats 35.
pub(super) fn loggers_bar_room() -> String {
    // 1 dark  2 wall panel  3 wainscot  4 floor  5 floor seam  6 dark wood  7 oxblood
    // 8 bar top  9 bottle green  a amber  b felt  c neon red  d steel/mirror  e neon yellow  f cream
    let mut c = make_interior_shell_64(
        &[
            "#1e1612", "#6a4628", "#4a3020", "#8a6040", "#7e5638", "#3a2618", "#8e2d29",
            "#a8784a", "#3fa35a", "#eaa944", "#2f7a4a", "#ff5a48", "#c4ccd2", "#ffd860",
            "#e8dcc0",
        ],
        1,
        2,
        3,
        4,
        5,
        7,
    );
    c.s = 1;
    // Back bar: two shelves of bottles either side of a mirror
    c.rect(6, 3, 55, 13, 6);
    for y in [9isize, 15] {
        c.hline(6, 60, y, 8);
    }
    for (i, x) in (8..59isize).step_by(3).enumerate() {
        if (25..=41).contains(&x) {
            continue;
        }
        let top = [9u8, 10, 15, 9, 13, 10][i % 6];
        let low = [10u8, 9, 9, 15, 10, 13][(i + 2) % 6];
        c.rect(x, 6, 2, 3, top);
        c.set(x, 5, top);
        c.set(x, 4, 1);
        c.rect(x, 12, 2, 3, low);
        c.set(x + 1, 11, low);
    }
    c.rect(26, 4, 15, 10, 8);
    c.rect(27, 5, 13, 8, 13);
    c.line(29, 11, 33, 6, 15);
    c.line(31, 12, 36, 6, 15);
    // Neon BAR sign, a beer sign, the crosscut saw and the dartboard
    c.rect(68, 3, 17, 9, 1);
    let tw = Canvas::text_width("BAR");
    c.text(68 + (17 - tw) / 2, 5, "BAR", 12);
    c.circle(92.0, 7.5, 3.5, 3.5, 1);
    c.circle(92.0, 7.5, 2.5, 2.5, 9);
    c.set(92, 7, 14);
    c.hline(70, 102, 14, 13);
    for x in (71..102isize).step_by(2) {
        c.set(x, 15, 13);
    }
    c.rect(67, 13, 3, 3, 8);
    c.rect(103, 13, 3, 3, 8);
    c.circle(115.0, 8.0, 4.0, 4.0, 1);
    c.circle(115.0, 8.0, 3.2, 3.2, 7);
    c.circle(115.0, 8.0, 2.2, 2.2, 15);
    c.circle(115.0, 8.0, 1.0, 1.0, 7);
    c.set(115, 8, 12);
    c.set(114, 6, 14);
    // The long bar counter with beer taps, the till and glasses; Larry works behind it
    block(&mut c, 4, 28, 58, 7, 1, 8, 6, 2);
    c.hline(5, 60, 29, 15);
    for x in [16isize, 19, 22, 25] {
        c.vline(x, 26, 29, 13);
        c.set(x, 25, [14u8, 12, 9, 10][(x as usize) % 4]);
    }
    c.rect(46, 26, 6, 4, 1);
    c.rect(47, 27, 4, 2, 9);
    for x in [8isize, 11, 32, 38, 56] {
        c.set(x, 31, 10);
        c.set(x, 30, 15);
    }
    for x in (8..58isize).step_by(8) {
        stool(&mut c, x, 38, 1, 7);
    }
    // Steel kegs against the back wall
    for kx in (72..120isize).step_by(8) {
        c.circle(kx as f32, 22.0, 3.5, 3.2, 1);
        c.circle(kx as f32, 22.0, 2.5, 2.2, 13);
        c.set(kx, 22, 6);
        c.set(kx - 1, 20, 15);
    }
    // Three red booths along the west wall, each a table for four between two benches
    for by in [42isize, 59, 76] {
        block(&mut c, 4, by, 14, 3, 1, 7, 7, 0);
        c.hline(5, 16, by + 1, 12);
        block(&mut c, 4, by + 4, 12, 6, 1, 8, 6, 1);
        c.set(7, by + 6, 10);
        c.set(7, by + 5, 15);
        c.set(12, by + 6, 15);
        c.set(10, by + 5, 9);
        block(&mut c, 4, by + 11, 14, 3, 1, 7, 7, 0);
        c.hline(5, 16, by + 12, 12);
    }
    // Round tables with chairs
    for (tx, ty) in [(34isize, 56isize), (64, 56), (34, 80), (92, 72)] {
        round_table(&mut c, tx, ty, 1, 8, 7, 6, true);
        c.set(tx - 1, ty - 1, 10);
        c.set(tx - 1, ty - 2, 15);
        c.set(tx + 1, ty, 9);
    }
    // Pool table with pockets, balls and a cue, and the cue rack on the east wall
    block(&mut c, 88, 38, 22, 13, 1, 6, 6, 0);
    c.rect(90, 40, 18, 9, 11);
    for (x, y) in [(90isize, 40isize), (107, 40), (90, 48), (107, 48), (98, 40), (99, 48)] {
        c.set(x, y, 1);
    }
    for (x, y, col) in [(94isize, 44isize, 15u8), (101, 43, 12), (103, 44, 10), (102, 46, 14), (104, 42, 9)] {
        c.set(x, y, col);
    }
    c.line(85, 47, 93, 44, 14);
    c.rect(119, 34, 4, 22, 1);
    for y in (36..54isize).step_by(3) {
        c.hline(120, 122, y, 14);
        c.set(120, y, 8);
    }
    // Arcade game and the jukebox in the south-east corner
    block(&mut c, 106, 82, 7, 8, 1, 6, 6, 2);
    c.rect(107, 83, 5, 3, 11);
    c.set(108, 84, 14);
    c.hline(107, 111, 86, 12);
    block(&mut c, 115, 81, 8, 9, 1, 14, 10, 3);
    c.rect(116, 82, 6, 2, 10);
    c.hline(116, 121, 85, 12);
    c.encode()
}

/// Gun Shop: rifle rack and deer heads on the wall, a long glass counter, ammo shelves, vests,
/// racks of camo jackets, two glass cases, a waiting bench and the big safe. Holds 25 or so.
pub(super) fn gun_shop_room() -> String {
    // 1 dark  2 wall  3 wainscot  4 floor  5 floor seam  6 olive  7 gunmetal  8 stock wood
    // 9 antler  a blaze orange  b red  c cream  d dark glass  e steel  f brass
    let mut c = make_interior_shell_64(
        &[
            "#221a14", "#a89878", "#5a4630", "#b08a60", "#a17c54", "#4e5b3a", "#5d646b",
            "#87593a", "#e9dfc6", "#e2742a", "#a3322a", "#e8dcbc", "#2c3438", "#8a8f94",
            "#c9a040",
        ],
        1,
        2,
        3,
        4,
        5,
        6,
    );
    c.s = 1;
    // Mounted deer heads at both ends of the back wall
    for hx in [12isize, 115] {
        c.rect(hx - 3, 11, 7, 4, 3);
        c.circle(hx as f32, 9.0, 2.5, 2.8, 8);
        c.rect(hx - 1, 10, 3, 4, 8);
        c.set(hx, 13, 1);
        c.set(hx - 2, 8, 1);
        c.set(hx + 2, 8, 1);
        c.set(hx - 3, 6, 8);
        c.set(hx + 3, 6, 8);
        c.line(hx - 2, 5, hx - 4, 2, 9);
        c.line(hx - 3, 3, hx - 6, 3, 9);
        c.line(hx + 2, 5, hx + 4, 2, 9);
        c.line(hx + 3, 3, hx + 6, 3, 9);
    }
    // Rifle rack along the back wall
    c.rect(22, 3, 50, 12, 3);
    c.hline(22, 71, 3, 1);
    c.hline(22, 71, 14, 8);
    for (i, x) in (24..71isize).step_by(4).enumerate() {
        c.vline(x, 4, 9, 7);
        c.rect(x, 10, 2, 3, 8);
        if i % 3 == 0 {
            c.set(x + 1, 6, 1);
        }
    }
    // GUNS / AMMO sign and paper targets
    c.rect(76, 2, 24, 13, 1);
    c.rect(77, 3, 22, 11, 13);
    let tw = Canvas::text_width("GUNS");
    c.text(77 + (22 - tw) / 2, 3, "GUNS", 10);
    let tw = Canvas::text_width("AMMO");
    c.text(77 + (22 - tw) / 2, 9, "AMMO", 12);
    for tx in [101isize, 105] {
        c.rect(tx, 4, 4, 6, 12);
        c.circle(tx as f32 + 1.5, 6.5, 1.2, 1.2, 1);
        c.set(tx + 1, 6, 11);
    }
    // Workbench in the north-west corner for cleaning guns
    block(&mut c, 4, 18, 12, 6, 1, 8, 3, 1);
    c.hline(5, 12, 20, 7);
    c.rect(11, 20, 2, 2, 8);
    c.set(6, 21, 15);
    c.set(14, 19, 14);
    // The long glass counter of handguns and knives, with the till; Harry works behind it
    block(&mut c, 24, 30, 64, 7, 1, 13, 7, 1);
    c.hline(25, 86, 31, 14);
    for x in (27..76isize).step_by(7) {
        c.hline(x, x + 2, 33, 14);
        c.set(x, 34, 8);
        c.hline(x + 4, x + 5, 34, 14);
        c.set(x + 3, 34, 8);
    }
    c.rect(79, 27, 6, 4, 1);
    c.rect(80, 28, 4, 2, 15);
    // Ammunition shelves down the east wall
    block(&mut c, 118, 22, 5, 48, 1, 12, 12, 0);
    for (k, y) in (23..68isize).step_by(4).enumerate() {
        c.set(119, y, [11u8, 10, 6, 15][k % 4]);
        c.set(120, y + 1, [10u8, 15, 11, 6][k % 4]);
        c.set(121, y, [6u8, 11, 15, 10][k % 4]);
        c.hline(119, 121, y + 3, 1);
    }
    // Rack of blaze-orange and camo vests on the west wall
    c.vline(4, 32, 74, 1);
    for (i, y) in (33..72isize).step_by(6).enumerate() {
        c.rect(5, y, 5, 5, 1);
        c.rect(6, y + 1, 3, 3, if i % 2 == 1 { 6 } else { 10 });
        c.set(7, y + 1, 1);
    }
    // Round racks of camo jackets
    for (rx, ry) in [(26.0f32, 52.0f32), (26.0, 72.0), (46.0, 52.0)] {
        c.circle(rx, ry, 5.0, 4.5, 1);
        c.circle(rx, ry, 4.0, 3.5, 6);
        for (dx, dy) in [(-2isize, -2isize), (2, -2), (2, 2), (-3, 1), (0, 3)] {
            c.set(rx as isize + dx, ry as isize + dy, 3);
        }
        c.circle(rx, ry, 1.0, 1.0, 14);
    }
    // Glass cases of hunting knives and scopes
    for (cx, cw) in [(60isize, 24isize), (92, 18)] {
        block(&mut c, cx, 48, cw, 6, 1, 13, 7, 1);
        c.hline(cx + 1, cx + cw - 2, 49, 14);
        for x in (cx + 2..cx + cw - 4).step_by(5) {
            c.hline(x, x + 2, 51, 14);
            c.set(x + 3, 51, 8);
        }
    }
    // Mannequin in a blaze-orange vest
    c.circle(104.0, 65.0, 3.0, 2.5, 1);
    c.circle(104.0, 65.0, 2.0, 1.5, 10);
    c.circle(104.0, 61.5, 1.6, 1.6, 1);
    c.set(104, 61, 12);
    // Waiting bench by the cases
    block(&mut c, 82, 70, 14, 4, 1, 8, 3, 1);
    // Stacked ammo crates and the big gun safe in the south-east corner
    block(&mut c, 100, 83, 9, 7, 1, 6, 6, 2);
    c.set(103, 85, 15);
    c.set(105, 85, 15);
    block(&mut c, 101, 78, 7, 5, 1, 6, 6, 1);
    block(&mut c, 113, 80, 10, 10, 1, 7, 7, 2);
    c.rect(115, 82, 6, 5, 13);
    c.circle(118.0, 84.5, 1.4, 1.4, 14);
    c.set(118, 84, 15);
    // Fishing rods leaning in a barrel by the vests
    c.circle(12.0, 84.0, 3.2, 3.0, 1);
    c.circle(12.0, 84.0, 2.2, 2.0, 8);
    c.hline(10, 14, 84, 3);
    c.line(11, 82, 8, 76, 7);
    c.line(13, 82, 15, 75, 7);
    c.encode()
}

/// Car Dealership: windowed showroom of cars (one on a turntable), a pickup, four sales desks,
/// waiting chairs and a coffee corner. Seats 16, holds a standing crowd.
pub(super) fn car_dealership_room() -> String {
    // 1 dark  2 window sky  3 light  4 tile a  5 tile b  6 desk wood  7 blue  8 red
    // 9 dark red  a car blue  b glass  c tyre  d plant  e yellow  f white
    let mut c = make_interior_shell_64(
        &[
            "#2a2c30", "#9fd0e6", "#e6e8e4", "#dcdcd6", "#cfcfc8", "#6e4a30", "#3a78c2",
            "#c8322c", "#82201d", "#2f6fb0", "#46525a", "#2c2c30", "#3f7a45", "#f2c23a",
            "#f8f8f4",
        ],
        1,
        2,
        3,
        4,
        5,
        7,
    );
    c.s = 1;
    // Polished showroom tiles over the shell's planks
    for y in 18..92isize {
        for x in 4..124isize {
            if y >= 84 && (56..=71).contains(&x) {
                continue;
            }
            let col = if ((x / 6) + (y / 6)) % 2 == 0 { 4 } else { 5 };
            c.set(x, y, col);
        }
    }
    // Window wall mullions, the SALE banner and two strings of pennants
    for x in (4..124isize).step_by(10) {
        c.vline(x, 4, 11, 3);
    }
    c.hline(4, 123, 8, 3);
    c.rect(52, 3, 24, 10, 1);
    c.rect(53, 4, 22, 8, 8);
    let tw = Canvas::text_width("SALE");
    c.text(53 + (22 - tw) / 2, 5, "SALE", 15);
    for (from, to) in [(6isize, 48isize), (80, 122)] {
        c.hline(from, to, 2, 1);
        for (i, x) in (from + 1..to - 1).step_by(4).enumerate() {
            let col = [8u8, 14, 7][i % 3];
            c.rect(x, 3, 3, 1, col);
            c.set(x + 1, 4, col);
        }
    }
    // Red car on a turntable, a blue sedan, a white coupe and a yellow pickup
    c.circle(25.0, 35.0, 16.0, 14.5, 3);
    c.circle(25.0, 35.0, 14.5, 13.0, 5);
    car(&mut c, 18, 22, 8, 9, 11, 14, 12, 1);
    car(&mut c, 48, 22, 10, 7, 11, 14, 12, 1);
    car(&mut c, 74, 22, 15, 3, 11, 14, 12, 1);
    pickup(&mut c, 100, 20, 14, 6, 11, 15, 12, 1);
    // Price signs on stands in front of each
    for x in [23isize, 53, 79, 106] {
        c.rect(x, 52, 4, 3, 1);
        c.rect(x + 1, 53, 2, 1, 15);
    }
    // Four sales desks, each with a computer, a salesman's chair behind and two for customers
    for dx in [8isize, 30, 84, 104] {
        chair(&mut c, dx + 4, 58, 1, 7, 1, Back::Top);
        block(&mut c, dx, 63, 12, 6, 1, 6, 6, 1);
        c.rect(dx + 1, 62, 4, 3, 1);
        c.rect(dx + 2, 63, 2, 1, 2);
        c.rect(dx + 7, 64, 3, 2, 15);
        chair(&mut c, dx, 70, 1, 7, 1, Back::Bottom);
        chair(&mut c, dx + 7, 70, 1, 7, 1, Back::Bottom);
    }
    // Waiting chairs along the bottom-west wall
    for x in [6isize, 12, 18, 24] {
        chair(&mut c, x, 86, 1, 8, 9, Back::Bottom);
    }
    // Coffee corner on the east wall: a coffee maker, cups and a water cooler
    block(&mut c, 117, 76, 6, 14, 1, 3, 3, 0);
    c.rect(118, 77, 4, 4, 1);
    c.set(119, 78, 8);
    c.set(118, 82, 15);
    c.set(120, 82, 15);
    c.circle(119.5, 86.0, 1.6, 1.6, 2);
    // Potted plants and a bunch of balloons by the door
    for (px, py) in [(7.0f32, 54.0f32), (120.0, 56.0), (92.0, 86.0)] {
        c.circle(px, py, 2.5, 2.5, 13);
        c.set(px as isize - 1, py as isize - 1, 3);
        c.set(px as isize + 1, py as isize + 1, 1);
    }
    for (bx, by, col) in [(45.0f32, 78.0f32, 8u8), (48.0, 76.0, 14), (47.0, 81.0, 10)] {
        c.circle(bx, by, 1.6, 2.0, col);
        c.set(bx as isize - 1, by as isize - 1, 15);
    }
    c.line(46, 83, 47, 89, 1);
    c.line(48, 78, 47, 89, 1);
    c.encode()
}

/// Antique Shop: grandfather clock, gilt paintings, a jewellery counter, a wardrobe, a dining
/// table, a settee and dusty clutter, with walkways between. Seats 15.
pub(super) fn antique_shop_room() -> String {
    // 1 dark  2 wall  3 wainscot  4 floor  5 floor seam  6 dark wood  7 dusty mauve  8 gold
    // 9 glass  a cobweb  b red velvet  c green  d porcelain  e lamp glow  f mid wood
    let mut c = make_interior_shell_64(
        &[
            "#241a14", "#c8b89a", "#7a5a3a", "#b08a60", "#a17c54", "#5a3a24", "#8a6a5a",
            "#c9a040", "#9fb4bc", "#d8d8d0", "#8e2d29", "#4f7a45", "#ece6d6", "#e6d8a8",
            "#87593a",
        ],
        1,
        2,
        3,
        4,
        5,
        7,
    );
    c.s = 1;
    // Old paintings in gilt frames, an oval mirror, a wall clock and a water stain
    c.rect(24, 3, 11, 9, 8);
    c.rect(25, 4, 9, 7, 9);
    c.rect(25, 8, 9, 3, 12);
    c.set(31, 5, 14);
    c.rect(38, 3, 7, 10, 8);
    c.rect(39, 4, 5, 8, 6);
    c.circle(41.5, 6.5, 1.2, 1.4, 13);
    c.rect(40, 9, 3, 3, 11);
    c.rect(48, 4, 12, 8, 8);
    c.rect(49, 5, 10, 6, 11);
    c.hline(50, 57, 9, 7);
    c.circle(54.0, 7.0, 1.5, 1.2, 14);
    c.circle(67.0, 8.0, 3.0, 4.2, 8);
    c.circle(67.0, 8.0, 2.0, 3.2, 9);
    c.set(66, 6, 13);
    c.circle(108.0, 8.0, 3.5, 3.5, 6);
    c.circle(108.0, 8.0, 2.5, 2.5, 13);
    c.vline(108, 6, 8, 1);
    c.set(109, 8, 1);
    c.circle(117.0, 10.0, 3.0, 2.2, 3);
    for sx in [20isize, 75] {
        c.rect(sx, 6, 1, 3, 8);
        c.set(sx, 5, 14);
    }
    // Grandfather clock against the north-west wall
    c.rect(6, 4, 8, 18, 1);
    c.rect(7, 5, 6, 16, 6);
    c.circle(9.5, 7.5, 2.4, 2.4, 8);
    c.circle(9.5, 7.5, 1.6, 1.6, 13);
    c.set(9, 7, 1);
    c.rect(8, 11, 4, 7, 1);
    c.vline(9, 12, 15, 8);
    c.rect(9, 16, 2, 1, 8);
    c.hline(7, 12, 20, 15);
    // Glass jewellery counter with the old brass till
    block(&mut c, 30, 30, 40, 7, 1, 9, 6, 1);
    c.hline(31, 68, 31, 13);
    for (i, x) in (32..66isize).step_by(4).enumerate() {
        let y = 32 + (i as isize % 2);
        c.set(x, y, 8);
        c.set(x + 1, y, [13u8, 11, 12, 8][i % 4]);
    }
    c.rect(62, 27, 6, 4, 1);
    c.rect(63, 28, 4, 2, 8);
    // Wardrobe with a mirror door against the back wall
    block(&mut c, 84, 6, 14, 17, 1, 15, 6, 2);
    c.rect(85, 8, 5, 11, 9);
    c.line(86, 11, 88, 9, 13);
    c.rect(91, 8, 6, 11, 6);
    c.stroke_rect(91, 8, 6, 11, 1);
    c.set(90, 13, 8);
    c.set(92, 13, 8);
    // Shelves crammed with odds and ends along the east wall
    block(&mut c, 118, 22, 5, 54, 1, 6, 6, 0);
    for (k, y) in (23..74isize).step_by(5).enumerate() {
        c.hline(119, 121, y + 4, 15);
        c.set(119, y + 2, [13u8, 8, 11, 12, 9][k % 5]);
        c.set(120, y + 3, [8u8, 12, 9, 13, 11][k % 5]);
        c.set(121, y + 2, [11u8, 9, 13, 8, 12][k % 5]);
    }
    // Two red velvet armchairs with a fringed lamp between them, and a gramophone on a cabinet
    for ay in [38isize, 56] {
        block(&mut c, 4, ay, 7, 7, 1, 11, 11, 0);
        c.vline(5, ay + 1, ay + 5, 15);
        c.rect(7, ay + 2, 3, 3, 7);
    }
    c.circle(7.0, 50.0, 2.5, 2.0, 1);
    c.circle(7.0, 50.0, 1.6, 1.1, 14);
    for x in (5..10isize).step_by(2) {
        c.set(x, 52, 8);
    }
    c.rect(4, 70, 8, 5, 1);
    c.rect(5, 71, 6, 3, 15);
    c.circle(8.0, 68.0, 2.6, 2.6, 8);
    c.circle(8.0, 68.0, 1.4, 1.4, 14);
    c.set(8, 68, 1);
    // Dining table for six with a tea set and candlesticks
    block(&mut c, 26, 52, 20, 8, 1, 15, 6, 1);
    for x in [28isize, 34, 40] {
        chair(&mut c, x, 46, 1, 7, 6, Back::Top);
        chair(&mut c, x, 61, 1, 7, 6, Back::Bottom);
    }
    for (x, y) in [(29isize, 55isize), (33, 56), (37, 55), (41, 56)] {
        c.set(x, y, 13);
    }
    c.vline(31, 54, 55, 8);
    c.vline(43, 54, 55, 8);
    // Globe on its stand
    c.circle(62.0, 52.0, 3.5, 3.5, 1);
    c.circle(62.0, 52.0, 2.5, 2.5, 9);
    c.set(61, 51, 12);
    c.set(63, 53, 12);
    c.line(58, 49, 66, 55, 8);
    // Settee and a low tea table with two side chairs
    block(&mut c, 84, 44, 16, 6, 1, 11, 11, 0);
    c.hline(85, 98, 45, 15);
    c.rect(86, 47, 3, 2, 7);
    c.rect(91, 47, 3, 2, 7);
    c.rect(96, 47, 2, 2, 7);
    block(&mut c, 87, 53, 10, 5, 1, 15, 6, 1);
    c.set(90, 54, 13);
    c.set(93, 54, 13);
    chair(&mut c, 80, 53, 1, 7, 6, Back::Left);
    chair(&mut c, 99, 53, 1, 7, 6, Back::Right);
    // A small card table for two, and a hat stand
    table_for_two(&mut c, 98, 70, 1, 15, 11, 6);
    c.set(97, 69, 13);
    c.circle(112.0, 84.0, 2.0, 2.0, 1);
    c.set(112, 84, 6);
    c.set(111, 83, 7);
    // Steamer trunk, tall vases and a stack of chairs on the south-west side
    block(&mut c, 26, 80, 12, 7, 1, 15, 6, 2);
    c.vline(30, 81, 84, 8);
    c.vline(34, 81, 84, 8);
    c.circle(44.0, 84.0, 1.8, 2.4, 1);
    c.circle(44.0, 84.0, 1.0, 1.6, 13);
    c.set(44, 84, 7);
    c.circle(20.0, 42.0, 1.8, 2.4, 1);
    c.circle(20.0, 42.0, 1.0, 1.6, 9);
    c.rect(5, 82, 7, 8, 1);
    c.rect(6, 83, 5, 2, 15);
    c.rect(6, 86, 5, 2, 6);
    // Crate of old records, a rocking chair and a dress form on the east side
    block(&mut c, 84, 82, 8, 7, 1, 15, 6, 1);
    for x in (85..91isize).step_by(2) {
        c.vline(x, 83, 85, [1u8, 11, 12][(x as usize / 2) % 3]);
    }
    c.rect(100, 82, 5, 6, 1);
    c.rect(101, 83, 3, 4, 6);
    c.rect(101, 84, 3, 2, 7);
    c.hline(99, 105, 89, 6);
    c.circle(118.0, 84.0, 2.0, 2.8, 1);
    c.circle(118.0, 84.0, 1.2, 2.0, 13);
    c.vline(118, 87, 89, 1);
    // Cobwebs in the corners
    for (x, y, dx) in [(123isize, 4isize, -1isize), (4, 23, 1)] {
        for k in 0..5 {
            c.set(x + dx * k, y + k, 10);
            c.set(x + dx * k, y + 3, 10);
            c.set(x + dx * 3, y + k, 10);
        }
    }
    c.encode()
}

/// General Store: wall shelves, five aisles of goods, a checkout counter, a drinks cooler,
/// produce crates and a checkers table by the stove. Holds a crowd in the aisles and the open
/// middle, where the shop's goods are laid out.
pub(super) fn general_store_room() -> String {
    // 1 dark  2 plaster  3 wainscot  4 floor  5 floor seam  6 shelf dark  7 green  8 red
    // 9 gold  a blue  b crate  c herb green  d cloth cream  e lamp  f oak
    let mut c = make_interior_shell_64(
        &[
            "#231e1a", "#e6cfa5", "#7d522e", "#d9b884", "#ccb07c", "#4a2e1a", "#2b6e49",
            "#d9483b", "#f2c14e", "#4d8fc9", "#b57b38", "#5aa655", "#f7efe0", "#fff2a6",
            "#784d2c",
        ],
        1,
        2,
        3,
        4,
        5,
        7,
    );
    c.s = 1;
    // Wall-to-wall stocked shelves along the north wall
    c.rect(5, 2, 118, 14, 1);
    c.rect(6, 3, 116, 12, 6);
    for y in [8isize, 14] {
        c.hline(6, 121, y, 15);
    }
    for (i, x) in (7..120isize).step_by(3).enumerate() {
        let a = [8u8, 9, 10, 12, 13, 11][i % 6];
        let b = [10u8, 12, 8, 13, 9, 11][(i + 3) % 6];
        c.rect(x, 5, 2, 3, a);
        if i % 2 == 0 {
            c.set(x, 4, a);
        }
        c.rect(x, 11, 2, 3, b);
        c.set(x + 1, 10, b);
    }
    // Checkout counter on the west with the brass register, candy jars and a ledger; the
    // clerk stands behind it by the wall
    block(&mut c, 16, 26, 7, 30, 1, 15, 3, 0);
    c.rect(17, 28, 5, 4, 1);
    c.rect(18, 29, 3, 2, 9);
    for (y, col) in [(35isize, 8u8), (39, 9), (43, 11)] {
        c.rect(18, y, 3, 3, 1);
        c.set(19, y + 1, col);
    }
    c.rect(17, 47, 5, 4, 13);
    c.vline(19, 47, 50, 3);
    c.set(19, 53, 14);
    // Five aisles of gondola shelves, short enough to leave the middle open
    for (n, gx) in [34isize, 50, 66, 82, 98].into_iter().enumerate() {
        block(&mut c, gx, 22, 6, 24, 1, 6, 6, 0);
        c.vline(gx + 3, 23, 44, 15);
        for (k, y) in (23..44isize).step_by(3).enumerate() {
            let a = [8u8, 9, 10, 12, 13, 11][(k + n * 2) % 6];
            let b = [12u8, 13, 8, 9, 10, 11][(k + n) % 6];
            c.rect(gx + 1, y, 2, 2, a);
            c.rect(gx + 4, y, 1, 2, b);
        }
    }
    // Drinks cooler with glass doors on the east wall
    block(&mut c, 117, 22, 6, 40, 1, 10, 10, 0);
    for y in [35isize, 48] {
        c.hline(118, 121, y, 1);
    }
    for y in (23..61isize).step_by(2) {
        let k = (y as usize / 2) % 4;
        c.set(118, y, [8u8, 12, 9, 13][k]);
        c.set(120, y, [13u8, 8, 12, 9][k]);
    }
    // Produce crates (apples, greens, lemons, blueberries) and a pickle barrel by the door
    for (i, (x, y)) in [(6isize, 66isize), (16, 66), (6, 74), (16, 74)].into_iter().enumerate() {
        block(&mut c, x, y, 8, 6, 1, 11, 15, 1);
        let fruit = [8u8, 12, 9, 10][i];
        for fx in (x + 1..x + 7).step_by(2) {
            c.set(fx, y + 1, fruit);
            c.set(fx + 1, y + 2, fruit);
        }
    }
    c.circle(40.0, 84.0, 3.2, 3.2, 1);
    c.circle(40.0, 84.0, 2.2, 2.2, 11);
    c.set(40, 84, 7);
    // Barrels of nails and seed by the counter
    for (bx, by) in [(10.0f32, 86.0f32), (17.0, 86.0)] {
        c.circle(bx, by, 2.6, 2.6, 1);
        c.circle(bx, by, 1.6, 1.6, 11);
        c.set(bx as isize, by as isize, 6);
    }
    // Checkers table with four chairs, and the pot-bellied stove
    block(&mut c, 89, 75, 8, 8, 1, 15, 6, 0);
    for y in 76..82isize {
        for x in 90..96isize {
            if (x + y) % 2 == 0 {
                c.set(x, y, 1);
            }
        }
    }
    c.set(91, 77, 8);
    c.set(94, 80, 8);
    chair(&mut c, 83, 77, 1, 15, 6, Back::Left);
    chair(&mut c, 98, 77, 1, 15, 6, Back::Right);
    chair(&mut c, 91, 69, 1, 15, 6, Back::Top);
    chair(&mut c, 91, 84, 1, 15, 6, Back::Bottom);
    c.circle(112.0, 79.0, 3.0, 3.0, 1);
    c.circle(112.0, 79.0, 2.0, 2.0, 6);
    c.set(112, 79, 8);
    c.vline(112, 72, 75, 1);
    // Flour sacks and a table of cloth bolts in the south-east corner
    for (sx, sy) in [(108.0f32, 88.0f32), (113.0, 88.0)] {
        c.circle(sx, sy, 2.0, 1.8, 1);
        c.circle(sx, sy, 1.0, 1.0, 13);
    }
    block(&mut c, 117, 72, 6, 16, 1, 15, 3, 0);
    c.rect(118, 73, 4, 4, 8);
    c.rect(118, 77, 4, 4, 10);
    c.rect(118, 81, 4, 4, 13);
    c.encode()
}

/// Redwood Coffee: espresso counter with a pastry case, chalkboard menu, a window bar with six
/// stools and eleven little tables for two. Seats 28.
pub(super) fn coffee_room() -> String {
    // 1 dark  2 cream wall  3 wainscot  4 floor  5 floor seam  6 dark wood  7 red  8 marble
    // 9 pastry gold  a steel  b plant dark  c plant light  d pink  e lamp glow  f chalkboard
    let mut c = make_interior_shell_64(
        &[
            "#281a15", "#e8d4b4", "#8c5a34", "#d6a972", "#c99c66", "#52311c", "#b53832",
            "#f7ebd6", "#f2b744", "#9db0c4", "#3d7f46", "#69b359", "#e86a82", "#fff4b8",
            "#3b2d38",
        ],
        1,
        2,
        3,
        4,
        5,
        7,
    );
    c.s = 1;
    // Chalkboard menu, a sunny window and a coffee-cup plaque on the north wall
    c.rect(8, 2, 44, 11, 6);
    c.rect(9, 3, 42, 9, 15);
    c.text(11, 4, "COFFEE", 8);
    for (y, w) in [(4isize, 10isize), (6, 7), (8, 11)] {
        c.hline(37, 37 + w, y, 8);
        c.set(49, y, 9);
    }
    c.hline(11, 33, 10, 13);
    c.rect(66, 3, 24, 10, 3);
    c.rect(67, 4, 22, 8, 14);
    c.vline(78, 4, 11, 3);
    c.hline(67, 88, 8, 3);
    c.circle(106.0, 8.0, 3.5, 3.0, 6);
    c.rect(104, 7, 4, 3, 8);
    c.set(108, 8, 8);
    // Back counter along the wall with the grinder and stacked cups, where Linda works
    c.rect(4, 14, 58, 4, 6);
    c.hline(4, 61, 14, 3);
    c.rect(8, 12, 3, 4, 10);
    for x in (16..56isize).step_by(4) {
        c.rect(x, 15, 2, 2, 8);
    }
    // Marble-topped espresso counter with the machine, the till and the pastry case
    block(&mut c, 4, 30, 62, 7, 1, 8, 6, 2);
    c.hline(5, 64, 31, 2);
    c.rect(8, 27, 10, 5, 1);
    c.rect(9, 28, 8, 3, 10);
    c.set(10, 28, 14);
    c.set(15, 28, 14);
    c.rect(22, 29, 2, 3, 9);
    c.rect(28, 27, 6, 4, 1);
    c.rect(29, 28, 4, 2, 13);
    c.rect(42, 30, 22, 7, 1);
    c.rect(43, 31, 20, 5, 14);
    for (i, x) in (44..62isize).step_by(3).enumerate() {
        c.rect(x, 32, 2, 1, [9u8, 13, 9, 6][i % 4]);
        c.rect(x + 1, 34, 2, 1, [13u8, 9, 6, 9][i % 4]);
    }
    // Window bar with six stools along the east wall
    block(&mut c, 118, 22, 5, 46, 1, 6, 6, 0);
    c.vline(119, 23, 66, 3);
    for sy in (26..68isize).step_by(8) {
        stool(&mut c, 113, sy, 1, 7);
        c.set(120, sy, 8);
    }
    // Little marble tables for two, each with a rose vase
    for &(tx, ty) in &[
        (16isize, 48isize),
        (42, 48),
        (68, 48),
        (94, 48),
        (16, 64),
        (42, 64),
        (68, 64),
        (94, 64),
        (16, 82),
        (40, 82),
        (92, 82),
    ] {
        table_for_two(&mut c, tx, ty, 1, 8, 7, 6);
        c.set(tx, ty - 1, 13);
        c.set(tx, ty, 12);
    }
    // Potted fiddle-leaf plants and a stack of coffee-bean sacks
    for (px, py) in [(76.0f32, 24.0f32), (118.0, 84.0), (106.0, 84.0)] {
        c.rect(px as isize - 2, py as isize + 1, 5, 3, 1);
        c.rect(px as isize - 1, py as isize + 2, 3, 1, 3);
        c.circle(px, py, 3.0, 2.5, 11);
        c.circle(px - 0.5, py - 0.8, 1.8, 1.4, 12);
    }
    for (bx, by) in [(88.0f32, 22.0f32), (94.0, 22.0), (91.0, 26.0)] {
        c.circle(bx, by, 2.6, 2.2, 1);
        c.circle(bx, by, 1.6, 1.2, 3);
        c.set(bx as isize, by as isize, 6);
    }
    c.encode()
}

//! Wide (128x96) insides for: Town Park, Baseball Field, Lurve Mansion, Yellow Cottage, Ranch
//! House, Old Trailer. Each room fills the screen when it is opened, drawn pixel by pixel
//! (scale 1) with furniture sized for people about 6 pixels wide and 9 tall, so a crowd fits.

use super::{make_interior_shell_64, Canvas};

/// Mown grass stripes (two close greens, so both are Ground) over a rectangle.
fn lawn(c: &mut Canvas, x0: isize, y0: isize, x1: isize, y1: isize, a: u8, b: u8) {
    for y in y0..y1 {
        for x in x0..x1 {
            c.set(x, y, if (x / 8) % 2 == 0 { a } else { b });
        }
    }
}

/// A round tree crown seen from above: outline, leaf, a sunlit top-left and leafy clumps.
fn crown(c: &mut Canvas, x: f32, y: f32, r: f32, outline: u8, leaf: u8, light: u8) {
    c.circle(x, y, r, r, outline);
    c.circle(x, y, r - 1.0, r - 1.0, leaf);
    c.circle(x - r * 0.25, y - r * 0.25, r * 0.45, r * 0.45, light);
    for k in 0..6 {
        let a = k as f32 * 1.05 + 0.4;
        let (px, py) = (x + a.cos() * r * 0.6, y + a.sin() * r * 0.6);
        c.set(px.round() as isize, py.round() as isize, outline);
    }
}

/// The plank floor redrawn pixel by pixel (5-pixel boards with staggered joints, or 8-pixel
/// lino tiles), with the door mat and jambs. Leaves the canvas at scale 1.
fn fine_floor(c: &mut Canvas, a: u8, b: u8, mat: u8, dark: u8, tiles: bool) {
    c.s = 1;
    for y in 18..92isize {
        for x in 4..124isize {
            let seam = if tiles {
                (x - 4) % 8 == 0 || (y - 18) % 8 == 0
            } else {
                let row = (y - 18) / 5;
                (y - 18) % 5 == 4 || (x + row * 11) % 20 == 0
            };
            c.set(x, y, if seam { b } else { a });
        }
    }
    c.rect(56, 92, 16, 4, a);
    c.rect(54, 90, 2, 6, dark);
    c.rect(72, 90, 2, 6, dark);
    c.rect(57, 85, 14, 5, mat);
    c.stroke_rect(57, 85, 14, 5, dark);
}

/// A side chair seen from above, 4x4, its back on side `back` ('n', 's', 'w' or 'e').
fn chair(c: &mut Canvas, x: isize, y: isize, back: char, outline: u8, seat: u8, back_col: u8) {
    c.rect(x, y, 4, 4, outline);
    c.rect(x + 1, y + 1, 2, 2, seat);
    match back {
        'n' => c.hline(x + 1, x + 2, y + 1, back_col),
        's' => c.hline(x + 1, x + 2, y + 2, back_col),
        'w' => c.vline(x + 1, y + 1, y + 2, back_col),
        _ => c.vline(x + 2, y + 1, y + 2, back_col),
    }
}

/// An armchair seen from above, 6x6, its back (and arms) round a 2x2 or 2x3 seat.
fn armchair(c: &mut Canvas, x: isize, y: isize, back: char, outline: u8, body: u8, seat: u8) {
    c.rect(x, y, 6, 6, outline);
    c.rect(x + 1, y + 1, 4, 4, body);
    let (sx, sy, w, h) = match back {
        'n' => (x + 2, y + 2, 2, 3),
        's' => (x + 2, y + 1, 2, 3),
        'w' => (x + 2, y + 2, 3, 2),
        _ => (x + 1, y + 2, 3, 2),
    };
    c.rect(sx, sy, w, h, seat);
}

/// A sofa seen from above, `w` wide and 6 high, its back along the top or the bottom; the seat
/// is split into cushions about 6 pixels wide.
#[allow(clippy::too_many_arguments)]
fn sofa(c: &mut Canvas, x: isize, y: isize, w: isize, back_top: bool, outline: u8, body: u8, seat: u8, seam: u8) {
    c.rect(x, y, w, 6, outline);
    c.rect(x + 1, y + 1, w - 2, 4, body);
    let sy = if back_top { y + 2 } else { y + 1 };
    c.rect(x + 2, sy, w - 4, 3, seat);
    let n = ((w - 4) / 6).max(1);
    for i in 1..n {
        c.vline(x + 2 + (w - 4) * i / n, sy, sy + 2, seam);
    }
}

/// A park bench seen from above, 10x3 (or 3x10 standing on end).
fn bench(c: &mut Canvas, x: isize, y: isize, upright: bool, outline: u8, wood: u8) {
    if upright {
        c.rect(x, y, 3, 10, outline);
        c.vline(x + 1, y + 1, y + 8, wood);
    } else {
        c.rect(x, y, 10, 3, outline);
        c.hline(x + 1, x + 8, y + 1, wood);
    }
}

/// A potted palm seen from above: fronds round a pot, about 7 pixels across.
fn palm(c: &mut Canvas, x: f32, y: f32, outline: u8, leaf: u8, pot: u8) {
    c.circle(x, y, 3.6, 3.6, outline);
    c.circle(x, y, 2.7, 2.7, leaf);
    for k in 0..5 {
        let a = k as f32 * std::f32::consts::TAU / 5.0 + 0.3;
        let (ex, ey) = (x + a.cos() * 3.0, y + a.sin() * 3.0);
        c.set(ex.round() as isize, ey.round() as isize, outline);
    }
    c.set(x.round() as isize, y.round() as isize, pot);
}

/// A table seen from above: an outline round a top.
fn table(c: &mut Canvas, x: isize, y: isize, w: isize, h: isize, outline: u8, top: u8) {
    c.rect(x, y, w, h, outline);
    c.rect(x + 1, y + 1, w - 2, h - 2, top);
}

/// Town Park: the hedged lawn on the town square with the gazebo, a fountain, oaks, a ring of
/// benches, flower beds, picnic tables, a birdbath and lamp posts; the gate in the hedge is the
/// way in.
pub(super) fn town_park_room() -> String {
    // 1 hedge dark 2 hedge 3 water 4 lawn 5 lawn light 6 leaf dark 7 leaf 8 white 9 slate roof
    // 10 roof ridge 11 bench wood 12 red 13 yellow 14 soil 15 stone
    let mut c = Canvas::new_room(
        &[
            "#1f3d24", "#2f5e2c", "#5a9ad0", "#74ad4c", "#80b856", "#2a5a2a", "#4f8f3f", "#f2efe4",
            "#557a74", "#3b5550", "#87593a", "#d8402f", "#f2c23a", "#5a3a24", "#b4b2aa",
        ],
    );
    c.s = 1;
    // Clipped hedge all round, leafy, with a gate at the bottom centre
    c.rect(0, 0, 128, 96, 1);
    c.rect(2, 2, 124, 92, 2);
    for y in 2..94isize {
        for x in 2..126isize {
            if (x * 3 + y * 5) % 11 == 0 {
                c.set(x, y, 6);
            } else if (x * 7 + y * 3) % 17 == 0 {
                c.set(x, y, 7);
            }
        }
    }
    lawn(&mut c, 8, 8, 120, 88, 4, 5);
    lawn(&mut c, 56, 88, 72, 96, 4, 5);
    c.hline(8, 119, 8, 6);
    for x in [53isize, 72] {
        c.rect(x, 86, 3, 10, 1);
        c.rect(x, 86, 3, 2, 15);
    }
    // Gazebo roof from above, 30 across: slate with ridges, shingle rings and a finial
    let (gx, gy) = (63.5f32, 31.0f32);
    c.circle(gx, gy + 1.0, 15.0, 12.0, 1);
    c.circle(gx, gy, 15.0, 12.0, 1);
    c.circle(gx, gy, 14.0, 11.0, 9);
    for r in [4.5f32, 8.5, 12.0] {
        for i in 0..72 {
            let a = i as f32 * std::f32::consts::TAU / 72.0;
            c.set((gx + a.cos() * r).round() as isize, (gy + a.sin() * r * 0.79).round() as isize, 10);
        }
    }
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4 + std::f32::consts::FRAC_PI_8;
        for r in 2..14 {
            let x = (gx + a.cos() * r as f32).round() as isize;
            let y = (gy + a.sin() * r as f32 * 0.79).round() as isize;
            c.set(x, y, 1);
        }
    }
    c.rect(62, 30, 4, 3, 1);
    c.rect(63, 31, 2, 1, 8);
    // Gazebo steps facing the gate
    c.rect(58, 42, 12, 4, 1);
    c.hline(59, 68, 43, 15);
    c.hline(59, 68, 45, 15);
    // Oaks round the edge
    for (tx, ty, r) in [
        (15.0f32, 16.0f32, 7.0f32),
        (113.0, 16.0, 7.0),
        (40.0, 14.0, 5.0),
        (88.0, 14.0, 5.0),
        (13.0, 48.0, 5.5),
        (115.0, 46.0, 5.5),
        (14.0, 79.0, 6.5),
    ] {
        crown(&mut c, tx, ty, r, 1, 6, 7);
    }
    // Stone fountain with a jet in the middle and ripples
    let (fx, fy) = (32.0f32, 62.0f32);
    c.circle(fx, fy, 10.0, 7.0, 1);
    c.circle(fx, fy, 9.0, 6.0, 15);
    c.circle(fx, fy, 7.5, 4.5, 3);
    for (dx, dy) in [(-6isize, -1isize), (3, 2), (-3, 3), (4, -2)] {
        c.hline(32 + dx, 33 + dx, 62 + dy, 8);
    }
    c.circle(fx, fy, 2.2, 1.6, 15);
    c.set(32, 62, 3);
    c.set(32, 61, 8);
    c.set(32, 60, 8);
    // Benches: round the gazebo, round the fountain, along the top and by the gate
    for (bx, by, up) in [
        (59isize, 10isize, false),
        (38, 25, true),
        (87, 25, true),
        (40, 44, false),
        (78, 44, false),
        (27, 51, false),
        (27, 72, false),
        (17, 57, true),
        (45, 57, true),
        (36, 83, false),
        (82, 83, false),
        (96, 46, false),
        (66, 56, false),
    ] {
        bench(&mut c, bx, by, up, 1, 11);
    }
    // Flower beds of red, yellow and white flowers
    for (fx, fy) in [(22.0f32, 32.0f32), (105.0, 32.0)] {
        c.circle(fx, fy, 6.0, 3.5, 1);
        c.circle(fx, fy, 5.0, 2.5, 14);
        for dy in [-1isize, 1] {
            for dx in (-4..=4isize).step_by(2) {
                let col = [12u8, 13, 8][((dx + 4 + dy + 1) / 2 % 3) as usize];
                c.set(fx as isize + dx + dy.max(0), fy as isize + dy, col);
            }
        }
    }
    // Picnic tables in the bottom-right corner, 12x8, each seating six
    for (px, py) in [(86isize, 60isize), (102, 60), (86, 72), (102, 72)] {
        c.rect(px + 1, py, 10, 2, 1);
        c.hline(px + 2, px + 9, py, 11);
        c.rect(px, py + 2, 12, 4, 1);
        c.rect(px + 1, py + 3, 10, 2, 11);
        c.rect(px + 1, py + 6, 10, 2, 1);
        c.hline(px + 2, px + 9, py + 7, 11);
    }
    // Lamp posts either side of the gate path, a stone birdbath, a bin
    for lx in [47.5f32, 80.5] {
        c.circle(lx, 76.5, 1.6, 1.6, 1);
        c.set(lx as isize, 76, 13);
    }
    c.circle(100.5, 54.5, 2.4, 2.4, 1);
    c.circle(100.5, 54.5, 1.5, 1.5, 15);
    c.set(100, 54, 3);
    c.rect(76, 62, 3, 4, 1);
    c.set(77, 63, 9);
    c.encode()
}

/// Baseball Field: the town ball field with a skinned infield, bases and mound, foul poles,
/// a scoreboard, long bleachers down both lines and behind the dugouts, dugouts by home,
/// a backstop and the gate behind the plate.
pub(super) fn baseball_field_room() -> String {
    // 1 outline 2 fence green 3 warning yellow 4 grass 5 grass light 6 dirt 7 dirt dark 8 white
    // 9 steel 10 steel dark 11 dugout red 12 bat tan 13 bleacher light 14 board green 15 amber
    let mut c = Canvas::new_room(
        &[
            "#1f2a1f", "#2f5e3a", "#f2c23a", "#6fa64a", "#7ab354", "#c08a55", "#9c6a3e", "#f4f4ee",
            "#9aa0a6", "#5c6268", "#a8432f", "#d9b27a", "#c4cad0", "#1f3d2c", "#eaa944",
        ],
    );
    c.s = 1;
    // Chain-link outfield fence round the edge with a yellow top rail, the gate at the bottom
    c.rect(0, 0, 128, 96, 1);
    c.rect(2, 2, 124, 92, 2);
    for y in 2..94isize {
        for x in 2..126isize {
            if (x + y) % 3 == 0 && (x - y).rem_euclid(3) == 0 {
                c.set(x, y, 14);
            }
        }
    }
    c.stroke_rect(6, 6, 116, 84, 3);
    lawn(&mut c, 7, 7, 121, 89, 4, 5);
    lawn(&mut c, 56, 89, 72, 96, 4, 5);
    c.rect(53, 88, 3, 8, 10);
    c.rect(72, 88, 3, 8, 10);
    // Scoreboard over the centre-field fence: HOME and GUEST, runs by inning and the totals
    c.rect(38, 0, 52, 15, 1);
    c.rect(39, 1, 50, 13, 14);
    c.text(41, 2, "HOME", 8);
    c.text(41, 8, "GUEST", 8);
    c.text(64, 2, "1020", 15);
    c.text(64, 8, "0011", 15);
    c.text(83, 2, "3", 3);
    c.text(83, 8, "2", 3);
    c.vline(46, 14, 15, 10);
    c.vline(81, 14, 15, 10);
    // Foul poles in the far corners
    for x in [10isize, 117] {
        c.vline(x, 8, 15, 3);
        c.set(x, 16, 1);
    }
    // Skinned infield: a dirt diamond with the mound, bases and a dirt circle round home
    let (cx, cy) = (63.5f32, 39.5f32);
    for y in 14..66isize {
        for x in 36..92isize {
            let d = (x as f32 - cx).abs() + (y as f32 - cy).abs();
            if d <= 19.0 {
                c.set(x, y, if (x * 7 + y * 13) % 23 == 0 { 7 } else { 6 });
            } else if d <= 20.0 {
                c.set(x, y, 7);
            }
        }
    }
    c.circle(63.5, 57.0, 8.5, 5.0, 7);
    c.circle(63.5, 57.0, 7.5, 4.0, 6);
    c.circle(cx, cy, 3.2, 2.6, 7);
    c.circle(cx, cy, 2.2, 1.6, 6);
    c.hline(63, 64, 39, 8);
    c.rect(62, 21, 3, 3, 8);
    c.rect(79, 38, 3, 3, 8);
    c.rect(46, 38, 3, 3, 8);
    c.rect(62, 56, 4, 2, 8);
    c.hline(63, 64, 58, 8);
    // Chalk foul lines from home past first and third, and the batter's boxes
    for i in 0..32isize {
        c.set(65 + i, 57 - i, 8);
        c.set(62 - i, 57 - i, 8);
    }
    c.stroke_rect(57, 54, 4, 6, 8);
    c.stroke_rect(67, 54, 4, 6, 8);
    // On-deck circles
    for x in [43.5f32, 84.5] {
        c.circle(x, 64.0, 2.4, 1.8, 7);
        c.circle(x, 64.0, 1.4, 0.9, 6);
    }
    // The backstop behind home plate
    c.hline(53, 74, 66, 9);
    for x in (53..75isize).step_by(5) {
        c.vline(x, 65, 66, 10);
    }
    c.line(53, 66, 49, 62, 9);
    c.line(74, 66, 78, 62, 9);
    // Long bleachers down both lines: rows 3 pixels deep, a centre aisle and a top rail
    for bx in [8isize, 105] {
        c.rect(bx, 18, 15, 46, 1);
        for y in (19..63isize).step_by(3) {
            c.hline(bx + 1, bx + 13, y, 13);
            c.hline(bx + 1, bx + 13, y + 1, 9);
        }
        c.vline(bx + 7, 19, 62, 10);
        c.hline(bx, bx + 14, 18, 3);
    }
    // Dugouts either side of home: a red roof edge, a long bench, helmets and a water cooler
    for dx in [24isize, 84] {
        c.rect(dx, 70, 20, 7, 1);
        c.rect(dx + 1, 71, 18, 2, 11);
        c.rect(dx + 1, 74, 18, 2, 12);
        for hx in (dx + 3..dx + 18).step_by(5) {
            c.set(hx, 74, 9);
        }
    }
    c.rect(45, 72, 3, 3, 15);
    c.hline(45, 47, 72, 8);
    c.rect(80, 72, 3, 3, 15);
    c.hline(80, 82, 72, 8);
    // Short bleachers behind each dugout
    for bx in [18isize, 84] {
        c.rect(bx, 80, 26, 8, 1);
        for y in [81isize, 84] {
            c.hline(bx + 1, bx + 24, y, 13);
            c.hline(bx + 1, bx + 24, y + 1, 9);
        }
    }
    // A bat and a bucket of balls by the first-base line, a rake by third
    c.line(90, 58, 95, 55, 12);
    c.circle(99.0, 60.0, 2.0, 2.0, 10);
    c.circle(99.0, 60.0, 1.2, 1.2, 9);
    c.set(98, 59, 8);
    c.set(100, 60, 8);
    c.line(29, 56, 33, 60, 10);
    c.hline(27, 30, 55, 9);
    c.encode()
}

/// Lurve Mansion: Mel and Pete's marble hall with the grand staircase, Don Lurve's portrait and
/// theirs, a marble fireplace, a chandelier, a banquet table, a grand piano, velvet sofas on a
/// rug, gold armchairs, settees, a bar cart, a marble bust and palms.
pub(super) fn mansion_room() -> String {
    // 1 dark wall 2 burgundy damask 3 white wainscot 4 marble light 5 marble dark 6 gold
    // 7 velvet red 8 piano black 9 stair stone 10 dark wood 11 fire orange 12 lamp yellow
    // 13 palm green 14 portrait skin 15 white
    let mut c = Canvas::new_room(
        &[
            "#241a1a", "#7a2430", "#efe8da", "#e0d9cc", "#d3ccbe", "#e2b64c", "#a33040",
            "#2b2b33", "#bdb6a8", "#5a3a24", "#f29a3a", "#ffd860", "#3f7a45", "#d9a77c",
            "#fbf8f0",
        ],
    );
    c.s = 1;
    // Burgundy damask walls with gold fleurs under a gilt moulding, over a white wainscot
    c.rect(0, 0, 128, 96, 1);
    c.rect(4, 3, 120, 9, 2);
    for y in 4..12isize {
        for x in 4..124isize {
            let (u, v) = ((x - 4) % 8, (y - 4) % 8);
            if (u == 4 && (v == 1 || v == 3)) || (u == 3 && v == 2) || (u == 5 && v == 2) || (u == 0 && v == 6) {
                c.set(x, y, 6);
            }
        }
    }
    c.hline(4, 123, 3, 6);
    c.rect(4, 12, 120, 4, 3);
    for x in (8..124isize).step_by(10) {
        c.vline(x, 13, 14, 9);
    }
    c.hline(4, 123, 15, 9);
    // Chequered marble floor with grey veins, the doorway and a red mat
    for y in 18..92isize {
        for x in 4..124isize {
            let light = ((x - 4) / 8 + (y - 18) / 8) % 2 == 0;
            let vein = light && (x * 3 + y * 5) % 31 == 0;
            c.set(x, y, if light && !vein { 4 } else { 5 });
        }
    }
    c.rect(56, 92, 16, 4, 4);
    c.rect(54, 90, 2, 6, 1);
    c.rect(72, 90, 2, 6, 1);
    c.rect(57, 85, 14, 5, 2);
    c.stroke_rect(57, 85, 14, 5, 6);
    // The grand staircase, 14 wide at the top, sweeping down from the back wall: white treads,
    // a red runner, gilt banisters and newel posts
    c.rect(54, 1, 20, 17, 1);
    c.rect(56, 3, 16, 15, 9);
    c.hline(56, 71, 3, 6);
    for x in (57..71isize).step_by(3) {
        c.vline(x, 4, 5, 6);
    }
    for (i, y) in (16..34isize).enumerate() {
        let half = 7 + i as isize / 4;
        let (x0, x1) = (64 - half, 63 + half);
        c.hline(x0, x1, y, if (y / 2) % 2 == 0 { 15 } else { 9 });
        c.set(x0 - 1, y, 6);
        c.set(x1 + 1, y, 6);
        c.hline(62, 65, y, 7);
    }
    for x in [50isize, 76] {
        c.rect(x, 32, 2, 3, 10);
        c.set(x, 32, 6);
        c.set(x + 1, 32, 6);
    }
    // Grandfather Don Lurve's portrait in a gold frame
    c.rect(10, 2, 11, 12, 6);
    c.rect(11, 3, 9, 10, 10);
    c.circle(15.0, 6.5, 1.8, 2.2, 14);
    c.hline(14, 16, 4, 15);
    c.hline(14, 16, 8, 15);
    c.rect(12, 10, 7, 3, 1);
    c.vline(15, 10, 12, 15);
    c.set(15, 11, 7);
    // Mel and Pete's double portrait, gilded: her blonde hair and pearls, his monocle
    c.rect(26, 2, 15, 12, 6);
    c.rect(27, 3, 13, 10, 2);
    c.circle(30.5, 6.0, 2.2, 2.2, 12);
    c.circle(30.5, 7.0, 1.5, 1.8, 14);
    c.rect(28, 10, 5, 3, 7);
    c.set(30, 10, 15);
    c.circle(36.5, 6.0, 1.9, 1.9, 10);
    c.circle(36.5, 7.0, 1.5, 1.8, 14);
    c.rect(34, 10, 5, 3, 8);
    c.set(36, 10, 15);
    c.set(37, 7, 6);
    // A gilt mirror
    c.rect(88, 2, 8, 12, 6);
    c.rect(89, 3, 6, 10, 15);
    c.line(90, 10, 93, 4, 4);
    // The marble fireplace: mantel with candlesticks and a clock, fire and logs, a stone hearth
    c.rect(104, 2, 16, 17, 1);
    c.rect(105, 3, 14, 16, 15);
    c.rect(103, 5, 18, 2, 9);
    for x in [105isize, 118] {
        c.vline(x, 3, 4, 6);
        c.set(x, 2, 12);
    }
    c.rect(111, 3, 2, 2, 6);
    c.rect(107, 9, 10, 10, 1);
    c.rect(108, 13, 8, 4, 11);
    c.set(109, 12, 11);
    c.set(112, 11, 11);
    c.set(114, 12, 11);
    c.rect(110, 14, 4, 2, 12);
    c.hline(108, 115, 17, 10);
    c.rect(102, 19, 20, 2, 9);
    // Lamps on side tables either side of the stairs, and palms beside them
    for x in [42isize, 81] {
        table(&mut c, x, 19, 5, 5, 1, 10);
        c.set(x + 2, 21, 12);
    }
    palm(&mut c, 36.0, 22.0, 1, 13, 10);
    palm(&mut c, 92.0, 22.0, 1, 13, 10);
    // Gold velvet armchairs facing the fire
    for x in [103isize, 115] {
        armchair(&mut c, x, 25, 's', 1, 6, 12);
    }
    // A brass bar cart with decanters and glasses
    table(&mut c, 8, 21, 10, 6, 1, 10);
    c.hline(9, 16, 22, 6);
    c.set(10, 24, 11);
    c.set(12, 24, 13);
    c.set(14, 24, 15);
    c.set(16, 24, 15);
    // The banquet table: white cloth, gold runner, candelabra and twelve velvet chairs
    table(&mut c, 12, 42, 30, 7, 1, 15);
    c.hline(13, 40, 45, 6);
    for x in [19isize, 27, 35] {
        c.set(x, 45, 12);
    }
    for x in [13isize, 19, 25, 31, 37] {
        chair(&mut c, x, 37, 'n', 1, 7, 6);
        chair(&mut c, x, 50, 's', 1, 7, 6);
        c.set(x + 2, 43, 9);
        c.set(x + 2, 47, 9);
    }
    chair(&mut c, 7, 44, 'w', 1, 7, 6);
    chair(&mut c, 43, 44, 'e', 1, 7, 6);
    // A marble bust of Don Lurve on a plinth
    table(&mut c, 40, 67, 5, 5, 1, 9);
    c.circle(42.0, 66.0, 1.6, 1.8, 15);
    // The chandelier, hung over the middle of the hall: gold ring, crystals and candles
    c.circle(63.5, 54.0, 5.0, 3.0, 6);
    c.circle(63.5, 54.0, 3.5, 1.8, 9);
    c.set(63, 54, 15);
    c.set(64, 54, 15);
    for k in 0..6 {
        let a = k as f32 * std::f32::consts::PI / 3.0;
        c.set((63.5 + a.cos() * 4.6).round() as isize, (54.0 + a.sin() * 2.6).round() as isize, 12);
    }
    // A grand piano (14x10) with its lid propped, and the bench
    c.circle(17.0, 73.0, 7.0, 3.5, 1);
    c.rect(10, 64, 14, 9, 1);
    c.circle(17.0, 73.0, 6.0, 2.5, 8);
    c.rect(11, 65, 12, 8, 8);
    c.hline(11, 22, 65, 15);
    for x in (12..23isize).step_by(2) {
        c.set(x, 65, 1);
    }
    c.line(13, 67, 20, 72, 6);
    c.rect(13, 60, 8, 3, 1);
    c.hline(14, 19, 61, 10);
    // Red velvet sofas facing each other on a gold-bordered rug, a low table between, armchairs
    // at the ends
    c.rect(88, 44, 30, 26, 6);
    c.rect(89, 45, 28, 24, 2);
    c.stroke_rect(91, 47, 24, 20, 6);
    sofa(&mut c, 94, 46, 18, true, 1, 2, 7, 6);
    sofa(&mut c, 94, 62, 18, false, 1, 2, 7, 6);
    table(&mut c, 97, 54, 12, 5, 1, 10);
    c.hline(98, 107, 55, 6);
    c.set(103, 56, 13);
    c.set(100, 56, 15);
    armchair(&mut c, 89, 54, 'w', 1, 6, 7);
    armchair(&mut c, 111, 54, 'e', 1, 6, 7);
    // Two settees and a console table with a vase along the bottom of the hall
    sofa(&mut c, 84, 80, 16, false, 1, 2, 7, 6);
    sofa(&mut c, 26, 80, 16, false, 1, 2, 7, 6);
    table(&mut c, 102, 82, 8, 4, 1, 10);
    c.set(105, 82, 15);
    c.set(105, 81, 7);
    // Potted palms in the bottom corners
    palm(&mut c, 10.0, 86.0, 1, 13, 10);
    palm(&mut c, 118.0, 86.0, 1, 13, 10);
    c.encode()
}

/// Yellow Cottage: Alex and Ashley's cosy room with their patchwork-quilt bed, Timmy's little
/// bed and toy box, a wood stove, a kitchen counter and plate shelf, a round table with six
/// chairs, a settee and armchair by the rag rug, a rocking chair, a bookshelf and Ashley's desk.
pub(super) fn yellow_cottage_room() -> String {
    // 1 dark 2 wallpaper 3 wainscot 4 floor 5 floor seam 6 wood 7 blue 8 red 9 yellow 10 white
    // 11 iron 12 orange 13 green 14 pink 15 copper
    let mut c = make_interior_shell_64(
        &[
            "#2a1f1a", "#f2e2b0", "#d8cdb4", "#d6a972", "#c99c66", "#6e4a30", "#6a8ab0",
            "#c8322c", "#f2c23a", "#f6f1e2", "#2c2c30", "#f29a3a", "#3f7a45", "#e87aa0",
            "#c27a48",
        ],
        1,
        2,
        3,
        4,
        5,
        7,
    );
    fine_floor(&mut c, 4, 5, 7, 1, false);
    // Sprigged wallpaper and a boarded wainscot
    for y in [5isize, 9] {
        for x in (6 + (y % 4) * 2..122).step_by(8) {
            c.set(x, y, 14);
            c.set(x + 1, y + 1, 13);
        }
    }
    for x in (6..122isize).step_by(6) {
        c.vline(x, 12, 15, 6);
    }
    // A window with gingham curtains and a plant on the sill
    c.rect(55, 3, 18, 12, 1);
    c.rect(56, 4, 16, 10, 10);
    c.vline(64, 4, 13, 6);
    c.hline(56, 71, 8, 6);
    for y in 4..14isize {
        for x in (56..59isize).chain(69..72) {
            c.set(x, y, if (x + y) % 2 == 0 { 8 } else { 10 });
        }
    }
    c.rect(54, 14, 20, 2, 6);
    c.rect(62, 12, 2, 2, 15);
    c.set(62, 11, 13);
    c.set(63, 10, 8);
    // A framed family photo, a clock and the shelf of plates and jars
    c.rect(40, 5, 7, 6, 6);
    c.rect(41, 6, 5, 4, 9);
    c.set(42, 7, 14);
    c.set(44, 7, 14);
    c.set(43, 8, 14);
    c.circle(32.5, 7.5, 2.5, 2.5, 6);
    c.circle(32.5, 7.5, 1.6, 1.6, 10);
    c.vline(32, 6, 7, 1);
    c.rect(80, 5, 18, 5, 1);
    c.rect(81, 6, 16, 3, 6);
    for x in [82isize, 85, 88] {
        c.rect(x, 6, 2, 2, 10);
    }
    c.rect(92, 6, 1, 2, 9);
    c.rect(94, 6, 1, 2, 8);
    c.hline(81, 96, 9, 15);
    // Alex and Ashley's bed (13x15) with a headboard, two pillows and a patchwork quilt, and
    // a nightstand with a lamp
    c.rect(8, 18, 13, 16, 1);
    c.hline(9, 19, 18, 6);
    c.rect(9, 19, 11, 3, 3);
    c.rect(9, 19, 5, 2, 10);
    c.rect(15, 19, 5, 2, 10);
    for y in 22..33isize {
        for x in 9..20isize {
            let col = if (x - 9) % 3 == 2 || (y - 22) % 3 == 2 {
                10
            } else {
                [8u8, 9, 7, 14][(((x - 9) / 3 + (y - 22) / 3) % 4) as usize]
            };
            c.set(x, y, col);
        }
    }
    table(&mut c, 22, 19, 4, 4, 1, 6);
    c.set(23, 20, 9);
    // Timmy's little bed with a baseball blanket, and his toy box with a bat
    c.rect(30, 18, 8, 14, 1);
    c.rect(31, 19, 6, 3, 10);
    c.rect(31, 22, 6, 9, 7);
    c.circle(34.0, 26.0, 1.4, 1.4, 10);
    c.set(34, 26, 8);
    table(&mut c, 40, 19, 7, 4, 1, 8);
    c.line(41, 24, 46, 26, 15);
    // Kitchen: counter with a basin, a pie cooling and a breadboard; the wood stove and kettle
    c.rect(78, 18, 26, 6, 1);
    c.rect(79, 18, 24, 5, 6);
    c.rect(79, 18, 24, 2, 3);
    for x in (84..102isize).step_by(5) {
        c.vline(x, 20, 22, 1);
    }
    c.rect(82, 18, 5, 3, 11);
    c.rect(83, 19, 3, 1, 7);
    c.circle(92.0, 19.0, 1.6, 1.0, 15);
    c.rect(97, 18, 4, 2, 9);
    c.rect(110, 17, 8, 8, 1);
    c.rect(111, 18, 6, 6, 11);
    c.rect(112, 21, 4, 2, 12);
    c.circle(113.5, 19.0, 1.4, 1.0, 15);
    c.vline(115, 0, 16, 11);
    c.hline(114, 116, 10, 1);
    // Firewood stacked by the stove, and the cat asleep beside it
    c.rect(113, 28, 9, 5, 1);
    for (x, y) in [(114isize, 29isize), (117, 29), (115, 31), (118, 31)] {
        c.rect(x, y, 2, 1, 15);
    }
    c.circle(107.0, 30.0, 2.5, 1.6, 12);
    c.set(105, 28, 12);
    c.set(106, 30, 15);
    c.set(108, 29, 15);
    c.line(109, 31, 110, 32, 12);
    // Round table with a jug of flowers and plates, and six chairs round it
    c.circle(80.0, 46.0, 7.5, 5.0, 1);
    c.circle(80.0, 46.0, 6.5, 4.0, 6);
    c.set(80, 45, 14);
    c.set(80, 46, 10);
    for (x, y) in [(75isize, 46isize), (85, 46), (78, 43), (82, 49)] {
        c.set(x, y, 10);
    }
    for (x, y, b) in [
        (68isize, 44isize, 'w'),
        (89, 44, 'e'),
        (73, 37, 'n'),
        (83, 37, 'n'),
        (73, 52, 's'),
        (83, 52, 's'),
    ] {
        chair(&mut c, x, y, b, 1, 6, 15);
    }
    // Bookshelf against the left wall
    c.rect(4, 50, 5, 20, 1);
    for band in 0..3isize {
        let y0 = 51 + band * 6;
        for x in 5..8isize {
            c.vline(x, y0, y0 + 4, [8u8, 7, 13, 9, 14, 6][((x + band * 2) % 6) as usize]);
        }
        c.hline(5, 7, y0 + 5, 6);
    }
    // Rag rug with Timmy's glove and ball on it, a blue settee and an armchair round it
    c.circle(32.0, 62.0, 10.0, 5.0, 7);
    c.circle(32.0, 62.0, 7.5, 3.5, 10);
    c.circle(32.0, 62.0, 5.0, 2.2, 14);
    c.circle(32.0, 62.0, 2.5, 1.0, 8);
    c.circle(27.0, 61.0, 1.2, 1.0, 15);
    c.set(37, 63, 10);
    sofa(&mut c, 24, 72, 17, false, 1, 6, 7, 1);
    armchair(&mut c, 13, 58, 'w', 1, 6, 9);
    armchair(&mut c, 45, 58, 'e', 1, 6, 9);
    // Ashley's work-from-home desk with a laptop, papers and a mug, and her chair
    table(&mut c, 110, 46, 12, 6, 1, 6);
    c.rect(113, 47, 4, 3, 11);
    c.rect(114, 47, 2, 1, 7);
    c.set(119, 48, 10);
    c.set(111, 49, 10);
    chair(&mut c, 104, 47, 'w', 1, 7, 6);
    // A second little table by the window with two chairs, for tea
    table(&mut c, 98, 64, 8, 6, 1, 6);
    c.set(101, 66, 10);
    chair(&mut c, 93, 65, 'w', 1, 6, 15);
    chair(&mut c, 107, 65, 'e', 1, 6, 15);
    // Rocking chair with a cushion, a knitting basket, potted geraniums
    c.rect(110, 76, 6, 6, 1);
    c.rect(111, 77, 4, 4, 15);
    c.rect(112, 78, 2, 2, 14);
    c.vline(109, 75, 82, 6);
    c.vline(116, 75, 82, 6);
    c.hline(110, 115, 82, 6);
    c.circle(104.0, 80.0, 1.8, 1.5, 9);
    c.set(104, 79, 8);
    c.circle(119.5, 60.0, 2.2, 2.2, 13);
    c.set(119, 59, 8);
    c.set(120, 61, 8);
    c.circle(8.5, 86.0, 2.2, 2.2, 13);
    c.set(8, 86, 8);
    c.encode()
}

/// Ranch House: a 1970s wood-panelled den with a long orange sofa, recliners, a shag rug and
/// glass coffee table, a TV console, a beanbag and swivel chair, a kitchen with a harvest-gold
/// fridge, a breakfast bar with stools, a dinette, and a bed with a striped blanket.
pub(super) fn ranch_house_room() -> String {
    // 1 dark 2 panelling 3 panel seam 4 floor 5 floor seam 6 orange 7 olive 8 dark wood
    // 9 TV blue 10 white 11 harvest gold 12 lamp yellow 13 glass 14 green 15 rust
    let mut c = make_interior_shell_64(
        &[
            "#241f1a", "#9a7048", "#6e4e30", "#c8a070", "#bb9262", "#d8742a", "#7a8a3a",
            "#5a3a24", "#6ab0d0", "#eeeae0", "#d9a43a", "#fff3b8", "#9fb4bc", "#3f7a45",
            "#a8643a",
        ],
        1,
        2,
        3,
        4,
        5,
        7,
    );
    fine_floor(&mut c, 4, 5, 7, 1, false);
    // Wood panelling with grooves and grain
    for y in 4..12isize {
        for x in 4..124isize {
            if x % 5 == 0 || (x * 5 + y * 3) % 13 == 0 {
                c.set(x, y, 3);
            }
        }
    }
    // Mounted antlers over the sofa, and a gold starburst clock
    c.rect(23, 7, 5, 4, 8);
    c.rect(24, 7, 3, 2, 10);
    c.line(24, 7, 21, 4, 10);
    c.line(26, 7, 29, 4, 10);
    c.set(22, 3, 10);
    c.set(28, 3, 10);
    for k in 0..12 {
        let a = k as f32 * std::f32::consts::TAU / 12.0;
        let r = if k % 2 == 0 { 4.0 } else { 3.0 };
        c.line(
            (52.0 + a.cos() * 1.5).round() as isize,
            (8.0 + a.sin() * 1.5).round() as isize,
            (52.0 + a.cos() * r).round() as isize,
            (8.0 + a.sin() * r).round() as isize,
            11,
        );
    }
    c.circle(52.0, 8.0, 1.5, 1.5, 12);
    c.set(52, 8, 1);
    // Kitchen window with gold curtains, and an orange wall phone
    c.rect(82, 3, 14, 10, 1);
    c.rect(83, 4, 12, 8, 13);
    c.vline(88, 4, 11, 1);
    c.rect(83, 4, 2, 8, 11);
    c.rect(93, 4, 2, 8, 11);
    c.hline(82, 95, 3, 6);
    c.rect(100, 6, 2, 4, 6);
    c.line(101, 10, 99, 14, 1);
    // The long orange sofa, an end table with a lava lamp, and a floor lamp
    sofa(&mut c, 9, 19, 32, true, 1, 15, 6, 15);
    table(&mut c, 42, 20, 5, 5, 1, 8);
    c.set(44, 21, 6);
    c.set(44, 22, 12);
    c.circle(51.0, 22.0, 1.8, 1.8, 11);
    c.set(51, 22, 12);
    // Shag rug with fringe and a glass coffee table with magazines and a candy dish
    c.rect(14, 31, 28, 14, 15);
    for y in 31..45isize {
        for x in 14..42isize {
            if (x * 7 + y * 3) % 5 == 0 {
                c.set(x, y, 6);
            }
        }
    }
    for x in (14..42isize).step_by(2) {
        c.set(x, 30, 15);
        c.set(x, 45, 15);
    }
    table(&mut c, 20, 35, 16, 6, 1, 13);
    c.line(22, 39, 24, 36, 10);
    c.rect(26, 37, 3, 2, 10);
    c.set(32, 38, 11);
    // Olive recliners beside the rug and an orange swivel chair
    armchair(&mut c, 6, 30, 'w', 1, 7, 14);
    armchair(&mut c, 6, 40, 'w', 1, 7, 14);
    armchair(&mut c, 44, 34, 'e', 1, 11, 6);
    // The TV console: a wooden cabinet with speaker grilles, a blue screen and rabbit ears
    table(&mut c, 18, 54, 20, 6, 1, 8);
    c.rect(24, 54, 8, 5, 1);
    c.rect(25, 55, 6, 3, 9);
    c.set(25, 55, 10);
    for y in [55isize, 57] {
        c.hline(19, 22, y, 3);
        c.hline(33, 36, y, 3);
    }
    c.line(27, 54, 25, 51, 11);
    c.line(29, 54, 31, 51, 11);
    // An orange beanbag
    c.circle(12.0, 58.0, 3.2, 2.8, 1);
    c.circle(12.0, 58.0, 2.3, 1.9, 6);
    c.set(11, 57, 12);
    // Kitchen counter with the sink, the stove, a toaster and canisters; the harvest-gold fridge
    c.rect(70, 18, 36, 6, 1);
    c.rect(71, 18, 34, 5, 8);
    c.rect(71, 18, 34, 2, 10);
    for x in (76..104isize).step_by(5) {
        c.vline(x, 20, 22, 1);
    }
    c.rect(74, 18, 5, 3, 13);
    c.rect(86, 18, 7, 5, 1);
    for (x, y) in [(87isize, 19isize), (90, 19), (87, 21), (90, 21)] {
        c.hline(x, x + 1, y, 15);
    }
    c.rect(96, 18, 3, 2, 11);
    c.set(101, 18, 6);
    c.set(102, 18, 7);
    c.rect(110, 16, 8, 12, 1);
    c.rect(111, 17, 6, 10, 11);
    c.hline(111, 116, 20, 8);
    c.vline(112, 18, 19, 8);
    c.vline(112, 22, 25, 8);
    c.set(115, 23, 6);
    c.set(114, 25, 9);
    // Breakfast bar with a fruit bowl and five orange stools
    table(&mut c, 72, 31, 26, 4, 1, 10);
    c.set(85, 32, 6);
    c.set(84, 32, 14);
    for x in [75.0f32, 80.0, 85.0, 90.0, 95.0] {
        c.circle(x, 38.0, 1.6, 1.6, 1);
        c.set(x as isize, 38, 6);
    }
    // A dinette: table for four with olive chairs
    table(&mut c, 80, 52, 12, 8, 1, 10);
    c.hline(81, 90, 52, 11);
    c.set(85, 55, 6);
    chair(&mut c, 75, 54, 'w', 1, 7, 14);
    chair(&mut c, 93, 54, 'e', 1, 7, 14);
    chair(&mut c, 81, 47, 'n', 1, 7, 14);
    chair(&mut c, 87, 61, 's', 1, 7, 14);
    // The bed (13x15): wooden headboard, pillows, an orange-and-gold striped blanket,
    // a nightstand with a lamp and a rag rug beside it
    c.rect(106, 56, 14, 16, 1);
    c.hline(107, 118, 56, 8);
    c.rect(107, 57, 12, 3, 10);
    c.rect(108, 57, 4, 2, 13);
    c.rect(114, 57, 4, 2, 13);
    c.rect(107, 60, 12, 11, 6);
    for y in (61..71isize).step_by(3) {
        c.hline(107, 118, y, 11);
    }
    table(&mut c, 100, 56, 4, 4, 1, 8);
    c.set(101, 57, 12);
    c.rect(104, 75, 12, 5, 15);
    for y in [76isize, 78] {
        c.hline(105, 114, y, 6);
    }
    // A record cabinet with a turntable, a potted plant and a cocktail cart
    c.rect(4, 70, 5, 12, 1);
    c.rect(5, 71, 3, 10, 8);
    for y in (73..80isize).step_by(2) {
        c.hline(5, 7, y, [6u8, 9, 11, 14][((y - 73) / 2) as usize]);
    }
    c.set(6, 71, 1);
    c.circle(10.0, 87.0, 2.2, 2.2, 14);
    c.set(10, 87, 8);
    table(&mut c, 30, 78, 8, 5, 1, 8);
    c.hline(31, 36, 79, 11);
    c.set(32, 80, 13);
    c.set(34, 80, 6);
    c.encode()
}

/// Old Trailer: Robert's messy trailer with a saggy couch, an old car seat, an old TV on a
/// milk crate, camp chairs and a cooler, pizza boxes, beer cans everywhere, a kitchenette,
/// a folding table with four chairs, an unmade mattress, the kid's cot, laundry, a box fan,
/// a dartboard and a trash bag.
pub(super) fn old_trailer_room() -> String {
    // 1 dark 2 panelling 3 panel seam 4 lino 5 lino seam 6 couch rust 7 olive 8 cushion
    // 9 grey 10 screen blue 11 steel 12 red 13 cream 14 blue 15 green
    let mut c = make_interior_shell_64(
        &[
            "#241a14", "#8a6038", "#6a4628", "#d8c890", "#ccbb82", "#a8643a", "#5a5a3a",
            "#6e3e22", "#4a4a50", "#6ab0d0", "#c4ccd2", "#c8322c", "#d8d0b8", "#2f6fb0",
            "#5f8a3a",
        ],
        1,
        2,
        3,
        4,
        5,
        7,
    );
    fine_floor(&mut c, 4, 5, 7, 1, true);
    // Scuffs on the lino
    for (x, y) in [(40isize, 30isize), (90, 66), (60, 50), (30, 58), (100, 36)] {
        c.hline(x, x + 2, y, 5);
    }
    // Fake wood panelling, a water stain, a window with a bent blind, a flag pinned up, a
    // dartboard
    for x in (6..124isize).step_by(6) {
        c.vline(x, 4, 11, 3);
    }
    c.circle(30.0, 8.0, 3.0, 2.0, 3);
    c.circle(30.0, 8.0, 2.0, 1.0, 2);
    c.rect(52, 3, 14, 10, 1);
    c.rect(53, 4, 12, 8, 10);
    for y in (4..12isize).step_by(2) {
        c.hline(53, 64, y, 11);
    }
    c.line(58, 5, 64, 10, 9);
    c.rect(84, 4, 10, 6, 14);
    for y in 4..10isize {
        c.hline(88, 93, y, if y % 2 == 0 { 12 } else { 13 });
    }
    c.set(85, 5, 13);
    c.set(86, 7, 13);
    c.set(84, 4, 11);
    c.set(93, 4, 11);
    c.circle(42.0, 8.0, 2.6, 2.6, 1);
    c.circle(42.0, 8.0, 1.8, 1.8, 13);
    c.circle(42.0, 8.0, 0.9, 0.9, 12);
    c.set(43, 7, 11);
    // Saggy couch with a stain and the remote
    sofa(&mut c, 10, 19, 20, true, 1, 8, 6, 8);
    c.set(14, 22, 13);
    c.set(25, 22, 12);
    c.set(31, 22, 1);
    // Pizza boxes stacked by the couch, one open with half a pizza left
    table(&mut c, 33, 20, 7, 6, 1, 13);
    c.hline(34, 38, 22, 3);
    table(&mut c, 41, 20, 7, 6, 1, 13);
    c.circle(44.0, 23.0, 2.2, 2.0, 6);
    c.circle(44.0, 23.0, 1.4, 1.0, 12);
    c.set(44, 23, 15);
    c.rect(44, 23, 2, 2, 13);
    // An old TV with rabbit ears on a blue milk crate, facing the couch
    table(&mut c, 17, 41, 8, 4, 1, 14);
    c.set(19, 42, 1);
    c.set(22, 42, 1);
    c.rect(17, 35, 8, 6, 1);
    c.rect(18, 36, 6, 4, 9);
    c.rect(19, 36, 4, 3, 10);
    c.line(19, 35, 18, 33, 11);
    c.line(22, 35, 23, 33, 11);
    // Camp chairs, an old car seat used as a couch, and a cooler
    for (x, y, col) in [(8isize, 33isize, 15u8), (30, 33, 14), (40, 42, 15)] {
        c.rect(x, y, 5, 5, 1);
        for yy in y + 1..y + 4 {
            c.hline(x + 1, x + 3, yy, if yy % 2 == 0 { col } else { 13 });
        }
    }
    sofa(&mut c, 30, 62, 13, false, 1, 9, 11, 9);
    c.set(36, 63, 1);
    // A worn olive armchair and a stack of cardboard boxes
    armchair(&mut c, 6, 46, 'w', 1, 7, 8);
    c.set(9, 48, 13);
    table(&mut c, 100, 52, 7, 6, 1, 6);
    c.hline(101, 105, 54, 13);
    table(&mut c, 101, 47, 5, 5, 1, 6);
    c.vline(103, 48, 50, 13);
    table(&mut c, 32, 46, 6, 4, 1, 12);
    c.hline(33, 36, 47, 13);
    // Kitchenette: stove with a pot, a sink piled with dishes, a microwave, the mini-fridge
    c.rect(70, 18, 34, 6, 1);
    c.rect(71, 18, 32, 5, 3);
    c.rect(71, 18, 32, 2, 13);
    c.rect(72, 18, 7, 5, 9);
    for (x, y) in [(73isize, 19isize), (76, 19), (73, 21), (76, 21)] {
        c.set(x, y, 1);
    }
    c.circle(74.0, 19.5, 1.2, 1.0, 11);
    c.rect(84, 18, 7, 4, 11);
    for (x, y, col) in [(85isize, 19isize, 14u8), (86, 19, 13), (87, 20, 12), (88, 19, 13), (89, 20, 14)] {
        c.set(x, y, col);
    }
    c.rect(95, 18, 5, 3, 9);
    c.rect(96, 19, 2, 1, 10);
    c.rect(110, 17, 7, 9, 1);
    c.rect(111, 18, 5, 7, 11);
    c.vline(112, 19, 23, 9);
    c.rect(114, 19, 2, 2, 13);
    c.set(115, 23, 12);
    // Folding table (12x8) with an overflowing ashtray, cans and cards, and four folding chairs
    table(&mut c, 80, 44, 12, 8, 1, 13);
    c.circle(83.5, 47.0, 1.2, 1.2, 9);
    c.set(83, 47, 13);
    c.rect(88, 46, 1, 2, 11);
    c.set(88, 46, 12);
    c.rect(85, 49, 2, 1, 10);
    for (x, y, b) in [(75isize, 46isize, 'w'), (93, 46, 'e'), (84, 39, 'n'), (84, 53, 's')] {
        chair(&mut c, x, y, b, 1, 11, 9);
    }
    // Robert's unmade mattress on the floor, a pillow and a crumpled blanket
    c.rect(7, 66, 14, 16, 1);
    c.rect(8, 67, 12, 14, 13);
    c.rect(9, 68, 5, 3, 11);
    c.circle(15.0, 75.0, 4.0, 3.5, 14);
    c.line(12, 74, 18, 77, 10);
    c.circle(10.0, 79.0, 1.2, 0.8, 5);
    // The kid's cot along the right wall, with a pillow and a blue blanket
    c.rect(114, 50, 8, 14, 1);
    c.rect(115, 51, 6, 12, 7);
    c.rect(115, 51, 6, 2, 13);
    c.rect(115, 55, 6, 7, 14);
    // A laundry pile, a box fan, a trash bag
    c.circle(45.0, 80.0, 4.0, 3.0, 1);
    c.circle(45.0, 80.0, 3.0, 2.0, 14);
    for (x, y, col) in [(43isize, 79isize, 12u8), (45, 81, 15), (47, 79, 13), (44, 80, 9)] {
        c.set(x, y, col);
    }
    c.circle(100.0, 70.0, 3.0, 3.0, 1);
    c.circle(100.0, 70.0, 2.2, 2.2, 9);
    c.line(99, 69, 101, 71, 11);
    c.line(99, 71, 101, 69, 11);
    c.circle(116.0, 85.0, 3.5, 3.0, 1);
    c.circle(116.0, 85.0, 2.6, 2.0, 9);
    c.set(116, 82, 13);
    // Beer cans everywhere
    for (x, y, upright) in [
        (14isize, 58isize, true),
        (49, 32, false),
        (62, 40, true),
        (38, 56, false),
        (60, 58, true),
        (90, 62, false),
        (104, 40, true),
        (80, 80, true),
        (47, 88, false),
        (24, 88, false),
        (70, 34, true),
        (106, 86, false),
        (52, 28, true),
        (96, 32, false),
        (26, 46, true),
    ] {
        if upright {
            c.rect(x, y, 1, 2, 11);
            c.set(x, y, 12);
        } else {
            c.rect(x, y, 2, 1, 11);
            c.set(x, y, 12);
        }
    }
    c.encode()
}

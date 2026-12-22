//! The rest of the Northern California town: a car dealership on the highway, the town park,
//! the elementary school, a steel water tower, the ball field, a white steepled church, a
//! run-down antique shop, a junky single-wide trailer, the loggers' bar, three houses
//! (the Lurves' mansion, a yellow cottage and a 1960s ranch house), the Town Hall and the gun
//! shop. Each is a 48x48 exterior
//! plus a 48x48 top-down cutaway interior, drawn with the same `Canvas` as the downtown shops.

use super::Canvas;

const OUTLINE: &str = "#1c1a1d";

/// Repaints every pixel of colour `from` inside the inclusive box with colour `to`.
fn recolor(c: &mut Canvas, x0: isize, y0: isize, x1: isize, y1: isize, from: u8, to: u8) {
    for y in y0.max(0)..=y1.min(c.h as isize - 1) {
        for x in x0.max(0)..=x1.min(c.w as isize - 1) {
            let i = y as usize * c.w + x as usize;
            if c.px[i] == from {
                c.px[i] = to;
            }
        }
    }
}

/// Lap siding: fills the box with `base` and draws a `line` every `every` rows.
fn lap_siding(c: &mut Canvas, x0: isize, y0: isize, x1: isize, y1: isize, base: u8, line: u8, every: isize) {
    c.rect(x0, y0, x1 - x0 + 1, y1 - y0 + 1, base);
    let mut y = y0 + every - 1;
    while y <= y1 {
        c.hline(x0, x1, y, line);
        y += every;
    }
}

/// Lit sash window: outline, trim frame, bright upper glass over warm lower glass, with a
/// centre muntin (when wide enough) and a mid rail.
#[allow(clippy::too_many_arguments)]
fn glow_window(c: &mut Canvas, x: isize, y: isize, w: isize, h: isize, outline: u8, trim: u8, bright: u8, glow: u8) {
    c.rect(x, y, w, h, outline);
    c.rect(x + 1, y + 1, w - 2, h - 2, trim);
    c.rect(x + 2, y + 2, w - 4, h - 4, glow);
    c.rect(x + 2, y + 2, w - 4, (h - 4) / 2, bright);
    if w >= 7 && w % 2 == 1 {
        c.vline(x + w / 2, y + 2, y + h - 3, trim);
    }
    c.hline(x + 2, x + w - 3, y + 1 + (h - 2) / 2, trim);
}

/// Front gable: a triangle centred between columns `cl` and `cl + 1`, apex row `y_top`, eave
/// row `y_bot` with half-width `half_bot`; outline on the rakes, a 2px `edge` band (the roof's
/// edge seen end-on) and `fill` (the gable wall) inside.
#[allow(clippy::too_many_arguments)]
fn front_gable(c: &mut Canvas, cl: isize, y_top: isize, y_bot: isize, half_bot: isize, outline: u8, edge: u8, fill: u8) {
    let rows = (y_bot - y_top).max(1);
    for y in y_top..=y_bot {
        let half = (half_bot * (y - y_top)) / rows;
        let (x0, x1) = (cl - half, cl + 1 + half);
        c.hline(x0, x1, y, if y == y_top { outline } else { fill });
        for k in 0..3 {
            let col = if k == 0 { outline } else { edge };
            c.set(x0 + k, y, col);
            c.set(x1 - k, y, col);
        }
        // The edge band follows the slope: also paint the pixels just under the rake.
        if y > y_top {
            c.set(x0 + 1, y - 1, edge);
            c.set(x1 - 1, y - 1, edge);
        }
    }
}

/// Front view of a car, 12x8, at `(x, y)` (top-left).
#[allow(clippy::too_many_arguments)]
fn car_front(c: &mut Canvas, x: isize, y: isize, body: u8, shade: u8, glass: u8, light: u8, chrome: u8, tyre: u8, outline: u8) {
    c.rect(x + 2, y, 8, 4, outline);
    c.rect(x + 3, y + 1, 6, 2, glass);
    c.set(x + 4, y + 1, chrome);
    c.rect(x, y + 3, 12, 4, outline);
    c.rect(x + 1, y + 3, 10, 3, body);
    c.hline(x + 1, x + 10, y + 5, shade);
    c.rect(x + 1, y + 4, 2, 1, light);
    c.rect(x + 9, y + 4, 2, 1, light);
    c.rect(x + 4, y + 4, 4, 2, outline);
    c.hline(x + 5, x + 6, y + 4, chrome);
    c.hline(x, x + 11, y + 6, chrome);
    c.set(x, y + 6, outline);
    c.set(x + 11, y + 6, outline);
    c.rect(x + 1, y + 7, 2, 1, tyre);
    c.rect(x + 9, y + 7, 2, 1, tyre);
}

/// Pointed-arch (lancet) stained-glass window, 5 wide, apex at `(x + 2, y)`, `h` tall.
fn lancet(c: &mut Canvas, x: isize, y: isize, h: isize, outline: u8, glass: &[u8]) {
    c.set(x + 2, y, outline);
    c.rect(x + 1, y + 1, 3, 1, outline);
    c.rect(x, y + 2, 5, h - 2, outline);
    c.set(x + 2, y + 1, glass[0]);
    for (i, yy) in (y + 2..y + h - 1).enumerate() {
        c.hline(x + 1, x + 3, yy, glass[(i / 2) % glass.len()]);
    }
    c.vline(x + 2, y + 3, y + h - 2, outline);
}

// ---------------------------------------------------------------------------
// Water Tower (footprint 4): steel tank on four legs, with a pump room at its foot
// ---------------------------------------------------------------------------
pub(super) fn water_tower_exterior() -> String {
    // 1 outline 2 tank light 3 tank mid 4 tank shadow 5 roof 6 letters 7 steel 8 steel dark
    // 9 concrete 10 rust 11 beacon
    let mut c = Canvas::new(
        48,
        48,
        &[
            OUTLINE, "#e4eaee", "#bcc7cf", "#8d9ca8", "#66727c", "#2d5f9a", "#7c8790", "#4e5860",
            "#a3a29c", "#9a5a34", "#d8402f",
        ],
    );
    // Legs as (top-left x, bottom-left x); each leg is 4px: outline, steel, dark steel, outline.
    let legs = [(10isize, 5isize), (17, 16), (27, 28), (34, 39)];
    let leg_left = |i: usize, y: isize| -> isize {
        let (tx, bx) = legs[i];
        tx + ((bx - tx) * (y - 22)) / 22
    };
    // Bracing: struts and X-rods between neighbouring legs, behind the legs.
    for (y0, y1) in [(23isize, 30isize), (30, 37), (37, 44)] {
        for i in 0..3 {
            let a0 = leg_left(i, y0) + 3;
            let a1 = leg_left(i, y1) + 3;
            let b0 = leg_left(i + 1, y0);
            let b1 = leg_left(i + 1, y1);
            c.line(a0, y0, b1, y1, 8);
            c.line(a1, y1, b0, y0, 8);
        }
        c.hline(leg_left(0, y0), leg_left(3, y0) + 3, y0, 8);
    }
    for i in 0..4 {
        for y in 22..=44 {
            let x = leg_left(i, y);
            c.set(x, y, 1);
            c.set(x + 1, y, 7);
            c.set(x + 2, y, 8);
            c.set(x + 3, y, 1);
        }
        let bx = leg_left(i, 44);
        c.rect(bx - 1, 44, 6, 3, 1);
        c.rect(bx, 45, 4, 1, 9);
    }
    // Riser pipe straight down the middle
    c.rect(21, 22, 6, 23, 1);
    c.rect(22, 22, 4, 23, 3);
    c.vline(22, 22, 44, 2);
    c.vline(25, 22, 44, 4);
    c.rect(20, 44, 8, 3, 1);
    c.rect(21, 45, 6, 1, 9);

    // Tank: cylinder with a rounded bowl underneath
    c.circle(23.5, 18.5, 16.5, 4.8, 1);
    c.rect(7, 6, 34, 13, 1);
    c.circle(23.5, 18.5, 15.5, 3.8, 3);
    c.rect(8, 7, 32, 12, 3);
    recolor(&mut c, 12, 7, 19, 23, 3, 2);
    recolor(&mut c, 33, 7, 40, 23, 3, 4);
    // Weld seams
    for y in [9isize, 16] {
        recolor(&mut c, 8, y, 39, y, 2, 3);
        recolor(&mut c, 8, y, 39, y, 4, 5);
    }
    let tw = Canvas::text_width("REDWOOD");
    c.text(8 + (32 - tw) / 2, 10, "REDWOOD", 6);
    // Rust weeping from the seams
    for (x, y0, y1) in [(14isize, 17isize, 19isize), (29, 17, 18), (36, 10, 12)] {
        c.vline(x, y0, y1, 10);
    }

    // Conical roof with a finial and a red aircraft beacon
    for y in 1..=6isize {
        let half = (y - 1) * 3 + 1;
        let (x0, x1) = (23 - half, 24 + half);
        c.hline(x0, x1, y, 5);
        c.hline(x0, (x0 + x1) / 2 - 2, y, 4);
        c.set(x0, y, 1);
        c.set(x1, y, 1);
    }
    c.hline(22, 25, 1, 1);
    c.rect(23, 0, 2, 1, 11);

    // Catwalk round the tank: railing, posts and deck
    c.hline(4, 43, 18, 1);
    for x in (4..=43).step_by(3) {
        c.vline(x, 18, 21, 1);
    }
    c.rect(4, 21, 40, 2, 1);
    c.hline(5, 42, 21, 7);
    // Ladder from the ground up the riser to the catwalk
    for y in (24..=42).step_by(3) {
        c.hline(22, 25, y, 8);
    }
    c.encode()
}

// ---------------------------------------------------------------------------
// Car Dealership (footprint 4): glass showroom on the highway with a lot full of cars
// ---------------------------------------------------------------------------
pub(super) fn car_dealership_exterior() -> String {
    // 1 outline 2 white 3 white shadow 4 blue dark 5 blue 6 glass dark 7 glass light
    // 8 asphalt 9 white paint 10 red 11 red dark 12 yellow 13 tyre 14 green 15 chrome
    let mut c = Canvas::new(
        48,
        48,
        &[
            OUTLINE, "#eef0ea", "#c4c8c4", "#1f4f8a", "#3a78c2", "#4a6f86", "#9fd0e6", "#5c5c62",
            "#f4f4ee", "#c8322c", "#82201d", "#f2c23a", "#2c2c30", "#3fa35a", "#9aa0a6",
        ],
    );
    // Lot
    c.rect(0, 34, 48, 13, 1);
    c.rect(1, 35, 46, 11, 8);
    for x in [4isize, 17, 30, 43] {
        c.vline(x, 37, 45, 9);
    }
    // Showroom walls and the big glass front
    c.rect(3, 19, 42, 16, 1);
    c.rect(4, 19, 40, 15, 2);
    c.vline(43, 19, 33, 3);
    c.rect(6, 21, 37, 12, 1);
    c.rect(7, 22, 35, 10, 7);
    c.rect(7, 28, 35, 4, 6);
    for x in [18isize, 30] {
        c.vline(x, 22, 31, 2);
    }
    // A shiny new car on the showroom floor, then the glass door
    car_front(&mut c, 10, 24, 12, 3, 6, 9, 15, 13, 1);
    c.rect(33, 23, 7, 10, 1);
    c.rect(34, 24, 5, 9, 6);
    c.set(37, 28, 2);
    // Reflections on the glass
    for (x0, y0) in [(22isize, 30isize), (25, 30)] {
        c.line(x0, y0, x0 + 5, y0 - 7, 9);
    }
    // Fascia sign
    c.rect(2, 11, 44, 9, 1);
    c.rect(3, 12, 42, 7, 4);
    c.hline(3, 44, 18, 5);
    let tw = Canvas::text_width("AUTO SALES");
    c.text(3 + (42 - tw) / 2, 13, "AUTO SALES", 9);
    // Pennant string between two poles, balloons on the left pole
    for x in [1isize, 46] {
        c.vline(x, 4, 34, 13);
    }
    for x in 1..=46isize {
        let t = (x as f32 - 23.5) / 22.5;
        let y = 4 + ((1.0 - t * t) * 4.0).round() as isize;
        c.set(x, y, 13);
        if x % 3 == 0 && x > 1 && x < 46 {
            let col = [10u8, 12, 5, 14][((x / 3) % 4) as usize];
            c.set(x, y + 1, col);
            c.set(x + 1, y + 1, col);
            c.set(x, y + 2, col);
        }
    }
    for (bx, by, col) in [(2.5f32, 1.5f32, 10u8), (5.0, 2.5, 12), (3.5, 4.0, 5)] {
        c.circle(bx, by, 1.4, 1.6, col);
    }
    // Cars for sale on the lot, a price sticker on each windscreen
    for (x, body, shade, light) in [(5isize, 10u8, 11u8, 12u8), (18, 5, 4, 12), (31, 12, 3, 9)] {
        car_front(&mut c, x, 37, body, shade, 6, light, 15, 13, 1);
        c.set(x + 7, 38, 9);
    }
    c.encode()
}

// ---------------------------------------------------------------------------
// Town Park (footprint 4): white gazebo under two valley oaks, benches and flower beds
// ---------------------------------------------------------------------------
pub(super) fn town_park_exterior() -> String {
    // 1 outline 2 lawn 3 lawn light 4 tree dark 5 tree mid 6 tree light 7 trunk 8 white
    // 9 white shadow 10 gazebo roof 11 roof dark 12 path 13 red flowers 14 yellow flowers 15 sign
    let mut c = Canvas::new(
        48,
        48,
        &[
            OUTLINE, "#6fa64a", "#86bd58", "#2f5e2c", "#3f7a35", "#5c9a44", "#5a3a24", "#f2efe4",
            "#c9c4b4", "#557a74", "#3b5550", "#d6c49a", "#d8402f", "#f2c23a", "#87593a",
        ],
    );
    // Lawn with mowing stripes
    c.rect(2, 27, 44, 20, 2);
    c.hline(4, 43, 26, 2);
    for x in (4..44isize).step_by(8) {
        c.rect(x, 27, 4, 20, 3);
    }
    // Two big valley oaks behind the gazebo
    for (tx, ty) in [(9.5f32, 14.5f32), (38.5, 13.5)] {
        let x = tx as isize;
        c.rect(x - 1, ty as isize + 6, 3, 10, 1);
        c.vline(x, ty as isize + 6, ty as isize + 14, 7);
        c.circle(tx, ty, 9.0, 8.0, 1);
        c.circle(tx, ty, 8.0, 7.0, 5);
        c.circle(tx + 2.0, ty + 2.5, 5.5, 4.0, 4);
        c.circle(tx - 2.5, ty - 2.5, 4.0, 3.0, 6);
        c.circle(tx - 4.0, ty + 1.0, 1.8, 1.4, 6);
        c.circle(tx + 4.5, ty - 2.0, 1.6, 1.3, 6);
    }
    // Gazebo: octagonal roof, open sides with white posts and railing, raised floor, steps
    c.rect(12, 33, 24, 4, 1);
    c.rect(13, 33, 22, 2, 8);
    c.rect(13, 35, 22, 1, 9);
    c.rect(12, 19, 24, 14, 4);
    for x in [12isize, 18, 29, 35] {
        c.rect(x, 19, 1, 15, 1);
    }
    for x in [13isize, 19, 30, 34] {
        c.vline(x, 20, 32, 8);
    }
    c.hline(13, 34, 27, 8);
    for x in (14..34isize).step_by(2) {
        c.vline(x, 28, 32, 9);
    }
    for y in 6..=19isize {
        let half = 2 + ((y - 6) * 11) / 13;
        let (x0, x1) = (23 - half, 24 + half);
        c.hline(x0, x1, y, 10);
        c.hline(24, x1, y, 11);
        c.set(x0, y, 1);
        c.set(x1, y, 1);
    }
    c.hline(21, 26, 6, 1);
    c.vline(23, 3, 5, 8);
    c.vline(24, 3, 5, 9);
    // Scalloped white trim under the eaves
    c.hline(10, 37, 20, 1);
    for x in (11..37isize).step_by(2) {
        c.set(x, 21, 8);
    }
    // Steps and a path down to the street
    for (i, y) in (37..40isize).enumerate() {
        let i = i as isize;
        c.hline(19 - i, 28 + i, y, if y % 2 == 0 { 8 } else { 9 });
    }
    for y in 40..48isize {
        let w = (y - 40) / 2;
        c.hline(20 - w, 27 + w, y, 12);
    }
    // Park sign on two posts
    c.rect(0, 32, 19, 9, 1);
    c.rect(1, 33, 17, 7, 15);
    let tw = Canvas::text_width("PARK");
    c.text(1 + (17 - tw) / 2, 34, "PARK", 8);
    for x in [3isize, 14] {
        c.rect(x, 41, 2, 4, 1);
        c.vline(x, 41, 44, 7);
    }
    // Bench on the right
    c.rect(32, 36, 12, 2, 1);
    c.hline(33, 42, 36, 15);
    c.rect(31, 39, 14, 2, 1);
    c.hline(32, 43, 39, 15);
    for x in [33isize, 41] {
        c.vline(x, 41, 43, 1);
    }
    // Lamp post beside the path
    c.vline(45, 28, 44, 1);
    c.rect(44, 26, 3, 3, 1);
    c.set(45, 27, 14);
    // Flower beds along the front
    for x in (6..44isize).step_by(2) {
        if (17..31).contains(&x) {
            continue;
        }
        c.set(x, 45, 4);
        c.set(x, 44, if x % 4 == 0 { 13 } else { 14 });
        c.set(x + 1, 45, 5);
    }
    c.encode()
}

// ---------------------------------------------------------------------------
// Elementary School (footprint 4): red brick with a bell cupola, a flagpole and tall windows
// ---------------------------------------------------------------------------
pub(super) fn school_exterior() -> String {
    // 1 outline 2 brick 3 brick dark 4 mortar 5 white 6 white shadow 7 roof dark 8 roof mid
    // 9 roof light 10 window bright 11 window glow 12 gold 13 door green 14 flag blue 15 concrete
    let mut c = Canvas::new(
        48,
        48,
        &[
            OUTLINE, "#a8432f", "#7a2e22", "#c98a6e", "#f2efe4", "#c9c4b4", "#3d4650", "#5d6874",
            "#8792a0", "#fff3b8", "#eaa944", "#d9a43a", "#2f5d4a", "#2d4f9a", "#a3a29c",
        ],
    );
    // Brick facade
    c.rect(2, 16, 44, 27, 1);
    c.rect(3, 17, 42, 25, 2);
    for y in 17..42isize {
        if (y - 17) % 3 == 2 {
            c.hline(3, 44, y, 4);
        } else {
            let off = if ((y - 17) / 3) % 2 == 0 { 0 } else { 3 };
            for x in (3 + off..45).step_by(6) {
                c.set(x, y, 4);
            }
        }
    }
    recolor(&mut c, 40, 17, 44, 41, 2, 3);
    // Hipped slate roof with a white cornice
    c.shingled_roof(24, 8, 16, 16, 22, 1, 7, 8, 9, 5);
    c.rect(2, 16, 44, 2, 5);
    c.hline(2, 45, 17, 6);
    c.hline(2, 45, 15, 1);
    // Parapet name board on the roof
    c.rect(11, 8, 26, 7, 1);
    c.rect(12, 9, 24, 5, 5);
    let tw = Canvas::text_width("SCHOOL");
    c.text(12 + (24 - tw) / 2, 9, "SCHOOL", 2);
    // Bell cupola on the ridge
    c.rect(19, 3, 10, 1, 1);
    c.hline(21, 26, 2, 1);
    c.hline(22, 25, 1, 8);
    c.hline(23, 24, 0, 1);
    c.set(22, 2, 8);
    c.set(25, 2, 8);
    c.rect(20, 4, 8, 5, 1);
    c.rect(21, 4, 6, 4, 5);
    c.rect(22, 5, 4, 3, 1);
    c.rect(23, 5, 2, 2, 12);
    c.hline(22, 25, 7, 12);
    // Tall classroom windows
    for x in [3isize, 10, 32, 39] {
        c.rect(x, 20, 6, 15, 1);
        c.rect(x + 1, 21, 4, 13, 11);
        c.rect(x + 1, 21, 4, 6, 10);
        c.hline(x + 1, x + 4, 27, 5);
        c.hline(x, x + 5, 35, 5);
        c.hline(x, x + 5, 36, 6);
    }
    // Entrance: white portico with a pediment, columns and green double doors
    for (i, y) in (24..=27isize).enumerate() {
        let i = i as isize;
        c.hline(22 - i * 2, 25 + i * 2, y, if i == 0 { 1 } else { 5 });
        c.set(22 - i * 2, y, 1);
        c.set(25 + i * 2, y, 1);
    }
    c.hline(16, 31, 28, 1);
    for x in [17isize, 29] {
        c.rect(x - 1, 29, 4, 13, 1);
        c.vline(x, 29, 41, 5);
        c.vline(x + 1, 29, 41, 6);
    }
    c.rect(20, 29, 8, 13, 1);
    c.rect(21, 30, 6, 12, 13);
    c.vline(24, 30, 41, 1);
    c.rect(21, 31, 2, 3, 10);
    c.rect(25, 31, 2, 3, 10);
    c.set(23, 36, 12);
    c.set(25, 36, 12);
    // Steps
    c.rect(16, 42, 16, 2, 15);
    c.hline(16, 31, 42, 6);
    c.rect(14, 44, 20, 2, 15);
    c.hline(14, 33, 46, 1);
    c.hline(16, 31, 43, 1);
    // Flagpole with the flag
    c.vline(0, 1, 46, 6);
    c.set(0, 0, 12);
    for y in 2..=7isize {
        c.hline(1, 9, y, if y % 2 == 0 { 2 } else { 5 });
    }
    c.rect(1, 2, 4, 3, 14);
    c.encode()
}

// ---------------------------------------------------------------------------
// Baseball Field (footprint 4): diamond, light towers, scoreboard, bleachers and dugout
// ---------------------------------------------------------------------------
pub(super) fn baseball_field_exterior() -> String {
    // 1 outline 2 grass 3 grass light 4 dirt 5 dirt dark 6 chalk white 7 fence green
    // 8 fence cap yellow 9 steel 10 steel dark 11 lamp 12 board green 13 amber 14 silver 15 roof red
    let mut c = Canvas::new(
        48,
        48,
        &[
            OUTLINE, "#6fa64a", "#86bd58", "#c08a55", "#9c6a3e", "#f4f4ee", "#2f5e3a", "#f2c23a",
            "#9aa0a6", "#5c6268", "#fff7c2", "#1f3d2c", "#eaa944", "#c4cad0", "#a8432f",
        ],
    );
    // Outfield grass in mown bands
    for y in 17..47isize {
        c.hline(4, 43, y, if (y / 3) % 2 == 0 { 2 } else { 3 });
    }
    // Skinned infield diamond with infield grass and the pitcher's mound
    for y in 18..44isize {
        for x in 4..44isize {
            let dx = (x as f32 - 23.5).abs();
            let dy = (y as f32 - 31.0).abs();
            if dx / 17.0 + dy / 11.0 <= 1.0 {
                c.set(x, y, 4);
                if dx / 11.5 + (y as f32 - 31.5).abs() / 7.0 <= 1.0 {
                    c.set(x, y, if (y / 3) % 2 == 0 { 2 } else { 3 });
                }
            }
        }
    }
    c.circle(23.5, 31.0, 2.4, 1.5, 4);
    c.hline(23, 24, 31, 6);
    // Bases and home plate
    for (x, y) in [(23isize, 21isize), (7, 31), (39, 31)] {
        c.rect(x, y, 2, 1, 6);
    }
    c.hline(22, 25, 40, 6);
    c.hline(23, 24, 41, 6);
    // Foul lines
    c.line(22, 41, 4, 29, 6);
    c.line(25, 41, 43, 29, 6);
    // Scoreboard on posts behind the outfield fence
    c.rect(11, 0, 26, 14, 1);
    c.rect(12, 1, 24, 12, 12);
    c.text(13, 2, "HOME", 6);
    c.text(33, 2, "3", 13);
    c.text(13, 8, "GUEST", 6);
    c.text(33, 8, "2", 13);
    // Outfield fence
    c.rect(3, 13, 42, 5, 1);
    c.rect(4, 14, 40, 3, 7);
    c.hline(4, 43, 14, 8);
    // Light towers
    for (px, bank) in [(2isize, 0isize), (44, 42)] {
        c.vline(px, 5, 44, 10);
        c.vline(px + 1, 5, 44, 9);
        c.rect(bank, 0, 6, 5, 1);
        c.rect(bank + 1, 1, 4, 3, 11);
        c.vline(bank + 3, 1, 3, 9);
        c.hline(bank + 1, bank + 4, 2, 9);
    }
    // Aluminium bleachers along the third-base line, a dugout on the first-base side
    c.rect(4, 34, 11, 10, 1);
    for (i, y) in [35isize, 38, 41].into_iter().enumerate() {
        let i = i as isize;
        c.hline(5 - i, 13, y, 14);
        c.hline(5 - i, 13, y + 1, 10);
        c.hline(5 - i, 13, y + 2, 9);
    }
    c.rect(34, 35, 11, 9, 1);
    c.rect(35, 35, 9, 2, 15);
    c.rect(35, 37, 9, 4, 1);
    c.hline(36, 42, 39, 4);
    c.rect(35, 41, 9, 2, 9);
    // Chain-link backstop behind home plate
    c.hline(14, 33, 42, 10);
    for x in [14isize, 20, 27, 33] {
        c.vline(x, 42, 47, 10);
    }
    for y in 43..48isize {
        for x in 15..33isize {
            if (x + y) % 3 == 0 || (x - y).rem_euclid(3) == 0 {
                c.set(x, y, 14);
            }
        }
    }
    c.encode()
}

// ---------------------------------------------------------------------------
// Community Church (footprint 3): white clapboard with a steeple, cross and stained glass
// ---------------------------------------------------------------------------
pub(super) fn church_exterior() -> String {
    // 1 outline 2 white 3 white shadow 4 roof dark 5 roof mid 6 roof light 7 door red
    // 8 door dark 9 glass blue 10 glass red 11 glass yellow 12 glass green 13 louvre dark
    // 14 concrete 15 shrub
    let mut c = Canvas::new(
        48,
        48,
        &[
            OUTLINE, "#f2efe4", "#c9c4b4", "#3d4650", "#5d6874", "#8792a0", "#a8322c", "#6e1f1c",
            "#3a78c2", "#d8402f", "#f2c23a", "#3fa35a", "#4a4a50", "#a3a29c", "#3f7a45",
        ],
    );
    // Nave: front gable and clapboard walls either side of the tower
    front_gable(&mut c, 23, 16, 28, 20, 1, 4, 2);
    c.rect(3, 28, 42, 16, 1);
    lap_siding(&mut c, 4, 29, 43, 42, 2, 3, 3);
    for x in [7isize, 36] {
        lancet(&mut c, x, 30, 12, 1, &[10, 11, 9, 12]);
    }
    // Steeple tower: base with the doors, a rose window, the belfry, then the spire and cross
    c.rect(17, 19, 14, 25, 1);
    lap_siding(&mut c, 18, 20, 29, 42, 2, 3, 3);
    c.vline(29, 20, 42, 3);
    c.hline(16, 31, 27, 1);
    c.hline(17, 30, 28, 3);
    c.circle(23.5, 23.5, 2.8, 2.8, 1);
    c.circle(23.5, 23.5, 2.0, 2.0, 9);
    c.rect(23, 23, 2, 2, 11);
    c.set(23, 21, 10);
    c.set(24, 26, 12);
    // Belfry with louvred openings
    c.rect(18, 11, 12, 9, 1);
    c.rect(19, 12, 10, 7, 2);
    c.hline(17, 30, 11, 1);
    c.hline(17, 30, 19, 1);
    for x in [20isize, 25] {
        c.rect(x, 13, 3, 5, 13);
        for y in [14isize, 16] {
            c.hline(x, x + 2, y, 3);
        }
    }
    // Spire
    for y in 3..=10isize {
        let k = y - 3;
        let (x0, x1) = (23 - k / 2 - k % 2, 24 + k / 2 + k % 2);
        c.hline(x0, x1, y, 5);
        c.hline(x0, 23, y, 6);
        c.set(x0, y, 1);
        c.set(x1, y, 1);
    }
    c.hline(17, 30, 10, 1);
    // Cross on top
    c.vline(23, 0, 3, 11);
    c.vline(24, 0, 3, 1);
    c.hline(22, 25, 1, 11);
    // Red double doors under a fanlight
    c.rect(20, 31, 8, 13, 1);
    c.rect(21, 30, 6, 1, 1);
    c.rect(21, 31, 6, 2, 11);
    c.vline(24, 31, 32, 1);
    c.rect(21, 33, 6, 11, 7);
    c.vline(24, 33, 43, 8);
    c.set(23, 38, 11);
    c.set(25, 38, 11);
    // Steps and shrubs
    c.rect(18, 44, 12, 1, 14);
    c.rect(16, 45, 16, 2, 14);
    c.hline(16, 31, 47, 1);
    for sx in [5.5f32, 42.5] {
        c.circle(sx, 43.5, 3.0, 2.4, 1);
        c.circle(sx, 43.5, 2.2, 1.6, 15);
    }
    c.encode()
}

// ---------------------------------------------------------------------------
// Antique Shop (footprint 3): a run-down false front with peeling paint and a fallen letter
// ---------------------------------------------------------------------------
pub(super) fn antique_shop_exterior() -> String {
    // 1 outline 2 faded teal 3 teal shadow 4 bare wood 5 bare wood dark 6 sign cream
    // 7 faded red 8 rust 9 rust light 10 dusty glass 11 dim glow 12 plank 13 weeds
    // 14 dark wood 15 door
    let mut c = Canvas::new(
        48,
        48,
        &[
            OUTLINE, "#8fa8a0", "#6f8580", "#a39c8c", "#6e675a", "#d8ccae", "#8a4a3a", "#9a5a34",
            "#c27a48", "#4a5458", "#a0905a", "#7a5a3a", "#5f8a3a", "#5a3a24", "#4f3322",
        ],
    );
    // Stepped false front, faded paint on old boards
    c.rect(5, 6, 38, 38, 1);
    c.rect(6, 7, 36, 36, 2);
    c.rect(14, 2, 20, 5, 1);
    c.rect(15, 3, 18, 5, 2);
    for x in (9..42isize).step_by(4) {
        c.vline(x, 7, 42, 3);
        if (15..=32).contains(&x) {
            c.vline(x, 3, 6, 3);
        }
    }
    // Peeling patches down to grey boards
    for (x, y, w, h) in [(7isize, 29isize, 5isize, 5isize), (35, 8, 6, 7), (30, 38, 7, 3), (16, 3, 5, 3), (6, 19, 3, 4)] {
        c.rect(x, y, w, h, 4);
        c.hline(x, x + w - 1, y + h - 1, 5);
        c.set(x + w - 1, y, 5);
    }
    // Crooked sign; the last S has come loose and hangs off it
    c.rect(8, 9, 32, 10, 1);
    c.rect(9, 10, 30, 8, 6);
    c.hline(9, 38, 17, 4);
    c.text(9, 11, "ANTIQUE", 7);
    c.text(36, 13, "S", 7);
    c.set(37, 12, 1);
    // Rusty tin awning sagging at one end, a sheet hanging loose
    c.rect(3, 21, 42, 4, 1);
    c.hline(4, 43, 22, 9);
    c.hline(4, 43, 23, 8);
    for x in (5..44isize).step_by(3) {
        c.set(x, 22, 8);
    }
    for x in 33..=44isize {
        let sag = (x - 32) / 4;
        c.vline(x, 21, 24 + sag, 8);
        c.set(x, 25 + sag, 1);
    }
    c.line(41, 26, 44, 31, 8);
    c.line(42, 26, 45, 31, 1);
    c.rect(18, 22, 3, 1, 1);
    // Boarded-up window
    c.rect(7, 27, 12, 11, 1);
    c.rect(8, 28, 10, 9, 10);
    c.line(8, 28, 17, 36, 12);
    c.line(9, 28, 17, 35, 12);
    c.line(8, 36, 17, 28, 12);
    c.rect(7, 31, 12, 2, 12);
    c.hline(7, 18, 33, 1);
    // Dusty display window with old junk inside, the glass cracked
    c.rect(29, 27, 12, 11, 1);
    c.rect(30, 28, 10, 9, 11);
    c.rect(30, 28, 10, 3, 10);
    c.circle(33.0, 31.0, 2.0, 1.4, 14);
    c.vline(33, 32, 35, 14);
    c.rect(36, 33, 3, 4, 14);
    c.line(31, 28, 35, 34, 6);
    c.line(35, 34, 38, 31, 6);
    // Door with a dim window
    c.rect(21, 27, 7, 17, 1);
    c.rect(22, 28, 5, 15, 15);
    c.rect(22, 29, 5, 4, 11);
    c.vline(24, 29, 32, 1);
    c.set(26, 36, 9);
    // Sagging boardwalk with a broken board
    c.rect(1, 43, 46, 4, 1);
    c.hline(2, 45, 44, 12);
    c.hline(2, 45, 45, 14);
    for x in (4..46isize).step_by(5) {
        c.vline(x, 44, 45, 1);
    }
    c.rect(31, 44, 4, 2, 1);
    // Junk on the porch: rocking chair, wagon wheel, crate
    c.vline(2, 33, 43, 14);
    c.hline(2, 6, 38, 14);
    c.vline(6, 38, 42, 14);
    c.line(1, 43, 7, 42, 14);
    c.circle(44.0, 38.0, 3.6, 3.6, 14);
    c.circle(44.0, 38.0, 2.6, 2.6, 0);
    c.line(44, 35, 44, 41, 14);
    c.line(41, 38, 47, 38, 14);
    c.rect(11, 38, 6, 5, 1);
    c.rect(12, 39, 4, 3, 12);
    // Weeds
    for (x, h) in [(5isize, 3isize), (9, 2), (19, 3), (29, 2), (37, 3), (46, 4)] {
        c.vline(x, 46 - h, 46, 13);
        c.set(x - 1, 46 - h + 1, 13);
    }
    c.encode()
}

// ---------------------------------------------------------------------------
// Old Trailer (footprint 3): a junky single-wide on cinder blocks, tarp on the roof
// ---------------------------------------------------------------------------
pub(super) fn old_trailer_exterior() -> String {
    // 1 outline 2 cream 3 cream shadow 4 faded turquoise 5 rust 6 tarp 7 tarp light
    // 8 aluminium 9 dark 10 glass 11 glow 12 cinder block 13 flamingo pink 14 weeds 15 foil
    let mut c = Canvas::new(
        48,
        48,
        &[
            OUTLINE, "#e0d8c0", "#b8ae94", "#5f9a94", "#9a5a34", "#2f6fb0", "#4f8fd0", "#a8aeb2",
            "#2c2c30", "#46525a", "#d9b25a", "#8a8a86", "#e87aa0", "#5f8a3a", "#d8dde0",
        ],
    );
    // Dark gap under the trailer, cinder-block piers
    c.rect(4, 37, 40, 4, 9);
    for x in [6isize, 14, 31, 38] {
        c.rect(x, 37, 5, 6, 1);
        c.rect(x + 1, 38, 3, 4, 12);
        c.set(x + 2, 39, 9);
    }
    // Body: rounded box with ribbed siding and a faded stripe
    c.rect(3, 19, 42, 19, 1);
    lap_siding(&mut c, 4, 20, 43, 36, 2, 3, 3);
    for (x, y) in [(3isize, 19isize), (44, 19), (3, 37), (44, 37)] {
        c.set(x, y, 0);
    }
    c.hline(4, 43, 20, 8);
    c.rect(4, 31, 40, 2, 4);
    c.rect(11, 31, 3, 2, 2);
    c.set(12, 32, 5);
    c.rect(28, 31, 2, 1, 2);
    c.hline(4, 43, 36, 3);
    // A dent and rust streaks
    c.hline(15, 18, 33, 3);
    c.hline(16, 17, 34, 3);
    for (x, y0, y1) in [(9isize, 29isize, 33isize), (33, 29, 31), (41, 21, 24), (19, 21, 23)] {
        c.vline(x, y0, y1, 5);
    }
    // Windows: one cracked and taped up, one foiled over, one with a light on
    c.rect(6, 23, 9, 6, 1);
    c.rect(7, 24, 7, 4, 10);
    c.line(7, 24, 13, 27, 15);
    c.line(7, 27, 13, 24, 15);
    c.rect(30, 23, 9, 6, 1);
    c.rect(31, 24, 7, 4, 15);
    c.set(33, 25, 8);
    c.set(36, 26, 8);
    c.set(34, 27, 8);
    c.rect(40, 23, 4, 5, 1);
    c.rect(41, 24, 2, 3, 11);
    // Aluminium door up rickety cinder-block steps
    c.rect(20, 22, 7, 16, 1);
    c.rect(21, 23, 5, 14, 8);
    c.rect(21, 24, 5, 3, 10);
    c.set(25, 30, 1);
    c.rect(20, 38, 7, 3, 1);
    c.rect(21, 39, 5, 1, 12);
    c.rect(18, 41, 11, 3, 1);
    c.rect(19, 42, 9, 1, 12);
    c.set(21, 42, 9);
    c.set(25, 42, 9);
    // Blue tarp over a leaky roof, weighed down with old tyres
    c.rect(5, 14, 21, 7, 1);
    c.rect(6, 15, 19, 5, 6);
    for x in (8..25isize).step_by(4) {
        c.vline(x, 15, 19, 7);
    }
    c.rect(7, 20, 4, 3, 6);
    c.rect(18, 20, 5, 2, 6);
    c.vline(7, 20, 22, 1);
    c.vline(22, 20, 21, 1);
    for tx in [10.5f32, 20.5] {
        c.circle(tx, 14.5, 2.8, 1.6, 9);
        c.rect(tx as isize - 1, 14, 2, 1, 1);
    }
    // Satellite dish
    c.vline(37, 14, 19, 8);
    c.circle(35.5, 12.5, 3.6, 3.2, 1);
    c.circle(35.5, 12.5, 2.6, 2.2, 15);
    c.set(35, 12, 8);
    // Propane tank on the end
    c.rect(45, 29, 3, 8, 1);
    c.rect(46, 30, 1, 6, 15);
    // Junk in the yard: a pink flamingo, a tyre, a lawn chair, a kettle grill, beer cans
    c.vline(3, 38, 40, 13);
    c.set(4, 38, 13);
    c.set(5, 38, 1);
    c.circle(2.5, 41.5, 1.8, 1.2, 13);
    c.vline(2, 43, 46, 1);
    c.circle(13.0, 45.0, 3.2, 1.6, 9);
    c.circle(13.0, 45.0, 1.4, 0.6, 0);
    c.vline(31, 43, 47, 2);
    c.hline(31, 34, 45, 2);
    c.vline(34, 45, 47, 2);
    c.hline(31, 33, 44, 3);
    c.circle(44.5, 42.5, 2.5, 2.0, 9);
    c.line(43, 44, 42, 47, 9);
    c.line(46, 44, 47, 47, 9);
    for (x, y) in [(17isize, 46isize), (29, 45), (37, 47)] {
        c.set(x, y, 15);
        c.set(x + 1, y, 5);
    }
    // Weeds along the skirt
    for (x, h) in [(5isize, 3isize), (12, 2), (29, 3), (36, 2)] {
        c.vline(x, 42 - h, 42, 14);
    }
    c.encode()
}

// ---------------------------------------------------------------------------
// Loggers Bar (footprint 3): dark plank false front, neon BAR sign, axes and a crosscut saw
// ---------------------------------------------------------------------------
pub(super) fn loggers_bar_exterior() -> String {
    // 1 outline 2 wood dark 3 wood mid 4 wood light 5 cream 6 neon red 7 neon glow
    // 8 dark glass 9 neon blue 10 amber 11 steel 12 tin dark 13 tin light 14 keg 15 neon green
    let mut c = Canvas::new(
        48,
        48,
        &[
            OUTLINE, "#3a2618", "#5a3a24", "#7a5034", "#e8dcc0", "#ff5a48", "#8e2d29", "#2a2430",
            "#5ad0ff", "#eaa944", "#9aa0a6", "#3d4650", "#7f8a94", "#87593a", "#7cf05a",
        ],
    );
    // Stovepipe
    c.rect(38, 0, 3, 6, 1);
    c.vline(39, 1, 5, 13);
    // Plank false front
    c.rect(3, 5, 42, 39, 1);
    c.rect(4, 6, 40, 37, 3);
    for x in (4..44isize).step_by(4) {
        c.vline(x, 7, 42, 2);
        c.vline(x + 1, 7, 42, 4);
    }
    c.rect(2, 4, 44, 3, 1);
    c.hline(3, 44, 5, 4);
    // Carved LOGGERS board
    c.rect(8, 8, 32, 8, 1);
    c.rect(9, 9, 30, 6, 2);
    let tw = Canvas::text_width("LOGGERS");
    c.text(9 + (30 - tw) / 2, 10, "LOGGERS", 5);
    // Neon BAR sign glowing on a dark board
    c.rect(10, 17, 28, 13, 1);
    c.rect(11, 18, 26, 11, 8);
    let bw = Canvas::text_width_scaled("BAR", 2);
    let (bx, by) = (11 + (26 - bw) / 2, 19);
    for (dx, dy) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)] {
        c.text_scaled(bx + dx, by + dy, "BAR", 7, 2);
    }
    c.text_scaled(bx, by, "BAR", 6, 2);
    // Crossed felling axes on the left, a crosscut saw on the right
    c.line(4, 18, 9, 28, 14);
    c.line(9, 18, 4, 28, 14);
    c.rect(3, 17, 2, 2, 11);
    c.rect(8, 17, 2, 2, 11);
    c.rect(40, 16, 3, 13, 1);
    c.rect(41, 17, 1, 11, 11);
    for y in (17..28isize).step_by(2) {
        c.set(42, y, 13);
    }
    c.rect(40, 14, 3, 2, 14);
    c.rect(40, 29, 3, 2, 14);
    // Windows with neon beer signs
    for x in [5isize, 32] {
        c.rect(x, 31, 11, 9, 1);
        c.rect(x + 1, 32, 9, 7, 8);
    }
    c.rect(8, 34, 3, 3, 10);
    c.hline(8, 10, 33, 5);
    c.set(11, 35, 10);
    c.hline(13, 14, 34, 9);
    c.set(13, 36, 9);
    for (i, x) in (34..41isize).enumerate() {
        c.set(x, 35 + (i as isize % 2), 15);
    }
    c.hline(35, 39, 33, 9);
    // Heavy plank door with iron straps
    c.rect(19, 31, 10, 13, 1);
    c.rect(20, 32, 8, 12, 14);
    c.vline(22, 32, 43, 2);
    c.vline(25, 32, 43, 2);
    for y in [34isize, 40] {
        c.hline(20, 27, y, 11);
    }
    c.set(26, 37, 11);
    // Boardwalk, a bench and two kegs
    c.rect(1, 44, 46, 3, 1);
    c.hline(2, 45, 45, 4);
    for x in (5..46isize).step_by(6) {
        c.set(x, 45, 2);
    }
    c.hline(5, 15, 41, 4);
    c.hline(5, 15, 42, 1);
    c.vline(6, 42, 43, 1);
    c.vline(14, 42, 43, 1);
    for kx in [32isize, 37] {
        c.rect(kx, 39, 5, 5, 1);
        c.rect(kx + 1, 40, 3, 3, 14);
        c.hline(kx + 1, kx + 3, 41, 11);
    }
    c.encode()
}

// ---------------------------------------------------------------------------
// Lurve Mansion (footprint 4): the Lurves' white Georgian mansion: a hipped slate roof with two
// chimneys and dormers, a pediment with the family's gold L, two storeys of tall green-shuttered
// windows, a columned portico with a balcony over it, and wide stone steps between topiaries
// ---------------------------------------------------------------------------
pub(super) fn mansion_exterior() -> String {
    // 1 outline 2 cream 3 cream shadow 4 white trim 5 trim shadow 6 roof dark 7 roof mid
    // 8 roof light 9 window bright 10 window glow 11 shutter green 12 gold 13 stone
    // 14 stone dark 15 topiary green
    let mut c = Canvas::new(
        48,
        48,
        &[
            OUTLINE, "#f1e6cf", "#d2c3a6", "#fbf8f0", "#cfcabd", "#2e3540", "#46505e", "#67727f",
            "#fff3b8", "#eaa944", "#24493a", "#e2b64c", "#aaa69c", "#7b786f", "#4f7d45",
        ],
    );
    // Two stone chimneys behind the roof
    for x in [7isize, 36] {
        c.rect(x - 1, 1, 7, 3, 1);
        c.hline(x, x + 4, 2, 13);
        c.rect(x, 4, 5, 6, 1);
        c.rect(x + 1, 4, 3, 6, 13);
        c.vline(x + 3, 4, 9, 14);
    }
    // Hipped slate roof, with a dormer either side
    c.shingled_roof(24, 6, 16, 15, 23, 1, 6, 7, 8, 4);
    for x in [9isize, 33] {
        c.hline(x + 2, x + 3, 8, 1);
        c.hline(x + 1, x + 4, 9, 1);
        c.hline(x + 2, x + 3, 9, 4);
        c.rect(x, 10, 6, 5, 1);
        c.rect(x + 1, 10, 4, 4, 4);
        c.rect(x + 2, 11, 2, 3, 10);
        c.hline(x + 2, x + 3, 11, 9);
    }
    // The house: two storeys of cream stucco, a cornice under the roof, a belt course between
    // the floors and white quoins up the corners
    c.rect(2, 17, 44, 27, 1);
    c.rect(3, 18, 42, 25, 2);
    c.vline(44, 18, 42, 3);
    c.hline(3, 44, 18, 4);
    c.hline(3, 44, 19, 5);
    c.hline(3, 44, 30, 4);
    c.hline(3, 44, 31, 5);
    for y in (21..42isize).step_by(3) {
        c.rect(3, y, 2, 2, 4);
        c.rect(43, y, 2, 2, 4);
    }
    // Pediment over the middle, with the Lurves' gold L in it
    front_gable(&mut c, 23, 9, 18, 10, 1, 4, 2);
    c.hline(13, 34, 18, 4);
    c.circle(23.5, 14.5, 2.8, 2.4, 1);
    c.circle(23.5, 14.5, 2.0, 1.6, 12);
    c.text(23, 13, "L", 1);
    // Tall green-shuttered windows: four upstairs, two down
    for (x, y, h) in [(7isize, 21isize, 8isize), (14, 21, 8), (29, 21, 8), (36, 21, 8), (7, 32, 9), (36, 32, 9)] {
        glow_window(&mut c, x, y, 5, h, 1, 4, 9, 10);
        c.vline(x - 1, y, y + h - 1, 11);
        c.vline(x + 5, y, y + h - 1, 11);
    }
    // French doors onto the balcony
    c.rect(20, 21, 8, 8, 1);
    c.rect(21, 22, 6, 7, 4);
    c.rect(22, 23, 4, 6, 10);
    c.rect(22, 23, 4, 2, 9);
    // Portico: a balustered balcony on an entablature, on four white columns
    c.hline(13, 34, 25, 1);
    c.hline(14, 33, 26, 4);
    for x in (14..=33isize).step_by(2) {
        c.vline(x, 27, 28, 4);
    }
    c.rect(13, 29, 22, 3, 1);
    c.hline(14, 33, 30, 4);
    for x in (15..=32isize).step_by(3) {
        c.set(x, 31, 12);
    }
    // The front door: green double doors with gold knobs under a fanlight
    c.rect(21, 32, 6, 11, 1);
    c.rect(22, 33, 4, 10, 11);
    c.rect(22, 33, 4, 2, 9);
    c.hline(22, 25, 35, 1);
    c.set(23, 38, 12);
    c.set(24, 38, 12);
    for x in [15isize, 19, 27, 31] {
        c.rect(x - 1, 32, 4, 11, 1);
        c.vline(x, 32, 42, 4);
        c.vline(x + 1, 32, 42, 5);
        c.hline(x - 1, x + 2, 32, 4);
    }
    // Wide stone steps
    c.rect(12, 43, 24, 2, 13);
    c.hline(12, 35, 43, 14);
    c.rect(10, 45, 28, 2, 13);
    c.hline(10, 37, 45, 14);
    c.hline(10, 37, 47, 1);
    // Clipped topiaries in stone urns at the corners
    for x in [5.0f32, 42.0] {
        c.circle(x, 42.0, 3.2, 3.0, 1);
        c.circle(x, 42.0, 2.4, 2.2, 15);
        c.rect(x as isize - 2, 45, 5, 2, 1);
        c.hline(x as isize - 1, x as isize + 1, 45, 13);
    }
    c.encode()
}

// ---------------------------------------------------------------------------
// Yellow Cottage (footprint 3): little yellow clapboard cottage behind a white picket fence
// ---------------------------------------------------------------------------
pub(super) fn yellow_cottage_exterior() -> String {
    // 1 outline 2 yellow 3 yellow shadow 4 white 5 white shadow 6 roof dark 7 roof mid
    // 8 roof light 9 window bright 10 window glow 11 door red 12 pink 13 leaf 14 brick 15 smoke
    let mut c = Canvas::new(
        48,
        48,
        &[
            OUTLINE, "#e8c454", "#c49a3a", "#f6f1e2", "#cfc8b4", "#5a3030", "#7e4038", "#a05848",
            "#fff3b8", "#eaa944", "#b53832", "#e87aa0", "#3f7a45", "#9a5040", "#d8d8d4",
        ],
    );
    // Chimney with a wisp of smoke
    c.rect(11, 4, 5, 10, 1);
    c.rect(12, 5, 3, 9, 14);
    c.hline(10, 16, 4, 1);
    c.circle(14.0, 2.0, 1.6, 1.2, 15);
    c.circle(17.0, 0.8, 1.4, 0.9, 15);
    // Body
    c.rect(8, 22, 32, 20, 1);
    lap_siding(&mut c, 9, 23, 38, 41, 2, 3, 2);
    // Steep side-gable roof with a centre dormer
    c.shingled_roof(24, 9, 23, 12, 19, 1, 6, 7, 8, 4);
    front_gable(&mut c, 23, 7, 14, 6, 1, 7, 2);
    c.rect(18, 14, 12, 6, 1);
    lap_siding(&mut c, 19, 14, 28, 19, 2, 3, 2);
    c.circle(23.5, 16.0, 2.4, 2.4, 1);
    c.circle(23.5, 16.0, 1.5, 1.5, 9);
    c.set(23, 16, 4);
    c.set(24, 16, 4);
    // Shuttered windows with flower boxes
    for x in [11isize, 29] {
        glow_window(&mut c, x, 26, 8, 9, 1, 4, 9, 10);
        c.rect(x - 1, 26, 1, 9, 13);
        c.rect(x + 8, 26, 1, 9, 13);
        c.rect(x, 35, 8, 2, 1);
        c.hline(x + 1, x + 6, 35, 13);
        for k in (1..7isize).step_by(2) {
            c.set(x + k, 34, 12);
        }
    }
    // Red front door with a fanlight
    c.rect(20, 27, 8, 15, 1);
    c.rect(21, 28, 6, 14, 11);
    c.rect(21, 28, 6, 2, 9);
    c.vline(24, 28, 29, 1);
    c.set(25, 35, 4);
    // Hollyhocks by the walls
    for x in [4isize, 6, 42, 44] {
        c.vline(x, 32, 41, 13);
        for y in (33..40isize).step_by(2) {
            c.set(x + if y % 4 == 1 { 1 } else { -1 }, y, 12);
        }
    }
    // White picket fence with a gate gap and the front walk
    for x in (1..47isize).step_by(2) {
        if (19..29).contains(&x) {
            continue;
        }
        c.vline(x, 41, 46, 4);
        c.set(x, 40, 5);
    }
    for y in [42isize, 45] {
        c.hline(1, 18, y, 5);
        c.hline(29, 46, y, 5);
    }
    c.rect(20, 42, 8, 6, 5);
    c.encode()
}

// ---------------------------------------------------------------------------
// Ranch House (footprint 3): long, low 1960s ranch with a picture window and a garage
// ---------------------------------------------------------------------------
pub(super) fn ranch_house_exterior() -> String {
    // 1 outline 2 tan 3 tan shadow 4 brick 5 mortar 6 roof dark 7 roof mid 8 roof light
    // 9 window bright 10 window glow 11 garage white 12 garage shadow 13 door teal 14 shrub
    // 15 concrete
    let mut c = Canvas::new(
        48,
        48,
        &[
            OUTLINE, "#d8c8a8", "#b8a888", "#a8543a", "#c98a6e", "#4a4a50", "#66666e", "#85858c",
            "#fff3b8", "#eaa944", "#eeeae0", "#c4c0b4", "#2f7a7a", "#3f7a45", "#a3a29c",
        ],
    );
    // TV antenna on the roof
    c.vline(11, 4, 17, 6);
    for (y, half) in [(5isize, 4isize), (8, 3), (11, 2)] {
        c.hline(11 - half, 11 + half, y, 6);
    }
    // Body with brick wainscot on the living side
    c.rect(2, 22, 44, 21, 1);
    c.rect(3, 23, 42, 19, 2);
    for x in (3..45isize).step_by(3) {
        c.vline(x, 23, 41, 3);
    }
    c.rect(3, 35, 24, 7, 4);
    for y in [37isize, 39] {
        c.hline(3, 26, y, 5);
    }
    for y in 35..42isize {
        let off = if (y / 2) % 2 == 0 { 0 } else { 2 };
        for x in (3 + off..27).step_by(4) {
            c.set(x, y, 5);
        }
    }
    // Low hipped roof with deep eaves
    c.shingled_roof(24, 13, 23, 16, 23, 1, 6, 7, 8, 11);
    c.hline(1, 46, 23, 1);
    // Picture window
    c.rect(4, 26, 14, 9, 1);
    c.rect(5, 27, 12, 7, 10);
    c.rect(5, 27, 12, 3, 9);
    for x in [9isize, 13] {
        c.vline(x, 27, 33, 11);
    }
    // Front door with a sidelight
    c.rect(19, 26, 7, 16, 1);
    c.rect(20, 27, 3, 15, 13);
    c.vline(23, 27, 41, 1);
    c.vline(24, 27, 41, 9);
    c.set(22, 34, 9);
    // Two-car garage door
    c.rect(28, 26, 17, 16, 1);
    c.rect(29, 27, 15, 15, 11);
    for y in [30isize, 34, 38] {
        c.hline(29, 43, y, 12);
    }
    for x in (31..43isize).step_by(4) {
        c.rect(x, 28, 2, 1, 6);
    }
    // Driveway, front walk, mailbox, shrubs
    for y in 42..48isize {
        c.hline(28 - (y - 42) / 2, 44, y, 15);
    }
    c.rect(21, 42, 4, 6, 15);
    c.vline(1, 41, 46, 6);
    c.rect(0, 38, 4, 3, 1);
    c.rect(1, 39, 2, 1, 7);
    for sx in [6.0f32, 11.0, 16.0] {
        c.circle(sx, 42.0, 2.6, 2.0, 1);
        c.circle(sx, 42.0, 1.8, 1.3, 14);
    }
    c.encode()
}

// ---------------------------------------------------------------------------
// Town Hall (footprint 4): white clapboard civic hall with a clock tower on the ridge, its name
// across the frieze, a columned doorway and stone steps
// ---------------------------------------------------------------------------
pub(super) fn town_hall_exterior() -> String {
    // 1 outline 2 white 3 white shadow 4 roof dark 5 roof mid 6 roof light 7 sign green
    // 8 gold 9 window bright 10 window glow 11 shutter green 12 clock face 13 stone
    // 14 stone dark 15 shrub green
    let mut c = Canvas::new(
        48,
        48,
        &[
            OUTLINE, "#efebe0", "#cfc8b8", "#39434f", "#56626f", "#7c8a98", "#2d4f3e", "#e2b64c",
            "#fff3b8", "#eaa944", "#2f5d4a", "#f7f2df", "#aaa69c", "#7b786f", "#4f7d45",
        ],
    );
    // Hipped slate roof
    c.shingled_roof(24, 9, 17, 14, 22, 1, 4, 5, 6, 2);
    // Clapboard hall
    c.rect(2, 17, 44, 27, 1);
    lap_siding(&mut c, 3, 18, 44, 42, 2, 3, 3);
    c.vline(44, 18, 42, 3);
    // Name board across the frieze, with a cornice under it
    c.rect(3, 18, 42, 9, 1);
    c.rect(4, 19, 40, 7, 7);
    let tw = Canvas::text_width("TOWN HALL");
    c.text(4 + (40 - tw) / 2, 20, "TOWN HALL", 8);
    c.hline(2, 45, 27, 1);
    c.hline(3, 44, 28, 3);
    // A tall window with green shutters each side of the door
    for x in [5isize, 36] {
        glow_window(&mut c, x, 30, 7, 11, 1, 2, 9, 10);
        c.vline(x - 1, 30, 40, 11);
        c.vline(x + 7, 30, 40, 11);
    }
    // Doorway: two columns, a fanlight and green double doors
    for x in [16isize, 29] {
        c.rect(x - 1, 29, 4, 13, 1);
        c.vline(x, 29, 41, 2);
        c.vline(x + 1, 29, 41, 3);
        c.hline(x - 1, x + 2, 29, 2);
    }
    c.rect(19, 29, 9, 3, 1);
    c.rect(20, 30, 7, 1, 9);
    c.rect(19, 31, 9, 13, 1);
    c.rect(20, 32, 7, 11, 11);
    c.vline(23, 32, 42, 1);
    c.rect(20, 33, 3, 3, 10);
    c.rect(24, 33, 3, 3, 10);
    c.set(22, 37, 8);
    c.set(24, 37, 8);
    // Stone steps
    c.rect(12, 42, 23, 2, 13);
    c.hline(12, 34, 42, 14);
    c.rect(10, 44, 27, 2, 13);
    c.hline(10, 36, 46, 1);
    c.hline(12, 34, 44, 14);
    // Clipped shrubs at the corners
    for x in [6.0f32, 41.0] {
        c.circle(x, 43.0, 3.2, 2.4, 1);
        c.circle(x, 43.0, 2.4, 1.6, 15);
    }
    // Clock tower on the ridge, under a pyramid cap
    c.rect(18, 4, 12, 10, 1);
    c.rect(19, 5, 10, 9, 2);
    c.vline(28, 5, 13, 3);
    c.circle(23.5, 9.0, 3.6, 3.6, 8);
    c.circle(23.5, 9.0, 2.9, 2.9, 12);
    c.vline(23, 7, 9, 1);
    c.hline(24, 25, 9, 1);
    for (i, y) in (0..4isize).enumerate() {
        let half = i as isize * 2 + 1;
        let (x0, x1) = (23 - half, 24 + half);
        c.hline(x0, x1, y, if y == 0 { 1 } else { 5 });
        c.set(x0, y, 1);
        c.set(x1, y, 1);
        if y > 0 {
            c.hline(x0 + 1, 23, y, 6);
        }
    }
    c.encode()
}

// ---------------------------------------------------------------------------
// Gun Shop (footprint 3): forest-green board-and-batten false front with a mounted elk rack,
// a big GUNS sign, a blaze-orange awning and barred display windows
// ---------------------------------------------------------------------------
pub(super) fn gun_shop_exterior() -> String {
    // 1 outline 2 forest green 3 green shadow 4 batten 5 sign cream 6 sign red 7 wood dark
    // 8 wood mid 9 dark glass 10 window glow 11 iron 12 antler 13 blaze orange 14 orange dark
    // 15 gunmetal
    let mut c = Canvas::new(
        48,
        48,
        &[
            OUTLINE, "#4e5b3a", "#3b4630", "#66744b", "#e8dcbc", "#a3322a", "#5a3a24", "#87593a",
            "#2c3438", "#d9a04a", "#8a8f94", "#e9dfc6", "#e2742a", "#b0521e", "#5d646b",
        ],
    );
    // Board-and-batten false front, stepped at the top, with a wooden cap
    c.rect(4, 15, 40, 29, 1);
    c.rect(5, 16, 38, 27, 2);
    c.rect(7, 7, 34, 9, 1);
    c.rect(8, 8, 32, 8, 2);
    for x in (7..42isize).step_by(4) {
        c.vline(x, 16, 42, 4);
        c.vline(x + 1, 16, 42, 3);
        if (8..=38).contains(&x) {
            c.vline(x, 8, 15, 4);
            c.vline(x + 1, 8, 15, 3);
        }
    }
    c.rect(6, 6, 36, 2, 1);
    c.hline(7, 40, 7, 8);
    // Elk rack mounted on a plaque on top
    c.rect(22, 3, 4, 3, 1);
    c.rect(23, 4, 2, 1, 8);
    for (dir, base) in [(-1isize, 22isize), (1, 25)] {
        c.line(base, 3, base + dir * 7, 0, 12);
        for k in [2isize, 4, 6] {
            c.set(base + dir * k, 1 - (k / 4), 12);
            c.set(base + dir * (k + 1), 0, 12);
        }
    }
    // The sign
    c.rect(6, 9, 36, 14, 1);
    c.rect(7, 10, 34, 12, 5);
    let tw = Canvas::text_width_scaled("GUNS", 2);
    c.text_scaled(7 + (34 - tw) / 2, 11, "GUNS", 6, 2);
    // Blaze-orange striped awning
    c.rect(3, 24, 42, 4, 1);
    for x in 4..=43isize {
        c.vline(x, 25, 26, if (x / 3) % 2 == 0 { 13 } else { 14 });
    }
    for x in (4..44isize).step_by(3) {
        c.set(x, 27, 14);
    }
    // Display windows behind iron bars: a rifle on its stand, and a target
    for x in [6isize, 30] {
        c.rect(x, 29, 12, 11, 1);
        c.rect(x + 1, 30, 10, 9, 9);
        c.rect(x + 1, 35, 10, 4, 10);
    }
    c.line(8, 33, 15, 32, 15);
    c.rect(14, 32, 3, 2, 7);
    c.vline(11, 34, 37, 7);
    c.circle(35.5, 34.0, 3.2, 3.2, 5);
    c.circle(35.5, 34.0, 2.2, 2.2, 6);
    c.circle(35.5, 34.0, 1.2, 1.2, 5);
    c.set(35, 34, 6);
    for x in [6isize, 30] {
        for bx in (x + 2..x + 11).step_by(2) {
            c.vline(bx, 30, 38, 11);
        }
    }
    // Door with a lit window
    c.rect(19, 28, 10, 16, 1);
    c.rect(20, 29, 8, 14, 8);
    c.rect(21, 30, 6, 5, 9);
    c.rect(21, 32, 6, 3, 10);
    c.hline(20, 27, 37, 7);
    c.set(26, 38, 12);
    // Boardwalk, and a barrel by the wall
    c.rect(1, 43, 46, 4, 1);
    c.hline(2, 45, 44, 8);
    c.hline(2, 45, 45, 7);
    for x in (4..46isize).step_by(5) {
        c.vline(x, 44, 45, 1);
    }
    c.rect(0, 36, 4, 7, 1);
    c.rect(1, 37, 2, 5, 8);
    c.hline(1, 2, 39, 7);
    c.encode()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel_art::{parse_pixel_art, MAX_STRUCT_ART_DIM};

    #[test]
    fn every_new_town_outside_parses_at_48x48() {
        let all = [
            water_tower_exterior(),
            car_dealership_exterior(),
            town_park_exterior(),
            school_exterior(),
            baseball_field_exterior(),
            church_exterior(),
            antique_shop_exterior(),
            old_trailer_exterior(),
            loggers_bar_exterior(),
            mansion_exterior(),
            yellow_cottage_exterior(),
            ranch_house_exterior(),
            town_hall_exterior(),
            gun_shop_exterior(),
        ];
        for (i, art) in all.iter().enumerate() {
            let parsed = parse_pixel_art(art, MAX_STRUCT_ART_DIM)
                .unwrap_or_else(|e| panic!("art #{i} does not parse: {e}"));
            assert_eq!((parsed.width, parsed.height), (48, 48), "art #{i}");
        }
    }

    /// Writes the Town Hall and Gun Shop pictures as 8x-scaled PPM files into `$WB_ART_DIR`, for
    /// checking them by eye: `WB_ART_DIR=/tmp/x cargo test -p worldbox-core preview_new_town_art
    /// -- --ignored`.
    #[test]
    #[ignore]
    fn preview_new_town_art() {
        let dir = std::env::var("WB_ART_DIR").expect("set WB_ART_DIR");
        for (name, art) in [
            ("town_hall_exterior", town_hall_exterior()),
            ("gun_shop_exterior", gun_shop_exterior()),
            ("mansion_exterior", mansion_exterior()),
        ] {
            let p = parse_pixel_art(&art, MAX_STRUCT_ART_DIM).unwrap();
            let s = 8;
            let mut out = format!("P6 {} {} 255\n", p.width * s, p.height * s).into_bytes();
            for y in 0..p.height * s {
                for x in 0..p.width * s {
                    let px = p.pixels[(y / s) * p.width + x / s];
                    let bg = if ((x / 32) + (y / 32)) % 2 == 0 { 200u16 } else { 230 };
                    for ch in 0..3 {
                        let a = px[3] as u16;
                        out.push(((px[ch] as u16 * a + bg * (255 - a)) / 255) as u8);
                    }
                }
            }
            std::fs::write(format!("{dir}/{name}.ppm"), out).unwrap();
        }
    }
}

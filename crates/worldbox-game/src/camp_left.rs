//! What was left lying about Camp Frost Hollow, and the animals that have the run of the place now:
//! the pictures. Where each thing lies is settled in core (village/summer_camp.rs); summer_camp.rs
//! puts them there and keeps them moving.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;
use worldbox_core::village::{coast::CoastThing, sign_dots, summer_camp::Left};

use crate::coast_life::{
    draw_small_plant, foliage, lift, line, mix, rect, shade, tuft, v, words, worn, Rgb, CREAM, GLASS, GREY_DK, GREY_WOOD, IRON, ORANGE,
    RED, RED_DK, RUST, VOID, WHITE, WOOD, WOOD_DK, YELLOW,
};
use crate::nephilim::{fbm, hash, Sheet, OUTLINE};

const BARK: Rgb = [116, 86, 64];
const BARK_DK: Rgb = [80, 58, 46];
const PINE: Rgb = [184, 142, 96];
const ROPE: Rgb = [204, 176, 124];
const TIN: Rgb = [160, 164, 168];
const BLUE: Rgb = [84, 122, 168];
const GREEN: Rgb = [72, 116, 84];
const MUSTARD: Rgb = [226, 176, 76];
/// A thing's shadow on the grass.
const SHADOW: Rgb = [54, 80, 46];
const MOSS: [Rgb; 4] = [[52, 78, 44], [76, 106, 52], [106, 138, 62], [146, 172, 84]];
const LEAF: [Rgb; 4] = [[36, 66, 42], [52, 90, 50], [76, 118, 58], [112, 152, 74]];
const GRASS: [Rgb; 4] = [[74, 118, 56], [98, 144, 66], [128, 166, 78], [160, 182, 98]];
const WATER_DK: Rgb = [44, 92, 96];
const WATER_LT: Rgb = [150, 196, 188];

// ---------------------------------------------------------------------------
// Things the pictures share
// ---------------------------------------------------------------------------

/// Moss along the tops of everything drawn so far: how deep it lies, and how much of it (0 to 1).
fn moss(s: &mut Sheet, deep: f32, much: f32, salt: u32) {
    let mut on = Vec::new();
    for x in 0..s.w as i32 {
        if fbm(x as f32 * 0.16, 3.0, salt) > 0.24 + much * 0.5 {
            continue;
        }
        let thick = deep * (0.4 + hash(x, 1, salt));
        let mut edge = None;
        for y in 0..s.h as i32 {
            match s.get(x, y) {
                Some(c) if c != OUTLINE => match edge {
                    Some(e) if ((y - e) as f32) < thick => on.push((x, y, (y - e) as f32 / thick)),
                    _ => edge = None,
                },
                _ => edge = Some(y + 1),
            }
        }
    }
    for (x, y, d) in on {
        s.dot(x, y, MOSS[(3.6 - d * 2.4 - hash(x, y, salt + 1) * 1.4).clamp(0.0, 3.0) as usize]);
    }
}

/// Ivy hanging in a curtain from a line.
fn ivy(s: &mut Sheet, x0: i32, x1: i32, y: i32, long: f32, salt: u32) {
    for x in x0..x1 {
        let n = long * (fbm(x as f32 * 0.27, 1.0, salt) * 2.0 - 0.35).max(0.0);
        for d in 0..n as i32 {
            if hash(x, d, salt) < 0.8 {
                s.dot(x, y + d, LEAF[(hash(x / 2, (y + d) / 2, salt + 1) * 3.99) as usize]);
            }
        }
    }
}

/// Ivy going up a post, both sides of it.
fn climber(s: &mut Sheet, x: f32, foot: i32, top: i32, salt: u32) {
    for y in top..foot {
        let t = (y - top) as f32 / (foot - top) as f32;
        let sway = (y as f32 * 0.34 + salt as f32).sin() * 3.0;
        for k in 0..3 {
            if hash(y, k, salt) < 0.35 + t * 0.5 {
                let at = x + sway * (1.0 - k as f32 * 0.9) + (hash(y, k, salt + 1) - 0.5) * 2.4;
                s.dot(at as i32, y, LEAF[(hash(y / 2, k, salt + 2) * 3.99) as usize]);
                s.dot(at as i32 + 1, y, LEAF[(hash(y / 2, k, salt + 3) * 2.99) as usize]);
            }
        }
    }
}

/// Grass grown up round the foot of something.
fn weeds(s: &mut Sheet, x0: i32, x1: i32, foot: i32, tall: f32, salt: u32) {
    let mut x = x0;
    while x < x1 {
        let r = hash(x, 1, salt);
        tuft(s, x as f32, foot as f32, 3 + (r * 3.0) as i32, 3.4, tall * (0.6 + hash(x, 2, salt) * 0.6), &GRASS, salt + x as u32);
        x += 5 + (r * 6.0) as i32;
    }
}

fn ring(s: &mut Sheet, cx: f32, cy: f32, r: f32, wide: f32, c: impl Fn(f32) -> Rgb) {
    for y in (cy - r) as i32 - 1..=(cy + r) as i32 + 1 {
        for x in (cx - r) as i32 - 1..=(cx + r) as i32 + 1 {
            let d = v(x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            if d.length() <= r && d.length() > r - wide {
                s.dot(x, y, c(d.y.atan2(d.x)));
            }
        }
    }
}

fn poly(s: &mut Sheet, pts: &[Vec2], c: impl Fn(i32, i32) -> Rgb) {
    let (lo, hi) = pts.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.y), a.1.max(p.y)));
    for y in lo as i32..=hi as i32 {
        let at = y as f32 + 0.5;
        let mut xs: Vec<f32> = (0..pts.len())
            .filter_map(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                ((a.y <= at) != (b.y <= at)).then(|| a.x + (at - a.y) / (b.y - a.y) * (b.x - a.x))
            })
            .collect();
        xs.sort_by(f32::total_cmp);
        for w in xs.chunks_exact(2) {
            for x in w[0].round() as i32..w[1].round() as i32 {
                s.dot(x, y, c(x, y));
            }
        }
    }
}

/// Letters one at a time, each where `how` puts it: how far off its place, and what colour.
fn letters(s: &mut Sheet, x: i32, y: i32, text: &str, scale: i32, how: impl Fn(usize) -> (i32, i32, Rgb)) {
    let mut at = x;
    for (i, ch) in text.chars().enumerate() {
        let (dots, w) = sign_dots(&ch.to_string());
        let (dx, dy, c) = how(i);
        for (px, py) in dots {
            rect(s, at + dx + px as i32 * scale, y + dy + py as i32 * scale, scale, scale, c);
        }
        at += (w as i32 + 1) * scale;
    }
}

/// The same picture, leaning: each row over by so much for every row up from its foot.
fn leaning(s: &Sheet, by: f32) -> Sheet {
    let mut out = Sheet::new(s.w, s.h);
    for y in 0..s.h as i32 {
        let off = ((s.h as i32 - y) as f32 * by) as i32;
        for x in 0..s.w as i32 {
            if let Some(c) = s.get(x, y) {
                out.dot(x + off, y, c);
            }
        }
    }
    out
}

/// Bark: short dark lines down a trunk, and a few pale ones.
fn barky(s: &mut Sheet, x0: i32, x1: i32, y0: i32, y1: i32, salt: u32) {
    for y in y0..y1 {
        for x in x0..x1 {
            let h = hash(x, y.div_euclid(4), salt);
            if h < 0.2 && s.get(x, y).is_some_and(|c| c != OUTLINE) {
                let c = s.get(x, y).unwrap();
                s.dot(x, y, lift(c, if h < 0.14 { -26 } else { 18 }));
            }
        }
    }
}

/// A canoe the right way up, seen a little from above: her middle at the ground, half how long she is.
fn canoe(s: &mut Sheet, cx: f32, foot: f32, half: f32, c: Rgb) {
    let near = |u: f32| foot - 9.0 - 5.0 * u.powi(4);
    let far = |u: f32| near(u) - 6.0 * (1.0 - u * u).max(0.0).powf(0.8);
    s.part(|l| {
        for x in -half as i32..=half as i32 {
            let u = x as f32 / half;
            let keel = foot - 8.0 * u.abs().powi(5) - 1.0;
            for y in near(u) as i32..=keel as i32 {
                let t = (y as f32 - near(u)) / 9.0;
                l.dot((cx + x as f32) as i32, y, if t > 0.66 { lift(c, -30) } else if t < 0.3 { lift(c, 18) } else { c });
            }
        }
    });
    s.part(|l| {
        for x in -half as i32 + 2..=half as i32 - 2 {
            let u = x as f32 / half;
            for y in far(u) as i32..=near(u) as i32 {
                l.dot((cx + x as f32) as i32, y, if (y as f32) < far(u) + 1.6 { PINE } else { [94, 66, 48] });
            }
        }
    });
    for x in -half as i32 + 1..half as i32 {
        s.dot((cx + x as f32) as i32, near(x as f32 / half) as i32, PINE);
    }
    for u in [-0.5f32, 0.0, 0.5] {
        rect(s, (cx + u * half) as i32 - 1, far(u) as i32 + 1, 3, (near(u) - far(u)) as i32 - 1, PINE);
    }
}

/// A canoe keel up.
fn upturned(s: &mut Sheet, cx: f32, foot: f32, half: f32, c: Rgb) {
    s.part(|l| {
        for x in -half as i32..=half as i32 {
            let u = x as f32 / half;
            let top = foot - 10.0 * (1.0 - u.abs().powi(3)).max(0.0).powf(0.7);
            for y in top as i32..foot as i32 {
                let t = (y as f32 - top) / 10.0;
                l.dot((cx + x as f32) as i32, y, if t < 0.22 { lift(c, 26) } else if t > 0.7 { lift(c, -30) } else { c });
            }
        }
        rect(l, (cx - half) as i32, foot as i32 - 1, (half * 2.0) as i32, 1, PINE);
    });
}

fn mushroom(s: &mut Sheet, x: i32, foot: i32, wide: i32, cap: Rgb) {
    let tall = wide / 2 + 1;
    rect(s, x - 1, foot - tall, 2, tall, CREAM);
    s.dot(x, foot - 1, [206, 194, 164]);
    let half = wide / 2;
    for y in 0..=half {
        let r = ((half * half - (half - y) * (half - y)) as f32).sqrt() as i32 + (y == half) as i32;
        rect(s, x - r, foot - tall - half + y, r * 2, 1, if y == half { lift(cap, -44) } else { cap });
    }
    for k in 0..wide / 3 {
        s.dot(x - half + 1 + k * 3, foot - tall - 1 - (k % 2), WHITE);
    }
}

/// Rings and streaks on the water at a thing's foot.
fn lapping(s: &mut Sheet, cx: f32, y: f32, rx: f32, salt: u32) {
    for x in (cx - rx) as i32..(cx + rx) as i32 {
        let u = (x as f32 - cx) / rx;
        let at = y + (1.0 - u * u).max(0.0).sqrt() * 2.4;
        if hash(x / 3, 1, salt) < 0.62 {
            s.dot(x, at as i32, WATER_LT);
        }
        if hash(x / 4, 2, salt) < 0.4 {
            s.dot(x, at as i32 + 2, lift(WATER_LT, -40));
        }
    }
}

// ---------------------------------------------------------------------------
// The things themselves
// ---------------------------------------------------------------------------

fn arch() -> Sheet {
    let mut s = Sheet::new(150, 90);
    let posts = [14.0f32, 136.0];
    for x in posts {
        shade(&mut s, x + 5.0, 86.0, 12.0, 2.6, SHADOW);
    }
    // Two trunks with the bark on, and one laid across them.
    for x in posts {
        s.part(|l| l.limb(&[v(x, 86.0), v(x + 0.6, 50.0), v(x - 0.4, 16.0)], 5.0, 4.2, BARK));
        barky(&mut s, x as i32 - 5, x as i32 + 5, 18, 86, 900);
    }
    s.part(|l| l.limb(&[v(5.0, 26.0), v(75.0, 24.0), v(145.0, 26.0)], 4.0, 3.8, lift(BARK, 10)));
    for x in (8..142).step_by(7) {
        rect(&mut s, x, 25 + (x / 7) % 2, 4, 1, BARK_DK);
    }
    for x in [4.0f32, 146.0] {
        s.part(|l| l.blob(x, 26.0, 2.2, 3.8, PINE));
    }
    moss(&mut s, 2.6, 0.6, 901);
    // CAMP on the top, and the rest of it on a board hung underneath.
    s.part(|l| rect(l, 53, 2, 44, 17, GREEN));
    rect(&mut s, 54, 17, 42, 1, lift(GREEN, -24));
    letters(&mut s, 58, 6, "CAMP", 2, |_| (0, 0, CREAM));
    for x in [30, 118] {
        for y in 0..5 {
            rect(&mut s, x + (y % 2), 30 + y, 1, 1, TIN);
        }
    }
    s.part(|l| {
        for x in 21..129 {
            let sag = ((x - 21) as f32 * 0.018) as i32;
            rect(l, x, 35 + sag, 1, 19, [142, 102, 70]);
        }
    });
    for x in 22..128 {
        let sag = ((x - 21) as f32 * 0.018) as i32;
        for y in [41, 47] {
            if hash(x / 5, y, 902) < 0.85 {
                s.dot(x, y + sag, [112, 78, 56]);
            }
        }
    }
    // One letter has slipped its nail, and one has gone altogether.
    letters(&mut s, 27, 39, "FROST HOLLOW", 2, |i| match i {
        3 => (1, 5, CREAM),
        9 => (0, 1, [120, 84, 60]),
        i => (0, i as i32 / 6, CREAM),
    });
    ivy(&mut s, 94, 146, 29, 24.0, 903);
    climber(&mut s, 136.0, 86, 24, 904);
    weeds(&mut s, 4, 28, 88, 9.0, 905);
    weeds(&mut s, 126, 148, 88, 11.0, 906);
    s
}

fn bus() -> Sheet {
    let mut s = Sheet::new(182, 88);
    const PAINT: Rgb = [224, 172, 62];
    const LINE: Rgb = [52, 46, 48];
    shade(&mut s, 90.0, 82.0, 84.0, 4.6, SHADOW);
    s.part(|l| {
        for y in 14..70 {
            let inset = if y < 22 { ((22 - y) as f32 / 8.0).powi(2) * 7.0 } else { 0.0 } as i32;
            rect(l, 8 + inset, y, 130 - inset * 2, 1, PAINT);
        }
    });
    s.part(|l| {
        for y in 40..70 {
            let inset = if y < 47 { ((47 - y) as f32 / 7.0).powi(2) * 9.0 } else { 0.0 } as i32;
            rect(l, 137, y, 36 - inset, 1, lift(PAINT, -8));
        }
    });
    // Rust, coming through from the bottom up.
    for y in 14..70 {
        for x in 8..174 {
            let n = fbm(x as f32 * 0.09, y as f32 * 0.12, 910) + (y - 44) as f32 * 0.004;
            if n > 0.57 && s.get(x, y).is_some_and(|c| c != OUTLINE) {
                let c = s.get(x, y).unwrap();
                s.dot(x, y, if n > 0.66 { lift(RUST, -12) } else if hash(x, y, 911) < 0.7 { mix(c, RUST, 0.62) } else { c });
            }
        }
    }
    moss(&mut s, 5.0, 0.62, 912);
    for y in [42, 54] {
        rect(&mut s, 9, y, 128, 2, LINE);
    }
    words(&mut s, 76, 46, "CAMP FROST HOLLOW", LINE, 1);
    // The windows: some whole, some gone, and one with somebody in it.
    for k in 0..7 {
        let x = 15 + k * 14;
        s.part(|l| rect(l, x, 24, 11, 14, if [1, 4, 6].contains(&k) { GLASS } else { VOID }));
        if [1, 4, 6].contains(&k) {
            line(&mut s, v(x as f32 + 1.0, 32.0), v(x as f32 + 6.0, 25.0), [176, 206, 214]);
            line(&mut s, v(x as f32 + 5.0, 37.0), v(x as f32 + 10.0, 30.0), [120, 152, 168]);
        } else {
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (10, 0), (10, 13), (9, 13), (0, 13)] {
                s.dot(x + dx, 24 + dy, GLASS);
            }
        }
        if k == 3 {
            // A raccoon, watching you go by.
            s.part(|l| {
                l.blob(x as f32 + 5.5, 33.0, 4.6, 4.2, [142, 138, 134]);
                rect(l, x + 1, 27, 3, 3, [112, 108, 106]);
                rect(l, x + 8, 27, 3, 3, [112, 108, 106]);
            });
            rect(&mut s, x + 1, 32, 9, 2, VOID);
            s.dot(x + 3, 32, WHITE);
            s.dot(x + 8, 32, WHITE);
            rect(&mut s, x + 4, 34, 3, 2, CREAM);
            s.dot(x + 5, 34, VOID);
            rect(&mut s, x, 37, 11, 1, OUTLINE);
        }
    }
    // The door, folded back.
    s.part(|l| rect(l, 115, 24, 16, 45, VOID));
    s.part(|l| rect(l, 113, 24, 4, 44, lift(PAINT, -30)));
    s.part(|l| rect(l, 129, 24, 3, 44, lift(PAINT, -30)));
    rect(&mut s, 114, 28, 2, 16, GLASS);
    // The stop arm, still out.
    s.part(|l| {
        l.blob(16.5, 48.5, 5.2, 5.2, RED);
    });
    rect(&mut s, 13, 48, 7, 1, CREAM);
    // Windscreen, headlamp, bumper.
    s.part(|l| poly(l, &[v(138.0, 24.0), v(146.0, 40.0), v(138.0, 40.0)], |_, _| GLASS));
    s.part(|l| l.blob(170.0, 54.0, 3.4, 3.6, [196, 200, 190]));
    line(&mut s, v(168.0, 52.0), v(172.0, 57.0), VOID);
    s.part(|l| rect(l, 162, 65, 16, 4, TIN));
    s.part(|l| rect(l, 4, 65, 12, 4, TIN));
    // Down on her rims.
    for x in [42.0f32, 150.0] {
        s.blob(x, 71.0, 15.0, 12.0, VOID);
        s.part(|l| l.blob(x, 75.0, 12.0, 8.0, [58, 56, 62]));
        s.part(|l| l.blob(x, 73.5, 5.4, 4.8, RUST));
        s.blob(x, 73.5, 1.8, 1.6, VOID);
    }
    // A birch has come up through the engine.
    s.part(|l| l.limb(&[v(158.0, 44.0), v(157.0, 28.0), v(160.0, 12.0)], 2.0, 1.2, [214, 208, 194]));
    for y in (14..42).step_by(5) {
        rect(&mut s, 157, y, 2, 1, VOID);
    }
    foliage(&mut s, &[(150.0, 21.0, 9.0, 6.0), (168.0, 19.0, 9.0, 6.0), (159.0, 11.0, 12.0, 8.0)], [LEAF[1], LEAF[2], LEAF[3], [152, 186, 92]], 913);
    ivy(&mut s, 60, 106, 16, 20.0, 914);
    weeds(&mut s, 6, 178, 85, 12.0, 915);
    s
}

fn suitcases() -> Sheet {
    let mut s = Sheet::new(62, 42);
    shade(&mut s, 32.0, 38.0, 26.0, 2.6, SHADOW);
    // A trunk with straps, a red case on it, a hat on that, and a bedroll that rolled off.
    s.part(|l| rect(l, 5, 20, 32, 18, [112, 80, 60]));
    for x in [11, 29] {
        rect(&mut s, x, 20, 3, 18, [160, 118, 76]);
        rect(&mut s, x, 27, 3, 3, YELLOW);
    }
    s.part(|l| rect(l, 9, 10, 24, 10, RED));
    rect(&mut s, 10, 14, 22, 1, RED_DK);
    s.part(|l| rect(l, 18, 7, 7, 2, WOOD_DK));
    for (x, c) in [(11, MUSTARD), (27, BLUE)] {
        rect(&mut s, x, 11, 4, 3, c);
    }
    s.part(|l| l.blob(20.0, 7.5, 9.0, 2.6, MUSTARD));
    s.part(|l| l.blob(20.0, 5.0, 4.6, 3.4, MUSTARD));
    rect(&mut s, 16, 6, 9, 1, RED);
    s.part(|l| l.limb(&[v(44.0, 33.0), v(54.0, 33.0)], 5.4, 5.4, BLUE));
    ring(&mut s, 54.0, 33.0, 4.6, 1.2, |_| CREAM);
    ring(&mut s, 54.0, 33.0, 2.2, 1.0, |_| CREAM);
    rect(&mut s, 45, 28, 1, 11, PINE);
    moss(&mut s, 2.0, 0.42, 920);
    weeds(&mut s, 4, 58, 40, 7.0, 921);
    s
}

/// The camp's flag, what is left of it, `frame` of 4.
pub(crate) fn flagpole(frame: usize) -> Sheet {
    let mut s = Sheet::new(58, 122);
    shade(&mut s, 14.0, 117.0, 12.0, 2.6, SHADOW);
    s.part(|l| rect(l, 11, 4, 2, 112, [206, 204, 194]));
    for y in (10..112).step_by(9) {
        rect(&mut s, 11, y + (y / 9) % 3, 2, 3, mix([206, 204, 194], RUST, 0.6));
    }
    s.part(|l| l.blob(12.0, 3.4, 2.4, 2.4, YELLOW));
    line(&mut s, v(14.5, 8.0), v(14.5, 108.0), ROPE);
    let wave = |x: i32| ((x as f32 * 0.36 - frame as f32 * FRAC_PI_2).sin() * (x as f32 / 30.0) * 3.0) as i32;
    let there = |x: i32, y: i32| {
        let end = 34.0 - fbm(y as f32 * 0.4, 1.0, 922) * 13.0 - ((y + 1) % 4 == 0) as i32 as f32 * 2.0;
        (0..34).contains(&x) && (0..21).contains(&y) && (x as f32) < end && !(x > 14 && fbm(x as f32 * 0.26, y as f32 * 0.3, 923) > 0.66)
    };
    s.part(|l| {
        for y in 0..21 {
            for x in 0..34 {
                if there(x, y) {
                    l.dot(15 + x, 7 + y + wave(x), if y < 3 || y > 17 { CREAM } else { [92, 134, 98] });
                }
            }
        }
    });
    // A fir tree and a snowflake or two.
    for (row, half) in [(5, 0), (6, 1), (7, 1), (8, 2), (9, 1), (10, 2), (11, 3), (12, 2), (13, 3), (14, 4), (15, 0), (16, 0)] {
        for x in 9 - half..=9 + half {
            if there(x, row) {
                s.dot(15 + x, 7 + row + wave(x), CREAM);
            }
        }
    }
    for (x, y) in [(3, 6), (15, 7), (4, 13), (16, 13)] {
        if there(x, y) {
            s.dot(15 + x, 7 + y + wave(x), CREAM);
        }
    }
    // Whitewashed stones round the foot of it.
    for (x, y) in [(5.0f32, 114.0f32), (19.0, 114.0), (2.5, 117.0), (22.0, 117.0), (8.0, 118.5), (16.0, 118.5)] {
        s.part(|l| l.blob(x, y, 3.0, 2.3, [222, 218, 204]));
    }
    weeds(&mut s, 4, 24, 120, 6.0, 924);
    s
}

/// A board nailed to a post, pointing one way or the other.
fn pointer(s: &mut Sheet, x: i32, y: i32, right: bool, text: &str, c: Rgb, ink: Rgb, slip: f32) {
    let w = sign_dots(text).1 as i32 + 8;
    let at = |k: i32| y + (k as f32 * slip) as i32;
    s.part(|l| {
        for k in 0..w + 5 {
            let (over, edge) = (if right { k - w } else { 5 - k }, 5);
            let cut = over.max(0);
            if cut < edge {
                rect(l, x + k, at(k) + cut, 1, 11 - cut * 2, c);
            }
        }
    });
    let mut dx = if right { 4 } else { 9 };
    for ch in text.chars() {
        let (dots, one) = sign_dots(&ch.to_string());
        for (px, py) in dots {
            s.dot(x + dx + px as i32, at(dx + 1) + 3 + py as i32, ink);
        }
        dx += one as i32 + 1;
    }
}

fn signpost() -> Sheet {
    let mut s = Sheet::new(70, 64);
    shade(&mut s, 36.0, 60.0, 9.0, 2.2, SHADOW);
    s.part(|l| l.limb(&[v(34.0, 60.0), v(34.5, 4.0)], 2.2, 1.9, BARK));
    moss(&mut s, 3.0, 0.9, 925);
    pointer(&mut s, 32, 6, true, "LAKE", BLUE, CREAM, 0.0);
    pointer(&mut s, 5, 19, false, "CABINS", [184, 84, 64], CREAM, 0.0);
    pointer(&mut s, 30, 33, true, "FOOD", MUSTARD, [86, 58, 44], 0.32);
    for (x, y) in [(34, 9), (34, 22), (34, 37)] {
        s.dot(x, y, IRON);
    }
    climber(&mut s, 34.0, 60, 34, 926);
    weeds(&mut s, 24, 46, 62, 8.0, 927);
    s
}

fn notices() -> Sheet {
    let mut s = Sheet::new(80, 68);
    shade(&mut s, 42.0, 64.0, 32.0, 2.6, SHADOW);
    for x in [10.0f32, 70.0] {
        s.part(|l| l.limb(&[v(x, 64.0), v(x, 10.0)], 2.2, 2.2, BARK));
    }
    s.part(|l| rect(l, 12, 14, 56, 38, [150, 112, 78]));
    for y in (20..52).step_by(7) {
        rect(&mut s, 13, y, 54, 1, [122, 88, 62]);
    }
    s.part(|l| poly(l, &[v(40.0, 2.0), v(78.0, 12.0), v(78.0, 15.0), v(2.0, 15.0), v(2.0, 12.0)], |_, y| if y % 4 == 3 { [70, 92, 66] } else { [92, 116, 78] }));
    moss(&mut s, 3.0, 0.7, 928);
    // What there was to do today.
    s.part(|l| rect(l, 16, 18, 27, 31, CREAM));
    words(&mut s, 30, 20, "TODAY", RED, 1);
    rect(&mut s, 18, 26, 23, 1, RED_DK);
    for (k, w) in ["SWIM", "HIKE", "TACOS"].iter().enumerate() {
        words(&mut s, 30, 29 + k as i32 * 7, w, [70, 72, 92], 1);
    }
    // And how many there were to do it.
    s.part(|l| {
        for x in 0..18 {
            rect(l, 47 + x, 19 + x / 9, 1, 27, [236, 226, 186]);
        }
    });
    words(&mut s, 56, 23, "32", [70, 72, 92], 2);
    line(&mut s, v(48.0, 29.0), v(64.0, 26.0), RED);
    words(&mut s, 56, 35, "33", RED, 2);
    for (x, y) in [(29, 18), (55, 20)] {
        rect(&mut s, x, y, 2, 2, BLUE);
    }
    ivy(&mut s, 4, 30, 14, 16.0, 929);
    weeds(&mut s, 4, 78, 66, 9.0, 930);
    s
}

fn bell() -> Sheet {
    let mut s = Sheet::new(48, 58);
    shade(&mut s, 25.0, 54.0, 18.0, 2.4, SHADOW);
    for x in [9.0f32, 37.0] {
        s.part(|l| l.limb(&[v(x, 54.0), v(x, 14.0)], 2.2, 2.0, BARK));
    }
    s.part(|l| poly(l, &[v(23.0, 1.0), v(46.0, 13.0), v(46.0, 16.0), v(0.0, 16.0), v(0.0, 13.0)], |_, y| if y % 4 == 1 { [84, 58, 48] } else { [120, 84, 62] }));
    moss(&mut s, 3.0, 0.8, 931);
    s.part(|l| rect(l, 11, 18, 24, 2, IRON));
    s.part(|l| {
        for y in 0..15 {
            let half = [2, 4, 5, 5, 6, 6, 6, 6, 7, 7, 7, 8, 9, 10, 10][y as usize];
            rect(l, 23 - half, 21 + y, half * 2, 1, if y > 11 { [168, 122, 54] } else { [212, 164, 78] });
        }
    });
    rect(&mut s, 18, 25, 2, 8, [246, 214, 132]);
    s.part(|l| l.blob(23.0, 37.5, 2.0, 2.0, IRON));
    line(&mut s, v(23.5, 39.0), v(24.5, 48.0), ROPE);
    rect(&mut s, 23, 48, 3, 3, ROPE);
    weeds(&mut s, 3, 44, 56, 8.0, 932);
    s
}

fn picnic(k: u8) -> Sheet {
    let mut s = Sheet::new(74, 46);
    shade(&mut s, 38.0, 42.0, 32.0, 3.0, SHADOW);
    const TOP: Rgb = [168, 126, 84];
    s.part(|l| rect(l, 10, 9, 54, 4, lift(TOP, -36)));
    for x in [16.0f32, 58.0] {
        let out = if x < 30.0 { -6.0 } else { 6.0 };
        s.part(|l| l.limb(&[v(x, 18.0), v(x + out, 41.0)], 1.8, 1.6, WOOD_DK));
        s.part(|l| l.limb(&[v(x - out, 41.0), v(x, 18.0)], 1.6, 1.8, WOOD_DK));
    }
    s.part(|l| rect(l, 6, 14, 62, 13, TOP));
    for y in [18, 22] {
        rect(&mut s, 7, y, 60, 1, lift(TOP, -34));
    }
    rect(&mut s, 7, 26, 60, 1, lift(TOP, -40));
    if k == 0 {
        s.part(|l| rect(l, 10, 32, 54, 5, TOP));
        moss(&mut s, 2.0, 0.4, 933);
        // Somebody's lunch: a checked cloth, plates, a jug.
        for y in 14..28 {
            for x in 20..52 {
                if y < 26 || hash(x / 3, 1, 934) < 0.6 {
                    s.dot(x, y, if ((x / 3) + (y / 3)) % 2 == 0 { [206, 84, 70] } else { CREAM });
                }
            }
        }
        for x in [27.0f32, 44.0] {
            s.part(|l| l.blob(x, 21.0, 4.2, 2.4, [214, 218, 216]));
            s.blob(x, 21.0, 2.4, 1.2, [176, 184, 184]);
        }
        s.part(|l| rect(l, 33, 9, 6, 9, [196, 226, 224]));
        rect(&mut s, 34, 13, 4, 4, [236, 158, 98]);
        s.dot(28, 20, [150, 96, 52]);
        rect(&mut s, 56, 16, 3, 4, RED);
    } else {
        // One plank has gone and the bench has dropped at one end.
        rect(&mut s, 28, 19, 22, 3, [66, 74, 48]);
        s.part(|l| {
            for x in 0..54 {
                rect(l, 10 + x, 31 + x / 7, 1, 5, TOP);
            }
        });
        moss(&mut s, 3.0, 0.75, 935);
        for (x, y, w) in [(14, 15, 6), (20, 14, 4), (58, 15, 5)] {
            mushroom(&mut s, x, y, w, [206, 126, 70]);
        }
    }
    weeds(&mut s, 4, 72, 44, 8.0, 936 + k as u32);
    s
}

const STEEL: Rgb = [112, 146, 162];

fn swings() -> Sheet {
    let mut s = Sheet::new(116, 72);
    for x in [8.0f32, 24.0, 92.0, 108.0] {
        shade(&mut s, x + 2.0, 68.0, 5.0, 1.4, SHADOW);
    }
    for (x, out) in [(16.0f32, 8.0f32), (100.0, 8.0)] {
        s.part(|l| l.limb(&[v(x, 6.0), v(x - out, 68.0)], 1.5, 1.5, STEEL));
        s.part(|l| l.limb(&[v(x, 6.0), v(x + out, 68.0)], 1.5, 1.5, STEEL));
        s.part(|l| l.limb(&[v(x - 5.0, 44.0), v(x + 5.0, 44.0)], 1.0, 1.0, STEEL));
    }
    s.part(|l| l.limb(&[v(13.0, 6.0), v(103.0, 6.0)], 1.9, 1.9, STEEL));
    for y in 0..70 {
        for x in 0..116 {
            if fbm(x as f32 * 0.16, y as f32 * 0.16, 937) > 0.6 && s.get(x, y).is_some_and(|c| c != OUTLINE && c != SHADOW) {
                s.dot(x, y, RUST);
            }
        }
    }
    // The first has dropped a chain, and the last hangs still. The middle one is drawn by itself.
    line(&mut s, v(32.0, 8.0), v(32.0, 50.0), TIN);
    s.part(|l| rect(l, 31, 50, 3, 12, RED_DK));
    for x in [78.0f32, 88.0] {
        line(&mut s, v(x, 8.0), v(x, 55.0), TIN);
    }
    s.part(|l| rect(l, 77, 55, 13, 3, [186, 72, 58]));
    climber(&mut s, 104.0, 68, 26, 938);
    weeds(&mut s, 4, 28, 70, 9.0, 939);
    weeds(&mut s, 86, 112, 70, 9.0, 940);
    s
}

/// How many pictures of the middle swing there are, from furthest back to furthest forward.
pub(crate) const SWINGS: usize = 13;

/// The middle swing by itself.
pub(crate) fn swing(frame: usize) -> Sheet {
    let mut s = Sheet::new(24, 72);
    let a = (frame as f32 / (SWINGS - 1) as f32 * 2.0 - 1.0) * 0.72;
    let long = 48.0;
    // Coming towards you it drops down the picture; going away, it climbs.
    let y = 7.0 + long * a.cos() + long * 0.42 * a.sin();
    let half = 5.6 + a.sin() * 1.6;
    for side in [-1.0f32, 1.0] {
        line(&mut s, v(12.0 + side * 5.0, 7.0), v(12.0 + side * half, y), TIN);
    }
    s.part(|l| rect(l, (12.0 - half - 1.0) as i32, y as i32, (half * 2.0 + 3.0) as i32, 3, [198, 82, 62]));
    s
}

fn roundabout() -> Sheet {
    let mut s = Sheet::new(84, 46);
    shade(&mut s, 44.0, 38.0, 38.0, 6.0, SHADOW);
    let (cx, cy, rx, ry) = (41.0f32, 27.0f32, 35.0f32, 11.0f32);
    s.part(|l| {
        l.blob(cx, cy + 4.0, rx, ry, [110, 112, 118]);
        l.blob(cx, cy, rx, ry, CREAM);
    });
    for y in 14..40 {
        for x in 5..78 {
            let (dx, dy) = ((x as f32 + 0.5 - cx) / rx, (y as f32 + 0.5 - cy) / ry);
            if dx * dx + dy * dy < 0.92 {
                let wedge = ((dy.atan2(dx) / TAU * 8.0 + 8.3) as i32) % 4;
                let c = [[196, 88, 74], [226, 214, 184], [92, 136, 164], [226, 214, 184]][wedge as usize];
                let bare = fbm(x as f32 * 0.14, y as f32 * 0.3, 941) > 0.6;
                s.dot(x, y, if bare { [150, 122, 96] } else { c });
            }
        }
    }
    for k in 0..4 {
        let a = k as f32 * TAU / 4.0 + 0.5;
        let rim = v(cx + a.cos() * rx * 0.86, cy + a.sin() * ry * 0.86);
        s.part(|l| l.limb(&[v(cx, cy - 1.0), v(cx + a.cos() * 9.0, cy - 17.0 + a.sin() * 3.0), v(rim.x, rim.y - 15.0), rim], 1.2, 1.2, STEEL));
    }
    moss(&mut s, 2.0, 0.5, 942);
    weeds(&mut s, 4, 80, 43, 9.0, 943);
    s
}

fn tetherball() -> Sheet {
    let mut s = Sheet::new(38, 78);
    shade(&mut s, 15.0, 74.0, 11.0, 2.4, SHADOW);
    s.part(|l| l.blob(12.0, 72.0, 7.0, 3.2, GREY_WOOD));
    s.part(|l| l.limb(&[v(12.0, 71.0), v(13.0, 4.0)], 1.3, 1.1, TIN));
    for y in (12..70).step_by(8) {
        rect(&mut s, 12, y, 1, 4, RUST);
    }
    line(&mut s, v(13.0, 5.0), v(25.0, 42.0), ROPE);
    s.part(|l| l.blob(26.0, 47.0, 6.0, 6.0, MUSTARD));
    line(&mut s, v(21.0, 47.0), v(31.0, 46.0), [178, 128, 50]);
    line(&mut s, v(26.0, 42.0), v(27.0, 52.0), [178, 128, 50]);
    weeds(&mut s, 5, 24, 76, 8.0, 944);
    s
}

fn tyre_oak() -> Sheet {
    let mut s = Sheet::new(150, 142);
    shade(&mut s, 74.0, 135.0, 52.0, 6.0, SHADOW);
    s.part(|l| {
        l.limb(&[v(62.0, 134.0), v(64.0, 108.0), v(60.0, 86.0), v(64.0, 62.0)], 10.0, 7.0, BARK);
        for (x, y) in [(46.0f32, 137.0f32), (54.0, 139.0), (74.0, 139.0), (82.0, 136.0)] {
            l.limb(&[v(63.0, 122.0), v(x, y)], 5.0, 1.6, BARK);
        }
        l.limb(&[v(64.0, 84.0), v(92.0, 70.0), v(128.0, 66.0)], 5.0, 2.6, BARK);
        l.limb(&[v(61.0, 88.0), v(38.0, 70.0), v(20.0, 64.0)], 4.6, 2.2, BARK);
    });
    barky(&mut s, 44, 84, 66, 138, 945);
    // A hollow, with a letter in it.
    s.blob(65.0, 100.0, 3.6, 5.0, VOID);
    rect(&mut s, 63, 102, 5, 3, CREAM);
    const TONES: [Rgb; 4] = [[40, 74, 44], [60, 102, 50], [90, 134, 58], [134, 168, 76]];
    foliage(&mut s, &[(24.0, 62.0, 20.0, 11.0), (54.0, 60.0, 26.0, 13.0), (90.0, 58.0, 26.0, 12.0), (122.0, 60.0, 20.0, 10.0)], TONES, 946);
    foliage(&mut s, &[(32.0, 42.0, 26.0, 15.0), (66.0, 40.0, 30.0, 17.0), (102.0, 42.0, 28.0, 14.0), (124.0, 50.0, 16.0, 9.0)], TONES, 947);
    foliage(&mut s, &[(50.0, 24.0, 26.0, 14.0), (82.0, 22.0, 26.0, 14.0), (66.0, 14.0, 20.0, 10.0)], TONES, 948);
    // The tyre.
    line(&mut s, v(116.0, 66.0), v(116.0, 106.0), ROPE);
    line(&mut s, v(117.0, 66.0), v(117.0, 106.0), lift(ROPE, -40));
    ring(&mut s, 116.5, 115.0, 11.0, 6.4, |_| OUTLINE);
    ring(&mut s, 116.5, 115.0, 10.0, 4.4, |a| if a < -0.6 && a > -2.4 { [98, 96, 104] } else { [66, 64, 72] });
    weeds(&mut s, 40, 92, 139, 9.0, 949);
    s
}

fn fire_ring() -> Sheet {
    let mut s = Sheet::new(58, 32);
    s.blob(29.0, 18.0, 23.0, 9.0, [74, 66, 60]);
    for x in 8..50 {
        for y in 10..27 {
            if s.get(x, y).is_some() && hash(x, y, 950) < 0.3 {
                s.dot(x, y, if hash(x, y, 951) < 0.5 { [150, 146, 140] } else { [50, 44, 44] });
            }
        }
    }
    let stone = |s: &mut Sheet, k: i32| {
        let a = k as f32 / 13.0 * TAU;
        let r = 3.6 + hash(k, 1, 952) * 1.4;
        let c = lift([146, 142, 134], ((hash(k, 2, 952) - 0.5) * 44.0) as i16);
        s.part(|l| l.blob(29.0 + a.cos() * 23.0, 18.0 + a.sin() * 9.4, r, r * 0.76, c));
    };
    for k in (7..13).chain(0..1) {
        stone(&mut s, k);
    }
    for (a, b) in [((17.0, 19.0), (39.0, 13.0)), ((20.0, 12.0), (40.0, 20.0)), ((28.0, 8.0), (30.0, 22.0))] {
        s.part(|l| l.limb(&[v(a.0, a.1), v(b.0, b.1)], 2.0, 1.7, [58, 48, 46]));
    }
    for k in 1..7 {
        stone(&mut s, k);
    }
    s
}

fn log_seat(k: u8) -> Sheet {
    let mut s = Sheet::new(64, 26);
    shade(&mut s, 33.0, 21.0, 28.0, 2.8, SHADOW);
    s.part(|l| l.limb(&[v(9.0, 14.0), v(55.0, 13.0)], 7.0, 6.4, BARK));
    barky(&mut s, 12, 60, 6, 20, 953);
    // Flat along the top, where people sat.
    if k == 0 {
        s.part(|l| rect(l, 12, 6, 44, 4, PINE));
    } else {
        moss(&mut s, 5.0, 0.95, 954);
        for (x, y, w) in [(24, 8, 6), (30, 7, 4), (46, 8, 5)] {
            mushroom(&mut s, x, y, w, [206, 126, 70]);
        }
    }
    s.part(|l| l.blob(7.5, 14.0, 3.6, 6.4, PINE));
    ring(&mut s, 7.5, 14.0, 2.6, 0.9, |_| [140, 104, 70]);
    weeds(&mut s, 6, 60, 24, 7.0, 955 + k as u32);
    s
}

fn story_chair() -> Sheet {
    let mut s = Sheet::new(56, 72);
    shade(&mut s, 29.0, 67.0, 18.0, 3.0, SHADOW);
    // A back of branches, fanned out like antlers.
    for i in 0..9 {
        let u = i as f32 / 8.0 * 2.0 - 1.0;
        let tip = v(28.0 + u * 23.0, 5.0 + u.abs().powf(1.6) * 17.0 + hash(i, 1, 956) * 4.0);
        s.part(|l| l.limb(&[v(28.0 + u * 7.0, 48.0), v(28.0 + u * 13.0, 28.0), tip], 1.9, 0.8, lift(BARK, (hash(i, 2, 956) * 36.0) as i16 - 8)));
    }
    for y in [24.0f32, 34.0] {
        s.part(|l| l.limb(&[v(12.0, y + 2.0), v(28.0, y - 2.0), v(44.0, y + 2.0)], 1.2, 1.2, WOOD));
    }
    s.part(|l| {
        rect(l, 15, 48, 26, 18, BARK);
        l.blob(28.0, 48.0, 13.0, 4.4, PINE);
    });
    barky(&mut s, 15, 41, 53, 66, 957);
    // Somebody's blanket, and the torch they held under their chin.
    s.part(|l| {
        for x in 0..18 {
            rect(l, 19 + x, 45 + (x % 7) / 4, 1, 12 + (x * 5 % 4), RED);
        }
    });
    for x in (21..37).step_by(5) {
        rect(&mut s, x, 47, 1, 10, [90, 34, 40]);
    }
    for y in [49, 54] {
        rect(&mut s, 20, y, 16, 1, [90, 34, 40]);
    }
    s.part(|l| rect(l, 32, 43, 9, 3, IRON));
    s.part(|l| rect(l, 39, 42, 4, 5, MUSTARD));
    moss(&mut s, 2.0, 0.4, 958);
    weeds(&mut s, 12, 46, 69, 8.0, 959);
    s
}

fn teddy() -> Sheet {
    let mut s = Sheet::new(22, 24);
    const FUR: Rgb = [188, 134, 82];
    s.part(|l| {
        l.blob(7.0, 19.0, 3.2, 2.6, FUR);
        l.blob(15.0, 19.0, 3.2, 2.6, FUR);
        l.blob(11.0, 15.5, 5.0, 5.0, FUR);
    });
    s.part(|l| {
        l.blob(6.0, 3.6, 2.4, 2.4, FUR);
        l.blob(16.0, 3.6, 2.4, 2.4, FUR);
        l.blob(11.0, 7.0, 5.6, 4.8, FUR);
    });
    s.blob(11.0, 9.0, 2.4, 1.7, CREAM);
    s.dot(11, 8, VOID);
    rect(&mut s, 8, 6, 2, 2, VOID);
    // The other eye is only its stitches.
    for (x, y) in [(13, 5), (15, 5), (14, 6), (13, 7), (15, 7)] {
        s.dot(x, y, [120, 78, 52]);
    }
    rect(&mut s, 9, 12, 4, 2, RED);
    rect(&mut s, 7, 11, 2, 3, RED);
    rect(&mut s, 13, 11, 2, 3, RED);
    rect(&mut s, 14, 16, 2, 2, MOSS[2]);
    s
}

fn lamp() -> Sheet {
    let mut s = Sheet::new(34, 74);
    shade(&mut s, 13.0, 70.0, 8.0, 2.0, SHADOW);
    s.part(|l| l.limb(&[v(10.0, 70.0), v(10.0, 5.0)], 2.2, 1.9, BARK));
    s.part(|l| l.limb(&[v(10.0, 8.0), v(24.0, 7.0)], 1.4, 1.1, IRON));
    line(&mut s, v(11.0, 15.0), v(18.0, 8.0), IRON);
    rect(&mut s, 23, 8, 1, 4, IRON);
    s.part(|l| poly(l, &[v(23.5, 10.0), v(29.0, 15.0), v(18.0, 15.0)], |_, _| IRON));
    s.part(|l| rect(l, 19, 16, 9, 10, [255, 226, 138]));
    rect(&mut s, 22, 18, 3, 6, WHITE);
    rect(&mut s, 23, 16, 1, 10, IRON);
    s.part(|l| rect(l, 18, 26, 11, 2, IRON));
    climber(&mut s, 10.0, 70, 40, 960);
    weeds(&mut s, 3, 20, 72, 8.0, 961);
    s
}

fn canoe_rack() -> Sheet {
    let mut s = Sheet::new(112, 66);
    shade(&mut s, 57.0, 61.0, 48.0, 3.0, [164, 140, 98]);
    for x in [26.0f32, 86.0] {
        s.part(|l| l.limb(&[v(x, 62.0), v(x, 4.0)], 2.4, 2.2, BARK));
        for y in [20.0f32, 38.0, 56.0] {
            s.part(|l| l.limb(&[v(x - 7.0, y), v(x + 7.0, y)], 1.6, 1.6, BARK));
        }
    }
    // Three places, two canoes.
    upturned(&mut s, 56.0, 19.0, 48.0, [196, 74, 60]);
    upturned(&mut s, 56.0, 55.0, 48.0, [72, 122, 92]);
    rect(&mut s, 46, 12, 20, 1, CREAM);
    rect(&mut s, 46, 48, 20, 1, CREAM);
    moss(&mut s, 2.0, 0.4, 962);
    weeds(&mut s, 16, 98, 64, 7.0, 963);
    s
}

fn beached(k: u8) -> Sheet {
    let mut s = Sheet::new(100, 34);
    if k == 0 {
        shade(&mut s, 51.0, 29.0, 38.0, 3.0, [176, 152, 108]);
        canoe(&mut s, 49.0, 30.0, 42.0, [196, 74, 60]);
        rect(&mut s, 40, 23, 18, 1, CREAM);
        // A paddle left across her.
        s.part(|l| l.limb(&[v(26.0, 18.0), v(66.0, 9.0)], 0.9, 0.9, PINE));
        s.part(|l| l.limb(&[v(66.0, 9.0), v(76.0, 6.6)], 1.8, 1.8, MUSTARD));
    } else {
        shade(&mut s, 51.0, 29.0, 42.0, 3.0, SHADOW);
        upturned(&mut s, 49.0, 29.0, 42.0, [88, 128, 150]);
        line(&mut s, v(60.0, 20.0), v(66.0, 27.0), VOID);
        line(&mut s, v(63.0, 23.0), v(61.0, 27.0), VOID);
        moss(&mut s, 5.0, 0.8, 964);
        weeds(&mut s, 6, 94, 32, 9.0, 965);
    }
    s
}

fn sunk_canoe() -> Sheet {
    let mut s = Sheet::new(60, 44);
    s.part(|l| {
        poly(l, &[v(8.0, 38.0), v(22.0, 38.0), v(50.0, 6.0), v(46.0, 4.0), v(34.0, 10.0)], |x, y| {
            let t = (x - y) as f32;
            if t < -14.0 { [94, 66, 48] } else if t > 14.0 { [104, 80, 134] } else { [138, 108, 166] }
        });
    });
    line(&mut s, v(10.0, 36.0), v(46.0, 5.0), PINE);
    moss(&mut s, 3.0, 0.4, 966);
    for y in 33..42 {
        for x in 0..60 {
            if s.get(x, y).is_some() {
                s.dot(x, y, mix(s.get(x, y).unwrap(), WATER_DK, 0.35 + (y - 33) as f32 * 0.07));
            }
        }
    }
    lapping(&mut s, 18.0, 36.0, 17.0, 967);
    s
}

/// The one that never came back in, still out there.
fn adrift() -> Sheet {
    let mut s = Sheet::new(104, 38);
    canoe(&mut s, 51.0, 31.0, 44.0, MUSTARD);
    rect(&mut s, 42, 24, 18, 1, CREAM);
    // A blanket amidships, a lantern in the bow, a paddle shipped.
    s.part(|l| l.limb(&[v(34.0, 17.0), v(48.0, 16.5)], 3.0, 2.6, [92, 130, 160]));
    s.part(|l| rect(l, 72, 8, 5, 8, [255, 222, 130]));
    rect(&mut s, 71, 6, 7, 2, IRON);
    s.part(|l| l.limb(&[v(22.0, 18.0), v(62.0, 12.0)], 0.8, 0.8, PINE));
    for x in 6..98 {
        for y in 29..34 {
            if s.get(x, y).is_some() {
                s.dot(x, y, mix(s.get(x, y).unwrap(), WATER_DK, 0.55));
            }
        }
    }
    lapping(&mut s, 51.0, 31.0, 46.0, 968);
    s
}

fn raft() -> Sheet {
    let mut s = Sheet::new(94, 56);
    for x in [16.0f32, 47.0, 76.0] {
        s.part(|l| l.limb(&[v(x - 7.0, 41.0), v(x + 7.0, 41.0)], 5.4, 5.4, [92, 124, 146]));
        rect(&mut s, x as i32 - 5, 37, 1, 9, [60, 84, 104]);
        rect(&mut s, x as i32 + 4, 37, 1, 9, [60, 84, 104]);
    }
    s.part(|l| rect(l, 5, 15, 84, 26, [176, 144, 104]));
    for y in 15..38 {
        for x in 5..89 {
            let plank = (x - 5) / 7;
            if (x - 5) % 7 == 0 {
                s.dot(x, y, [118, 90, 66]);
            } else if hash(plank, 1, 969) < 0.35 || hash(x, y / 3, 970) < 0.08 {
                s.dot(x, y, [152, 120, 88]);
            }
        }
    }
    rect(&mut s, 5, 38, 84, 3, [122, 92, 66]);
    // One plank has sprung, and there's a towel on it still.
    rect(&mut s, 34, 15, 5, 14, VOID);
    for x in 56..76 {
        for y in 20..32 {
            s.dot(x, y, if (x / 3) % 2 == 0 { [92, 150, 166] } else { CREAM });
        }
    }
    for x in [12.0f32, 21.0] {
        s.part(|l| l.limb(&[v(x, 46.0), v(x, 4.0)], 1.0, 1.0, TIN));
    }
    s.part(|l| l.limb(&[v(12.0, 4.0), v(21.0, 4.0)], 1.0, 1.0, TIN));
    for y in [42, 47] {
        rect(&mut s, 12, y, 10, 1, TIN);
    }
    moss(&mut s, 1.6, 0.3, 971);
    for y in 43..52 {
        for x in 0..94 {
            if s.get(x, y).is_some() {
                s.dot(x, y, mix(s.get(x, y).unwrap(), WATER_DK, 0.6));
            }
        }
    }
    lapping(&mut s, 47.0, 45.0, 45.0, 972);
    s
}

fn lifeguard() -> Sheet {
    let mut s = Sheet::new(60, 88);
    const PAINT: Rgb = [232, 228, 214];
    shade(&mut s, 32.0, 83.0, 24.0, 3.0, [176, 152, 108]);
    for (a, b) in [((19.0f32, 34.0f32), (17.0f32, 78.0f32)), ((41.0, 34.0), (43.0, 78.0))] {
        s.part(|l| l.limb(&[v(a.0, a.1), v(b.0, b.1)], 1.4, 1.4, lift(PAINT, -44)));
    }
    for (a, b) in [((16.0f32, 34.0f32), (9.0f32, 84.0f32)), ((44.0, 34.0), (51.0, 84.0))] {
        s.part(|l| l.limb(&[v(a.0, a.1), v(b.0, b.1)], 1.9, 1.9, PAINT));
    }
    for (k, y) in [46.0f32, 56.0, 66.0, 76.0].into_iter().enumerate() {
        let out = (y - 34.0) * 0.14;
        if k != 2 {
            s.part(|l| l.limb(&[v(16.0 - out, y), v(44.0 + out, y)], 1.2, 1.2, PAINT));
        }
    }
    s.part(|l| rect(l, 16, 14, 28, 18, PAINT));
    for y in [18, 23, 28] {
        rect(&mut s, 17, y, 26, 1, [186, 180, 164]);
    }
    s.part(|l| rect(l, 12, 32, 36, 5, PAINT));
    // What's left of the awning.
    s.part(|l| {
        for x in 0..46 {
            let long = 8 + if hash(x / 4, 1, 973) < 0.4 { -3 } else { 0 } + (x % 6 < 3) as i32;
            rect(l, 7 + x, 4 + (x as f32 * 0.07) as i32, 1, long, if (x / 6) % 2 == 0 { [206, 84, 70] } else { CREAM });
        }
    });
    for y in 14..84 {
        for x in 5..56 {
            if fbm(x as f32 * 0.2, y as f32 * 0.14, 974) > 0.64 && s.get(x, y) == Some(PAINT) {
                s.dot(x, y, GREY_WOOD);
            }
        }
    }
    ring(&mut s, 50.0, 51.0, 8.0, 5.0, |_| OUTLINE);
    ring(&mut s, 50.0, 51.0, 7.0, 3.2, |a| if (a / TAU * 8.0).rem_euclid(2.0) < 1.0 { [206, 74, 62] } else { WHITE });
    s
}

fn life_ring() -> Sheet {
    let mut s = Sheet::new(30, 54);
    shade(&mut s, 17.0, 50.0, 8.0, 2.0, [176, 152, 108]);
    s.part(|l| l.limb(&[v(15.0, 50.0), v(15.0, 4.0)], 2.0, 1.8, [226, 222, 208]));
    s.part(|l| rect(l, 5, 6, 20, 20, [92, 128, 156]));
    ring(&mut s, 15.0, 16.0, 9.0, 5.4, |_| OUTLINE);
    ring(&mut s, 15.0, 16.0, 8.0, 3.4, |a| if (a / TAU * 8.0).rem_euclid(2.0) < 1.0 { [206, 74, 62] } else { WHITE });
    line(&mut s, v(8.0, 24.0), v(11.0, 40.0), ROPE);
    line(&mut s, v(11.0, 40.0), v(20.0, 34.0), ROPE);
    weeds(&mut s, 9, 24, 52, 6.0, 975);
    s
}

fn float() -> Sheet {
    let mut s = Sheet::new(20, 13);
    s.part(|l| l.limb(&[v(5.0, 5.0), v(14.0, 5.0)], 3.4, 3.4, WHITE));
    for x in 7..13 {
        for y in 2..9 {
            if s.get(x, y).is_some_and(|c| c != OUTLINE) {
                s.dot(x, y, if y < 4 { [226, 96, 80] } else { [196, 66, 56] });
            }
        }
    }
    lapping(&mut s, 9.5, 8.0, 9.0, 976);
    s
}

fn towel(k: u8) -> Sheet {
    let mut s = Sheet::new(44, 26);
    let two: (Rgb, Rgb) = [([206, 84, 70], CREAM), ([92, 150, 166], [236, 200, 112]), ([128, 108, 156], CREAM)][k as usize % 3];
    s.part(|l| {
        for y in 4..20 {
            let x0 = 4 + (20 - y) / 3;
            for x in 0..28 {
                if !(x > 23 && y < 8) {
                    l.dot(x0 + x, y, if (x / 4) % 2 == 0 { two.0 } else { two.1 });
                }
            }
        }
    });
    // Sand blown over one corner of it.
    for y in 4..22 {
        for x in 2..20 {
            if fbm(x as f32 * 0.2, y as f32 * 0.25, 977 + k as u32) + (20 - x) as f32 * 0.012 + (y - 12) as f32 * 0.02 > 0.68 {
                s.dot(x, y, [222, 204, 160]);
            }
        }
    }
    if k == 1 {
        s.part(|l| rect(l, 14, 9, 4, 2, VOID));
        s.part(|l| rect(l, 20, 9, 4, 2, VOID));
        rect(&mut s, 18, 9, 2, 1, VOID);
    }
    if k == 2 {
        s.part(|l| poly(l, &[v(33.0, 10.0), v(43.0, 10.0), v(41.0, 21.0), v(35.0, 21.0)], |_, _| [206, 74, 62]));
        rect(&mut s, 34, 11, 8, 1, [236, 134, 104]);
        s.part(|l| l.limb(&[v(30.0, 22.0), v(24.0, 13.0)], 0.8, 0.8, MUSTARD));
    }
    s
}

fn target(k: u8) -> Sheet {
    let mut s = Sheet::new(54, 62);
    shade(&mut s, 28.0, 57.0, 20.0, 2.8, SHADOW);
    let (cx, cy) = if k == 2 { (27.0f32, 38.0f32) } else { (27.0, 26.0) };
    for x in [9.0f32, 45.0] {
        s.part(|l| l.limb(&[v(27.0, 4.0), v(x, 57.0)], 1.7, 1.7, WOOD_DK));
    }
    s.part(|l| l.blob(cx, cy, 18.5, 18.5, [212, 182, 116]));
    for (r, c) in [(16.0f32, CREAM), (13.0, [72, 70, 78]), (10.0, [88, 132, 176]), (7.0, [206, 80, 68]), (4.0, YELLOW)] {
        s.blob(cx, cy, r, r, c);
    }
    for y in 0..60 {
        for x in 0..54 {
            let faded = fbm(x as f32 * 0.17, y as f32 * 0.17, 980 + k as u32) > 0.62;
            if faded && v(x as f32 - cx, y as f32 - cy).length() < 17.0 {
                s.dot(x, y, [212, 182, 116]);
            }
        }
    }
    let mut arrow = |x: f32, y: f32| {
        line(&mut s, v(x, y), v(x - 6.0, y + 9.0), [92, 66, 48]);
        line(&mut s, v(x + 1.0, y), v(x - 5.0, y + 9.0), PINE);
        rect(&mut s, x as i32 - 8, y as i32 + 8, 3, 3, [206, 80, 68]);
        s.dot(x as i32 - 6, y as i32 + 10, WHITE);
    };
    match k {
        0 => {
            arrow(cx + 9.0, cy - 6.0);
            arrow(cx - 4.0, cy + 6.0);
        }
        // A bull's-eye, and nobody to say so.
        1 => arrow(cx, cy),
        _ => arrow(cx + 12.0, cy + 2.0),
    }
    ivy(&mut s, 10, 44, if k == 2 { 24 } else { 10 }, 15.0, 984 + k as u32);
    weeds(&mut s, 6, 50, 60, 11.0, 988 + k as u32);
    s
}

fn bow_rack() -> Sheet {
    let mut s = Sheet::new(70, 48);
    shade(&mut s, 36.0, 44.0, 30.0, 2.6, SHADOW);
    for x in [7.0f32, 61.0] {
        s.part(|l| l.limb(&[v(x, 44.0), v(x, 8.0)], 2.0, 1.8, BARK));
    }
    s.part(|l| l.limb(&[v(4.0, 12.0), v(64.0, 12.0)], 1.7, 1.7, BARK));
    for (k, c) in [(0, [196, 74, 60]), (1, [84, 122, 168]), (3, [72, 122, 92])] {
        let x = 16.0 + k as f32 * 11.0;
        s.part(|l| l.limb(&[v(x, 10.0), v(x + 6.0, 17.0), v(x + 5.0, 25.0), v(x + 6.0, 33.0), v(x, 40.0)], 1.0, 1.0, c));
        line(&mut s, v(x, 10.0), v(x, 40.0), CREAM);
    }
    s.part(|l| l.limb(&[v(37.0, 20.0), v(39.0, 36.0)], 3.4, 2.8, [128, 88, 60]));
    for k in 0..4 {
        line(&mut s, v(35.0 + k as f32 * 1.6, 18.0), v(33.0 + k as f32 * 2.0, 10.0), PINE);
        rect(&mut s, 32 + k * 2, 8, 2, 3, [[206, 80, 68], WHITE, MUSTARD, [206, 80, 68]][k as usize]);
    }
    moss(&mut s, 2.0, 0.5, 992);
    weeds(&mut s, 4, 66, 46, 9.0, 993);
    s
}

fn privy(k: u8) -> Sheet {
    let mut s = Sheet::new(62, 84);
    s.part(|l| rect(l, 12, 22, 34, 57, [146, 108, 76]));
    for x in (18..46).step_by(6) {
        rect(&mut s, x, 23, 1, 55, [108, 78, 56]);
    }
    s.part(|l| poly(l, &[v(6.0, 20.0), v(52.0, 11.0), v(52.0, 17.0), v(6.0, 26.0)], |x, _| if x % 7 == 0 { [70, 92, 66] } else { [92, 116, 78] }));
    moss(&mut s, 4.0, 0.7, 994 + k as u32);
    let door = if k == 0 { [178, 134, 92] } else { VOID };
    s.part(|l| rect(l, 19, 30, 20, 48, door));
    if k == 0 {
        for x in [25, 32] {
            rect(&mut s, x, 31, 1, 46, [138, 100, 68]);
        }
        // The moon in the door.
        s.blob(29.0, 38.0, 4.4, 4.4, VOID);
        s.blob(31.0, 37.4, 3.6, 3.8, [178, 134, 92]);
        rect(&mut s, 36, 54, 2, 3, IRON);
        // Paper, streaming out from under it.
        for x in 0..18 {
            rect(&mut s, 30 + x, 77 + ((x as f32 * 0.6).sin() * 1.6) as i32, 1, 3, WHITE);
        }
    } else {
        // Off its latch, and somebody at home.
        s.part(|l| poly(l, &[v(39.0, 30.0), v(50.0, 34.0), v(50.0, 82.0), v(39.0, 78.0)], |_, _| [168, 124, 84]));
        s.blob(45.0, 43.0, 2.8, 4.0, VOID);
        s.blob(46.0, 42.6, 2.2, 3.4, [168, 124, 84]);
        for x in [26, 31] {
            rect(&mut s, x, 48, 2, 2, YELLOW);
        }
    }
    let mut s = if k == 0 { s } else { leaning(&s, 0.09) };
    climber(&mut s, 12.0, 79, 34, 996 + k as u32);
    weeds(&mut s, 8, 54, 82, 10.0, 998);
    s
}

/// The washing, `frame` of 4.
pub(crate) fn washing(frame: usize) -> Sheet {
    let mut s = Sheet::new(142, 62);
    for x in [8.0f32, 134.0] {
        shade(&mut s, x + 2.0, 58.0, 7.0, 2.0, SHADOW);
        s.part(|l| l.limb(&[v(x, 58.0), v(x, 5.0)], 1.9, 1.7, BARK));
    }
    let sag = |x: f32| 9.0 + 6.0 * (1.0 - ((x - 71.0) / 63.0).powi(2));
    for x in 9..134 {
        s.dot(x, sag(x as f32) as i32, ROPE);
    }
    let mut hang = |x: i32, rows: &[(i32, i32)], c: &dyn Fn(i32, i32) -> Rgb| {
        let blow = (frame as f32 * FRAC_PI_2 + x as f32 * 0.21).sin();
        s.part(|l| {
            for (y, &(from, to)) in rows.iter().enumerate() {
                let over = (blow * y as f32 * 0.16).round() as i32;
                for k in from..to {
                    l.dot(x + k + over, sag((x + 4) as f32) as i32 + y as i32, c(k, y as i32));
                }
            }
        });
        rect(&mut s, x + 1, sag((x + 1) as f32) as i32 - 1, 1, 3, CREAM);
    };
    let sock = [(0, 5), (0, 5), (0, 5), (0, 5), (0, 5), (0, 5), (0, 5), (0, 8), (0, 9), (1, 9), (2, 8)];
    let stripes = |a: Rgb, b: Rgb| move |_: i32, y: i32| if (y / 2) % 2 == 0 { a } else { b };
    for (x, a, b) in [(14, RED, CREAM), (25, [92, 150, 166], CREAM), (92, MUSTARD, [128, 92, 60]), (103, [128, 108, 156], CREAM), (118, RED, CREAM)] {
        hang(x, &sock, &stripes(a, b));
    }
    // A camp shirt, a towel, a pair of shorts.
    let shirt: Vec<(i32, i32)> = (0..20).map(|y| if y < 7 { (-3, 17) } else { (0, 14) }).collect();
    hang(39, &shirt, &|k, y| if (5..9).contains(&k) && (6..11).contains(&y) { CREAM } else { GREEN });
    hang(60, &vec![(0, 13); 25], &|_, y| if (y / 3) % 2 == 0 { [214, 116, 96] } else { CREAM });
    let shorts: Vec<(i32, i32)> = (0..13).map(|_| (0, 13)).collect();
    hang(76, &shorts, &|k, y| if y > 5 && k == 6 { VOID } else { BLUE });
    climber(&mut s, 8.0, 58, 24, 1000);
    weeds(&mut s, 2, 16, 60, 8.0, 1001);
    weeds(&mut s, 128, 140, 60, 8.0, 1002);
    s
}

fn tent(k: u8) -> Sheet {
    let mut s = Sheet::new(102, 66);
    shade(&mut s, 52.0, 60.0, 46.0, 3.8, SHADOW);
    match k {
        0 => {
            // Still up, in the colours of a sunset, and one side of it let go.
            const CLOTH: Rgb = [214, 130, 70];
            s.part(|l| {
                poly(l, &[v(32.0, 8.0), v(80.0, 13.0), v(94.0, 58.0), v(52.0, 60.0)], |x, y| {
                    let fold = fbm(x as f32 * 0.12, y as f32 * 0.06, 1003);
                    lift(CLOTH, -34 + if fold > 0.58 { 18 } else if fold < 0.4 { -16 } else { 0 })
                })
            });
            s.part(|l| poly(l, &[v(32.0, 8.0), v(52.0, 60.0), v(10.0, 60.0)], |x, y| if (x + y) % 23 == 0 { lift(CLOTH, -12) } else { CLOTH }));
            s.part(|l| poly(l, &[v(32.0, 18.0), v(43.0, 60.0), v(22.0, 60.0)], |_, _| VOID));
            s.part(|l| poly(l, &[v(32.0, 18.0), v(24.0, 60.0), v(15.0, 57.0)], |_, _| lift(CLOTH, 22)));
            s.part(|l| rect(l, 66, 30, 9, 8, [92, 130, 160]));
            for i in 0..4 {
                s.dot(66 + i * 3, 29, CREAM);
                s.dot(66 + i * 3, 38, CREAM);
            }
            line(&mut s, v(32.0, 8.0), v(3.0, 58.0), ROPE);
            line(&mut s, v(80.0, 13.0), v(100.0, 56.0), ROPE);
        }
        1 => {
            // Down, over whatever was in it.
            const CLOTH: Rgb = [94, 134, 160];
            s.part(|l| l.limb(&[v(44.0, 56.0), v(36.0, 14.0)], 1.4, 1.2, PINE));
            s.part(|l| {
                poly(l, &[v(6.0, 60.0), v(14.0, 48.0), v(28.0, 42.0), v(38.0, 26.0), v(48.0, 38.0), v(62.0, 40.0), v(74.0, 47.0), v(88.0, 50.0), v(96.0, 60.0)], |x, y| {
                    let fold = fbm(x as f32 * 0.16 + y as f32 * 0.05, y as f32 * 0.09, 1004);
                    lift(CLOTH, if fold > 0.6 { 24 } else if fold < 0.42 { -30 } else { 0 })
                })
            });
            line(&mut s, v(38.0, 27.0), v(34.0, 58.0), lift(CLOTH, -44));
            line(&mut s, v(39.0, 27.0), v(58.0, 58.0), lift(CLOTH, -44));
            moss(&mut s, 4.0, 0.5, 1005);
        }
        _ => {
            // A little green dome, split down one seam.
            const CLOTH: Rgb = [104, 150, 108];
            s.part(|l| {
                for y in 14..61 {
                    let up = (60 - y) as f32 / 47.0;
                    let half = 38.0 * (1.0 - up * up).max(0.0).sqrt();
                    for x in (50.0 - half) as i32..(50.0 + half) as i32 {
                        let seam = ((x as f32 - 50.0) / half.max(1.0) * 3.0).abs().fract() < 0.1;
                        l.dot(x, y, if seam { lift(CLOTH, -34) } else if x < 40 { lift(CLOTH, 14) } else { CLOTH });
                    }
                }
            });
            s.part(|l| poly(l, &[v(40.0, 28.0), v(52.0, 60.0), v(26.0, 60.0)], |_, _| VOID));
            line(&mut s, v(40.0, 28.0), v(37.0, 60.0), CREAM);
            s.part(|l| poly(l, &[v(66.0, 24.0), v(76.0, 40.0), v(69.0, 44.0)], |_, _| VOID));
            s.part(|l| poly(l, &[v(76.0, 40.0), v(84.0, 46.0), v(72.0, 50.0)], |_, _| lift(CLOTH, 22)));
            moss(&mut s, 3.0, 0.5, 1006);
        }
    }
    weeds(&mut s, 6, 98, 63, 10.0, 1007 + k as u32);
    s
}

fn ropes() -> Sheet {
    let mut s = Sheet::new(250, 156);
    let (a, b) = (46.0f32, 204.0f32);
    for x in [a, b] {
        shade(&mut s, x + 4.0, 150.0, 22.0, 3.6, SHADOW);
        s.part(|l| {
            l.limb(&[v(x, 150.0), v(x, 12.0)], 7.4, 3.4, [130, 86, 64]);
            for out in [-11.0f32, 11.0] {
                l.limb(&[v(x, 140.0), v(x + out, 152.0)], 5.0, 2.0, [130, 86, 64]);
            }
        });
        barky(&mut s, x as i32 - 8, x as i32 + 8, 14, 150, 1010);
        const TONES: [Rgb; 4] = [[26, 58, 42], [40, 80, 50], [62, 108, 58], [98, 142, 74]];
        for (y, w) in [(50.0f32, 27.0f32), (36.0, 23.0), (22.0, 18.0), (10.0, 11.0)] {
            foliage(&mut s, &[(x - w * 0.5, y + 1.0, w * 0.62, 6.0), (x + w * 0.5, y + 1.0, w * 0.62, 6.0), (x, y - 3.0, w * 0.6, 6.4)], TONES, 1011 + y as u32 + x as u32);
        }
    }
    // The bridge between: hand ropes, and the boards that are left.
    let deck = |x: f32| 84.0 + 13.0 * (1.0 - ((x - 125.0) / 62.0).powi(2)).max(0.0);
    for x in 62..190 {
        let y = deck(x as f32);
        s.dot(x, y as i32 - 20, ROPE);
        s.dot(x, y as i32 - 19, lift(ROPE, -50));
        s.dot(x, y as i32, ROPE);
        if x % 13 == 0 {
            line(&mut s, v(x as f32, y - 19.0), v(x as f32, y), lift(ROPE, -30));
        }
    }
    for k in 0..15 {
        let x = 65 + k * 8;
        if ![4, 5, 9].contains(&k) {
            s.part(|l| rect(l, x, deck(x as f32 + 3.0) as i32, 6, 4, WOOD));
        } else if k == 5 {
            s.part(|l| rect(l, x, deck(x as f32) as i32 + 2, 3, 9, WOOD));
        }
    }
    for x in [a, b] {
        s.part(|l| rect(l, x as i32 - 18, 82, 36, 6, PINE));
        for k in (0..36).step_by(6) {
            rect(&mut s, x as i32 - 18 + k, 83, 1, 4, WOOD_DK);
        }
        s.part(|l| l.limb(&[v(x - 15.0, 98.0), v(x, 90.0)], 1.4, 1.4, WOOD_DK));
        s.part(|l| l.limb(&[v(x + 15.0, 98.0), v(x, 90.0)], 1.4, 1.4, WOOD_DK));
    }
    // The net up to it.
    for k in 0..7 {
        let t = k as f32 / 6.0;
        line(&mut s, v(29.0 + t * 4.0, 88.0), v(2.0 + t * 34.0, 150.0), ROPE);
    }
    for k in 1..9 {
        let y = 88.0 + k as f32 * 7.2;
        let t = (y - 88.0) / 62.0;
        line(&mut s, v(29.0 - t * 27.0, y), v(33.0 + t * 3.0, y + 1.0), lift(ROPE, -24));
    }
    // Rungs up the other tree, and a knotted rope to come down by.
    for y in (94..146).step_by(9) {
        s.part(|l| rect(l, b as i32 - 8, y, 16, 3, PINE));
    }
    line(&mut s, v(228.0, 40.0), v(230.0, 134.0), ROPE);
    line(&mut s, v(229.0, 40.0), v(231.0, 134.0), lift(ROPE, -40));
    for y in [96.0f32, 114.0, 134.0] {
        s.part(|l| l.blob(230.5, y, 2.4, 2.4, ROPE));
    }
    // Little flags along the top rope.
    for (k, x) in (70..186).step_by(12).enumerate() {
        let y = deck(x as f32) as i32 - 19;
        let c = [RED, MUSTARD, BLUE, CREAM, GREEN][k % 5];
        for d in 0..5 {
            rect(&mut s, x + d / 2, y + d, 6 - d, 1, c);
        }
    }
    s.part(|l| rect(l, 62, 128, 40, 13, [142, 102, 70]));
    words(&mut s, 82, 132, "HOLD ON", CREAM, 1);
    s.part(|l| rect(l, 80, 141, 3, 9, WOOD_DK));
    ivy(&mut s, 30, 64, 88, 14.0, 1012);
    weeds(&mut s, 26, 68, 152, 11.0, 1013);
    weeds(&mut s, 186, 226, 152, 11.0, 1014);
    s
}

fn bicycle() -> Sheet {
    let mut s = Sheet::new(54, 40);
    shade(&mut s, 28.0, 36.0, 22.0, 2.0, SHADOW);
    for x in [12.0f32, 41.0] {
        ring(&mut s, x, 27.0, 9.4, 2.2, |_| [58, 56, 62]);
        for k in 0..4 {
            let a = k as f32 * 0.785;
            line(&mut s, v(x - a.cos() * 7.0, 27.0 - a.sin() * 7.0), v(x + a.cos() * 7.0, 27.0 + a.sin() * 7.0), GREY_DK);
        }
        rect(&mut s, x as i32 - 1, 26, 2, 2, RUST);
    }
    let paint: Rgb = [92, 150, 166];
    for (a, b) in [((12.0, 27.0), (20.0, 13.0)), ((20.0, 13.0), (35.0, 13.0)), ((24.0, 28.0), (35.0, 13.0)), ((20.0, 13.0), (24.0, 28.0)), ((12.0, 27.0), (24.0, 28.0)), ((41.0, 27.0), (35.0, 9.0))] {
        s.part(|l| l.limb(&[v(a.0, a.1), v(b.0, b.1)], 1.0, 1.0, paint));
    }
    s.part(|l| rect(l, 15, 10, 9, 3, [92, 62, 48]));
    s.part(|l| l.limb(&[v(35.0, 8.0), v(31.0, 5.0)], 0.9, 0.9, TIN));
    // Daisies in the basket.
    s.part(|l| rect(l, 38, 9, 11, 9, ROPE));
    for (x, y) in [(39, 6), (43, 4), (47, 6), (41, 8), (46, 8)] {
        rect(&mut s, x - 1, y, 3, 1, WHITE);
        rect(&mut s, x, y - 1, 1, 3, WHITE);
        s.dot(x, y, YELLOW);
    }
    climber(&mut s, 24.0, 36, 14, 1015);
    weeds(&mut s, 4, 50, 38, 9.0, 1016);
    s
}

fn woodpile() -> Sheet {
    let mut s = Sheet::new(76, 42);
    shade(&mut s, 38.0, 38.0, 34.0, 2.8, SHADOW);
    for (row, n) in [(0, 5), (1, 4), (2, 3)] {
        for k in 0..n {
            let (x, y) = (8.0 + row as f32 * 4.4 + k as f32 * 8.8, 33.0 - row as f32 * 7.8);
            s.part(|l| l.blob(x, y, 4.4, 4.4, BARK));
            s.blob(x, y, 3.2, 3.2, PINE);
            s.blob(x, y, 1.2, 1.2, [150, 110, 74]);
        }
    }
    s.part(|l| {
        rect(l, 53, 25, 16, 12, BARK);
        l.blob(61.0, 25.0, 8.0, 3.2, PINE);
    });
    s.part(|l| l.limb(&[v(61.0, 24.0), v(70.0, 6.0)], 1.2, 1.2, WOOD));
    s.part(|l| poly(l, &[v(56.0, 17.0), v(66.0, 19.0), v(64.0, 26.0), v(57.0, 24.0)], |_, _| TIN));
    moss(&mut s, 2.4, 0.55, 1017);
    weeds(&mut s, 4, 72, 40, 7.0, 1018);
    s
}

fn fallen_tree() -> Sheet {
    let mut s = Sheet::new(196, 74);
    shade(&mut s, 104.0, 64.0, 86.0, 5.0, SHADOW);
    const WOODY: Rgb = [122, 88, 68];
    for (a, b) in [((92.0, 48.0), (112.0, 18.0)), ((128.0, 50.0), (150.0, 26.0)), ((150.0, 54.0), (186.0, 40.0))] {
        s.part(|l| l.limb(&[v(a.0, a.1), v((a.0 + b.0) * 0.5 - 2.0, (a.1 + b.1) * 0.5), v(b.0, b.1)], 2.6, 0.9, WOODY));
    }
    s.part(|l| l.limb(&[v(26.0, 46.0), v(100.0, 52.0), v(186.0, 57.0)], 14.0, 4.0, WOODY));
    for y in 34..66 {
        for x in 24..190i32 {
            if hash(x.div_euclid(6), y, 1019) < 0.18 && s.get(x, y).is_some_and(|c| c != OUTLINE) {
                s.dot(x, y, lift(s.get(x, y).unwrap(), if hash(x.div_euclid(6), y, 1020) < 0.6 { -24 } else { 16 }));
            }
        }
    }
    moss(&mut s, 7.0, 0.86, 1021);
    // The plate of roots it tore up with it.
    for k in 0..11 {
        let a = 1.6 + k as f32 / 10.0 * 3.1;
        let far = 22.0 + hash(k, 1, 1022) * 9.0;
        s.part(|l| l.limb(&[v(22.0, 42.0), v(22.0 + a.cos() * far * 0.6, 42.0 - a.sin() * far * 0.7), v(20.0 + a.cos() * far * 0.8, 42.0 - a.sin() * far)], 2.6, 0.7, BARK_DK));
    }
    s.part(|l| l.blob(21.0, 43.0, 11.0, 21.0, [104, 78, 58]));
    for k in 0..30 {
        let (x, y) = (12 + (hash(k, 2, 1022) * 18.0) as i32, 24 + (hash(k, 3, 1022) * 38.0) as i32);
        if s.get(x, y).is_some_and(|c| c != OUTLINE) {
            rect(&mut s, x, y, 2, 1, if k % 3 == 0 { [146, 118, 90] } else { [76, 56, 44] });
        }
    }
    // Brackets growing out of the side, and ferns along the top.
    for (x, y) in [(64, 58), (72, 60), (69, 55), (118, 60), (125, 58)] {
        s.part(|l| rect(l, x, y, 7, 2, ORANGE));
        rect(&mut s, x + 1, y + 1, 5, 1, CREAM);
    }
    for (k, x) in [48.0f32, 84.0, 132.0].into_iter().enumerate() {
        tuft(&mut s, x, 40.0 + k as f32 * 4.0, 11, 10.0, 13.0, &LEAF, 1023 + k as u32);
    }
    weeds(&mut s, 8, 188, 69, 10.0, 1026);
    s
}

fn turtle_log() -> Sheet {
    let mut s = Sheet::new(116, 32);
    s.part(|l| {
        l.limb(&[v(8.0, 17.0), v(60.0, 15.0), v(106.0, 19.0)], 6.0, 3.4, [126, 98, 78]);
        l.limb(&[v(78.0, 14.0), v(88.0, 4.0)], 2.0, 0.9, [126, 98, 78]);
    });
    barky(&mut s, 8, 108, 8, 24, 1027);
    s.part(|l| l.blob(7.0, 17.0, 2.8, 5.4, PINE));
    moss(&mut s, 2.4, 0.5, 1028);
    for y in 18..28 {
        for x in 0..116 {
            if s.get(x, y).is_some() {
                s.dot(x, y, mix(s.get(x, y).unwrap(), WATER_DK, 0.5 + (y - 18) as f32 * 0.05));
            }
        }
    }
    lapping(&mut s, 57.0, 19.0, 54.0, 1029);
    s
}

fn fort() -> Sheet {
    let mut s = Sheet::new(132, 116);
    shade(&mut s, 68.0, 109.0, 56.0, 5.0, SHADOW);
    // A stump as wide as a door is tall, and a lean-to of branches built against it.
    s.part(|l| {
        l.limb(&[v(68.0, 104.0), v(68.0, 26.0)], 21.0, 17.0, [124, 82, 62]);
    });
    for x in 48..90 {
        // Its top, broken off in splinters.
        let top = 8 + (hash(x / 3, 1, 1030) * 13.0) as i32;
        for y in 0..top {
            if s.get(x, y).is_some() {
                rect(&mut s, x, y, 1, 1, VOID);
            }
        }
    }
    barky(&mut s, 46, 92, 10, 104, 1031);
    moss(&mut s, 5.0, 0.7, 1032);
    for (k, (x, y)) in [(16.0f32, 60.0f32), (24.0, 48.0), (34.0, 40.0), (44.0, 34.0), (92.0, 34.0), (102.0, 40.0), (112.0, 48.0), (120.0, 60.0)].into_iter().enumerate() {
        let to = v(if x < 68.0 { 62.0 } else { 74.0 }, 30.0 + (k % 3) as f32 * 4.0);
        let foot = v(x, 104.0 + (k % 2) as f32 * 3.0);
        let _ = y;
        s.part(|l| l.limb(&[foot, foot.lerp(to, 0.5) + v(if x < 68.0 { -2.0 } else { 2.0 }, 0.0), to], 2.8, 1.8, lift(BARK, (hash(k as i32, 1, 1033) * 40.0) as i16 - 14)));
    }
    for (y, half) in [(92.0f32, 48.0f32), (78.0, 38.0), (64.0, 29.0), (51.0, 20.0)] {
        s.part(|l| l.limb(&[v(68.0 - half, y + 1.0), v(68.0, y - 1.5), v(68.0 + half, y + 1.0)], 1.5, 1.5, WOOD));
    }
    foliage(&mut s, &[(34.0, 66.0, 13.0, 8.0), (26.0, 84.0, 14.0, 8.0), (103.0, 68.0, 13.0, 8.0), (112.0, 86.0, 13.0, 8.0), (68.0, 36.0, 20.0, 7.0)], LEAF, 1034);
    // The way in, with a light on inside and a blanket to pull across.
    s.part(|l| {
        poly(l, &[v(68.0, 54.0), v(86.0, 108.0), v(50.0, 108.0)], |x, y| {
            let d = v((x - 68) as f32, (y - 92) as f32 * 0.8).length();
            if d < 7.0 { [255, 220, 128] } else if d < 12.0 { [226, 150, 72] } else if d < 18.0 { [140, 82, 52] } else { [52, 34, 34] }
        })
    });
    s.part(|l| rect(l, 65, 88, 7, 10, [255, 240, 178]));
    rect(&mut s, 64, 86, 9, 2, IRON);
    rect(&mut s, 64, 98, 9, 2, IRON);
    s.part(|l| {
        poly(l, &[v(68.0, 53.0), v(86.0, 108.0), v(76.0, 109.0), v(72.0, 78.0)], |x, y| if (x / 3 + y / 3) % 2 == 0 { [92, 130, 160] } else { CREAM })
    });
    // KEEP OUT.
    s.part(|l| {
        for x in 0..41 {
            rect(l, 3 + x, 66 + x / 14, 1, 29, [222, 206, 168]);
        }
    });
    letters(&mut s, 8, 70, "KEEP", 2, |i| (0, i as i32 / 2 + 1, RED));
    letters(&mut s, 11, 82, "OUT", 2, |i| (0, i as i32 / 2 + 2, RED));
    s.part(|l| rect(l, 21, 96, 3, 12, WOOD_DK));
    // Cans on a string, for anyone who tries.
    for x in 44..124 {
        s.dot(x, (72.0 + 9.0 * (1.0 - ((x - 84) as f32 / 40.0).powi(2))) as i32, CREAM);
    }
    for x in [54, 92, 106, 116] {
        let y = (72.0 + 9.0 * (1.0 - ((x - 84) as f32 / 40.0).powi(2))) as i32;
        s.part(|l| rect(l, x, y + 1, 5, 7, TIN));
        rect(&mut s, x, y + 3, 5, 2, if x % 4 == 2 { RED } else { MUSTARD });
    }
    // The flag, on a stick at the top.
    s.part(|l| l.limb(&[v(60.0, 24.0), v(56.0, 2.0)], 1.0, 0.8, PINE));
    s.part(|l| poly(l, &[v(56.0, 2.0), v(38.0, 7.0), v(57.0, 13.0)], |_, _| RED));
    weeds(&mut s, 10, 126, 112, 11.0, 1035);
    s
}

fn long_grass(k: u8) -> Sheet {
    let mut s = Sheet::new(32, 28);
    shade(&mut s, 16.0, 25.0, 8.0, 1.6, SHADOW);
    tuft(&mut s, 15.0, 25.5, 20 + k as i32 * 5, 12.0, 20.0, &GRASS, 1040 + k as u32);
    for i in 0..2 + k as i32 {
        let x = 6.0 + hash(i, k as i32, 1041) * 19.0;
        line(&mut s, v(15.0, 22.0), v(x, 8.0), [158, 164, 96]);
        line(&mut s, v(x, 8.0), v(x + 1.0, 2.0), [214, 198, 136]);
        line(&mut s, v(x + 1.0, 7.0), v(x + 2.0, 3.0), [232, 214, 156]);
    }
    s
}

fn daisies(k: u8) -> Sheet {
    let mut s = Sheet::new(34, 22);
    tuft(&mut s, 11.0, 19.5, 7, 8.0, 9.0, &GRASS, 1045 + k as u32);
    tuft(&mut s, 22.0, 20.0, 7, 8.0, 9.0, &GRASS, 1050 + k as u32);
    for i in 0..7 {
        let (x, y) = (4 + (hash(i, k as i32, 1055) * 25.0) as i32, 5 + (hash(i, k as i32, 1056) * 9.0) as i32);
        rect(&mut s, x, y + 2, 1, 4, GRASS[0]);
        match (k + i as u8) % 3 {
            0 | 1 if k < 2 => {
                rect(&mut s, x - 1, y, 3, 1, WHITE);
                rect(&mut s, x, y - 1, 1, 3, WHITE);
                s.dot(x, y, YELLOW);
            }
            _ if k == 2 => {
                // Clover, and harebells.
                rect(&mut s, x - 1, y - 1, 3, 3, if i % 2 == 0 { [206, 128, 178] } else { [128, 138, 206] });
                s.dot(x, y - 1, if i % 2 == 0 { [238, 184, 214] } else { [176, 184, 236] });
            }
            _ => {
                rect(&mut s, x - 1, y, 3, 2, YELLOW);
                s.dot(x, y, [214, 150, 52]);
            }
        }
    }
    s
}

fn toadstools(k: u8) -> Sheet {
    let mut s = Sheet::new(30, 22);
    tuft(&mut s, 15.0, 20.0, 6, 10.0, 7.0, &GRASS, 1060 + k as u32);
    let caps: [(i32, i32, i32); 3] = [[(10, 19, 10), (20, 20, 7), (15, 21, 5)], [(18, 19, 11), (8, 20, 6), (25, 20, 5)], [(8, 19, 7), (17, 18, 9), (23, 21, 6)]][k as usize % 3];
    for (x, y, w) in caps {
        mushroom(&mut s, x, y, w, if k == 1 { [206, 126, 70] } else { [206, 62, 54] });
    }
    s
}

/// Lily pads, flat on the water.
fn lilies(k: u8) -> Sheet {
    let mut s = Sheet::new(48, 26);
    for (i, &(x, y, r)) in [[(13.0f32, 9.0f32, 9.0f32), (31.0, 8.0, 7.0), (25.0, 18.0, 9.4)], [(16.0, 14.0, 10.0), (35.0, 9.0, 8.0), (36.0, 20.0, 5.0)], [(11.0, 15.0, 7.0), (27.0, 9.0, 9.0), (36.0, 19.0, 8.0)]][k as usize % 3].iter().enumerate() {
        s.blob(x + 0.6, y + 1.2, r, r * 0.56, [32, 70, 72]);
        for py in (y - r) as i32..=(y + r) as i32 {
            for px in (x - r) as i32..=(x + r) as i32 {
                let (dx, dy) = ((px as f32 + 0.5 - x) / r, (py as f32 + 0.5 - y) / (r * 0.56));
                let (d, a) = (dx.hypot(dy), dy.atan2(dx));
                // A pad is a disc with a slice out of it.
                if d <= 1.0 && (a - (i as f32 * 1.9 - 2.0)).abs() > 0.24 {
                    let vein = ((a * 1.6).fract().abs() < 0.14) as i32 as f32;
                    s.dot(px, py, if d > 0.86 { [66, 112, 62] } else if vein > 0.0 { [118, 162, 84] } else { [92, 142, 74] });
                }
            }
        }
    }
    if k < 2 {
        let (x, y) = if k == 0 { (31, 6) } else { (15, 11) };
        let petal: Rgb = if k == 0 { [250, 244, 240] } else { [244, 178, 196] };
        for (dx, dy) in [(-3, 1), (-2, 0), (-1, 0), (0, -1), (1, 0), (2, 0), (3, 1), (-2, 1), (2, 1), (-1, 1), (1, 1), (-1, -2), (1, -2), (0, -2), (0, -3), (-2, -1), (2, -1), (-1, -1), (1, -1)] {
            s.dot(x + dx, y + dy, if (dx + dy) % 2 == 0 { petal } else { lift(petal, -20) });
        }
        rect(&mut s, x - 1, y, 3, 1, YELLOW);
    }
    s
}

/// Everything left behind, but for what moves by itself.
pub(crate) fn draw_left(what: Left) -> Sheet {
    match what {
        Left::Arch => arch(),
        Left::Bus => bus(),
        Left::Suitcases => suitcases(),
        Left::Flagpole => flagpole(0),
        Left::Signpost => signpost(),
        Left::Notices => notices(),
        Left::Bell => bell(),
        Left::Picnic(k) => picnic(k),
        Left::Swings => swings(),
        Left::Roundabout => roundabout(),
        Left::Tetherball => tetherball(),
        Left::TyreOak => tyre_oak(),
        Left::FireRing => fire_ring(),
        Left::LogSeat(k) => log_seat(k),
        Left::StoryChair => story_chair(),
        Left::Teddy => teddy(),
        Left::Lamp => lamp(),
        Left::CanoeRack => canoe_rack(),
        Left::Canoe(k) => beached(k),
        Left::SunkCanoe => sunk_canoe(),
        Left::AdriftCanoe => adrift(),
        Left::Raft => raft(),
        Left::LifeguardChair => lifeguard(),
        Left::LifeRing => life_ring(),
        Left::Float => float(),
        Left::Towel(k) => towel(k),
        Left::Target(k) => target(k),
        Left::BowRack => bow_rack(),
        Left::Privy(k) => privy(k),
        Left::WashingLine => washing(0),
        Left::Tent(k) => tent(k),
        Left::Ropes => ropes(),
        Left::Bicycle => bicycle(),
        Left::Woodpile => woodpile(),
        Left::FallenTree => fallen_tree(),
        Left::TurtleLog => turtle_log(),
        Left::Fort => fort(),
        Left::Fern(k) => draw_small_plant(CoastThing::Fern(k)),
        Left::Reeds(k) => draw_small_plant(CoastThing::Reeds(k)),
        Left::LongGrass(k) => long_grass(k),
        Left::Daisies(k) => daisies(k),
        Left::Toadstools(k) => toadstools(k),
        Left::Lilies(k) => lilies(k),
    }
}

// ---------------------------------------------------------------------------
// Who lives here now
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Local {
    /// Awake, asleep, looking the other way.
    Owl,
    /// Head in the leftovers, and caught at it.
    Raccoon,
    /// Up, and going under.
    Loon,
    Chick,
    /// Head out, head in.
    Turtle,
    /// Sitting, and in the air.
    Frog,
    Dragonfly,
    Butterfly(u8),
    /// Standing, shouting, looking for something.
    Crow,
    /// The red ball, four turns of it.
    Ball,
}

pub(crate) const LOCALS: [(Local, usize); 11] = [
    (Local::Owl, 3),
    (Local::Raccoon, 2),
    (Local::Loon, 2),
    (Local::Chick, 1),
    (Local::Turtle, 2),
    (Local::Frog, 2),
    (Local::Dragonfly, 2),
    (Local::Butterfly(0), 2),
    (Local::Butterfly(1), 2),
    (Local::Crow, 3),
    (Local::Ball, 4),
];

/// Every animal faces right, but the owl, which faces you.
pub(crate) fn draw_local(who: Local, frame: usize) -> Sheet {
    match who {
        Local::Owl => {
            let mut s = Sheet::new(24, 30);
            const FEATHER: Rgb = [146, 110, 78];
            s.part(|l| {
                l.limb(&[v(6.0, 6.0), v(5.0, 2.0)], 1.8, 0.8, FEATHER);
                l.limb(&[v(18.0, 6.0), v(19.0, 2.0)], 1.8, 0.8, FEATHER);
                l.blob(12.0, 17.0, 7.4, 9.4, FEATHER);
                l.blob(12.0, 9.0, 8.4, 6.6, FEATHER);
            });
            s.blob(12.0, 19.0, 4.8, 6.6, [214, 188, 148]);
            for (x, y) in [(10, 16), (14, 16), (12, 18), (9, 20), (15, 20), (11, 22), (14, 23)] {
                rect(&mut s, x, y, 1, 2, [130, 92, 62]);
            }
            let aside = (frame == 2) as i32 * 2;
            for x in [8.0f32, 16.0] {
                s.blob(x, 9.0, 3.6, 3.6, [232, 212, 176]);
                if frame == 1 {
                    rect(&mut s, x as i32 - 2, 9, 4, 1, VOID);
                } else {
                    s.blob(x, 9.0, 2.6, 2.6, YELLOW);
                    rect(&mut s, x as i32 - 1 + aside / 2, 8, 2, 2, VOID);
                }
            }
            rect(&mut s, 11, 11, 2, 3, [92, 74, 60]);
            for x in [8, 13] {
                rect(&mut s, x, 26, 3, 2, [214, 168, 84]);
            }
            s
        }
        Local::Raccoon => {
            let mut s = Sheet::new(44, 40);
            const FUR: Rgb = [138, 134, 130];
            shade(&mut s, 23.0, 36.0, 15.0, 2.4, SHADOW);
            s.part(|l| l.limb(&[v(12.0, 33.0), v(5.0, 29.0), v(3.5, 20.0)], 3.4, 2.4, FUR));
            for (x, y) in [(8.0f32, 32.0f32), (4.0, 27.0), (3.5, 21.0)] {
                s.blob(x, y, 2.4, 1.6, [56, 52, 52]);
            }
            s.part(|l| {
                l.blob(20.0, 27.0, 9.0, 8.8, FUR);
            });
            s.blob(22.0, 29.0, 5.4, 5.8, [186, 182, 174]);
            let down = if frame == 0 { 7.0 } else { 0.0 };
            let (hx, hy) = (24.0 + down * 0.4, 13.0 + down);
            s.part(|l| {
                l.blob(hx - 5.4, hy - 5.4, 2.6, 2.8, FUR);
                l.blob(hx + 5.4, hy - 5.4, 2.6, 2.8, FUR);
                l.blob(hx, hy, 8.0, 6.4, [164, 160, 154]);
            });
            for y in 0..4 {
                rect(&mut s, hx as i32 - 7, hy as i32 - 1 + y, 14, 1, if y < 3 { [44, 40, 42] } else { [206, 202, 194] });
            }
            rect(&mut s, hx as i32 - 1, hy as i32 - 4, 2, 5, [206, 202, 194]);
            for x in [-4, 3] {
                rect(&mut s, hx as i32 + x, hy as i32, 2, 2, WHITE);
                s.dot(hx as i32 + x + 1, hy as i32 + 1, VOID);
            }
            s.blob(hx, hy + 3.6, 3.0, 2.2, [226, 222, 212]);
            rect(&mut s, hx as i32 - 1, hy as i32 + 2, 2, 2, VOID);
            // Hands full.
            s.part(|l| l.limb(&[v(15.0, 25.0), v(21.0, 29.0)], 1.7, 1.5, [70, 66, 66]));
            s.part(|l| l.limb(&[v(28.0, 25.0), v(24.0, 29.0)], 1.7, 1.5, [70, 66, 66]));
            if frame == 1 {
                s.part(|l| l.limb(&[v(19.0, 26.0), v(27.0, 25.0)], 2.0, 2.0, [226, 184, 112]));
                rect(&mut s, 19, 25, 8, 1, [196, 74, 60]);
            }
            s.part(|l| l.blob(15.0, 35.5, 3.6, 1.8, [70, 66, 66]));
            s.part(|l| l.blob(26.0, 35.5, 3.6, 1.8, [70, 66, 66]));
            s
        }
        Local::Loon => {
            let mut s = Sheet::new(46, 24);
            const BLACK: Rgb = [36, 40, 50];
            if frame == 1 {
                // Only her tail to see.
                s.part(|l| l.limb(&[v(20.0, 19.0), v(14.0, 12.0)], 4.0, 1.4, BLACK));
                rect(&mut s, 17, 16, 2, 1, WHITE);
                lapping(&mut s, 20.0, 18.0, 13.0, 1070);
                return s;
            }
            s.part(|l| {
                l.limb(&[v(5.0, 14.0), v(16.0, 14.0), v(30.0, 14.0)], 1.6, 5.4, BLACK);
            });
            for y in 10..16 {
                for x in 8..29 {
                    if (x + y * 2) % 4 == 0 && s.get(x, y) == Some(BLACK) {
                        s.dot(x, y, WHITE);
                    }
                }
            }
            s.blob(32.0, 16.0, 3.4, 3.0, WHITE);
            s.part(|l| {
                l.limb(&[v(32.0, 13.0), v(35.0, 8.0)], 2.6, 2.2, BLACK);
                l.blob(36.0, 6.0, 3.6, 3.0, [34, 52, 50]);
            });
            rect(&mut s, 32, 10, 4, 1, WHITE);
            s.part(|l| l.limb(&[v(39.0, 6.4), v(45.0, 7.4)], 1.1, 0.6, [62, 64, 70]));
            rect(&mut s, 37, 5, 1, 1, [214, 56, 52]);
            lapping(&mut s, 21.0, 17.0, 20.0, 1071);
            s
        }
        Local::Chick => {
            let mut s = Sheet::new(17, 13);
            s.part(|l| {
                l.limb(&[v(4.0, 8.0), v(9.0, 7.6)], 2.0, 2.8, [106, 84, 72]);
                l.blob(12.0, 4.6, 2.4, 2.2, [106, 84, 72]);
            });
            s.dot(12, 4, VOID);
            rect(&mut s, 14, 5, 2, 1, VOID);
            lapping(&mut s, 8.0, 9.0, 7.0, 1072);
            s
        }
        Local::Turtle => {
            let mut s = Sheet::new(26, 16);
            const SHELL: Rgb = [86, 104, 62];
            if frame == 0 {
                s.part(|l| l.limb(&[v(18.0, 10.0), v(23.0, 6.0)], 1.7, 1.9, [124, 140, 78]));
                s.dot(24, 5, VOID);
                rect(&mut s, 20, 8, 2, 1, YELLOW);
                rect(&mut s, 22, 7, 1, 1, [214, 74, 56]);
            }
            for x in [6.0f32, 16.0] {
                s.part(|l| l.blob(x, 13.0, 2.6, 1.5, [124, 140, 78]));
            }
            s.part(|l| {
                for y in 0..9 {
                    let half = 9.0 * (1.0 - ((8 - y) as f32 / 9.0).powi(2)).sqrt();
                    rect(l, (11.0 - half) as i32, 4 + y, (half * 2.0) as i32, 1, if y > 6 { [206, 178, 88] } else { SHELL });
                }
            });
            for (x, y) in [(7, 7), (11, 5), (11, 9), (15, 7)] {
                rect(&mut s, x, y, 2, 2, [120, 138, 78]);
            }
            s
        }
        Local::Frog => {
            let mut s = Sheet::new(18, 14);
            const SKIN: Rgb = [104, 160, 72];
            if frame == 0 {
                s.part(|l| {
                    l.blob(8.0, 9.0, 5.0, 3.6, SKIN);
                    l.blob(11.0, 5.6, 3.4, 2.8, SKIN);
                });
                s.part(|l| l.blob(5.0, 11.0, 3.0, 1.8, [82, 132, 60]));
            } else {
                s.part(|l| l.limb(&[v(2.0, 12.0), v(6.0, 9.0), v(12.0, 5.0)], 1.0, 3.2, SKIN));
                s.part(|l| l.limb(&[v(13.0, 7.0), v(16.0, 9.0)], 0.9, 0.7, SKIN));
            }
            rect(&mut s, 12, 3, 2, 2, YELLOW);
            s.dot(13, 4, VOID);
            s
        }
        Local::Dragonfly => {
            let mut s = Sheet::new(18, 14);
            let up = if frame == 0 { -4.0 } else { 3.0 };
            for (x, k) in [(9.0f32, 0.0f32), (12.0, 1.0)] {
                line(&mut s, v(x, 7.0), v(x - 3.0 + k, 7.0 + up), [206, 232, 236]);
                line(&mut s, v(x, 7.0), v(x - 1.0 + k * 2.0, 7.0 + up * 0.9), [170, 208, 218]);
            }
            for x in 1..15 {
                s.dot(x, 7, if x % 3 == 0 { [36, 74, 128] } else { [70, 142, 206] });
            }
            rect(&mut s, 13, 6, 3, 3, [46, 100, 160]);
            s
        }
        Local::Butterfly(k) => {
            let mut s = Sheet::new(13, 11);
            let c: Rgb = if k == 0 { [238, 140, 56] } else { [246, 240, 214] };
            if frame == 0 {
                for side in [-1.0f32, 1.0] {
                    s.blob(6.5 + side * 3.0, 4.0, 2.8, 2.6, c);
                    s.blob(6.5 + side * 2.4, 7.6, 2.0, 1.8, lift(c, -26));
                }
                for (x, y) in [(1, 3), (11, 3), (2, 6), (10, 6)] {
                    s.dot(x, y, VOID);
                }
            } else {
                s.blob(5.0, 4.4, 1.4, 3.4, c);
                s.blob(7.6, 4.4, 1.2, 3.0, lift(c, -26));
            }
            rect(&mut s, 6, 3, 1, 6, VOID);
            s
        }
        Local::Crow => {
            let mut s = Sheet::new(30, 26);
            const INK: Rgb = [44, 46, 60];
            let (head, beak) = match frame {
                0 => (v(20.0, 7.0), v(27.0, 8.0)),
                1 => (v(21.0, 6.0), v(28.0, 4.0)),
                _ => (v(22.0, 16.0), v(27.0, 21.0)),
            };
            for x in [12, 15] {
                rect(&mut s, x, 19, 1, 5, VOID);
                rect(&mut s, x, 24, 3, 1, VOID);
            }
            s.part(|l| {
                l.limb(&[v(2.0, 18.0), v(9.0, 15.0), v(16.0, 13.0)], 1.4, 5.0, INK);
                l.limb(&[v(17.0, 11.0), head], 4.0, 3.4, INK);
            });
            s.part(|l| l.limb(&[head + v(2.4, 0.4), beak], 1.4, 0.7, [70, 70, 78]));
            if frame == 1 {
                s.part(|l| l.limb(&[head + v(2.4, 1.8), beak + v(-0.6, 5.0)], 1.1, 0.6, [70, 70, 78]));
            }
            line(&mut s, v(5.0, 16.0), v(14.0, 11.0), [84, 88, 112]);
            line(&mut s, v(6.0, 18.0), v(15.0, 14.0), [70, 74, 96]);
            s.dot(head.x as i32 + 1, head.y as i32 - 1, WHITE);
            s
        }
        Local::Ball => {
            let mut s = Sheet::new(16, 16);
            s.part(|l| l.blob(8.0, 8.0, 6.2, 6.2, [206, 72, 58]));
            // The seam goes round as it rolls.
            let a = frame as f32 * std::f32::consts::FRAC_PI_4;
            line(&mut s, v(8.0 - a.cos() * 5.0, 8.0 - a.sin() * 5.0), v(8.0 + a.cos() * 5.0, 8.0 + a.sin() * 5.0), [150, 44, 42]);
            rect(&mut s, 5, 4, 2, 2, [240, 150, 126]);
            s
        }
    }
}

/// Out in all weathers: the colours a little uneven all over.
pub(crate) fn weathered(mut s: Sheet, salt: u32) -> Sheet {
    worn(&mut s, 5.0, salt);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use worldbox_core::village::{summer_camp::{left_behind, CAMP_AREA_SLUG}, Spot};
    use worldbox_core::World;

    fn save(name: &str, s: &Sheet) {
        let inked = (0..s.h as i32).flat_map(|y| (0..s.w as i32).map(move |x| (x, y))).filter(|&(x, y)| s.get(x, y).is_some()).count();
        assert!(inked * 12 > s.w * s.h, "{name} is nearly empty");
        if let Ok(dir) = std::env::var("ART_OUT") {
            std::fs::write(format!("{dir}/left-{name}-{}x{}.rgba", s.w, s.h), s.finish()).unwrap();
        }
    }

    #[test]
    fn everything_left_behind_is_drawn() {
        let world = World::generate_area(7, Spot::from_slug(CAMP_AREA_SLUG).unwrap());
        let mut seen: Vec<Left> = Vec::new();
        for p in left_behind(&world) {
            if !seen.contains(&p.what) {
                seen.push(p.what);
                save(&format!("{:?}", p.what).replace(['(', ')'], "_"), &weathered(draw_left(p.what), 1));
            }
        }
        assert!(seen.len() > 55, "{}", seen.len());
        for (who, frames) in LOCALS {
            for k in 0..frames {
                save(&format!("local{who:?}{k}").replace(['(', ')'], "_"), &draw_local(who, k));
            }
        }
        for k in 0..4 {
            save(&format!("flag{k}"), &flagpole(k));
            save(&format!("washing{k}"), &washing(k));
        }
    }
}

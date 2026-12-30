//! Cold Crown, the abandoned ski resort (core village/ski_resort.rs) on the mountain that lies
//! across four worlds (core village/ski_mountain.rs): the mountain itself painted over the ground,
//! its lifts still going round, the things left lying about, snow falling, and firs under snow.
//! The giants that live here are nephilim.rs's.
//! Scenery only, drawn by each viewer's page, like the logging town (camp.rs).

use bevy::prelude::*;
use bevy::utils::Instant;
use worldbox_core::village::scale::Scaled;
use worldbox_core::village::ski_mountain::{colour, snow, Grade, Quarter, Which};
use worldbox_core::village::ski_resort::{local, on_rink, quarter_of, resort_props, ResortThing, LIFTS, RINK};
use worldbox_core::{TileKind, World, WORLD_H, WORLD_W};

use crate::nephilim::{fbm, hash, image_of, tile_to_world, Sheet, OUTLINE};
use crate::SandboxRes;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
export function wb_report_ski(s) { if (typeof window !== 'undefined') window.__wbSki = String(s); }
"#)]
extern "C" {
    fn wb_report_ski(s: &str);
}
#[cfg(not(target_arch = "wasm32"))]
fn wb_report_ski(_s: &str) {}

/// Pixels per tile of the mountain's picture, and how many rows of it make one strip.
const PX: usize = 8;
const STRIP: usize = 60;
/// How long to spend painting it each frame.
const BUDGET_MS: u128 = 14;
/// World units per pixel for the things standing about.
const THING_SCALE: f32 = worldbox_core::village::scale::THING_PER_PX;
/// How high the cable runs over the foot of its towers, and how far apart its two sides are.
const CABLE_UP: f32 = 46.0;
const CABLE_OUT: f32 = 11.0;
/// Tiles between one chair and the next, and tiles a second.
const CHAIR_GAP: f32 = 13.0;
const LIFT_SPEED: f32 = 2.2;
const FLAKES: usize = 170;

type Rgb = [u8; 3];
const WHITE: Rgb = [248, 251, 255];
const SHADE: Rgb = [196, 214, 238];
const BLUE: Rgb = [140, 166, 210];
const ICE: Rgb = [168, 218, 242];
const STEEL: Rgb = [132, 140, 158];
const STEEL_DK: Rgb = [84, 90, 110];
const RED: Rgb = [198, 52, 56];
const RED_DK: Rgb = [140, 34, 44];
const YELLOW: Rgb = [240, 186, 62];
const WOOD: Rgb = [128, 84, 52];
const WOOD_DK: Rgb = [88, 56, 40];
const CREAM: Rgb = [240, 226, 186];
const VOID: Rgb = [16, 16, 26];
const EYE: Rgb = [255, 204, 64];
const BONE: Rgb = [222, 220, 212];

fn rect(s: &mut Sheet, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
    for yy in y..y + h {
        for xx in x..x + w {
            s.dot(xx, yy, c);
        }
    }
}

fn words(s: &mut Sheet, cx: i32, y: i32, text: &str, c: Rgb, scale: i32) {
    let (dots, w) = worldbox_core::village::sign_dots(text);
    let x0 = cx - w as i32 * scale / 2;
    for (dx, dy) in dots {
        rect(s, x0 + dx as i32 * scale, y + dy as i32 * scale, scale, scale, c);
    }
}

/// Snow settled on everything drawn so far that faces the sky, `deep` pixels of it.
fn snowed(s: &mut Sheet, deep: i32, salt: u32) {
    let mut tops = Vec::new();
    for x in 0..s.w as i32 {
        for y in 1..s.h as i32 {
            if s.get(x, y).is_some() && s.get(x, y - 1).is_none() {
                tops.push((x, y));
            }
        }
    }
    for (x, y) in tops {
        let d = (deep as f32 * (0.5 + hash(x / 3, y / 9, salt))) as i32;
        for k in 0..d.max(1) {
            if s.get(x, y + k).is_some() {
                s.dot(x, y + k, if k + 1 >= d { SHADE } else { WHITE });
            }
        }
    }
}

/// A heap of snow at the foot of something.
fn heap(s: &mut Sheet, cx: f32, foot: f32, r: f32) {
    s.blob(cx, foot, r, r * 0.36, BLUE);
    s.blob(cx - 0.5, foot - 1.0, r * 0.94, r * 0.32, WHITE);
}

/// How many different firs there are, and how big they stand (world units).
pub(crate) const FIRS: u32 = 5;
pub(crate) const FIR_SIZE: (f32, f32) = (27.0, 52.0);

/// A fir under snow: skirts of dark needles, each with a white shoulder.
pub(crate) fn draw_fir(v: u32) -> Sheet {
    let mut s = Sheet::new(30, 58);
    let lean = [0.0f32, 0.8, -0.8, 0.4, -0.3][v as usize % 5];
    let tiers = [6, 7, 5, 6, 7][v as usize % 5];
    let wide = [12.5f32, 11.0, 13.5, 10.5, 12.0][v as usize % 5];
    s.part(|l| rect(l, 13, 48, 4, 9, WOOD_DK));
    s.blob(15.0, 56.0, 8.0, 2.0, BLUE);
    s.blob(14.5, 55.4, 7.4, 1.6, WHITE);
    for t in (0..tiers).rev() {
        let k = t as f32 / (tiers - 1) as f32;
        let (cy, half) = (6.0 + k * 41.0, 3.0 + (wide - 3.0) * k);
        let cx = 15.0 + lean * (1.0 - k) * 2.0;
        let deep = 6.5 + k * 3.0;
        s.part(|l| {
            let rows = (deep * 2.0) as i32;
            for r in 0..=rows {
                let f = r as f32 / rows as f32;
                let w = half * f.powf(0.8);
                let y = (cy - deep + r as f32) as i32;
                for x in (cx - w) as i32..=(cx + w) as i32 {
                    // Ragged hems.
                    if r >= rows - 1 && hash(x, t, v + 31) < 0.42 {
                        continue;
                    }
                    let side = (x as f32 - cx) / half;
                    let n = hash(x, y, v + 32);
                    let white = 0.62 - side * 0.34 - f * 0.55 + n * 0.32 > 0.42;
                    let c = if white {
                        if n > 0.72 || side > 0.45 { SHADE } else { WHITE }
                    } else if side > 0.3 {
                        [30, 58, 66]
                    } else if n < 0.4 {
                        [44, 82, 78]
                    } else {
                        [58, 100, 88]
                    };
                    l.dot(x, y, c);
                }
            }
        });
    }
    s
}

/// One of the things, as a picture.
pub(crate) fn draw_thing(thing: ResortThing) -> Sheet {
    let v = Vec2::new;
    match thing {
        ResortThing::WelcomeSign => {
            let mut s = Sheet::new(112, 70);
            for x in [18, 88] {
                s.part(|l| rect(l, x, 14, 6, 53, WOOD_DK));
            }
            s.part(|l| {
                rect(l, 4, 12, 104, 38, WOOD);
                rect(l, 7, 15, 98, 32, [44, 78, 118]);
            });
            // A little painted mountain.
            for (cx, h) in [(20i32, 12i32), (92, 12), (31, 8), (81, 8)] {
                for y in 0..h {
                    for x in -y..=y {
                        rect(&mut s, cx + x, 44 - h + y, 1, 1, if y < h / 2 { WHITE } else { [92, 124, 166] });
                    }
                }
            }
            words(&mut s, 56, 18, "COLD CROWN", CREAM, 2);
            words(&mut s, 56, 32, "SKI RESORT", CREAM, 1);
            words(&mut s, 56, 40, "OPEN", RED, 1);
            // Four gouges, corner to corner.
            for k in 0..4 {
                let x = 64.0 + k as f32 * 8.0;
                s.limb(&[v(x + 9.0, 13.0), v(x, 49.0)], 1.3, 0.5, VOID);
            }
            snowed(&mut s, 6, 1);
            heap(&mut s, 21.0, 66.0, 12.0);
            heap(&mut s, 91.0, 66.0, 13.0);
            s
        }
        ResortThing::RunSign(grade) => {
            let mut s = Sheet::new(24, 34);
            s.part(|l| rect(l, 10, 10, 4, 22, WOOD_DK));
            s.part(|l| rect(l, 2, 3, 20, 17, CREAM));
            match grade {
                Grade::Green => s.blob(12.0, 12.0, 5.5, 5.5, [48, 146, 84]),
                Grade::Blue => rect(&mut s, 7, 7, 10, 10, [48, 100, 190]),
                Grade::Black => {
                    for y in -6i32..=6 {
                        let w = 6 - y.abs();
                        rect(&mut s, 12 - w, 12 + y, w * 2 + 1, 1, VOID);
                    }
                }
            }
            snowed(&mut s, 3, 2);
            heap(&mut s, 12.0, 32.0, 8.0);
            s
        }
        ResortThing::GateRed | ResortThing::GateBlue => {
            let c = if thing == ResortThing::GateRed { RED } else { [52, 104, 196] };
            let mut s = Sheet::new(22, 34);
            s.part(|l| l.limb(&[v(4.0, 32.0), v(5.0, 2.0)], 0.9, 0.9, c));
            s.part(|l| {
                for y in 0..11 {
                    let torn = 14 - (hash(y, 1, 3) * 5.0) as i32;
                    rect(l, 5, 4 + y, torn, 1, if y % 4 == 3 { WHITE } else { c });
                }
            });
            heap(&mut s, 4.5, 32.0, 4.0);
            s
        }
        ResortThing::SnowGun => {
            let mut s = Sheet::new(38, 38);
            s.part(|l| {
                l.limb(&[v(19.0, 22.0), v(10.0, 35.0)], 1.3, 1.3, STEEL_DK);
                l.limb(&[v(19.0, 22.0), v(28.0, 35.0)], 1.3, 1.3, STEEL_DK);
                l.limb(&[v(19.0, 22.0), v(19.0, 35.0)], 1.3, 1.3, STEEL_DK);
            });
            s.part(|l| {
                l.limb(&[v(10.0, 19.0), v(26.0, 12.0)], 7.0, 8.0, YELLOW);
                l.limb(&[v(11.0, 24.0), v(28.0, 17.0)], 1.6, 1.6, [190, 136, 40]);
            });
            s.part(|l| {
                l.blob(28.0, 11.0, 4.5, 8.0, STEEL_DK);
                l.blob(28.5, 11.0, 3.2, 6.2, VOID);
                l.limb(&[v(28.5, 5.5), v(28.5, 16.5)], 0.6, 0.6, STEEL);
                l.limb(&[v(26.0, 11.0), v(31.0, 11.0)], 0.6, 0.6, STEEL);
            });
            // A beard of ice from its mouth.
            for (x, y1) in [(26, 26), (28, 31), (30, 24), (31, 20)] {
                rect(&mut s, x, 17, 1, y1 - 17, ICE);
            }
            snowed(&mut s, 4, 4);
            s
        }
        ResortThing::SkiRack => {
            let mut s = Sheet::new(54, 44);
            for (i, c) in [RED, YELLOW, [52, 150, 156], [236, 236, 240], [52, 104, 196], [150, 84, 180], RED].into_iter().enumerate() {
                let x = 7 + i as i32 * 6;
                if i == 3 {
                    continue;
                }
                let lean = if i == 5 { 4.0 } else { 0.0 };
                s.part(|l| {
                    for k in [0.0f32, 2.6] {
                        l.limb(&[v(x as f32 + k, 41.0), v(x as f32 + k + lean, 6.0 + hash(i as i32, 1, 5) * 6.0)], 1.0, 0.9, c);
                    }
                });
            }
            s.part(|l| {
                rect(l, 2, 26, 50, 4, WOOD);
                rect(l, 3, 24, 3, 18, WOOD_DK);
                rect(l, 48, 24, 3, 18, WOOD_DK);
            });
            snowed(&mut s, 3, 5);
            heap(&mut s, 14.0, 42.0, 11.0);
            heap(&mut s, 38.0, 42.0, 13.0);
            s
        }
        ResortThing::LostSkis => {
            let mut s = Sheet::new(38, 30);
            s.part(|l| l.limb(&[v(12.0, 27.0), v(15.0, 5.0)], 1.1, 1.1, [52, 150, 156]));
            s.part(|l| l.limb(&[v(19.0, 27.0), v(14.0, 7.0)], 1.1, 1.1, [52, 150, 156]));
            s.part(|l| l.limb(&[v(24.0, 26.0), v(35.0, 20.0)], 0.7, 0.7, STEEL_DK));
            s.part(|l| l.blob(34.0, 20.0, 2.2, 1.6, STEEL));
            // One mitten.
            s.part(|l| {
                l.blob(28.0, 27.0, 2.6, 2.0, RED);
                l.dot(26, 26, RED_DK);
            });
            heap(&mut s, 15.0, 27.0, 8.0);
            s
        }
        ResortThing::Snowcat => {
            let mut s = Sheet::new(84, 48);
            // Blade, tracks, cab, tiller.
            s.part(|l| {
                rect(l, 14, 34, 50, 9, VOID);
                l.blob(14.0, 38.0, 6.0, 5.5, VOID);
                l.blob(64.0, 38.0, 6.0, 5.5, VOID);
                for x in (12..68).step_by(5) {
                    rect(l, x, 33, 2, 2, STEEL_DK);
                    rect(l, x, 42, 2, 2, STEEL_DK);
                }
            });
            for x in [17.0f32, 28.0, 39.0, 50.0, 61.0] {
                s.part(|l| {
                    l.blob(x, 38.5, 3.8, 3.8, STEEL_DK);
                    l.blob(x, 38.5, 1.4, 1.4, STEEL);
                });
            }
            s.part(|l| {
                rect(l, 12, 24, 54, 9, RED);
                rect(l, 12, 30, 54, 3, RED_DK);
            });
            s.part(|l| {
                rect(l, 34, 8, 27, 17, RED);
                rect(l, 52, 11, 8, 11, VOID);
                rect(l, 38, 11, 11, 10, [70, 100, 136]);
            });
            // The cab's been opened, not by the handle.
            for k in 0..3 {
                s.limb(&[v(43.0 + k as f32 * 4.0, 9.0), v(39.0 + k as f32 * 4.0, 25.0)], 0.9, 0.4, VOID);
            }
            s.part(|l| rect(l, 44, 4, 9, 4, YELLOW));
            s.part(|l| l.limb(&[v(66.0, 31.0), v(74.0, 33.0)], 1.6, 1.6, STEEL_DK));
            s.part(|l| {
                l.limb(&[v(77.0, 22.0), v(75.0, 32.0), v(79.0, 43.0)], 2.0, 2.0, YELLOW);
            });
            s.part(|l| rect(l, 3, 31, 8, 11, STEEL_DK));
            words(&mut s, 24, 26, "CC", CREAM, 1);
            snowed(&mut s, 5, 6);
            heap(&mut s, 24.0, 46.0, 19.0);
            heap(&mut s, 62.0, 46.0, 18.0);
            s
        }
        ResortThing::BuriedCar(n) => {
            let c = [[64, 128, 190], [196, 74, 60], [86, 142, 96], [224, 176, 70]][n as usize % 4];
            let mut s = Sheet::new(42, 34);
            s.part(|l| {
                rect(l, 6, 14, 30, 15, c);
                rect(l, 9, 6, 24, 10, c);
            });
            rect(&mut s, 11, 11, 20, 5, [58, 76, 104]);
            for x in [8, 29] {
                rect(&mut s, x, 20, 5, 4, CREAM);
            }
            rect(&mut s, 15, 21, 12, 3, VOID);
            // Snow to the windows, and a foot of it on the roof.
            s.part(|l| {
                l.blob(21.0, 6.5, 14.0, 5.0, WHITE);
                l.blob(23.0, 8.5, 11.0, 2.6, SHADE);
            });
            for x in 3..39 {
                let up = 5 + ((x as f32 * 0.4 + n as f32).sin() * 2.0) as i32;
                rect(&mut s, x, 17, 1, 2, WHITE);
                rect(&mut s, x, 32 - up, 1, up, if x > 30 { SHADE } else { WHITE });
            }
            s
        }
        ResortThing::GiantSnowman => {
            let mut s = Sheet::new(96, 132);
            heap(&mut s, 48.0, 126.0, 44.0);
            for (cy, r) in [(98.0f32, 30.0f32), (57.0, 22.0), (25.0, 15.5)] {
                s.part(|l| {
                    l.blob(48.0, cy, r, r * 0.95, SHADE);
                    l.blob(46.0, cy - 1.5, r * 0.9, r * 0.86, WHITE);
                    // Dirt and needles rolled up with the snow, and handprints.
                    for i in 0..(r as i32 * 2) {
                        let (a, d) = (hash(i, cy as i32, 8) * std::f32::consts::TAU, hash(i, 2, 8).sqrt() * r * 0.85);
                        let c = if i % 3 == 0 { [120, 104, 88] } else if i % 3 == 1 { [70, 104, 86] } else { BLUE };
                        l.dot((48.0 + a.cos() * d) as i32, (cy + a.sin() * d * 0.9) as i32, c);
                    }
                });
            }
            for (hx, hy) in [(36.0f32, 92.0f32), (58.0, 102.0), (55.0, 62.0)] {
                s.blob(hx, hy, 3.4, 3.0, BLUE);
                for k in 0..4 {
                    s.limb(&[v(hx - 2.5 + k as f32 * 1.8, hy - 2.0), v(hx - 3.6 + k as f32 * 2.4, hy - 6.5)], 0.9, 0.7, BLUE);
                }
            }
            // Whole fir trees for arms; a road cone for a nose; tyres for buttons; car seats for eyes.
            for (a, b, side) in [(v(29.0, 53.0), v(5.0, 33.0), -1.0f32), (v(68.0, 53.0), v(91.0, 38.0), 1.0)] {
                s.part(|l| l.limb(&[a, b], 2.0, 1.2, WOOD_DK));
                for k in 0..5 {
                    let p = a.lerp(b, 0.45 + k as f32 * 0.13);
                    s.part(|l| l.limb(&[p, p + v(side * 3.0, -8.0 + k as f32)], 1.2, 0.6, [58, 100, 88]));
                    s.part(|l| l.limb(&[p, p + v(side * 7.0, 3.0)], 1.2, 0.6, [44, 82, 78]));
                }
            }
            for y in [49.0f32, 58.0, 67.0] {
                s.part(|l| {
                    l.blob(46.0, y, 3.6, 3.4, VOID);
                    l.blob(46.0, y, 1.4, 1.3, STEEL);
                });
            }
            for x in [41.0f32, 54.0] {
                s.part(|l| l.blob(x, 20.0, 3.0, 3.4, VOID));
                s.dot(x as i32 - 1, 19, EYE);
            }
            s.part(|l| {
                l.limb(&[v(47.0, 26.0), v(61.0, 30.0)], 3.2, 0.7, [236, 110, 44]);
                l.limb(&[v(51.0, 25.0), v(50.0, 30.0)], 0.9, 0.9, WHITE);
            });
            // A grin of ski poles, and a lift chair for a hat.
            for k in 0..7 {
                let a = 0.35 + k as f32 * 0.38;
                s.limb(&[v(47.0 + a.cos() * 8.0, 28.0 + a.sin() * 6.0), v(47.0 + a.cos() * 8.0, 31.0 + a.sin() * 6.0)], 0.8, 0.6, VOID);
            }
            s.part(|l| {
                rect(l, 34, 8, 28, 4, RED);
                rect(l, 37, 2, 22, 7, RED_DK);
                rect(l, 33, 11, 30, 2, STEEL_DK);
            });
            snowed(&mut s, 3, 8);
            s
        }
        ResortThing::Snowman => {
            let mut s = Sheet::new(26, 34);
            heap(&mut s, 13.0, 31.0, 11.0);
            for (cy, r) in [(24.0f32, 7.5f32), (14.0, 5.5), (6.5, 4.2)] {
                s.part(|l| {
                    l.blob(13.0, cy, r, r, SHADE);
                    l.blob(12.4, cy - 0.6, r * 0.88, r * 0.86, WHITE);
                });
            }
            s.part(|l| l.limb(&[v(8.0, 13.0), v(2.0, 8.0)], 0.7, 0.5, WOOD_DK));
            s.part(|l| l.limb(&[v(18.0, 13.0), v(24.0, 9.0)], 0.7, 0.5, WOOD_DK));
            rect(&mut s, 11, 5, 1, 2, VOID);
            rect(&mut s, 14, 5, 1, 2, VOID);
            rect(&mut s, 13, 7, 4, 1, [236, 130, 50]);
            s.part(|l| rect(l, 8, 10, 10, 2, RED));
            s
        }
        ResortThing::FrozenBones => {
            let mut s = Sheet::new(52, 26);
            s.blob(26.0, 20.0, 24.0, 5.5, ICE);
            s.blob(24.0, 19.0, 20.0, 4.0, [206, 236, 250]);
            s.part(|l| l.limb(&[v(12.0, 17.0), v(26.0, 13.0), v(43.0, 18.0)], 1.5, 0.9, BONE));
            for k in 0..5 {
                let x = 18.0 + k as f32 * 4.6;
                s.part(|l| l.limb(&[v(x, 14.0), v(x + 3.0, 5.0), v(x + 6.0, 18.0)], 0.8, 0.5, BONE));
            }
            s.part(|l| {
                l.blob(8.0, 15.0, 5.0, 4.3, BONE);
                l.limb(&[v(5.0, 17.5), v(2.0, 20.0)], 1.7, 1.1, BONE);
                l.dot(6, 14, OUTLINE);
                l.dot(7, 14, OUTLINE);
            });
            snowed(&mut s, 2, 9);
            s
        }
        ResortThing::SkiJump => {
            // A tall timber ramp, its lip to the right, a stretch of the deck gone.
            let mut s = Sheet::new(150, 122);
            let deck = |x: f32| 18.0 + 82.0 * (1.0 - ((x - 8.0) / 118.0 - 1.0).powi(2)).max(0.0).powf(0.8);
            for (i, x) in (12..126).step_by(16).enumerate() {
                let top = deck(x as f32) + 4.0;
                s.part(|l| rect(l, x, top as i32, 4, 116 - top as i32, if i % 2 == 0 { WOOD } else { WOOD_DK }));
                if x < 100 {
                    let next = deck(x as f32 + 16.0) + 6.0;
                    s.part(|l| l.limb(&[v(x as f32 + 2.0, 114.0), v(x as f32 + 18.0, next)], 0.9, 0.9, WOOD_DK));
                }
            }
            for x in 6..132 {
                let y = deck(x as f32) as i32;
                if (70..79).contains(&x) {
                    continue;
                }
                rect(&mut s, x, y - 1, 1, 7, OUTLINE);
                rect(&mut s, x, y, 1, 3, WHITE);
                rect(&mut s, x, y + 3, 1, 2, if x % 5 == 0 { WOOD_DK } else { WOOD });
                if x % 9 == 0 {
                    rect(&mut s, x, y - 8, 1, 8, RED_DK);
                }
                rect(&mut s, x, y - 9, 1, 2, RED);
            }
            // The starting house, with something sat in it.
            s.part(|l| {
                rect(l, 2, 1, 24, 17, WOOD);
                rect(l, 6, 5, 16, 12, VOID);
            });
            for x in [10, 15] {
                rect(&mut s, x, 10, 2, 1, EYE);
            }
            snowed(&mut s, 3, 10);
            for x in [18.0f32, 50.0, 84.0, 114.0] {
                heap(&mut s, x, 117.0, 15.0);
            }
            s
        }
        ResortThing::Net => {
            let mut s = Sheet::new(74, 26);
            for x in [4, 26, 48, 69] {
                s.part(|l| rect(l, x, 3, 2, 21, RED));
            }
            for x in 5..70i32 {
                for y in 5..21i32 {
                    let torn = ((x - 38) * (x - 38)) / 40 + ((y - 14) * (y - 14)) / 12 < 3;
                    if !torn && ((x + y) % 4 == 0 || (x - y).rem_euclid(4) == 0) {
                        s.dot(x, y, [236, 112, 44]);
                    }
                }
            }
            for x in 0..74 {
                rect(&mut s, x, 23 - (hash(x / 6, 1, 11) * 3.0) as i32, 1, 4, WHITE);
            }
            s
        }
        ResortThing::OreCart => {
            let mut s = Sheet::new(44, 34);
            s.part(|l| {
                l.blob(22.0, 11.0, 15.0, 7.0, [84, 84, 100]);
                for i in 0..14 {
                    l.blob(9.0 + hash(i, 1, 12) * 26.0, 6.0 + hash(i, 2, 12) * 8.0, 2.4, 2.0, if i % 4 == 0 { ICE } else { STEEL_DK });
                }
            });
            s.part(|l| {
                for y in 0..14 {
                    let w = 17 - y / 4;
                    rect(l, 22 - w, 13 + y, w * 2, 1, if y < 2 { STEEL } else { [116, 76, 54] });
                }
                for x in [10, 21, 32] {
                    rect(l, x, 14, 2, 12, STEEL_DK);
                }
            });
            for x in [12.0f32, 32.0] {
                s.part(|l| {
                    l.blob(x, 28.0, 4.0, 4.0, STEEL_DK);
                    l.blob(x, 28.0, 1.5, 1.5, STEEL);
                });
            }
            snowed(&mut s, 3, 12);
            heap(&mut s, 24.0, 32.0, 14.0);
            s
        }
        ResortThing::IceSpikes => {
            let mut s = Sheet::new(48, 46);
            for (x, h, w, lean) in [(10.0f32, 22.0f32, 5.0f32, -3.0f32), (36.0, 26.0, 5.5, 4.0), (20.0, 40.0, 7.0, -1.0), (29.0, 32.0, 6.0, 3.0), (15.0, 14.0, 4.0, -2.0)] {
                s.part(|l| {
                    l.limb(&[v(x, 42.0), v(x + lean, 43.0 - h)], w, 0.5, ICE);
                    l.limb(&[v(x - w * 0.3, 40.0), v(x + lean - 0.4, 46.0 - h)], w * 0.3, 0.3, [226, 246, 254]);
                    l.limb(&[v(x + w * 0.5, 41.0), v(x + lean + 0.6, 50.0 - h)], w * 0.25, 0.3, [112, 168, 214]);
                });
            }
            heap(&mut s, 24.0, 43.0, 21.0);
            s
        }
        ResortThing::FallenChair => {
            let mut s = Sheet::new(40, 28);
            s.part(|l| l.limb(&[v(6.0, 22.0), v(20.0, 12.0), v(35.0, 5.0)], 1.0, 1.0, STEEL_DK));
            s.part(|l| {
                l.limb(&[v(10.0, 21.0), v(28.0, 24.0)], 2.0, 2.0, RED);
                l.limb(&[v(12.0, 12.0), v(30.0, 15.0)], 2.4, 2.4, RED_DK);
                l.limb(&[v(12.0, 13.0), v(10.0, 21.0)], 0.9, 0.9, STEEL);
            });
            snowed(&mut s, 3, 13);
            heap(&mut s, 20.0, 26.0, 14.0);
            s
        }
        ResortThing::Sled => {
            let mut s = Sheet::new(34, 18);
            s.part(|l| l.limb(&[v(5.0, 14.0), v(26.0, 14.0), v(31.0, 8.0)], 0.9, 0.9, STEEL_DK));
            s.part(|l| {
                for k in 0..3 {
                    l.limb(&[v(5.0, 7.0 + k as f32 * 2.0), v(25.0, 7.0 + k as f32 * 2.0)], 0.9, 0.9, if k == 1 { WOOD } else { RED });
                }
            });
            for x in [9, 20] {
                rect(&mut s, x, 11, 1, 3, STEEL_DK);
            }
            snowed(&mut s, 2, 14);
            s
        }
        ResortThing::Boulder => {
            let mut s = Sheet::new(40, 32);
            s.part(|l| {
                l.blob(20.0, 19.0, 17.0, 11.5, [92, 92, 110]);
                l.blob(15.0, 15.0, 11.0, 8.0, [122, 120, 134]);
                l.limb(&[v(22.0, 12.0), v(27.0, 27.0)], 0.6, 0.6, [58, 58, 76]);
            });
            snowed(&mut s, 7, 15);
            heap(&mut s, 20.0, 29.0, 18.0);
            s
        }
    }
}

/// A lift tower: a steel post, its crossarm and the wheels the cable runs over.
pub(crate) fn draw_tower(dead: bool) -> Sheet {
    let mut s = Sheet::new(44, 62);
    heap(&mut s, 22.0, 57.0, 9.0);
    s.part(|l| {
        rect(l, 19, 8, 6, 49, STEEL);
        rect(l, 23, 8, 2, 49, STEEL_DK);
        for y in (14..54).step_by(5) {
            rect(l, 17, y, 2, 1, STEEL_DK);
        }
    });
    s.part(|l| rect(l, 5, 6, 34, 4, if dead { STEEL_DK } else { YELLOW }));
    for x in [10.0f32, 34.0] {
        for dx in [-3.0f32, 0.0, 3.0] {
            s.part(|l| l.blob(x + dx, 11.5, 1.5, 1.5, VOID));
        }
    }
    snowed(&mut s, 4, 16);
    heap(&mut s, 22.0, 59.0, 8.0);
    for (x, y1) in [(7, 20), (15, 17), (29, 22), (37, 18)] {
        rect(&mut s, x, 13, 1, y1 - 13, ICE);
    }
    s
}

/// Which chair: an empty one, or one with a passenger too big for it.
fn draw_chair(rider: bool) -> Sheet {
    let v = Vec2::new;
    let mut s = Sheet::new(40, 56);
    s.part(|l| l.limb(&[v(20.0, 1.0), v(20.0, 14.0), v(27.0, 20.0), v(27.0, 34.0)], 0.9, 0.9, STEEL_DK));
    s.part(|l| {
        rect(l, 9, 22, 22, 8, RED);
        rect(l, 9, 28, 22, 2, RED_DK);
    });
    if rider {
        // Hunched on it with his knees up and his feet hanging, hair white with frost.
        let (skin, dark, hair) = ([130, 146, 178], [98, 112, 146], [206, 220, 240]);
        s.part(|l| {
            l.blob(20.0, 22.0, 11.0, 9.0, skin);
            l.blob(20.0, 14.0, 8.0, 6.0, skin);
        });
        s.part(|l| {
            l.blob(20.0, 9.0, 5.4, 5.6, skin);
            l.limb(&[v(16.0, 8.0), v(24.0, 8.0)], 0.6, 0.6, dark);
        });
        rect(&mut s, 17, 9, 2, 1, EYE);
        rect(&mut s, 22, 9, 2, 1, EYE);
        s.part(|l| {
            l.blob(20.0, 4.5, 5.6, 2.8, hair);
            l.limb(&[v(14.5, 5.0), v(12.0, 16.0)], 1.8, 0.9, hair);
            l.limb(&[v(25.5, 5.0), v(28.0, 16.0)], 1.8, 0.9, hair);
            l.limb(&[v(20.0, 14.0), v(20.0, 23.0)], 3.0, 1.0, hair);
        });
        for (x, k) in [(13.0f32, -1.0f32), (27.0, 1.0)] {
            s.part(|l| {
                l.limb(&[v(x, 29.0), v(x + k * 2.0, 38.0), v(x + k, 48.0)], 3.8, 2.6, skin);
                l.blob(x + k * 2.0, 50.5, 3.8, 1.9, dark);
            });
        }
        s.part(|l| l.blob(20.0, 30.0, 10.0, 3.8, [118, 82, 54]));
    }
    s.part(|l| rect(l, 8, 32, 24, 3, STEEL_DK));
    snowed(&mut s, 2, 17);
    if !rider {
        for (x, y1) in [(11, 40), (18, 38), (25, 42), (30, 39)] {
            rect(&mut s, x, 36, 1, y1 - 36, ICE);
        }
    }
    s
}

/// Which cabin: empty, or with something folded up inside, its eyes at the glass.
fn draw_cabin(rider: bool) -> Sheet {
    let v = Vec2::new;
    let mut s = Sheet::new(34, 50);
    s.part(|l| l.limb(&[v(17.0, 1.0), v(17.0, 15.0)], 1.0, 1.0, STEEL_DK));
    s.part(|l| {
        rect(l, 5, 16, 24, 28, RED);
        rect(l, 7, 14, 20, 3, RED_DK);
        rect(l, 5, 38, 24, 6, RED_DK);
    });
    s.part(|l| {
        rect(l, 8, 20, 18, 12, if rider { VOID } else { [86, 124, 164] });
    });
    if rider {
        rect(&mut s, 11, 25, 3, 2, EYE);
        rect(&mut s, 19, 25, 3, 2, EYE);
        // A hand hanging out of the door.
        s.part(|l| {
            l.limb(&[v(25.0, 34.0), v(30.0, 42.0)], 2.2, 1.6, [130, 146, 178]);
            l.blob(30.5, 44.0, 2.4, 2.4, [98, 112, 146]);
        });
    } else {
        s.limb(&[v(10.0, 30.0), v(17.0, 21.0)], 0.8, 0.8, SHADE);
        rect(&mut s, 16, 20, 2, 12, RED_DK);
    }
    if !rider {
        words(&mut s, 17, 34, "CC", CREAM, 1);
    }
    s.part(|l| rect(l, 4, 13, 26, 3, STEEL_DK));
    snowed(&mut s, 4, 18);
    s
}

/// A bare footprint of somebody very large.
struct Print {
    at: Vec2,
    dir: Vec2,
    left: bool,
}

/// The mountain's picture while it is being painted, a strip at a time.
struct Painting {
    which: Which,
    land: Quarter,
    /// Tiles that are path, as 0 or 1.
    path: Vec<f32>,
    prints: Vec<Print>,
    row: usize,
    strip: Vec<u8>,
    started: Instant,
}

fn footprints(world: &World) -> Vec<Print> {
    let mut out = Vec::new();
    let open = |p: Vec2| {
        p.x > 4.0 && p.y > 6.0 && p.x < WORLD_W as f32 - 4.0 && p.y < WORLD_H as f32 - 4.0
            && matches!(world.tile(p.x as usize, p.y as usize), TileKind::Snow | TileKind::Path)
    };
    for k in 0..26 {
        let r = |n: i32| hash(k, n, world.seed as u32 ^ 91);
        let mut at = Vec2::new(12.0 + r(1) * 216.0, 16.0 + r(2) * 126.0);
        let mut turn = r(3) * std::f32::consts::TAU;
        for i in 0..18 {
            turn += (hash(k, 10 + i, 92) - 0.5) * 0.5;
            let dir = Vec2::new(turn.cos(), turn.sin() * 0.8);
            at += dir * 3.4;
            if !open(at) {
                break;
            }
            let side = Vec2::new(-dir.y, dir.x).normalize_or_zero() * if i % 2 == 0 { 0.9 } else { -0.9 };
            out.push(Print { at: at + side, dir: dir.normalize_or_zero(), left: i % 2 == 0 });
        }
    }
    out
}

impl Painting {
    fn new(world: &World, which: Which) -> Self {
        Painting {
            which,
            land: Quarter::new(which, PX),
            path: world.tiles.iter().map(|&t| (t == TileKind::Path) as u8 as f32).collect(),
            prints: footprints(world),
            row: 0,
            strip: Vec::with_capacity(WORLD_W * PX * STRIP * 4),
            started: Instant::now(),
        }
    }

    /// How far into a path a place is: 1 in the middle of one, 0 off it.
    fn trodden(&self, x: f32, y: f32) -> f32 {
        let (u, v) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
        let (i, j) = (u as usize, v as usize);
        let at = |i: usize, j: usize| self.path[j.min(WORLD_H - 1) * WORLD_W + i.min(WORLD_W - 1)];
        let (fx, fy) = (u.fract(), v.fract());
        (at(i, j) * (1.0 - fx) + at(i + 1, j) * fx) * (1.0 - fy) + (at(i, j + 1) * (1.0 - fx) + at(i + 1, j + 1) * fx) * fy
    }

    fn pixel(&self, px: usize, py: usize) -> [u8; 4] {
        let (x, y) = ((px as f32 + 0.5) / PX as f32, (py as f32 + 0.5) / PX as f32);
        let (mx, my) = (x + (self.which.0 * WORLD_W) as f32, y + (self.which.1 * WORLD_H) as f32);
        let grain = hash(px as i32, py as i32, 93);
        let cover = snow(mx, my);
        if cover < 0.5 + (hash(px as i32 / 2, py as i32 / 2, 94) - 0.5) * 0.9 {
            return [0, 0, 0, 0];
        }
        let d = on_rink(mx, my);
        if d < 1.1 {
            let c = if d > 1.0 {
                // The boards, with a stretch stove in.
                if (mx - RINK.0) > 6.0 && my > RINK.1 { WHITE } else if d > 1.05 { RED } else { CREAM }
            } else {
                let (dx, dy) = (mx - RINK.0 + 3.0, (my - RINK.1) * 1.8);
                let far = (dx * dx + dy * dy).sqrt();
                let edge = 2.0 + fbm(mx * 1.6, my * 1.6, 95) * 1.6;
                let crack = (0..6).any(|k| {
                    let a = k as f32 * 1.05 + 0.4 + (far * 0.9 + k as f32).sin() * 0.12;
                    far < 9.0 && (dy * a.cos() - dx * a.sin()).abs() < 0.09 && dx * a.cos() + dy * a.sin() > 0.0
                });
                let loops = ((far * 1.7 + (mx * 0.6).sin() * 2.0).sin()).abs() < 0.07;
                if far < edge - 0.35 {
                    [22, 50, 84]
                } else if far < edge || crack {
                    [92, 144, 190]
                } else if loops {
                    [226, 244, 252]
                } else if fbm(mx * 0.5, my * 0.5, 96) > 0.6 {
                    [206, 232, 246]
                } else {
                    ICE
                }
            };
            return [c[0], c[1], c[2], 255];
        }
        let mut c = colour(&self.land, x, y, grain);
        let t = self.trodden(x, y) + (fbm(mx * 1.1, my * 1.1, 97) - 0.5) * 0.35;
        if t > 0.36 {
            // Trodden: grey-brown slush between banks.
            c = if t < 0.5 {
                SHADE
            } else if grain > 0.9 {
                [150, 134, 128]
            } else if fbm(mx * 1.5, my * 1.5, 98) > 0.56 {
                [186, 176, 176]
            } else {
                [206, 200, 204]
            };
        }
        [c[0], c[1], c[2], 255]
    }

    /// Paints for a little while. The strip just finished, if one was: its first row, and its pixels.
    fn work(&mut self, budget: u128) -> Option<(usize, Vec<u8>)> {
        let began = Instant::now();
        while self.row < WORLD_H * PX {
            for px in 0..WORLD_W * PX {
                let c = self.pixel(px, self.row);
                self.strip.extend(c);
            }
            self.row += 1;
            if self.row % STRIP == 0 {
                let mut done = std::mem::take(&mut self.strip);
                let first = self.row - STRIP;
                self.press(&mut done, first);
                return Some((first, done));
            }
            if began.elapsed().as_millis() >= budget {
                break;
            }
        }
        None
    }

    /// The footprints that fall in a strip.
    fn press(&self, strip: &mut [u8], first: usize) {
        let s = PX as f32;
        for p in &self.prints {
            let side = Vec2::new(-p.dir.y, p.dir.x);
            let (cx, cy) = ((p.at.x * s) as i32, (p.at.y * s) as i32);
            if cy + 14 < first as i32 || cy - 14 > (first + STRIP) as i32 {
                continue;
            }
            for dy in -13..=13i32 {
                for dx in -13..=13i32 {
                    let (x, y) = (cx + dx, cy + dy - first as i32);
                    if x < 0 || y < 0 || x >= (WORLD_W * PX) as i32 || y >= STRIP as i32 {
                        continue;
                    }
                    let q = Vec2::new(dx as f32, dy as f32) / (s * 1.35);
                    let (l, w) = (q.dot(p.dir), q.dot(side) * if p.left { 1.0 } else { -1.0 });
                    let sole = (l / 0.72).powi(2) + (w / 0.34).powi(2) < 1.0;
                    let toes = (0..5).any(|t| {
                        let (tl, tw) = (0.88 - (t as f32 - 0.6).abs() * 0.07, 0.3 - t as f32 * 0.15);
                        (l - tl).powi(2) + (w - tw).powi(2) < 0.009
                    });
                    let i = (y as usize * WORLD_W * PX + x as usize) * 4;
                    if (sole || toes) && strip[i + 3] > 0 {
                        for (k, d) in BLUE.into_iter().enumerate() {
                            strip[i + k] = ((strip[i + k] as u16 + d as u16 * 2) / 3) as u8;
                        }
                    }
                }
            }
        }
    }
}

#[derive(Resource, Default)]
pub struct SkiScene {
    seed: u64,
    showing: Option<Which>,
    root: Option<Entity>,
    painting: Option<Painting>,
    pictures: Option<Pictures>,
}

impl SkiScene {
    pub(crate) fn is_showing(&self) -> bool {
        self.showing.is_some()
    }
}

#[derive(Clone)]
struct Pictures {
    things: Vec<(ResortThing, Handle<Image>, Vec2)>,
    towers: [(Handle<Image>, Vec2); 2],
    chairs: [(Handle<Image>, Vec2); 2],
    cabins: [(Handle<Image>, Vec2); 2],
    dot: Handle<Image>,
    flake: Handle<Image>,
    drift: Handle<Image>,
}

/// A chair or cabin on its way round: which lift, and where on the loop it started (0 to 1).
#[derive(Component)]
pub struct Riding {
    lift: usize,
    from: f32,
    tall: f32,
}

#[derive(Component)]
pub struct Flake {
    at: Vec2,
    fall: f32,
    size: f32,
}

/// Snow blown off the ground in a long bank.
#[derive(Component)]
pub struct Blown {
    speed: f32,
    phase: f32,
    y: f32,
}

fn pictures(images: &mut Assets<Image>, scene: &mut SkiScene) -> Pictures {
    if let Some(p) = &scene.pictures {
        return p.clone();
    }
    let mut lay = |s: Sheet| {
        let size = Vec2::new(s.w as f32, s.h as f32) * THING_SCALE;
        (image_of(images, s.w, s.h, s.finish()), size)
    };
    let p = Pictures {
        things: Vec::new(),
        towers: [lay(draw_tower(false)), lay(draw_tower(true))],
        chairs: [lay(draw_chair(false)), lay(draw_chair(true))],
        cabins: [lay(draw_cabin(false)), lay(draw_cabin(true))],
        dot: image_of(images, 1, 1, vec![255; 4]),
        flake: image_of(images, 3, 3, [0, 255, 0, 255, 255, 255, 0, 255, 0].iter().flat_map(|&a| [250, 252, 255, a]).collect()),
        drift: {
            let (mut raw, w, h) = crate::camp::paint_mist(120);
            for c in raw.chunks_mut(4) {
                c[..3].copy_from_slice(&WHITE);
            }
            image_of(images, w, h, raw)
        },
    };
    scene.pictures = Some(p.clone());
    p
}

/// Where the cable is over a place on the ground, on one side of the towers or the other.
fn cable(p: (f32, f32), side: f32, ox: f32, oy: f32) -> Vec2 {
    tile_to_world(p.0 - ox, p.1 - oy) + Vec2::new(side * CABLE_OUT, CABLE_UP)
}

/// Lays the resort out when one of its worlds shows, and clears it away when it goes.
pub fn sync_ski(mut commands: Commands, sandbox: Res<SandboxRes>, mut images: ResMut<Assets<Image>>, mut scene: ResMut<SkiScene>) {
    let world = &sandbox.world;
    let here = quarter_of(world);
    if scene.showing == here && (here.is_none() || scene.seed == world.seed) {
        return;
    }
    scene.showing = here;
    scene.seed = world.seed;
    scene.painting = None;
    if let Some(e) = scene.root.take() {
        commands.entity(e).despawn_recursive();
    }
    let Some(which) = here else { return };
    scene.painting = Some(Painting::new(world, which));
    let mut pics = pictures(&mut images, &mut scene);
    let (ox, oy) = ((which.0 * WORLD_W) as f32, (which.1 * WORLD_H) as f32);
    use crate::render::depth;
    let props = resort_props(which);
    for p in &props {
        if !pics.things.iter().any(|x| x.0 == p.thing) {
            let s = draw_thing(p.thing);
            let size = Vec2::new(s.w as f32, s.h as f32) * p.thing.per_px();
            pics.things.push((p.thing, image_of(&mut images, s.w, s.h, s.finish()), size));
        }
    }
    scene.pictures = Some(pics.clone());
    let root = commands
        .spawn((Transform::default(), Visibility::Visible))
        .with_children(|kids| {
            for p in &props {
                let (_, image, size) = pics.things.iter().find(|x| x.0 == p.thing).unwrap().clone();
                let at = tile_to_world(p.x, p.y);
                kids.spawn((
                    Sprite { image, custom_size: Some(size), flip_x: p.flip, ..default() },
                    Transform::from_xyz(at.x, at.y + size.y * 0.5 - 2.0, depth(p.y)),
                ));
            }
            for (n, lift) in LIFTS.iter().enumerate() {
                let feet = lift.towers();
                for &(x, y) in &feet {
                    let Some((lx, ly)) = local(which, x, y) else { continue };
                    let (image, size) = pics.towers[!lift.running as usize].clone();
                    let at = tile_to_world(lx, ly);
                    kids.spawn((
                        Sprite { image, custom_size: Some(size), ..default() },
                        Transform::from_xyz(at.x, at.y + size.y * 0.5 - 2.0, depth(ly)),
                    ));
                }
                let near = |p: (f32, f32)| p.0 > ox - 30.0 && p.0 < ox + WORLD_W as f32 + 30.0 && p.1 > oy - 30.0 && p.1 < oy + WORLD_H as f32 + 30.0;
                for w in feet.windows(2).filter(|w| near(w[0]) && near(w[1])) {
                    for side in [-1.0f32, 1.0] {
                        // The dead lift's cable has parted on one side, high up.
                        if !lift.running && side > 0.0 && w[0].1 < 200.0 && w[0].1 > 150.0 {
                            continue;
                        }
                        let (a, b) = (cable(w[0], side, ox, oy), cable(w[1], side, ox, oy));
                        let (mid, d) = ((a + b) * 0.5, b - a);
                        kids.spawn((
                            Sprite { image: pics.dot.clone(), color: Color::srgb_u8(44, 48, 66), custom_size: Some(Vec2::new(d.length(), 1.1)), ..default() },
                            Transform::from_xyz(mid.x, mid.y, 2.506).with_rotation(Quat::from_rotation_z(d.y.atan2(d.x))),
                        ));
                    }
                }
                let chairs = (lift.length() * 2.0 / CHAIR_GAP).round() as usize;
                for k in 0..chairs {
                    let rider = lift.running && k % 5 == 2;
                    let (image, size) = if lift.cabins { &pics.cabins } else { &pics.chairs }[rider as usize].clone();
                    kids.spawn((
                        Sprite { image, custom_size: Some(size), ..default() },
                        Transform::from_xyz(0.0, 0.0, 2.508),
                        Visibility::Hidden,
                        Riding { lift: n, from: k as f32 / chairs as f32, tall: size.y },
                    ));
                }
            }
            for k in 0..FLAKES {
                let r = |n: i32| hash(k as i32, n, 99);
                kids.spawn((
                    Sprite { image: pics.flake.clone(), custom_size: Some(Vec2::splat(2.0)), ..default() },
                    Transform::from_xyz(0.0, 0.0, 2.9),
                    Flake { at: Vec2::new(r(1), r(2)), fall: 0.7 + r(3) * 0.8, size: 1.6 + r(4) * 2.6 },
                ));
            }
            for k in 0..9 {
                let r = |n: i32| hash(k, n, 100);
                kids.spawn((
                    Sprite { image: pics.drift.clone(), custom_size: Some(Vec2::new(150.0, 40.0) * (2.0 + r(1) * 2.0)), ..default() },
                    Transform::from_xyz(0.0, 0.0, 2.507),
                    Blown { speed: 6.0 + r(2) * 6.0, phase: r(3), y: 14.0 + k as f32 * 15.0 + r(4) * 8.0 },
                ));
            }
        })
        .id();
    scene.root = Some(root);
}

/// Paints the mountain a little each frame, laying each strip down as it's done, so the page
/// never stops for it.
pub fn paint_mountain(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut scene: ResMut<SkiScene>) {
    let Some(root) = scene.root else { return };
    let Some(p) = scene.painting.as_mut() else { return };
    if let Some((first, raw)) = p.work(BUDGET_MS) {
        let image = image_of(&mut images, WORLD_W * PX, STRIP, raw);
        let mid = tile_to_world(WORLD_W as f32 * 0.5, (first as f32 + STRIP as f32 * 0.5) / PX as f32);
        let size = Vec2::new(WORLD_W as f32, STRIP as f32 / PX as f32) * 10.0;
        let e = commands
            .spawn((Sprite { image, custom_size: Some(size), ..default() }, Transform::from_xyz(mid.x, mid.y, 0.5)))
            .id();
        commands.entity(root).add_child(e);
    }
    if p.row >= WORLD_H * PX {
        info!("mountain painted in {:?}", p.started.elapsed());
        scene.painting = None;
    }
}

/// Runs the lifts and the weather. All of it hides while a building's inside fills the view.
#[allow(clippy::type_complexity)]
pub fn animate_ski(
    time: Res<Time>,
    sandbox: Res<SandboxRes>,
    scene: Res<SkiScene>,
    camera: Query<(&Transform, &OrthographicProjection), With<Camera2d>>,
    mut riding: Query<(&Riding, &mut Transform, &mut Visibility), (Without<Camera2d>, Without<Flake>, Without<Blown>)>,
    mut flakes: Query<(&Flake, &mut Transform, &mut Sprite), (Without<Camera2d>, Without<Riding>, Without<Blown>)>,
    mut blown: Query<(&Blown, &mut Transform, &mut Sprite), (Without<Camera2d>, Without<Riding>, Without<Flake>)>,
    mut vis: Query<&mut Visibility, Without<Riding>>,
    mut report_in: Local<f32>,
) {
    let (Some(root), Some(which)) = (scene.root, scene.showing) else { return };
    let inside = sandbox.selected_home.is_some();
    if let Ok(mut v) = vis.get_mut(root) {
        let want = if inside { Visibility::Hidden } else { Visibility::Visible };
        if *v != want {
            *v = want;
        }
    }
    let t = time.elapsed_secs();
    *report_in -= time.delta_secs();
    if *report_in <= 0.0 {
        *report_in = 1.0;
        let done = scene.painting.as_ref().map_or(100, |p| p.row * 100 / (WORLD_H * PX));
        wb_report_ski(&format!("part={},{}|painted={done}%", which.0, which.1));
    }
    if inside {
        return;
    }
    let (ox, oy) = ((which.0 * WORLD_W) as f32, (which.1 * WORLD_H) as f32);
    for (r, mut tf, mut v) in &mut riding {
        let lift = &LIFTS[r.lift];
        let moved = if lift.running { t * LIFT_SPEED / (lift.length() * 2.0) } else { 0.0 };
        let round = (r.from + moved).fract();
        // Up one side, down the other, and across at the stations.
        let (along, side) = if round < 0.5 { (round * 2.0, 1.0f32) } else { (2.0 - round * 2.0, -1.0) };
        let turn = (along.min(1.0 - along) * lift.length() / 1.6).min(1.0);
        let p = lift.at(along);
        let here = local(which, p.0, p.1);
        let want = if here.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
        if here.is_some() {
            let at = cable(p, side * turn, ox, oy);
            let gust = (t * if lift.running { 1.6 } else { 0.9 } + r.from * 40.0).sin() * if lift.running { 0.05 } else { 0.11 };
            tf.rotation = Quat::from_rotation_z(gust);
            let hang = r.tall * 0.5;
            tf.translation.x = at.x + gust.sin() * hang;
            tf.translation.y = at.y - gust.cos() * hang;
        }
    }
    if let Ok((cam, view)) = camera.get_single() {
        let area = view.area.size().max(Vec2::splat(1.0));
        let c = cam.translation.truncate();
        for (f, mut tf, mut s) in &mut flakes {
            let sway = (t * 0.8 * f.fall + f.at.x * 30.0).sin() * 0.012;
            let x = f.at.x + t * 0.03 * f.fall + sway - c.x / area.x;
            let y = f.at.y + t * 0.075 * f.fall + c.y / area.y;
            tf.translation.x = c.x + (x.rem_euclid(1.0) - 0.5) * area.x;
            tf.translation.y = c.y - (y.rem_euclid(1.0) - 0.5) * area.y;
            s.custom_size = Some(Vec2::splat(f.size * view.scale.max(0.2) * 1.5));
        }
    }
    for (b, mut tf, mut s) in &mut blown {
        let across = (b.phase + t * b.speed / 280.0).fract();
        let at = tile_to_world(-20.0 + across * 280.0, b.y + (t * 0.2 + b.phase * 9.0).sin() * 2.0);
        tf.translation.x = at.x;
        tf.translation.y = at.y;
        let edge = (across.min(1.0 - across) * 8.0).min(1.0);
        s.color = Color::srgba(1.0, 1.0, 1.0, edge * (0.8 + 0.2 * (t * 0.4 + b.phase * 20.0).sin()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use worldbox_core::village::{ski_resort::RESORT_SLUGS, Spot};

    fn save(name: &str, s: &Sheet) {
        let inked = (0..s.h as i32).flat_map(|y| (0..s.w as i32).map(move |x| (x, y))).filter(|&(x, y)| s.get(x, y).is_some()).count();
        assert!(inked * 7 > s.w * s.h, "{name} is nearly empty");
        if let Ok(dir) = std::env::var("ART_OUT") {
            std::fs::write(format!("{dir}/sthing-{name}-{}x{}.rgba", s.w, s.h), s.finish()).unwrap();
        }
    }

    #[test]
    fn the_things_on_the_mountain_are_painted() {
        let mut seen = Vec::new();
        for (_, which) in RESORT_SLUGS {
            for p in resort_props(which) {
                if !seen.contains(&p.thing) {
                    seen.push(p.thing);
                    save(&format!("{:?}", p.thing).replace(['(', ')'], "_"), &draw_thing(p.thing));
                }
            }
        }
        assert!(seen.len() > 20, "{}", seen.len());
        for v in 0..FIRS {
            save(&format!("Fir{v}"), &draw_fir(v));
        }
        for k in [false, true] {
            save(&format!("Tower{k}"), &draw_tower(k));
            save(&format!("Chair{k}"), &draw_chair(k));
            save(&format!("Cabin{k}"), &draw_cabin(k));
        }
    }

    #[test]
    fn the_mountain_is_painted_strip_by_strip() {
        let world = World::generate_area(7, Spot::from_slug("deer-creek").unwrap());
        let mut p = Painting::new(&world, (0, 1));
        let (mut strips, mut raw) = (0, Vec::new());
        while p.row < WORLD_H * PX {
            if let Some((first, strip)) = p.work(1000) {
                assert_eq!((first, strip.len()), (strips * STRIP, WORLD_W * PX * STRIP * 4));
                strips += 1;
                raw.extend(strip);
            }
        }
        assert_eq!(strips * STRIP, WORLD_H * PX);
        let covered = raw.chunks(4).filter(|c| c[3] > 0).count();
        assert!(covered * 100 > raw.len() / 4 * 80, "mostly snow");
        println!("painted in {:?}", p.started.elapsed());
        if let Ok(dir) = std::env::var("ART_OUT") {
            std::fs::write(format!("{dir}/sground-{}x{}.rgba", WORLD_W * PX, WORLD_H * PX), raw).unwrap();
        }
    }
}

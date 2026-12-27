//! The Pacific coast along the bottom row of the map (core village/coast.rs): bluffs, beaches,
//! dunes, the creek canyon and the pier painted over the ground, and the ocean itself, which never
//! stops moving: swells come in from the south, stand up, break, and run up the sand.
//! What stands and lives about it is in coast_life.rs.
//! Scenery only, drawn by each viewer's page, like the mountain (ski.rs).

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::utils::Instant;
use worldbox_core::village::coast::{
    canyon, goldness, off_fresh_water, rocks, shore, stretch_of, Canyon, Shore, ELK_PRAIRIE, FERN_CANYON,
    JUNIPER_FLATS, LAGOON, MILL_CREEK, OLD_ORCHARD, PIER, PIER_HEAD, STEPS, WATERFALL,
};
use worldbox_core::{TileKind, World, WORLD_H, WORLD_W};

use crate::coast_life;
use crate::nephilim::{fbm, hash, image_of, tile_to_world};
use crate::SandboxRes;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
export function wb_report_coast(s) { if (typeof window !== 'undefined') window.__wbCoast = String(s); }
"#)]
extern "C" {
    fn wb_report_coast(s: &str);
}
#[cfg(not(target_arch = "wasm32"))]
fn wb_report_coast(_s: &str) {}

/// Pixels per tile of the ground and the sea, and how many rows of them make one strip.
pub(crate) const PX: usize = 8;
const STRIP: usize = 60;
/// How long to spend painting each frame, and moving the sea.
const BUDGET_MS: u128 = 14;
const SEA_BUDGET_MS: f32 = 4.0;
/// Pictures of the sea a second.
const SEA_FPS: f32 = 12.0;
/// One piece of the sea, in tiles.
const PIECE: (usize, usize) = (40, 10);

const TW: f32 = WORLD_W as f32;

type Rgb = [f32; 3];

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn lift(c: Rgb, by: f32) -> Rgb {
    c.map(|v| v + by)
}

fn opaque(c: Rgb) -> [u8; 4] {
    let [r, g, b] = c.map(|v| v.clamp(0.0, 255.0) as u8);
    [r, g, b, 255]
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ---------------------------------------------------------------------------
// The sea
// ---------------------------------------------------------------------------

/// Seconds from one wave to the next.
pub(crate) const PERIOD: f32 = 7.6;
/// How far up the sand the biggest of them runs, in tiles.
const RUN: f32 = 2.7;
/// The table of what the sea looks like has a column for every eighth of a tile out from the
/// shore, from this far up the sand, and a row for how late the waves come there.
const INLAND: f32 = 4.0;
const OUTS: usize = 512;
const LATES: usize = 32;

/// How many waves there are between the shore and a spot this far out: closer together as it shoals.
fn waves_out(d: f32) -> f32 {
    (1.0 + 0.0489 * d.max(0.0)).ln() / 0.24
}

/// How far up the sand the water has got, this far (0 to 1) through a wave.
fn wash(p: f32) -> f32 {
    if p < 0.28 {
        let k = p / 0.28;
        RUN * (1.0 - (1.0 - k) * (1.0 - k))
    } else {
        RUN * (1.0 - smooth((p - 0.28) / 0.64))
    }
}

/// How late the waves come at a place along the coast, 0 to 1.
fn lateness(wx: f32, y: f32) -> f32 {
    let n = fbm(wx * 0.021, y * 0.03, 301) * 0.8 + fbm(wx * 0.09, y * 0.09, 304) * 0.2;
    ((n - 0.5) * 2.1 + 0.5).clamp(0.0, 0.999)
}

/// Where in the wave a place is at the water's edge just now.
fn beat(t: f32, late: f32) -> f32 {
    (t / PERIOD + late * 0.6).rem_euclid(1.0)
}

/// How far up the sand the water is now at a place along the coast.
pub(crate) fn wash_at(t: f32, wx: f32, y: f32) -> f32 {
    wash(beat(t, lateness(wx, y)))
}

/// How far behind the first of the waves they come at a place `out` tiles off the shore, in waves:
/// time in waves plus this is a whole number just as a crest goes by.
pub(crate) fn behind(wx: f32, y: f32, out: f32) -> f32 {
    lateness(wx, y) * 0.6 + waves_out(out)
}

#[derive(Clone, Copy, Default)]
struct Look {
    base: [u8; 4],
    over: [u8; 4],
    /// The laciness below which `over` shows instead of `base`.
    level: u8,
}

/// The sea by depth, shallow to deep.
const DEPTHS: [(f32, Rgb); 8] = [
    (1.0, [160.0, 200.0, 186.0]),
    (2.4, [122.0, 184.0, 180.0]),
    (4.6, [86.0, 158.0, 168.0]),
    (8.0, [60.0, 132.0, 154.0]),
    (13.0, [46.0, 112.0, 144.0]),
    (20.0, [38.0, 96.0, 132.0]),
    (32.0, [31.0, 82.0, 120.0]),
    (f32::MAX, [25.0, 70.0, 108.0]),
];

/// What the sea looks like at time `t`, everywhere it can be.
fn looks(t: f32, out: &mut Vec<Look>) {
    out.clear();
    out.reserve(LATES * OUTS);
    let byte = |c: Rgb, a: f32| {
        let [r, g, b] = c.map(|v| v.clamp(0.0, 255.0) as u8);
        [r, g, b, a.clamp(0.0, 255.0) as u8]
    };
    for late in 0..LATES {
        let late = late as f32 / LATES as f32;
        let now = t / PERIOD + late * 0.6;
        let p0 = now.rem_euclid(1.0);
        let up = wash(p0);
        for k in 0..OUTS {
            let d = k as f32 / 8.0 - INLAND;
            out.push(if d < 0.0 {
                let e = -d;
                if e < up {
                    let behind = up - e;
                    if behind < 0.24 {
                        Look { base: byte([246.0, 250.0, 246.0], 255.0), over: [255; 4], level: 0 }
                    } else {
                        // A thin film, lace on it, thinning as it draws back.
                        let film = 178.0 - behind * 6.0 - if p0 > 0.4 { 30.0 } else { 0.0 };
                        let lace = 190.0 * (-behind * 0.55).exp() * if p0 > 0.4 { 0.62 } else { 1.0 };
                        Look { base: byte([164.0, 198.0, 186.0], film), over: byte([240.0, 248.0, 244.0], 236.0), level: lace as u8 }
                    }
                } else if e < RUN + 0.5 {
                    // Sand still wet from the last one.
                    let dry = ((e - up) / (RUN + 0.5 - up)).clamp(0.0, 1.0);
                    let shine = (1.0 - (e - up) * 1.6).clamp(0.0, 1.0);
                    let c = mix([96.0, 78.0, 58.0], [150.0, 162.0, 158.0], shine * 0.7);
                    Look { base: byte(c, 96.0 * (1.0 - dry * 0.8)), over: [0; 4], level: 0 }
                } else {
                    Look::default()
                }
            } else {
                let p = (now + waves_out(d)).rem_euclid(1.0);
                let depth = DEPTHS.iter().find(|b| d < b.0).unwrap().1;
                // Bigger as it comes in to break.
                let tall = (1.15 - d / 44.0).clamp(0.3, 1.0);
                let breaking = smooth((8.6 + (late * 40.0).sin() * 1.4 - d) / 2.2);
                let face = smooth((p - 0.84) / 0.13);
                let back = (1.0 - p / 0.34).clamp(0.0, 1.0);
                let mut c = mix(depth, [22.0, 76.0, 96.0], face * 0.42 * tall);
                c = lift(c, back * back * 20.0 * tall);
                let a = if d < 1.0 { 214.0 + d * 41.0 } else { 255.0 };
                let (mut level, mut over) = (0.0f32, [236.0, 247.0, 244.0]);
                if breaking > 0.02 {
                    let roller = 0.13 * breaking;
                    if p < roller {
                        level = 255.0;
                        over = if p < roller * 0.72 { [250.0, 253.0, 251.0] } else { [206.0, 230.0, 230.0] };
                    } else {
                        let since = p - roller;
                        level = 178.0 * breaking * (-since * 2.7).exp() + 26.0 * smooth((2.4 - d) / 2.4);
                        over = mix([236.0, 247.0, 244.0], [190.0, 222.0, 220.0], since * 1.5);
                    }
                }
                if d > 6.5 && p < 0.07 {
                    // Out at sea just a broken line of light along each crest.
                    let set = 0.5 + 0.5 * (late * 25.0 + (now + waves_out(d)).floor() * 2.4).sin();
                    let glint = 118.0 * (1.0 - p / 0.07) * set * tall;
                    if glint > level {
                        level = glint;
                        over = lift(depth, 62.0);
                    }
                }
                Look { base: byte(c, a), over: byte(over, 255.0), level: level.clamp(0.0, 255.0) as u8 }
            });
        }
    }
}

/// Lace: thin wandering lines, 256 by 256 and joining up with itself all round. Low along the lines.
fn lace() -> Vec<u8> {
    let wrap = |x: f32, y: f32, cells: i32, salt: u32| {
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (smooth(x - x0), smooth(y - y0));
        let h = |i: i32, j: i32| hash(i.rem_euclid(cells), j.rem_euclid(cells), salt);
        let (i, j) = (x0 as i32, y0 as i32);
        let (a, b, c, d) = (h(i, j), h(i + 1, j), h(i, j + 1), h(i + 1, j + 1));
        a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy
    };
    (0..256 * 256)
        .map(|k| {
            let (x, y) = ((k % 256) as f32, (k / 256) as f32);
            let bend = (wrap(x / 32.0, y / 32.0, 8, 320) - 0.5) * 14.0;
            let (u, v) = (x + bend, y + bend * 0.7);
            let line = |s: f32, salt: u32| (wrap(u / s, v / s, (256.0 / s) as i32, salt) * 2.0 - 1.0).abs();
            let n = line(16.0, 321).min(line(8.0, 322) * 1.5) * 0.9 + hash(x as i32 / 2, y as i32 / 2, 323) * 0.16;
            (n * 250.0).clamp(1.0, 254.0) as u8
        })
        .collect()
}

/// For each spot of `on` (true where it holds), how far it is to the nearest spot where it doesn't
/// (after Felzenszwalb and Huttenlocher), on a `w` by `h` grid.
fn off_edge(w: usize, h: usize, on: impl Fn(usize, usize) -> bool) -> Vec<f32> {
    const FAR: f32 = 1e9;
    let mut f: Vec<f32> = (0..w * h).map(|i| if on(i % w, i / w) { FAR } else { 0.0 }).collect();
    let n = w.max(h);
    let (mut line, mut d) = (vec![0.0f32; n], vec![0.0f32; n]);
    let (mut v, mut z) = (vec![0usize; n], vec![0.0f32; n + 1]);
    let mut pass = |line: &[f32], d: &mut [f32], n: usize| {
        let mut k = 0;
        v[0] = 0;
        z[0] = -FAR;
        z[1] = FAR;
        for q in 1..n {
            loop {
                let p = v[k];
                let s = ((line[q] + (q * q) as f32) - (line[p] + (p * p) as f32)) / (2.0 * (q as f32 - p as f32));
                if s <= z[k] && k > 0 {
                    k -= 1;
                    continue;
                }
                if s > z[k] {
                    k += 1;
                }
                v[k] = q;
                z[k] = s;
                z[k + 1] = FAR;
                break;
            }
        }
        let mut k = 0;
        for (q, o) in d.iter_mut().enumerate().take(n) {
            while z[k + 1] < q as f32 {
                k += 1;
            }
            let e = q as f32 - v[k] as f32;
            *o = e * e + line[v[k]];
        }
    };
    for x in 0..w {
        for y in 0..h {
            line[y] = f[y * w + x];
        }
        pass(&line, &mut d, h);
        for y in 0..h {
            f[y * w + x] = d[y];
        }
    }
    for y in 0..h {
        line[..w].copy_from_slice(&f[y * w..(y + 1) * w]);
        pass(&line, &mut d, w);
        for x in 0..w {
            f[y * w + x] = d[x].sqrt();
        }
    }
    f
}

/// How far out from the shore everywhere is, in tiles, two spots to the tile: below 0 on land.
struct Out {
    w: usize,
    h: usize,
    off: Vec<f32>,
}

const FINE: usize = 3;

impl Out {
    fn new(part: usize) -> Out {
        // A margin either side, so the shore off the edge of the map counts too.
        let pad = 12 * FINE;
        let (w, h) = (WORLD_W * FINE + pad * 2, (WORLD_H + 6) * FINE);
        let rows: Vec<f32> = (0..w)
            .map(|i| shore(part as f32 * TW + (i as f32 - pad as f32 + 0.5) / FINE as f32).water * FINE as f32)
            .collect();
        let sea = |x: usize, y: usize| y as f32 + 0.5 >= rows[x];
        let (a, b) = (off_edge(w, h, sea), off_edge(w, h, |x, y| !sea(x, y)));
        let off = a.iter().zip(&b).map(|(a, b)| if *a > 0.0 { (a - 0.5) / FINE as f32 } else { (0.5 - b) / FINE as f32 });
        Out { w, h, off: off.collect() }
    }

    fn at(&self, x: f32, y: f32) -> f32 {
        let (u, v) = ((x + 12.0) * FINE as f32 - 0.5, y * FINE as f32 - 0.5);
        let (i, j) = ((u.max(0.0) as usize).min(self.w - 2), (v.max(0.0) as usize).min(self.h - 2));
        let (fx, fy) = ((u - i as f32).clamp(0.0, 1.0), (v - j as f32).clamp(0.0, 1.0));
        let a = &self.off[j * self.w + i..];
        let (p, q, r, s) = (a[0], a[1], a[self.w], a[self.w + 1]);
        p + (q - p) * fx + (r - p) * fy + (p - q - r + s) * fx * fy
    }
}

/// Nothing of the sea ever shows at this pixel.
const NEVER: u16 = u16::MAX;

/// One piece of the sea: its picture, and for every pixel which look it has and how near a rock.
struct Piece {
    image: Handle<Image>,
    /// Its middle, for telling whether it's in view.
    mid: Vec2,
    which: Vec<u16>,
    rock: Vec<u8>,
    x0: usize,
    y0: usize,
    /// The last picture of the sea it was drawn for.
    shown: u32,
}

struct Sea {
    pieces: Vec<Piece>,
    looks: Vec<Look>,
    lace: Vec<u8>,
    tick: u32,
    next: usize,
}

// ---------------------------------------------------------------------------
// The land
// ---------------------------------------------------------------------------

const GOLD_ROCK: [Rgb; 6] =
    [[92.0, 62.0, 50.0], [132.0, 92.0, 62.0], [170.0, 122.0, 74.0], [200.0, 152.0, 92.0], [222.0, 182.0, 118.0], [238.0, 208.0, 150.0]];
const DARK_ROCK: [Rgb; 6] =
    [[44.0, 42.0, 50.0], [66.0, 62.0, 68.0], [90.0, 84.0, 86.0], [114.0, 106.0, 102.0], [138.0, 128.0, 118.0], [164.0, 152.0, 136.0]];

/// Rock for a place along the coast: dark to light, 0 to 5.
pub(crate) fn rock_colour(gold: f32, light: f32) -> [f32; 3] {
    let k = light.clamp(0.0, 5.0) as usize;
    mix(DARK_ROCK[k], GOLD_ROCK[k], gold)
}

/// Caves the sea has worn at the foot of the cliffs: where along the whole coast, half how wide,
/// and how high.
const CAVES: [(f32, f32, f32); 9] = [
    (66.0, 2.4, 3.4), (92.0, 1.5, 2.2), (101.0, 2.8, 4.0), (232.0, 2.0, 3.0), (474.0, 1.8, 2.8), (709.0, 3.0, 4.2), (725.0, 1.8, 2.8),
    (1401.0, 2.4, 3.6), (1612.0, 2.6, 3.8),
];

const PIER_X: (f32, f32) = (PIER.0 - 0.9, PIER.0 + 1.9);

/// The ground's picture while it is being painted, a strip at a time, and the sea's with it.
struct Painting {
    part: usize,
    grass: Rgb,
    /// The shore and the canyon over each column of pixels.
    shores: Vec<Shore>,
    canyons: Vec<Option<Canyon>>,
    /// The furthest inland anything is painted over each column.
    top: Vec<f32>,
    /// How far each column is into the dunes: 0 where there's a bluff, 1 well away from one.
    dunes: Vec<f32>,
    out: Out,
    rocks: Vec<worldbox_core::village::coast::Rock>,
    path: Vec<f32>,
    row: usize,
    strip: Vec<u8>,
    started: Instant,
}

impl Painting {
    fn new(world: &World, part: usize, grass: [u8; 3]) -> Self {
        let col = |i: usize| (i as f32 + 0.5) / PX as f32;
        let shores: Vec<Shore> = (0..WORLD_W * PX).map(|i| shore(part as f32 * TW + col(i))).collect();
        let canyons: Vec<_> = (0..WORLD_W * PX).map(|i| canyon(part, col(i))).collect();
        let top = shores
            .iter()
            .zip(&canyons)
            .map(|(s, c)| {
                let t = if part == ELK_PRAIRIE { 12.0 } else { s.edge - 17.0 };
                c.map_or(t, |c| t.min(c.rim - 3.0))
            })
            .collect();
        let flat: Vec<bool> = (-14..WORLD_W as i32 + 14).map(|x| shore((part * WORLD_W) as f32 + x as f32 + 0.5).rise() < 1.0).collect();
        let dunes = (0..WORLD_W * PX)
            .map(|i| {
                let x = i as f32 / PX as f32 + 14.0;
                let near = flat.iter().enumerate().filter(|(_, f)| !**f).map(|(k, _)| (k as f32 + 0.5 - x).abs() - 0.5);
                smooth(near.fold(f32::MAX, f32::min) / 13.0)
            })
            .collect();
        Painting {
            part,
            grass: grass.map(f32::from),
            shores,
            canyons,
            top,
            dunes,
            out: Out::new(part),
            rocks: rocks(part).collect(),
            path: world.tiles.iter().map(|&t| (t == TileKind::Path) as u8 as f32).collect(),
            row: 0,
            strip: Vec::with_capacity(WORLD_W * PX * STRIP * 4),
            started: Instant::now(),
        }
    }

    fn is_path(&self, x: f32, y: f32) -> bool {
        x >= 0.0 && y >= 0.0 && x < TW && y < WORLD_H as f32 && self.path[y as usize * WORLD_W + x as usize] > 0.5
    }

    /// How far into a path a place is: 1 in the middle of one, 0 off it.
    fn trodden(&self, x: f32, y: f32) -> f32 {
        let (u, v) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
        let (i, j) = (u as usize, v as usize);
        let at = |i: usize, j: usize| self.path[j.min(WORLD_H - 1) * WORLD_W + i.min(WORLD_W - 1)];
        let (fx, fy) = (u.fract(), v.fract());
        (at(i, j) * (1.0 - fx) + at(i + 1, j) * fx) * (1.0 - fy) + (at(i, j + 1) * (1.0 - fx) + at(i + 1, j + 1) * fx) * fy
    }

    /// Rough grass near the sea, as the base map's meadows but paler and tufted.
    fn turf(&self, wx: f32, x: f32, y: f32, px: i32, py: i32) -> Rgb {
        let dry = [206.0, 186.0, 112.0];
        let gold = worldbox_core::norcal::meadow_gold(x.max(0.0) as usize, y.max(0.0) as usize);
        let n = fbm(wx * 0.22, y * 0.22, 330);
        let prairie = if self.part == ELK_PRAIRIE { 0.34 } else if self.part == JUNIPER_FLATS { 0.22 } else { 0.1 };
        let mut c = mix(self.grass, dry, gold * 0.8 + prairie + (n - 0.5) * 0.9);
        // Blades: short upright strokes, lit on one side.
        let (cx, cy) = (px.div_euclid(3), (py + (hash(px.div_euclid(3), 7, 331) * 5.0) as i32).div_euclid(5));
        let blade = hash(cx, cy, 332);
        if blade < 0.34 {
            let inside = px.rem_euclid(3);
            c = lift(c, if inside == 1 { 17.0 } else if inside == 2 { -15.0 } else { 0.0 });
        }
        lift(c, (hash(px, py, 333) - 0.5) * 9.0)
    }

    /// Flowers in the turf: ice plant spilling over the edge, poppies further back.
    fn flowers(&self, wx: f32, y: f32, back: f32, px: i32, py: i32) -> Option<Rgb> {
        let h = hash(px.div_euclid(2), py.div_euclid(2), 335);
        let mat = fbm(wx * 0.19, y * 0.25, 336) - (back - 1.0).max(0.0) * 0.045;
        if mat > 0.6 {
            // A mat of fat green leaves, starred with magenta.
            return Some(if h < 0.13 {
                [226.0, 74.0, 152.0]
            } else if h < 0.17 {
                [250.0, 214.0, 96.0]
            } else if h < 0.5 {
                [96.0, 138.0, 74.0]
            } else {
                [74.0, 112.0, 66.0]
            });
        }
        let field = fbm(wx * 0.12, y * 0.16, 337);
        if field > 0.6 && h < (field - 0.6) * 1.3 {
            return Some(if hash(px / 2, py / 2, 338) < 0.8 { [240.0, 142.0, 44.0] } else { [250.0, 184.0, 70.0] });
        }
        None
    }

    fn sand(&self, wx: f32, x: f32, y: f32, s: &Shore, px: i32, py: i32) -> Rgb {
        let dune = self.dunes[px as usize];
        let gold = goldness(wx);
        let n = fbm(wx * 0.32, y * 0.5, 340);
        let mut c = mix([222.0, 208.0, 176.0], [238.0, 218.0, 172.0], gold * 0.7 + 0.2);
        c = lift(c, if n > 0.6 { 9.0 } else if n < 0.4 { -11.0 } else { 0.0 });
        if dune > 0.0 {
            // Dunes: long ridges lying across the wind, sharp on the lee side.
            let deep = ((s.water - y) / 7.0 - 0.5).clamp(0.0, 1.0) * dune;
            let ridge = |u: f32, v: f32| 1.0 - (fbm(u * 0.075 + v * 0.05, v * 0.17, 342) * 2.0 - 1.0).abs() * 2.0;
            let slope = (ridge(wx + 0.5, y) - ridge(wx - 0.5, y)) * 1.3 + (ridge(wx, y + 0.4) - ridge(wx, y - 0.4)) * 1.6;
            let shade = (slope * 7.0).clamp(-1.0, 1.0) * deep;
            c = lift(c, if shade > 0.55 { 12.0 } else if shade > 0.2 { 5.0 } else if shade < -0.6 { -34.0 } else if shade < -0.25 { -19.0 } else { 0.0 });
        }
        // Wind ripples in patches.
        if n > 0.52 && (y * 2.4 + fbm(wx * 0.5, y * 0.5, 341) * 3.0).rem_euclid(1.0) < 0.2 {
            c = lift(c, -9.0);
        }
        let up = s.water - y;
        // Damp, then wet, down toward the water.
        let line = up + (fbm(wx * 0.4, 3.0, 343) - 0.5) * 1.6;
        if line < 1.4 {
            c = mix(c, [168.0, 144.0, 108.0], 0.72);
        } else if line < 3.0 {
            c = mix(c, [190.0, 164.0, 124.0], 0.55);
        }
        // What the last high tide left: weed, shells, sticks.
        let h = hash(px, py, 344);
        let wrack = (up - 3.6 - (fbm(wx * 0.3, 9.0, 345) - 0.5) * 2.4).abs();
        if wrack < 0.3 && hash(px / 2, py / 2, 346) < 0.42 {
            return [92.0, 84.0, 52.0];
        }
        if h < 0.0016 {
            return [252.0, 246.0, 234.0];
        }
        if hash(px / 2, py / 2, 347) < 0.004 {
            return [168.0, 154.0, 138.0];
        }
        // The bluff's shadow along its foot, and what has crumbled off it.
        let below = y - s.foot;
        if s.rise() >= 1.0 {
            let scree = 0.5 + fbm(wx * 0.7, 5.0, 348) * 1.6;
            if below < scree && hash(px.div_euclid(3), py.div_euclid(3), 349) < 0.55 * (1.0 - below / scree) {
                return rock_colour(gold, 1.4 + hash(px.div_euclid(3), py.div_euclid(3), 350) * 2.6);
            }
            if below < 0.9 {
                c = lift(c, -26.0 * (1.0 - below / 0.9));
            }
        }
        // Trodden, where the path crosses it.
        let trod = self.trodden(x, y);
        if trod > 0.45 && hash(px.div_euclid(3), py.div_euclid(2), 351) < 0.3 {
            c = lift(c, -20.0);
        }
        c
    }

    /// The face of the bluff, `h` tiles over its foot.
    fn cliff(&self, wx: f32, y: f32, s: &Shore, col: usize, px: i32, py: i32) -> Rgb {
        let (h, high) = (s.foot - y, s.rise().max(0.5));
        let t = h / high;
        let gold = goldness(wx);
        let (a, b) = (col.saturating_sub(9), (col + 9).min(self.shores.len() - 1));
        // Turned to the west it's lit; turned away, in shade.
        let turn = |f: fn(&Shore) -> f32| (f(&self.shores[b]) - f(&self.shores[a])) / ((b - a) as f32 / PX as f32);
        let lean = turn(|s| s.foot) * (1.0 - t) + turn(|s| s.edge) * t;
        let flute = |u: f32| fbm(u * 0.9 + fbm(u * 0.2, h * 0.3, 361) * 1.6, h * 0.1, 360);
        let grain = hash(px.div_euclid(2), py, 362);
        let bed = fbm(wx * 0.05 + 3.0, h * 0.85 + fbm(wx * 0.14, 1.0, 364) * 1.8, 363);
        let mut light = 2.7 + lean.clamp(-1.4, 1.4) * 0.75 + (flute(wx + 0.3) - flute(wx - 0.3)) * 11.0 + (bed - 0.5) * 3.4 + (grain - 0.5) * 0.9;
        // Hard beds stand out as ledges, a dark line under each.
        let ledge = (h * 0.62 + fbm(wx * 0.11, 2.0, 365) * 2.6).rem_euclid(1.0);
        if ledge < 0.1 {
            light -= 1.3;
        } else if ledge < 0.24 {
            light += 0.7;
        }
        light += (t - 0.5) * 0.8;
        if h < 1.1 && s.rocky > 0.35 {
            // Where the sea reaches it: black with weed, then a pale line of barnacles.
            return if h < 0.6 + (bed - 0.5) * 0.7 {
                if grain < 0.3 { [50.0, 66.0, 46.0] } else { [38.0, 42.0, 44.0] }
            } else {
                mix(rock_colour(gold, light - 1.2), [70.0, 72.0, 68.0], 0.5)
            };
        }
        for (cx, half, up) in CAVES {
            let (dx, dy) = ((wx - cx) / half, h / up);
            let d = dx * dx + dy * dy;
            if d < 1.0 {
                return if d > 0.8 && dx < 0.0 { rock_colour(gold, 1.0) } else if h < 0.7 { [24.0, 44.0, 56.0] } else { [18.0, 18.0, 26.0] };
            }
        }
        let below_top = y - s.edge;
        if below_top < 0.55 + fbm(wx * 0.8, 1.0, 366) * 0.5 {
            // Soil, with roots hanging out of it.
            return if grain < 0.2 { [70.0, 52.0, 40.0] } else { mix([104.0, 74.0, 52.0], rock_colour(gold, 2.0), 0.3) };
        }
        let green = fbm(wx * 0.33, h * 0.5, 367);
        if green > 0.6 + 0.05 * gold && ledge < 0.5 && grain > 0.25 {
            return if hash(px.div_euclid(2), py.div_euclid(2), 368) < 0.06 { [226.0, 74.0, 152.0] } else { [88.0 + 30.0 * grain, 118.0 + 22.0 * grain, 68.0] };
        }
        rock_colour(gold, light)
    }

    /// Timber steps down the bluff, if there's a flight here.
    fn stairs(&self, x: f32, y: f32, s: &Shore) -> Option<Rgb> {
        let k = *STEPS[self.part].iter().find(|&&k| (x - k as f32 - 0.5).abs() < 1.35)? as f32 + 0.5;
        if y < s.edge - 0.7 || y > s.foot + 0.5 {
            return None;
        }
        let dx = x - k;
        if dx.abs() > 1.1 {
            // Posts and a handrail.
            return Some(if (y * 0.9).rem_euclid(1.0) < 0.3 { [84.0, 62.0, 46.0] } else { [140.0, 108.0, 76.0] });
        }
        let tread = (y * 2.0).rem_euclid(1.0);
        Some(if tread < 0.26 { [92.0, 68.0, 50.0] } else if tread < 0.42 { [206.0, 172.0, 124.0] } else { [176.0, 140.0, 98.0] })
    }

    /// The ferny wall, the floor and the near rim of the canyon.
    fn canyon(&self, c: &Canyon, x: f32, y: f32, px: i32, py: i32) -> Option<Rgb> {
        if y < c.rim - 0.5 || y > c.near + 1.5 {
            return None;
        }
        // At its mouth the gravel gives out bit by bit into the sand of the beach.
        let s = &self.shores[px as usize];
        let mouth = (x - 78.0) / 17.0 + (fbm(x * 0.35, y * 0.35, 369) - 0.5) * 1.5 + (hash(px.div_euclid(2), py.div_euclid(2), 368) - 0.5) * 0.25;
        let beach = |t: f32| (y > c.foot && t < 0.5).then(|| self.sand(self.part as f32 * TW + x, x, y, s, px, py));
        let grain = hash(px, py, 370);
        if y < c.rim {
            return Some(lift([78.0, 122.0, 58.0], if grain < 0.4 { 18.0 } else { 0.0 }));
        }
        if y < c.foot {
            let high = (c.foot - c.rim).max(0.5);
            let t = (c.foot - y) / high;
            // The fall at its head.
            let (dx, wide) = ((x - WATERFALL.0).abs(), 0.95 + (1.0 - t) * 0.35);
            if dx < wide {
                let streak = hash(px, 3, 371) * 0.7 + fbm(x * 3.0, y * 0.5, 372) * 0.5;
                return Some(if dx > wide - 0.2 { [70.0, 116.0, 122.0] } else if streak > 0.66 { [240.0, 249.0, 250.0] } else if streak > 0.4 { [186.0, 220.0, 226.0] } else { [128.0, 180.0, 194.0] });
            }
            let bare = fbm(x * 0.4, y * 0.6, 373);
            if bare < 0.31 {
                // Wet rock, where nothing has got a hold.
                return Some(lift([66.0, 66.0, 58.0], if grain < 0.3 { 14.0 } else { -4.0 }));
            }
            // Fronds: arching strokes hung in rows, each row over the one below.
            let row = (y * 1.5 + fbm(x * 0.5, 1.0, 374) * 1.4).floor();
            let down = (y * 1.5 + fbm(x * 0.5, 1.0, 374) * 1.4).fract();
            let u = x * 1.15 + row * 0.47 + hash(row as i32, 5, 375);
            let (k, across) = (u.floor(), u.fract() - 0.5);
            let tone = hash(k as i32, row as i32, 376);
            let spine = (across.abs() * 2.0 - (1.0 - down) * 0.92).abs();
            let mut l = 1.6 + tone * 1.7 - down * 1.1;
            if across.abs() * 2.0 > 1.02 - down * 0.3 {
                l -= 1.5;
            } else if spine < 0.2 {
                l += 1.0;
            } else if ((across.abs() + down * 0.5) * 11.0).rem_euclid(1.0) < 0.4 {
                l -= 0.7;
            }
            // Dim at the bottom, and up under the overhang.
            l -= (0.3 - t).max(0.0) * 3.2 + (t - 0.9).max(0.0) * 9.0;
            const FERN: [Rgb; 6] =
                [[18.0, 40.0, 32.0], [30.0, 64.0, 42.0], [46.0, 92.0, 52.0], [70.0, 124.0, 60.0], [104.0, 158.0, 74.0], [148.0, 194.0, 96.0]];
            return Some(FERN[l.clamp(0.0, 5.0) as usize]);
        }
        if y < c.near {
            // Gravel and leaf litter, in the shade of both walls.
            let n = fbm(x * 0.6, y * 0.8, 378);
            let stone = hash(px.div_euclid(3), py.div_euclid(2), 379);
            let mut g = if stone < 0.2 { [132.0, 130.0, 122.0] } else if stone > 0.86 { [104.0, 98.0, 88.0] } else if n > 0.58 { [96.0, 104.0, 68.0] } else { [124.0, 108.0, 84.0] };
            if self.trodden(x, y) > 0.5 {
                g = mix(g, [158.0, 134.0, 100.0], 0.6);
            }
            let deep = smooth((x - 80.0) / 22.0);
            if let Some(sand) = beach(mouth) {
                g = sand;
            }
            let wall = (y - c.foot).min(1.4) / 1.4;
            let lip = ((c.near - y) / 1.1).clamp(0.0, 1.0);
            return Some(lift(g, -40.0 * (1.0 - wall) * deep.max(0.4) - 58.0 * (1.0 - lip) * deep));
        }
        if c.near - c.foot > 1.2 {
            // The south rim, standing over it; nothing to it down on the beach.
            let up = y - c.near;
            if let Some(sand) = beach(mouth - 0.2) {
                return Some(sand);
            }
            if up < 0.24 {
                return Some([34.0, 44.0, 30.0]);
            }
            if up < 0.9 + hash(px.div_euclid(2), 4, 380) * 0.5 {
                return Some(lift([98.0, 146.0, 66.0], if grain < 0.35 { 24.0 } else { 0.0 }));
            }
        }
        None
    }

    /// The creeks and the lagoon, and their banks.
    fn fresh(&self, x: f32, y: f32, px: i32, py: i32) -> Option<Rgb> {
        let d = off_fresh_water(self.part, x, y) + (fbm(x * 0.9, y * 0.9, 385) - 0.5) * 0.5;
        if d > 0.75 {
            return None;
        }
        // Boards where a path goes over.
        if d < 0.6 && self.is_path(x, y) && !(self.part == FERN_CANYON) {
            let plank = (x * 1.8).rem_euclid(1.0);
            let t = self.trodden(x, y);
            return Some(if t < 0.5 { [92.0, 68.0, 48.0] } else if plank < 0.18 { [104.0, 78.0, 56.0] } else { lift([172.0, 136.0, 96.0], (hash((x * 1.8) as i32, 2, 386) - 0.5) * 26.0) });
        }
        let h = hash(px.div_euclid(2), py.div_euclid(2), 387);
        if d > 0.0 {
            return Some(if d > 0.4 { lift([134.0, 118.0, 82.0], (h - 0.5) * 20.0) } else { lift([104.0, 88.0, 64.0], (h - 0.5) * 16.0) });
        }
        let still = self.part == MILL_CREEK && ((x - LAGOON.0) / LAGOON.2).abs() < 1.0 && ((y - LAGOON.1) / LAGOON.3).abs() < 1.1;
        let n = fbm(x * if still { 0.25 } else { 0.8 }, y * if still { 1.3 } else { 0.8 }, 388);
        let mut c = if d > -0.35 { [150.0, 184.0, 160.0] } else if d > -1.2 { [96.0, 154.0, 152.0] } else if d > -2.8 { [66.0, 128.0, 140.0] } else { [50.0, 108.0, 126.0] };
        c = lift(c, if n > 0.64 { 22.0 } else if n < 0.36 { -10.0 } else { 0.0 });
        if !still && d > -1.0 && h < 0.05 {
            c = [120.0, 118.0, 110.0];
        }
        Some(c)
    }

    fn pixel(&self, col: usize, row: usize) -> [u8; 4] {
        const CLEAR: [u8; 4] = [0; 4];
        let (x, y) = ((col as f32 + 0.5) / PX as f32, (row as f32 + 0.5) / PX as f32);
        let s = &self.shores[col];
        let creeks = matches!(self.part, MILL_CREEK | FERN_CANYON);
        if y > s.water + 1.5 || y < self.top[col] && !(creeks && self.part == MILL_CREEK) {
            return CLEAR;
        }
        let wx = self.part as f32 * TW + x;
        let (px, py) = (col as i32, row as i32);
        if creeks && y < s.water + 0.4 {
            if let Some(c) = self.fresh(x, y, px, py) {
                return opaque(c);
            }
        }
        if let Some(c) = &self.canyons[col] {
            if let Some(c) = self.canyon(c, x, y, px, py) {
                return opaque(c);
            }
            if y > c.rim && y < c.near {
                return CLEAR;
            }
        }
        if let Some(c) = self.stairs(x, y, s) {
            return opaque(c);
        }
        let bluff = s.rise() >= 1.0;
        // A ragged lip of turf hanging over the edge.
        let lip = s.edge + if bluff { 0.18 + hash(px.div_euclid(2), 1, 390) * 0.42 } else { (fbm(wx * 0.24, y * 0.3, 391) - 0.5) * (1.0 + 6.5 * self.dunes[col]) };
        if y >= s.foot && (bluff || y >= lip) {
            return opaque(self.sand(wx, x, y, s, px, py));
        }
        if y >= lip {
            return opaque(if bluff { self.cliff(wx, y, s, col, px, py) } else { self.sand(wx, x, y, s, px, py) });
        }
        let back = lip - y;
        if self.is_path(x, y) {
            return CLEAR;
        }
        if bluff && back < 0.3 {
            return opaque(if hash(px.div_euclid(2), 2, 392) < 0.5 { [176.0, 188.0, 98.0] } else { [142.0, 166.0, 82.0] });
        }
        // Turf thinning out into the meadows inland.
        let reach = 5.0 + fbm(wx * 0.1, y * 0.13, 393) * 13.0;
        let prairie = self.part == ELK_PRAIRIE && fbm(wx * 0.09, y * 0.11, 394) > 0.46 + ((34.0 - y) / 40.0).max(0.0);
        let tile = (y as usize) * WORLD_W + x as usize;
        if back > reach && !prairie || self.path[tile] > 0.5 {
            return CLEAR;
        }
        if back < 11.0 {
            if let Some(c) = self.flowers(wx, y, back, px, py) {
                return opaque(c);
            }
        }
        opaque(self.turf(wx, x, y, px, py))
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
                return Some((self.row - STRIP, std::mem::take(&mut self.strip)));
            }
            if began.elapsed().as_millis() >= budget {
                break;
            }
        }
        None
    }

    /// One piece of the sea, its top left at (tx, ty) tiles; nothing if it's all land.
    fn piece(&self, tx: usize, ty: usize) -> Option<(Vec<u16>, Vec<u8>)> {
        let (w, h) = (PIECE.0 * PX, PIECE.1 * PX);
        let lowest = (tx * PX..tx * PX + w).map(|c| self.shores[c].water).fold(f32::MAX, f32::min);
        if ((ty + PIECE.1) as f32) < lowest - INLAND {
            return None;
        }
        // How late the waves are, a spot to the tile.
        let (gw, gh) = (PIECE.0 + 2, PIECE.1 + 2);
        let late: Vec<f32> =
            (0..gw * gh).map(|i| lateness((self.part * WORLD_W + tx + i % gw) as f32, (ty + i / gw) as f32) * LATES as f32).collect();
        let (mut which, mut rock) = (vec![NEVER; w * h], vec![0u8; w * h]);
        for j in 0..h {
            let y = ty as f32 + (j as f32 + 0.5) / PX as f32;
            for i in 0..w {
                let x = tx as f32 + (i as f32 + 0.5) / PX as f32;
                let (col, row) = (tx * PX + i, ty * PX + j);
                let s = &self.shores[col];
                if y < s.water - 14.0 {
                    continue;
                }
                let mut d = self.out.at(x, y);
                if d < 0.0 {
                    d *= 1.0 + 4.5 * s.rocky;
                }
                if d < -INLAND + 0.2 {
                    continue;
                }
                let grain = hash(col as i32, row as i32, 395);
                // Ragged where one depth gives on to the next.
                if d > 0.4 {
                    d += (grain - 0.5) * (0.12 + d * 0.035);
                }
                let (u, v) = ((i as f32 + 0.5) / PX as f32, (j as f32 + 0.5) / PX as f32);
                let (a, b) = (u as usize, v as usize);
                let (fx, fy) = (u.fract(), v.fract());
                let at = |a: usize, b: usize| late[b * gw + a];
                let l = (at(a, b) * (1.0 - fx) + at(a + 1, b) * fx) * (1.0 - fy) + (at(a, b + 1) * (1.0 - fx) + at(a + 1, b + 1) * fx) * fy;
                let l = ((l + hash(col as i32 / 2, row as i32, 396) - 0.5).max(0.0) as usize).min(LATES - 1);
                let k = (((d + INLAND) * 8.0) as usize).min(OUTS - 1);
                which[j * w + i] = (l * OUTS + k) as u16;
                let near = self.rocks.iter().flat_map(|r| r.feet()).map(|(rx, ry, hw, hd)| {
                    let e = (((x - rx) / hw).powi(2) + ((y - ry) / hd).powi(2)).sqrt();
                    (e - 1.0) * hd * (1.0 + (hw / hd - 1.0) * ((x - rx).abs() / hw / e.max(0.01)).min(1.0))
                });
                let near = near.fold(f32::MAX, f32::min);
                let near = near.min(if self.part == OLD_ORCHARD && y < PIER.2 + 2.0 { piling(x, y) } else { f32::MAX });
                if near < 2.6 {
                    rock[j * w + i] = ((near.max(0.0) * 10.0) as u8 + 1).min(27);
                }
            }
        }
        Some((which, rock))
    }
}

/// How far a spot is from the nearest pile holding up the pier.
fn piling(x: f32, y: f32) -> f32 {
    let mut d = f32::MAX;
    let mut row = PIER.1 + 9.0;
    while row < PIER.2 + 1.5 {
        for px in [PIER_X.0 + 0.2, PIER_X.1 - 0.2] {
            d = d.min(((x - px).powi(2) + ((y - row) * 1.4).powi(2)).sqrt() - 0.1);
        }
        row += 4.0;
    }
    for px in [PIER_HEAD.0 as f32 + 0.3, PIER_HEAD.0 as f32 + 4.0] {
        d = d.min(((x - px).powi(2) + ((y - PIER_HEAD.3 as f32 - 1.6) * 1.4).powi(2)).sqrt() - 0.1);
    }
    d + 1.4
}

/// The pier: its boards, the beams under their edge and the piles going down into the water. Its
/// first tile, and its picture.
fn paint_pier() -> (usize, usize, usize, usize, Vec<u8>) {
    let (tx, ty) = (PIER_HEAD.0 - 1, PIER.1 as usize - 1);
    let (w, h) = ((PIER_HEAD.2 + 3 - tx) * PX, (PIER_HEAD.3 + 5 - ty) * PX);
    let mut raw = vec![0u8; w * h * 4];
    let deck = |x: f32, y: f32| {
        let (x0, y0, x1, y1) = PIER_HEAD;
        (x > PIER_X.0 && x < PIER_X.1 && y > PIER.1 + 3.4 && y < y1 as f32 + 1.0)
            || (x > x0 as f32 + 0.1 && x < x1 as f32 + 0.9 && y > y0 as f32 + 0.1 && y < y1 as f32 + 1.0)
    };
    for j in 0..h {
        for i in 0..w {
            let (x, y) = (tx as f32 + (i as f32 + 0.5) / PX as f32, ty as f32 + (j as f32 + 0.5) / PX as f32);
            let c = if deck(x, y) {
                let edge = !deck(x - 0.16, y) || !deck(x + 0.16, y);
                let row = (y * 2.0) as i32;
                let gap = (y * 2.0).fract() < 0.24;
                let old = hash(row, (x > PIER_X.0) as i32, 400);
                Some(if edge {
                    [102.0, 84.0, 66.0]
                } else if gap {
                    [84.0, 68.0, 54.0]
                } else if hash(i as i32, row, 401) < 0.05 {
                    [116.0, 96.0, 74.0]
                } else {
                    lift(mix([172.0, 150.0, 120.0], [148.0, 140.0, 128.0], old), (hash(row, 3, 402) - 0.5) * 18.0)
                })
            } else if deck(x, y - 0.5) {
                Some([72.0, 58.0, 48.0])
            } else {
                // Piles, seen below the near edge and either side.
                let foot = |px: f32, y0: f32| (x - px).abs() < 0.3 && y > y0 && y < y0 + 1.5;
                let mut pile = false;
                for px in [PIER_HEAD.0 as f32 + 0.6, PIER_HEAD.0 as f32 + 4.2, PIER_HEAD.2 as f32 + 0.4] {
                    pile |= foot(px, PIER_HEAD.3 as f32 + 0.9);
                }
                pile.then(|| if hash(i as i32, j as i32, 403) < 0.4 { [66.0, 74.0, 56.0] } else { [58.0, 48.0, 42.0] })
            };
            // Its shadow on the water, to the right.
            let c = c.map(opaque).or_else(|| (deck(x - 1.1, y - 0.7) || deck(x - 0.5, y - 0.4)).then_some([10, 34, 52, 96]));
            if let Some(c) = c {
                raw[(j * w + i) * 4..][..4].copy_from_slice(&c);
            }
        }
    }
    (tx, ty, w, h, raw)
}

// ---------------------------------------------------------------------------
// Showing it
// ---------------------------------------------------------------------------

#[derive(Resource, Default)]
pub struct CoastScene {
    seed: u64,
    pub(crate) showing: Option<usize>,
    root: Option<Entity>,
    painting: Option<Painting>,
    sea: Option<Sea>,
    /// Where the next piece of the sea to be made is, in pieces.
    making: usize,
    pub(crate) life: coast_life::Pictures,
}

/// Is the coast showing? Its sea is drawn here, so the map under it needn't move.
pub fn sea_is_ours(scene: &CoastScene) -> bool {
    scene.showing.is_some()
}

/// Where to look first in one of its worlds: at what is worth seeing along the shore, not the
/// middle of the woods.
pub fn first_look(world: &World) -> Option<(f32, f32)> {
    let x = [90.0, 108.0, 126.0, 134.0, 112.0, 108.0, 84.0][stretch_of(world)?];
    Some((x, shore(stretch_of(world)? as f32 * TW + x).water - 8.0))
}

/// Lays the coast out when one of its worlds shows, and clears it away when it goes.
pub fn sync_coast(mut commands: Commands, sandbox: Res<SandboxRes>, mut images: ResMut<Assets<Image>>, mut scene: ResMut<CoastScene>) {
    let world = &sandbox.world;
    if scene.showing.is_some() && scene.seed == world.seed {
        return;
    }
    let here = stretch_of(world);
    if scene.showing == here && here.is_none() {
        return;
    }
    scene.showing = here;
    scene.seed = world.seed;
    scene.painting = None;
    scene.sea = None;
    scene.making = 0;
    if let Some(e) = scene.root.take() {
        commands.entity(e).despawn_recursive();
    }
    let Some(part) = here else { return };
    scene.painting = Some(Painting::new(world, part, sandbox.theme.plains));
    let mut table = Vec::new();
    looks(0.0, &mut table);
    scene.sea = Some(Sea { pieces: Vec::new(), looks: table, lace: lace(), tick: 0, next: 0 });
    let root = commands.spawn((Transform::default(), Visibility::Visible)).id();
    if part == OLD_ORCHARD {
        let (tx, ty, w, h, raw) = paint_pier();
        let image = image_of(&mut images, w, h, raw);
        let size = Vec2::new(w as f32, h as f32) / PX as f32;
        let mid = tile_to_world(tx as f32 + size.x * 0.5, ty as f32 + size.y * 0.5);
        commands.entity(root).with_children(|kids| {
            kids.spawn((Sprite { image, custom_size: Some(size * 10.0), ..default() }, Transform::from_xyz(mid.x, mid.y, 0.6)));
        });
    }
    coast_life::lay_out(&mut commands, &mut images, &mut scene.life, root, part, world);
    scene.root = Some(root);
}

/// Paints the coast a little each frame, sea first, so the page never stops for it.
pub fn paint_coast(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut scene: ResMut<CoastScene>) {
    let scene = &mut *scene;
    let (Some(root), Some(p)) = (scene.root, scene.painting.as_mut()) else { return };
    let across = WORLD_W / PIECE.0;
    let all = across * WORLD_H.div_ceil(PIECE.1);
    let began = Instant::now();
    if let Some(sea) = scene.sea.as_mut() {
        while scene.making < all && began.elapsed().as_millis() < BUDGET_MS {
            let (tx, ty) = (scene.making % across * PIECE.0, scene.making / across * PIECE.1);
            scene.making += 1;
            let Some((which, rock)) = p.piece(tx, ty) else { continue };
            let (w, h) = (PIECE.0 * PX, PIECE.1 * PX);
            let mut img = Image::new(
                Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
                TextureDimension::D2,
                vec![0; w * h * 4],
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
            );
            img.sampler = ImageSampler::nearest();
            let image = images.add(img);
            let size = Vec2::new(PIECE.0 as f32, PIECE.1 as f32);
            let mid = tile_to_world(tx as f32 + size.x * 0.5, ty as f32 + size.y * 0.5);
            let e = commands
                .spawn((Sprite { image: image.clone(), custom_size: Some(size * 10.0), ..default() }, Transform::from_xyz(mid.x, mid.y, 0.55)))
                .id();
            commands.entity(root).add_child(e);
            sea.pieces.push(Piece { image, mid, which, rock, x0: tx * PX, y0: ty * PX, shown: u32::MAX });
        }
        if scene.making < all {
            return;
        }
    }
    if let Some((first, raw)) = p.work(BUDGET_MS.saturating_sub(began.elapsed().as_millis()).max(2)) {
        if raw.chunks_exact(4).any(|c| c[3] > 0) {
            let image = image_of(&mut images, WORLD_W * PX, STRIP, raw);
            let mid = tile_to_world(TW * 0.5, (first as f32 + STRIP as f32 * 0.5) / PX as f32);
            let size = Vec2::new(TW, STRIP as f32 / PX as f32) * 10.0;
            let e = commands.spawn((Sprite { image, custom_size: Some(size), ..default() }, Transform::from_xyz(mid.x, mid.y, 0.5))).id();
            commands.entity(root).add_child(e);
        }
    }
    if p.row >= WORLD_H * PX {
        info!("coast painted in {:?}", p.started.elapsed());
        scene.painting = None;
    }
}

/// Draws one piece of the sea as it is now.
fn draw_piece(p: &Piece, looks: &[Look], lace: &[u8], swirl: &[u8; 32], drift: (usize, usize), data: &mut [u8]) {
    let w = PIECE.0 * PX;
    for (j, (row, dots)) in p.which.chunks_exact(w).zip(data.chunks_exact_mut(w * 4)).enumerate() {
        let line = ((p.y0 + j + drift.1) & 255) * 256;
        let rocks = &p.rock[j * w..(j + 1) * w];
        for (i, (&k, dot)) in row.iter().zip(dots.chunks_exact_mut(4)).enumerate() {
            if k == NEVER {
                continue;
            }
            let look = &looks[k as usize];
            let thin = lace[line + ((p.x0 + i + drift.0) & 255)];
            let mut c = if thin < look.level { look.over } else { look.base };
            if rocks[i] > 0 && thin < swirl[rocks[i] as usize & 31] {
                c = [242, 249, 247, 255];
            }
            dot.copy_from_slice(&c);
        }
    }
}

/// Keeps the sea moving: a few pieces of it each frame, and only those in view.
#[allow(clippy::type_complexity)]
pub fn move_the_sea(
    time: Res<Time>,
    sandbox: Res<SandboxRes>,
    mut scene: ResMut<CoastScene>,
    mut images: ResMut<Assets<Image>>,
    camera: Query<(&Transform, &OrthographicProjection), With<Camera2d>>,
    mut vis: Query<&mut Visibility>,
    mut report_in: Local<f32>,
    mut drawn: Local<(u32, f32)>,
) {
    let scene = &mut *scene;
    let (Some(root), Some(part)) = (scene.root, scene.showing) else { return };
    let inside = sandbox.selected_home.is_some();
    if let Ok(mut v) = vis.get_mut(root) {
        let want = if inside { Visibility::Hidden } else { Visibility::Visible };
        if *v != want {
            *v = want;
        }
    }
    let t = time.elapsed_secs();
    let Some(sea) = scene.sea.as_mut() else { return };
    *report_in -= time.delta_secs();
    if *report_in <= 0.0 {
        *report_in = 1.0;
        let done = scene.painting.as_ref().map_or(100, |p| p.row * 100 / (WORLD_H * PX));
        wb_report_coast(&format!("part={part}|painted={done}%|sea={}|drawn={}|ms={:.1}", sea.pieces.len(), drawn.0, drawn.1));
        *drawn = (0, 0.0);
    }
    if inside || sea.pieces.is_empty() {
        return;
    }
    let tick = (t * SEA_FPS) as u32;
    if tick != sea.tick {
        sea.tick = tick;
        looks(tick as f32 / SEA_FPS, &mut sea.looks);
    }
    let Ok((cam, view)) = camera.get_single() else { return };
    let half = view.area.size() * 0.5 + Vec2::new(PIECE.0 as f32, PIECE.1 as f32) * 5.0;
    let eye = cam.translation.truncate();
    // The lace rides in with the waves and slides back a little after each.
    let slide = t * 3.4 + (t / PERIOD * std::f32::consts::TAU).sin() * 5.0;
    let drift = (((t * 1.3).sin() * 3.0 + 1024.0 + t * 0.8) as usize, (slide.max(0.0)) as usize);
    let beat = (t / PERIOD).fract();
    let swirl: [u8; 32] = std::array::from_fn(|k| {
        let d = k as f32 / 10.0;
        let surge = 0.8 + 1.5 * (1.0 - (beat * 2.0 - 0.6).abs()).clamp(0.0, 1.0);
        ((1.0 - d / surge).clamp(0.0, 1.0) * 250.0) as u8
    });
    let began = Instant::now();
    let n = sea.pieces.len();
    for _ in 0..n {
        let k = sea.next;
        sea.next = (sea.next + 1) % n;
        let p = &mut sea.pieces[k];
        if p.shown == tick {
            continue;
        }
        let off = (p.mid - eye).abs();
        if p.shown != u32::MAX && (off.x > half.x || off.y > half.y) {
            continue;
        }
        let Some(img) = images.get_mut(&p.image) else { continue };
        draw_piece(p, &sea.looks, &sea.lace, &swirl, drift, &mut img.data);
        p.shown = tick;
        drawn.0 += 1;
        if began.elapsed().as_secs_f32() * 1000.0 > SEA_BUDGET_MS {
            break;
        }
    }
    drawn.1 += began.elapsed().as_secs_f32() * 1000.0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use worldbox_core::village::{coast::COAST_SLUGS, Spot};

    /// Everything of the ground and sea of one world at one moment, laid together.
    fn picture(part: usize, t: f32) -> Vec<u8> {
        let world = World::generate_area(7, Spot::from_slug(COAST_SLUGS[part]).unwrap());
        let mut p = Painting::new(&world, part, [104, 152, 72]);
        let (w, h) = (WORLD_W * PX, WORLD_H * PX);
        // What the map shows underneath, roughly.
        let mut raw: Vec<u8> = (0..w * h)
            .flat_map(|i| match world.tile(i % w / PX, i / w / PX) {
                TileKind::Forest => [58, 84, 48, 255],
                TileKind::Path => [186, 150, 106, 255],
                TileKind::DeepOcean | TileKind::ShallowWater => [22, 60, 96, 255],
                _ => [108, 154, 74, 255],
            })
            .collect();
        let mut lay = |x: usize, y: usize, c: &[u8]| {
            let (i, a) = ((y * w + x) * 4, c[3] as u32);
            for k in 0..3 {
                raw[i + k] = ((c[k] as u32 * a + raw[i + k] as u32 * (255 - a)) / 255) as u8;
            }
        };
        let mut covered = 0;
        while p.row < h {
            if let Some((first, strip)) = p.work(1000) {
                assert_eq!(strip.len(), w * STRIP * 4);
                for (i, c) in strip.chunks(4).enumerate() {
                    covered += (c[3] > 0) as usize;
                    lay(i % w, first + i / w, c);
                }
            }
        }
        assert!(covered * 100 > w * h * 6, "{part}: only {covered} of the ground painted");
        let mut table = Vec::new();
        looks(t, &mut table);
        let (net, swirl) = (lace(), std::array::from_fn(|k| (210 - k as i32 * 12).max(0) as u8));
        let mut wet = 0;
        for ty in (0..WORLD_H).step_by(PIECE.1) {
            for tx in (0..WORLD_W).step_by(PIECE.0) {
                let Some((which, rock)) = p.piece(tx, ty) else { continue };
                let piece = Piece { image: Handle::default(), mid: Vec2::ZERO, which, rock, x0: tx * PX, y0: ty * PX, shown: 0 };
                let mut data = vec![0u8; PIECE.0 * PX * PIECE.1 * PX * 4];
                draw_piece(&piece, &table, &net, &swirl, (0, (t * 3.4) as usize), &mut data);
                for (i, c) in data.chunks(4).enumerate() {
                    wet += (c[3] == 255) as usize;
                    lay(tx * PX + i % (PIECE.0 * PX), ty * PX + i / (PIECE.0 * PX), c);
                }
            }
        }
        assert!(wet * 100 > w * h * 20, "{part}: only {wet} of sea");
        if part == OLD_ORCHARD {
            let (tx, ty, pw, _, pier) = paint_pier();
            for (i, c) in pier.chunks(4).enumerate() {
                lay(tx * PX + i % pw, ty * PX + i / pw, c);
            }
        }
        raw
    }

    fn stretch(part: usize) {
        let t = std::time::Instant::now();
        let raw = picture(part, 3.1 + part as f32 * 1.7);
        println!("{part}: {:?}", t.elapsed());
        if let Ok(dir) = std::env::var("ART_OUT") {
            std::fs::write(format!("{dir}/shore-{part}-{}x{}.rgba", WORLD_W * PX, WORLD_H * PX), raw).unwrap();
        }
    }

    #[test]
    fn north_ridge_is_painted() {
        stretch(0);
    }
    #[test]
    fn old_orchard_is_painted() {
        stretch(1);
    }
    #[test]
    fn sunny_bluffs_is_painted() {
        stretch(2);
    }
    #[test]
    fn juniper_flats_is_painted() {
        stretch(3);
    }
    #[test]
    fn elk_prairie_is_painted() {
        stretch(4);
    }
    #[test]
    fn mill_creek_is_painted() {
        stretch(5);
    }
    #[test]
    fn fern_canyon_is_painted() {
        stretch(6);
    }

    #[test]
    fn the_waves_come_in() {
        // The sea runs up the sand and draws back once a wave.
        let ups: Vec<f32> = (0..76).map(|k| wash(k as f32 / 76.0)).collect();
        let most = ups.iter().cloned().fold(0.0, f32::max);
        assert!((most - RUN).abs() < 0.05 && ups[0] < 0.1 && ups[75] < 0.1, "{ups:?}");
        // A crest out at sea is nearer the shore a second later.
        let crest = |t: f32| {
            (80..240).map(|k| k as f32 / 8.0).min_by(|a, b| {
                let p = |d: f32| ((t / PERIOD + waves_out(d)).rem_euclid(1.0) - 0.0).min(1.0 - (t / PERIOD + waves_out(d)).rem_euclid(1.0));
                p(*a).total_cmp(&p(*b))
            })
        };
        let (a, b) = (crest(1.0).unwrap(), crest(1.6).unwrap());
        assert!(b < a, "{a} then {b}");
        // Lace joins up with itself: no seam where it wraps.
        let net = lace();
        let jump = (0..256).filter(|&y| (net[y * 256] as i32 - net[y * 256 + 255] as i32).abs() > 90).count();
        assert!(jump < 40, "{jump} rows have a seam");
    }
}

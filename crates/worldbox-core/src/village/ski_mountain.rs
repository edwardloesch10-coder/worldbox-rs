//! The mountain Cold Crown stands on (ski_resort.rs): one peak lying across four worlds, Willow
//! Marsh, Hop Fields, Deer Creek and Old Mine, so its slopes carry on from each into the next.
//!
//! It is a height for every spot of ground, looked at from the south: ground that stands higher
//! shows further up the map, and hides what is behind it. A place on the map is therefore a place
//! *seen*; [`Quarter::ground`] says which bit of ground that is. The same mountain for everyone,
//! whatever a world's seed.
//!
//! Distances are in tiles, right across the four worlds: 0..480 from west to east and 0..300 from
//! north to south.

use std::sync::OnceLock;

use crate::world::{fbm, WORLD_H, WORLD_W};

const W: f32 = WORLD_W as f32;
const H: f32 = WORLD_H as f32;
/// The whole mountain, west to east and north to south.
pub const ACROSS: f32 = 2.0 * W;
pub const DOWN: f32 = 2.0 * H;
/// Nothing on it stands higher than this.
const TOP: f32 = 104.0;

pub type Spot2 = (f32, f32);

/// A cleared run, top to bottom, over the ground: its points, half its width, and how hard it is.
pub struct Run {
    pub name: &'static str,
    pub path: &'static [Spot2],
    pub half: f32,
    pub grade: Grade,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grade {
    Green,
    Blue,
    Black,
}

pub const RUNS: [Run; 6] = [
    Run {
        name: "Long Way Down",
        path: &[(270.0, 131.0), (296.0, 146.0), (300.0, 160.0), (270.0, 170.0), (232.0, 178.0), (206.0, 190.0), (196.0, 206.0), (170.0, 222.0), (150.0, 240.0), (142.0, 262.0)],
        half: 6.0,
        grade: Grade::Green,
    },
    Run {
        name: "Widowmaker",
        path: &[(254.0, 132.0), (244.0, 146.0), (246.0, 160.0), (226.0, 186.0), (222.0, 204.0), (196.0, 224.0), (168.0, 246.0), (150.0, 262.0)],
        half: 4.6,
        grade: Grade::Black,
    },
    Run {
        name: "Giants Stair",
        path: &[(278.0, 131.0), (316.0, 150.0), (338.0, 168.0), (334.0, 190.0), (352.0, 208.0), (346.0, 230.0), (330.0, 248.0), (326.0, 264.0)],
        half: 5.6,
        grade: Grade::Blue,
    },
    Run {
        name: "Old Snaggletooth",
        path: &[(110.0, 134.0), (98.0, 152.0), (112.0, 172.0), (102.0, 194.0), (116.0, 214.0), (108.0, 236.0), (118.0, 262.0)],
        half: 5.0,
        grade: Grade::Blue,
    },
    Run {
        name: "Bonebreaker",
        path: &[(404.0, 134.0), (398.0, 150.0), (408.0, 170.0), (390.0, 190.0), (384.0, 214.0), (366.0, 236.0), (350.0, 262.0)],
        half: 4.4,
        grade: Grade::Black,
    },
    Run {
        name: "Little Bear",
        path: &[(150.0, 168.0), (160.0, 182.0), (150.0, 200.0), (134.0, 218.0), (130.0, 240.0), (128.0, 262.0)],
        half: 6.2,
        grade: Grade::Green,
    },
];

/// Ground levelled off for buildings to stand on: where on the map its middle shows, and half its
/// size.
pub struct Bench {
    pub x: f32,
    pub y: f32,
    pub rx: f32,
    pub ry: f32,
}

/// The village, the yard at Old Mine, the mouth of the mine, the halfway station, the chalets
/// and the summit.
pub const BENCHES: [Bench; 6] = [
    Bench { x: 104.0, y: 261.0, rx: 66.0, ry: 19.0 },
    Bench { x: 340.0, y: 268.0, rx: 46.0, ry: 15.0 },
    Bench { x: 424.0, y: 246.0, rx: 15.0, ry: 6.0 },
    Bench { x: 150.0, y: 114.0, rx: 20.0, ry: 7.0 },
    Bench { x: 62.0, y: 116.0, rx: 13.0, ry: 5.5 },
    Bench { x: 292.0, y: 57.0, rx: 11.0, ry: 4.0 },
];

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn noise(x: f32, y: f32, salt: u64) -> f32 {
    fbm(x + 700.0, y + 700.0, 0xC01D_C20E ^ salt)
}

/// 1 along the ridges of some noise, falling away either side.
fn ridged(x: f32, y: f32, salt: u64) -> f32 {
    1.0 - (noise(x, y, salt) * 2.0 - 1.0).abs() * 2.2
}

/// How far a spot is from a line of points, and which side and how far along it that is.
pub fn off_line(path: &[Spot2], x: f32, y: f32) -> (f32, f32, f32) {
    let mut best = (f32::MAX, 0.0, 0.0);
    let mut along = 0.0;
    for w in path.windows(2) {
        let ((ax, ay), (bx, by)) = (w[0], w[1]);
        let (dx, dy) = (bx - ax, by - ay);
        let len = (dx * dx + dy * dy).sqrt().max(0.001);
        let t = (((x - ax) * dx + (y - ay) * dy) / (len * len)).clamp(0.0, 1.0);
        let (ex, ey) = (x - ax - dx * t, y - ay - dy * t);
        let d = (ex * ex + ey * ey).sqrt();
        if d < best.0 {
            best = (d, (ex * dy - ey * dx) / len, along + len * t);
        }
        along += len;
    }
    best
}

/// The run a spot of ground is on, if it's on one: which, how far across it (-1 to 1) and how far
/// down it.
pub fn on_run(x: f32, v: f32) -> Option<(usize, f32, f32)> {
    let mut best: Option<(usize, f32, f32)> = None;
    for (i, r) in RUNS.iter().enumerate() {
        let (d, side, along) = off_line(r.path, x, v);
        if d > r.half * 1.15 {
            continue;
        }
        let half = r.half * (0.92 + 0.22 * (noise(along * 0.06, i as f32 * 9.0, 41) - 0.5) * 2.0);
        if d < half && best.map_or(true, |b| d / half < b.1.abs()) {
            best = Some((i, side.signum() * d / half, along));
        }
    }
    best
}

/// How near a run a spot of ground is: 1 on it, 0 well clear of it.
fn by_run(x: f32, v: f32) -> f32 {
    RUNS.iter().map(|r| 1.0 - smooth((off_line(r.path, x, v).0 - r.half) / 6.0)).fold(0.0, f32::max)
}

/// The height of the crest line over a column, and how far south it lies there.
fn crest(x: f32) -> (f32, f32) {
    let peak = |at: f32, high: f32, wide: f32| {
        let d = ((x - at).abs() / wide).min(1.0);
        high * (1.0 - d).powf(1.25)
    };
    // Cold Crown itself, the Snaggletooth to the west of it and the Broken Horn to the east.
    let main = peak(262.0, 92.0, 150.0);
    let tooth = peak(110.0, 64.0, 86.0);
    let horn = peak(404.0, 60.0, 88.0);
    // Where two run together the higher wins, a little rounded off.
    let k = 7.0f32;
    let sum = (main / k).exp() + (tooth / k).exp() + (horn / k).exp() - 2.0;
    let jag = (noise(x * 0.09, 3.0, 2) - 0.5) * 9.0 + (noise(x * 0.31, 8.0, 3) - 0.5) * 4.0;
    let up = k * sum.ln();
    (up + jag * (up / 40.0).min(1.0), 126.0 + (noise(x * 0.03, 5.0, 4) - 0.5) * 18.0)
}

/// The height of the ground before anything was levelled on it.
fn bare(x: f32, v: f32) -> f32 {
    let (high, cv) = crest(x);
    let slope = if v >= cv {
        // The side you see: steep under the crest, easing off to the foot.
        (1.0 - (v - cv) / (272.0 - cv)).max(0.0).powf(1.35)
    } else {
        (1.0 - (cv - v) / (cv - 6.0)).max(0.0).powf(1.7)
    };
    let mut h = high * slope;
    let run = by_run(x, v);
    // Spurs and gullies running down off the crest, bigger the higher they start.
    let part = (h / 60.0).min(1.2);
    let warp = (noise(x * 0.04, v * 0.04, 5) - 0.5) * 26.0;
    let spurs = ridged((x + warp) * 0.052, v * 0.017, 6) * 0.7 + ridged((x - warp) * 0.12, v * 0.045, 7) * 0.3;
    h += (spurs - 0.45) * 15.0 * part * (1.0 - 0.75 * run);
    h += (noise(x * 0.16, v * 0.16, 8) - 0.5) * 5.0 * part.max(0.12) * (1.0 - 0.85 * run);
    // Cliff bands: in the rough places the slope goes up in steps.
    let rough = smooth((noise(x * 0.045, v * 0.05, 9) - 0.47) / 0.13) * smooth((h - 9.0) / 9.0) * (1.0 - run);
    let step = 10.5;
    let k = h / step + (noise(x * 0.07, v * 0.07, 10) - 0.5) * 0.8;
    let stairs = (k.floor() + smooth((k.fract() - 0.62) / 0.38)) * step - (noise(x * 0.07, v * 0.07, 10) - 0.5) * 0.8 * step;
    h += (stairs - h) * 0.82 * rough;
    // Gentle swells low down, and flat where it meets the worlds round it (it runs on east).
    h += noise(x * 0.05, v * 0.05, 11) * 5.0 * smooth((272.0 - v) / 40.0).max(0.25);
    let edge = smooth(x / 26.0) * smooth((DOWN + 1.0 - v) / 16.0) * smooth((v - 2.0) / 20.0);
    (h * edge).clamp(0.0, TOP)
}

/// Where on the ground each bench is, and how high.
fn benches() -> &'static [(f32, f32, f32); 6] {
    static AT: OnceLock<[(f32, f32, f32); 6]> = OnceLock::new();
    AT.get_or_init(|| {
        let mut out = [(0.0, 0.0, 0.0); 6];
        for (o, b) in out.iter_mut().zip(&BENCHES) {
            // The nearest ground that shows there.
            let mut v = b.y + TOP;
            while v > b.y && v - bare(b.x, v) > b.y {
                v -= 0.25;
            }
            *o = (b.x, v, bare(b.x, v));
        }
        out
    })
}

/// The height of the ground.
pub fn height(x: f32, v: f32) -> f32 {
    let mut h = bare(x, v);
    for (&(bx, bv, bh), b) in benches().iter().zip(&BENCHES) {
        let d = (((x - bx) / b.rx).powi(4) + ((v - bv) / b.ry).powi(4)).powf(0.25);
        if d < 1.6 {
            h += (bh - h) * smooth((1.6 - d) / 0.5);
        }
    }
    h
}

/// Where on the map a spot of ground shows.
pub fn seen_at(x: f32, v: f32) -> Spot2 {
    (x, v - height(x, v))
}

/// Which of the four worlds: (0, 0) the north-west one, (1, 1) the south-east one.
pub type Which = (usize, usize);

/// One world's share of the mountain, worked out at `res` spots to the tile.
pub struct Quarter {
    pub which: Which,
    pub res: usize,
    pub w: usize,
    pub h: usize,
    /// Which ground (how far south) shows at each spot.
    pub ground: Vec<f32>,
    /// The heights, two to the tile, from `(x0, 0)`.
    heights: Vec<f32>,
    hw: usize,
    x0: f32,
    /// The crest over each column of spots: how high, and how far south.
    crests: Vec<(f32, f32)>,
}

const FINE: f32 = 2.0;

impl Quarter {
    pub fn new(which: Which, res: usize) -> Quarter {
        let x0 = which.0 as f32 * W;
        let y0 = which.1 as f32 * H;
        let (hw, hh) = ((W * FINE) as usize + 5, ((DOWN + TOP) * FINE) as usize + 4);
        let mut heights = vec![0.0f32; hw * hh];
        let (lo, hi) = (((y0 - 3.0).max(0.0) * FINE) as usize, (((y0 + H + TOP) * FINE) as usize + 3).min(hh));
        for j in lo..hi {
            for i in 0..hw {
                heights[j * hw + i] = height(x0 + (i as f32 - 2.0) / FINE, j as f32 / FINE);
            }
        }
        let (w, h) = (WORLD_W * res, WORLD_H * res);
        let crests = (0..w).map(|c| crest(x0 + (c as f32 + 0.5) / res as f32)).collect();
        let mut q = Quarter { which, res, w, h, ground: vec![y0; w * h], heights, hw, x0, crests };
        let n = ((H + TOP) * res as f32) as usize;
        for c in 0..w {
            let x = x0 + (c as f32 + 0.5) / res as f32;
            // From the nearest ground to the furthest, each only filling in what still shows.
            let mut top = h as isize;
            let mut before = (y0 + H + TOP, (H + TOP) * res as f32);
            for k in 1..=n + 3 * res {
                let v = y0 + H + TOP - k as f32 / res as f32;
                if v < 0.0 {
                    break;
                }
                let row = (v - q.lift(x, v) - y0) * res as f32;
                let r = row.ceil() as isize;
                if r < top {
                    for y in r.max(0)..top {
                        let t = ((before.1 - y as f32) / (before.1 - row).max(0.001)).clamp(0.0, 1.0);
                        q.ground[y as usize * w + c] = before.0 + (v - before.0) * t;
                    }
                    top = r;
                    if top <= 0 {
                        break;
                    }
                }
                before = (v, row);
            }
        }
        q
    }

    /// The height of a spot of ground of this world's (in the whole mountain's tiles).
    pub fn lift(&self, x: f32, v: f32) -> f32 {
        let (u, t) = ((x - self.x0) * FINE + 2.0, v * FINE);
        let (i, j) = ((u.max(0.0) as usize).min(self.hw - 2), (t.max(0.0) as usize).min(self.heights.len() / self.hw - 2));
        let (fx, fy) = (u - i as f32, t - j as f32);
        let a = &self.heights[j * self.hw + i..];
        let (p, q, r, s) = (a[0], a[1], a[self.hw], a[self.hw + 1]);
        p + (q - p) * fx + (r - p) * fy + (p - q - r + s) * fx * fy
    }

    /// How steeply the ground rises to the east, and to the south.
    pub fn slope(&self, x: f32, v: f32) -> (f32, f32) {
        let e = 0.5;
        (self.lift(x + e, v) - self.lift(x - e, v), self.lift(x, v + e) - self.lift(x, v - e))
    }

    /// The bit of ground seen at a place on this world's map (its own tiles, fractional).
    pub fn seen(&self, x: f32, y: f32) -> Spot2 {
        let (c, r) = ((x * self.res as f32) as usize, (y * self.res as f32) as usize);
        (self.x0 + x, self.ground[r.min(self.h - 1) * self.w + c.min(self.w - 1)])
    }

    /// Too steep to stand on: bare rock.
    pub fn cliff(&self, x: f32, v: f32) -> bool {
        let (e, s) = self.slope(x, v);
        -s + e.abs() * 0.35 > 2.0
    }
}

/// How much snow lies where: none out by the worlds to the north, west and south, all of it (1)
/// once well in. `x` and `y` are places on the whole mountain's map.
pub fn snow(x: f32, y: f32) -> f32 {
    let edge = x.min(y).min(DOWN - y);
    ((edge - 3.0 - noise(x * 0.09, y * 0.09, 12) * 15.0) / 3.0).clamp(0.0, 1.0)
}

/// Where the firs stand: thick low down, thinning to nothing near the top, in the lee of the runs.
pub fn wooded(x: f32, v: f32, h: f32) -> bool {
    if h > 66.0 {
        return false;
    }
    let near = by_run(x, v);
    if near > 0.72 {
        return false;
    }
    let clumps = noise(x * 0.075, v * 0.075, 13) * 0.75 + noise(x * 0.3, v * 0.3, 14) * 0.25;
    // A hedge of them along every run, so it reads as cut through the trees.
    clumps + 0.12 * smooth(near * 3.0) > 0.455 + 0.22 * smooth((h - 26.0) / 40.0)
}

type Rgb = [f32; 3];

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Snow from deep blue shade to full sun, in the few flat steps pixel art uses.
const SNOW: [Rgb; 7] = [
    [104.0, 122.0, 172.0],
    [132.0, 152.0, 198.0],
    [162.0, 184.0, 220.0],
    [192.0, 210.0, 236.0],
    [217.0, 230.0, 246.0],
    [236.0, 243.0, 251.0],
    [250.0, 252.0, 255.0],
];
const ROCK: [Rgb; 5] = [
    [52.0, 52.0, 70.0],
    [72.0, 71.0, 88.0],
    [96.0, 93.0, 106.0],
    [122.0, 116.0, 124.0],
    [150.0, 142.0, 144.0],
];

/// The colour of the mountain at a place on a world's map; `grain` (0 to 1) roughens it.
pub fn colour(q: &Quarter, x: f32, y: f32, grain: f32) -> [u8; 3] {
    let (u, v) = q.seen(x, y);
    let (e, s) = q.slope(u, v);
    // Sun low in the west: the left of every ridge lit, the right in blue shade.
    let n = (e * e + s * s + 1.0).sqrt();
    let light = (e * 0.74 + s * -0.02 + 0.67) / n;
    let steep = -s + e.abs() * 0.35;
    let run = on_run(u, v);
    let rough = noise(u * 0.5, v * 0.5, 15);
    let c = if steep > 1.75 + (rough - 0.5) * 1.2 && run.is_none() {
        // Rock, streaked down the face, with snow caught on its ledges.
        let h = q.lift(u, v);
        let streak = noise(u * 1.5, h * 0.16, 16);
        let band = noise(u * 0.12, h * 0.5, 17);
        let k = (light * 2.4 + 1.9 + (streak - 0.5) * 3.4 + (band - 0.5) * 2.0 + (grain - 0.5) * 0.5).clamp(0.0, 4.0);
        let ledge = noise(u * 0.4, h * 0.9, 18) > 0.62 && steep < 3.4;
        if ledge { SNOW[(2.0 + light * 3.0).clamp(1.0, 5.0) as usize] } else { ROCK[k as usize] }
    } else {
        let drift = (noise(u * 0.22, v * 0.22, 19) - 0.5) * 0.9;
        let k = light * 6.4 + 0.7 + drift + (grain - 0.5) * 0.55;
        let mut c = SNOW[k.clamp(0.0, 6.0) as usize];
        if let Some((_, across, along)) = run {
            // Groomed: clean, faintly striped down its length, with a shoulder of loose snow.
            let a = across.abs();
            let flat = SNOW[(light * 5.6 + 1.6).clamp(1.0, 6.0) as usize];
            c = if a > 0.9 {
                mix(c, SNOW[2], 0.35)
            } else {
                let stripe = (across * 11.0).rem_euclid(1.0) < 0.42;
                // The swinging tracks of somebody long gone.
                let track = |salt: f32| (across - 0.55 * (along * (0.34 + salt * 0.03) + salt * 2.0).sin()).abs() < 0.045;
                let c = mix(flat, SNOW[6], 0.25);
                if track(1.0) || track(2.3) {
                    mix(c, SNOW[2], 0.55)
                } else if stripe {
                    mix(c, SNOW[3], 0.35)
                } else {
                    c
                }
            };
        }
        c
    };
    // The far side of the crest stands back in the haze, so the skyline shows.
    let (high, cv) = q.crests[((x * q.res as f32) as usize).min(q.w - 1)];
    let behind = smooth((cv - 2.0 - v) / 7.0) * smooth((v - 8.0) / 30.0) * smooth((high - 6.0) / 24.0);
    let c = mix(c, [150.0, 172.0, 212.0], 0.62 * behind);
    c.map(|k| k.clamp(0.0, 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_four_worlds_share_one_mountain() {
        // The last column of each world and the first of the next see the same ground.
        for row in 0..2 {
            let (a, b) = (Quarter::new((0, row), 1), Quarter::new((1, row), 1));
            let far = (0..WORLD_H).filter(|&y| (a.ground[y * a.w + a.w - 1] - b.ground[y * b.w]).abs() > 9.0).count();
            assert!(far < WORLD_H / 8, "row {row}: {far} rows don't meet");
        }
        for col in 0..2 {
            let (a, b) = (Quarter::new((col, 0), 1), Quarter::new((col, 1), 1));
            let far = (0..WORLD_W).filter(|&x| (a.ground[(a.h - 1) * a.w + x] - b.ground[x]).abs() > 9.0).count();
            assert!(far < WORLD_W / 8, "column {col}: {far} columns don't meet");
        }
        // Flat where it meets the worlds round it; highest in the middle.
        for k in 0..30 {
            assert!(height(k as f32 * 16.0, 1.0) < 2.0 && height(0.0, k as f32 * 10.0) < 2.0);
            assert!(height(k as f32 * 16.0, DOWN) < 2.0);
        }
        let peak = (1..479).map(|x| (height(x as f32, crest(x as f32).1) * 10.0) as i32).max().unwrap();
        assert!(peak > 800 && peak <= (TOP * 10.0) as i32, "{peak}");
    }

    #[test]
    fn it_can_be_drawn() {
        let Ok(dir) = std::env::var("ART_OUT") else { return };
        let res = 4;
        let t = std::time::Instant::now();
        for row in 0..2 {
            for col in 0..2 {
                let q = Quarter::new((col, row), res);
                let mut raw = Vec::with_capacity(q.w * q.h * 3);
                for y in 0..q.h {
                    for x in 0..q.w {
                        let (fx, fy) = ((x as f32 + 0.5) / res as f32, (y as f32 + 0.5) / res as f32);
                        let g = ((x * 7919 + y * 104_729) % 97) as f32 / 97.0;
                        raw.extend(colour(&q, fx, fy, g));
                    }
                }
                std::fs::write(format!("{dir}/mountain-{col}{row}-{}x{}.rgb", q.w, q.h), raw).unwrap();
            }
        }
        println!("drawn in {:?}", t.elapsed());
    }
}

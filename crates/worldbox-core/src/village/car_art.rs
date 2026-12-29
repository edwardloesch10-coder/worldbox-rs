//! How the cars Dave sells look, drawn at whatever size they're wanted: side on, coming and going.
//! One drawing does for the price board, the showroom floor, the customers' bays and the road.

use super::car_lot::Ride;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shape {
    Beater,
    Cart,
    Hatch,
    Sedan,
    Pickup,
    Wagon,
    Van,
    Jeep,
    Rig,
    Convertible,
    Muscle,
    Roadster,
}

/// Which way it's going, as it's seen (side on, its nose is to the right).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum View {
    Side,
    Coming,
    Going,
}

pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 4]>,
}

type Rgb = [u8; 3];

const INK: Rgb = [28, 20, 24];
const GLASS: Rgb = [150, 206, 232];
const SHINE: Rgb = [226, 246, 255];
const CHROME: Rgb = [206, 212, 220];
const STEEL_DK: Rgb = [92, 98, 108];
const TYRE: Rgb = [48, 45, 52];
const LAMP: Rgb = [255, 244, 176];
const TAIL: Rgb = [232, 58, 46];
const SEAT: Rgb = [92, 58, 42];
const SKIN: Rgb = [232, 186, 148];
const HAIR: Rgb = [92, 58, 38];
const LOG: Rgb = [146, 94, 54];
const LOG_END: Rgb = [226, 186, 128];

/// Side on they're drawn in a box this big, standing on the bottom of it less a little; from the
/// front and back in one [`ACROSS`] wide.
const LONG: f32 = 104.0;
const ACROSS: f32 = 54.0;
const TALL: f32 = 62.0;
const FLOOR: f32 = 60.0;

fn lit(c: Rgb, by: i16) -> Rgb {
    c.map(|v| (v as i16 + by).clamp(0, 255) as u8)
}

/// The size of a picture of this view, `long` pixels being the length of a car side on.
pub fn size(view: View, long: usize) -> (usize, usize) {
    let k = long as f32 / LONG;
    let w = if view == View::Side { LONG } else { ACROSS };
    ((w * k).round() as usize, (TALL * k).round() as usize)
}

struct Pen {
    k: f32,
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

impl Pen {
    fn fill(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, inside: impl Fn(f32, f32) -> bool) {
        let (ax, ay) = ((x0 * self.k).floor().max(0.0) as usize, (y0 * self.k).floor().max(0.0) as usize);
        let (bx, by) = (((x1 * self.k).ceil().max(0.0) as usize).min(self.w), ((y1 * self.k).ceil().max(0.0) as usize).min(self.h));
        for y in ay..by {
            for x in ax..bx {
                if inside((x as f32 + 0.5) / self.k, (y as f32 + 0.5) / self.k) {
                    self.px[y * self.w + x] = [c[0], c[1], c[2], 255];
                }
            }
        }
    }

    /// (At least a pixel either way, so thin things don't vanish when it's small.)
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb) {
        let (x0, y0) = ((x * self.k).round() as isize, (y * self.k).round() as isize);
        let (x1, y1) = ((((x + w) * self.k).round() as isize).max(x0 + 1), (((y + h) * self.k).round() as isize).max(y0 + 1));
        for y in y0.max(0)..y1.min(self.h as isize) {
            for x in x0.max(0)..x1.min(self.w as isize) {
                self.px[y as usize * self.w + x as usize] = [c[0], c[1], c[2], 255];
            }
        }
    }

    fn oval(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgb) {
        self.fill(cx - rx, cy - ry, cx + rx, cy + ry, c, |x, y| ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) <= 1.0);
    }

    fn poly(&mut self, p: &[(f32, f32)], c: Rgb) {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &(x, y) in p {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        self.fill(x0, y0, x1, y1, c, |x, y| {
            let mut odd = false;
            let mut j = p.len() - 1;
            for i in 0..p.len() {
                let ((ax, ay), (bx, by)) = (p[i], p[j]);
                if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax {
                    odd = !odd;
                }
                j = i;
            }
            odd
        });
    }

    fn wheel(&mut self, cx: f32, r: f32, hub: Rgb) {
        let cy = FLOOR - r;
        self.oval(cx, cy, r + 1.6, r + 1.2, INK);
        self.oval(cx, cy, r, r, TYRE);
        self.oval(cx, cy, r * 0.62, r * 0.62, hub);
        self.oval(cx, cy, r * 0.24, r * 0.24, lit(hub, -90));
    }

    /// Somebody's head and shoulders, as far down as the bottom of the window.
    fn driver(&mut self, x: f32, y: f32, sill: f32) {
        let top = y + 4.4;
        self.fill(x - 5.4, top, x + 5.4, sill, [74, 112, 168], |px, py| py < sill && ((px - x) / 5.4).powi(2) + ((py - top - 4.6) / 4.6).powi(2) <= 1.0 || py >= top + 4.6 && py < sill);
        self.oval(x, y, 4.3, 4.6, SKIN);
        self.oval(x - 1.0, y - 2.4, 4.2, 2.8, HAIR);
    }

    /// A dark line round the whole of it.
    fn outlined(mut self) -> Picture {
        let on = |px: &[[u8; 4]], x: isize, y: isize| x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h && px[y as usize * self.w + x as usize][3] > 0;
        let was = self.px.clone();
        for y in 0..self.h as isize {
            for x in 0..self.w as isize {
                if !on(&was, x, y) && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| on(&was, x + dx, y + dy)) {
                    self.px[y as usize * self.w + x as usize] = [INK[0], INK[1], INK[2], 255];
                }
            }
        }
        Picture { width: self.w, height: self.h, pixels: self.px }
    }
}

/// A picture of a car, `long` pixels being its length side on (see [`size`]). `manned`: there's
/// somebody in it.
pub fn picture(r: &Ride, view: View, long: usize, manned: bool) -> Picture {
    let (w, h) = size(view, long);
    let mut p = Pen { k: long as f32 / LONG, w, h, px: vec![[0; 4]; w * h] };
    match view {
        View::Side => side(&mut p, r, manned),
        _ => end_on(&mut p, r, view == View::Coming, manned),
    }
    p.outlined()
}

/// A window with the light across it.
fn window(p: &mut Pen, q: &[(f32, f32)]) {
    p.poly(q, GLASS);
    let (x0, x1) = q.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v.0), a.1.max(v.0)));
    let (y0, y1) = q.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v.1), a.1.max(v.1)));
    let mid = x0 + (x1 - x0) * 0.62;
    let band = [(mid, y0), (mid + 3.4, y0), (mid - 1.0, y1), (mid - 4.4, y1)];
    p.poly(&band, SHINE);
}

fn side(p: &mut Pen, r: &Ride, manned: bool) {
    let (body, trim) = (r.paint, r.trim);
    let (hi, lo) = (lit(body, 42), lit(body, -36));
    // The usual lights and bumpers, at a height.
    let ends = |p: &mut Pen, x0: f32, x1: f32, y: f32| {
        p.rect(x1 - 4.0, y, 4.0, 5.0, LAMP);
        p.rect(x0, y, 3.4, 5.0, TAIL);
        p.rect(x1 - 7.0, y + 9.0, 8.4, 3.0, CHROME);
        p.rect(x0 - 1.4, y + 9.0, 8.4, 3.0, CHROME);
    };
    match r.shape {
        Shape::Cart => {
            for x in [26.0, 70.0] {
                p.rect(x, 15.0, 2.0, 26.0, CHROME);
            }
            p.rect(18.0, 11.0, 62.0, 5.0, trim);
            p.rect(18.0, 11.0, 62.0, 1.6, lit(trim, 50));
            p.rect(30.0, 28.0, 5.0, 14.0, SEAT);
            p.rect(30.0, 38.0, 19.0, 4.6, lit(SEAT, 30));
            if manned {
                p.driver(42.0, 25.0, 38.0);
            }
            p.rect(60.0, 30.0, 2.0, 10.0, INK);
            p.poly(&[(18.0, 41.0), (52.0, 41.0), (56.0, 46.0), (62.0, 46.0), (66.0, 34.0), (80.0, 36.0), (85.0, 46.0), (85.0, 53.0), (18.0, 53.0)], body);
            p.rect(18.0, 49.0, 67.0, 4.0, trim);
            p.rect(80.0, 39.0, 4.0, 4.0, LAMP);
            // Somebody's clubs
            p.rect(13.0, 30.0, 7.0, 20.0, [150, 60, 44]);
            for (x, y) in [(13.4, 24.0), (16.0, 21.0), (18.4, 25.0)] {
                p.rect(x, y, 1.4, 7.0, CHROME);
            }
            p.wheel(30.0, 7.0, CHROME);
            p.wheel(73.0, 7.0, CHROME);
        }
        Shape::Van => {
            p.poly(&[(6.0, 12.0), (12.0, 7.0), (82.0, 7.0), (90.0, 13.0), (97.0, 32.0), (97.0, 54.0), (6.0, 54.0)], trim);
            p.poly(&[(6.0, 33.0), (97.0, 32.0), (97.0, 54.0), (6.0, 54.0)], body);
            p.rect(6.0, 46.0, 91.0, 8.0, lo);
            p.rect(6.0, 32.0, 91.0, 2.0, CHROME);
            for x in [12.0, 32.0, 52.0] {
                window(p, &[(x, 15.0), (x + 16.0, 15.0), (x + 16.0, 28.0), (x, 28.0)]);
                // Curtains
                p.rect(x, 15.0, 3.0, 13.0, [196, 92, 70]);
            }
            window(p, &[(73.0, 15.0), (85.0, 15.0), (91.0, 29.0), (73.0, 29.0)]);
            if manned {
                p.driver(78.0, 20.4, 29.0);
            }
            for x in [50.0, 71.0] {
                p.rect(x, 14.0, 1.0, 38.0, lo);
            }
            // The board on the roof
            p.rect(30.0, 5.0, 2.0, 4.0, STEEL_DK);
            p.rect(66.0, 5.0, 2.0, 4.0, STEEL_DK);
            p.oval(49.0, 3.4, 34.0, 2.4, [250, 236, 160]);
            p.rect(18.0, 3.0, 62.0, 1.0, TAIL);
            ends(p, 6.0, 97.0, 37.0);
            p.wheel(26.0, 8.6, CHROME);
            p.wheel(79.0, 8.6, CHROME);
        }
        Shape::Rig => {
            // The logs, on their trailer
            p.rect(2.0, 46.0, 66.0, 5.0, STEEL_DK);
            for (y, x) in [(38.0, 2.0), (30.0, 5.0), (22.5, 8.0)] {
                p.rect(x, y, 58.0 - x, 8.4, LOG);
                p.rect(x, y, 58.0 - x, 2.0, lit(LOG, 34));
                p.rect(x, y + 6.6, 58.0 - x, 1.8, lit(LOG, -34));
                p.oval(x + 1.6, y + 4.2, 3.4, 4.2, LOG_END);
                p.oval(x + 1.6, y + 4.2, 1.4, 1.8, LOG);
            }
            for x in [16.0, 44.0] {
                p.rect(x, 19.0, 2.6, 30.0, STEEL_DK);
            }
            // The stack, the cab and its long nose
            p.rect(61.0, 3.0, 3.4, 40.0, CHROME);
            p.poly(&[(65.0, 11.0), (68.0, 8.0), (81.0, 8.0), (85.0, 28.0), (99.0, 30.0), (101.0, 34.0), (101.0, 53.0), (62.0, 53.0), (65.0, 45.0)], body);
            p.rect(66.0, 38.0, 35.0, 3.0, trim);
            p.rect(63.0, 47.0, 38.0, 6.0, lo);
            p.rect(85.0, 29.0, 14.0, 2.0, hi);
            window(p, &[(69.0, 13.0), (79.0, 13.0), (82.0, 27.0), (69.0, 27.0)]);
            if manned {
                p.driver(75.0, 18.6, 27.0);
            }
            p.rect(67.0, 29.0, 1.0, 20.0, lo);
            p.rect(98.0, 34.0, 4.0, 14.0, CHROME);
            p.rect(96.0, 31.6, 4.4, 4.4, LAMP);
            p.rect(94.0, 50.0, 9.0, 4.0, CHROME);
            for x in [70.0, 74.0, 78.0] {
                p.rect(x, 6.0, 2.0, 2.0, [255, 176, 60]);
            }
            for x in [11.0, 28.0, 60.0] {
                p.wheel(x, 7.6, CHROME);
            }
            p.wheel(88.0, 8.4, CHROME);
        }
        Shape::Jeep => {
            p.poly(&[(12.0, 14.0), (64.0, 14.0), (72.0, 31.0), (94.0, 32.0), (97.0, 36.0), (97.0, 50.0), (10.0, 50.0), (10.0, 32.0)], body);
            p.rect(12.0, 13.0, 53.0, 3.4, trim);
            p.rect(10.0, 44.0, 87.0, 6.0, lo);
            p.rect(72.0, 32.0, 23.0, 2.0, hi);
            window(p, &[(16.0, 19.0), (34.0, 19.0), (34.0, 30.0), (16.0, 30.0)]);
            window(p, &[(39.0, 19.0), (62.0, 19.0), (67.0, 30.0), (39.0, 30.0)]);
            if manned {
                p.driver(56.0, 23.4, 30.0);
            }
            p.rect(36.0, 17.0, 1.2, 30.0, lo);
            p.rect(68.0, 32.0, 1.2, 14.0, lo);
            // What's on the roof, and the spare
            p.rect(16.0, 10.0, 44.0, 1.6, STEEL_DK);
            for x in [16.0, 37.0, 58.0] {
                p.rect(x, 10.0, 1.6, 4.0, STEEL_DK);
            }
            p.rect(20.0, 4.6, 17.0, 5.6, [176, 124, 66]);
            p.rect(39.0, 6.0, 12.0, 4.2, [196, 62, 44]);
            p.rect(62.0, 8.6, 4.0, 3.4, LAMP);
            p.oval(8.6, 34.0, 4.8, 9.6, TYRE);
            p.oval(8.6, 34.0, 2.2, 4.8, CHROME);
            p.rect(93.0, 36.0, 4.0, 5.0, LAMP);
            p.rect(92.0, 45.0, 9.0, 4.0, STEEL_DK);
            p.wheel(27.0, 11.0, [150, 154, 158]);
            p.wheel(79.0, 11.0, [150, 154, 158]);
        }
        Shape::Pickup => {
            p.poly(&[(45.0, 14.0), (64.0, 14.0), (73.0, 30.0), (43.0, 30.0)], body);
            p.poly(&[(3.0, 29.0), (74.0, 29.0), (95.0, 31.0), (99.0, 36.0), (99.0, 51.0), (3.0, 51.0)], body);
            p.rect(45.0, 14.0, 19.0, 2.0, hi);
            p.rect(3.0, 45.0, 96.0, 6.0, lo);
            p.rect(3.0, 37.0, 96.0, 3.0, trim);
            p.rect(72.0, 30.0, 23.0, 1.8, hi);
            window(p, &[(48.0, 18.0), (62.0, 18.0), (69.0, 29.0), (48.0, 29.0)]);
            if manned {
                p.driver(57.0, 22.6, 29.0);
            }
            // Wood in the back
            for (x, y) in [(6.0, 24.0), (15.0, 24.0), (24.0, 24.0), (33.0, 24.0), (10.0, 17.6), (19.0, 17.6), (28.0, 17.6)] {
                p.oval(x + 4.0, y + 3.0, 4.6, 3.8, LOG);
                p.oval(x + 4.0, y + 3.0, 3.0, 2.5, LOG_END);
            }
            p.rect(3.0, 28.0, 40.0, 2.0, hi);
            p.rect(44.0, 30.0, 1.0, 18.0, lo);
            p.rect(71.0, 31.0, 1.0, 17.0, lo);
            ends(p, 3.0, 99.0, 34.0);
            p.wheel(23.0, 9.4, CHROME);
            p.wheel(82.0, 9.4, CHROME);
        }
        Shape::Convertible | Shape::Roadster => {
            let gold = r.shape == Shape::Roadster;
            p.rect(37.0, 26.0, 7.0, 10.0, trim);
            p.rect(50.0, 27.0, 6.0, 9.0, trim);
            if manned {
                p.driver(52.0, 22.0, 36.0);
            }
            p.poly(&[(60.0, 35.0), (68.0, 21.0), (70.6, 21.0), (66.0, 35.0)], GLASS);
            p.poly(&[(67.0, 21.0), (70.6, 21.0), (66.0, 35.0), (63.6, 35.0)], CHROME);
            if gold {
                p.poly(&[(3.0, 36.0), (12.0, 31.0), (34.0, 32.0), (40.0, 35.0), (62.0, 34.0), (88.0, 36.0), (101.0, 45.0), (101.0, 53.0), (3.0, 53.0)], body);
                p.poly(&[(12.0, 31.6), (34.0, 32.6), (36.0, 35.4), (8.0, 35.0)], hi);
                p.rect(66.0, 35.4, 22.0, 1.8, hi);
                p.poly(&[(3.0, 47.0), (101.0, 48.0), (101.0, 53.0), (3.0, 53.0)], lo);
                p.poly(&[(38.0, 41.0), (50.0, 41.0), (42.0, 47.0), (36.0, 47.0)], trim);
                p.rect(2.0, 24.0, 15.0, 3.0, trim);
                p.rect(9.0, 26.0, 2.4, 7.0, trim);
                p.rect(94.0, 43.0, 6.0, 3.0, LAMP);
                p.rect(3.0, 39.0, 3.4, 4.0, TAIL);
                p.wheel(23.0, 9.6, [250, 214, 110]);
                p.wheel(82.0, 9.0, [250, 214, 110]);
            } else {
                p.poly(&[(2.0, 35.0), (10.0, 32.0), (36.0, 33.0), (60.0, 34.0), (92.0, 35.0), (100.0, 40.0), (100.0, 53.0), (2.0, 53.0)], body);
                p.poly(&[(12.0, 28.0), (32.0, 29.0), (37.0, 34.0), (10.0, 34.0)], trim);
                p.rect(64.0, 35.0, 30.0, 2.0, hi);
                p.rect(2.0, 47.0, 98.0, 6.0, lo);
                p.rect(8.0, 43.0, 84.0, 1.6, CHROME);
                p.rect(60.0, 36.0, 1.0, 14.0, lo);
                p.rect(38.0, 36.0, 1.0, 14.0, lo);
                ends(p, 2.0, 100.0, 38.0);
                p.wheel(22.0, 8.8, CHROME);
                p.wheel(81.0, 8.8, CHROME);
            }
        }
        shape => {
            // A roof on a body: how the roof goes and how long the nose is, is most of the difference.
            let (roof, top): (&[(f32, f32)], f32) = match shape {
                Shape::Wagon => (&[(5.0, 34.0), (8.0, 17.0), (60.0, 17.0), (74.0, 34.0)], 17.0),
                Shape::Hatch => (&[(12.0, 34.0), (22.0, 15.0), (58.0, 15.0), (76.0, 34.0)], 15.0),
                Shape::Muscle => (&[(16.0, 35.0), (34.0, 21.0), (54.0, 21.0), (68.0, 35.0)], 21.0),
                Shape::Beater => (&[(20.0, 34.0), (30.0, 18.0), (56.0, 18.0), (70.0, 34.0)], 18.0),
                _ => (&[(20.0, 34.0), (33.0, 17.0), (59.0, 17.0), (73.0, 34.0)], 17.0),
            };
            p.poly(roof, if shape == Shape::Beater { trim } else { body });
            let (l, r0) = (roof[1].0, roof[2].0);
            p.rect(l + 1.0, top, r0 - l - 2.0, 2.0, hi);
            let (x0, x1) = match shape {
                Shape::Hatch => (9.0, 92.0),
                _ => (3.0, 100.0),
            };
            let belt = if shape == Shape::Muscle { 34.0 } else { 33.0 };
            p.poly(&[(x0, belt + 3.0), (x0 + 5.0, belt), (x1 - 8.0, belt + 0.6), (x1, belt + 6.0), (x1, 53.0), (x0, 53.0)], body);
            p.rect(x0 + 6.0, belt + 0.6, x1 - x0 - 15.0, 1.8, hi);
            p.rect(x0, 47.0, x1 - x0, 6.0, lo);
            // The glass, in two or three
            let mid = (l + r0) / 2.0 + 1.0;
            let slope = |x: f32, q: ((f32, f32), (f32, f32)), y: f32| x + (q.1 .0 - q.0 .0) * (y - q.0 .1) / (q.1 .1 - q.0 .1);
            let (gy0, gy1) = (top + 4.0, belt - 1.0);
            let lefts = [slope(roof[0].0, (roof[0], roof[1]), gy0) + 4.0, slope(roof[0].0, (roof[0], roof[1]), gy1) + 4.0];
            let rights = [slope(roof[3].0, (roof[3], roof[2]), gy0) - 4.0, slope(roof[3].0, (roof[3], roof[2]), gy1) - 4.0];
            if shape == Shape::Wagon {
                window(p, &[(lefts[0], gy0), (24.0, gy0), (24.0, gy1), (lefts[1], gy1)]);
                window(p, &[(27.0, gy0), (43.0, gy0), (43.0, gy1), (27.0, gy1)]);
                window(p, &[(46.0, gy0), (rights[0], gy0), (rights[1], gy1), (46.0, gy1)]);
            } else {
                window(p, &[(lefts[0], gy0), (mid - 1.5, gy0), (mid - 1.5, gy1), (lefts[1], gy1)]);
                window(p, &[(mid + 1.5, gy0), (rights[0], gy0), (rights[1], gy1), (mid + 1.5, gy1)]);
            }
            if manned {
                p.driver(mid + 7.4, gy0 + 4.4, gy1);
            }
            for x in [mid, rights[1] + 3.0] {
                p.rect(x, belt + 2.0, 1.0, 12.0, lo);
            }
            p.rect(mid + 3.0, belt + 5.0, 5.0, 1.4, CHROME);
            let hub = match shape {
                Shape::Wagon => {
                    // Its wood
                    p.rect(x0 + 5.0, belt + 4.0, 64.0, 9.0, trim);
                    p.rect(x0 + 5.0, belt + 4.0, 64.0, 1.4, lit(trim, 60));
                    p.rect(x0 + 5.0, belt + 12.0, 64.0, 1.4, lit(trim, 60));
                    for x in [23.0, 44.0, 71.0] {
                        p.rect(x, belt + 4.0, 1.6, 9.0, lit(trim, 60));
                    }
                    p.rect(14.0, 13.4, 40.0, 1.6, STEEL_DK);
                    p.rect(20.0, 8.0, 24.0, 5.6, [214, 88, 66]);
                    CHROME
                }
                Shape::Muscle => {
                    p.rect(x0 + 2.0, belt + 7.0, x1 - x0 - 8.0, 3.4, trim);
                    p.rect(74.0, 30.0, 14.0, 4.6, lit(body, -60));
                    p.rect(2.0, 27.0, 12.0, 2.6, body);
                    p.rect(7.0, 29.0, 2.0, 6.0, lo);
                    p.rect(1.0, 51.0, 8.0, 2.4, CHROME);
                    [230, 230, 226]
                }
                Shape::Hatch => {
                    p.rect(x0, 45.0, x1 - x0, 2.6, trim);
                    p.rect(16.0, 13.0, 10.0, 2.6, trim);
                    [70, 72, 80]
                }
                Shape::Beater => {
                    // Rust, a door off something else, and tape
                    p.rect(41.0, belt + 1.0, 18.0, 16.0, trim);
                    for (x, y, w, h) in [(12.0, 41.0, 11.0, 5.0), (74.0, 37.0, 8.0, 4.0), (86.0, 46.0, 9.0, 5.0), (30.0, 47.0, 8.0, 5.0)] {
                        p.oval(x, y, w * 0.6, h * 0.7, [112, 58, 34]);
                    }
                    p.rect(26.0, 35.0, 10.0, 2.4, [196, 196, 188]);
                    p.rect(3.0, 21.0, 1.2, 14.0, CHROME);
                    [150, 120, 92]
                }
                _ => {
                    p.rect(x0 + 2.0, belt + 8.0, x1 - x0 - 4.0, 1.8, trim);
                    CHROME
                }
            };
            ends(p, x0, x1, 38.5);
            let r = if shape == Shape::Muscle { 9.6 } else { 8.8 };
            p.wheel(x0 + 19.0, r, hub);
            p.wheel(x1 - 18.0, if shape == Shape::Beater { 7.4 } else { 8.8 }, hub);
        }
    }
}

/// From the front or the back, looking down on it a little, so there's its roof as well.
fn end_on(p: &mut Pen, r: &Ride, front: bool, manned: bool) {
    let (body, trim) = (r.paint, r.trim);
    let (hi, lo) = (lit(body, 42), lit(body, -36));
    let c = ACROSS / 2.0;
    let lamp = if front { LAMP } else { TAIL };
    // Half how wide it is, how high its roof is, and where the glass starts and stops.
    let (half, top, glass, sill) = match r.shape {
        Shape::Cart => (15.0, 10.0, 18.0, 36.0),
        Shape::Van => (21.0, 6.0, 16.0, 31.0),
        Shape::Rig => (21.0, 4.0, 13.0, 27.0),
        Shape::Jeep => (20.0, 9.0, 18.0, 31.0),
        Shape::Pickup => (20.0, 10.0, 19.0, 32.0),
        Shape::Convertible | Shape::Roadster => (20.5, 24.0, 26.0, 34.0),
        Shape::Muscle => (20.5, 15.0, 23.0, 34.0),
        _ => (19.0, 11.0, 20.0, 33.0),
    };
    for s in [-1.0, 1.0] {
        p.rect(c + s * (half - 4.0) - 3.6, 48.0, 7.2, 12.0, TYRE);
    }
    match r.shape {
        Shape::Cart => {
            for s in [-1.0, 1.0] {
                p.rect(c + s * 12.0 - 1.0, 14.0, 2.0, 24.0, CHROME);
            }
            p.rect(c - 8.0, 30.0, 16.0, 10.0, SEAT);
            if manned {
                p.driver(c, 24.0, 38.0);
            }
            p.rect(c - 15.0, 8.0, 30.0, 8.0, trim);
            p.rect(c - 15.0, 8.0, 30.0, 2.0, lit(trim, 50));
        }
        Shape::Convertible | Shape::Roadster => {
            p.rect(c - 14.0, 25.0, 11.0, 10.0, trim);
            p.rect(c + 3.0, 25.0, 11.0, 10.0, trim);
            if manned && !front {
                p.driver(c - 8.0, 21.0, 34.0);
            }
            if front {
                p.poly(&[(c - 15.0, 24.0), (c + 15.0, 24.0), (c + 18.0, 35.0), (c - 18.0, 35.0)], CHROME);
                p.poly(&[(c - 13.0, 26.0), (c + 13.0, 26.0), (c + 15.6, 34.0), (c - 15.6, 34.0)], GLASS);
                if manned {
                    p.driver(c - 8.0, 26.0, 34.0);
                }
            }
        }
        shape => {
            // The roof, going away, and the glass under it
            let roof = if shape == Shape::Beater { trim } else if shape == Shape::Van { r.trim } else { body };
            p.poly(&[(c - half + 5.0, top), (c + half - 5.0, top), (c + half - 2.0, glass), (c + half, sill + 2.0), (c - half, sill + 2.0), (c - half + 2.0, glass)], roof);
            p.poly(&[(c - half + 6.0, top + 1.0), (c + half - 6.0, top + 1.0), (c + half - 5.0, glass - 2.0), (c - half + 5.0, glass - 2.0)], lit(roof, 26));
            window(p, &[(c - half + 5.0, glass), (c + half - 5.0, glass), (c + half - 3.0, sill), (c - half + 3.0, sill)]);
            if manned {
                p.driver(c + if front { half * 0.4 } else { -half * 0.4 }, glass + 5.2, sill);
            }
            match shape {
                Shape::Van => {
                    p.oval(c, 5.0, 6.0, 4.4, [250, 236, 160]);
                    p.rect(c - 0.6, 1.0, 1.2, 8.0, TAIL);
                }
                Shape::Jeep => {
                    p.rect(c - 11.0, 4.0, 13.0, 6.0, [176, 124, 66]);
                    p.rect(c + 4.0, 5.4, 8.0, 4.4, [196, 62, 44]);
                }
                Shape::Wagon => p.rect(c - 9.0, 6.4, 18.0, 6.0, [214, 88, 66]),
                Shape::Muscle => {
                    for s in [-4.4, 1.4] {
                        p.rect(c + s, top, 3.0, glass - top, trim);
                    }
                }
                Shape::Rig => {
                    for s in [-1.0, 1.0] {
                        p.rect(c + s * (half + 1.6) - 1.6, 3.0, 3.2, 40.0, CHROME);
                    }
                    for x in [-9.0, -1.0, 7.0] {
                        p.rect(c + x, 3.0, 2.4, 2.4, [255, 176, 60]);
                    }
                }
                _ => {}
            }
        }
    }
    // The body
    p.poly(&[(c - half - 1.0, sill + 4.0), (c - half + 1.0, sill), (c + half - 1.0, sill), (c + half + 1.0, sill + 4.0), (c + half + 1.0, 54.0), (c - half - 1.0, 54.0)], body);
    p.rect(c - half + 1.0, sill, half * 2.0 - 2.0, 1.8, hi);
    p.rect(c - half - 1.0, 48.0, half * 2.0 + 2.0, 6.0, lo);
    let y = (sill + 5.0).max(38.0);
    match r.shape {
        Shape::Muscle => {
            for s in [-4.4, 1.4] {
                p.rect(c + s, sill, 3.0, y - sill, trim);
            }
        }
        Shape::Sedan | Shape::Pickup => p.rect(c - half - 1.0, 45.0, half * 2.0 + 2.0, 1.8, trim),
        Shape::Wagon if !front => p.rect(c - half + 2.0, sill + 3.0, half * 2.0 - 4.0, 8.0, trim),
        Shape::Cart => p.rect(c - half, 48.0, half * 2.0, 5.0, trim),
        _ => {}
    }
    if front {
        // The grille, with lamps either side
        let (gw, gh) = if r.shape == Shape::Rig { (half, 15.0) } else { (half - 1.0, 5.6) };
        p.rect(c - gw / 2.0, y - 0.6, gw, gh, CHROME);
        for k in 0..4 {
            p.rect(c - gw / 2.0 + 1.4 + k as f32 * gw / 4.0, y + 0.4, (gw / 4.0 - 1.8).max(1.0), gh - 2.0, STEEL_DK);
        }
        for s in [-1.0, 1.0] {
            p.oval(c + s * (half - 4.4), y + 2.4, 3.6, 3.4, lamp);
        }
    } else {
        for s in [-1.0, 1.0] {
            p.rect(c + s * (half - 3.6) - 3.0, y, 6.0, 4.6, lamp);
        }
        p.rect(c - 5.0, y + 1.0, 10.0, 4.6, [244, 240, 222]);
        p.rect(c - 3.4, y + 2.6, 6.8, 1.2, [66, 88, 142]);
        match r.shape {
            Shape::Jeep => {
                p.oval(c, 33.0, 8.4, 8.4, TYRE);
                p.oval(c, 33.0, 4.6, 4.6, CHROME);
            }
            // (There's what they're carrying to be seen from behind.)
            Shape::Pickup | Shape::Rig => {
                let (from, high) = if r.shape == Shape::Rig { (12.0, 4) } else { (22.0, 2) };
                for row in 0..high {
                    for k in 0..3 {
                        let (x, y) = (c - 11.0 + k as f32 * 11.0, from + row as f32 * 8.0);
                        p.oval(x, y + 4.0, 5.8, 4.6, LOG);
                        p.oval(x, y + 4.0, 4.0, 3.2, LOG_END);
                        p.oval(x, y + 4.0, 1.4, 1.2, LOG);
                    }
                }
            }
            Shape::Roadster => p.rect(c - half, sill - 4.0, half * 2.0, 3.0, trim),
            Shape::Cart => {
                p.rect(c - 9.0, 28.0, 7.0, 14.0, [150, 60, 44]);
                p.rect(c - 8.0, 22.0, 1.4, 7.0, CHROME);
                p.rect(c - 5.0, 20.0, 1.4, 8.0, CHROME);
            }
            _ => {}
        }
    }
    p.rect(c - half - 2.0, 50.0, half * 2.0 + 4.0, 3.0, if r.shape == Shape::Jeep { STEEL_DK } else { CHROME });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::village::car_lot::STOCK;

    #[test]
    fn every_car_is_drawn_from_every_side() {
        for r in &STOCK {
            for long in [56, 96, 156] {
                for view in [View::Side, View::Coming, View::Going] {
                    let p = picture(r, view, long, true);
                    assert_eq!((p.width, p.height), size(view, long));
                    let on = p.pixels.iter().filter(|c| c[3] > 0).count();
                    assert!(on * 10 > p.pixels.len() * 3, "{} {view:?}", r.name);
                    // Standing on the ground
                    let low = (0..p.pixels.len()).rev().find(|&i| p.pixels[i][3] > 0).unwrap() / p.width;
                    assert!(low + 2 >= p.height * 58 / 62, "{} {view:?}", r.name);
                }
            }
        }
        if let Ok(dir) = std::env::var("CAR_PICTURES") {
            for (i, r) in STOCK.iter().enumerate() {
                for (v, view) in [View::Side, View::Coming, View::Going].into_iter().enumerate() {
                    for long in [56, 156] {
                        let p = picture(r, view, long, true);
                        let mut out = format!("P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n", p.width, p.height).into_bytes();
                        out.extend(p.pixels.iter().flatten());
                        std::fs::write(format!("{dir}/car-{i:02}-{v}-{long}.pam"), out).unwrap();
                    }
                }
            }
        }
    }
}

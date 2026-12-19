//! Classic Village generator: a small inland Northern California town of 16 buildings, each a
//! 48x48 exterior with a clickable 48x48 cutaway interior. Downtown (Redwood Coffee, General
//! Store, Library & Studio, Victorian Inn) is in local vernacular styles: false-front clapboard
//! storefronts, a white Carpenter Gothic library with a Mendocino-style redwood water tank and a
//! painted-lady Victorian inn. Round it (see `town_extras`): the loggers' bar, a run-down antique
//! shop, a junky trailer, a car dealership out on the highway, the steel water tower, the town
//! park, the elementary school, a steepled church, the ball field and three houses. The downtown
//! shops are stocked with crisp 16x16 interactive items on walkable Ground floor cells.

mod town_extras;
use town_extras as te;

use crate::world::{
    custom_structure_tile_rect, CustomItem, TileKind, World, WorldItem, WORLD_H, WORLD_W,
};

struct Canvas {
    w: usize,
    h: usize,
    palette: Vec<&'static str>,
    px: Vec<u8>,
}

impl Canvas {
    fn new(w: usize, h: usize, palette: &[&'static str]) -> Self {
        debug_assert!(palette.len() <= 15, "palette max is 15 colors");
        Self {
            w,
            h,
            palette: palette.to_vec(),
            px: vec![0; w * h],
        }
    }

    fn set(&mut self, x: isize, y: isize, col: u8) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.px[y as usize * self.w + x as usize] = col;
        }
    }

    fn rect(&mut self, x0: isize, y0: isize, rw: isize, rh: isize, col: u8) {
        for y in y0..(y0 + rh) {
            for x in x0..(x0 + rw) {
                self.set(x, y, col);
            }
        }
    }

    fn hline(&mut self, x0: isize, x1: isize, y: isize, col: u8) {
        for x in x0..=x1 {
            self.set(x, y, col);
        }
    }

    fn vline(&mut self, x: isize, y0: isize, y1: isize, col: u8) {
        for y in y0..=y1 {
            self.set(x, y, col);
        }
    }

    fn stroke_rect(&mut self, x0: isize, y0: isize, rw: isize, rh: isize, col: u8) {
        self.hline(x0, x0 + rw - 1, y0, col);
        self.hline(x0, x0 + rw - 1, y0 + rh - 1, col);
        self.vline(x0, y0, y0 + rh - 1, col);
        self.vline(x0 + rw - 1, y0, y0 + rh - 1, col);
    }

    fn circle(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, col: u8) {
        let x0 = (cx - rx - 1.0).floor() as isize;
        let x1 = (cx + rx + 1.0).ceil() as isize;
        let y0 = (cy - ry - 1.0).floor() as isize;
        let y1 = (cy + ry + 1.0).ceil() as isize;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = (x as f32 - cx) / rx;
                let dy = (y as f32 - cy) / ry;
                if dx * dx + dy * dy <= 1.0 {
                    self.set(x, y, col);
                }
            }
        }
    }

    /// Draws a 3/4-perspective pitched/hipped roof with staggered overlapping shingle tiles,
    /// directional top-left sunlight, warm ridge highlight, and crisp bargeboard trim.
    #[allow(clippy::too_many_arguments)]
    fn shingled_roof(
        &mut self,
        cx: isize,
        y_top: isize,
        y_bot: isize,
        half_top: isize,
        half_bot: isize,
        outline: u8,
        dark: u8,
        mid: u8,
        hi: u8,
        trim: u8,
    ) {
        let rows = (y_bot - y_top).max(1);
        for y in y_top..=y_bot {
            let t = y - y_top;
            let half = half_top + ((half_bot - half_top) * t) / rows;
            let x0 = (cx - half).max(1);
            let x1 = (cx + half).min(self.w as isize - 2);
            let course = (y - y_top) % 3;
            let offset = if ((y - y_top) / 3) % 2 == 0 { 0 } else { 2 };
            for x in x0..=x1 {
                let col = if y == y_top || y == y_bot || x == x0 || x == x1 {
                    outline
                } else if y == y_top + 1 {
                    hi
                } else if y == y_bot - 1 {
                    trim
                } else if x == x0 + 1 || x == x1 - 1 {
                    trim
                } else {
                    let is_joint = (x + offset) % 4 == 0;
                    if course == 2 {
                        dark
                    } else if course == 0 {
                        if is_joint {
                            dark
                        } else if x < cx + 2 {
                            hi
                        } else {
                            mid
                        }
                    } else if is_joint {
                        dark
                    } else if x > cx + 6 {
                        dark
                    } else {
                        mid
                    }
                };
                self.set(x, y, col);
            }
        }
    }

    /// Adds a subtle 1px dark outer silhouette outline around transparent pixels touching opaque art.
    fn auto_silhouette_outline(&mut self, outline: u8, skip_col: u8) {
        let orig = self.px.clone();
        for y in 0..self.h as isize {
            for x in 0..self.w as isize {
                if orig[y as usize * self.w + x as usize] != 0 {
                    continue;
                }
                let touches = [(-1isize, 0), (1, 0), (0, -1), (0, 1)].iter().any(|&(dx, dy)| {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx >= 0 && ny >= 0 && (nx as usize) < self.w && (ny as usize) < self.h {
                        let v = orig[ny as usize * self.w + nx as usize];
                        v != 0 && v != skip_col
                    } else {
                        false
                    }
                });
                if touches {
                    self.set(x, y, outline);
                }
            }
        }
    }

    /// Glyph for the town's tiny 3x5 sign font: (width, rows as bit patterns, MSB = left).
    /// `I` is 1px wide, `N` 4px and `M` 5px so they read clearly at this size.
    fn glyph(ch: char) -> (isize, [u8; 5]) {
        match ch {
            'A' => (3, [0b010, 0b101, 0b111, 0b101, 0b101]),
            'B' => (3, [0b110, 0b101, 0b110, 0b101, 0b110]),
            'C' => (3, [0b011, 0b100, 0b100, 0b100, 0b011]),
            'D' => (3, [0b110, 0b101, 0b101, 0b101, 0b110]),
            'E' => (3, [0b111, 0b100, 0b110, 0b100, 0b111]),
            'F' => (3, [0b111, 0b100, 0b110, 0b100, 0b100]),
            'G' => (3, [0b011, 0b100, 0b101, 0b101, 0b011]),
            'H' => (3, [0b101, 0b101, 0b111, 0b101, 0b101]),
            'I' => (1, [0b1, 0b1, 0b1, 0b1, 0b1]),
            'K' => (3, [0b101, 0b101, 0b110, 0b101, 0b101]),
            'L' => (3, [0b100, 0b100, 0b100, 0b100, 0b111]),
            'M' => (5, [0b10001, 0b11011, 0b10101, 0b10001, 0b10001]),
            'N' => (4, [0b1001, 0b1101, 0b1011, 0b1001, 0b1001]),
            'O' => (3, [0b010, 0b101, 0b101, 0b101, 0b010]),
            'P' => (3, [0b110, 0b101, 0b110, 0b100, 0b100]),
            'Q' => (3, [0b010, 0b101, 0b101, 0b110, 0b011]),
            'R' => (3, [0b110, 0b101, 0b110, 0b101, 0b101]),
            'S' => (3, [0b011, 0b100, 0b010, 0b001, 0b110]),
            'T' => (3, [0b111, 0b010, 0b010, 0b010, 0b010]),
            'U' => (3, [0b101, 0b101, 0b101, 0b101, 0b111]),
            'W' => (5, [0b10001, 0b10001, 0b10101, 0b10101, 0b01010]),
            'Y' => (3, [0b101, 0b101, 0b010, 0b010, 0b010]),
            '2' => (3, [0b111, 0b001, 0b111, 0b100, 0b111]),
            '3' => (3, [0b111, 0b001, 0b011, 0b001, 0b111]),
            _ => (2, [0; 5]),
        }
    }

    /// Writes `s` in the 3x5 sign font, each font pixel drawn as a `scale`x`scale` block, with its
    /// top-left at `(x, y)`. Returns the text's width in pixels.
    fn text_scaled(&mut self, x: isize, y: isize, s: &str, col: u8, scale: isize) -> isize {
        let mut cx = x;
        for ch in s.chars() {
            let (w, rows) = Self::glyph(ch);
            for (ry, bits) in rows.iter().enumerate() {
                for rx in 0..w {
                    if bits & (1 << (w - 1 - rx)) != 0 {
                        self.rect(cx + rx * scale, y + ry as isize * scale, scale, scale, col);
                    }
                }
            }
            cx += (w + 1) * scale;
        }
        cx - x - scale
    }

    /// Writes `s` in the 3x5 sign font with its top-left at `(x, y)`; returns the width.
    fn text(&mut self, x: isize, y: isize, s: &str, col: u8) -> isize {
        self.text_scaled(x, y, s, col, 1)
    }

    /// Width in pixels of `s` in the sign font at `scale`.
    fn text_width_scaled(s: &str, scale: isize) -> isize {
        s.chars().map(|c| (Self::glyph(c).0 + 1) * scale).sum::<isize>() - scale
    }

    /// Width in pixels of `s` in the 3x5 sign font.
    fn text_width(s: &str) -> isize {
        Self::text_width_scaled(s, 1)
    }

    /// Straight 1px line from `(x0, y0)` to `(x1, y1)` (inclusive).
    fn line(&mut self, x0: isize, y0: isize, x1: isize, y1: isize, col: u8) {
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for i in 0..=steps {
            let x = x0 + ((x1 - x0) * i + steps / 2 * (x1 - x0).signum()) / steps;
            let y = y0 + ((y1 - y0) * i + steps / 2 * (y1 - y0).signum()) / steps;
            self.set(x, y, col);
        }
    }

    /// Encodes the grid into our compact math-expression RLE format `WxH|#pal,...|row0/row1/...`.
    fn encode(&self) -> String {
        fn idx_char(idx: u8) -> char {
            match idx {
                0..=9 => (b'0' + idx) as char,
                10..=15 => (b'a' + (idx - 10)) as char,
                _ => '0',
            }
        }
        let mut out = format!("{}x{}|{}|", self.w, self.h, self.palette.join(","));
        for y in 0..self.h {
            if y > 0 {
                out.push('/');
            }
            let row = &self.px[y * self.w..(y + 1) * self.w];
            let mut x = 0;
            while x < self.w {
                let v = row[x];
                let mut run = 1;
                while x + run < self.w && row[x + run] == v {
                    run += 1;
                }
                if run >= 3 {
                    out.push(idx_char(v));
                    out.push('*');
                    out.push_str(&run.to_string());
                    if x + run < self.w {
                        out.push(' ');
                    }
                } else {
                    for _ in 0..run {
                        out.push(idx_char(v));
                    }
                }
                x += run;
            }
        }
        out
    }
}

/// Shared Stardew-style 48x48 cutaway interior shell:
/// - 3/4 top-down north wall (7px tall with plaster, wainscoting & crown molding)
/// - Staggered hardwood plank floor (two close warm wood tones -> 100% Ground!)
/// - Framed bottom-center doorway + welcome mat
fn make_interior_shell_48(
    palette: &[&'static str],
    wall_dark: u8,
    wall_panel: u8,
    wall_wainscot: u8,
    floor_a: u8,
    floor_b: u8,
    mat_col: u8,
) -> Canvas {
    let mut c = Canvas::new(48, 48, palette);
    c.rect(0, 0, 48, 48, wall_dark);
    c.rect(2, 2, 44, 4, wall_panel);
    c.rect(2, 6, 44, 2, wall_wainscot);
    c.hline(2, 45, 8, wall_dark);
    for y in 9..46 {
        let is_seam = y % 4 == 0;
        let stagger = if (y / 4) % 2 == 0 { 0 } else { 5 };
        for x in 2..46 {
            let plank = if is_seam || (x + stagger) % 10 == 0 {
                floor_b
            } else {
                floor_a
            };
            c.set(x, y, plank);
        }
    }
    c.hline(2, 45, 9, floor_b);
    c.rect(20, 46, 8, 2, floor_a);
    c.rect(19, 45, 1, 3, wall_dark);
    c.rect(28, 45, 1, 3, wall_dark);
    c.rect(20, 42, 8, 3, mat_col);
    c.stroke_rect(20, 42, 8, 3, wall_dark);
    c
}

// ---------------------------------------------------------------------------
// 1. Redwood Coffee (48x48 sage-green board-and-batten false-front coffee house)
// ---------------------------------------------------------------------------
fn cafe_exterior() -> String {
    // 1 outline  2 sage dark  3 sage mid  4 sage light  5 cream trim  6 cream shadow
    // 7 wood dark  8 wood mid  9 window bright  a window glow  b sign red  c tin dark
    // d tin light  e plant green  f concrete
    let mut c = Canvas::new(
        48,
        48,
        &[
            "#1c1a1d", "#4b6650", "#6f8f74", "#98b59a", "#f2ead7", "#cbbfa3", "#4f3322",
            "#87593a", "#fff3b8", "#eaa944", "#8e2d29", "#3d4650", "#7f8a94", "#3f7a45",
            "#a3a29c",
        ],
    );

    // Concrete sidewalk the shop sits on
    c.rect(1, 44, 46, 3, 15);
    c.hline(1, 46, 47, 1);
    for x in (5..46).step_by(9) {
        c.vline(x, 44, 46, 13);
    }

    // Stovepipe peeking over the false front, with a curl of steam
    c.rect(37, 0, 3, 6, 1);
    c.vline(38, 1, 5, 13);
    c.set(40, 0, 5);
    c.set(41, 1, 5);

    // Raised pediment on the false front
    c.rect(15, 1, 18, 5, 1);
    c.rect(16, 2, 16, 3, 5);
    c.hline(16, 31, 4, 6);

    // False-front facade: sage-green board-and-batten
    c.rect(4, 5, 40, 39, 1);
    c.rect(5, 6, 38, 37, 3);
    for x in (7..42).step_by(4) {
        c.vline(x, 10, 42, 4);
        c.vline(x + 1, 10, 42, 2);
    }
    c.rect(41, 6, 2, 37, 2);

    // Cream cornice with brackets
    c.rect(3, 5, 42, 3, 1);
    c.hline(4, 43, 6, 5);
    c.hline(4, 43, 7, 6);
    for x in [5, 14, 23, 24, 33, 42] {
        c.set(x, 8, 5);
        c.set(x, 9, 6);
    }

    // Hand-painted sign: COFFEE in cream on barn red
    c.rect(8, 11, 32, 9, 1);
    c.rect(9, 12, 30, 7, 11);
    let tw = Canvas::text_width("COFFEE");
    c.text(9 + (30 - tw) / 2, 13, "COFFEE", 5);

    // Corrugated tin awning over the storefront
    c.rect(2, 22, 44, 5, 1);
    c.rect(3, 23, 42, 3, 12);
    for x in (3..45).step_by(2) {
        c.vline(x, 23, 25, 13);
    }
    c.hline(5, 42, 27, 2);

    // Big display windows with the warm glow of the espresso bar
    for x0 in [6, 29] {
        c.rect(x0, 28, 13, 12, 1);
        c.rect(x0 + 1, 29, 11, 10, 5);
        c.rect(x0 + 2, 30, 9, 8, 10);
        c.rect(x0 + 2, 30, 9, 3, 9);
        c.vline(x0 + 6, 30, 37, 5);
        // Kickplate under the window
        c.rect(x0, 40, 13, 4, 1);
        c.rect(x0 + 1, 41, 11, 2, 8);
    }
    // Coffee cup decal in the left window
    c.rect(9, 34, 3, 2, 5);
    c.set(12, 34, 5);
    c.set(10, 33, 6);

    // Glass-paned wood door with transom
    c.rect(20, 27, 8, 17, 1);
    c.rect(21, 28, 6, 15, 8);
    c.rect(22, 28, 4, 2, 9);
    c.rect(22, 31, 4, 6, 9);
    c.rect(22, 34, 4, 3, 10);
    c.set(25, 38, 10);
    c.hline(21, 26, 42, 7);

    // Bench out front, potted plants by the door, chalkboard A-frame
    c.rect(7, 40, 11, 1, 1);
    c.rect(7, 41, 11, 1, 8);
    c.vline(8, 42, 43, 1);
    c.vline(16, 42, 43, 1);
    for px in [18, 28] {
        c.rect(px, 41, 2, 3, 7);
        c.circle(px as f32 + 0.5, 39.5, 1.6, 1.6, 14);
    }
    c.rect(41, 37, 5, 8, 1);
    c.rect(42, 38, 3, 5, 12);
    c.set(42, 39, 5);
    c.set(43, 40, 5);
    c.set(44, 41, 10);
    c.encode()
}

fn cafe_interior() -> String {
    // 1:#281a15 wall_dark  2:#e8d4b4 cream_wall 3:#8c5a34 wainscot   4:#d6a972 floor_a
    // 5:#c99c66 floor_b    6:#52311c wood_dark  7:#b53832 rug_red    8:#f7ebd6 cream_marble
    // 9:#f2b744 pastry_gd  a:#9db0c4 steel      b:#3d7f46 plant_dk   c:#69b359 plant_hi
    // d:#e86a82 tart_pink  e:#fff4b8 lamp_glow  f:#3b2d38 chalkboard
    let mut c = make_interior_shell_48(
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
    // Chalkboard coffee menu + sunny framed window + hanging pendant lamps on north wall
    c.rect(5, 2, 14, 5, 1);
    c.rect(6, 3, 12, 3, 15);
    c.hline(7, 16, 4, 8);
    c.hline(7, 13, 5, 9);
    c.rect(25, 2, 11, 5, 1);
    c.rect(26, 3, 9, 3, 14);
    c.vline(30, 3, 5, 3);
    c.set(22, 3, 9); // small hanging coffee plaque
    // Marble-topped espresso bar counter + glass pastry cabinet
    c.rect(4, 10, 31, 7, 1);
    c.rect(5, 11, 29, 3, 8);
    c.rect(5, 14, 29, 2, 6);
    for x in (8..32).step_by(5) {
        c.vline(x, 14, 15, 3);
    }
    // Gleaming espresso machine + golden mug
    c.rect(6, 9, 7, 4, 1);
    c.rect(7, 10, 5, 2, 10);
    c.set(8, 10, 14);
    c.set(11, 11, 7);
    c.rect(14, 11, 2, 2, 9);
    // Glass pastry display cabinet
    c.rect(19, 10, 14, 4, 1);
    c.rect(20, 11, 12, 2, 14);
    for (x, col) in [(21, 9), (23, 13), (25, 9), (27, 13), (29, 9), (31, 13)] {
        c.set(x, 12, col);
    }
    // Cozy round wooden barstools right in front of espresso bar!
    for sx in [8isize, 14, 21, 28] {
        c.rect(sx, 18, 3, 2, 6);
        c.set(sx + 1, 18, 3);
    }
    // Lush potted fiddle-leaf cafe plants in corners
    c.rect(39, 10, 5, 6, 1);
    c.rect(40, 13, 3, 2, 3);
    c.circle(41.5, 11.5, 2.8, 2.2, 11);
    c.circle(41.0, 10.8, 1.8, 1.4, 12);
    c.rect(4, 38, 5, 6, 1);
    c.rect(5, 41, 3, 2, 3);
    c.circle(6.5, 39.5, 2.6, 2.2, 11);
    c.circle(6.0, 38.8, 1.6, 1.3, 12);
    // Woven crimson & cream checkered rug in center
    c.rect(15, 23, 18, 13, 7);
    c.stroke_rect(16, 24, 16, 11, 8);
    c.rect(18, 26, 12, 7, 8);
    c.rect(20, 28, 8, 3, 7);
    // Three cozy round bistro tables with flanking wooden chairs & rose vases
    for &(tx, ty) in &[(6isize, 24isize), (36, 23), (36, 35)] {
        c.rect(tx, ty + 1, 7, 6, 1);
        c.rect(tx + 1, ty + 2, 5, 4, 3);
        c.rect(tx + 2, ty + 3, 3, 2, 8);
        c.set(tx + 3, ty + 3, 13);
        c.rect(tx - 2, ty + 3, 2, 3, 6);
        c.rect(tx + 7, ty + 3, 2, 3, 6);
    }
    c.encode()
}

// ---------------------------------------------------------------------------
// 2. General Store (48x48 white clapboard false-front with a tin-roofed porch)
// ---------------------------------------------------------------------------
fn general_store_exterior() -> String {
    // 1 outline  2 white shadow  3 white  4 red dark  5 red  6 cream letters  7 wood dark
    // 8 wood mid  9 porch boards  a window bright  b window glow  c tin dark  d tin light
    // e produce green  f produce orange
    let mut c = Canvas::new(
        48,
        48,
        &[
            "#1c1a1d", "#bdb8ac", "#ecebe3", "#6b1f1c", "#a3322b", "#f4ead0", "#4b3222",
            "#7a5233", "#a87b4d", "#fff3b8", "#eaa944", "#474c55", "#868d96", "#4f8a3f",
            "#d8643a",
        ],
    );

    // Small red pediment on top of the false front
    c.rect(18, 1, 12, 4, 1);
    c.rect(19, 2, 10, 3, 5);
    c.hline(19, 28, 2, 4);

    // White clapboard false front with red corner boards and cap
    c.rect(3, 4, 42, 40, 1);
    c.rect(4, 5, 40, 38, 3);
    for y in (6..42).step_by(2) {
        c.hline(4, 43, y, 2);
    }
    c.hline(4, 43, 5, 5);
    c.vline(4, 5, 42, 5);
    c.vline(43, 5, 42, 4);

    // Two-line sign: GENERAL / STORE
    c.rect(7, 8, 34, 15, 1);
    c.rect(8, 9, 32, 13, 5);
    c.hline(8, 39, 9, 4);
    let w1 = Canvas::text_width("GENERAL");
    let w2 = Canvas::text_width("STORE");
    c.text(8 + (32 - w1) / 2, 10, "GENERAL", 6);
    c.text(8 + (32 - w2) / 2, 16, "STORE", 6);

    // Tin porch roof
    c.rect(1, 24, 46, 4, 1);
    c.rect(2, 25, 44, 2, 12);
    for x in (2..46).step_by(2) {
        c.vline(x, 25, 26, 13);
    }
    c.hline(4, 43, 28, 2);

    // Shop windows with four lights each
    for x0 in [6, 30] {
        c.rect(x0, 29, 12, 10, 1);
        c.rect(x0 + 1, 30, 10, 8, 11);
        c.rect(x0 + 1, 30, 10, 3, 10);
        c.vline(x0 + 5, 30, 37, 3);
        c.hline(x0 + 1, x0 + 10, 33, 3);
    }

    // Double doors with glass
    c.rect(19, 29, 10, 13, 1);
    c.rect(20, 30, 8, 11, 8);
    c.vline(23, 30, 40, 7);
    c.vline(24, 30, 40, 7);
    c.rect(21, 31, 2, 5, 10);
    c.rect(25, 31, 2, 5, 10);
    c.set(22, 37, 11);
    c.set(25, 37, 11);

    // Porch posts
    for x0 in [2, 43] {
        c.rect(x0, 28, 3, 13, 1);
        c.vline(x0 + 1, 28, 40, 3);
    }

    // Plank boardwalk and front step
    c.rect(1, 41, 46, 4, 1);
    c.rect(2, 42, 44, 2, 9);
    for x in (6..46).step_by(6) {
        c.vline(x, 42, 43, 8);
    }
    c.rect(19, 44, 10, 3, 1);
    c.rect(20, 45, 8, 1, 9);

    // Produce crates (apples, greens) and a pumpkin by the right window
    c.rect(6, 37, 6, 5, 1);
    c.rect(7, 39, 4, 2, 8);
    for x in [7, 9] {
        c.set(x, 38, 15);
    }
    c.set(8, 37, 15);
    c.set(10, 38, 15);
    c.rect(12, 37, 6, 5, 1);
    c.rect(13, 39, 4, 2, 8);
    c.hline(13, 16, 38, 14);
    c.set(14, 37, 14);
    c.circle(36.0, 39.5, 2.4, 1.8, 1);
    c.circle(36.0, 39.5, 1.6, 1.0, 15);
    c.set(36, 37, 14);
    c.encode()
}

fn general_store_interior() -> String {
    // 1:#231e1a wall_dark  2:#e6cfa5 plaster    3:#7d522e wainscot   4:#d9b884 floor_a
    // 5:#ccb07c floor_b    6:#4a2e1a shelf_dk   7:#2b6e49 rug_green  8:#d9483b jar_red
    // 9:#f2c14e brass_gd   a:#4d8fc9 jar_blue   b:#b57b38 crate_gd   c:#5aa655 herb_grn
    // d:#f7efe0 cloth_crm  e:#fff2a6 lamp       f:#784d2c oak_mid
    let mut c = make_interior_shell_48(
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
    // Wall-to-wall stocked mercantile shelves along north wall
    c.rect(3, 2, 42, 8, 1);
    c.rect(4, 3, 40, 6, 6);
    c.hline(4, 43, 5, 15);
    c.hline(4, 43, 8, 15);
    for (i, x) in (5..42).step_by(3).enumerate() {
        let col = [8, 9, 10, 12, 13][i % 5];
        c.rect(x, 3, 2, 2, col);
        c.rect(x, 6, 2, 2, [10, 12, 8, 13, 9][i % 5]);
    }
    // L-shaped oak checkout counter on west with brass register, lamp & ledger
    c.rect(3, 14, 10, 20, 1);
    c.rect(4, 15, 8, 18, 15);
    c.rect(5, 16, 6, 16, 3);
    c.rect(6, 18, 4, 4, 1);
    c.rect(7, 19, 2, 2, 9);
    c.rect(6, 25, 4, 3, 13);
    c.set(8, 30, 14); // counter brass lantern
    // Right display tables, cloth bolts, potion jars & supply crates
    c.rect(34, 13, 10, 8, 1);
    c.rect(35, 14, 8, 6, 11);
    c.rect(36, 15, 2, 4, 8);
    c.rect(39, 15, 3, 4, 10);
    c.rect(35, 25, 9, 9, 1);
    c.rect(36, 26, 7, 7, 15);
    c.rect(37, 27, 2, 2, 12);
    c.rect(40, 27, 2, 2, 9);
    c.rect(38, 30, 3, 2, 14);
    // Corner apple & herb barrels in south corners
    c.rect(4, 37, 6, 6, 1);
    c.rect(5, 38, 4, 4, 11);
    c.rect(6, 39, 2, 2, 8);
    c.rect(38, 37, 6, 6, 1);
    c.rect(39, 38, 4, 4, 11);
    c.rect(40, 39, 2, 2, 12);
    // Braided forest-green & gold-trimmed runner rug in center
    c.rect(17, 17, 14, 22, 7);
    c.stroke_rect(18, 18, 12, 20, 13);
    c.stroke_rect(20, 20, 8, 16, 9);
    c.rect(21, 21, 6, 14, 7);
    c.encode()
}

// ---------------------------------------------------------------------------
// 3. Library & Studio (48x48 white Carpenter Gothic front gable + Mendocino water tower)
// ---------------------------------------------------------------------------
fn library_studio_exterior() -> String {
    // 1 outline  2 white shadow  3 white  4 shingle dark  5 shingle mid  6 shingle light
    // 7 redwood dark  8 redwood mid  9 redwood light  a window bright  b window glow / poppies
    // c blue-grey trim  d blue-grey light  e garden green  f iron hoop grey
    let mut c = Canvas::new(
        48,
        48,
        &[
            "#1c1a1d", "#c6c3b8", "#eeede6", "#4f463f", "#6f6156", "#94816f", "#5e3020",
            "#8f4a2f", "#ba6e48", "#fff3b8", "#eaa944", "#36536d", "#5d7e98", "#3f7a3f",
            "#9d9b94",
        ],
    );

    // --- Mendocino water tower on the right: shingled redwood tower + stave tank ---
    // Tapering shingled tower body (y 16..43)
    for y in 16..=43isize {
        let inset = (43 - y) / 12;
        let x0 = 32 + inset;
        let x1 = 46 - inset;
        for x in x0..=x1 {
            // Vertical redwood boards, lit from the left, with two horizontal girts
            let col = if x == x0 || x == x1 {
                1
            } else if y == 22 || y == 34 {
                7
            } else if (x - 32) % 3 == 0 {
                7
            } else if x < x0 + 4 {
                9
            } else {
                8
            };
            c.set(x, y, col);
        }
    }
    c.rect(37, 25, 5, 6, 1);
    c.rect(38, 26, 3, 4, 10);
    c.set(38, 26, 10);
    c.rect(36, 36, 7, 8, 1);
    c.rect(37, 37, 5, 7, 12);
    c.vline(39, 37, 43, 13);
    // Stave tank on top (y 4..15) with iron hoops
    c.rect(31, 4, 16, 12, 1);
    for x in 32..=45isize {
        let col = if x <= 33 {
            9
        } else if x >= 44 {
            7
        } else if x % 2 == 0 {
            8
        } else {
            9
        };
        c.vline(x, 5, 14, col);
    }
    c.hline(32, 45, 7, 15);
    c.hline(32, 45, 12, 15);
    c.hline(31, 46, 15, 1);
    // Shallow shingled cap
    c.hline(37, 40, 1, 1);
    c.hline(35, 42, 2, 4);
    c.hline(33, 44, 3, 5);
    c.hline(31, 46, 4, 1);
    c.set(38, 0, 1);
    c.set(38, 2, 6);
    c.set(36, 3, 6);

    // --- Main building: white front-gable with shingled rakes ---
    for y in 6..=20isize {
        let hw = 1 + (y - 6);
        let x0 = 16 - hw;
        let x1 = 15 + hw;
        for x in x0..=x1 {
            let from_edge = (x - x0).min(x1 - x);
            let col = if from_edge == 0 {
                1
            } else if from_edge <= 2 {
                if from_edge == 1 {
                    4
                } else if x < 16 {
                    6
                } else {
                    5
                }
            } else if from_edge == 3 {
                2
            } else if y % 2 == 0 {
                2
            } else {
                3
            };
            c.set(x, y, col);
        }
    }
    c.set(15, 5, 1);
    c.set(16, 5, 1);
    // Pointed Gothic window in the gable
    c.rect(13, 12, 6, 7, 1);
    c.rect(14, 13, 4, 5, 11);
    c.rect(14, 13, 4, 2, 10);
    c.set(15, 11, 1);
    c.set(16, 11, 1);
    c.vline(15, 13, 17, 3);
    // Eave trim
    c.hline(0, 31, 20, 1);
    c.hline(1, 30, 21, 5);

    // Clapboard walls
    c.rect(1, 22, 30, 22, 1);
    c.rect(2, 22, 28, 21, 3);
    for y in (23..42).step_by(2) {
        c.hline(2, 29, y, 2);
    }

    // LIBRARY frieze board
    c.rect(1, 23, 30, 8, 1);
    c.rect(2, 24, 28, 6, 12);
    let tw = Canvas::text_width("LIBRARY");
    c.text(2 + (28 - tw) / 2, 24, "LIBRARY", 3);

    // Windows with blue-grey shutters
    for x0 in [4, 21] {
        c.rect(x0, 32, 7, 8, 1);
        c.rect(x0 + 1, 33, 5, 6, 11);
        c.rect(x0 + 1, 33, 5, 2, 10);
        c.vline(x0 + 3, 33, 38, 3);
        c.vline(x0 - 1, 32, 39, 12);
        c.vline(x0 + 7, 32, 39, 12);
    }

    // Blue panelled front door with a glass light
    c.rect(12, 31, 8, 13, 1);
    c.rect(13, 32, 6, 12, 12);
    c.rect(14, 33, 4, 3, 10);
    c.rect(14, 37, 4, 5, 13);
    c.set(17, 39, 11);
    c.rect(11, 44, 10, 2, 1);
    c.hline(12, 19, 44, 2);

    // White picket fence with California poppies behind it
    for (x0, x1) in [(1isize, 10isize), (21, 30)] {
        for x in x0..=x1 {
            if (x - x0) % 3 == 1 {
                c.set(x, 39, 11);
                c.set(x, 40, 14);
            }
        }
        c.hline(x0, x1, 42, 3);
        for x in (x0..=x1).step_by(2) {
            c.vline(x, 41, 44, 3);
            c.set(x, 40, 3);
        }
        c.hline(x0, x1, 45, 1);
    }
    c.encode()
}

fn library_studio_interior() -> String {
    // 1:#1d1b29 wall_dark  2:#dfd7c8 wall_crm   3:#5c4230 wainscot   4:#cfa674 floor_a
    // 5:#c29967 floor_b    6:#472d1c mahogany   7:#2d4f82 rug_blue   8:#ebc765 rug_gold
    // 9:#d14343 book_red   a:#3aa69b book_teal  b:#f7f4eb canvas_wh  c:#e67c3e paint_or
    // d:#9ad4ff win_sky    e:#734c31 oak_mid    f:#5c9e54 plant_grn
    let mut c = make_interior_shell_48(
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
    // Tall skylight studio window on north wall
    c.rect(19, 2, 10, 6, 1);
    c.rect(20, 3, 8, 4, 13);
    c.vline(24, 3, 6, 1);
    // Flanking mahogany bookcases packed with jewel-toned volumes
    for bx in [3isize, 31] {
        c.rect(bx, 2, 14, 8, 1);
        c.rect(bx + 1, 3, 12, 6, 6);
        c.hline(bx + 1, bx + 12, 5, 14);
        c.hline(bx + 1, bx + 12, 8, 14);
        for (i, x) in (bx + 1..bx + 12).step_by(2).enumerate() {
            c.rect(x, 3, 1, 2, [9, 8, 10, 12, 7][i % 5]);
            c.rect(x, 6, 1, 2, [10, 9, 7, 8, 12][i % 5]);
        }
    }
    // West wall bookcase + plush crimson reading armchair + tiny side table
    c.rect(3, 13, 6, 18, 1);
    c.rect(4, 14, 4, 16, 6);
    for (i, y) in (15..29).step_by(3).enumerate() {
        c.hline(5, 7, y, [9, 10, 8, 12, 7][i % 5]);
    }
    c.rect(4, 34, 7, 7, 1);
    c.rect(5, 35, 5, 5, 9);
    c.rect(6, 36, 3, 3, 8);
    // East Art Studio corner: large easel + painting + drafting desk + potted fern
    c.rect(35, 13, 9, 9, 1);
    c.rect(36, 14, 7, 7, 11);
    c.hline(36, 42, 15, 13);
    c.hline(36, 42, 16, 13);
    c.hline(36, 42, 18, 15);
    c.hline(36, 42, 19, 15);
    c.set(38, 17, 9);
    c.set(40, 15, 8);
    c.rect(34, 26, 10, 11, 1);
    c.rect(35, 27, 8, 9, 14);
    c.rect(36, 28, 4, 5, 11);
    c.set(41, 28, 9);
    c.set(41, 30, 10);
    c.set(41, 32, 12);
    c.set(41, 34, 8);
    c.circle(40.5, 41.0, 2.5, 2.2, 15);
    // Royal-blue & gold ornate reading rug in center
    c.rect(14, 17, 17, 17, 7);
    c.stroke_rect(15, 18, 15, 15, 8);
    c.rect(18, 21, 9, 9, 7);
    c.stroke_rect(19, 22, 7, 7, 8);
    c.encode()
}

// ---------------------------------------------------------------------------
// 4. Victorian Inn (48x48 painted-lady Queen Anne: turret, gingerbread gable, porch)
// ---------------------------------------------------------------------------
fn village_inn_exterior() -> String {
    // 1 outline  2 mint shadow  3 mint  4 cream trim  5 cream shadow  6 rose accent
    // 7 slate dark  8 slate mid  9 slate light  a window bright  b window glow
    // c wood dark  d wood mid  e garden green  f gold
    let mut c = Canvas::new(
        48,
        48,
        &[
            "#1c1a1d", "#5f8d85", "#8fbdb2", "#f3ead6", "#cdc1a3", "#b5495e", "#3b3f55",
            "#5c6180", "#8489a8", "#fff3b8", "#eaa944", "#5a3a26", "#8a5a36", "#3f7a3f",
            "#e0b13c",
        ],
    );

    // Hipped slate roof over the middle section
    c.shingled_roof(21, 9, 17, 4, 8, 1, 7, 8, 9, 5);

    // Upper-storey walls (mint fish-scale-free clapboard)
    c.rect(14, 17, 32, 13, 1);
    c.rect(15, 17, 30, 12, 3);
    for y in (18..29).step_by(2) {
        c.hline(15, 44, y, 2);
    }

    // --- Right front gable with gingerbread bargeboard ---
    for y in 3..=16isize {
        let hw = ((y - 3) * 9 + 6) / 13 + 1;
        let x0 = 36 - hw;
        let x1 = 36 + hw;
        for x in x0..=x1 {
            let from_edge = (x - x0).min(x1 - x);
            let col = if from_edge == 0 {
                1
            } else if from_edge == 1 {
                if x < 36 {
                    9
                } else {
                    8
                }
            } else if from_edge == 2 {
                4
            } else if from_edge == 3 && y % 2 == 0 {
                4 // gingerbread drops
            } else if y > 12 {
                // Rose fish-scale shingles: rows of little scallops
                if y % 2 == 0 && (x + (y / 2) % 2 * 2) % 4 == 0 {
                    4
                } else {
                    6
                }
            } else {
                3
            };
            c.set(x, y, col);
        }
    }
    c.hline(26, 46, 17, 1);
    // Round attic window
    c.circle(36.0, 10.5, 2.2, 2.2, 1);
    c.circle(36.0, 10.5, 1.3, 1.3, 10);
    c.set(36, 11, 11);
    // Finial
    c.vline(36, 0, 2, 15);

    // Paired tall sash windows upstairs (gable section) + one in the middle section
    for x0 in [29, 38, 19] {
        c.rect(x0, 18, 6, 10, 1);
        c.rect(x0 + 1, 19, 4, 8, 11);
        c.rect(x0 + 1, 19, 4, 3, 10);
        c.hline(x0 + 1, x0 + 4, 23, 4);
        c.hline(x0 - 1, x0 + 6, 17, 4);
        c.set(x0 + 2, 16, 6);
        c.set(x0 + 3, 16, 6);
    }

    // --- Turret on the left: witch's-hat slate roof, rose scallop band, round tower ---
    for y in 1..=13isize {
        let hw = (y * 7 + 6) / 13;
        let x0 = 8 - hw;
        let x1 = 8 + hw;
        for x in x0..=x1 {
            let col = if x == x0 || x == x1 {
                1
            } else if (x + (y % 2)) % 2 == 0 {
                7
            } else if x < 8 {
                9
            } else {
                8
            };
            c.set(x, y, col);
        }
    }
    c.set(8, 0, 15);
    c.hline(0, 16, 14, 1);
    c.rect(1, 15, 15, 3, 6);
    for x in (2..15).step_by(2) {
        c.set(x, 16, 4);
    }
    c.rect(1, 18, 15, 26, 1);
    c.rect(2, 18, 13, 25, 3);
    c.vline(13, 18, 42, 2);
    c.vline(14, 18, 42, 2);
    for y in (19..42).step_by(2) {
        c.hline(2, 12, y, 2);
    }
    // Turret window upstairs
    for y0 in [20] {
        c.rect(5, y0, 6, 8, 1);
        c.rect(6, y0 + 1, 4, 6, 11);
        c.rect(6, y0 + 1, 4, 2, 10);
        c.vline(7, y0 + 1, y0 + 6, 4);
        c.hline(4, 11, y0 - 1, 4);
    }
    c.hline(2, 14, 29, 4);
    c.hline(2, 14, 30, 5);

    // INN sign on the turret's ground floor
    c.rect(1, 33, 15, 8, 1);
    c.rect(2, 34, 13, 6, 6);
    c.hline(2, 14, 34, 4);
    let tw = Canvas::text_width("INN");
    c.text(2 + (13 - tw) / 2, 35, "INN", 4);
    c.hline(1, 15, 43, 1);

    // --- Ground floor behind a spindled porch ---
    c.rect(15, 30, 31, 14, 3);
    c.hline(15, 45, 30, 2);
    // Bay window (right)
    c.rect(29, 33, 15, 9, 1);
    c.rect(30, 34, 13, 7, 11);
    c.rect(30, 34, 13, 3, 10);
    c.vline(33, 34, 40, 4);
    c.vline(39, 34, 40, 4);
    // Front door with glass and brass lamp
    c.rect(19, 33, 7, 11, 1);
    c.rect(20, 34, 5, 10, 13);
    c.rect(21, 35, 3, 3, 10);
    c.set(23, 39, 15);
    c.set(17, 34, 15);
    c.set(17, 35, 11);
    // Porch roof with cream edge and spindle frieze
    c.rect(14, 29, 33, 3, 1);
    c.hline(15, 45, 30, 8);
    c.hline(15, 45, 31, 4);
    for x in (15..46).step_by(2) {
        c.set(x, 32, 4);
    }
    // Turned porch posts
    for x in [15, 27, 45] {
        c.vline(x, 32, 42, 4);
        c.set(x, 36, 5);
    }
    // Railing with balusters, gap at the steps
    for (x0, x1) in [(15isize, 18isize), (27, 45)] {
        c.hline(x0, x1, 39, 4);
        for x in (x0..=x1).step_by(2) {
            c.vline(x, 40, 42, 4);
        }
        c.hline(x0, x1, 43, 5);
    }
    // Steps and porch floor
    c.hline(14, 46, 43, 1);
    c.rect(18, 43, 9, 4, 1);
    c.hline(19, 25, 44, 4);
    c.hline(19, 25, 45, 5);
    // Rose bushes
    c.circle(45.5, 44.0, 2.0, 1.8, 14);
    c.set(45, 43, 6);
    c.set(46, 44, 6);
    c.circle(16.0, 45.0, 1.8, 1.5, 14);
    c.set(16, 44, 6);
    c.encode()
}

fn village_inn_interior() -> String {
    // 1:#221712 wall_dark  2:#e3d0b1 plaster    3:#6e4427 wainscot   4:#cca16c floor_a
    // 5:#bf945f floor_b    6:#5c6069 stone_dk   7:#8b909c stone_hi   8:#e85822 fire_or
    // 9:#ffd954 fire_gold  a:#b83535 quilt_red  b:#f7f4ed pillow_wh  c:#4a2b17 oak_dark
    // d:#7d4e2b oak_mid    e:#a85d28 rug_amber  f:#3e8048 plant_grn
    let mut c = make_interior_shell_48(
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
    // Grand river-stone hearth & crackling fireplace along north center
    c.rect(16, 1, 16, 9, 1);
    c.rect(17, 2, 14, 7, 6);
    for x in (18..30).step_by(3) {
        c.rect(x, 3, 2, 2, 7);
    }
    c.rect(20, 5, 8, 4, 1);
    c.rect(21, 6, 6, 3, 8);
    c.rect(22, 7, 4, 2, 9);
    c.set(23, 6, 9);
    c.set(25, 6, 9);
    c.rect(18, 9, 12, 2, 7);
    // Warm amber hearth rug glowing softly in front of fireplace
    c.rect(17, 13, 14, 7, 14);
    c.stroke_rect(18, 14, 12, 5, 9);
    c.rect(21, 15, 6, 3, 8);

    // Rustic Tavern Tap Bar + round stools on west side
    c.rect(3, 10, 8, 13, 1);
    c.rect(4, 11, 6, 11, 13);
    c.rect(5, 12, 4, 9, 12);
    c.rect(5, 13, 3, 2, 9);
    c.rect(5, 18, 3, 2, 11);
    for sy in [13isize, 18] {
        c.rect(12, sy, 2, 3, 12);
        c.set(12, sy + 1, 13);
    }
    // Communal oak banquet table with benches on south-west
    c.rect(5, 28, 12, 9, 1);
    c.rect(6, 29, 10, 7, 13);
    c.rect(7, 30, 8, 5, 3);
    c.set(9, 32, 9);
    c.set(13, 32, 11);
    c.rect(7, 26, 8, 2, 12);
    c.rect(7, 37, 8, 2, 12);

    // Two cozy timber-frame guest beds on east side with plump pillows, quilts & glowing bedside lamps
    for by in [11isize, 26] {
        c.rect(34, by, 10, 12, 1);
        c.rect(35, by + 1, 8, 10, 12);
        c.rect(36, by + 2, 6, 3, 11);
        c.rect(36, by + 5, 6, 5, 10);
        c.hline(36, 41, by + 6, 9);
        c.rect(29, by + 1, 4, 4, 1);
        c.rect(30, by + 2, 2, 2, 13);
        c.set(31, by + 2, 9);
    }
    c.circle(6.5, 42.0, 2.5, 2.2, 15);
    c.encode()
}

// ---------------------------------------------------------------------------
// Pre-stocked Starter Shop Items (16x16 crisp high-detail pixel art)
// ---------------------------------------------------------------------------
fn item_coffee_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#1e161b", "#faf4eb", "#dfd3c1", "#6b3e24", "#b57445", "#ffffff"],
    );
    c.set(6, 2, 6);
    c.set(7, 1, 6);
    c.set(10, 2, 6);
    c.set(9, 1, 6);
    c.rect(3, 4, 9, 9, 1);
    c.rect(4, 5, 7, 2, 4);
    c.hline(5, 8, 5, 5);
    c.rect(4, 7, 7, 5, 2);
    c.rect(9, 7, 2, 5, 3);
    c.rect(12, 6, 3, 5, 1);
    c.rect(12, 7, 2, 3, 2);
    c.set(12, 8, 0);
    c.rect(2, 13, 11, 2, 1);
    c.hline(3, 11, 13, 2);
    c.encode()
}

fn item_croissant_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#291910", "#a85f1f", "#de8d35", "#f7ba5c", "#ffe29c"],
    );
    c.circle(8.0, 8.5, 5.5, 3.6, 3);
    c.circle(8.0, 7.6, 4.2, 2.3, 4);
    c.circle(7.6, 7.0, 2.3, 1.3, 5);
    c.rect(2, 9, 3, 3, 2);
    c.rect(11, 9, 3, 3, 2);
    c.vline(6, 6, 10, 2);
    c.vline(10, 6, 10, 2);
    c.rect(6, 11, 4, 2, 0);
    c.auto_silhouette_outline(1, 0);
    c.encode()
}

fn item_lantern_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#1a1b22", "#8f621e", "#d6a038", "#ffdf6b", "#fff9cc"],
    );
    c.stroke_rect(6, 1, 4, 3, 1);
    c.rect(5, 3, 6, 2, 2);
    c.rect(4, 4, 8, 2, 3);
    c.rect(5, 6, 6, 6, 4);
    c.rect(6, 7, 4, 4, 5);
    c.vline(4, 6, 11, 2);
    c.vline(11, 6, 11, 2);
    c.rect(4, 12, 8, 2, 2);
    c.hline(5, 10, 12, 3);
    c.auto_silhouette_outline(1, 0);
    c.encode()
}

fn item_compass_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#1a1b22", "#9e6f24", "#e0b14a", "#f7f3e4", "#d93d36", "#3a76c7"],
    );
    c.rect(6, 1, 4, 2, 2);
    c.circle(8.0, 9.0, 5.5, 5.5, 2);
    c.circle(8.0, 9.0, 4.6, 4.6, 3);
    c.circle(8.0, 9.0, 3.6, 3.6, 4);
    c.vline(8, 6, 8, 5);
    c.set(9, 7, 5);
    c.vline(8, 10, 12, 6);
    c.set(7, 11, 6);
    c.set(8, 9, 2);
    c.auto_silhouette_outline(1, 0);
    c.encode()
}

fn item_sketchbook_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#191a24", "#2c4978", "#4d78ba", "#f7f3e6", "#e05252", "#f5c842"],
    );
    c.rect(3, 2, 10, 12, 2);
    c.rect(4, 3, 8, 10, 3);
    c.rect(5, 4, 6, 6, 4);
    c.rect(6, 5, 2, 2, 5);
    c.rect(8, 6, 2, 2, 6);
    c.hline(4, 11, 12, 4);
    c.auto_silhouette_outline(1, 0);
    c.encode()
}

fn item_pie_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#291910", "#a65b20", "#de8d3a", "#ffcf6e", "#f7f3e8"],
    );
    c.set(6, 2, 5);
    c.set(9, 3, 5);
    c.circle(8.0, 10.0, 6.0, 3.6, 5);
    c.circle(8.0, 9.4, 5.2, 3.0, 2);
    c.circle(8.0, 8.8, 4.5, 2.3, 3);
    for (x, y) in [(6, 8), (8, 8), (10, 8), (7, 9), (9, 9)] {
        c.set(x, y, 4);
    }
    c.auto_silhouette_outline(1, 0);
    c.encode()
}

fn item_watch_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#1e1912", "#8f6520", "#d9a944", "#fae396", "#f7f3e6", "#3d3328"],
    );
    c.stroke_rect(6, 1, 4, 3, 2);
    c.rect(7, 3, 2, 2, 3);
    c.circle(8.0, 9.5, 5.0, 5.0, 2);
    c.circle(8.0, 9.5, 4.1, 4.1, 3);
    c.circle(8.0, 9.5, 3.1, 3.1, 5);
    c.vline(8, 7, 9, 6);
    c.hline(8, 10, 9, 6);
    c.set(6, 7, 4);
    c.set(7, 6, 4);
    c.auto_silhouette_outline(1, 0);
    c.encode()
}

fn item_glove_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#24160e", "#7a4424", "#ad6538", "#d48d56", "#f2dfc0"],
    );
    c.circle(8.0, 9.0, 5.0, 5.0, 2);
    c.circle(7.6, 8.6, 4.1, 4.1, 3);
    // Fingers & web lacing
    c.rect(3, 4, 3, 5, 3);
    c.rect(6, 3, 3, 5, 4);
    c.rect(9, 4, 3, 5, 3);
    c.rect(12, 6, 2, 4, 2);
    c.rect(5, 8, 5, 4, 2);
    c.hline(5, 9, 9, 5);
    c.vline(7, 6, 8, 5);
    c.rect(6, 13, 5, 2, 2);
    c.auto_silhouette_outline(1, 0);
    c.encode()
}

fn item_apple_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#1d1414", "#8c2424", "#cf3c34", "#f26b5c", "#59a148", "#f7f3e4"],
    );
    // Stem & leaf
    c.vline(8, 2, 4, 1);
    c.rect(9, 2, 3, 2, 5);
    c.set(10, 3, 5);
    // Crisp apple body
    c.circle(6.8, 9.0, 3.6, 4.4, 3);
    c.circle(9.2, 9.0, 3.6, 4.4, 2);
    c.circle(7.0, 8.5, 2.8, 3.6, 3);
    c.rect(5, 6, 2, 2, 4);
    c.set(5, 6, 6);
    c.auto_silhouette_outline(1, 0);
    c.encode()
}

fn item_guitar_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#21140e", "#6e3b1f", "#b8743a", "#e6ab62", "#f5ebd6", "#42342a"],
    );
    // Diagonal neck & headstock (top-right to bottom-left)
    c.rect(11, 2, 3, 3, 6);
    for i in 0..6 {
        c.rect(10 - i, 4 + i, 2, 2, 6);
    }
    // Acoustic body
    c.circle(6.2, 10.6, 4.2, 3.8, 3);
    c.circle(6.2, 10.6, 3.3, 3.0, 4);
    c.circle(8.4, 8.6, 2.6, 2.4, 3);
    // Soundhole & bridge
    c.circle(6.8, 9.8, 1.3, 1.3, 1);
    c.rect(4, 11, 2, 1, 2);
    c.set(7, 8, 5);
    c.auto_silhouette_outline(1, 0);
    c.encode()
}

fn item_keys_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#1e1a18", "#9e7424", "#e3b642", "#fff0a6", "#424a59", "#d64842"],
    );
    // Key fob + keyring + brass key blade
    c.rect(3, 5, 5, 6, 6);
    c.rect(4, 6, 3, 2, 5);
    c.stroke_rect(6, 3, 4, 4, 3);
    c.circle(8.0, 4.5, 2.0, 1.5, 4);
    c.rect(8, 7, 2, 7, 3);
    c.rect(10, 10, 3, 2, 2);
    c.rect(10, 13, 2, 1, 3);
    c.auto_silhouette_outline(1, 0);
    c.encode()
}

fn item_telescope_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#1b1614", "#784e1e", "#c99438", "#f7dc7a", "#7ec4f2", "#e8f7ff"],
    );
    // Diagonal brass spyglass
    for i in 0..9 {
        let w = if i < 3 { 4 } else if i < 6 { 3 } else { 2 };
        c.rect(2 + i, 10 - i, w, 3, if i % 3 == 0 { 2 } else { 3 });
    }
    c.rect(2, 10, 3, 3, 5);
    c.set(3, 11, 6);
    c.rect(10, 2, 3, 2, 4);
    c.auto_silhouette_outline(1, 0);
    c.encode()
}

fn item_hymnal_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#1f1414", "#6e1c24", "#a82d38", "#e8bd54", "#faf5e6", "#d6ccb4"],
    );
    c.rect(3, 2, 10, 12, 2);
    c.rect(4, 3, 8, 10, 3);
    c.hline(4, 11, 12, 5);
    c.hline(5, 10, 13, 6);
    // Gold cross on cover
    c.vline(8, 5, 10, 4);
    c.hline(6, 10, 7, 4);
    c.auto_silhouette_outline(1, 0);
    c.encode()
}

fn item_bouquet_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#1a1e16", "#3d7a42", "#62ab58", "#cf3248", "#f56c84", "#f0e3c7"],
    );
    // Paper wrap & stems
    c.rect(6, 10, 4, 4, 6);
    c.rect(5, 9, 6, 2, 3);
    c.vline(7, 6, 9, 2);
    c.vline(9, 6, 9, 2);
    // Lush red & pink rose blooms
    c.circle(6.0, 5.5, 2.5, 2.3, 4);
    c.circle(10.0, 5.5, 2.5, 2.3, 4);
    c.circle(8.0, 4.0, 2.8, 2.5, 5);
    c.set(8, 3, 4);
    c.auto_silhouette_outline(1, 0);
    c.encode()
}

fn item_skillet_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#141518", "#343740", "#555a66", "#878c99", "#b5743c"],
    );
    // Heavy cast-iron pan + handle
    c.circle(6.5, 9.5, 4.8, 4.0, 2);
    c.circle(6.5, 9.0, 3.6, 2.9, 3);
    c.hline(5, 8, 8, 4);
    for i in 0..5 {
        c.rect(10 + i, 6 - i / 2, 2, 2, 2);
    }
    c.set(14, 4, 5);
    c.auto_silhouette_outline(1, 0);
    c.encode()
}

fn item_jam_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#1e141a", "#7c1f48", "#c23b72", "#f085ab", "#faf3e8", "#d94f4f"],
    );
    // Cloth bonnet lid + ribbon + glossy berry jar
    c.rect(4, 2, 8, 3, 5);
    c.hline(4, 11, 4, 6);
    c.rect(3, 5, 10, 9, 2);
    c.rect(4, 6, 8, 7, 3);
    c.rect(5, 7, 2, 5, 4);
    c.rect(5, 8, 6, 4, 5);
    c.hline(6, 9, 10, 3);
    c.auto_silhouette_outline(1, 0);
    c.encode()
}

#[allow(clippy::too_many_arguments)]
fn place_shop_item(
    world: &mut World,
    hx: usize,
    hy: usize,
    rx: f32,
    ry: f32,
    name: &str,
    category: &str,
    description: &str,
    art: String,
    hold_style: &str,
    anim_motion: &str,
) {
    let (clean_rx, clean_ry) = world
        .interior_plane(hx, hy)
        .map(|plane| plane.nearest_ground_norm(rx, ry))
        .unwrap_or((rx.clamp(0.2, 0.8), ry.clamp(0.2, 0.8)));
    let id = world.next_custom_id;
    world.next_custom_id = world.next_custom_id.saturating_add(1);
    world.world_items.push(WorldItem {
        id,
        item: CustomItem {
            id,
            name: name.to_string(),
            category: category.to_string(),
            description: description.to_string(),
            qty: 1,
            art,
            hold_style: hold_style.to_string(),
            anim_frames: Vec::new(),
            anim_fps: 0,
            anim_motion: anim_motion.to_string(),
        },
        x: hx as f32 + 0.5,
        y: hy as f32 + 0.5,
        inside_home: Some((hx, hy, clean_rx, clean_ry)),
    });
}

/// True where a road may be laid: dry land inside the map bounds, not under a shop.
fn road_can_go(world: &World, x: isize, y: isize) -> bool {
    if x < 0 || y < 0 || x >= WORLD_W as isize || y >= WORLD_H as isize {
        return false;
    }
    let (ux, uy) = (x as usize, y as usize);
    if !world.tile(ux, uy).is_land_walkable() {
        return false;
    }
    !world.custom_structures.iter().any(|cs| {
        custom_structure_tile_rect(cs.x, cs.y, cs.footprint)
            .map(|(x0, y0, x1, y1)| ux >= x0 && ux <= x1 && uy >= y0 && uy <= y1)
            .unwrap_or(false)
    })
}

/// Paves one tile of asphalt road (over grass or forest), if a road may go there.
fn paint_road_tile(world: &mut World, x: isize, y: isize) {
    if road_can_go(world, x, y) {
        let idx = y as usize * WORLD_W + x as usize;
        world.tiles[idx] = TileKind::Road;
        world.resource_hp[idx] = 0;
        world.fire[idx] = 0;
    }
}

/// Two-lane east-west road on rows `y` and `y + 1` from `x0` to `x1` (inclusive).
fn paint_road_ew(world: &mut World, x0: isize, x1: isize, y: isize) {
    for x in x0.min(x1)..=x0.max(x1) {
        paint_road_tile(world, x, y);
        paint_road_tile(world, x, y + 1);
    }
}

/// Two-lane north-south road on columns `x` and `x + 1` from `y0` to `y1` (inclusive).
#[allow(dead_code)]
fn paint_road_ns(world: &mut World, x: isize, y0: isize, y1: isize) {
    for y in y0.min(y1)..=y0.max(y1) {
        paint_road_tile(world, x, y);
        paint_road_tile(world, x + 1, y);
    }
}

/// Paints one tile of packed country dirt path (never overwrites asphalt `Road` or buildings).
fn paint_dirt_tile(world: &mut World, x: isize, y: isize) {
    if road_can_go(world, x, y) {
        let idx = y as usize * WORLD_W + x as usize;
        if world.tiles[idx] != TileKind::Road {
            world.tiles[idx] = TileKind::DirtPath;
            world.resource_hp[idx] = 0;
            world.fire[idx] = 0;
        }
    }
}

/// Two-tile wide east-west country footpath on rows `y` and `y + 1`.
fn paint_dirt_path_ew(world: &mut World, x0: isize, x1: isize, y: isize) {
    for x in x0.min(x1)..=x0.max(x1) {
        paint_dirt_tile(world, x, y);
        paint_dirt_tile(world, x, y + 1);
    }
}

/// Two-tile wide north-south country footpath on columns `x` and `x + 1`.
#[allow(dead_code)]
fn paint_dirt_path_ns(world: &mut World, x: isize, y0: isize, y1: isize) {
    for y in y0.min(y1)..=y0.max(y1) {
        paint_dirt_tile(world, x, y);
        paint_dirt_tile(world, x + 1, y);
    }
}

/// Smoothly meandering 2-tile wide dirt trail connecting `(x0, y0)` to `(x1, y1)` with gentle
/// Stardew-style organic wobble so paths curve naturally between districts.
fn paint_winding_path(
    world: &mut World,
    x0: isize,
    y0: isize,
    x1: isize,
    y1: isize,
    wobble: f32,
) {
    let dx = (x1 - x0) as f32;
    let dy = (y1 - y0) as f32;
    let dist = (dx * dx + dy * dy).sqrt().max(1.0);
    let steps = (dist * 1.4).ceil() as usize;
    let nx = -dy / dist;
    let ny = dx / dist;
    let mut prev: Option<(isize, isize)> = None;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let offset = (t * std::f32::consts::PI).sin()
            * wobble
            * (t * std::f32::consts::TAU * 0.75).cos();
        let px = (x0 as f32 + dx * t + nx * offset).round() as isize;
        let py = (y0 as f32 + dy * t + ny * offset).round() as isize;
        paint_dirt_tile(world, px, py);
        paint_dirt_tile(world, px + 1, py);
        paint_dirt_tile(world, px, py + 1);
        paint_dirt_tile(world, px + 1, py + 1);
        if let Some((lx, ly)) = prev {
            if lx != px && ly != py {
                paint_dirt_tile(world, px, ly);
                paint_dirt_tile(world, lx, py);
            }
        }
        prev = Some((px, py));
    }
}

/// Fells redwoods that would stand on a road or footpath's verge or hang over it: one tile either
/// side and above each tile, five below it (a redwood's crown reaches ~5.6 tiles above its trunk),
/// and the same around and in front of every shop.
fn clear_trees_around_roads_and_shops(world: &mut World) {
    let mut clear: Vec<(isize, isize, isize, isize)> = Vec::new(); // x0, y0, x1, y1 inclusive
    for y in 0..WORLD_H {
        for x in 0..WORLD_W {
            if matches!(world.tiles[y * WORLD_W + x], TileKind::Road | TileKind::DirtPath) {
                let (x, y) = (x as isize, y as isize);
                clear.push((x - 1, y - 1, x + 1, y + 5));
            }
        }
    }
    for cs in &world.custom_structures {
        if let Some((x0, y0, x1, y1)) = custom_structure_tile_rect(cs.x, cs.y, cs.footprint) {
            clear.push((x0 as isize - 1, y0 as isize - 1, x1 as isize + 1, y1 as isize + 5));
        }
    }
    for (x0, y0, x1, y1) in clear {
        for y in y0.max(0)..=y1.min(WORLD_H as isize - 1) {
            for x in x0.max(0)..=x1.min(WORLD_W as isize - 1) {
                let idx = y as usize * WORLD_W + x as usize;
                if world.tiles[idx] == TileKind::Forest {
                    world.tiles[idx] = TileKind::Plains;
                    world.resource_hp[idx] = 0;
                }
            }
        }
    }
}

/// Scenic winding highway: carries the two-lane road from `from_x` outwards in `dir`
/// (-1 west, +1 east) with a gentle organic S-curve through the redwoods all the way to the map edge.
fn paint_highway(world: &mut World, from_x: isize, base_y: isize, dir: isize) {
    let mut x = from_x;
    let mut step = 0isize;
    let mut prev_y = base_y;
    let amp = if dir < 0 { 4.2f32 } else { -3.6f32 };
    let freq = if dir < 0 { 0.085f32 } else { 0.078f32 };
    while x >= 0 && x < WORLD_W as isize {
        // Ease gently out of town over the first 4 tiles before curving into the redwoods
        let ease = ((step as f32 - 2.0) / 8.0).clamp(0.0, 1.0);
        let curve = (amp * ease * ((step as f32) * freq).sin()).round() as isize;
        let y = (base_y + curve).clamp(3, WORLD_H as isize - 5);
        paint_road_tile(world, x, y);
        paint_road_tile(world, x, y + 1);
        // Smooth diagonal bend fill whenever the centerline shifts by 1 tile
        if y != prev_y {
            paint_road_tile(world, x, prev_y);
            paint_road_tile(world, x, prev_y + 1);
        }
        prev_y = y;
        x += dir;
        step += 1;
    }
}

/// Scenic winding country road heading south from 3rd Street out to the southern map edge.
fn paint_south_country_road(world: &mut World, base_x: isize, from_y: isize) {
    let mut y = from_y;
    let mut step = 0isize;
    let mut prev_x = base_x;
    while y < WORLD_H as isize {
        let ease = ((step as f32 - 1.0) / 6.0).clamp(0.0, 1.0);
        let curve = (3.4f32 * ease * ((step as f32) * 0.14).sin()).round() as isize;
        let x = (base_x + curve).clamp(3, WORLD_W as isize - 5);
        paint_road_tile(world, x, y);
        paint_road_tile(world, x + 1, y);
        if x != prev_x {
            paint_road_tile(world, prev_x, y);
            paint_road_tile(world, prev_x + 1, y);
        }
        prev_x = x;
        y += 1;
        step += 1;
    }
}

/// One building in the town plan.
struct Lot {
    name: &'static str,
    /// Anchor (bottom-centre of the lot) relative to the town centre.
    dx: isize,
    dy: isize,
    footprint: u8,
    exterior: fn() -> String,
    interior: fn() -> String,
}

/// The town plan, relative to the town centre `(vxi = 80, vyi = 48)`.
/// Organized into 5 staggered, Stardew-style districts across ~113x65 tiles with natural redwood
/// pockets between neighborhoods:
/// - North Hillside: Water Tower, Community Church
/// - West Outskirts: Old Trailer, Loggers Bar
/// - Central Heart / Main Street: Redwood Coffee, Town Park, General Store, Antique Shop, Car Dealership
/// - Southwest Residential Grove: Library & Studio, Victorian Inn, Craftsman House, Yellow Cottage, Ranch House
/// - Southeast Campus & Rec: Elementary School, Baseball Field
const TOWN_PLAN: [Lot; 16] = [
    // North Hillside
    Lot { name: "Water Tower", dx: -24, dy: -31, footprint: 4, exterior: te::water_tower_exterior, interior: te::water_tower_interior },
    Lot { name: "Community Church", dx: 10, dy: -29, footprint: 3, exterior: te::church_exterior, interior: te::church_interior },
    // West Outskirts
    Lot { name: "Old Trailer", dx: -56, dy: -10, footprint: 3, exterior: te::old_trailer_exterior, interior: te::old_trailer_interior },
    Lot { name: "Loggers Bar", dx: -36, dy: -5, footprint: 3, exterior: te::loggers_bar_exterior, interior: te::loggers_bar_interior },
    // Central Heart / Main Street (all clear north of main_y = vyi - 1)
    Lot { name: "Redwood Coffee", dx: -16, dy: -7, footprint: 3, exterior: cafe_exterior, interior: cafe_interior },
    Lot { name: "Town Park", dx: 1, dy: -4, footprint: 4, exterior: te::town_park_exterior, interior: te::town_park_interior },
    Lot { name: "General Store", dx: 19, dy: -8, footprint: 3, exterior: general_store_exterior, interior: general_store_interior },
    Lot { name: "Antique Shop", dx: 38, dy: -4, footprint: 3, exterior: te::antique_shop_exterior, interior: te::antique_shop_interior },
    Lot { name: "Car Dealership", dx: 57, dy: -9, footprint: 4, exterior: te::car_dealership_exterior, interior: te::car_dealership_interior },
    // Southwest Residential Grove
    Lot { name: "Library & Studio", dx: -22, dy: 14, footprint: 3, exterior: library_studio_exterior, interior: library_studio_interior },
    Lot { name: "Victorian Inn", dx: -2, dy: 16, footprint: 3, exterior: village_inn_exterior, interior: village_inn_interior },
    Lot { name: "Craftsman House", dx: -44, dy: 21, footprint: 3, exterior: te::craftsman_house_exterior, interior: te::craftsman_house_interior },
    Lot { name: "Yellow Cottage", dx: -20, dy: 32, footprint: 3, exterior: te::yellow_cottage_exterior, interior: te::yellow_cottage_interior },
    Lot { name: "Ranch House", dx: 4, dy: 34, footprint: 3, exterior: te::ranch_house_exterior, interior: te::ranch_house_interior },
    // Southeast Campus & Rec
    Lot { name: "Elementary School", dx: 29, dy: 15, footprint: 4, exterior: te::school_exterior, interior: te::school_interior },
    Lot { name: "Baseball Field", dx: 46, dy: 31, footprint: 4, exterior: te::baseball_field_exterior, interior: te::baseball_field_interior },
];

/// Seeds the Classic Village (a spacious Northern California valley town) onto an empty world:
/// - Clears organic elliptical meadows around 5 staggered districts (preserving redwood pockets)
/// - Places 16 buildings, each with a 48x48 exterior and bespoke 160x100 widescreen interior
/// - Lays a gently curving Main Highway + South Country Road plus meandering `DirtPath` trails
/// - Stocks 10 interactive 16x16 starter items cleanly on `Ground` cells across town venues
/// - Keeps Population = 0 (zero NPCs; 100% AI-agent controlled)
pub fn seed_classic_village(world: &mut World) {
    let (vxi, vyi) = ((WORLD_W / 2) as isize, (WORLD_H / 2) as isize - 2);

    // 1. Clear organic elliptical meadow pockets around each building lot + the central Town Square,
    //    leaving natural redwood groves between districts (Stardew-style town breathing room).
    let clear_ellipse = |world: &mut World, cx: isize, cy: isize, rx: f32, ry: f32| {
        let rx_i = rx.ceil() as isize;
        let ry_i = ry.ceil() as isize;
        for dy in -ry_i..=ry_i {
            for dx in -rx_i..=rx_i {
                let ex = dx as f32 / rx;
                let ey = dy as f32 / ry;
                if ex * ex + ey * ey > 1.0 {
                    continue;
                }
                let nx = (cx + dx).clamp(2, WORLD_W as isize - 3) as usize;
                let ny = (cy + dy).clamp(2, WORLD_H as isize - 3) as usize;
                let idx = ny * WORLD_W + nx;
                world.tiles[idx] = TileKind::Plains;
                world.resource_hp[idx] = 0;
            }
        }
    };
    clear_ellipse(world, vxi + 1, vyi - 4, 11.0, 8.0);
    for lot in &TOWN_PLAN {
        let cx = vxi + lot.dx;
        let cy = vyi + lot.dy - lot.footprint as isize;
        let (rx, ry) = if lot.footprint >= 4 {
            (9.5, 7.8)
        } else {
            (7.6, 6.4)
        };
        clear_ellipse(world, cx, cy, rx, ry);
    }

    // 2. Put up the 16 buildings.
    let mut placed: Vec<(&'static str, usize, usize)> = Vec::new();
    for lot in &TOWN_PLAN {
        let x = (vxi + lot.dx).clamp(4, WORLD_W as isize - 5) as usize;
        let y = (vyi + lot.dy).clamp(4, WORLD_H as isize - 5) as usize;
        let Ok(id) = world.place_custom_structure(
            "Village".to_string(),
            lot.name.to_string(),
            x,
            y,
            lot.footprint,
            (lot.exterior)(),
            Vec::new(),
            0,
            "none".to_string(),
            Some((lot.interior)()),
        ) else {
            continue;
        };
        if let Some(cs) = world.custom_structures.iter().find(|s| s.id == id) {
            placed.push((lot.name, cs.x, cs.y));
        }
    }
    let home_of = |name: &str| placed.iter().find(|p| p.0 == name).map(|p| (p.1, p.2));

    // 3. Stock the town venues with 10 interactive starter items.
    if let Some((hx, hy)) = home_of("Redwood Coffee") {
        place_shop_item(world, hx, hy, 0.35, 0.40, "Hot Coffee", "food",
            "Freshly brewed village espresso", item_coffee_art(), "tool", "none");
        place_shop_item(world, hx, hy, 0.65, 0.40, "Warm Croissant", "food",
            "Flaky golden pastry from Redwood Coffee", item_croissant_art(), "mascot", "none");
    }
    if let Some((hx, hy)) = home_of("General Store") {
        place_shop_item(world, hx, hy, 0.44, 0.45, "Village Lantern", "tool",
            "Warm brass lantern for evening strolls", item_lantern_art(), "torch", "flicker");
        place_shop_item(world, hx, hy, 0.58, 0.45, "Field Compass", "tool",
            "Brass explorer compass from the General Store", item_compass_art(), "tool", "none");
    }
    if let Some((hx, hy)) = home_of("Library & Studio") {
        place_shop_item(world, hx, hy, 0.52, 0.68, "Art Sketchbook", "tool",
            "Leather sketchbook and brush from the Studio", item_sketchbook_art(), "mascot", "none");
    }
    if let Some((hx, hy)) = home_of("Victorian Inn") {
        place_shop_item(world, hx, hy, 0.46, 0.52, "Honey Pie", "food",
            "Warm honey lattice pie fresh from the Inn hearth", item_pie_art(), "mascot", "none");
    }
    if let Some((hx, hy)) = home_of("Antique Shop") {
        place_shop_item(world, hx, hy, 0.48, 0.58, "Antique Watch", "treasure",
            "Heirloom brass pocket watch ticking softly", item_watch_art(), "tool", "none");
    }
    if let Some((hx, hy)) = home_of("Baseball Field") {
        place_shop_item(world, hx, hy, 0.50, 0.64, "Baseball Glove", "gear",
            "Well-oiled leather catcher's mitt", item_glove_art(), "mascot", "none");
    }
    if let Some((hx, hy)) = home_of("Elementary School") {
        place_shop_item(world, hx, hy, 0.50, 0.50, "Chalk & Apple", "food",
            "Crisp orchard apple left on the teacher's desk", item_apple_art(), "mascot", "none");
    }
    if let Some((hx, hy)) = home_of("Loggers Bar") {
        place_shop_item(world, hx, hy, 0.22, 0.78, "Acoustic Guitar", "instrument",
            "Worn cedar dreadnought from the Loggers Bar stage", item_guitar_art(), "tool", "none");
    }
    if let Some((hx, hy)) = home_of("Car Dealership") {
        place_shop_item(world, hx, hy, 0.80, 0.34, "Car Keys", "tool",
            "Red fob keys to the showroom coupe", item_keys_art(), "tool", "none");
    }
    if let Some((hx, hy)) = home_of("Water Tower") {
        place_shop_item(world, hx, hy, 0.16, 0.24, "Brass Telescope", "tool",
            "Valley-view brass spyglass from the Observation Deck", item_telescope_art(), "tool", "none");
    }
    if let Some((hx, hy)) = home_of("Community Church") {
        place_shop_item(world, hx, hy, 0.14, 0.34, "Hymnal Book", "book",
            "Gold-leaf choir hymnal from the Pastor's Study", item_hymnal_art(), "mascot", "none");
    }
    if let Some((hx, hy)) = home_of("Town Park") {
        place_shop_item(world, hx, hy, 0.83, 0.32, "Rose Bouquet", "gift",
            "Freshly cut roses from the Botanical Conservatory", item_bouquet_art(), "mascot", "none");
    }
    if let Some((hx, hy)) = home_of("Craftsman House") {
        place_shop_item(world, hx, hy, 0.82, 0.30, "Cast Iron Skillet", "tool",
            "Seasoned heirloom skillet from the Craftsman kitchen", item_skillet_art(), "tool", "none");
    }
    if let Some((hx, hy)) = home_of("Yellow Cottage") {
        place_shop_item(world, hx, hy, 0.16, 0.30, "Berry Jam", "food",
            "Homemade blackberry jam jar from the Cottage kitchen", item_jam_art(), "mascot", "none");
    }

    // 4. Road & footpath hierarchy:
    //    - Main Highway (asphalt, 2 lanes): sweeps gently across downtown to both map edges
    //    - South Country Road (asphalt, 2 lanes): branches south from downtown past the east side of residential grove
    //    - Meandering packed DirtPath trails weaving through the hillside, residential grove, and campus
    let main_y = vyi - 1; // rows 47..=48
    let south_x = vxi + 11; // cols 91..=92 (clears Ranch House x1=86 & School x0=105)
    paint_road_ew(world, vxi - 38, vxi + 44, main_y);
    paint_highway(world, vxi - 39, main_y, -1);
    paint_highway(world, vxi + 45, main_y, 1);
    paint_south_country_road(world, south_x, main_y + 2);

    // Central Town Park plaza apron connecting directly to Main Street
    paint_dirt_path_ew(world, vxi - 4, vxi + 5, main_y - 2);
    paint_dirt_path_ew(world, vxi - 2, vxi + 3, main_y - 3);

    // North Hillside winding trail: Main Street -> Water Tower & Community Church + ridge link
    paint_winding_path(world, vxi - 22, main_y - 2, vxi - 24, vyi - 29, -3.5);
    paint_winding_path(world, vxi + 10, main_y - 2, vxi + 10, vyi - 27, 3.2);
    paint_winding_path(world, vxi - 23, vyi - 29, vxi + 9, vyi - 27, -2.8);

    // Southwest Residential Grove meandering loop
    paint_winding_path(world, vxi - 20, main_y + 2, vxi - 22, vyi + 16, -2.4);
    paint_winding_path(world, vxi - 2, main_y + 2, vxi - 2, vyi + 18, 2.2);
    paint_winding_path(world, vxi - 22, vyi + 16, vxi - 44, vyi + 23, 2.8);
    paint_winding_path(world, vxi - 44, vyi + 23, vxi - 20, vyi + 34, -2.6);
    paint_winding_path(world, vxi - 20, vyi + 34, vxi + 4, vyi + 36, 2.0);
    paint_winding_path(world, vxi - 2, vyi + 18, vxi + 4, vyi + 36, -2.2);
    paint_winding_path(world, vxi + 4, vyi + 36, south_x, vyi + 35, 1.4);
    paint_winding_path(world, vxi - 22, vyi + 16, vxi - 2, vyi + 18, 1.6);

    // Southeast Campus & Rec meandering trail
    paint_winding_path(world, vxi + 28, main_y + 2, vxi + 29, vyi + 17, 2.4);
    paint_winding_path(world, south_x + 1, vyi + 17, vxi + 29, vyi + 17, -1.6);
    paint_winding_path(world, vxi + 29, vyi + 17, vxi + 46, vyi + 33, 3.0);
    paint_winding_path(world, south_x + 1, vyi + 33, vxi + 46, vyi + 33, 2.2);

    // Short connecting driveway / walkway straight off every building's south edge (`y + 1`)
    for &(_, ux, uy) in &placed {
        let (x, y) = (ux as isize, uy as isize);
        let mut connected = false;
        for step in 1..=14isize {
            let ty = y + step;
            if ty >= WORLD_H as isize - 1 {
                break;
            }
            let t = world.tile(x as usize, ty as usize);
            let tl = if x > 0 { world.tile((x - 1) as usize, ty as usize) } else { TileKind::Plains };
            if matches!(t, TileKind::Road | TileKind::DirtPath)
                || matches!(tl, TileKind::Road | TileKind::DirtPath)
            {
                connected = true;
                break;
            }
            paint_dirt_tile(world, x - 1, ty);
            paint_dirt_tile(world, x, ty);
        }
        if !connected {
            paint_dirt_tile(world, x - 1, y + 1);
            paint_dirt_tile(world, x, y + 1);
        }
    }

    clear_trees_around_roads_and_shops(world);

    world.events.clear();
    world.push_event(
        "* Town founded — Redwood Valley stretches across 5 scenic districts, from the hillside Water Tower & Church to Main Street, the Residential Grove, School & Ball Field!"
            .to_string(),
    );
}

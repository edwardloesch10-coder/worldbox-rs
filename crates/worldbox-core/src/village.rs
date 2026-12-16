//! Classic Village generator: 5 studio-grade 48x48 Stardew-style starter buildings
//! (Village Cafe, General Store, Library & Studio, Village Inn, Boatwright Shop),
//! each with a handcrafted 48x48 exterior (hue-shifted shading, eaves AO, chimneys,
//! flowerboxes, lanterns, signboards, stone plinths), a clickable 48x48 cutaway interior,
//! and crisp 16x16 pre-stocked interactive items placed on walkable Ground floor cells.

use crate::world::{
    custom_structure_tile_rect, CellState, CustomItem, TileKind, World, WorldItem, WORLD_H,
    WORLD_W,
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

    /// Draws a 4-pane luminous wooden window with upper sky glint, warm golden lower glow,
    /// wooden mullions, projecting sill, and drop shadow underneath.
    #[allow(clippy::too_many_arguments)]
    fn draw_window(
        &mut self,
        x0: isize,
        y0: isize,
        w: isize,
        h: isize,
        outline: u8,
        frame: u8,
        glow_hi: u8,
        glow_mid: u8,
        shadow_col: u8,
    ) {
        self.rect(x0, y0, w, h, outline);
        self.rect(x0 + 1, y0 + 1, w - 2, h - 2, glow_mid);
        let mx = x0 + w / 2;
        let my = y0 + h / 2;
        for y in (y0 + 1)..(y0 + h - 1) {
            for x in (x0 + 1)..(x0 + w - 1) {
                if (y < my && x < mx) || y == y0 + 1 {
                    self.set(x, y, glow_hi);
                }
            }
        }
        self.vline(mx, y0 + 1, y0 + h - 2, frame);
        self.hline(x0 + 1, x0 + w - 2, my, frame);
        self.hline(x0 - 1, x0 + w, y0 + h, outline);
        self.hline(x0, x0 + w - 1, y0 + h - 1, frame);
        self.hline(x0, x0 + w - 1, y0 + h + 1, shadow_col);
    }

    /// Draws a blooming flowerbox right beneath a window.
    #[allow(clippy::too_many_arguments)]
    fn draw_flowerbox(
        &mut self,
        x0: isize,
        y0: isize,
        w: isize,
        outline: u8,
        box_wood: u8,
        leaf: u8,
        flower_a: u8,
        flower_b: u8,
    ) {
        self.rect(x0, y0 + 1, w, 3, outline);
        self.rect(x0 + 1, y0 + 2, w - 2, 1, box_wood);
        for x in (x0 - 1)..=(x0 + w) {
            if x >= x0 && x < x0 + w {
                self.set(x, y0, leaf);
            }
            if (x - x0) % 2 == 0 {
                self.set(x, y0 + 1, leaf);
            }
        }
        for x in (x0 + 1)..(x0 + w - 1) {
            if (x - x0) % 3 == 1 {
                self.set(x, y0 - 1, flower_a);
            } else if (x - x0) % 3 == 2 {
                self.set(x, y0, flower_b);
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
// 1. Village Cafe & Bakery (48x48 Romantic Terracotta Corner Bakery & Patio)
// ---------------------------------------------------------------------------
fn cafe_exterior(frame: u8) -> String {
    // 1:#1e161b outline/shadow   2:#7a2320 roof_dark   3:#b83b32 roof_mid    4:#de6449 roof_hi
    // 5:#f7ead4 cream_stucco     6:#dfcaa8 stucco_sh   7:#54321e timber_dark 8:#8c5833 timber_mid
    // 9:#fffaf2 awning_cream     a:#fff0a6 win_bright  b:#f2b644 gold_glow   c:#3e8048 leaf_dark
    // d:#69b359 leaf_hi          e:#e86a82 blossom_pk  f:#8e8682 stone_plinth
    let mut c = Canvas::new(
        48,
        48,
        &[
            "#1e161b", "#7a2320", "#b83b32", "#de6449", "#f7ead4", "#dfcaa8", "#54321e",
            "#8c5833", "#fffaf2", "#fff0a6", "#f2b644", "#3e8048", "#69b359", "#e86a82",
            "#8e8682",
        ],
    );

    // Brick chimney on upper-right with lively drifting bakery smoke puffs
    c.rect(31, 4, 6, 14, 1);
    c.rect(32, 5, 4, 12, 3);
    c.vline(35, 5, 16, 2);
    c.rect(30, 5, 8, 2, 1);
    c.hline(31, 36, 5, 15);
    match frame % 3 {
        0 => {
            c.rect(33, 3, 2, 1, 9);
            c.rect(35, 1, 2, 2, 9);
            c.set(38, 0, 6);
        }
        1 => {
            c.rect(34, 2, 2, 2, 9);
            c.rect(37, 0, 2, 2, 6);
            c.set(33, 4, 9);
        }
        _ => {
            c.set(34, 3, 9);
            c.rect(35, 1, 3, 2, 9);
            c.set(39, 0, 6);
        }
    }

    // Steep gabled terracotta shingled roof (main cafe volume, x: 4..36)
    c.shingled_roof(20, 6, 22, 3, 17, 1, 2, 3, 4, 7);
    c.rect(19, 4, 3, 3, 1);
    c.set(20, 5, if frame % 3 == 1 { 10 } else { 11 });

    // Storybook peaked gable dormer window in center of roof
    for dy in 0..4isize {
        c.hline(19 - dy, 21 + dy, 9 + dy, 1);
        if dy > 0 {
            c.hline(20 - dy, 20 + dy, 9 + dy, 4);
        }
    }
    c.rect(15, 12, 11, 7, 1);
    c.rect(16, 13, 9, 5, 5);
    let (win_hi, win_lo) = if frame % 3 == 2 { (9, 10) } else { (10, 11) };
    c.draw_window(17, 13, 7, 5, 1, 7, win_hi, win_lo, 6);

    // Main sunlit cream-stucco cafe facade (x: 4..36, y: 22..44)
    c.rect(4, 22, 33, 23, 1);
    c.rect(5, 23, 31, 18, 5);
    c.rect(5, 23, 31, 2, 6);
    c.rect(33, 23, 3, 18, 6);
    // Stone masonry foundation plinth
    c.rect(5, 41, 31, 3, 15);
    for x in (6..35).step_by(4) {
        c.set(x, 41, 1);
        c.set(x + 2, 43, 1);
    }
    c.vline(5, 23, 41, 7);
    c.vline(35, 23, 41, 7);
    for y in [25, 29, 33, 37] {
        c.rect(6, y, 2, 2, 6);
        c.rect(33, y, 2, 2, 6);
    }

    // Scalloped crimson & cream Parisian cafe awning across front (y: 23..28)
    c.hline(3, 37, 23, 1);
    for x in 4..37 {
        let stripe = ((x - 4) / 3) % 2 == 0;
        c.set(x, 24, if stripe { 4 } else { 9 });
        c.set(x, 25, if stripe { 3 } else { 5 });
        c.set(x, 26, if stripe { 3 } else { 5 });
        c.set(x, 27, if stripe { 2 } else { 6 });
        if (x - 4) % 3 != 2 {
            c.set(x, 28, 1);
        }
    }
    c.vline(3, 24, 27, 1);
    c.vline(37, 24, 27, 1);
    c.hline(5, 35, 29, 6);

    // Warm pastry display window (left side, x: 8..18, y: 30..37)
    c.draw_window(8, 30, 10, 7, 1, 7, win_hi, win_lo, 6);
    c.set(10, 35, 8);
    c.set(11, 35, 11);
    c.set(14, 35, 14);
    c.set(15, 35, 9);
    // Blooming pink flowerbox under display window
    c.draw_flowerbox(8, 38, 10, 1, 8, 12, 14, 9);

    // Warm arched cafe door with glowing pane + twinkling brass lantern + cobblestone step
    c.rect(22, 30, 9, 14, 1);
    c.rect(23, 31, 7, 12, 8);
    c.vline(23, 31, 42, 7);
    c.vline(29, 31, 42, 7);
    c.rect(24, 32, 5, 5, 1);
    c.rect(25, 33, 3, 3, win_hi);
    c.set(27, 35, 11);
    c.set(28, 39, 11);
    // Tiny glowing lantern beside door (subtle pulse)
    c.rect(19, 32, 2, 3, 1);
    c.set(20, 33, if frame % 3 == 0 { 9 } else if frame % 3 == 1 { 10 } else { 11 });
    // Grounded cobblestone doorstep
    c.rect(21, 43, 11, 3, 1);
    c.rect(22, 44, 9, 1, 15);

    // Hanging wrought-iron teacup signboard on far left (sways 1px gently in breeze)
    let sign_dx: isize = if frame % 3 == 1 { 1 } else { 0 };
    c.hline(1, 4, 27, 1);
    c.rect(1 + sign_dx, 28, 3, 4, 1);
    c.set(2 + sign_dx, 29, 9);
    c.set(2 + sign_dx, 30, 11);

    // Outdoor Cafe Patio on right side: cobblestone deck, striped parasol, bistro table & chairs!
    c.rect(36, 42, 10, 3, 1);
    c.rect(36, 43, 9, 1, 15);
    c.vline(41, 31, 42, 7);
    c.rect(36, 30, 11, 2, 1);
    c.rect(37, 28, 9, 3, 3);
    c.rect(39, 27, 5, 1, 4);
    for x in [38, 41, 44] {
        c.vline(x, 28, 30, 9);
    }
    // Round bistro table + steaming coffee cup + flanking iron chairs
    c.rect(38, 37, 7, 2, 1);
    c.hline(39, 43, 37, 9);
    c.set(41, 36, 11);
    c.set(41 + if frame % 3 == 2 { 1 } else { 0 }, 34 + (frame % 2) as isize, 9); // rising cup steam!
    c.vline(41, 39, 42, 1);
    c.rect(36, 38, 2, 4, 1);
    c.set(37, 39, 8);
    c.rect(45, 38, 2, 4, 1);
    c.set(45, 39, 8);
    // Blooming rose bush on far left corner
    c.circle(4.5, 41.5, 3.0, 2.5, 12);
    c.circle(4.0, 40.5, 2.0, 1.5, 13);
    c.set(3, 40, 14);
    c.set(5, 41, 14);
    c.set(4, 42, 9);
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
// 2. General Store (48x48 Classic Emerald Mercantile & Timber Porch)
// ---------------------------------------------------------------------------
fn general_store_exterior(frame: u8) -> String {
    // 1:#171c1e outline/shadow  2:#1a4733 roof_dark   3:#286b48 roof_mid   4:#449665 roof_hi
    // 5:#ebcf9d timber_light    6:#c9a067 timber_mid  7:#543620 wood_dark  8:#8a5a34 wood_mid
    // 9:#faf2e1 awning_cream    a:#fff099 win_bright  b:#e6a339 gold_brass c:#c94236 apple_red
    // d:#4da353 herb_green      e:#7f858c stone_base  f:#5c94c9 jar_blue
    let mut c = Canvas::new(
        48,
        48,
        &[
            "#171c1e", "#1a4733", "#286b48", "#449665", "#ebcf9d", "#c9a067", "#543620",
            "#8a5a34", "#faf2e1", "#fff099", "#e6a339", "#c94236", "#4da353", "#7f858c",
            "#5c94c9",
        ],
    );

    // Wide hipped emerald-shingled mercantile roof with sparkling brass roof finials
    c.shingled_roof(24, 5, 20, 10, 21, 1, 2, 3, 4, 7);
    c.set(14, 4, if frame % 3 == 0 { 10 } else { 11 });
    c.set(34, 4, if frame % 3 == 2 { 10 } else { 11 });

    // Ornate wooden mercantile gable signboard with pulsing golden lantern emblem!
    c.rect(13, 8, 22, 10, 1);
    c.hline(14, 33, 9, 4);
    c.rect(14, 10, 20, 7, 5);
    c.stroke_rect(15, 11, 18, 5, 7);
    c.rect(16, 12, 16, 3, 2);
    c.rect(23, 12, 2, 3, 11);
    c.set(23, 13, if frame % 3 == 1 { 9 } else { 10 });
    c.set(24, 13, if frame % 3 == 2 { 10 } else { 11 });
    c.hline(18, 21, 13, 11);
    c.hline(26, 29, 13, 11);
    c.set(17, 13, 9);
    c.set(30, 13, 9);

    // Warm clapboard mercantile storefront (x: 4..43, y: 20..44)
    c.rect(4, 20, 40, 25, 1);
    c.rect(5, 21, 38, 20, 5);
    for y in [24, 27, 30, 33, 36, 39] {
        c.hline(5, 42, y, 6);
    }
    c.rect(5, 21, 38, 2, 6);
    for px in [5, 18, 29, 42] {
        c.vline(px, 21, 42, 7);
    }
    c.rect(5, 41, 38, 3, 14);
    for x in (7..41).step_by(5) {
        c.vline(x, 41, 43, 1);
    }

    // Scalloped emerald & cream striped awning
    c.hline(3, 44, 21, 1);
    for x in 4..44 {
        let stripe = ((x - 4) / 3) % 2 == 0;
        c.set(x, 22, if stripe { 4 } else { 9 });
        c.set(x, 23, if stripe { 3 } else { 9 });
        c.set(x, 24, if stripe { 2 } else { 5 });
        if (x - 4) % 3 != 2 {
            c.set(x, 25, 1);
        }
    }
    c.vline(3, 22, 24, 1);
    c.vline(44, 22, 24, 1);
    c.hline(5, 42, 26, 6);

    // Wide left & right stocked shopfront display windows with subtle warm shimmer
    let (whi, wlo) = if frame % 3 == 1 { (9, 10) } else { (10, 11) };
    c.draw_window(7, 28, 10, 8, 1, 7, whi, wlo, 6);
    c.set(9, 34, 12);
    c.set(11, 34, 15);
    c.set(14, 34, 13);
    c.draw_window(31, 28, 10, 8, 1, 7, whi, wlo, 6);
    c.set(33, 34, 11);
    c.set(36, 34, 12);
    c.set(38, 34, 15);

    // Grand double oak shop doors + pulsing hanging porch lantern + wooden steps
    c.rect(19, 28, 10, 15, 1);
    c.rect(20, 29, 8, 13, 8);
    c.vline(24, 29, 41, 1);
    c.rect(21, 30, 2, 4, whi);
    c.rect(25, 30, 2, 4, whi);
    c.set(23, 37, 11);
    c.set(25, 37, 11);
    let lamp_col = match frame % 3 {
        0 => 10,
        1 => 9,
        _ => 11,
    };
    c.rect(23, 26, 2, 2, lamp_col);
    c.rect(18, 43, 12, 3, 1);
    c.hline(19, 28, 43, 6);
    c.hline(19, 28, 44, 8);

    // Outdoor props: stacked supply crates + glossy red apple barrel + gently rustling herb shrub
    c.rect(6, 39, 6, 5, 1);
    c.rect(7, 40, 4, 3, 8);
    c.hline(7, 10, 41, 7);
    c.set(8, 38, 13);
    c.set(9, 38, 13);
    c.rect(12, 41, 5, 3, 1);
    c.rect(13, 42, 3, 1, 11);
    c.rect(34, 39, 7, 5, 1);
    c.rect(35, 40, 5, 3, 8);
    c.hline(35, 39, 41, 14);
    c.rect(35, 38, 5, 2, 12);
    c.set(36, 38, 11);
    c.set(38, 38, 10);
    c.circle(43.5, 41.5, 2.5, 2.2, 3);
    c.circle(43.0 + if frame % 3 == 2 { 0.4 } else { 0.0 }, 40.5, 1.6, 1.3, 13);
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
// 3. Library & Art Studio (48x48 Slate-Blue Storybook Conservatory & Atelier)
// ---------------------------------------------------------------------------
fn library_studio_exterior(frame: u8) -> String {
    // 1:#161824 outline/shadow  2:#22324f slate_dark  3:#34507d slate_mid  4:#567bb3 slate_hi
    // 5:#f2ece0 limestone       6:#d4cbb8 stone_sh    7:#4d311e walnut_dk  8:#7d5336 walnut_mid
    // 9:#9ed8ff skylight_glass  a:#fff0a3 win_glow    b:#f2bd42 brass_gold c:#377d56 ivy_dark
    // d:#63b36d ivy_hi          e:#e35959 paint_red   f:#3db8a8 paint_teal
    let mut c = Canvas::new(
        48,
        48,
        &[
            "#161824", "#22324f", "#34507d", "#567bb3", "#f2ece0", "#d4cbb8", "#4d311e",
            "#7d5336", "#9ed8ff", "#fff0a3", "#f2bd42", "#377d56", "#63b36d", "#e35959",
            "#3db8a8",
        ],
    );

    // Storybook brass astrolabe / golden cupola orb finial with gentle star sparkle!
    c.circle(24.0, 3.0, 2.2, 1.8, 1);
    c.circle(24.0, 3.0, 1.4, 1.1, 11);
    c.set(23 + (frame % 2) as isize, 2, 10);
    if frame % 3 == 1 {
        c.set(24, 0, 10);
        c.set(21, 3, 10);
        c.set(27, 3, 10);
    }

    // Steep slate-blue shingled conservatory roof
    c.shingled_roof(24, 5, 22, 5, 19, 1, 2, 3, 4, 11);

    // Grand arched glass art-studio skylight conservatory window with drifting sunlit glint!
    c.rect(16, 9, 16, 10, 1);
    c.rect(17, 10, 14, 8, 9);
    let glint_shift = (frame % 3) as isize * 2;
    for i in 0..7 {
        let gx = 17 + i + glint_shift;
        if gx <= 29 {
            c.set(gx, 16 - i, 5);
        }
        if gx + 1 <= 29 {
            c.set(gx + 1, 16 - i, 5);
        }
    }
    c.vline(21, 10, 17, 2);
    c.vline(26, 10, 17, 2);
    c.hline(17, 30, 14, 2);
    c.hline(15, 32, 19, 1);
    c.hline(16, 31, 18, 11);

    // Cream limestone & walnut-trimmed atelier walls (x: 5..42, y: 21..44)
    c.rect(5, 21, 38, 24, 1);
    c.rect(6, 22, 36, 19, 5);
    c.rect(6, 22, 36, 2, 6);
    c.rect(39, 22, 3, 19, 6);
    for y in [27, 33] {
        c.hline(6, 41, y, 6);
    }
    c.rect(6, 41, 36, 3, 6);
    for x in (8..40).step_by(4) {
        c.vline(x, 41, 43, 1);
    }
    for px in [6, 17, 30, 41] {
        c.vline(px, 22, 41, 7);
    }

    // Tall arched mullioned windows glowing warm gold with subtle lamp shimmer
    let (whi, wlo) = if frame % 3 == 2 { (5, 10) } else { (10, 11) };
    c.draw_window(9, 25, 7, 11, 1, 7, whi, wlo, 6);
    c.hline(10, 14, 24, 1);
    c.hline(10, 14, 25, whi);
    c.set(10, 34, 14);
    c.set(14, 34, 15);
    c.draw_window(32, 25, 7, 11, 1, 7, whi, wlo, 6);
    c.hline(33, 37, 24, 1);
    c.hline(33, 37, 25, whi);
    c.set(33, 34, 15);
    c.set(37, 34, 14);

    // Center arched double walnut library doors with stained-glass fanlight transom
    c.rect(19, 26, 10, 17, 1);
    c.rect(20, 27, 8, 15, 8);
    c.vline(24, 31, 41, 1);
    c.rect(20, 27, 8, 4, 1);
    c.rect(21, 28, 6, 2, 9);
    c.set(22, 28, 14);
    c.set(24, 28, if frame % 3 == 0 { 10 } else { 11 });
    c.set(26, 28, 15);
    c.set(22, 37, 11);
    c.set(26, 37, 11);
    // Warm flickering brass sconce lanterns flanking doorway
    let sconce_c = if frame % 3 == 1 { 5 } else if frame % 3 == 2 { 11 } else { 10 };
    c.set(18, 30, sconce_c);
    c.set(29, 30, sconce_c);
    c.rect(18, 43, 12, 3, 1);
    c.hline(19, 28, 43, 5);
    c.hline(19, 28, 44, 6);

    // Lush emerald ivy vines climbing left corner + blooming flowerbox
    for &(ix, iy) in &[
        (6isize, 23isize),
        (7, 24),
        (6, 26),
        (7, 28),
        (8, 30),
        (6, 32),
        (7, 34),
        (6, 36),
        (7, 38),
        (8, 40),
    ] {
        c.rect(ix, iy, 2, 2, 12);
        c.set(ix, iy, 13);
    }
    c.draw_flowerbox(9, 37, 7, 1, 8, 12, 15, 11);

    // Outdoor artist's wooden easel on right porch displaying a miniature landscape!
    c.vline(43, 34, 44, 7);
    c.vline(45, 35, 44, 7);
    c.rect(40, 33, 7, 7, 1);
    c.rect(41, 34, 5, 5, 5);
    c.hline(41, 45, 35, 9);
    c.hline(41, 45, 37, 13);
    c.set(42, 36, 14);
    c.set(44, 35, if frame % 3 == 0 { 10 } else { 11 });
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
// 4. Village Inn & Tavern (48x48 Grand Tudor Half-Timbered Lodge & Hearth)
// ---------------------------------------------------------------------------
fn village_inn_exterior(frame: u8) -> String {
    // 1:#1c1613 outline/shadow  2:#522914 roof_dark   3:#824322 roof_mid   4:#b56535 roof_hi
    // 5:#f2e4c9 tudor_plaster   6:#d6c3a1 plaster_sh  7:#4a2d1b oak_beam   8:#7d4d2c oak_door
    // 9:#5c6069 stone_dark      a:#8c919c stone_hi    b:#ffe17d win_bright c:#ff9e2c lantern_or
    // d:#e8eef5 smoke_white     e:#3c7a45 pine_dark   f:#63a858 pine_hi
    let mut c = Canvas::new(
        48,
        48,
        &[
            "#1c1613", "#522914", "#824322", "#b56535", "#f2e4c9", "#d6c3a1", "#4a2d1b",
            "#7d4d2c", "#5c6069", "#8c919c", "#ffe17d", "#ff9e2c", "#e8eef5", "#3c7a45",
            "#63a858",
        ],
    );

    // Tall cobbled stone chimney on right with lively rising hearth smoke puffs
    c.rect(35, 5, 7, 18, 1);
    c.rect(36, 6, 5, 16, 10);
    for y in (7..21).step_by(3) {
        c.hline(36, 40, y, 9);
        c.set(37 + ((y / 3) % 2) * 2, y + 1, 9);
    }
    c.rect(34, 5, 9, 2, 1);
    c.hline(35, 41, 5, 10);
    match frame % 3 {
        0 => {
            c.circle(38.5, 3.4, 1.8, 1.3, 13);
            c.circle(41.5, 1.5, 1.4, 1.0, 13);
        }
        1 => {
            c.circle(39.5, 2.5, 1.8, 1.3, 13);
            c.circle(42.5, 0.9, 1.2, 0.9, 10);
            c.set(38, 4, 13);
        }
        _ => {
            c.circle(38.2, 3.8, 1.4, 1.1, 13);
            c.circle(40.8, 2.0, 1.7, 1.2, 13);
            c.set(43, 0, 10);
        }
    }

    // Sweeping chestnut-shingled Tudor lodge roof
    c.shingled_roof(23, 7, 22, 6, 20, 1, 2, 3, 4, 7);

    // Front cross-gable dormer peak in center of roof
    for dy in 0..8isize {
        let half = 2 + dy;
        let y = 10 + dy;
        let x0 = 23 - half;
        let x1 = 23 + half;
        c.hline(x0, x1, y, 1);
        if dy > 0 {
            c.hline(x0 + 1, x1 - 1, y, 5);
        }
        c.set(x0, y, 7);
        c.set(x1, y, 7);
        if dy > 1 {
            c.set(x0 + 1, y, 4);
            c.set(x1 - 1, y, 2);
        }
    }
    let (whi, wlo) = match frame % 3 {
        0 => (11, 12),
        1 => (13, 11),
        _ => (11, 12),
    };
    c.draw_window(20, 13, 7, 5, 1, 7, whi, wlo, 6);

    // Half-timbered Tudor two-story lodge facade (x: 4..42, y: 21..44)
    c.rect(4, 21, 39, 24, 1);
    c.rect(5, 22, 37, 18, 5);
    c.rect(5, 22, 37, 2, 6);
    c.rect(39, 22, 3, 18, 6);
    c.hline(5, 41, 22, 7);
    c.hline(5, 41, 30, 7);
    c.hline(5, 41, 39, 7);
    for px in [5, 16, 30, 41] {
        c.vline(px, 22, 40, 7);
    }
    // Center second-story ornate Inn crest plaque
    for k in 0..5isize {
        c.set(17 + k, 23 + k, 7);
        c.set(29 - k, 23 + k, 7);
    }
    c.rect(19, 23, 9, 6, 1);
    c.rect(20, 24, 7, 4, 3);
    c.stroke_rect(20, 24, 7, 4, 8);
    c.set(23, 25, if frame % 3 == 2 { 13 } else { 11 });
    c.hline(22, 24, 26, 11);
    c.set(21, 26, 12);
    c.set(25, 26, 12);
    c.hline(17, 29, 30, 1);
    c.hline(18, 28, 31, 4);

    // Cobblestone ground floor foundation (y: 40..44)
    c.rect(5, 40, 37, 4, 9);
    for y in [40, 42] {
        for x in (6..40).step_by(4) {
            c.rect(x + ((y - 40) % 2), y, 3, 1, 10);
        }
    }

    // Warm flickering mullioned tavern windows (alternating gentle firelight!)
    let (whi2, wlo2) = if frame % 3 == 2 { (13, 11) } else { (11, 12) };
    c.draw_window(8, 24, 7, 5, 1, 7, whi, wlo, 6);
    c.draw_window(32, 24, 7, 5, 1, 7, whi2, wlo2, 6);
    c.draw_window(8, 32, 7, 6, 1, 7, whi2, wlo2, 6);
    c.draw_window(32, 32, 7, 6, 1, 7, whi, wlo, 6);

    // Grand arched iron-banded oak Inn doorway (x: 18..28, y: 32..44)
    c.rect(18, 32, 11, 12, 1);
    c.rect(19, 33, 9, 10, 8);
    c.hline(19, 27, 35, 9);
    c.hline(19, 27, 40, 9);
    c.vline(23, 33, 42, 7);
    c.set(26, 38, 11);
    // Flickering twin brass wall lanterns flanking Inn door
    for (idx, &lx) in [15isize, 30].iter().enumerate() {
        c.rect(lx, 34, 2, 3, 1);
        let bright = ((frame as usize + idx) % 3) == 0;
        c.set(lx, 35, if bright { 13 } else { 11 });
        c.set(lx + 1, 35, if bright { 11 } else { 12 });
    }
    c.rect(17, 43, 13, 3, 1);
    c.hline(18, 28, 44, 10);

    // Gently swaying wrought-iron Inn tavern sign on left + stacked firewood & evergreens
    let sdx: isize = if frame % 3 == 2 { 1 } else { 0 };
    c.hline(1, 4, 28, 1);
    c.rect(1 + sdx, 29, 3, 5, 1);
    c.rect(2 + sdx, 30, 1, 3, if frame % 3 == 1 { 11 } else { 12 });
    c.rect(5, 41, 7, 3, 1);
    for x in [6, 8, 10] {
        c.set(x, 42, 4);
        c.set(x + 1, 43, 3);
    }
    c.circle(43.5, 41.5, 3.0, 3.0, 14);
    c.circle(43.0, 40.2, 1.8, 1.8, 15);
    c.circle(3.2, 42.0, 2.2, 2.0, 14);
    c.circle(3.0, 41.1, 1.2, 1.2, 15);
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
// 5. Boatwright & Dock Shop (48x48 Coastal Harbor Boathouse & Timber Pier)
// ---------------------------------------------------------------------------
fn boatwright_exterior(frame: u8) -> String {
    // 1:#131a24 outline/shadow  2:#1a3152 navy_dark   3:#284d7d navy_mid   4:#4476b0 navy_hi
    // 5:#deb98a cedar_light     6:#bd905e cedar_mid   7:#6e492a cedar_dark 8:#d94136 buoy_red
    // 9:#f7fafc crisp_white     a:#8cd8ff port_glass  b:#edd072 rope_gold  c:#377ba8 water_mid
    // d:#69b8e3 water_foam      e:#8794a3 steel_iron  f:#ffe785 lamp_glow
    let mut c = Canvas::new(
        48,
        48,
        &[
            "#131a24", "#1a3152", "#284d7d", "#4476b0", "#deb98a", "#bd905e", "#6e492a",
            "#d94136", "#f7fafc", "#8cd8ff", "#edd072", "#377ba8", "#69b8e3", "#8794a3",
            "#ffe785",
        ],
    );

    // Steep maritime-navy shingled boathouse roof with warm cedar eaves trim
    c.shingled_roof(24, 5, 21, 4, 19, 1, 2, 3, 4, 5);

    // Dramatic protruding boat-hoist gable beam & gently swaying pulley hook at roof peak
    let hook_dx: isize = match frame % 3 {
        1 => 1,
        2 => -1,
        _ => 0,
    };
    c.rect(21, 7, 6, 3, 1);
    c.rect(22, 8, 4, 1, 7);
    c.set(24, 10, 11);
    c.set(24 + hook_dx, 11, 11);
    c.set(24 + hook_dx, 12, 14);

    // Brass-rimmed round nautical porthole window in upper gable with shifting sunlight glint
    c.circle(24.0, 15.5, 3.4, 3.2, 1);
    c.circle(24.0, 15.5, 2.6, 2.4, 11);
    c.circle(24.0, 15.5, 1.8, 1.7, 10);
    c.set(23 + if frame % 3 == 2 { 1 } else { 0 }, 14, 9);

    // Weathered cedar clapboard boathouse walls (x: 5..42, y: 20..39)
    c.rect(5, 20, 38, 20, 1);
    c.rect(6, 21, 36, 18, 5);
    for y in [23, 26, 29, 32, 35, 38] {
        c.hline(6, 41, y, 6);
    }
    c.rect(6, 21, 36, 2, 6);
    c.vline(6, 21, 38, 7);
    c.vline(41, 21, 38, 7);

    // Wide braced double boathouse barn doors + warm pulsing harbor lantern
    c.rect(16, 25, 16, 14, 1);
    c.rect(17, 26, 14, 12, 7);
    c.vline(24, 26, 37, 1);
    c.stroke_rect(17, 26, 7, 12, 6);
    c.stroke_rect(24, 26, 7, 12, 6);
    for k in 0..5isize {
        c.set(18 + k, 27 + k * 2, 6);
        c.set(29 - k, 27 + k * 2, 6);
    }
    c.rect(22, 22, 4, 3, 1);
    let lamp_hi = if frame % 3 == 1 { 9 } else { 15 };
    let lamp_lo = if frame % 3 == 2 { 11 } else { 15 };
    c.set(23, 23, lamp_hi);
    c.set(24, 23, lamp_lo);

    // Iconic red-and-white lifebuoy ring on left wall
    c.circle(11.0, 30.0, 3.2, 3.2, 1);
    c.circle(11.0, 30.0, 2.5, 2.5, 9);
    c.rect(10, 27, 2, 2, 8);
    c.rect(10, 32, 2, 2, 8);
    c.rect(8, 29, 2, 2, 8);
    c.rect(13, 29, 2, 2, 8);
    c.circle(11.0, 30.0, 1.0, 1.0, 5);

    // Warm workshop window with subtle interior flicker + coiled golden hemp rope on right wall
    let win_hi = if frame % 3 == 0 { 15 } else { 9 };
    c.draw_window(34, 25, 6, 6, 1, 9, win_hi, 10, 6);
    c.circle(37.0, 35.5, 2.6, 2.0, 1);
    c.circle(37.0, 35.5, 1.9, 1.4, 11);
    c.set(37, 35, 7);

    // Timber harbor dock pier deck + sturdy mooring pilings
    c.rect(2, 39, 44, 4, 1);
    c.rect(3, 40, 42, 2, 6);
    for x in (5..44).step_by(4) {
        c.vline(x, 40, 41, 7);
    }
    for px in [3isize, 14, 33, 43] {
        c.rect(px, 37, 3, 8, 1);
        c.rect(px + 1, 38, 1, 6, 7);
        c.set(px + 1, 38, 11);
    }
    // Lively animated harbor water ripples & drifting sea-foam glints beneath pier pilings
    c.hline(4, 43, 43, 12);
    c.hline(6, 41, 44, 12);
    c.hline(10, 37, 45, 12);
    let shift = (frame % 3) as isize * 2;
    for &bx in &[6isize, 16, 25, 34] {
        let fx = bx + shift;
        if fx <= 40 {
            c.set(fx, 44, 13);
            c.set(fx + 1, 44, 13);
        }
        let gx = bx + 3 - (frame % 3) as isize;
        if (10..=37).contains(&gx) {
            c.set(gx, 45, 13);
        }
    }
    // Crisp white surf sparkles along piling waterlines
    match frame % 3 {
        0 => {
            c.set(8, 43, 9);
            c.set(22, 44, 9);
            c.set(37, 43, 9);
        }
        1 => {
            c.set(12, 44, 9);
            c.set(27, 43, 9);
            c.set(35, 44, 9);
        }
        _ => {
            c.set(18, 43, 9);
            c.set(31, 44, 9);
            c.set(11, 45, 9);
        }
    }
    c.encode()
}

// ---------------------------------------------------------------------------
// 6. Village Square Fountain (48x48 Sculpted Two-Tier Stone Fountain, 4-Frame Loop)
// ---------------------------------------------------------------------------
fn village_fountain(frame: u8) -> String {
    // 1:#1b1f29 outline/shadow  2:#697282 stone_dark   3:#959fae stone_mid    4:#c2cbd6 stone_hi
    // 5:#e6edf5 marble_bright   6:#1e6fa8 water_deep   7:#359be0 water_mid    8:#6fd1ff water_aqua
    // 9:#e8fbff foam_sparkle    a:#3e7d47 moss_dark    b:#6cb85b moss_hi      c:#e85d75 rose_pink
    // d:#ffd95e gold_finial     e:#b88635 bronze_sh    f:#4d5563 wet_stone
    let mut c = Canvas::new(
        48,
        48,
        &[
            "#1b1f29", "#697282", "#959fae", "#c2cbd6", "#e6edf5", "#1e6fa8", "#359be0",
            "#6fd1ff", "#e8fbff", "#3e7d47", "#6cb85b", "#e85d75", "#ffd95e", "#b88635",
            "#4d5563",
        ],
    );
    let f = frame % 4;

    // 1. Stepped circular/octagonal limestone plinth & shadow base (y: 35..45)
    c.circle(23.5, 38.0, 20.5, 7.6, 1);
    c.circle(23.5, 37.5, 19.4, 6.8, 2);
    c.circle(23.5, 36.2, 19.0, 6.4, 3);
    // Carved vertical masonry seams along the lower basin wall
    for sx in [9isize, 15, 23, 32, 38] {
        c.vline(sx, 36, 42, 15);
    }
    c.hline(11, 36, 42, 2);
    c.hline(14, 33, 43, 15);

    // 2. Thick sculpted marble coping rim of the grand lower pool
    c.circle(23.5, 32.0, 19.6, 7.2, 1);
    c.circle(23.5, 31.8, 18.6, 6.4, 4);
    // Sunlit top-left highlight arc on rim
    for dx in -15isize..=15 {
        let nx = 23.5 + dx as f32;
        let ry = (1.0 - (dx as f32 / 18.2).powi(2)).max(0.0).sqrt() * 6.0;
        let top_y = (31.5 - ry).round() as isize;
        let bot_y = (32.0 + ry).round() as isize;
        c.set(nx.round() as isize, top_y, 5);
        if dx.abs() < 13 {
            c.set(nx.round() as isize, bot_y, 3);
        }
    }

    // 3. Lower cerulean water pool (inner basin)
    c.circle(23.5, 31.8, 15.8, 4.9, 15);
    c.circle(23.5, 32.0, 15.0, 4.4, 6);
    c.circle(23.5, 32.3, 13.6, 3.6, 7);

    // Animated expanding water ripples & dancing sunlight sparkles in the lower pool
    let (rx1, ry1, rx2, ry2) = match f {
        0 => (7.5f32, 2.0f32, 12.2f32, 3.2f32),
        1 => (9.0, 2.4, 13.5, 3.5),
        2 => (10.5, 2.8, 6.0, 1.6),
        _ => (11.8, 3.1, 7.2, 1.9),
    };
    for deg in (0..360).step_by(12) {
        let rad = (deg as f32).to_radians();
        let x1 = (23.5 + rad.cos() * rx1).round() as isize;
        let y1 = (32.3 + rad.sin() * ry1).round() as isize;
        if y1 >= 29 && y1 <= 35 {
            c.set(x1, y1, 8);
        }
        let x2 = (23.5 + rad.cos() * rx2).round() as isize;
        let y2 = (32.3 + rad.sin() * ry2).round() as isize;
        if y2 >= 29 && y2 <= 35 && deg % 24 == 0 {
            c.set(x2, y2, if f % 2 == 0 { 9 } else { 8 });
        }
    }

    // 4. Fluted central stone pedestal rising out of the lower pool
    c.rect(19, 22, 10, 12, 1);
    c.rect(20, 22, 8, 11, 3);
    c.rect(20, 22, 3, 11, 4);
    c.vline(21, 23, 31, 5);
    c.vline(24, 23, 31, 2);
    c.vline(26, 23, 31, 15);
    // Wet pedestal collar & foaming splash ring at the waterline
    c.circle(23.5, 32.5, 6.2, 1.6, 8);
    c.hline(19, 28, 33, 9);

    // 5. Upper sculpted scalloped marble bowl (y: 17..24)
    c.circle(23.5, 21.2, 10.6, 3.8, 1);
    c.circle(23.5, 20.8, 9.7, 3.2, 3);
    c.circle(23.5, 20.0, 9.5, 2.9, 4);
    c.hline(16, 31, 18, 5);
    // Bright aqua water brimming inside upper bowl
    c.circle(23.5, 19.8, 8.0, 2.0, 7);
    c.circle(23.5, 19.9, 6.4, 1.4, 8);

    // 6. Central ornate stone spire & gleaming gilded bronze finial (y: 9..20)
    c.rect(21, 12, 6, 9, 1);
    c.rect(22, 12, 4, 8, 4);
    c.vline(22, 13, 19, 5);
    c.vline(25, 13, 19, 2);
    // Sculpted bronze finial crown & spouts
    c.rect(21, 10, 6, 3, 1);
    c.rect(22, 10, 4, 2, 14);
    c.set(23, 10, 13);
    c.set(24, 10, 13);
    c.set(23, 9, 13);
    c.set(24, 9, 13);

    // 7. Animated overflowing waterfall curtains from upper bowl into lower pool!
    // Left & right water curtains at x = 15..17 and x = 30..32 (plus front center trickle x = 23..24)
    for &(wx, offset) in &[(15isize, 0u8), (16, 2), (31, 1), (32, 3)] {
        for y in 21..=31isize {
            let phase = ((y as u8).wrapping_sub(f).wrapping_add(offset)) % 4;
            let col = match phase {
                0 => 9,
                1 | 2 => 8,
                _ => 7,
            };
            c.set(wx, y, col);
        }
    }
    // Delicate front-center overflow stream over upper bowl lip
    for y in 22..=31isize {
        let phase = ((y as u8).wrapping_sub(f)) % 3;
        c.set(23, y, if phase == 0 { 9 } else { 8 });
        if phase != 2 {
            c.set(24, y, 8);
        }
    }
    // Frothy splash crowns where the cascades hit the lower pool
    for &sx in &[15isize, 16, 23, 24, 31, 32] {
        c.set(sx, 31, 9);
        c.set(sx, 32, if f % 2 == 0 { 9 } else { 8 });
    }
    // Bouncing splash droplets rising from the lower pool impact zones
    match f {
        0 => {
            c.set(13, 30, 9);
            c.set(17, 29, 8);
            c.set(30, 29, 8);
            c.set(34, 30, 9);
        }
        1 => {
            c.set(14, 29, 9);
            c.set(18, 30, 9);
            c.set(29, 30, 9);
            c.set(33, 29, 9);
        }
        2 => {
            c.set(13, 31, 8);
            c.set(17, 30, 9);
            c.set(30, 30, 9);
            c.set(34, 31, 8);
        }
        _ => {
            c.set(14, 30, 8);
            c.set(18, 29, 8);
            c.set(29, 29, 8);
            c.set(33, 30, 8);
        }
    }

    // 8. Tall central sparkling water plume + graceful symmetrical twin arcing jets!
    let top_y: isize = match f {
        0 => 3,
        1 => 2,
        2 => 3,
        _ => 4,
    };
    for y in top_y..=9isize {
        let shimmer = ((y as u8).wrapping_add(f)) % 2 == 0;
        c.set(23, y, if shimmer { 9 } else { 8 });
        c.set(24, y, if !shimmer { 9 } else { 8 });
    }
    // Crown mist spray at the very apex of the plume
    c.set(22, top_y + 1, 9);
    c.set(25, top_y + 1, 9);
    if f % 2 == 1 {
        c.set(21, top_y + 2, 8);
        c.set(26, top_y + 2, 8);
    }

    // Symmetrical twin parabolic water arcs jetting from the top spire into the upper bowl
    const ARC_RIGHT: [(isize, isize); 10] = [
        (25, 8),
        (26, 7),
        (27, 7),
        (28, 8),
        (29, 9),
        (30, 11),
        (31, 13),
        (31, 15),
        (32, 17),
        (32, 19),
    ];
    for (idx, &(rx, ry)) in ARC_RIGHT.iter().enumerate() {
        let lx = 47 - rx;
        let wave = (idx + 4 - f as usize) % 4;
        let col = match wave {
            0 => 9,
            1 | 2 => 8,
            _ => 7,
        };
        c.set(rx, ry, col);
        c.set(lx, ry, col);
        // Thicker aqua shimmer on the upper curve
        if idx >= 1 && idx <= 6 {
            c.set(rx, ry + 1, if wave == 1 { 9 } else { 8 });
            c.set(lx, ry + 1, if wave == 1 { 9 } else { 8 });
        }
    }
    // Sparkling mist around upper bowl splash points
    let mist_y = if f % 2 == 0 { 17 } else { 18 };
    c.set(14, mist_y, 9);
    c.set(33, mist_y, 9);
    c.set(16, 19, 9);
    c.set(31, 19, 9);

    // 9. Cozy mossy stone corners & blooming courtyard flowers hugging the fountain base
    for &(mx, my, bloom) in &[
        (7isize, 40isize, 12u8),
        (10, 42, 13),
        (37, 42, 12),
        (40, 40, 13),
    ] {
        c.circle(mx as f32, my as f32, 2.2, 1.8, 10);
        c.set(mx, my - 1, 11);
        c.set(mx + 1, my, 11);
        c.set(mx, my, bloom);
    }

    c.encode()
}

fn boatwright_interior() -> String {
    // 1:#19212e wall_dark  2:#ccd6e0 wall_slate 3:#4a607a wainscot   4:#d4ba96 floor_a
    // 5:#c7ad89 floor_b    6:#59371e hull_dark  7:#a36e3e hull_wood  8:#e6c263 rope_gold
    // 9:#d64338 buoy_red   a:#f5f8fc buoy_white b:#3e82b5 map_blue   c:#9aa7b5 steel
    // d:#784d2a bench_md   e:#ffe680 lamp_glow  f:#2b5080 navy_rug
    let mut c = make_interior_shell_48(
        &[
            "#19212e", "#ccd6e0", "#4a607a", "#d4ba96", "#c7ad89", "#59371e", "#a36e3e",
            "#e6c263", "#d64338", "#f5f8fc", "#3e82b5", "#9aa7b5", "#784d2a", "#ffe680",
            "#2b5080",
        ],
        1,
        2,
        3,
        4,
        5,
        15,
    );
    // Nautical chart map + brass ship's wheel + framed harbor painting on north wall
    c.rect(5, 2, 14, 5, 1);
    c.rect(6, 3, 12, 3, 11);
    c.rect(8, 4, 3, 2, 8);
    c.rect(14, 3, 3, 2, 10);
    c.circle(24.0, 4.5, 2.5, 2.2, 1);
    c.circle(24.0, 4.5, 1.8, 1.5, 8);
    c.set(24, 4, 6);
    c.rect(32, 2, 10, 5, 1);
    c.rect(33, 3, 8, 3, 10);
    c.hline(34, 39, 5, 11);
    c.set(36, 4, 9);
    // Dramatic half-built clinker wooden sailboat hull resting on trestles
    c.rect(5, 13, 18, 10, 1);
    c.rect(6, 14, 16, 8, 7);
    c.rect(8, 16, 12, 4, 6);
    for x in [10, 13, 16, 19] {
        c.vline(x, 15, 20, 13);
    }
    c.rect(22, 15, 3, 6, 1);
    c.rect(22, 16, 2, 4, 7);
    c.set(24, 17, 1);
    c.set(24, 18, 1);
    c.set(5, 13, 4);
    c.set(5, 22, 4);
    c.set(22, 13, 4);
    c.set(22, 22, 4);

    // Carpenter's workbench with tools & glowing lamp
    c.rect(30, 10, 14, 8, 1);
    c.rect(31, 11, 12, 6, 13);
    c.rect(32, 12, 3, 2, 12);
    c.rect(37, 12, 2, 4, 6);
    c.rect(40, 12, 2, 2, 14);
    // Stacked cedar timber planks on east wall
    c.rect(33, 24, 11, 11, 1);
    c.rect(34, 25, 9, 9, 7);
    for y in [27, 29, 31, 33] {
        c.hline(34, 42, y, 6);
    }
    // Coiled golden hemp ropes + mounted red/white lifebuoy on south-west
    c.circle(8.0, 31.0, 3.4, 3.0, 1);
    c.circle(8.0, 31.0, 2.5, 2.2, 8);
    c.set(8, 31, 6);
    c.circle(8.5, 39.5, 3.2, 3.0, 1);
    c.circle(8.5, 39.5, 2.4, 2.2, 10);
    c.rect(8, 37, 2, 2, 9);
    c.rect(8, 41, 2, 2, 9);
    c.circle(8.5, 39.5, 0.9, 0.9, 4);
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

fn item_oar_art() -> String {
    let mut c = Canvas::new(
        16,
        16,
        &["#241810", "#6e4424", "#a8703f", "#deb078"],
    );
    for k in 0..10isize {
        c.set(13 - k, 2 + k, 2);
        c.set(12 - k, 2 + k, 3);
    }
    c.rect(2, 10, 4, 4, 3);
    c.rect(3, 11, 2, 2, 4);
    c.set(13, 2, 4);
    c.auto_silhouette_outline(1, 0);
    c.encode()
}

/// Picks the best central dry-land spot near a coastline for the Classic Village Square.
fn pick_village_square(world: &World) -> (usize, usize) {
    let mut best: Option<((usize, usize), i32)> = None;
    let cx_mid = (WORLD_W / 2) as isize;
    let cy_mid = (WORLD_H / 2) as isize;

    for y in (22..WORLD_H - 22).step_by(3) {
        for x in (28..WORLD_W - 28).step_by(3) {
            if !world.tile(x, y).is_land_walkable() {
                continue;
            }
            let mut land = 0i32;
            let mut water = 0i32;
            for dy in -12isize..=12 {
                for dx in -12isize..=12 {
                    if dx % 2 != 0 || dy % 2 != 0 {
                        continue;
                    }
                    let t = world.tile((x as isize + dx) as usize, (y as isize + dy) as usize);
                    if t.is_land_walkable() {
                        land += 1;
                    } else if t.is_water() {
                        water += 1;
                    }
                }
            }
            if land < 105 {
                continue;
            }
            let mut has_coast = false;
            'coast: for r in 13..=26isize {
                for &(dx, dy) in &[
                    (r, 0),
                    (-r, 0),
                    (0, r),
                    (0, -r),
                    (r, r),
                    (-r, r),
                    (r, -r),
                    (-r, -r),
                ] {
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx > 4 && ny > 4 && nx < (WORLD_W - 5) as isize && ny < (WORLD_H - 5) as isize
                    {
                        if world.tile(nx as usize, ny as usize).is_water() {
                            has_coast = true;
                            break 'coast;
                        }
                    }
                }
            }
            let dist_center = ((x as isize - cx_mid).abs() + (y as isize - cy_mid).abs()) as i32;
            let score = land * 3 - water * 4 + if has_coast { 140 } else { 0 } - dist_center;
            if best.map(|(_, bs)| score > bs).unwrap_or(true) {
                best = Some(((x, y), score));
            }
        }
    }

    best.map(|(p, _)| p).unwrap_or((WORLD_W / 2, WORLD_H / 2))
}

/// Finds the closest clean dry shore spot adjacent to water (for the Boatwright Shop).
fn find_coastal_dock_spot(world: &World, origin: (usize, usize)) -> Option<(usize, usize)> {
    let mut best: Option<((usize, usize), usize)> = None;
    for y in 6..WORLD_H - 6 {
        for x in 6..WORLD_W - 6 {
            let d = origin.0.abs_diff(x) + origin.1.abs_diff(y);
            if d < 10 || d > 42 {
                continue;
            }
            if !world.tile(x, y).is_land_walkable() {
                continue;
            }
            let near_water = (-3isize..=3).any(|dy| {
                (-3isize..=3).any(|dx| {
                    let nx = (x as isize + dx).clamp(0, WORLD_W as isize - 1) as usize;
                    let ny = (y as isize + dy).clamp(0, WORLD_H as isize - 1) as usize;
                    world.tile(nx, ny) == TileKind::ShallowWater
                })
            });
            if !near_water {
                continue;
            }
            if !world.is_world_rect_ground(x, y, 2, None) {
                continue;
            }
            if best.map(|(_, bd)| d < bd).unwrap_or(true) {
                best = Some(((x, y), d));
            }
        }
    }
    best.map(|(p, _)| p)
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

fn paint_path_tile(world: &mut World, x: isize, y: isize) {
    if x >= 2 && y >= 2 && (x as usize) < WORLD_W - 2 && (y as usize) < WORLD_H - 2 {
        let idx = y as usize * WORLD_W + x as usize;
        if world.tiles[idx] == TileKind::Plains {
            world.tiles[idx] = TileKind::Sand;
        }
    }
}

/// Seeds the Classic Village onto an empty Classic World:
/// - Carves a flat green clearing & warm village courtyard with footpaths leading straight to every shop door
/// - Places 5 studio-grade 48x48 enterable shops (Village Cafe, General Store, Library & Studio, Village Inn, Boatwright Shop)
/// - Stocks 16x16 interactive starter items cleanly on Ground cells inside each shop
/// - Keeps Population = 0 (zero NPCs; 100% AI-agent controlled)
pub fn seed_classic_village(world: &mut World) {
    let (vx, vy) = pick_village_square(world);

    // 1. Carve a generous panoramic green meadow around the village so forests frame the valley
    //    comfortably far back from town buildings (never crowding or shadowing shops).
    for dy in -17isize..=17 {
        for dx in -21isize..=21 {
            if dx * dx * 17 * 17 + dy * dy * 21 * 21 > 21 * 21 * 17 * 17 {
                continue;
            }
            let nx = (vx as isize + dx).clamp(2, WORLD_W as isize - 3) as usize;
            let ny = (vy as isize + dy).clamp(2, WORLD_H as isize - 3) as usize;
            let idx = ny * WORLD_W + nx;
            if !world.tiles[idx].is_water() && world.tiles[idx] != TileKind::Sand {
                world.tiles[idx] = TileKind::Plains;
                world.resource_hp[idx] = 0;
            }
        }
    }

    // 2. Cozy village courtyard + neat footpaths leading right up to all 4 shop entrances!
    let vxi = vx as isize;
    let vyi = vy as isize;
    // Rounded central courtyard plaza framing the centerpiece Village Fountain
    for dy in -3isize..=2 {
        for dx in -3isize..=3 {
            if dx.abs() == 3 && (dy == -3 || dy == 2) {
                continue;
            }
            paint_path_tile(world, vxi + dx, vyi + dy);
        }
    }
    // Horizontal main promenade (y = vy..=vy+1) linking east & west village lanes
    for dx in -7isize..=7 {
        paint_path_tile(world, vxi + dx, vyi);
        paint_path_tile(world, vxi + dx, vyi + 1);
    }
    // Connecting doorway walkways straight to Cafe (-7,-5), Store (+7,-5), Library (-7,+5), Inn (+7,+5)
    for sx in [-7isize, 7] {
        for dy in -3isize..=0 {
            paint_path_tile(world, vxi + sx, vyi + dy);
        }
        // Step right in front of the lower two shops' front doors (y = vy + 7)
        for dx in -1isize..=1 {
            paint_path_tile(world, vxi + sx + dx, vyi + 7);
        }
    }
    // Tidy south garden lane linking the Village Square plaza to the front doors of Library & Inn
    for dy in 2isize..=7 {
        paint_path_tile(world, vxi, vyi + dy);
    }
    for dx in -7isize..=7 {
        paint_path_tile(world, vxi + dx, vyi + 7);
    }

    // 3. Place the 4 central village buildings around the courtyard + animated centerpiece Fountain!
    let cafe_pos = (
        (vxi - 7).clamp(4, WORLD_W as isize - 5) as usize,
        (vyi - 5).clamp(4, WORLD_H as isize - 5) as usize,
    );
    let store_pos = (
        (vxi + 7).clamp(4, WORLD_W as isize - 5) as usize,
        (vyi - 5).clamp(4, WORLD_H as isize - 5) as usize,
    );
    let lib_pos = (
        (vxi - 7).clamp(4, WORLD_W as isize - 5) as usize,
        (vyi + 5).clamp(4, WORLD_H as isize - 5) as usize,
    );
    let inn_pos = (
        (vxi + 7).clamp(4, WORLD_W as isize - 5) as usize,
        (vyi + 5).clamp(4, WORLD_H as isize - 5) as usize,
    );

    let place_one = |world: &mut World,
                     name: &str,
                     (x, y): (usize, usize),
                     footprint: u8,
                     ext: String,
                     anim_frames: Vec<String>,
                     anim_fps: u8,
                     int: Option<String>|
     -> Option<(usize, usize)> {
        let id = world
            .place_custom_structure(
                "Village".to_string(),
                name.to_string(),
                x,
                y,
                footprint,
                ext,
                anim_frames,
                anim_fps,
                "none".to_string(),
                int,
            )
            .ok()?;
        world
            .custom_structures
            .iter()
            .find(|s| s.id == id)
            .map(|s| (s.x, s.y))
    };

    if let Some((hx, hy)) = place_one(
        world,
        "Village Cafe",
        cafe_pos,
        3,
        cafe_exterior(0),
        vec![cafe_exterior(1), cafe_exterior(2)],
        3,
        Some(cafe_interior()),
    ) {
        place_shop_item(
            world,
            hx,
            hy,
            0.35,
            0.40,
            "Hot Coffee",
            "food",
            "Freshly brewed village espresso",
            item_coffee_art(),
            "tool",
            "none",
        );
        place_shop_item(
            world,
            hx,
            hy,
            0.65,
            0.40,
            "Warm Croissant",
            "food",
            "Flaky golden pastry from the Village Cafe",
            item_croissant_art(),
            "mascot",
            "none",
        );
    }

    if let Some((hx, hy)) = place_one(
        world,
        "General Store",
        store_pos,
        3,
        general_store_exterior(0),
        vec![general_store_exterior(1), general_store_exterior(2)],
        3,
        Some(general_store_interior()),
    ) {
        place_shop_item(
            world,
            hx,
            hy,
            0.44,
            0.45,
            "Village Lantern",
            "tool",
            "Warm brass lantern for evening strolls",
            item_lantern_art(),
            "torch",
            "flicker",
        );
        place_shop_item(
            world,
            hx,
            hy,
            0.58,
            0.45,
            "Field Compass",
            "tool",
            "Brass explorer compass from the General Store",
            item_compass_art(),
            "tool",
            "none",
        );
    }

    if let Some((hx, hy)) = place_one(
        world,
        "Library & Studio",
        lib_pos,
        3,
        library_studio_exterior(0),
        vec![library_studio_exterior(1), library_studio_exterior(2)],
        3,
        Some(library_studio_interior()),
    ) {
        place_shop_item(
            world,
            hx,
            hy,
            0.52,
            0.68,
            "Art Sketchbook",
            "tool",
            "Leather sketchbook and brush from the Studio",
            item_sketchbook_art(),
            "mascot",
            "none",
        );
    }

    if let Some((hx, hy)) = place_one(
        world,
        "Village Inn",
        inn_pos,
        3,
        village_inn_exterior(0),
        vec![village_inn_exterior(1), village_inn_exterior(2)],
        3,
        Some(village_inn_interior()),
    ) {
        place_shop_item(
            world,
            hx,
            hy,
            0.46,
            0.52,
            "Honey Pie",
            "food",
            "Warm honey lattice pie fresh from the Inn hearth",
            item_pie_art(),
            "mascot",
            "none",
        );
    }

    // Centerpiece animated 2-tier stone Village Fountain right in the middle of the four buildings!
    let _ = place_one(
        world,
        "Village Fountain",
        (vx, vy),
        2,
        village_fountain(0),
        vec![
            village_fountain(1),
            village_fountain(2),
            village_fountain(3),
        ],
        4,
        None,
    );

    // 4. Place the Boatwright Shop right along the nearest scenic shore (or south edge fallback)
    let dock_spot = find_coastal_dock_spot(world, (vx, vy)).unwrap_or((
        vx,
        (vyi + 10).clamp(4, WORLD_H as isize - 5) as usize,
    ));
    // Clear forest within a scenic 6-tile radius around the coastal Boatwright Shop
    for dy in -6isize..=6 {
        for dx in -6isize..=6 {
            if dx * dx + dy * dy > 36 {
                continue;
            }
            let nx = (dock_spot.0 as isize + dx).clamp(2, WORLD_W as isize - 3) as usize;
            let ny = (dock_spot.1 as isize + dy).clamp(2, WORLD_H as isize - 3) as usize;
            let idx = ny * WORLD_W + nx;
            if world.tiles[idx] == TileKind::Forest {
                world.tiles[idx] = TileKind::Plains;
                world.resource_hp[idx] = 0;
            }
        }
    }
    if let Some((x0, y0, x1, y1)) = custom_structure_tile_rect(dock_spot.0, dock_spot.1, 2) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                if world.world_plane_cell(x, y, None) == CellState::Occupied
                    && world.tile(x, y) == TileKind::Forest
                {
                    world.tiles[y * WORLD_W + x] = TileKind::Sand;
                    world.resource_hp[y * WORLD_W + x] = 0;
                }
            }
        }
    }
    if let Some((hx, hy)) = place_one(
        world,
        "Boatwright Shop",
        dock_spot,
        2,
        boatwright_exterior(0),
        vec![boatwright_exterior(1), boatwright_exterior(2)],
        3,
        Some(boatwright_interior()),
    ) {
        place_shop_item(
            world,
            hx,
            hy,
            0.50,
            0.62,
            "Wooden Oar",
            "tool",
            "Hand-carved cedar oar from the Boatwright Shop",
            item_oar_art(),
            "staff",
            "none",
        );
    }

    world.events.clear();
    world.push_event(
        "* Classic Village founded — Village Fountain, Cafe, General Store, Library & Studio, Village Inn & Boatwright Shop open!"
            .to_string(),
    );
}

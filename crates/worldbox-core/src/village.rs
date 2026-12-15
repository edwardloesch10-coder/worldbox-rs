//! Classic Village generator: 5 handcrafted Stardew-style starter shops/buildings
//! (Village Cafe, General Store, Library & Studio, Village Inn, Boatwright Shop),
//! each with a crisp 24x24 exterior, a clickable 24x24 cutaway interior, and stocked
//! interactive items placed cleanly on Ground floor cells.

use crate::world::{
    custom_structure_tile_rect, CellState, TileKind, World, WorldItem, CustomItem, WORLD_H, WORLD_W,
};

struct Canvas {
    w: usize,
    h: usize,
    palette: Vec<&'static str>,
    px: Vec<u8>,
}

impl Canvas {
    fn new(w: usize, h: usize, palette: &[&'static str]) -> Self {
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

    fn stroke_rect(&mut self, x0: isize, y0: isize, rw: isize, rh: isize, col: u8) {
        for x in x0..(x0 + rw) {
            self.set(x, y0, col);
            self.set(x, y0 + rh - 1, col);
        }
        for y in y0..(y0 + rh) {
            self.set(x0, y, col);
            self.set(x0 + rw - 1, y, col);
        }
    }

    /// Draws a crisp pitched gabled roof from y_top down to y_bot (inclusive).
    fn gabled_roof(
        &mut self,
        y_top: isize,
        y_bot: isize,
        half_span_top: isize,
        half_span_bot: isize,
        outline: u8,
        roof_dark: u8,
        roof_mid: u8,
        roof_hi: u8,
    ) {
        let cx = (self.w as isize) / 2;
        let rows = (y_bot - y_top).max(1);
        for y in y_top..=y_bot {
            let t = y - y_top;
            let half = half_span_top + ((half_span_bot - half_span_top) * t) / rows;
            let x0 = (cx - half).max(0);
            let x1 = (cx + half - 1).min(self.w as isize - 1);
            for x in x0..=x1 {
                let col = if y == y_top || y == y_bot || x == x0 || x == x1 {
                    outline
                } else if (y + (x % 3 == 0) as isize) % 2 == 0 {
                    if x < cx { roof_hi } else { roof_mid }
                } else {
                    if x < cx - 1 { roof_mid } else { roof_dark }
                };
                self.set(x, y, col);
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

/// Shared cozy 24x24 interior room shell: stone/timber outer walls, plank floor, and bottom doorway.
fn make_interior_shell(
    palette: &[&'static str],
    wall_dark: u8,
    wall_mid: u8,
    floor_a: u8,
    floor_b: u8,
    door_mat: u8,
) -> Canvas {
    let mut c = Canvas::new(24, 24, palette);
    // Outer wall frame (2px thick top wall for architectural depth, 1px side/bottom walls)
    c.rect(0, 0, 24, 24, wall_dark);
    c.rect(1, 1, 22, 2, wall_mid);
    // Warm wood-plank floor (dominant color -> automatically classified as Ground by interior_plane!)
    for y in 3..23 {
        for x in 1..23 {
            let plank = if y % 3 == 0 && (x + y) % 5 == 0 {
                floor_b
            } else {
                floor_a
            };
            c.set(x, y, plank);
        }
    }
    // Bottom center entrance doorway (4px wide)
    c.rect(10, 21, 4, 2, door_mat);
    c.rect(10, 23, 4, 1, floor_a);
    c
}

// ---------------------------------------------------------------------------
// 1. Village Cafe & Bakery
// ---------------------------------------------------------------------------
fn cafe_exterior() -> String {
    // 1:outline 2:roof_dark 3:roof_mid 4:roof_hi 5:cream_wall 6:wall_shade
    // 7:wood_dark 8:wood_mid 9:awning_white a:window_glow b:gold_accent c:plant_green
    let mut c = Canvas::new(
        24,
        24,
        &[
            "#1a1820", "#8e2d26", "#c44536", "#e06d53", "#f4e6d0", "#dcc7a8", "#5c3a21",
            "#8c5a32", "#fff8ee", "#ffe680", "#f2b749", "#4f9a53",
        ],
    );
    // Chimney
    c.rect(16, 1, 3, 6, 1);
    c.rect(17, 2, 1, 4, 2);
    // Pitched warm terracotta roof
    c.gabled_roof(2, 10, 2, 12, 1, 2, 3, 4);
    // Cream plaster walls
    c.rect(2, 11, 20, 12, 1);
    c.rect(3, 11, 18, 11, 5);
    c.rect(3, 20, 18, 2, 6);
    // Timber corner posts
    c.rect(3, 11, 1, 11, 7);
    c.rect(20, 11, 1, 11, 7);
    // Striped red & cream cafe awning across front
    for x in 2..22 {
        let col = if x == 2 || x == 21 {
            1
        } else if (x / 2) % 2 == 0 {
            3
        } else {
            9
        };
        c.set(x, 11, 1);
        c.set(x, 12, col);
        c.set(x, 13, col);
        c.set(x, 14, if col == 3 { 2 } else { 6 });
    }
    // Warm left display window (pastries!)
    c.rect(5, 15, 5, 5, 1);
    c.rect(6, 16, 3, 3, 10);
    c.set(7, 18, 11);
    c.set(8, 18, 8);
    // Cozy right wooden cafe door
    c.rect(13, 15, 5, 8, 1);
    c.rect(14, 16, 3, 6, 8);
    c.rect(15, 17, 1, 2, 10);
    c.set(16, 19, 11);
    // Little potted plants flanking doorway
    c.rect(11, 20, 2, 2, 12);
    c.rect(18, 20, 2, 2, 12);
    // Cup signboard on gable
    c.rect(10, 6, 4, 3, 1);
    c.rect(11, 7, 2, 1, 9);
    c.encode()
}

fn cafe_interior() -> String {
    // 1:wall_dark 2:wall_mid 3:floor_a 4:floor_b 5:counter_dark 6:counter_top
    // 7:rug_red 8:rug_cream 9:pastry_gold a:espresso_steel b:chair_wood c:plant
    let mut c = make_interior_shell(
        &[
            "#2c1e16", "#5c3d2a", "#d6a972", "#c4945c", "#4d2f1c", "#8f5b34", "#b83b3b",
            "#f5e9d4", "#f4b942", "#9aa8b8", "#734625", "#4c9652",
        ],
        1,
        2,
        3,
        4,
        7,
    );
    // North espresso bar counter + pastry glass case
    c.rect(2, 4, 15, 3, 5);
    c.rect(3, 4, 13, 2, 6);
    c.rect(4, 4, 3, 2, 10); // espresso machine
    c.rect(9, 4, 6, 2, 8); // pastry case
    c.set(10, 5, 9);
    c.set(12, 5, 9);
    c.set(14, 5, 9);
    // Corner potted cafe plant
    c.rect(19, 4, 3, 3, 12);
    // Warm centerpiece rug
    c.rect(8, 10, 8, 5, 7);
    c.rect(9, 11, 6, 3, 8);
    // Two cozy bistro tables (left & right)
    c.rect(3, 12, 3, 3, 5);
    c.rect(4, 13, 1, 1, 8);
    c.set(2, 13, 11);
    c.set(6, 13, 11);
    c.rect(18, 12, 3, 3, 5);
    c.rect(19, 13, 1, 1, 9);
    c.set(17, 13, 11);
    c.set(21, 13, 11);
    c.encode()
}

// ---------------------------------------------------------------------------
// 2. General Store
// ---------------------------------------------------------------------------
fn general_store_exterior() -> String {
    // 1:outline 2:roof_dark 3:roof_mid 4:roof_hi 5:timber_light 6:timber_mid
    // 7:wood_dark 8:awning_cream 9:window_glow a:crate_gold b:sign_red c:leaf
    let mut c = Canvas::new(
        24,
        24,
        &[
            "#1a1d1f", "#1f4d36", "#2e734e", "#46996a", "#e6c999", "#c79e65", "#5a3b22",
            "#f7f0df", "#ffe57f", "#d6943a", "#c94a38", "#5ea84f",
        ],
    );
    // Pitched emerald shingled roof
    c.gabled_roof(2, 10, 3, 12, 1, 2, 3, 4);
    // Timber storefront walls
    c.rect(2, 11, 20, 12, 1);
    c.rect(3, 11, 18, 11, 5);
    c.rect(3, 19, 18, 3, 6);
    c.rect(3, 11, 1, 11, 7);
    c.rect(20, 11, 1, 11, 7);
    // Green & cream striped shop awning
    for x in 2..22 {
        let col = if x == 2 || x == 21 {
            1
        } else if (x / 2) % 2 == 0 {
            3
        } else {
            8
        };
        c.set(x, 11, 1);
        c.set(x, 12, col);
        c.set(x, 13, col);
    }
    // Shop signboard on gable
    c.rect(8, 6, 8, 3, 1);
    c.rect(9, 7, 6, 1, 10);
    // Wide center wooden double door
    c.rect(9, 15, 6, 8, 1);
    c.rect(10, 16, 4, 6, 7);
    c.set(11, 19, 10);
    c.set(12, 19, 10);
    // Left & right stocked display windows
    c.rect(4, 15, 4, 4, 1);
    c.rect(5, 16, 2, 2, 9);
    c.rect(16, 15, 4, 4, 1);
    c.rect(17, 16, 2, 2, 9);
    // Supply crates outside
    c.rect(4, 20, 3, 3, 1);
    c.rect(5, 21, 1, 1, 10);
    c.rect(17, 20, 3, 3, 1);
    c.rect(18, 21, 1, 1, 11);
    c.encode()
}

fn general_store_interior() -> String {
    // 1:wall_dark 2:wall_mid 3:floor_a 4:floor_b 5:shelf_dark 6:shelf_wood
    // 7:rug_green 8:item_red 9:item_gold a:item_blue b:crate c:counter
    let mut c = make_interior_shell(
        &[
            "#24201c", "#4f4335", "#d9b784", "#c7a16b", "#4a2e1a", "#7a4e2c", "#2f734e",
            "#d94c3d", "#f2c14e", "#4b8ec7", "#b57c3a", "#664024",
        ],
        1,
        2,
        3,
        4,
        7,
    );
    // Stocked north wall shelves
    c.rect(2, 3, 20, 3, 5);
    c.rect(3, 4, 18, 1, 6);
    for (x, col) in [(4, 8), (6, 9), (8, 10), (11, 8), (13, 9), (15, 10), (18, 9), (20, 8)] {
        c.set(x, 4, col);
    }
    // Left checkout counter
    c.rect(2, 9, 4, 8, 5);
    c.rect(3, 10, 2, 6, 12);
    c.set(4, 12, 9); // brass register
    // Right supply crates & shelf
    c.rect(18, 9, 4, 4, 5);
    c.rect(19, 10, 2, 2, 11);
    c.rect(18, 15, 4, 3, 5);
    c.rect(19, 16, 2, 1, 10);
    // Green welcome runner rug in center
    c.rect(9, 11, 6, 7, 7);
    c.encode()
}

// ---------------------------------------------------------------------------
// 3. Library & Art Studio
// ---------------------------------------------------------------------------
fn library_studio_exterior() -> String {
    // 1:outline 2:slate_dark 3:slate_mid 4:slate_hi 5:stone_cream 6:stone_shade
    // 7:oak_dark 8:window_sky 9:window_glow a:paint_red b:paint_gold c:paint_teal
    let mut c = Canvas::new(
        24,
        24,
        &[
            "#181a24", "#273754", "#3b5682", "#5a7cb0", "#ece6d8", "#cfc6b4", "#5c3c24",
            "#99d1ff", "#ffea8a", "#e05252", "#f5c842", "#40b8a8",
        ],
    );
    // Slate-blue pitched roof with bright studio skylight
    c.gabled_roof(2, 10, 2, 12, 1, 2, 3, 4);
    c.rect(9, 5, 6, 4, 1);
    c.rect(10, 6, 4, 2, 8); // glass skylight
    // Warm limestone walls
    c.rect(2, 11, 20, 12, 1);
    c.rect(3, 11, 18, 11, 5);
    c.rect(3, 20, 18, 2, 6);
    c.rect(3, 11, 1, 11, 6);
    c.rect(20, 11, 1, 11, 6);
    // Arched tall windows on left and right
    c.rect(5, 13, 4, 6, 1);
    c.rect(6, 14, 2, 4, 9);
    c.rect(15, 13, 4, 6, 1);
    c.rect(16, 14, 2, 4, 9);
    // Center oak door
    c.rect(10, 15, 4, 8, 1);
    c.rect(11, 16, 2, 6, 7);
    c.set(12, 19, 11);
    // Tiny colorful art palette sign outside
    c.set(6, 20, 10);
    c.set(7, 20, 11);
    c.set(8, 20, 12);
    c.encode()
}

fn library_studio_interior() -> String {
    // 1:wall_dark 2:wall_mid 3:floor_a 4:floor_b 5:oak_dark 6:oak_mid
    // 7:rug_blue 8:rug_gold 9:book_red a:book_teal b:canvas_white c:easel_paint
    let mut c = make_interior_shell(
        &[
            "#1f1d29", "#3d3c52", "#cfa472", "#ba8d5b", "#4a2f1d", "#7a5134", "#335280",
            "#e8c568", "#cc4444", "#3ca89d", "#f7f5ee", "#e67e45",
        ],
        1,
        2,
        3,
        4,
        7,
    );
    // Tall oak bookshelves along north wall
    c.rect(2, 3, 12, 3, 5);
    c.rect(3, 4, 10, 1, 6);
    for (x, col) in [(3, 9), (4, 8), (5, 10), (7, 9), (8, 10), (10, 8), (11, 9), (12, 10)] {
        c.set(x, 4, col);
    }
    // Left reading bookshelf
    c.rect(2, 8, 3, 9, 5);
    c.set(3, 9, 9);
    c.set(3, 11, 10);
    c.set(3, 13, 8);
    c.set(3, 15, 9);
    // Right art studio easel + canvas + paint desk
    c.rect(17, 4, 4, 4, 5);
    c.rect(18, 5, 2, 2, 11);
    c.set(18, 6, 12);
    c.set(19, 5, 10);
    c.rect(17, 11, 4, 5, 5);
    c.rect(18, 12, 2, 3, 6);
    c.set(19, 13, 11);
    // Center royal-blue & gold reading rug
    c.rect(8, 10, 7, 6, 7);
    c.stroke_rect(8, 10, 7, 6, 8);
    c.encode()
}

// ---------------------------------------------------------------------------
// 4. Village Inn & Tavern
// ---------------------------------------------------------------------------
fn village_inn_exterior() -> String {
    // 1:outline 2:roof_dark 3:roof_mid 4:roof_hi 5:plaster 6:timber
    // 7:stone_dark 8:stone_mid 9:window_glow a:lantern_gold b:door_oak c:smoke
    let mut c = Canvas::new(
        24,
        24,
        &[
            "#1c1816", "#5e331c", "#8c4d2a", "#b86b3d", "#efe1c6", "#593822", "#52565e",
            "#7c828c", "#ffdc73", "#ffaa2b", "#7a4a28", "#dce4ed",
        ],
    );
    // Stone chimney + warm puff of smoke
    c.rect(17, 2, 4, 7, 1);
    c.rect(18, 3, 2, 5, 8);
    c.set(19, 1, 12);
    c.set(18, 0, 12);
    // Warm oak shingled lodge roof
    c.gabled_roof(3, 10, 3, 12, 1, 2, 3, 4);
    // Half-timbered Tudor facade
    c.rect(2, 11, 20, 12, 1);
    c.rect(3, 11, 18, 11, 5);
    c.rect(3, 11, 18, 1, 6);
    c.rect(3, 16, 18, 1, 6);
    c.rect(3, 11, 1, 11, 6);
    c.rect(20, 11, 1, 11, 6);
    c.rect(11, 11, 2, 5, 6);
    // Warm lit upper windows
    c.rect(5, 12, 4, 3, 1);
    c.rect(6, 13, 2, 1, 9);
    c.rect(15, 12, 4, 3, 1);
    c.rect(16, 13, 2, 1, 9);
    // Stone base & heavy tavern oak door
    c.rect(3, 20, 18, 2, 7);
    c.rect(9, 17, 6, 6, 1);
    c.rect(10, 18, 4, 4, 11);
    c.set(13, 20, 10);
    // Hanging warm Inn lantern by door
    c.rect(6, 18, 2, 2, 10);
    c.rect(16, 18, 2, 2, 10);
    c.encode()
}

fn village_inn_interior() -> String {
    // 1:wall_dark 2:wall_mid 3:floor_a 4:floor_b 5:stone_dark 6:fire_orange
    // 7:fire_gold 8:bed_red 9:pillow_white a:wood_dark b:wood_mid c:rug_amber
    let mut c = make_interior_shell(
        &[
            "#241914", "#4f3626", "#cca06b", "#b88a55", "#5a5e66", "#e85d24", "#ffd54f",
            "#b83838", "#f7f5f0", "#4a2c18", "#7d4f2c", "#a66329",
        ],
        1,
        2,
        3,
        4,
        12,
    );
    // Glowing stone hearth / fireplace along north wall
    c.rect(8, 2, 8, 4, 5);
    c.rect(10, 4, 4, 2, 6);
    c.rect(11, 4, 2, 1, 7);
    // Two snug guest beds on east side
    c.rect(17, 5, 5, 6, 10);
    c.rect(18, 6, 3, 1, 9); // pillow
    c.rect(18, 7, 3, 3, 8); // red quilt
    c.rect(17, 13, 5, 6, 10);
    c.rect(18, 14, 3, 1, 9);
    c.rect(18, 15, 3, 3, 8);
    // Tavern counter & communal table on west side
    c.rect(2, 6, 4, 6, 10);
    c.rect(3, 7, 2, 4, 11);
    c.set(4, 9, 7); // golden mug
    c.rect(3, 14, 5, 4, 10);
    c.rect(4, 15, 3, 2, 11);
    c.set(5, 16, 7);
    c.encode()
}

// ---------------------------------------------------------------------------
// 5. Boatwright & Dock Shop (coastal)
// ---------------------------------------------------------------------------
fn boatwright_exterior() -> String {
    // 1:outline 2:navy_dark 3:navy_mid 4:navy_hi 5:cedar_light 6:cedar_mid
    // 7:cedar_dark 8:buoy_red 9:buoy_white a:window_sky b:rope_gold c:plank_deck
    let mut c = Canvas::new(
        24,
        24,
        &[
            "#151b24", "#1d3557", "#2b5080", "#4574ab", "#d9b486", "#b88d5c", "#6e4c2e",
            "#d9453b", "#f7f9fc", "#9ae0ff", "#e8c468", "#8f6944",
        ],
    );
    // Maritime navy roof
    c.gabled_roof(2, 10, 2, 12, 1, 2, 3, 4);
    // Round porthole window in gable
    c.rect(10, 6, 4, 3, 1);
    c.rect(11, 7, 2, 1, 10);
    // Weathered cedar boathouse walls
    c.rect(2, 11, 20, 11, 1);
    c.rect(3, 11, 18, 10, 5);
    for y in [13, 16, 19] {
        c.rect(3, y, 18, 1, 6);
    }
    // Wide boathouse double doors
    c.rect(8, 14, 8, 8, 1);
    c.rect(9, 15, 6, 6, 7);
    c.rect(11, 15, 2, 6, 1);
    // Red & white lifebuoy ring on left wall
    c.rect(4, 14, 3, 3, 8);
    c.set(5, 15, 9);
    // Coiled rope on right wall
    c.rect(17, 16, 3, 3, 11);
    c.set(18, 17, 7);
    // Wooden dock pier deck along bottom
    c.rect(1, 21, 22, 3, 1);
    c.rect(2, 22, 20, 1, 12);
    c.encode()
}

fn boatwright_interior() -> String {
    // 1:wall_dark 2:wall_mid 3:floor_a 4:floor_b 5:hull_dark 6:hull_wood
    // 7:rope_gold 8:bench_wood 9:buoy_red a:buoy_white b:water_blue c:steel
    let mut c = make_interior_shell(
        &[
            "#1c2430", "#354963", "#d4ba96", "#c2a57e", "#59381f", "#9e6b3f", "#e6c367",
            "#754b28", "#d6453a", "#f5f7fa", "#4689b8", "#9ea9b5",
        ],
        1,
        2,
        3,
        4,
        11,
    );
    // Half-built wooden boat hull on trestles (top-left)
    c.rect(3, 5, 9, 4, 5);
    c.rect(4, 6, 7, 2, 6);
    c.set(3, 5, 3);
    c.set(11, 5, 3);
    c.set(3, 8, 3);
    c.set(11, 8, 3);
    // Workbench + tools on north-east wall
    c.rect(15, 4, 6, 3, 5);
    c.rect(16, 5, 4, 1, 8);
    c.set(18, 5, 12);
    // Stacked timber planks + rope coil on east side
    c.rect(17, 11, 4, 5, 5);
    c.rect(18, 12, 2, 3, 6);
    c.rect(3, 13, 3, 3, 7);
    // Lifebuoy hung on south-west wall
    c.rect(3, 18, 3, 3, 9);
    c.set(4, 19, 10);
    c.encode()
}

// ---------------------------------------------------------------------------
// Pre-stocked Starter Shop Items (12x12 crisp pixel art)
// ---------------------------------------------------------------------------
fn item_coffee_art() -> String {
    "12x12|#1a1820,#f5efe6,#d6cbb8,#6b3e26,#ffffff|0*4 5 0 5 0*5/0*5 5 0*6/0*3 1*6 0*3/0*2 1 4*5 1 0*3/0*2 1 2*5 1 1 0*2/0*2 1 2 3 2*3 1 0 1 0/0*2 1 2*5 1 1 0*2/0*2 1 2 3*3 2 1 0*3/0*3 1 3*4 1 0*3/0*2 1*8 0*2/0*3 1*6 0*3/0*12"
        .to_string()
}

fn item_croissant_art() -> String {
    "12x12|#2b1b12,#c97a2b,#eba346,#ffd27d|0*12/0*12/0*4 1*4 0*4/0*3 1 3 4 3 1 0*4/0*2 1 2 4 4 3 2 1 0*3/0 1 2 3 3 2 3 3 2 1 0*2/0 1 2 2 1*2 2 2 2 1 0*2/0*2 1*2 0*2 1*2 0*4/0*12/0*12/0*12/0*12"
        .to_string()
}

fn item_lantern_art() -> String {
    "12x12|#1c1d24,#b8862d,#f2c14e,#fff4a3|symx:0*5 1/0*4 1 2/0*3 1*3/0*2 1 2*3/0*3 1 3 4/0*3 1 4 4/0*3 1 3 4/0*3 1 3 3/0*2 1 2*3/0*2 1*4/0*6/0*6"
        .to_string()
}

fn item_compass_art() -> String {
    "12x12|#1c1d24,#c99438,#f5f0e1,#d94038,#3c78c8|symx:0*4 1*2/0*3 1 2*2/0*2 1 2 3*2/0 1 2 3*2 4/0 1 2 3 4 4/0 1 2 3 5 5/0 1 2 3*2 5/0*2 1 2 3*2/0*3 1 2*2/0*4 1*2/0*6/0*6"
        .to_string()
}

fn item_sketchbook_art() -> String {
    "12x12|#1b1b24,#3b5b92,#5a84c7,#f7f3e6,#e05252,#f5c842|0*2 1*8 0*2/0 1 2*7 3 1 0/0 1 2 3*5 2 3 1 0/0 1 2 3 5 5 6 3 2 1 0/0 1 2 3 5 6 6 3 2 1 0/0 1 2 3*5 2 3 1 0/0 1 2*7 3 1 0/0 1 3*7 4 1 0/0 1 4*8 1 0/0*2 1*8 0*2/0*12/0*12"
        .to_string()
}

fn item_pie_art() -> String {
    "12x12|#2b1b12,#b86a28,#e69c45,#ffd57a,#f7f0e1|symx:0*6/0*5 5/0*4 5 0/0*3 1*3/0*2 1 3 4 3/0 1 3 2 3 4/0 1 2 3 4 2/0 1 2*4/0*2 1 2*3/0*3 1*3/0*6/0*6"
        .to_string()
}

fn item_oar_art() -> String {
    "12x12|#291c12,#7d4f2c,#b87d48,#e0ad72|0*8 1*2 0*2/0*7 1 3 4 1 0/0*7 1 2 3 1 0/0*6 1 2 1 0*3/0*5 1 2 1 0*4/0*4 1 2 1 0*5/0*3 1 2 1 0*6/0*2 1 2 1 0*7/0 1 3 2 1 0*7/0 1 4 3 1 0*7/0 1 3 1 0*8/0*2 1 0*9"
        .to_string()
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
            // Count dry land in a 13-tile radius (ensures generous village clearing + room to build)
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
            // Bonus for having a scenic coastline nearby (within 13..28 tiles) for the Boatwright Shop
            let mut has_coast = false;
            'coast: for r in 13..=26isize {
                for &(dx, dy) in &[(r, 0), (-r, 0), (0, r), (0, -r), (r, r), (-r, r), (r, -r), (-r, -r)] {
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx > 4 && ny > 4 && nx < (WORLD_W - 5) as isize && ny < (WORLD_H - 5) as isize {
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

/// Seeds the Classic Village onto an empty Classic World:
/// - Carves a flat green clearing & warm village footpaths around the central square
/// - Places 5 enterable shops (Village Cafe, General Store, Library & Studio, Village Inn, Boatwright Shop)
/// - Stocks interactive starter items cleanly on Ground cells inside each shop
/// - Keeps Population = 0 (zero NPCs; 100% AI-agent controlled)
pub fn seed_classic_village(world: &mut World) {
    let (vx, vy) = pick_village_square(world);

    // 1. Gently clear a flat lush meadow around the village square so all 4 main shops
    //    and future player-built homes sit cleanly on Ground tiles without trees blocking doors.
    for dy in -11isize..=11 {
        for dx in -13isize..=13 {
            if dx * dx * 2 + dy * dy * 3 > 13 * 13 * 2 {
                continue;
            }
            let nx = (vx as isize + dx).clamp(2, WORLD_W as isize - 3) as usize;
            let ny = (vy as isize + dy).clamp(2, WORLD_H as isize - 3) as usize;
            let idx = ny * WORLD_W + nx;
            if !world.tiles[idx].is_water() {
                world.tiles[idx] = TileKind::Plains;
                world.resource_hp[idx] = 0;
            }
        }
    }

    // 2. Lay warm sandy village footpaths (crossroads + central village plaza)
    for dy in -1isize..=1 {
        for dx in -8isize..=8 {
            let nx = (vx as isize + dx).clamp(2, WORLD_W as isize - 3) as usize;
            let ny = (vy as isize + dy).clamp(2, WORLD_H as isize - 3) as usize;
            let idx = ny * WORLD_W + nx;
            if world.tiles[idx] == TileKind::Plains {
                world.tiles[idx] = TileKind::Sand;
            }
        }
    }
    for dy in -6isize..=6 {
        for dx in -1isize..=1 {
            let nx = (vx as isize + dx).clamp(2, WORLD_W as isize - 3) as usize;
            let ny = (vy as isize + dy).clamp(2, WORLD_H as isize - 3) as usize;
            let idx = ny * WORLD_W + nx;
            if world.tiles[idx] == TileKind::Plains {
                world.tiles[idx] = TileKind::Sand;
            }
        }
    }
    // Small 5x5 central square plaza
    for dy in -2isize..=2 {
        for dx in -2isize..=2 {
            let nx = (vx as isize + dx).clamp(2, WORLD_W as isize - 3) as usize;
            let ny = (vy as isize + dy).clamp(2, WORLD_H as isize - 3) as usize;
            let idx = ny * WORLD_W + nx;
            if world.tiles[idx] == TileKind::Plains {
                world.tiles[idx] = TileKind::Sand;
            }
        }
    }

    // 3. Place the 4 central village buildings around the square (zero overlap on Ground/Occupied plane!)
    let cafe_pos = (
        (vx as isize - 7).clamp(4, WORLD_W as isize - 5) as usize,
        (vy as isize - 5).clamp(4, WORLD_H as isize - 5) as usize,
    );
    let store_pos = (
        (vx as isize + 7).clamp(4, WORLD_W as isize - 5) as usize,
        (vy as isize - 5).clamp(4, WORLD_H as isize - 5) as usize,
    );
    let lib_pos = (
        (vx as isize - 7).clamp(4, WORLD_W as isize - 5) as usize,
        (vy as isize + 5).clamp(4, WORLD_H as isize - 5) as usize,
    );
    let inn_pos = (
        (vx as isize + 7).clamp(4, WORLD_W as isize - 5) as usize,
        (vy as isize + 5).clamp(4, WORLD_H as isize - 5) as usize,
    );

    let place_one = |world: &mut World,
                     name: &str,
                     (x, y): (usize, usize),
                     footprint: u8,
                     ext: String,
                     int: String|
     -> Option<(usize, usize)> {
        let id = world
            .place_custom_structure(
                "Village".to_string(),
                name.to_string(),
                x,
                y,
                footprint,
                ext,
                Vec::new(),
                0,
                "none".to_string(),
                Some(int),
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
        cafe_exterior(),
        cafe_interior(),
    ) {
        place_shop_item(
            world,
            hx,
            hy,
            0.38,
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
            0.62,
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
        general_store_exterior(),
        general_store_interior(),
    ) {
        place_shop_item(
            world,
            hx,
            hy,
            0.45,
            0.46,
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
            0.60,
            0.46,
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
        library_studio_exterior(),
        library_studio_interior(),
    ) {
        place_shop_item(
            world,
            hx,
            hy,
            0.55,
            0.65,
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
        village_inn_exterior(),
        village_inn_interior(),
    ) {
        place_shop_item(
            world,
            hx,
            hy,
            0.46,
            0.60,
            "Honey Pie",
            "food",
            "Warm honey lattice pie fresh from the Inn hearth",
            item_pie_art(),
            "mascot",
            "none",
        );
    }

    // 4. Place the Boatwright Shop right along the nearest scenic shore (or south edge fallback)
    let dock_spot = find_coastal_dock_spot(world, (vx, vy)).unwrap_or((
        vx,
        (vy as isize + 10).clamp(4, WORLD_H as isize - 5) as usize,
    ));
    // Clear trees directly under the coastal boathouse footprint if needed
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
        boatwright_exterior(),
        boatwright_interior(),
    ) {
        place_shop_item(
            world,
            hx,
            hy,
            0.52,
            0.62,
            "Wooden Oar",
            "tool",
            "Hand-carved cedar oar from the Boatwright Shop",
            item_oar_art(),
            "staff",
            "none",
        );
    }

    // Clear initial seed events & replace with a clean village arrival banner
    world.events.clear();
    world.push_event(
        "* Classic Village founded — Cafe, General Store, Library & Studio, Village Inn & Boatwright Shop open!"
            .to_string(),
    );
}

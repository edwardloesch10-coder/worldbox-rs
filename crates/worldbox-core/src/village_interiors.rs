//! Studio-grade 160x100 widescreen interior rooms for the 5 Classic Village buildings.
//!
//! Each room matches the full 16:10 aspect ratio of the outdoor world map so entering any
//! building expands into a spacious, cozy RPG interior plane with exact `Ground` vs `Occupied`
//! walkability (hardwood floors & rugs = Ground; walls, counters, tables, beds, shelves,
//! fireplaces & boat hulls = Occupied).

use crate::world::{CellState, PlaneGrid};

mod rooms_extra;

pub const INTERIOR_W: usize = 160;
pub const INTERIOR_H: usize = 100;

struct RoomBuilder {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
    cells: Vec<CellState>,
}

impl RoomBuilder {
    fn new() -> Self {
        Self {
            w: INTERIOR_W,
            h: INTERIOR_H,
            px: vec![[0, 0, 0, 255]; INTERIOR_W * INTERIOR_H],
            cells: vec![CellState::Occupied; INTERIOR_W * INTERIOR_H],
        }
    }

    #[inline]
    fn set(&mut self, x: isize, y: isize, col: [u8; 4]) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.px[y as usize * self.w + x as usize] = col;
        }
    }

    #[inline]
    fn set_cell(&mut self, x: isize, y: isize, st: CellState) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.cells[y as usize * self.w + x as usize] = st;
        }
    }

    fn rect(&mut self, x0: isize, y0: isize, rw: isize, rh: isize, col: [u8; 4]) {
        for y in y0..(y0 + rh) {
            for x in x0..(x0 + rw) {
                self.set(x, y, col);
            }
        }
    }

    fn mark_rect(&mut self, x0: isize, y0: isize, rw: isize, rh: isize, st: CellState) {
        for y in y0..(y0 + rh) {
            for x in x0..(x0 + rw) {
                self.set_cell(x, y, st);
            }
        }
    }

    fn hline(&mut self, x0: isize, x1: isize, y: isize, col: [u8; 4]) {
        for x in x0..=x1 {
            self.set(x, y, col);
        }
    }

    fn vline(&mut self, x: isize, y0: isize, y1: isize, col: [u8; 4]) {
        for y in y0..=y1 {
            self.set(x, y, col);
        }
    }

    fn stroke_rect(&mut self, x0: isize, y0: isize, rw: isize, rh: isize, col: [u8; 4]) {
        self.hline(x0, x0 + rw - 1, y0, col);
        self.hline(x0, x0 + rw - 1, y0 + rh - 1, col);
        self.vline(x0, y0, y0 + rh - 1, col);
        self.vline(x0 + rw - 1, y0, y0 + rh - 1, col);
    }

    /// Alpha-blends a translucent tint (sunbeams, soft floor shadows, hearth firelight glow).
    fn tint_rect(&mut self, x0: isize, y0: isize, rw: isize, rh: isize, rgba: [u8; 4]) {
        let a = rgba[3] as u32;
        if a == 0 {
            return;
        }
        let inv = 255 - a;
        for y in y0..(y0 + rh) {
            for x in x0..(x0 + rw) {
                if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
                    let idx = y as usize * self.w + x as usize;
                    let dst = self.px[idx];
                    self.px[idx] = [
                        ((rgba[0] as u32 * a + dst[0] as u32 * inv) / 255) as u8,
                        ((rgba[1] as u32 * a + dst[1] as u32 * inv) / 255) as u8,
                        ((rgba[2] as u32 * a + dst[2] as u32 * inv) / 255) as u8,
                        255,
                    ];
                }
            }
        }
    }

    fn circle(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, col: [u8; 4]) {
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

    /// Paints a lush 3/4-perspective Stardew room shell:
    /// - Thick dark timber outer walls + tall 16px north wall with plaster, molding & wood wainscoting
    /// - Staggered warm hardwood plank floor (100% marked `Ground`)
    /// - Soft ambient-occlusion shadow along the north & side baseboards
    /// - Grand double-door entrance foyer & welcome mat at bottom center
    #[allow(clippy::too_many_arguments)]
    fn build_shell(
        &mut self,
        wall_outline: [u8; 4],
        wall_plaster: [u8; 4],
        wall_plaster_hi: [u8; 4],
        wainscot_top: [u8; 4],
        wainscot_mid: [u8; 4],
        wainscot_dk: [u8; 4],
        floor_a: [u8; 4],
        floor_b: [u8; 4],
        floor_grain: [u8; 4],
        mat_main: [u8; 4],
        mat_trim: [u8; 4],
    ) {
        // Outer structural timber frame (4px walls on sides/bottom, 18px north wall)
        self.rect(0, 0, 160, 100, wall_outline);
        // Subtle bevel trim on outer walls
        self.stroke_rect(1, 1, 158, 98, wainscot_dk);
        self.stroke_rect(2, 2, 156, 96, wainscot_mid);
        self.stroke_rect(3, 3, 154, 94, wall_outline);

        // Tall 3/4-perspective North Interior Wall (y: 4..18)
        self.rect(4, 4, 152, 8, wall_plaster);
        self.hline(4, 155, 4, wall_plaster_hi);
        self.hline(4, 155, 11, wainscot_top); // chair rail
        self.rect(4, 12, 152, 6, wainscot_mid);
        for x in (8..154).step_by(8) {
            self.vline(x, 12, 17, wainscot_dk);
        }
        self.hline(4, 155, 18, wall_outline); // baseboard

        // Expansive hardwood plank floor (x: 4..156, y: 19..96) -> walkable Ground!
        self.mark_rect(5, 20, 150, 75, CellState::Ground);
        for y in 19..96isize {
            let plank_row = (y - 19) / 4;
            let is_h_seam = (y - 19) % 4 == 0;
            let stagger = (plank_row % 3) * 6;
            for x in 4..156isize {
                let is_v_seam = (x + stagger) % 16 == 0;
                let hash = ((x as usize).wrapping_mul(37) ^ (y as usize).wrapping_mul(91)) & 7;
                let col = if is_h_seam || is_v_seam {
                    floor_grain
                } else if (plank_row + ((x + stagger) / 16)) % 2 == 0 {
                    if hash == 0 { floor_b } else { floor_a }
                } else if hash == 1 {
                    floor_a
                } else {
                    floor_b
                };
                self.set(x, y, col);
            }
        }
        // Soft ambient occlusion cast by north & west walls onto floor
        self.tint_rect(4, 19, 152, 3, [20, 12, 10, 48]);
        self.tint_rect(4, 19, 3, 77, [20, 12, 10, 32]);

        // Grand bottom-center entrance doorway (x: 68..92, y: 94..100) + plush doormat
        self.rect(68, 95, 24, 5, floor_a);
        self.mark_rect(68, 94, 24, 6, CellState::Ground);
        self.rect(66, 94, 2, 6, wall_outline);
        self.rect(92, 94, 2, 6, wall_outline);
        self.hline(68, 91, 99, wainscot_dk);
        // Welcome mat (walkable Ground!)
        self.rect(70, 88, 20, 6, mat_main);
        self.stroke_rect(70, 88, 20, 6, wall_outline);
        self.stroke_rect(71, 89, 18, 4, mat_trim);
    }

    /// Draws an arched sunlit window on the north wall + casts a soft warm diagonal sunbeam onto the floor!
    fn north_window(&mut self, x0: isize, w: isize, sky_hi: [u8; 4], sky_mid: [u8; 4], frame: [u8; 4], outline: [u8; 4], sunbeam: [u8; 4]) {
        self.rect(x0, 5, w, 10, outline);
        self.rect(x0 + 1, 6, w - 2, 8, sky_mid);
        self.rect(x0 + 1, 6, w - 2, 3, sky_hi);
        // Mullions
        self.vline(x0 + w / 2, 6, 13, frame);
        self.hline(x0 + 1, x0 + w - 2, 10, frame);
        // Sill
        self.hline(x0 - 1, x0 + w, 15, outline);
        self.hline(x0, x0 + w - 1, 14, frame);
        // Soft sunlit floor trapezoid beneath window
        for dy in 0..14isize {
            let shift = dy / 3;
            self.tint_rect(x0 + 1 + shift, 19 + dy, w - 2, 1, sunbeam);
        }
    }

    /// Draws a plush decorative woven rug with fringed borders (kept walkable `Ground`).
    fn woven_rug(
        &mut self,
        x0: isize,
        y0: isize,
        rw: isize,
        rh: isize,
        outer: [u8; 4],
        border: [u8; 4],
        center: [u8; 4],
        fringe: [u8; 4],
    ) {
        self.tint_rect(x0 + 1, y0 + 1, rw, rh, [18, 12, 10, 40]);
        self.rect(x0, y0, rw, rh, outer);
        self.stroke_rect(x0 + 2, y0 + 2, rw - 4, rh - 4, border);
        self.rect(x0 + 4, y0 + 4, rw - 8, rh - 8, center);
        if rw >= 16 && rh >= 12 {
            self.stroke_rect(x0 + 6, y0 + 6, rw - 12, rh - 12, border);
        }
        // Subtle woven tassels on left & right edges
        for y in (y0 + 1..y0 + rh - 1).step_by(2) {
            self.set(x0 - 1, y, fringe);
            self.set(x0 + rw, y, fringe);
        }
    }

    /// Draws a leafy potted indoor plant with terracotta/wood planter & floor shadow (Occupied).
    fn potted_plant(&mut self, cx: isize, cy: isize, outline: [u8; 4], pot: [u8; 4], pot_hi: [u8; 4], leaf_dk: [u8; 4], leaf_mid: [u8; 4], leaf_hi: [u8; 4]) {
        self.tint_rect(cx - 4, cy + 1, 9, 4, [15, 10, 8, 60]);
        // Terracotta pot
        self.rect(cx - 3, cy - 1, 7, 5, outline);
        self.rect(cx - 2, cy, 5, 3, pot);
        self.hline(cx - 2, cx + 2, cy, pot_hi);
        // Lush layered foliage crown
        self.circle(cx as f32, (cy - 3) as f32, 4.4, 3.6, outline);
        self.circle(cx as f32, (cy - 3) as f32, 3.6, 2.9, leaf_dk);
        self.circle((cx - 1) as f32, (cy - 4) as f32, 2.7, 2.2, leaf_mid);
        self.circle((cx - 1) as f32, (cy - 5) as f32, 1.5, 1.1, leaf_hi);
        self.mark_rect(cx - 3, cy - 4, 7, 8, CellState::Occupied);
    }

    /// Draws a cozy bistro / cafe table with flanking wooden chairs, tablecloth & rose vase (Occupied).
    fn bistro_table(
        &mut self,
        x0: isize,
        y0: isize,
        outline: [u8; 4],
        wood_dk: [u8; 4],
        wood_md: [u8; 4],
        cloth: [u8; 4],
        accent: [u8; 4],
    ) {
        // Flanking chairs (left & right)
        for &cx in &[x0 - 4, x0 + 13] {
            self.tint_rect(cx, y0 + 8, 4, 2, [15, 10, 8, 55]);
            self.rect(cx, y0 + 2, 4, 7, outline);
            self.rect(cx + 1, y0 + 3, 2, 5, wood_md);
            self.hline(cx + 1, cx + 2, y0 + 5, wood_dk);
        }
        // Floor drop shadow beneath table
        self.tint_rect(x0 + 1, y0 + 9, 12, 3, [15, 10, 8, 65]);
        // Tabletop + cloth overhang
        self.rect(x0, y0, 13, 10, outline);
        self.rect(x0 + 1, y0 + 1, 11, 7, wood_md);
        self.rect(x0 + 2, y0 + 2, 9, 5, cloth);
        self.hline(x0 + 1, x0 + 11, y0 + 8, wood_dk);
        // Tiny flower vase & porcelain cup on table
        self.rect(x0 + 5, y0 + 3, 3, 3, outline);
        self.set(x0 + 6, y0 + 3, accent);
        self.set(x0 + 6, y0 + 4, [72, 148, 78, 255]);
        self.set(x0 + 9, y0 + 5, [255, 240, 190, 255]);
        self.mark_rect(x0 - 4, y0, 21, 10, CellState::Occupied);
    }

    fn finish(self) -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
        (
            self.w,
            self.h,
            self.px,
            PlaneGrid {
                width: self.w,
                height: self.h,
                cells: self.cells,
            },
        )
    }
}

// ============================================================================
// 1. VILLAGE CAFE & BAKERY — Grand Parisian/Stardew Bakery Hall & Fireside Lounge
// ============================================================================
fn build_cafe_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [34, 22, 20, 255];
    let plaster = [242, 226, 198, 255];
    let plaster_hi = [252, 242, 222, 255];
    let wood_top = [166, 112, 66, 255];
    let wood_md = [126, 78, 44, 255];
    let wood_dk = [78, 46, 26, 255];
    let floor_a = [214, 170, 118, 255];
    let floor_b = [204, 159, 107, 255];
    let floor_g = [174, 130, 82, 255];
    let crimson = [176, 52, 48, 255];
    let cream = [248, 238, 218, 255];
    let gold = [242, 186, 68, 255];
    let steel = [166, 182, 198, 255];
    let rose = [232, 102, 128, 255];
    let leaf_dk = [48, 104, 56, 255];
    let leaf_md = [74, 148, 76, 255];
    let leaf_hi = [118, 190, 96, 255];

    r.build_shell(
        outline, plaster, plaster_hi, wood_top, wood_md, wood_dk, floor_a, floor_b, floor_g,
        crimson, cream,
    );

    // North Wall: chalkboard menu, sunlit arched cafe windows, framed botanical art & copper pots
    r.rect(10, 5, 28, 10, outline);
    r.rect(11, 6, 26, 8, [44, 38, 48, 255]); // slate chalkboard
    r.hline(14, 26, 8, cream);
    r.hline(14, 32, 10, gold);
    r.hline(14, 29, 12, rose);
    r.north_window(46, 22, [255, 250, 212, 255], [248, 228, 152, 255], wood_md, outline, [255, 240, 175, 36]);
    r.north_window(76, 22, [255, 250, 212, 255], [248, 228, 152, 255], wood_md, outline, [255, 240, 175, 36]);
    // Framed pastry painting & coffee bean shelves on north-east wall
    r.rect(108, 6, 16, 9, outline);
    r.rect(109, 7, 14, 7, wood_dk);
    r.hline(110, 122, 10, wood_top);
    for (i, x) in (110..122).step_by(3).enumerate() {
        r.rect(x, 8, 2, 2, if i % 2 == 0 { gold } else { cream });
        r.rect(x, 11, 2, 2, if i % 2 == 0 { rose } else { steel });
    }
    r.north_window(130, 18, [255, 250, 212, 255], [248, 228, 152, 255], wood_md, outline, [255, 240, 175, 36]);

    // NW Zone: Grand L-shaped Marble Espresso Bar & Glass Pastry Display Showcase (x: 8..82, y: 21..35)
    r.tint_rect(10, 35, 74, 4, [20, 12, 10, 65]);
    r.rect(8, 21, 74, 14, outline);
    r.rect(9, 22, 72, 6, cream); // cream marble countertop
    r.hline(9, 80, 22, [255, 252, 244, 255]);
    r.rect(9, 28, 72, 6, wood_md); // paneled oak front
    for x in (14..78).step_by(8) {
        r.rect(x, 29, 6, 4, wood_dk);
        r.stroke_rect(x, 29, 6, 4, wood_top);
    }
    // Gleaming 2-group Chrome Espresso Machine & Coffee Grinder
    r.rect(13, 18, 18, 9, outline);
    r.rect(14, 19, 16, 7, steel);
    r.hline(15, 28, 20, [224, 234, 244, 255]);
    r.rect(16, 22, 4, 3, [58, 42, 34, 255]);
    r.rect(22, 22, 4, 3, [58, 42, 34, 255]);
    r.set(18, 24, cream);
    r.set(24, 24, cream);
    r.set(28, 21, crimson);
    // Warm golden glass Pastry Showcase packed with croissants, fruit tarts & frosted cake!
    r.rect(38, 20, 38, 9, outline);
    r.rect(39, 21, 36, 7, [242, 236, 212, 255]);
    r.hline(39, 74, 24, steel);
    for (i, x) in (41..72).step_by(5).enumerate() {
        let col = [gold, rose, [214, 126, 52, 255], cream][i % 4];
        r.rect(x, 22, 3, 2, col);
        r.rect(x, 25, 3, 2, [rose, gold, cream, [186, 102, 44, 255]][i % 4]);
    }
    r.mark_rect(8, 20, 74, 15, CellState::Occupied);

    // Row of 5 plush crimson barstools in front of the espresso bar
    for sx in [14isize, 28, 42, 56, 70] {
        r.tint_rect(sx, 41, 6, 2, [15, 10, 8, 55]);
        r.rect(sx, 37, 6, 5, outline);
        r.rect(sx + 1, 38, 4, 3, crimson);
        r.hline(sx + 1, sx + 4, 38, rose);
        r.mark_rect(sx, 37, 6, 5, CellState::Occupied);
    }

    // NE Zone: Cozy Velvet Fireside Lounge Nook (x: 102..152, y: 21..46)
    r.woven_rug(104, 24, 46, 24, [152, 56, 52, 255], gold, cream, cream);
    // Plush velvet sofa along north side of lounge
    r.rect(112, 21, 30, 10, outline);
    r.rect(113, 22, 28, 4, crimson);
    r.rect(113, 26, 28, 4, [196, 68, 64, 255]);
    r.vline(122, 26, 29, outline);
    r.vline(132, 26, 29, outline);
    r.rect(112, 24, 3, 7, wood_dk);
    r.rect(139, 24, 3, 7, wood_dk);
    r.mark_rect(112, 21, 30, 10, CellState::Occupied);
    // Low oak coffee table with teapot & warm cups
    r.tint_rect(118, 41, 18, 3, [15, 10, 8, 55]);
    r.rect(117, 34, 18, 8, outline);
    r.rect(118, 35, 16, 6, wood_md);
    r.rect(120, 36, 12, 4, wood_top);
    r.rect(124, 37, 3, 2, cream);
    r.set(129, 38, gold);
    r.mark_rect(117, 34, 18, 8, CellState::Occupied);

    // Center Grand Woven Persian Cafe Rug (walkable Ground promenade!)
    r.woven_rug(54, 48, 52, 34, crimson, gold, cream, cream);
    r.rect(64, 56, 32, 18, crimson);
    r.stroke_rect(66, 58, 28, 14, gold);

    // 6 Spacious Round Bistro Tables around the dining hall (plenty of walking aisles!)
    for &(tx, ty) in &[
        (16isize, 50isize),
        (16, 72),
        (126, 54),
        (126, 74),
        (38, 72),
        (104, 74),
    ] {
        r.bistro_table(tx, ty, outline, wood_dk, wood_md, cream, rose);
    }

    // Lush Potted Indoor Fiddle-Leaf & Monstera Plants in corners & pillars
    for &(px, py) in &[(94isize, 24isize), (149, 24), (10, 88), (149, 88)] {
        r.potted_plant(px, py, outline, [186, 94, 58, 255], [218, 126, 84, 255], leaf_dk, leaf_md, leaf_hi);
    }

    r.finish()
}

// ============================================================================
// 2. GENERAL STORE — Grand Stardew Mercantile Emporium & Apothecary Isles
// ============================================================================
fn build_general_store_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [30, 26, 22, 255];
    let plaster = [234, 214, 174, 255];
    let plaster_hi = [246, 232, 198, 255];
    let oak_hi = [164, 114, 68, 255];
    let oak_md = [122, 80, 44, 255];
    let oak_dk = [76, 48, 26, 255];
    let floor_a = [218, 184, 134, 255];
    let floor_b = [208, 174, 124, 255];
    let floor_g = [176, 142, 94, 255];
    let emerald = [42, 114, 74, 255];
    let cream = [248, 240, 224, 255];
    let gold = [242, 194, 74, 255];
    let red = [216, 72, 58, 255];
    let blue = [74, 142, 202, 255];
    let herb = [86, 168, 82, 255];

    r.build_shell(
        outline, plaster, plaster_hi, oak_hi, oak_md, oak_dk, floor_a, floor_b, floor_g,
        emerald, gold,
    );

    // North Wall: Floor-to-ceiling apothecary & dry-goods shelves flanking twin sunlit windows!
    r.north_window(66, 28, [255, 250, 208, 255], [245, 226, 152, 255], oak_md, outline, [255, 242, 176, 34]);
    for &(sx, sw) in &[(6isize, 54isize), (100, 54)] {
        r.rect(sx, 5, sw, 14, outline);
        r.rect(sx + 1, 6, sw - 2, 12, oak_dk);
        r.hline(sx + 1, sx + sw - 2, 10, oak_hi);
        r.hline(sx + 1, sx + sw - 2, 14, oak_hi);
        for (i, x) in ((sx + 3)..(sx + sw - 4)).step_by(5).enumerate() {
            let c1 = [red, gold, blue, herb, cream][i % 5];
            let c2 = [blue, herb, cream, red, gold][i % 5];
            let c3 = [gold, cream, red, blue, herb][i % 5];
            r.rect(x, 7, 3, 3, c1);
            r.rect(x, 11, 3, 3, c2);
            r.rect(x, 15, 3, 2, c3);
        }
    }

    // West Zone: Grand L-Shaped Oak Checkout Counter with Brass Cash Register, Scale & Ledger
    r.tint_rect(8, 56, 28, 3, [18, 12, 10, 60]);
    r.rect(8, 24, 18, 33, outline);
    r.rect(9, 25, 16, 31, oak_md);
    r.rect(10, 26, 14, 29, oak_hi);
    // Horizontal counter return arm
    r.rect(8, 46, 28, 11, outline);
    r.rect(9, 47, 26, 9, oak_md);
    r.rect(10, 48, 24, 5, oak_hi);
    // Ornate brass cash register + open ledger + glowing brass lantern
    r.rect(13, 31, 9, 8, outline);
    r.rect(14, 32, 7, 6, gold);
    r.rect(15, 33, 5, 2, [255, 246, 188, 255]);
    r.rect(13, 42, 8, 5, cream);
    r.hline(14, 19, 44, outline);
    r.rect(26, 48, 5, 5, outline);
    r.rect(27, 49, 3, 3, [255, 238, 140, 255]);
    r.mark_rect(8, 24, 18, 33, CellState::Occupied);
    r.mark_rect(8, 46, 28, 11, CellState::Occupied);

    // Center Grand Braided Emerald & Gold Promenade Runner Rug (walkable Ground!)
    r.woven_rug(62, 24, 36, 60, emerald, cream, emerald, cream);
    r.stroke_rect(67, 29, 26, 50, gold);

    // Two Market Display Isles (left-center & right-center) with produce bins, fabrics & tools!
    let draw_display_island = |r: &mut RoomBuilder, x0: isize, y0: isize, items: [[u8; 4]; 4]| {
        r.tint_rect(x0 + 1, y0 + 13, 24, 3, [18, 12, 10, 60]);
        r.rect(x0, y0, 24, 14, outline);
        r.rect(x0 + 1, y0 + 1, 22, 10, oak_hi);
        r.rect(x0 + 1, y0 + 11, 22, 2, oak_dk);
        for (i, col) in items.iter().enumerate() {
            let ix = x0 + 2 + (i as isize % 2) * 10;
            let iy = y0 + 2 + (i as isize / 2) * 4;
            r.rect(ix, iy, 9, 3, outline);
            r.rect(ix + 1, iy + 1, 7, 2, *col);
        }
        r.mark_rect(x0, y0, 24, 14, CellState::Occupied);
    };
    draw_display_island(&mut r, 106, 26, [red, gold, herb, blue]);
    draw_display_island(&mut r, 106, 48, [cream, red, blue, gold]);
    draw_display_island(&mut r, 32, 66, [herb, gold, red, cream]);
    draw_display_island(&mut r, 106, 70, [blue, cream, gold, herb]);

    // East Supply Alcove: Stacked oak crates, grain sacks & cider barrels
    for &(bx, by, top_col) in &[
        (138isize, 26isize, red),
        (138, 38, herb),
        (138, 52, gold),
        (138, 66, cream),
        (10, 72, red),
        (10, 84, gold),
    ] {
        r.tint_rect(bx + 1, by + 10, 12, 2, [18, 12, 10, 55]);
        r.rect(bx, by, 12, 10, outline);
        r.rect(bx + 1, by + 1, 10, 8, [176, 122, 58, 255]);
        r.hline(bx + 1, bx + 10, by + 5, [110, 116, 126, 255]); // iron barrel hoop
        r.rect(bx + 2, by + 2, 8, 3, top_col);
        r.mark_rect(bx, by, 12, 10, CellState::Occupied);
    }

    r.potted_plant(144, 86, outline, oak_md, oak_hi, [38, 96, 52, 255], herb, [128, 204, 112, 255]);
    r.finish()
}

// ============================================================================
// 3. LIBRARY & ART STUDIO — Grand Conservatory Library & Sunlit Art Atelier
// ============================================================================
fn build_library_studio_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [26, 24, 38, 255];
    let plaster = [232, 224, 210, 255];
    let plaster_hi = [246, 240, 228, 255];
    let wal_hi = [126, 86, 56, 255];
    let wal_md = [92, 60, 38, 255];
    let wal_dk = [58, 36, 22, 255];
    let floor_a = [208, 166, 116, 255];
    let floor_b = [198, 156, 106, 255];
    let floor_g = [166, 124, 78, 255];
    let royal = [46, 78, 130, 255];
    let gold = [236, 198, 98, 255];
    let crimson = [204, 66, 66, 255];
    let teal = [56, 168, 156, 255];
    let canvas_wh = [248, 246, 238, 255];
    let sky = [154, 212, 255, 255];

    r.build_shell(
        outline, plaster, plaster_hi, wal_hi, wal_md, wal_dk, floor_a, floor_b, floor_g,
        royal, gold,
    );

    // North Wall: Grand central arched conservatory skylight windows + soaring mahogany bookcases!
    r.north_window(56, 22, [214, 240, 255, 255], sky, wal_md, outline, [188, 226, 255, 34]);
    r.north_window(82, 22, [214, 240, 255, 255], sky, wal_md, outline, [188, 226, 255, 34]);

    let draw_bookcase = |r: &mut RoomBuilder, x0: isize, y0: isize, w: isize, h: isize| {
        r.tint_rect(x0 + 1, y0 + h, w, 3, [16, 12, 20, 55]);
        r.rect(x0, y0, w, h, outline);
        r.rect(x0 + 1, y0 + 1, w - 2, h - 2, wal_dk);
        let rows = ((h - 2) / 4).max(1);
        for row in 0..rows {
            let sy = y0 + 1 + row * 4;
            r.hline(x0 + 1, x0 + w - 2, sy + 3, wal_hi);
            for (i, x) in ((x0 + 2)..(x0 + w - 2)).step_by(2).enumerate() {
                let bcol = [crimson, gold, teal, royal, [224, 122, 62, 255]][(i + row as usize) % 5];
                r.rect(x, sy, 2, 3, bcol);
                if (i + row as usize) % 4 == 0 {
                    r.set(x, sy, wal_dk); // varied book heights!
                }
            }
        }
        r.mark_rect(x0, y0, w, h, CellState::Occupied);
    };
    draw_bookcase(&mut r, 6, 4, 44, 15);
    draw_bookcase(&mut r, 110, 4, 44, 15);

    // West Wing (The Library): Double-sided reading stacks + plush reading armchairs & brass lamps
    draw_bookcase(&mut r, 6, 26, 12, 36);
    draw_bookcase(&mut r, 26, 28, 26, 10);
    // Grand Royal-Blue & Gold Persian Reading Carpet (center-west, walkable Ground!)
    r.woven_rug(24, 46, 54, 38, royal, gold, [38, 66, 112, 255], gold);
    r.stroke_rect(34, 54, 34, 22, gold);
    // Oak Library Reading Table with glowing green banker's lamp & open tome
    r.tint_rect(39, 71, 24, 3, [16, 12, 20, 60]);
    r.rect(38, 58, 24, 13, outline);
    r.rect(39, 59, 22, 11, wal_md);
    r.rect(40, 60, 20, 9, wal_hi);
    r.rect(43, 62, 7, 5, canvas_wh); // open illuminated book
    r.vline(46, 62, 66, outline);
    r.rect(53, 62, 5, 4, outline);
    r.rect(54, 63, 3, 2, [96, 212, 138, 255]); // emerald banker's lamp!
    r.mark_rect(38, 58, 24, 13, CellState::Occupied);
    // Plush crimson velvet reading armchairs
    for &(ax, ay) in &[(10isize, 70isize), (10, 82), (66, 60)] {
        r.rect(ax, ay, 10, 9, outline);
        r.rect(ax + 1, ay + 1, 8, 7, crimson);
        r.rect(ax + 2, ay + 3, 6, 4, [230, 94, 88, 255]);
        r.mark_rect(ax, ay, 10, 9, CellState::Occupied);
    }

    // East Wing (The Sunlit Art Atelier): 3 Easels with miniature paintings + grand Paint Drafting Table!
    r.woven_rug(96, 24, 54, 62, [218, 206, 186, 255], teal, [232, 222, 204, 255], gold);
    let draw_easel = |r: &mut RoomBuilder, x0: isize, y0: isize, accent: [u8; 4]| {
        r.tint_rect(x0 + 1, y0 + 14, 14, 3, [16, 12, 20, 55]);
        // Wooden easel legs
        r.vline(x0 + 3, y0 + 11, y0 + 15, wal_dk);
        r.vline(x0 + 12, y0 + 11, y0 + 15, wal_dk);
        // Framed painting canvas
        r.rect(x0, y0, 16, 12, outline);
        r.rect(x0 + 1, y0 + 1, 14, 10, canvas_wh);
        r.rect(x0 + 2, y0 + 2, 12, 4, sky);
        r.rect(x0 + 2, y0 + 6, 12, 4, [82, 158, 78, 255]);
        r.rect(x0 + 4, y0 + 4, 4, 3, accent);
        r.set(x0 + 11, y0 + 3, gold);
        r.mark_rect(x0, y0, 16, 15, CellState::Occupied);
    };
    draw_easel(&mut r, 102, 26, crimson);
    draw_easel(&mut r, 128, 26, gold);
    draw_easel(&mut r, 130, 48, teal);

    // Long Paint-Splattered Artist Drafting Table (x: 102..126, y: 52..76)
    r.tint_rect(103, 76, 22, 3, [16, 12, 20, 60]);
    r.rect(102, 52, 22, 24, outline);
    r.rect(103, 53, 20, 22, wal_hi);
    r.rect(105, 55, 11, 13, canvas_wh); // large sketch sheet
    r.hline(107, 114, 59, royal);
    r.hline(107, 112, 62, crimson);
    // Colorful paint jars & artist palette
    for (i, y) in (55..72).step_by(4).enumerate() {
        r.rect(118, y, 3, 3, [crimson, gold, teal, royal, [232, 126, 54, 255]][i % 5]);
    }
    r.mark_rect(102, 52, 22, 24, CellState::Occupied);

    // Indoor Conservatory Palms
    for &(px, py) in &[(84isize, 26isize), (146, 84), (10, 22)] {
        r.potted_plant(px, py, outline, wal_md, wal_hi, [40, 102, 58, 255], [70, 152, 84, 255], [116, 198, 112, 255]);
    }
    r.finish()
}

// ============================================================================
// 4. VILLAGE INN & TAVERN — Grand Hearth, Tap Bar, Banquet Hall & Guest Wing
// ============================================================================
fn build_village_inn_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [34, 22, 18, 255];
    let plaster = [234, 214, 180, 255];
    let plaster_hi = [246, 232, 204, 255];
    let oak_hi = [152, 98, 56, 255];
    let oak_md = [116, 72, 38, 255];
    let oak_dk = [70, 42, 22, 255];
    let floor_a = [204, 160, 108, 255];
    let floor_b = [194, 150, 98, 255];
    let floor_g = [160, 118, 72, 255];
    let stone_dk = [88, 92, 102, 255];
    let stone_hi = [138, 144, 156, 255];
    let fire_or = [238, 92, 34, 255];
    let fire_gd = [255, 220, 84, 255];
    let quilt_red = [184, 52, 52, 255];
    let quilt_blu = [52, 86, 140, 255];
    let quilt_grn = [54, 118, 72, 255];
    let pillow = [248, 246, 238, 255];

    r.build_shell(
        outline, plaster, plaster_hi, oak_hi, oak_md, oak_dk, floor_a, floor_b, floor_g,
        [168, 94, 42, 255], fire_gd,
    );

    // North-Center Monumental River-Stone Fireplace & Crackling Hearth (x: 60..100, y: 2..20)
    r.rect(60, 2, 40, 18, outline);
    r.rect(61, 3, 38, 16, stone_dk);
    for y in (4..17).step_by(3) {
        for x in (62..96).step_by(6) {
            r.rect(x + ((y / 3) % 2) * 2, y, 4, 2, stone_hi);
        }
    }
    // Timber fireplace mantel + glowing candles
    r.rect(58, 9, 44, 3, outline);
    r.hline(59, 100, 10, oak_hi);
    for cx in [65isize, 74, 86, 95] {
        r.rect(cx, 6, 2, 3, pillow);
        r.set(cx, 5, fire_gd);
    }
    // Glowing fire chamber + leaping flames + stone hearth apron + warm firelight spill!
    r.rect(70, 12, 20, 8, outline);
    r.rect(72, 13, 16, 7, fire_or);
    r.rect(75, 14, 10, 6, fire_gd);
    r.set(77, 13, fire_gd);
    r.set(82, 13, fire_gd);
    r.rect(64, 20, 32, 4, stone_hi);
    r.stroke_rect(64, 20, 32, 4, outline);
    r.tint_rect(58, 24, 44, 18, [255, 148, 48, 36]); // warm crackling hearth glow!
    r.mark_rect(60, 2, 40, 22, CellState::Occupied);

    // Plush Amber Hearth Rug right in front of the fire (walkable Ground!)
    r.woven_rug(62, 28, 36, 20, [168, 92, 38, 255], fire_gd, [196, 118, 48, 255], pillow);

    // North-West Windows & Tavern Wall Kegs
    r.north_window(16, 24, [255, 246, 194, 255], [244, 214, 132, 255], oak_md, outline, [255, 230, 152, 30]);
    r.north_window(118, 24, [255, 246, 194, 255], [244, 214, 132, 255], oak_md, outline, [255, 230, 152, 30]);

    // West Wing (Tavern Tap Bar & Oak Banquet Tables)
    r.tint_rect(10, 52, 34, 3, [18, 12, 10, 60]);
    r.rect(8, 22, 14, 30, outline);
    r.rect(9, 23, 12, 28, oak_md);
    r.rect(10, 24, 10, 26, oak_hi);
    // Brass ale taps & frothy mugs on tavern bar
    for my in [27isize, 34, 42] {
        r.rect(13, my, 4, 3, fire_gd);
        r.hline(13, 16, my, pillow);
    }
    r.mark_rect(8, 22, 14, 30, CellState::Occupied);
    // Wooden barstools along tavern bar
    for sy in [25isize, 33, 41, 48] {
        r.rect(24, sy, 5, 5, outline);
        r.rect(25, sy + 1, 3, 3, oak_hi);
        r.mark_rect(24, sy, 5, 5, CellState::Occupied);
    }
    // Two Grand Oak Banquet Tables with benches, honey pies & mugs
    for &(tx, ty) in &[(12isize, 62isize), (12, 80)] {
        r.tint_rect(tx + 1, ty + 10, 34, 3, [18, 12, 10, 60]);
        r.rect(tx + 4, ty - 3, 26, 3, oak_dk); // north bench
        r.rect(tx + 4, ty + 10, 26, 3, oak_dk); // south bench
        r.rect(tx, ty, 34, 10, outline);
        r.rect(tx + 1, ty + 1, 32, 8, oak_md);
        r.rect(tx + 2, ty + 2, 30, 6, oak_hi);
        r.rect(tx + 8, ty + 3, 5, 4, [230, 156, 62, 255]); // honey pie!
        r.rect(tx + 20, ty + 4, 3, 3, fire_gd);
        r.rect(tx + 25, ty + 3, 3, 3, pillow);
        r.mark_rect(tx, ty - 3, 34, 16, CellState::Occupied);
    }

    // East Wing (Cozy Guest Quarters: 3 Snug Quilted Beds + Bedside Lamps + Timber Dividers!)
    let draw_guest_bed = |r: &mut RoomBuilder, x0: isize, y0: isize, quilt: [u8; 4]| {
        // Woven bedside mat (walkable)
        r.rect(x0 - 12, y0 + 2, 10, 14, quilt);
        r.stroke_rect(x0 - 11, y0 + 3, 8, 12, fire_gd);
        // Nightstand + glowing bedside lamp
        r.rect(x0 - 9, y0 - 1, 7, 7, outline);
        r.rect(x0 - 8, y0, 5, 5, oak_md);
        r.rect(x0 - 7, y0 + 1, 3, 3, fire_gd);
        // Timber-frame bed with plump white pillows & stitched quilt
        r.tint_rect(x0 + 1, y0 + 18, 22, 3, [18, 12, 10, 60]);
        r.rect(x0, y0, 22, 18, outline);
        r.rect(x0 + 1, y0 + 1, 20, 16, oak_dk);
        r.rect(x0 + 2, y0 + 2, 18, 5, pillow); // twin plump pillows
        r.vline(x0 + 11, y0 + 2, y0 + 6, [212, 208, 198, 255]);
        r.rect(x0 + 2, y0 + 7, 18, 9, quilt);
        r.hline(x0 + 2, x0 + 19, y0 + 9, fire_gd);
        r.mark_rect(x0 - 9, y0 - 1, 31, 19, CellState::Occupied);
    };
    draw_guest_bed(&mut r, 130, 24, quilt_red);
    draw_guest_bed(&mut r, 130, 48, quilt_blu);
    draw_guest_bed(&mut r, 130, 72, quilt_grn);

    // Timber guest-wing partition posts
    for py in [44isize, 68] {
        r.rect(114, py, 40, 2, oak_dk);
        r.mark_rect(114, py, 40, 2, CellState::Occupied);
    }

    r.potted_plant(54, 86, outline, oak_md, oak_hi, [40, 96, 52, 255], [66, 144, 72, 255], [110, 192, 98, 255]);
    r.finish()
}

// ============================================================================
// 5. BOATWRIGHT & DOCK SHOP — Expansive Shipyard Drydock & Rigging Workshop
// ============================================================================
fn build_boatwright_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [22, 30, 44, 255];
    let wall_plaster = [206, 218, 228, 255];
    let wall_hi = [224, 234, 242, 255];
    let slate_hi = [98, 122, 148, 255];
    let slate_md = [68, 90, 116, 255];
    let slate_dk = [42, 58, 78, 255];
    let floor_a = [212, 188, 152, 255];
    let floor_b = [202, 178, 142, 255];
    let floor_g = [170, 146, 112, 255];
    let navy = [42, 78, 126, 255];
    let cedar_hi = [184, 128, 76, 255];
    let cedar_md = [146, 94, 52, 255];
    let cedar_dk = [92, 56, 30, 255];
    let rope = [234, 198, 102, 255];
    let buoy_red = [218, 66, 56, 255];
    let white = [246, 250, 254, 255];
    let sea = [74, 156, 206, 255];

    r.build_shell(
        outline, wall_plaster, wall_hi, slate_hi, slate_md, slate_dk, floor_a, floor_b, floor_g,
        navy, white,
    );

    // North Wall: Nautical ocean chart map, brass ship's wheel, twin harbor windows & mounted oars!
    r.rect(10, 5, 34, 11, outline);
    r.rect(11, 6, 32, 9, sea); // grand framed nautical chart
    r.rect(15, 8, 8, 5, rope);
    r.rect(28, 7, 10, 5, [118, 182, 104, 255]);
    r.hline(14, 38, 13, white);
    r.north_window(52, 20, [196, 236, 255, 255], [134, 204, 246, 255], white, outline, [176, 224, 255, 32]);
    // Brass Ship's Wheel mounted proudly center-north!
    r.circle(80.0, 10.5, 5.2, 5.0, outline);
    r.circle(80.0, 10.5, 4.0, 3.8, rope);
    r.circle(80.0, 10.5, 2.0, 1.8, wall_plaster);
    r.hline(75, 85, 10, cedar_dk);
    r.vline(80, 5, 16, cedar_dk);
    r.north_window(88, 20, [196, 236, 255, 255], [134, 204, 246, 255], white, outline, [176, 224, 255, 32]);
    // Mounted carved cedar oars + harbor lantern on north-east wall
    r.rect(116, 7, 34, 7, outline);
    r.rect(117, 8, 32, 5, slate_dk);
    r.hline(119, 146, 9, cedar_hi);
    r.hline(119, 146, 11, rope);

    // West Half: Dramatic Full-Length Clinker-Planked Wooden Sailing Sloop on Timber Sawhorses!
    r.tint_rect(14, 52, 66, 5, [18, 20, 28, 65]);
    // Heavy sawhorse supports
    for sx in [22isize, 58] {
        r.rect(sx, 24, 6, 30, cedar_dk);
    }
    // Curved wooden sailboat hull (x: 12..82, y: 26..52)
    r.circle(44.0, 39.0, 32.0, 13.5, outline);
    r.circle(44.0, 39.0, 30.0, 11.8, cedar_md);
    r.circle(44.0, 39.0, 27.5, 9.6, cedar_hi);
    r.circle(43.0, 39.0, 23.0, 7.2, cedar_dk); // hollow hull interior
    // Transverse curved boat ribs & wooden thwarts inside hull!
    for rx in [26isize, 34, 42, 50, 58] {
        r.rect(rx, 32, 3, 14, cedar_hi);
        r.vline(rx, 32, 45, outline);
    }
    // Squared transom stern on left, sharp tapered bowsprit on right
    r.rect(10, 31, 6, 16, outline);
    r.rect(11, 32, 4, 14, cedar_md);
    r.rect(74, 37, 10, 4, outline);
    r.hline(75, 83, 38, cedar_hi);
    r.hline(75, 83, 39, rope);
    r.mark_rect(10, 25, 74, 28, CellState::Occupied);

    // Folded cream canvas sails & coiled golden hemp ropes on south-west floor
    r.rect(12, 62, 26, 14, outline);
    r.rect(13, 63, 24, 12, white);
    r.hline(13, 36, 67, [218, 224, 232, 255]);
    r.hline(13, 36, 71, [218, 224, 232, 255]);
    r.mark_rect(12, 62, 26, 14, CellState::Occupied);
    // Twin coiled hemp ropes & mounted red/white lifebuoy ring
    for &(rx, ry) in &[(48isize, 68isize), (48, 82)] {
        r.circle(rx as f32, ry as f32, 6.2, 5.4, outline);
        r.circle(rx as f32, ry as f32, 4.8, 4.2, rope);
        r.circle(rx as f32, ry as f32, 2.0, 1.8, cedar_dk);
        r.mark_rect(rx - 6, ry - 5, 13, 11, CellState::Occupied);
    }
    r.circle(20.0, 84.0, 6.0, 5.8, outline);
    r.circle(20.0, 84.0, 4.8, 4.6, white);
    r.rect(18, 79, 4, 3, buoy_red);
    r.rect(18, 86, 4, 3, buoy_red);
    r.rect(15, 82, 3, 4, buoy_red);
    r.rect(22, 82, 3, 4, buoy_red);
    r.circle(20.0, 84.0, 2.0, 2.0, floor_a);
    r.mark_rect(14, 78, 12, 12, CellState::Occupied);

    // East Half: Long Joinery Workbench + Cured Cedar Timber Racks + Tar Barrels!
    r.tint_rect(104, 39, 46, 3, [18, 20, 28, 60]);
    r.rect(104, 22, 46, 17, outline);
    r.rect(105, 23, 44, 15, cedar_md);
    r.rect(106, 24, 42, 11, cedar_hi);
    // Steel handsaw, wooden mallet, compass blueprints & warm brass lantern on workbench
    r.rect(110, 26, 12, 6, sea);
    r.hline(112, 120, 28, white);
    r.hline(112, 118, 30, white);
    r.rect(126, 26, 8, 3, [176, 188, 202, 255]); // saw blade
    r.rect(134, 26, 3, 4, cedar_dk);
    r.rect(141, 26, 5, 5, outline);
    r.rect(142, 27, 3, 3, [255, 234, 134, 255]); // brass lamp
    r.mark_rect(104, 22, 46, 17, CellState::Occupied);

    // Stacked Cured Cedar Plank Rack on far east wall (x: 118..150, y: 50..74)
    r.tint_rect(119, 74, 32, 3, [18, 20, 28, 60]);
    r.rect(118, 50, 32, 24, outline);
    r.rect(119, 51, 30, 22, cedar_md);
    for y in (53..71).step_by(3) {
        r.hline(120, 147, y, cedar_hi);
        r.hline(120, 147, y + 1, cedar_dk);
    }
    r.mark_rect(118, 50, 32, 24, CellState::Occupied);

    // Nautical navy workshop runner mat (walkable Ground!)
    r.woven_rug(78, 58, 30, 24, navy, white, [52, 92, 144, 255], rope);
    r.finish()
}

/// Renders the high-resolution 160x100 widescreen interior (RGBA pixels + exact Ground/Occupied PlaneGrid)
/// for all 16 Classic Village buildings (plus legacy Boatwright Shop). Returns `None` for non-village custom structures.
pub fn render_village_interior(
    building_name: &str,
) -> Option<(usize, usize, Vec<[u8; 4]>, PlaneGrid)> {
    let lower = building_name.trim().to_ascii_lowercase();
    if lower.contains("cafe") || lower.contains("bakery") || lower.contains("coffee") {
        Some(build_cafe_room())
    } else if lower.contains("general store") || lower == "store" || lower == "shop" {
        Some(build_general_store_room())
    } else if lower.contains("library") || lower.contains("studio") {
        Some(build_library_studio_room())
    } else if lower.contains("village inn")
        || lower.contains("victorian inn")
        || lower.contains("tavern")
        || lower == "inn"
    {
        Some(build_village_inn_room())
    } else if lower.contains("loggers bar") || lower.contains("bar") {
        Some(rooms_extra::build_loggers_bar_room())
    } else if lower.contains("antique") {
        Some(rooms_extra::build_antique_shop_room())
    } else if lower.contains("car dealership") || lower.contains("dealership") {
        Some(rooms_extra::build_car_dealership_room())
    } else if lower.contains("water tower") {
        Some(rooms_extra::build_water_tower_room())
    } else if lower.contains("school") {
        Some(rooms_extra::build_school_room())
    } else if lower.contains("church") {
        Some(rooms_extra::build_church_room())
    } else if lower.contains("town park") || lower.contains("park") {
        Some(rooms_extra::build_town_park_room())
    } else if lower.contains("baseball") {
        Some(rooms_extra::build_baseball_field_room())
    } else if lower.contains("craftsman") {
        Some(rooms_extra::build_craftsman_house_room())
    } else if lower.contains("yellow cottage") || lower.contains("cottage") {
        Some(rooms_extra::build_yellow_cottage_room())
    } else if lower.contains("ranch") {
        Some(rooms_extra::build_ranch_house_room())
    } else if lower.contains("trailer") {
        Some(rooms_extra::build_old_trailer_room())
    } else if lower.contains("boatwright") || lower.contains("dock") {
        Some(build_boatwright_room())
    } else {
        None
    }
}

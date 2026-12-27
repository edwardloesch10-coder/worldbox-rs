//! High-resolution (`80x50` tiles at `16 px/tile` = `1280x800` RGBA) multi-room interior
//! canvas and 3/4-perspective Stardew/RPG architectural builder.
//!
//! When `render_pixels == false`, zero RGBA memory is allocated and only the compact
//! `80x50` (`4,000`-cell) `PlaneGrid` is populated for cached server collision & pathfinding.

use crate::world::{CellState, PlaneGrid};

pub const INTERIOR_TILES_W: usize = 80;
pub const INTERIOR_TILES_H: usize = 50;
pub const INTERIOR_PX_PER_TILE: usize = 16;
pub const INTERIOR_W: usize = INTERIOR_TILES_W * INTERIOR_PX_PER_TILE; // 1280
pub const INTERIOR_H: usize = INTERIOR_TILES_H * INTERIOR_PX_PER_TILE; // 800

#[inline]
pub(super) fn tile_hash(x: usize, y: usize) -> usize {
    let mut h = x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^ (h >> 16)
}

#[inline]
pub(super) fn shade(c: [u8; 4], delta: i16) -> [u8; 4] {
    [
        (c[0] as i16 + delta).clamp(0, 255) as u8,
        (c[1] as i16 + delta).clamp(0, 255) as u8,
        (c[2] as i16 + delta).clamp(0, 255) as u8,
        c[3],
    ]
}

#[inline]
pub(super) fn blend(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    let inv = 1.0 - t;
    [
        (a[0] as f32 * inv + b[0] as f32 * t) as u8,
        (a[1] as f32 * inv + b[1] as f32 * t) as u8,
        (a[2] as f32 * inv + b[2] as f32 * t) as u8,
        255,
    ]
}

#[derive(Clone, Copy)]
pub(super) struct RoomPalette {
    pub outline: [u8; 4],
    pub wall_top: [u8; 4],
    pub plaster: [u8; 4],
    pub plaster_hi: [u8; 4],
    pub wainscot_top: [u8; 4],
    pub wainscot_mid: [u8; 4],
    pub wainscot_dk: [u8; 4],
    pub trim: [u8; 4],
    pub mat_main: [u8; 4],
    pub mat_trim: [u8; 4],
}

#[derive(Clone, Copy)]
pub(super) enum FloorStyle {
    Hardwood {
        a: [u8; 4],
        b: [u8; 4],
        grain: [u8; 4],
    },
    CheckeredTile {
        a: [u8; 4],
        b: [u8; 4],
        grout: [u8; 4],
    },
    StoneTile {
        base: [u8; 4],
        hi: [u8; 4],
        lo: [u8; 4],
        grout: [u8; 4],
    },
    Carpet {
        main: [u8; 4],
        pattern: [u8; 4],
        accent: [u8; 4],
    },
    Terrazzo {
        base: [u8; 4],
        speck_a: [u8; 4],
        speck_b: [u8; 4],
    },
    Turf {
        a: [u8; 4],
        b: [u8; 4],
        stripe: [u8; 4],
    },
    InfieldDirt {
        base: [u8; 4],
        pebble: [u8; 4],
    },
    DeckPlanks {
        a: [u8; 4],
        b: [u8; 4],
        seam: [u8; 4],
    },
}

pub(super) struct HiResRoom {
    pub px: Vec<[u8; 4]>,
    pub cells: Vec<CellState>,
    pub render_pixels: bool,
    /// Where the slot machines stand, for their lights to flash.
    pub slots: Vec<(isize, isize)>,
}

impl HiResRoom {
    pub fn new(render_pixels: bool) -> Self {
        Self {
            px: if render_pixels {
                vec![[0, 0, 0, 255]; INTERIOR_W * INTERIOR_H]
            } else {
                Vec::new()
            },
            cells: vec![CellState::Occupied; INTERIOR_TILES_W * INTERIOR_TILES_H],
            render_pixels,
            slots: Vec::new(),
        }
    }

    #[inline]
    pub fn set_px(&mut self, x: isize, y: isize, col: [u8; 4]) {
        if !self.render_pixels {
            return;
        }
        if x >= 0 && y >= 0 && (x as usize) < INTERIOR_W && (y as usize) < INTERIOR_H {
            self.px[y as usize * INTERIOR_W + x as usize] = col;
        }
    }

    pub fn rect_px(&mut self, x0: isize, y0: isize, w: isize, h: isize, col: [u8; 4]) {
        if !self.render_pixels || w <= 0 || h <= 0 {
            return;
        }
        let xa = x0.max(0) as usize;
        let xb = (x0 + w).min(INTERIOR_W as isize).max(0) as usize;
        let ya = y0.max(0) as usize;
        let yb = (y0 + h).min(INTERIOR_H as isize).max(0) as usize;
        for y in ya..yb {
            let row = y * INTERIOR_W;
            for x in xa..xb {
                self.px[row + x] = col;
            }
        }
    }

    pub fn hline_px(&mut self, x0: isize, x1: isize, y: isize, col: [u8; 4]) {
        if !self.render_pixels || y < 0 || y >= INTERIOR_H as isize {
            return;
        }
        let xa = x0.min(x1).max(0) as usize;
        let xb = x0.max(x1).min(INTERIOR_W as isize - 1);
        if xb < 0 {
            return;
        }
        let row = y as usize * INTERIOR_W;
        for x in xa..=(xb as usize) {
            self.px[row + x] = col;
        }
    }

    pub fn vline_px(&mut self, x: isize, y0: isize, y1: isize, col: [u8; 4]) {
        if !self.render_pixels || x < 0 || x >= INTERIOR_W as isize {
            return;
        }
        let ya = y0.min(y1).max(0) as usize;
        let yb = y0.max(y1).min(INTERIOR_H as isize - 1);
        if yb < 0 {
            return;
        }
        let ux = x as usize;
        for y in ya..=(yb as usize) {
            self.px[y * INTERIOR_W + ux] = col;
        }
    }

    pub fn stroke_rect_px(&mut self, x0: isize, y0: isize, w: isize, h: isize, col: [u8; 4]) {
        if !self.render_pixels || w <= 0 || h <= 0 {
            return;
        }
        self.hline_px(x0, x0 + w - 1, y0, col);
        self.hline_px(x0, x0 + w - 1, y0 + h - 1, col);
        self.vline_px(x0, y0, y0 + h - 1, col);
        self.vline_px(x0 + w - 1, y0, y0 + h - 1, col);
    }

    pub fn tint_rect_px(&mut self, x0: isize, y0: isize, w: isize, h: isize, rgba: [u8; 4]) {
        if !self.render_pixels || w <= 0 || h <= 0 || rgba[3] == 0 {
            return;
        }
        let a = rgba[3] as u32;
        let inv = 255 - a;
        let xa = x0.max(0) as usize;
        let xb = (x0 + w).min(INTERIOR_W as isize).max(0) as usize;
        let ya = y0.max(0) as usize;
        let yb = (y0 + h).min(INTERIOR_H as isize).max(0) as usize;
        for y in ya..yb {
            let row = y * INTERIOR_W;
            for x in xa..xb {
                let dst = self.px[row + x];
                self.px[row + x] = [
                    ((rgba[0] as u32 * a + dst[0] as u32 * inv) / 255) as u8,
                    ((rgba[1] as u32 * a + dst[1] as u32 * inv) / 255) as u8,
                    ((rgba[2] as u32 * a + dst[2] as u32 * inv) / 255) as u8,
                    255,
                ];
            }
        }
    }

    pub fn ellipse_px(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, col: [u8; 4]) {
        if !self.render_pixels || rx <= 0.0 || ry <= 0.0 {
            return;
        }
        let x0 = (cx - rx - 1.0).floor() as isize;
        let x1 = (cx + rx + 1.0).ceil() as isize;
        let y0 = (cy - ry - 1.0).floor() as isize;
        let y1 = (cy + ry + 1.0).ceil() as isize;
        for y in y0..=y1 {
            let dy = (y as f32 - cy) / ry;
            let dy2 = dy * dy;
            if dy2 > 1.0 {
                continue;
            }
            for x in x0..=x1 {
                let dx = (x as f32 - cx) / rx;
                if dx * dx + dy2 <= 1.0 {
                    self.set_px(x, y, col);
                }
            }
        }
    }

    pub fn round_rect_px(&mut self, x0: isize, y0: isize, w: isize, h: isize, r: isize, col: [u8; 4]) {
        if !self.render_pixels || w <= 0 || h <= 0 {
            return;
        }
        let rr = r.max(0).min(w / 2).min(h / 2);
        self.rect_px(x0 + rr, y0, w - rr * 2, h, col);
        self.rect_px(x0, y0 + rr, w, h - rr * 2, col);
        let rf = rr as f32;
        if rr > 0 {
            self.ellipse_px((x0 + rr) as f32, (y0 + rr) as f32, rf, rf, col);
            self.ellipse_px((x0 + w - rr - 1) as f32, (y0 + rr) as f32, rf, rf, col);
            self.ellipse_px((x0 + rr) as f32, (y0 + h - rr - 1) as f32, rf, rf, col);
            self.ellipse_px((x0 + w - rr - 1) as f32, (y0 + h - rr - 1) as f32, rf, rf, col);
        }
    }

    #[inline]
    pub fn set_tile(&mut self, tx: isize, ty: isize, st: CellState) {
        if tx >= 0 && ty >= 0 && (tx as usize) < INTERIOR_TILES_W && (ty as usize) < INTERIOR_TILES_H
        {
            self.cells[ty as usize * INTERIOR_TILES_W + tx as usize] = st;
        }
    }

    pub fn mark_tiles(&mut self, tx: isize, ty: isize, tw: isize, th: isize, st: CellState) {
        for y in ty..(ty + th) {
            for x in tx..(tx + tw) {
                self.set_tile(x, y, st);
            }
        }
    }

    /// Fills tile rectangle `[tx..tx+tw, ty..ty+th]` with a crisp 16x16 procedural floor texture
    /// AND marks every tile in the rectangle `CellState::Ground`.
    pub fn fill_floor(&mut self, tx: isize, ty: isize, tw: isize, th: isize, style: FloorStyle) {
        self.mark_tiles(tx, ty, tw, th, CellState::Ground);
        if !self.render_pixels || tw <= 0 || th <= 0 {
            return;
        }
        let x0 = (tx * INTERIOR_PX_PER_TILE as isize).max(0) as usize;
        let y0 = (ty * INTERIOR_PX_PER_TILE as isize).max(0) as usize;
        let x1 = ((tx + tw) * INTERIOR_PX_PER_TILE as isize)
            .min(INTERIOR_W as isize)
            .max(0) as usize;
        let y1 = ((ty + th) * INTERIOR_PX_PER_TILE as isize)
            .min(INTERIOR_H as isize)
            .max(0) as usize;

        for py in y0..y1 {
            let row = py * INTERIOR_W;
            let ty_i = py / INTERIOR_PX_PER_TILE;
            let sy = py % INTERIOR_PX_PER_TILE;
            for px in x0..x1 {
                let tx_i = px / INTERIOR_PX_PER_TILE;
                let sx = px % INTERIOR_PX_PER_TILE;
                let h = tile_hash(px, py);
                let col = match style {
                    FloorStyle::Hardwood { a, b, grain } => {
                        let plank_row = py / 8;
                        let local_y = py % 8;
                        let stagger = (plank_row % 3) * 11;
                        let is_h_seam = local_y == 0;
                        let is_v_seam = (px + stagger) % 32 == 0;
                        if is_h_seam || is_v_seam {
                            grain
                        } else if local_y == 1 {
                            shade(if (plank_row + (px + stagger) / 32) % 2 == 0 { a } else { b }, 8)
                        } else {
                            let base = if (plank_row + (px + stagger) / 32) % 2 == 0 {
                                a
                            } else {
                                b
                            };
                            let n = ((h & 3) as i16 - 1) * 3;
                            let knot = local_y == 4 && (px + stagger + plank_row * 7) % 47 == 0;
                            if knot {
                                grain
                            } else if local_y == 3 && (h & 7) == 0 {
                                shade(base, -6)
                            } else {
                                shade(base, n)
                            }
                        }
                    }
                    FloorStyle::CheckeredTile { a, b, grout } => {
                        let lx = px % 16;
                        let ly = py % 16;
                        if lx == 0 || ly == 0 {
                            grout
                        } else {
                            let cell_even = ((px / 16) + (py / 16)) % 2 == 0;
                            let base = if cell_even { a } else { b };
                            if lx == 1 || ly == 1 {
                                shade(base, 10)
                            } else if lx == 15 || ly == 15 {
                                shade(base, -10)
                            } else if lx == 3 && ly == 3 {
                                shade(base, 14)
                            } else {
                                shade(base, ((h & 3) as i16 - 1) * 2)
                            }
                        }
                    }
                    FloorStyle::StoneTile { base, hi, lo, grout } => {
                        let st_row = py / 16;
                        let stagger = if st_row % 2 == 0 { 0 } else { 8 };
                        let lx = (px + stagger) % 16;
                        let ly = py % 16;
                        let th_cell = tile_hash((px + stagger) / 16, st_row);
                        if lx == 0 || ly == 0 {
                            grout
                        } else {
                            let mut c = match th_cell % 3 {
                                0 => base,
                                1 => shade(base, 7),
                                _ => shade(base, -6),
                            };
                            if ly == 1 || lx == 1 {
                                c = blend(c, hi, 0.45);
                            } else if ly == 15 || lx == 15 {
                                c = blend(c, lo, 0.45);
                            } else if (h & 15) == 0 {
                                c = shade(c, -9);
                            } else if (h & 31) == 1 {
                                c = shade(c, 9);
                            }
                            c
                        }
                    }
                    FloorStyle::Carpet {
                        main,
                        pattern,
                        accent,
                    } => {
                        let mx = px % 16;
                        let my = py % 16;
                        let d = ((mx as isize - 8).abs() + (my as isize - 8).abs()) as usize;
                        let grain = ((h & 3) as i16 - 1) * 3;
                        let c = if d == 0 || d == 1 {
                            accent
                        } else if d == 6 || d == 7 {
                            pattern
                        } else if (mx + my) % 4 == 0 && (mx ^ my) & 2 != 0 {
                            shade(main, 6)
                        } else {
                            main
                        };
                        shade(c, grain)
                    }
                    FloorStyle::Terrazzo {
                        base,
                        speck_a,
                        speck_b,
                    } => {
                        let lx = px % 32;
                        let ly = py % 32;
                        if lx == 0 || ly == 0 {
                            shade(base, -18)
                        } else if (h % 29) == 0 {
                            speck_a
                        } else if (h % 37) == 0 {
                            speck_b
                        } else if lx == 1 || ly == 1 {
                            shade(base, 7)
                        } else {
                            shade(base, ((h & 3) as i16 - 1) * 2)
                        }
                    }
                    FloorStyle::Turf { a, b, stripe } => {
                        let mow = if (tx_i / 2) % 2 == 0 { a } else { b };
                        let n = ((h & 7) as i16 - 3) * 3;
                        let mut c = shade(mow, n);
                        if sy % 5 == 2 && (sx + tx_i * 3) % 7 == 0 {
                            c = shade(mow, 16);
                        } else if sy % 6 == 4 && (sx + ty_i * 5) % 9 == 0 {
                            c = shade(stripe, -10);
                        } else if tile_hash(tx_i, ty_i) % 11 == 0 && sx == 7 && sy == 8 {
                            c = [250, 232, 118, 255];
                        } else if tile_hash(tx_i, ty_i) % 13 == 0 && sx == 10 && sy == 5 {
                            c = [248, 246, 252, 255];
                        }
                        c
                    }
                    FloorStyle::InfieldDirt { base, pebble } => {
                        let n = ((h & 7) as i16 - 3) * 3;
                        if (h % 23) == 0 {
                            pebble
                        } else if (h % 31) == 0 {
                            shade(base, -14)
                        } else {
                            shade(base, n)
                        }
                    }
                    FloorStyle::DeckPlanks { a, b, seam } => {
                        let plank = px / 8;
                        let lx = px % 8;
                        if lx == 0 || (py + (plank % 2) * 16) % 32 == 0 {
                            seam
                        } else {
                            let base = if plank % 2 == 0 { a } else { b };
                            let nail = (lx == 2 || lx == 6) && (py + (plank % 2) * 16) % 32 == 2;
                            if nail {
                                shade(seam, -16)
                            } else if lx == 1 {
                                shade(base, 8)
                            } else {
                                shade(base, ((h & 3) as i16 - 1) * 3)
                            }
                        }
                    }
                };
                self.px[row + px] = col;
            }
        }
    }

    /// Paints a lush 3/4-perspective outer building shell:
    /// - Thick dark timber side walls (`tx=0`, `tx=79`), bottom wall (`ty=49`)
    /// - Tall 2-tile (`32 px`) north interior wall (`ty=0..2`) with plaster, crown molding & wainscoting
    /// - Default floor across `tx=1..79, ty=2..49`
    /// - Grand 6-tile-wide south entrance doorway at `tx=37..43, ty=48..50` + welcome mat
    pub fn build_shell(&mut self, pal: &RoomPalette, default_floor: FloorStyle) {
        // Fill outer frame
        self.rect_px(0, 0, INTERIOR_W as isize, INTERIOR_H as isize, pal.outline);
        // Subtle bevel trim around exterior rim
        self.stroke_rect_px(2, 2, INTERIOR_W as isize - 4, INTERIOR_H as isize - 4, pal.wainscot_dk);
        self.stroke_rect_px(6, 6, INTERIOR_W as isize - 12, INTERIOR_H as isize - 12, pal.wainscot_mid);
        self.stroke_rect_px(12, 12, INTERIOR_W as isize - 24, INTERIOR_H as isize - 24, pal.outline);

        // Tall 3/4-perspective north wall (y: 0..32 px = tiles ty=0..2)
        self.rect_px(16, 0, (INTERIOR_TILES_W - 2) as isize * 16, 4, pal.wall_top);
        self.rect_px(16, 4, (INTERIOR_TILES_W - 2) as isize * 16, 14, pal.plaster);
        self.hline_px(16, INTERIOR_W as isize - 17, 4, pal.plaster_hi);
        self.hline_px(16, INTERIOR_W as isize - 17, 17, pal.wainscot_top);
        self.hline_px(16, INTERIOR_W as isize - 17, 18, pal.trim);
        self.rect_px(16, 19, (INTERIOR_TILES_W - 2) as isize * 16, 11, pal.wainscot_mid);
        for x in (20..INTERIOR_W as isize - 20).step_by(16) {
            self.vline_px(x, 19, 29, pal.wainscot_dk);
            self.rect_px(x + 2, 21, 12, 7, shade(pal.wainscot_mid, 6));
            self.stroke_rect_px(x + 2, 21, 12, 7, pal.wainscot_dk);
        }
        self.hline_px(16, INTERIOR_W as isize - 17, 30, pal.wainscot_dk);
        self.hline_px(16, INTERIOR_W as isize - 17, 31, pal.outline);

        // Fill default floor interior (Ground)
        self.fill_floor(1, 2, 78, 47, default_floor);
        // Subtle AO wall shadows along outer edges
        self.tint_rect_px(16, 32, 78 * 16, 6, [18, 12, 10, 48]);
        self.tint_rect_px(16, 32, 5, 47 * 16, [18, 12, 10, 32]);
        self.tint_rect_px(79 * 16 - 5, 32, 5, 47 * 16, [18, 12, 10, 26]);

        // Grand bottom-center entrance doorway (tx=37..43, ty=48..50)
        self.fill_floor(37, 48, 6, 2, default_floor);
        self.rect_px(37 * 16 - 4, 48 * 16, 4, 32, pal.outline);
        self.rect_px(43 * 16, 48 * 16, 4, 32, pal.outline);
        self.rect_px(37 * 16 - 2, 48 * 16 + 2, 2, 28, pal.trim);
        self.rect_px(43 * 16, 48 * 16 + 2, 2, 28, pal.trim);
        self.hline_px(37 * 16, 43 * 16 - 1, INTERIOR_H as isize - 3, pal.wainscot_top);
        self.hline_px(37 * 16, 43 * 16 - 1, INTERIOR_H as isize - 2, pal.wainscot_dk);

        // Plush welcome mat (tx=37..43, ty=46..48 — Ground)
        let mx = 37 * 16 + 4;
        let my = 46 * 16 + 2;
        let mw = 6 * 16 - 8;
        let mh = 2 * 16 - 4;
        self.tint_rect_px(mx + 2, my + 2, mw, mh, [16, 10, 8, 46]);
        self.rect_px(mx, my, mw, mh, pal.outline);
        self.rect_px(mx + 2, my + 2, mw - 4, mh - 4, pal.mat_main);
        self.stroke_rect_px(mx + 5, my + 5, mw - 10, mh - 10, pal.mat_trim);
        self.stroke_rect_px(mx + 8, my + 8, mw - 16, mh - 16, shade(pal.mat_main, 16));
    }

    /// Draws a 2-tile-tall (`ty..ty+2`, `32 px`) horizontal interior partition wall with
    /// plaster face, wainscoting panels, baseboard, and soft floor shadow; marks `Occupied`.
    pub fn draw_h_partition(&mut self, tx0: isize, tx1: isize, ty: isize, pal: &RoomPalette) {
        let w_tiles = tx1 - tx0;
        if w_tiles <= 0 {
            return;
        }
        self.mark_tiles(tx0, ty, w_tiles, 2, CellState::Occupied);
        if !self.render_pixels {
            return;
        }
        let x0 = tx0 * 16;
        let y0 = ty * 16;
        let pw = w_tiles * 16;
        // Soft drop shadow cast south onto the floor
        self.tint_rect_px(x0, y0 + 32, pw, 6, [18, 12, 10, 52]);
        // Top cap + trim
        self.rect_px(x0, y0, pw, 32, pal.outline);
        self.rect_px(x0, y0 + 1, pw, 4, pal.wall_top);
        self.hline_px(x0, x0 + pw - 1, y0 + 2, shade(pal.wall_top, 16));
        // Upper plaster strip
        self.rect_px(x0, y0 + 5, pw, 12, pal.plaster);
        self.hline_px(x0, x0 + pw - 1, y0 + 5, pal.plaster_hi);
        // Chair rail
        self.hline_px(x0, x0 + pw - 1, y0 + 17, pal.wainscot_top);
        self.hline_px(x0, x0 + pw - 1, y0 + 18, pal.trim);
        // Lower wainscoting panels
        self.rect_px(x0, y0 + 19, pw, 11, pal.wainscot_mid);
        for x in (x0 + 4..x0 + pw - 12).step_by(16) {
            self.rect_px(x, y0 + 21, 12, 7, shade(pal.wainscot_mid, 6));
            self.stroke_rect_px(x, y0 + 21, 12, 7, pal.wainscot_dk);
        }
        self.hline_px(x0, x0 + pw - 1, y0 + 30, pal.wainscot_dk);
        self.hline_px(x0, x0 + pw - 1, y0 + 31, pal.outline);
    }

    /// Draws a 1-tile-wide (`16 px`) vertical interior partition wall from `ty0` to `ty1`; marks `Occupied`.
    pub fn draw_v_partition(&mut self, tx: isize, ty0: isize, ty1: isize, pal: &RoomPalette) {
        let h_tiles = ty1 - ty0;
        if h_tiles <= 0 {
            return;
        }
        self.mark_tiles(tx, ty0, 1, h_tiles, CellState::Occupied);
        if !self.render_pixels {
            return;
        }
        let x0 = tx * 16;
        let y0 = ty0 * 16;
        let ph = h_tiles * 16;
        // Soft shadow cast right onto floor
        self.tint_rect_px(x0 + 16, y0 + 2, 5, ph, [18, 12, 10, 44]);
        self.rect_px(x0, y0, 16, ph, pal.outline);
        self.rect_px(x0 + 2, y0, 12, ph, pal.wall_top);
        self.rect_px(x0 + 4, y0, 8, ph, pal.wainscot_mid);
        self.vline_px(x0 + 4, y0, y0 + ph - 1, pal.wainscot_top);
        self.vline_px(x0 + 11, y0, y0 + ph - 1, pal.wainscot_dk);
        // Cross braces every 2 tiles for architectural crispness
        for y in (y0 + 16..y0 + ph - 8).step_by(32) {
            self.hline_px(x0 + 2, x0 + 13, y, pal.wainscot_dk);
        }
    }

    /// Opens a wide walkable archway through a horizontal partition wall at `(tx..tx+width, ty..ty+2)`.
    pub fn carve_h_doorway(
        &mut self,
        tx: isize,
        ty: isize,
        width_tiles: isize,
        floor: FloorStyle,
        pal: &RoomPalette,
    ) {
        self.fill_floor(tx, ty, width_tiles, 2, floor);
        if !self.render_pixels {
            return;
        }
        let x0 = tx * 16;
        let x1 = (tx + width_tiles) * 16;
        let y0 = ty * 16;
        // Brass threshold strip + timber side jambs
        self.rect_px(x0, y0 + 14, x1 - x0, 4, shade(pal.trim, -12));
        self.hline_px(x0, x1 - 1, y0 + 15, shade(pal.trim, 16));
        self.rect_px(x0 - 3, y0, 4, 32, pal.outline);
        self.rect_px(x0 - 1, y0 + 1, 2, 30, pal.wainscot_top);
        self.rect_px(x1 - 1, y0, 4, 32, pal.outline);
        self.rect_px(x1 - 1, y0 + 1, 2, 30, pal.wainscot_top);
    }

    /// Opens a wide walkable archway through a vertical partition wall at `(tx, ty..ty+height)`.
    pub fn carve_v_doorway(
        &mut self,
        tx: isize,
        ty: isize,
        height_tiles: isize,
        floor: FloorStyle,
        pal: &RoomPalette,
    ) {
        self.fill_floor(tx, ty, 1, height_tiles, floor);
        if !self.render_pixels {
            return;
        }
        let x0 = tx * 16;
        let y0 = ty * 16;
        let y1 = (ty + height_tiles) * 16;
        // Top header cap + brass floor threshold
        self.rect_px(x0, y0 - 3, 16, 4, pal.outline);
        self.rect_px(x0 + 1, y0 - 1, 14, 2, pal.wainscot_top);
        self.rect_px(x0 + 6, y0, 4, y1 - y0, shade(pal.trim, -12));
        self.vline_px(x0 + 7, y0, y1 - 1, shade(pal.trim, 16));
        self.rect_px(x0, y1, 16, 3, pal.outline);
        self.hline_px(x0 + 1, x0 + 14, y1 + 1, pal.wainscot_top);
    }

    /// Draws a high-resolution mullioned window along a north wall (`ty_wall` is top row of the 2-tile wall)
    /// and casts a soft warm diagonal sunbeam onto the floor below.
    #[allow(clippy::too_many_arguments)]
    pub fn north_window(
        &mut self,
        tx: isize,
        ty_wall: isize,
        w_tiles: isize,
        sky_hi: [u8; 4],
        sky_mid: [u8; 4],
        frame: [u8; 4],
        outline: [u8; 4],
        sunbeam: [u8; 4],
    ) {
        if !self.render_pixels {
            return;
        }
        let x0 = tx * 16 + 4;
        let w = w_tiles * 16 - 8;
        let y0 = ty_wall * 16 + 4;
        let h = 22;
        self.rect_px(x0 - 2, y0 - 1, w + 4, h + 3, outline);
        self.rect_px(x0, y0 + 1, w, h - 1, sky_mid);
        self.rect_px(x0, y0 + 1, w, 7, sky_hi);
        // Subtle sunlit window shimmer line
        for i in 0..5 {
            self.vline_px(x0 + 4 + i, y0 + 2 + i, y0 + 10 + i, [255, 255, 255, 255]);
        }
        // Mullion frame
        let mid_x = x0 + w / 2;
        self.rect_px(mid_x - 1, y0 + 1, 3, h - 1, frame);
        if w >= 48 {
            self.rect_px(x0 + w / 4, y0 + 1, 2, h - 1, frame);
            self.rect_px(x0 + (w * 3) / 4, y0 + 1, 2, h - 1, frame);
        }
        self.rect_px(x0, y0 + h / 2, w, 2, frame);
        // Sill
        self.rect_px(x0 - 4, y0 + h, w + 8, 4, outline);
        self.rect_px(x0 - 3, y0 + h + 1, w + 6, 2, shade(frame, 18));
        // Diagonal warm sunbeam spilling onto the floor below
        let floor_y = (ty_wall + 2) * 16;
        for dy in 0..38isize {
            let shift = dy / 3;
            let fade = ((38 - dy) as u32 * sunbeam[3] as u32 / 38) as u8;
            self.tint_rect_px(
                x0 + shift,
                floor_y + dy,
                w,
                1,
                [sunbeam[0], sunbeam[1], sunbeam[2], fade],
            );
        }
    }

    /// Crisp decorative wall plaque / marquee sign mounted on a horizontal wall (does not alter cells).
    pub fn room_plaque(
        &mut self,
        tx: isize,
        ty_wall: isize,
        w_tiles: isize,
        outline: [u8; 4],
        bg: [u8; 4],
        border: [u8; 4],
        accent: [u8; 4],
    ) {
        if !self.render_pixels {
            return;
        }
        let x0 = tx * 16 + 4;
        let y0 = ty_wall * 16 + 6;
        let w = w_tiles * 16 - 8;
        let h = 16;
        self.tint_rect_px(x0 + 2, y0 + 2, w, h, [12, 8, 8, 60]);
        self.rect_px(x0, y0, w, h, outline);
        self.rect_px(x0 + 2, y0 + 2, w - 4, h - 4, bg);
        self.stroke_rect_px(x0 + 3, y0 + 3, w - 6, h - 6, border);
        // Decorative header bar ticks representing crisp signage lettering
        let mut bx = x0 + 8;
        let mut i = 0usize;
        while bx + 5 < x0 + w - 8 {
            let gw = if i % 3 == 0 { 6 } else { 4 };
            self.rect_px(bx, y0 + 6, gw, 4, accent);
            bx += gw + 3;
            i += 1;
        }
    }

    pub fn finish(self) -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
        (
            INTERIOR_W,
            INTERIOR_H,
            self.px,
            PlaneGrid {
                width: INTERIOR_TILES_W,
                height: INTERIOR_TILES_H,
                cells: self.cells,
            },
        )
    }
}

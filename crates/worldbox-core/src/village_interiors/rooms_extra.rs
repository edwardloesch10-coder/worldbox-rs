//! Custom-designed 160x100 widescreen interior rooms for the remaining 12 Classic Village
//! buildings (all 16 town buildings now have bespoke, multi-zone interiors with exact
//! `Ground` vs `Occupied` collision planes).

use super::{CellState, PlaneGrid, RoomBuilder, INTERIOR_H, INTERIOR_W};

// ============================================================================
// Small shared drawing helpers for crisp 160x100 furniture & signage
// ============================================================================

fn draw_wall_sign(r: &mut RoomBuilder, x0: isize, y0: isize, w: isize, h: isize, outline: [u8; 4], bg: [u8; 4], border: [u8; 4], text_lines: &[(isize, isize, [u8; 4])]) {
    r.tint_rect(x0 + 1, y0 + 1, w, h, [12, 8, 8, 65]);
    r.rect(x0, y0, w, h, outline);
    r.rect(x0 + 1, y0 + 1, w - 2, h - 2, bg);
    r.stroke_rect(x0 + 2, y0 + 2, w - 4, h - 4, border);
    for &(lx, ly, col) in text_lines {
        r.hline(x0 + lx, x0 + w - lx - 1, y0 + ly, col);
    }
}

fn draw_bookshelf(r: &mut RoomBuilder, x0: isize, y0: isize, w: isize, h: isize, outline: [u8; 4], frame: [u8; 4], back: [u8; 4]) {
    let book_cols = [
        [176, 56, 52, 255],
        [58, 108, 168, 255],
        [68, 146, 86, 255],
        [228, 178, 62, 255],
        [142, 82, 168, 255],
        [218, 126, 62, 255],
    ];
    r.tint_rect(x0 + 1, y0 + h, w, 3, [15, 10, 8, 60]);
    r.rect(x0, y0, w, h, outline);
    r.rect(x0 + 1, y0 + 1, w - 2, h - 2, frame);
    r.rect(x0 + 2, y0 + 2, w - 4, h - 4, back);
    let mut sy = y0 + 2;
    let mut row_i = 0usize;
    while sy + 5 <= y0 + h - 2 {
        r.hline(x0 + 2, x0 + w - 3, sy + 4, frame);
        let mut bx = x0 + 3;
        while bx + 2 < x0 + w - 3 {
            let ci = (bx as usize * 3 + row_i * 5) % book_cols.len();
            let bh = 3 + ((bx as usize + row_i) % 2) as isize;
            r.rect(bx, sy + 4 - bh, 2, bh, book_cols[ci]);
            bx += 3;
        }
        sy += 5;
        row_i += 1;
    }
    r.mark_rect(x0, y0, w, h, CellState::Occupied);
}

fn draw_hearth(r: &mut RoomBuilder, x0: isize, y0: isize, w: isize, outline: [u8; 4], stone: [u8; 4], stone_dk: [u8; 4], stone_hi: [u8; 4]) {
    r.tint_rect(x0 - 4, y0 + 14, w + 8, 12, [255, 168, 72, 34]);
    r.tint_rect(x0 + 1, y0 + 14, w, 4, [18, 10, 8, 70]);
    // Chimney breast & mantel
    r.rect(x0, y0, w, 15, outline);
    r.rect(x0 + 1, y0 + 1, w - 2, 13, stone);
    for y in (y0 + 2..y0 + 13).step_by(3) {
        r.hline(x0 + 2, x0 + w - 3, y, stone_dk);
    }
    for x in (x0 + 4..x0 + w - 4).step_by(6) {
        r.rect(x, y0 + 2, 4, 2, stone_hi);
    }
    r.rect(x0 - 2, y0 + 5, w + 4, 3, outline);
    r.rect(x0 - 1, y0 + 6, w + 2, 1, [142, 92, 54, 255]);
    // Firebox opening + embers + flame
    let fx = x0 + 6;
    let fw = w - 12;
    r.rect(fx, y0 + 9, fw, 6, outline);
    r.rect(fx + 1, y0 + 10, fw - 2, 4, [36, 22, 20, 255]);
    r.rect(fx + 2, y0 + 12, fw - 4, 2, [224, 92, 34, 255]);
    r.rect(fx + 4, y0 + 11, (fw - 8).max(2), 2, [255, 184, 52, 255]);
    r.rect(fx + 5, y0 + 11, (fw - 10).max(2), 1, [255, 242, 178, 255]);
    // Stone hearth apron (Occupied)
    r.rect(x0 - 3, y0 + 15, w + 6, 4, outline);
    r.rect(x0 - 2, y0 + 16, w + 4, 2, stone_hi);
    r.mark_rect(x0 - 2, y0, w + 4, 19, CellState::Occupied);
}

fn draw_bed(
    r: &mut RoomBuilder,
    x0: isize,
    y0: isize,
    w: isize,
    h: isize,
    outline: [u8; 4],
    wood: [u8; 4],
    wood_hi: [u8; 4],
    pillow: [u8; 4],
    quilt_a: [u8; 4],
    quilt_b: [u8; 4],
) {
    r.tint_rect(x0 + 1, y0 + h, w, 3, [15, 10, 8, 60]);
    r.rect(x0, y0, w, h, outline);
    r.rect(x0 + 1, y0 + 1, w - 2, 3, wood_hi); // headboard
    r.rect(x0 + 1, y0 + 4, w - 2, h - 7, quilt_a);
    // Patchwork/folded blanket stripes
    r.rect(x0 + 1, y0 + 4, w - 2, 6, pillow);
    for px in (x0 + 3..x0 + w - 4).step_by(9) {
        r.rect(px, y0 + 5, 7, 4, [255, 252, 246, 255]);
    }
    for y in (y0 + 11..y0 + h - 4).step_by(4) {
        r.hline(x0 + 2, x0 + w - 3, y, quilt_b);
    }
    r.rect(x0 + 1, y0 + h - 3, w - 2, 2, wood); // footboard
    r.mark_rect(x0, y0, w, h, CellState::Occupied);
}

fn draw_sofa(r: &mut RoomBuilder, x0: isize, y0: isize, w: isize, h: isize, outline: [u8; 4], main: [u8; 4], hi: [u8; 4], dk: [u8; 4]) {
    r.tint_rect(x0 + 1, y0 + h, w, 3, [15, 10, 8, 55]);
    r.rect(x0, y0, w, h, outline);
    r.rect(x0 + 1, y0 + 1, w - 2, 4, dk); // backrest
    r.rect(x0 + 1, y0 + 4, w - 2, h - 6, main);
    r.rect(x0 + 1, y0 + 2, 3, h - 3, dk); // left arm
    r.rect(x0 + w - 4, y0 + 2, 3, h - 3, dk); // right arm
    let cush_w = ((w - 8) / 3).max(4);
    for i in 0..3 {
        let cx = x0 + 4 + i * cush_w;
        r.rect(cx + 1, y0 + 5, (cush_w - 2).max(2), h - 8, hi);
    }
    r.mark_rect(x0, y0, w, h, CellState::Occupied);
}

// ============================================================================
// 1. LOGGERS BAR — Timber Taproom, Mahogany Bar, Pool Table, Dartboard & Stage
// ============================================================================
pub(super) fn build_loggers_bar_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [26, 16, 14, 255];
    let plank_hi = [118, 78, 48, 255];
    let plank_md = [90, 56, 34, 255];
    let plank_dk = [62, 38, 24, 255];
    let floor_a = [128, 86, 52, 255];
    let floor_b = [116, 76, 44, 255];
    let floor_g = [86, 54, 32, 255];
    let crimson = [148, 42, 42, 255];
    let cream = [238, 224, 194, 255];
    let brass = [228, 178, 66, 255];
    let felt = [42, 118, 68, 255];
    let felt_hi = [58, 142, 84, 255];
    let neon_red = [255, 92, 68, 255];
    let neon_blue = [92, 206, 255, 255];

    r.build_shell(
        outline, plank_md, plank_hi, brass, plank_dk, outline, floor_a, floor_b, floor_g, crimson, cream,
    );

    // North wall: back-bar bottle shelves, glowing neon BAR sign & mounted crosscut saw
    r.rect(14, 6, 44, 11, outline);
    r.rect(15, 7, 42, 9, plank_dk);
    for sy in [10, 13] {
        r.hline(16, 55, sy, plank_hi);
        for bx in (18..54).step_by(4) {
            let col = match (bx / 4) % 4 {
                0 => [102, 186, 92, 255],
                1 => [228, 152, 54, 255],
                2 => [206, 76, 62, 255],
                _ => [118, 192, 232, 255],
            };
            r.rect(bx, sy - 2, 2, 2, col);
        }
    }
    draw_wall_sign(&mut r, 68, 5, 26, 10, outline, [32, 24, 38, 255], neon_red, &[(5, 4, neon_red), (8, 6, neon_blue)]);
    // Tiny warm glow below neon sign
    r.tint_rect(64, 16, 34, 8, [255, 110, 68, 30]);
    // Crosscut saw & dartboard on NE wall
    r.rect(104, 8, 26, 4, outline);
    r.rect(105, 9, 24, 2, [176, 186, 196, 255]);
    r.rect(102, 7, 3, 6, plank_hi);
    r.rect(130, 7, 3, 6, plank_hi);
    r.circle(144.0, 10.5, 4.5, 4.5, outline);
    r.circle(144.0, 10.5, 3.6, 3.6, cream);
    r.circle(144.0, 10.5, 2.3, 2.3, crimson);
    r.circle(144.0, 10.5, 1.0, 1.0, felt);

    // Long Mahogany Bar Counter (x: 10..76, y: 24..36) + brass taps + barstools
    r.tint_rect(11, 36, 66, 4, [15, 8, 6, 70]);
    r.rect(10, 24, 66, 12, outline);
    r.rect(11, 25, 64, 5, [156, 88, 48, 255]);
    r.hline(11, 74, 25, [196, 122, 68, 255]);
    r.rect(11, 30, 64, 5, plank_dk);
    for x in (14..72).step_by(8) {
        r.rect(x, 31, 6, 3, plank_md);
    }
    // Beer tap towers
    for tx in [24, 38, 52] {
        r.rect(tx, 21, 5, 5, outline);
        r.rect(tx + 1, 22, 3, 3, brass);
    }
    // Mugs on counter
    for mx in [18, 46, 64] {
        r.rect(mx, 26, 3, 3, cream);
    }
    r.mark_rect(10, 23, 66, 13, CellState::Occupied);
    // Barstools in front
    for sx in [16, 28, 40, 52, 64] {
        r.circle(sx as f32 + 2.0, 41.0, 3.2, 2.6, outline);
        r.circle(sx as f32 + 2.0, 40.5, 2.3, 1.8, crimson);
        r.mark_rect(sx, 39, 5, 5, CellState::Occupied);
    }

    // Small acoustic timber stage in NE corner (x: 106..148, y: 21..39)
    r.rect(106, 21, 42, 18, outline);
    r.rect(107, 22, 40, 15, [104, 68, 42, 255]);
    for x in (109..145).step_by(5) {
        r.vline(x, 22, 36, plank_dk);
    }
    r.hline(107, 146, 37, brass);
    // Mic stand & speaker amp
    r.rect(112, 24, 8, 8, outline);
    r.rect(113, 25, 6, 6, [38, 38, 44, 255]);
    r.circle(126.0, 28.0, 2.0, 2.0, [210, 214, 222, 255]);
    r.mark_rect(106, 21, 42, 18, CellState::Occupied);

    // Classic green felt Pool Table in SE lounge (x: 104..142, y: 54..78)
    r.woven_rug(98, 48, 50, 36, crimson, brass, [96, 32, 32, 255], cream);
    r.tint_rect(105, 78, 38, 4, [15, 8, 6, 70]);
    r.rect(104, 54, 38, 24, outline);
    r.rect(105, 55, 36, 22, plank_md);
    r.rect(108, 58, 30, 16, felt);
    r.rect(110, 60, 26, 12, felt_hi);
    // 6 corner/side pockets
    for &(px, py) in &[(108, 58), (122, 58), (137, 58), (108, 73), (122, 73), (137, 73)] {
        r.rect(px, py, 2, 2, outline);
    }
    // Pool balls & cue stick
    r.set(116, 66, cream);
    r.set(129, 64, [232, 72, 62, 255]);
    r.set(131, 65, [242, 198, 58, 255]);
    r.set(131, 67, [72, 146, 232, 255]);
    r.hline(112, 126, 69, [212, 178, 126, 255]);
    r.mark_rect(104, 54, 38, 24, CellState::Occupied);

    // Cozy timber booths along west wall (x: 10..44, y: 54..84)
    r.bistro_table(16, 56, outline, plank_dk, plank_hi, cream, brass);
    r.bistro_table(16, 74, outline, plank_dk, plank_hi, cream, neon_red);
    r.woven_rug(54, 56, 36, 26, [74, 48, 36, 255], brass, [104, 66, 44, 255], cream);

    r.potted_plant(94, 27, outline, [122, 68, 42, 255], [166, 98, 62, 255], [38, 86, 46, 255], [62, 124, 68, 255], [98, 166, 86, 255]);
    r.finish()
}

// ============================================================================
// 2. ANTIQUE SHOP — Curiosities, Glass Cases, Grandfather Clock & Persian Rugs
// ============================================================================
pub(super) fn build_antique_shop_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [34, 24, 22, 255];
    let wall = [148, 126, 108, 255];
    let wall_hi = [174, 152, 132, 255];
    let wood_top = [138, 92, 54, 255];
    let wood_md = [102, 64, 38, 255];
    let wood_dk = [68, 40, 24, 255];
    let floor_a = [176, 134, 92, 255];
    let floor_b = [164, 122, 82, 255];
    let floor_g = [132, 94, 60, 255];
    let burgundy = [128, 38, 54, 255];
    let gold = [228, 186, 82, 255];
    let teal = [56, 118, 122, 255];
    let glass = [194, 232, 238, 255];
    let cream = [244, 234, 212, 255];

    r.build_shell(
        outline, wall, wall_hi, gold, wood_md, wood_dk, floor_a, floor_b, floor_g, burgundy, gold,
    );

    // Arched vintage windows & framed portraits
    r.north_window(16, 20, [255, 246, 208, 255], [228, 206, 156, 255], wood_md, outline, [255, 232, 170, 28]);
    r.north_window(124, 20, [255, 246, 208, 255], [228, 206, 156, 255], wood_md, outline, [255, 232, 170, 28]);
    for fx in [48, 98] {
        r.rect(fx, 5, 14, 11, outline);
        r.rect(fx + 1, 6, 12, 9, gold);
        r.rect(fx + 2, 7, 10, 7, teal);
        r.rect(fx + 4, 9, 6, 4, cream);
    }

    // Tall Grandfather Clock centered on north wall (x: 74..86, y: 4..30)
    r.tint_rect(75, 30, 12, 4, [15, 10, 8, 65]);
    r.rect(74, 4, 12, 26, outline);
    r.rect(75, 5, 10, 24, wood_md);
    r.circle(80.0, 10.0, 3.8, 3.8, outline);
    r.circle(80.0, 10.0, 3.0, 3.0, cream);
    r.vline(80, 8, 10, outline);
    r.hline(80, 82, 10, outline);
    r.rect(77, 15, 6, 11, wood_dk);
    r.vline(80, 16, 23, gold);
    r.circle(80.0, 23.0, 1.5, 1.5, gold);
    r.mark_rect(74, 4, 12, 26, CellState::Occupied);

    // Ornate Persian center rug (walkable Ground!)
    r.woven_rug(44, 34, 72, 46, burgundy, gold, [156, 52, 66, 255], cream);
    r.woven_rug(58, 44, 44, 26, teal, gold, [72, 138, 140, 255], gold);

    // West & east antique bookshelves
    draw_bookshelf(&mut r, 8, 22, 24, 18, outline, wood_md, wood_dk);
    draw_bookshelf(&mut r, 128, 22, 24, 18, outline, wood_md, wood_dk);

    // Glass curiosity display cases (NW & NE aisles)
    for &(dx, dy) in &[(16, 48), (110, 48)] {
        r.tint_rect(dx + 1, dy + 13, 34, 3, [15, 10, 8, 60]);
        r.rect(dx, dy, 34, 13, outline);
        r.rect(dx + 1, dy + 1, 32, 6, glass);
        r.hline(dx + 2, dx + 31, dy + 2, [242, 252, 255, 255]);
        r.rect(dx + 1, dy + 7, 32, 5, wood_md);
        // Tiny curiosities inside glass
        r.rect(dx + 6, dy + 3, 4, 3, gold);
        r.rect(dx + 15, dy + 2, 3, 4, burgundy);
        r.rect(dx + 24, dy + 3, 4, 3, teal);
        r.mark_rect(dx, dy, 34, 13, CellState::Occupied);
    }

    // Appraisal desk in SW corner & vintage gramophone table in SE
    r.rect(12, 72, 30, 14, outline);
    r.rect(13, 73, 28, 12, wood_top);
    r.rect(17, 75, 10, 6, cream);
    r.circle(34.0, 78.0, 3.0, 2.5, gold);
    r.mark_rect(12, 72, 30, 14, CellState::Occupied);

    r.rect(116, 70, 26, 14, outline);
    r.rect(117, 71, 24, 12, wood_md);
    r.circle(129.0, 75.0, 5.0, 4.0, gold); // brass gramophone horn
    r.circle(129.0, 75.0, 2.0, 1.8, wood_dk);
    r.mark_rect(116, 70, 26, 14, CellState::Occupied);

    r.potted_plant(62, 26, outline, [128, 76, 50, 255], [168, 106, 70, 255], [44, 92, 52, 255], [68, 132, 74, 255], [108, 174, 92, 255]);
    r.potted_plant(98, 26, outline, [128, 76, 50, 255], [168, 106, 70, 255], [44, 92, 52, 255], [68, 132, 74, 255], [108, 174, 92, 255]);
    r.finish()
}

// ============================================================================
// 3. CAR DEALERSHIP — Polished Showroom Tile, 2 Display Cars, Sales Desk & Lounge
// ============================================================================
pub(super) fn build_car_dealership_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [30, 36, 46, 255];
    let wall = [224, 232, 240, 255];
    let wall_hi = [244, 248, 252, 255];
    let brand_blue = [42, 92, 168, 255];
    let tile_a = [226, 230, 234, 255];
    let tile_b = [196, 204, 214, 255];
    let pad = [84, 94, 108, 255];
    let steel = [166, 178, 192, 255];
    let glass = [164, 214, 244, 255];
    let glass_hi = [226, 246, 255, 255];

    r.build_shell(
        outline, wall, wall_hi, brand_blue, [68, 122, 198, 255], [32, 62, 118, 255],
        tile_a, tile_b, [172, 180, 190, 255], brand_blue, [252, 252, 252, 255],
    );

    // Sleek checkered showroom tile floor (walkable Ground!)
    for y in 19..95isize {
        for x in 4..156isize {
            let checker = ((x / 8) + (y / 8)) % 2 == 0;
            r.set(x, y, if checker { tile_a } else { tile_b });
        }
    }
    r.tint_rect(4, 19, 152, 3, [20, 26, 36, 38]);
    // Re-paint entrance mat on top of tile floor
    r.rect(70, 88, 20, 6, brand_blue);
    r.stroke_rect(70, 88, 20, 6, outline);
    r.stroke_rect(71, 89, 18, 4, [246, 248, 252, 255]);
    r.mark_rect(68, 94, 24, 6, CellState::Ground);

    // Panoramic showroom windows + AUTO SALES banner + key rack
    r.north_window(12, 38, glass_hi, glass, steel, outline, [224, 244, 255, 34]);
    draw_wall_sign(&mut r, 60, 5, 40, 10, outline, brand_blue, [248, 248, 248, 255], &[(6, 4, [255, 255, 255, 255]), (10, 6, [248, 212, 72, 255])]);
    r.north_window(110, 38, glass_hi, glass, steel, outline, [224, 244, 255, 34]);

    // Showroom Car Display Helper
    let draw_car = |r: &mut RoomBuilder, x0: isize, y0: isize, body: [u8; 4], hi: [u8; 4], dk: [u8; 4]| {
        // Spotlight pad (Ground edge around pad, car occupied)
        r.rect(x0 - 4, y0 - 3, 46, 26, pad);
        r.stroke_rect(x0 - 3, y0 - 2, 44, 24, [238, 242, 248, 255]);
        r.tint_rect(x0 + 2, y0 + 18, 36, 4, [15, 18, 28, 70]);
        // Wheels
        for &(wx, wy) in &[(x0 + 4, y0 - 1), (x0 + 28, y0 - 1), (x0 + 4, y0 + 17), (x0 + 28, y0 + 17)] {
            r.rect(wx, wy, 7, 3, outline);
        }
        // Chassis
        r.rect(x0, y0 + 1, 38, 17, outline);
        r.rect(x0 + 1, y0 + 2, 36, 15, body);
        r.rect(x0 + 1, y0 + 2, 36, 4, hi);
        r.rect(x0 + 1, y0 + 13, 36, 4, dk);
        // Cabin & windshields
        r.rect(x0 + 8, y0 + 3, 21, 13, outline);
        r.rect(x0 + 9, y0 + 4, 19, 11, glass);
        r.rect(x0 + 12, y0 + 5, 13, 9, body);
        r.hline(x0 + 13, x0 + 24, y0 + 6, hi);
        // Headlights
        r.rect(x0 + 36, y0 + 3, 2, 3, [255, 244, 178, 255]);
        r.rect(x0 + 36, y0 + 13, 2, 3, [255, 244, 178, 255]);
        r.mark_rect(x0, y0, 38, 20, CellState::Occupied);
    };

    draw_car(&mut r, 16, 30, [216, 56, 52, 255], [244, 96, 88, 255], [156, 34, 34, 255]);
    draw_car(&mut r, 106, 30, [242, 192, 54, 255], [255, 224, 112, 255], [192, 142, 32, 255]);

    // Central Sales Desk + brochures + monitor (x: 64..96, y: 24..34)
    r.tint_rect(65, 34, 32, 3, [15, 18, 28, 55]);
    r.rect(64, 24, 32, 10, outline);
    r.rect(65, 25, 30, 8, brand_blue);
    r.rect(67, 26, 26, 3, [246, 248, 252, 255]);
    r.rect(72, 25, 7, 4, outline);
    r.rect(73, 26, 5, 2, glass);
    r.mark_rect(64, 24, 32, 10, CellState::Occupied);

    // Waiting Lounge (SW) with sofa & coffee table
    draw_sofa(&mut r, 14, 70, 34, 14, outline, [72, 92, 122, 255], [96, 122, 158, 255], [46, 60, 84, 255]);
    r.rect(22, 60, 18, 7, outline);
    r.rect(23, 61, 16, 5, [186, 148, 104, 255]);
    r.rect(27, 62, 6, 3, [252, 252, 248, 255]);
    r.mark_rect(22, 60, 18, 7, CellState::Occupied);

    // Pamphlet stand & potted palms (SE)
    r.potted_plant(140, 76, outline, [172, 178, 186, 255], [220, 224, 232, 255], [44, 108, 58, 255], [68, 148, 78, 255], [108, 192, 98, 255]);
    r.rect(112, 68, 18, 12, outline);
    r.rect(113, 69, 16, 10, [240, 244, 248, 255]);
    r.rect(115, 71, 4, 6, [216, 56, 52, 255]);
    r.rect(121, 71, 4, 6, brand_blue);
    r.rect(127, 71, 3, 6, [242, 192, 54, 255]);
    r.mark_rect(112, 68, 18, 12, CellState::Occupied);

    r.finish()
}

// ============================================================================
// 4. WATER TOWER — Industrial Timber & Steel Lookout / Pump Control Room
// ============================================================================
pub(super) fn build_water_tower_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [26, 30, 38, 255];
    let steel_dk = [58, 66, 78, 255];
    let steel_md = [94, 104, 118, 255];
    let steel_hi = [148, 160, 176, 255];
    let wood_a = [152, 116, 82, 255];
    let wood_b = [140, 104, 72, 255];
    let wood_g = [104, 76, 52, 255];
    let brass = [228, 182, 68, 255];
    let water = [66, 148, 206, 255];
    let valve_red = [212, 62, 52, 255];

    r.build_shell(
        outline, steel_md, steel_hi, brass, steel_dk, outline, wood_a, wood_b, wood_g, steel_dk, brass,
    );

    // Panoramic lookout windows overlooking Redwood Valley
    for wx in [14, 48, 92, 126] {
        r.north_window(wx, 20, [196, 234, 255, 255], [134, 196, 236, 255], steel_dk, outline, [196, 234, 255, 28]);
    }

    // Central pressurized steel riser pipe (centerpiece, Occupied!)
    r.tint_rect(68, 56, 28, 6, [15, 18, 24, 75]);
    r.circle(80.0, 46.0, 15.0, 12.0, outline);
    r.circle(80.0, 46.0, 13.0, 10.2, steel_md);
    r.circle(76.0, 43.0, 9.0, 7.0, steel_hi);
    r.circle(80.0, 46.0, 6.0, 4.8, steel_dk);
    r.circle(80.0, 46.0, 3.2, 2.5, water);
    // Flanking pressure gauges & red valve wheels
    r.rect(61, 43, 6, 6, outline);
    r.rect(62, 44, 4, 4, valve_red);
    r.rect(93, 43, 6, 6, outline);
    r.rect(94, 44, 4, 4, valve_red);
    r.mark_rect(61, 34, 38, 24, CellState::Occupied);

    // Steel catwalk pipes running west & east (decorative floor inlay, Ground!)
    r.rect(8, 66, 144, 6, steel_dk);
    for x in (10..150).step_by(6) {
        r.vline(x, 67, 70, steel_hi);
    }
    r.mark_rect(8, 66, 144, 6, CellState::Ground);

    // Control console & pressure dials on west side (x: 12..42, y: 28..44)
    r.rect(12, 28, 30, 16, outline);
    r.rect(13, 29, 28, 14, steel_md);
    for gx in [17, 25, 33] {
        r.circle(gx as f32 + 2.0, 34.0, 3.0, 3.0, [244, 242, 232, 255]);
        r.vline(gx + 2, 32, 34, valve_red);
    }
    r.rect(16, 39, 22, 3, brass);
    r.mark_rect(12, 28, 30, 16, CellState::Occupied);

    // Spiral maintenance stairwell landing on east side (x: 118..146, y: 28..46)
    r.rect(118, 28, 28, 18, outline);
    r.rect(119, 29, 26, 16, steel_dk);
    for sy in (31..44).step_by(3) {
        r.hline(121, 142, sy, steel_hi);
    }
    r.mark_rect(118, 28, 28, 18, CellState::Occupied);

    // Reserve tool crates in SW corner
    r.rect(14, 76, 20, 12, outline);
    r.rect(15, 77, 18, 10, [132, 92, 54, 255]);
    r.hline(15, 32, 81, outline);
    r.mark_rect(14, 76, 20, 12, CellState::Occupied);
    r.finish()
}

// ============================================================================
// 5. ELEMENTARY SCHOOL — Classic Classroom, Chalkboard, Desks & Reading Rug
// ============================================================================
pub(super) fn build_school_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [38, 26, 22, 255];
    let plaster = [242, 236, 214, 255];
    let plaster_hi = [252, 248, 234, 255];
    let wood_top = [184, 134, 82, 255];
    let wood_md = [148, 102, 58, 255];
    let wood_dk = [98, 66, 38, 255];
    let floor_a = [212, 178, 132, 255];
    let floor_b = [202, 168, 122, 255];
    let floor_g = [172, 138, 96, 255];
    let chalk_green = [46, 94, 68, 255];
    let apple = [224, 58, 52, 255];
    let blue_rug = [64, 118, 176, 255];
    let cream = [250, 246, 232, 255];

    r.build_shell(
        outline, plaster, plaster_hi, wood_top, wood_md, wood_dk, floor_a, floor_b, floor_g,
        [176, 56, 48, 255], [248, 216, 108, 255],
    );

    // Windows, green chalkboard, alphabet banner & wall clock
    r.north_window(12, 22, [242, 250, 255, 255], [176, 220, 248, 255], cream, outline, [255, 248, 206, 34]);
    r.rect(46, 5, 68, 11, outline);
    r.rect(47, 6, 66, 9, chalk_green);
    r.hline(52, 76, 8, cream);
    r.hline(52, 92, 11, [248, 222, 132, 255]);
    r.hline(96, 108, 9, [238, 172, 172, 255]);
    r.hline(47, 112, 15, wood_top); // chalk tray
    // Wall clock & windows on right
    r.circle(124.0, 9.5, 4.0, 4.0, outline);
    r.circle(124.0, 9.5, 3.0, 3.0, cream);
    r.vline(124, 8, 9, outline);
    r.hline(124, 126, 9, outline);
    r.north_window(134, 16, [242, 250, 255, 255], [176, 220, 248, 255], cream, outline, [255, 248, 206, 34]);

    // Teacher's Desk centered in front of chalkboard (x: 62..98, y: 22..32)
    r.tint_rect(63, 32, 36, 3, [15, 10, 8, 55]);
    r.rect(62, 22, 36, 10, outline);
    r.rect(63, 23, 34, 8, wood_md);
    r.rect(66, 25, 10, 4, cream); // lesson papers
    r.circle(90.0, 26.0, 2.0, 2.0, apple); // shiny red apple
    r.set(90, 23, [68, 158, 72, 255]);
    r.mark_rect(62, 22, 36, 10, CellState::Occupied);

    // Reading Rug corner (SW) with bookshelf
    r.woven_rug(10, 56, 40, 28, blue_rug, [242, 204, 72, 255], [88, 146, 204, 255], cream);
    draw_bookshelf(&mut r, 10, 24, 26, 16, outline, wood_md, wood_dk);

    // 2 clean rows of wooden student desks (x: 56..144, y: 44..72)
    for &dy in &[42, 60] {
        for &dx in &[56, 80, 104, 128] {
            r.tint_rect(dx + 1, dy + 9, 14, 2, [15, 10, 8, 50]);
            r.rect(dx, dy, 14, 9, outline);
            r.rect(dx + 1, dy + 1, 12, 7, wood_top);
            r.rect(dx + 3, dy + 2, 5, 4, cream);
            r.rect(dx + 4, dy + 10, 6, 3, wood_dk); // chair
            r.mark_rect(dx, dy, 14, 13, CellState::Occupied);
        }
    }

    // Cubbies along far east wall
    r.rect(146, 22, 8, 22, outline);
    for cy in (24..42).step_by(6) {
        r.rect(147, cy, 6, 4, [72, 132, 198, 255]);
    }
    r.mark_rect(146, 22, 8, 22, CellState::Occupied);

    r.potted_plant(44, 28, outline, [172, 96, 62, 255], [212, 132, 88, 255], [44, 102, 54, 255], [74, 148, 76, 255], [116, 192, 98, 255]);
    r.finish()
}

// ============================================================================
// 6. COMMUNITY CHURCH — Stained-Glass Light Shafts, Oak Pews & Raised Pulpit
// ============================================================================
pub(super) fn build_church_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [38, 28, 26, 255];
    let plaster = [246, 240, 226, 255];
    let plaster_hi = [254, 250, 242, 255];
    let oak_hi = [166, 118, 72, 255];
    let oak_md = [128, 84, 48, 255];
    let oak_dk = [84, 52, 28, 255];
    let floor_a = [214, 192, 154, 255];
    let floor_b = [204, 182, 144, 255];
    let floor_g = [174, 152, 116, 255];
    let crimson = [164, 44, 52, 255];
    let gold = [242, 198, 78, 255];

    r.build_shell(
        outline, plaster, plaster_hi, gold, oak_md, oak_dk, floor_a, floor_b, floor_g, crimson, gold,
    );

    // Tall stained-glass windows casting colorful light pools across the sanctuary floor
    let sg_windows = [
        (16, [236, 92, 98, 255], [236, 92, 98, 26]),
        (42, [96, 162, 242, 255], [96, 162, 242, 26]),
        (106, [98, 204, 132, 255], [98, 204, 132, 26]),
        (132, [242, 192, 82, 255], [242, 192, 82, 26]),
    ];
    for &(wx, col, beam) in &sg_windows {
        r.north_window(wx, 12, [255, 252, 236, 255], col, oak_dk, outline, beam);
    }
    // Center rose window
    r.circle(80.0, 9.5, 5.5, 5.5, outline);
    r.circle(80.0, 9.5, 4.4, 4.4, [92, 156, 232, 255]);
    r.circle(80.0, 9.5, 2.8, 2.8, gold);
    r.circle(80.0, 9.5, 1.3, 1.3, crimson);

    // Crimson center aisle runner carpet (walkable Ground!)
    r.rect(69, 26, 22, 68, crimson);
    r.vline(71, 26, 93, gold);
    r.vline(88, 26, 93, gold);

    // Raised sanctuary chancel & wooden pulpit (x: 52..108, y: 19..34)
    r.rect(52, 19, 56, 14, outline);
    r.rect(53, 20, 54, 12, oak_hi);
    r.hline(53, 106, 31, gold);
    r.rect(72, 22, 16, 8, outline);
    r.rect(73, 23, 14, 6, oak_md);
    r.rect(77, 24, 6, 3, [252, 248, 236, 255]); // open book
    r.mark_rect(64, 19, 32, 14, CellState::Occupied);

    // Organ in NW alcove (x: 10..34, y: 21..33)
    r.rect(10, 21, 24, 12, outline);
    r.rect(11, 22, 22, 10, oak_dk);
    for px in (13..31).step_by(3) {
        r.vline(px, 23, 29, gold);
    }
    r.rect(13, 29, 18, 2, [252, 250, 242, 255]);
    r.mark_rect(10, 21, 24, 12, CellState::Occupied);

    // 4 neat rows of oak pews on left and right sides of the aisle
    for &py in &[44, 56, 68, 80] {
        for &px in &[14, 96] {
            r.tint_rect(px + 1, py + 7, 50, 2, [15, 10, 8, 52]);
            r.rect(px, py, 50, 7, outline);
            r.rect(px + 1, py + 1, 48, 2, oak_hi);
            r.rect(px + 1, py + 3, 48, 3, oak_md);
            r.mark_rect(px, py, 50, 7, CellState::Occupied);
        }
    }

    r.potted_plant(138, 28, outline, [186, 178, 162, 255], [228, 222, 206, 255], [44, 104, 54, 255], [72, 148, 76, 255], [116, 192, 98, 255]);
    r.finish()
}

// ============================================================================
// 7. TOWN PARK — Open-Air Sunlit Courtyard, White Gazebo, Flowers & Picnic Zone
// ============================================================================
pub(super) fn build_town_park_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [34, 42, 28, 255];
    let grass_a = [108, 164, 78, 255];
    let grass_b = [96, 150, 68, 255];
    let stone_a = [212, 202, 178, 255];
    let stone_b = [194, 184, 160, 255];
    let white = [248, 246, 238, 255];
    let white_sh = [208, 204, 192, 255];
    let roof = [62, 104, 96, 255];
    let hedge_dk = [38, 86, 44, 255];
    let hedge_md = [64, 126, 62, 255];
    let hedge_hi = [108, 176, 86, 255];

    // Full sunlit meadow lawn marked Ground
    r.rect(0, 0, INTERIOR_W as isize, INTERIOR_H as isize, hedge_dk);
    r.mark_rect(6, 8, 148, 84, CellState::Ground);
    for y in 6..94isize {
        for x in 6..154isize {
            let h = ((x as usize).wrapping_mul(37) ^ (y as usize).wrapping_mul(59)) & 7;
            r.set(x, y, if h < 4 { grass_a } else { grass_b });
        }
    }

    // Lush trimmed perimeter hedge border (Occupied)
    for x in (6..154).step_by(8) {
        r.circle(x as f32 + 4.0, 5.0, 6.0, 5.0, hedge_dk);
        r.circle(x as f32 + 3.0, 4.0, 4.5, 3.8, hedge_md);
        r.circle(x as f32 + 2.5, 3.0, 2.5, 2.0, hedge_hi);
    }
    for y in (12..90).step_by(10) {
        for &(cx, cy) in &[(4.0, y as f32), (156.0, y as f32)] {
            r.circle(cx, cy, 5.5, 6.0, hedge_dk);
            r.circle(cx, cy - 1.0, 4.0, 4.2, hedge_md);
        }
    }
    // South stone gate opening
    r.rect(66, 92, 28, 8, stone_a);
    r.mark_rect(66, 90, 28, 10, CellState::Ground);

    // Cross-shaped cobblestone walkways leading to the gazebo
    r.rect(72, 24, 16, 68, stone_a);
    r.rect(18, 44, 124, 12, stone_a);
    for y in (24..92).step_by(4) {
        for x in (72..88).step_by(4) {
            if (x + y) % 8 == 0 {
                r.rect(x, y, 3, 3, stone_b);
            }
        }
    }
    // Central white octagonal Gazebo plaza (floor walkable Ground!)
    r.circle(80.0, 50.0, 22.0, 17.0, outline);
    r.circle(80.0, 50.0, 20.5, 15.5, white_sh);
    r.circle(80.0, 50.0, 18.0, 13.5, white);
    r.circle(80.0, 50.0, 11.0, 8.2, roof);
    r.circle(80.0, 48.0, 7.5, 5.5, [86, 136, 124, 255]);
    r.circle(80.0, 46.5, 2.2, 1.8, [242, 204, 88, 255]);
    r.mark_rect(72, 42, 16, 14, CellState::Occupied); // central gazebo column/planter

    // Colorful flowerbeds in 4 quadrants
    let flower_cols = [
        [236, 92, 118, 255],
        [252, 208, 76, 255],
        [152, 126, 238, 255],
        [255, 148, 78, 255],
    ];
    for &(fx, fy) in &[(24, 20), (110, 20), (110, 72)] {
        r.rect(fx, fy, 26, 12, [118, 76, 46, 255]);
        r.stroke_rect(fx, fy, 26, 12, outline);
        for i in 0..10 {
            let px = fx + 3 + (i % 5) * 5;
            let py = fy + 3 + (i / 5) * 5;
            r.rect(px, py, 3, 2, flower_cols[i as usize % 4]);
        }
        r.mark_rect(fx, fy, 26, 12, CellState::Occupied);
    }

    // Checkered picnic blanket in SW lawn (walkable Ground!)
    for y in 66..82isize {
        for x in 20..46isize {
            let red = ((x / 4) + (y / 4)) % 2 == 0;
            r.set(x, y, if red { [218, 68, 62, 255] } else { white });
        }
    }
    r.rect(28, 71, 6, 4, outline);
    r.rect(29, 72, 4, 2, [186, 134, 72, 255]); // picnic basket

    // Wooden park benches
    for &(bx, by) in &[(42, 34), (102, 34)] {
        r.rect(bx, by, 18, 5, outline);
        r.rect(bx + 1, by + 1, 16, 3, [146, 98, 58, 255]);
        r.mark_rect(bx, by, 18, 5, CellState::Occupied);
    }
    r.finish()
}

// ============================================================================
// 8. BASEBALL FIELD — Lush Diamond, Infield Dirt, Dugouts & Scoreboard Wall
// ============================================================================
pub(super) fn build_baseball_field_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [26, 34, 26, 255];
    let grass_a = [76, 146, 62, 255];
    let grass_b = [66, 132, 54, 255];
    let dirt = [196, 152, 98, 255];
    let dirt_dk = [168, 126, 78, 255];
    let chalk = [248, 246, 238, 255];
    let board = [34, 74, 54, 255];
    let metal = [148, 156, 168, 255];

    // Mowed outfield grass (striped diagonals, walkable Ground!)
    r.rect(0, 0, INTERIOR_W as isize, INTERIOR_H as isize, [42, 68, 42, 255]);
    r.mark_rect(6, 14, 148, 82, CellState::Ground);
    for y in 12..96isize {
        for x in 4..156isize {
            let stripe = ((x + y) / 10) % 2 == 0;
            r.set(x, y, if stripe { grass_a } else { grass_b });
        }
    }
    // Green outfield wall + scoreboard at north
    r.rect(4, 4, 152, 10, outline);
    r.rect(5, 5, 150, 8, board);
    r.rect(56, 2, 48, 12, outline);
    r.rect(57, 3, 46, 10, [28, 56, 42, 255]);
    r.hline(61, 76, 6, chalk);
    r.hline(61, 80, 9, chalk);
    r.rect(86, 5, 5, 3, [242, 204, 72, 255]);
    r.rect(86, 9, 5, 3, [242, 204, 72, 255]);

    // Infield dirt diamond + pitcher's mound + base paths
    for y in 26..86isize {
        for x in 42..118isize {
            let dx = (x - 80).abs();
            let dy = (y - 56).abs();
            if dx * 4 + dy * 5 <= 135 {
                let is_inner_grass = dx * 4 + dy * 5 <= 92;
                let h = ((x * 13) ^ (y * 29)) & 3;
                if !is_inner_grass {
                    r.set(x, y, if h == 0 { dirt_dk } else { dirt });
                }
            }
        }
    }
    // Mound & home plate dirt circle
    r.circle(80.0, 56.0, 7.5, 5.5, dirt);
    r.rect(78, 55, 5, 2, chalk); // pitching rubber
    r.circle(80.0, 80.0, 8.5, 5.5, dirt);
    r.rect(78, 79, 5, 4, chalk); // home plate
    // 1st, 2nd, 3rd bases
    for &(bx, by) in &[(108, 54), (80, 32), (52, 54)] {
        r.rect(bx - 2, by - 2, 4, 4, chalk);
    }

    // Covered dugouts on west and east edges (Occupied)
    for &(dx, col) in &[(6, [186, 56, 52, 255]), (142, [52, 108, 186, 255])] {
        r.rect(dx, 44, 12, 34, outline);
        r.rect(dx + 1, 45, 10, 32, metal);
        r.rect(dx + 2, 46, 8, 30, col);
        r.mark_rect(dx, 44, 12, 34, CellState::Occupied);
    }
    // Gate exit at bottom center
    r.rect(68, 92, 24, 8, dirt);
    r.mark_rect(68, 88, 24, 12, CellState::Ground);
    r.finish()
}

// ============================================================================
// 9. CRAFTSMAN HOUSE — River-Rock Hearth, Morris Chairs, Dining & Bedroom
// ============================================================================
pub(super) fn build_craftsman_house_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [34, 24, 20, 255];
    let plaster = [212, 218, 194, 255];
    let plaster_hi = [232, 238, 218, 255];
    let oak_hi = [184, 134, 82, 255];
    let oak_md = [138, 90, 52, 255];
    let oak_dk = [86, 52, 30, 255];
    let floor_a = [188, 142, 92, 255];
    let floor_b = [176, 130, 82, 255];
    let floor_g = [142, 100, 60, 255];
    let sage = [92, 126, 88, 255];
    let leather = [138, 68, 42, 255];
    let leather_hi = [176, 94, 58, 255];
    let cream = [248, 240, 222, 255];

    r.build_shell(
        outline, plaster, plaster_hi, oak_hi, oak_md, oak_dk, floor_a, floor_b, floor_g, sage, cream,
    );

    r.north_window(18, 20, [255, 250, 216, 255], [222, 238, 208, 255], oak_dk, outline, [255, 242, 188, 28]);
    r.north_window(122, 20, [255, 250, 216, 255], [222, 238, 208, 255], oak_dk, outline, [255, 242, 188, 28]);
    // Grand River-Rock Fireplace centered on north wall
    draw_hearth(&mut r, 62, 4, 36, outline, [126, 122, 114, 255], [88, 84, 78, 255], [168, 164, 154, 255]);
    // Built-in bookcases flanking hearth
    draw_bookshelf(&mut r, 42, 19, 16, 15, outline, oak_md, oak_dk);
    draw_bookshelf(&mut r, 102, 19, 16, 15, outline, oak_md, oak_dk);

    // Warm living room rug + leather sofa facing hearth
    r.woven_rug(48, 34, 64, 34, sage, [226, 178, 72, 255], [122, 150, 112, 255], cream);
    draw_sofa(&mut r, 62, 52, 36, 13, outline, leather, leather_hi, [92, 42, 26, 255]);
    // Coffee table
    r.rect(70, 39, 20, 8, outline);
    r.rect(71, 40, 18, 6, oak_hi);
    r.set(78, 42, cream);
    r.mark_rect(70, 39, 20, 8, CellState::Occupied);

    // Bedroom alcove (SW)
    draw_bed(&mut r, 10, 56, 26, 28, outline, oak_md, oak_hi, cream, sage, [68, 98, 66, 255]);
    r.rect(38, 56, 8, 8, outline);
    r.rect(39, 57, 6, 6, oak_md);
    r.circle(42.0, 59.0, 2.0, 1.8, [252, 232, 152, 255]);
    r.mark_rect(38, 56, 8, 8, CellState::Occupied);

    // Dining nook (SE)
    r.bistro_table(120, 58, outline, oak_dk, oak_hi, cream, [226, 156, 62, 255]);

    r.potted_plant(144, 28, outline, [146, 86, 52, 255], [192, 120, 74, 255], [44, 98, 52, 255], [74, 146, 74, 255], [116, 190, 96, 255]);
    r.finish()
}

// ============================================================================
// 10. YELLOW COTTAGE — Wood Stove, Braided Rug, Patchwork Quilt & Baking Table
// ============================================================================
pub(super) fn build_yellow_cottage_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [46, 30, 24, 255];
    let wall = [248, 232, 166, 255];
    let wall_hi = [254, 246, 208, 255];
    let white = [248, 244, 232, 255];
    let wood_md = [166, 114, 68, 255];
    let wood_dk = [108, 70, 40, 255];
    let floor_a = [218, 178, 122, 255];
    let floor_b = [208, 168, 112, 255];
    let floor_g = [178, 138, 88, 255];
    let rose = [228, 118, 142, 255];
    let sky = [126, 186, 218, 255];

    r.build_shell(
        outline, wall, wall_hi, white, [232, 224, 204, 255], wood_md, floor_a, floor_b, floor_g,
        rose, white,
    );

    r.north_window(22, 22, [255, 252, 228, 255], [198, 234, 248, 255], white, outline, [255, 244, 182, 34]);
    r.north_window(116, 22, [255, 252, 228, 255], [198, 234, 248, 255], white, outline, [255, 244, 182, 34]);

    // Cozy brick hearth & wood stove with copper kettle
    draw_hearth(&mut r, 62, 4, 34, outline, [156, 86, 68, 255], [116, 58, 46, 255], [188, 116, 94, 255]);

    // Braided oval-feel rug centered in parlor (Ground!)
    r.woven_rug(50, 36, 60, 36, sky, white, [238, 198, 108, 255], rose);

    // Patchwork quilt bed (NW)
    draw_bed(&mut r, 10, 28, 28, 30, outline, wood_md, white, white, rose, sky);

    // Sunny baking table & pie rack (NE / E)
    r.rect(110, 26, 38, 14, outline);
    r.rect(111, 27, 36, 12, white);
    r.circle(122.0, 33.0, 4.0, 3.2, [218, 152, 68, 255]); // fresh pie
    r.circle(136.0, 33.0, 3.2, 2.5, [242, 204, 134, 255]); // dough
    r.mark_rect(110, 26, 38, 14, CellState::Occupied);

    r.bistro_table(118, 62, outline, wood_dk, wood_md, white, rose);
    r.potted_plant(18, 76, outline, [196, 108, 72, 255], [232, 142, 98, 255], [52, 112, 58, 255], [82, 158, 82, 255], [126, 202, 104, 255]);
    r.potted_plant(42, 26, outline, [196, 108, 72, 255], [232, 142, 98, 255], [52, 112, 58, 255], [82, 158, 82, 255], [126, 202, 104, 255]);
    r.finish()
}

// ============================================================================
// 11. RANCH HOUSE — Mid-Century Living, L-Kitchen Island & Garage Workbench
// ============================================================================
pub(super) fn build_ranch_house_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [34, 34, 38, 255];
    let plaster = [232, 224, 208, 255];
    let plaster_hi = [246, 240, 228, 255];
    let walnut = [118, 78, 48, 255];
    let walnut_dk = [76, 48, 28, 255];
    let floor_a = [204, 168, 122, 255];
    let floor_b = [194, 158, 112, 255];
    let floor_g = [164, 128, 88, 255];
    let garage = [152, 154, 158, 255];
    let garage_dk = [126, 128, 134, 255];
    let teal = [58, 142, 138, 255];
    let mustard = [226, 178, 62, 255];

    r.build_shell(
        outline, plaster, plaster_hi, walnut, walnut_dk, outline, floor_a, floor_b, floor_g, teal, mustard,
    );

    // Garage concrete floor bay on east side (walkable Ground!)
    r.rect(108, 19, 48, 76, garage);
    for y in (24..92).step_by(12) {
        r.hline(108, 155, y, garage_dk);
    }
    r.vline(108, 19, 94, outline); // divider threshold
    r.mark_rect(109, 20, 45, 74, CellState::Ground);

    r.north_window(16, 26, [242, 250, 255, 255], [176, 220, 244, 255], walnut, outline, [255, 244, 192, 28]);
    r.north_window(60, 24, [242, 250, 255, 255], [176, 220, 244, 255], walnut, outline, [255, 244, 192, 28]);

    // Retro living room + TV cabinet (SW)
    r.woven_rug(14, 52, 46, 28, mustard, walnut, [242, 212, 118, 255], plaster_hi);
    draw_sofa(&mut r, 18, 64, 38, 13, outline, teal, [86, 176, 170, 255], [36, 98, 94, 255]);
    r.rect(22, 46, 28, 9, outline);
    r.rect(23, 47, 26, 7, walnut);
    r.rect(30, 48, 12, 5, [76, 122, 138, 255]); // CRT TV
    r.mark_rect(22, 46, 28, 9, CellState::Occupied);

    // Mid-century L-kitchen island (center)
    r.rect(62, 24, 36, 12, outline);
    r.rect(63, 25, 34, 10, plaster_hi);
    r.rect(66, 27, 10, 6, [172, 184, 194, 255]); // sink
    r.rect(82, 27, 12, 6, [44, 46, 52, 255]); // stove
    r.mark_rect(62, 24, 36, 12, CellState::Occupied);

    // Master bedroom corner (NW)
    draw_bed(&mut r, 10, 22, 26, 20, outline, walnut, mustard, plaster_hi, mustard, [186, 138, 42, 255]);

    // Garage workbench & toolbox (east bay)
    r.rect(114, 24, 36, 14, outline);
    r.rect(115, 25, 34, 12, [156, 112, 70, 255]);
    r.rect(119, 27, 10, 6, [202, 54, 48, 255]); // red toolbox
    r.rect(134, 28, 12, 4, [186, 194, 204, 255]); // steel tools
    r.mark_rect(114, 24, 36, 14, CellState::Occupied);
    // Garage roll-up door outline on south wall of east bay
    r.rect(114, 94, 36, 5, plaster_hi);
    r.hline(114, 149, 96, garage_dk);

    r.potted_plant(98, 76, outline, [166, 108, 72, 255], [206, 146, 102, 255], [44, 104, 52, 255], [76, 152, 76, 255], [116, 192, 98, 255]);
    r.finish()
}

// ============================================================================
// 12. OLD TRAILER — Cozy Vintage Camper, Checkered Vinyl, Dinette & Bunk
// ============================================================================
pub(super) fn build_old_trailer_room() -> (usize, usize, Vec<[u8; 4]>, PlaneGrid) {
    let mut r = RoomBuilder::new();
    let outline = [38, 34, 32, 255];
    let panel = [214, 202, 174, 255];
    let panel_hi = [232, 224, 202, 255];
    let trim = [132, 146, 148, 255];
    let floor_a = [226, 218, 198, 255];
    let floor_b = [148, 176, 166, 255];
    let rust = [176, 98, 62, 255];
    let wood = [142, 100, 64, 255];

    r.build_shell(
        outline, panel, panel_hi, trim, [96, 108, 112, 255], outline, floor_a, floor_b, [120, 128, 122, 255],
        rust, panel_hi,
    );

    // Classic retro checkered linoleum floor (walkable Ground!)
    for y in 19..95isize {
        for x in 4..156isize {
            let ck = ((x / 6) + (y / 6)) % 2 == 0;
            r.set(x, y, if ck { floor_a } else { floor_b });
        }
    }
    r.tint_rect(4, 19, 152, 3, [20, 18, 16, 36]);
    r.rect(70, 88, 20, 6, rust);
    r.stroke_rect(70, 88, 20, 6, outline);
    r.mark_rect(68, 94, 24, 6, CellState::Ground);

    // Small aluminum camper windows
    r.north_window(18, 20, [248, 250, 232, 255], [186, 222, 232, 255], trim, outline, [255, 244, 198, 28]);
    r.north_window(70, 22, [248, 250, 232, 255], [186, 222, 232, 255], trim, outline, [255, 244, 198, 28]);
    r.north_window(122, 20, [248, 250, 232, 255], [186, 222, 232, 255], trim, outline, [255, 244, 198, 28]);

    // Compact kitchenette (center-north)
    r.rect(48, 22, 64, 13, outline);
    r.rect(49, 23, 62, 11, panel_hi);
    r.rect(52, 25, 14, 7, [168, 176, 184, 255]); // sink
    r.rect(74, 25, 16, 7, [48, 46, 52, 255]); // 2-burner stove
    r.rect(96, 24, 12, 9, [218, 222, 214, 255]); // mini fridge
    r.mark_rect(48, 22, 64, 13, CellState::Occupied);

    // Bunk bed corner (west)
    draw_bed(&mut r, 10, 28, 24, 34, outline, wood, panel_hi, panel_hi, rust, [128, 66, 42, 255]);

    // Retro dinette booth (east)
    r.rect(120, 44, 26, 20, outline);
    r.rect(121, 45, 24, 18, wood);
    r.rect(125, 48, 16, 12, panel_hi);
    r.rect(120, 38, 26, 5, rust);
    r.rect(120, 65, 26, 5, rust);
    r.mark_rect(120, 38, 26, 32, CellState::Occupied);

    // Cluttered tool chest & braided mat
    r.woven_rug(54, 52, 46, 26, rust, panel_hi, [142, 98, 66, 255], trim);
    r.rect(14, 74, 22, 12, outline);
    r.rect(15, 75, 20, 10, [132, 86, 52, 255]);
    r.mark_rect(14, 74, 22, 12, CellState::Occupied);
    r.finish()
}

//! 5-room `80x50`-tile (`1280x800` px) Downtown Commercial interiors:
//! Redwood Coffee, General Store, Loggers Bar, Antique Shop & Car Dealership.

use super::canvas::{FloorStyle, HiResRoom, RoomPalette, INTERIOR_W};
use super::furniture::*;
use crate::world::CellState;

pub(super) const COFFEE_SPOTS: [(f32, f32, &str); 5] = [
    (0.15, 0.30, "Inspecting fresh-roasted beans in the Roastery"),
    (0.50, 0.30, "Ordering an espresso at the pastry bar"),
    (0.84, 0.30, "Baking croissants in the kitchen"),
    (0.26, 0.72, "Reading by the fireside lounge"),
    (0.75, 0.72, "Relaxing on the sunlit garden patio"),
];

pub(super) fn build_redwood_coffee(render_pixels: bool) -> HiResRoom {
    let mut r = HiResRoom::new(render_pixels);
    let pal = RoomPalette {
        outline: [34, 22, 18, 255],
        wall_top: [92, 56, 36, 255],
        plaster: [242, 226, 198, 255],
        plaster_hi: [252, 242, 222, 255],
        wainscot_top: [168, 112, 66, 255],
        wainscot_mid: [126, 78, 44, 255],
        wainscot_dk: [78, 46, 26, 255],
        trim: [212, 168, 86, 255],
        mat_main: [148, 54, 46, 255],
        mat_trim: [238, 198, 108, 255],
    };
    let cafe_wood = FloorStyle::Hardwood {
        a: [168, 118, 72, 255],
        b: [152, 104, 62, 255],
        grain: [112, 74, 42, 255],
    };
    let kitchen_tile = FloorStyle::CheckeredTile {
        a: [240, 234, 222, 255],
        b: [198, 184, 164, 255],
        grout: [128, 116, 102, 255],
    };
    let roastery_stone = FloorStyle::StoneTile {
        base: [132, 122, 112, 255],
        hi: [166, 154, 142, 255],
        lo: [92, 82, 74, 255],
        grout: [66, 58, 52, 255],
    };
    let patio_stone = FloorStyle::StoneTile {
        base: [188, 174, 152, 255],
        hi: [218, 206, 184, 255],
        lo: [144, 130, 112, 255],
        grout: [112, 100, 86, 255],
    };

    r.build_shell(&pal, cafe_wood);
    // Distinct room flooring
    r.fill_floor(1, 2, 24, 22, roastery_stone); // NW: Roastery & Bean Vault
    r.fill_floor(55, 2, 24, 22, kitchen_tile); // NE: Bakery Kitchen
    r.fill_floor(41, 26, 38, 23, patio_stone); // SE: Sunroom Garden Patio

    // Partitions creating 5 spacious rooms
    r.draw_h_partition(1, 79, 24, &pal);
    r.draw_v_partition(25, 2, 24, &pal);
    r.draw_v_partition(54, 2, 24, &pal);
    r.draw_v_partition(40, 26, 49, &pal);

    // Wide doorways connecting all 5 rooms cleanly
    r.carve_v_doorway(25, 11, 5, cafe_wood, &pal);
    r.carve_v_doorway(54, 11, 5, cafe_wood, &pal);
    r.carve_h_doorway(10, 24, 5, cafe_wood, &pal);
    r.carve_h_doorway(32, 24, 5, cafe_wood, &pal);
    r.carve_h_doorway(43, 24, 5, cafe_wood, &pal);
    r.carve_h_doorway(63, 24, 5, patio_stone, &pal);
    r.carve_v_doorway(40, 34, 5, cafe_wood, &pal);

    // North windows & signage
    r.north_window(5, 0, 5, [255, 250, 212, 255], [248, 228, 152, 255], pal.wainscot_mid, pal.outline, [255, 240, 175, 36]);
    r.north_window(30, 0, 6, [255, 250, 212, 255], [248, 228, 152, 255], pal.wainscot_mid, pal.outline, [255, 240, 175, 40]);
    r.north_window(44, 0, 6, [255, 250, 212, 255], [248, 228, 152, 255], pal.wainscot_mid, pal.outline, [255, 240, 175, 40]);
    r.north_window(64, 0, 6, [255, 250, 212, 255], [248, 228, 152, 255], pal.wainscot_mid, pal.outline, [255, 240, 175, 32]);
    r.room_plaque(37, 0, 6, pal.outline, [42, 32, 28, 255], pal.trim, [252, 226, 148, 255]);

    // NW: Roastery & Bean Vault
    crate_barrel_stack(&mut r, 3, 5);
    crate_barrel_stack(&mut r, 6, 5);
    crate_barrel_stack(&mut r, 3, 17);
    grocery_aisle_rack(&mut r, 11, 4, 8, 11);
    prep_island(&mut r, 11, 13, 6);
    potted_plant(&mut r, 22, 4, true);

    // N-Center: Espresso & Pastry Bar
    service_counter_h(&mut r, 29, 7, 21, [238, 228, 212, 255], [116, 72, 44, 255], pal.trim);
    espresso_station(&mut r, 32, 7);
    espresso_station(&mut r, 43, 7);
    pastry_case(&mut r, 36, 7, 5);
    cash_register(&mut r, 47, 7);
    for sx in [31, 35, 39, 43, 47] {
        bar_stool(&mut r, sx, 10, [168, 48, 46, 255]);
    }
    ornate_rug(&mut r, 31, 14, 17, 7, [142, 54, 44, 255], pal.trim, [168, 72, 58, 255], [242, 226, 198, 255]);
    bistro_set(&mut r, 29, 16, [250, 244, 232, 255], [218, 72, 72, 255]);
    bistro_set(&mut r, 48, 16, [250, 244, 232, 255], [218, 72, 72, 255]);

    // NE: Bakery Kitchen
    kitchen_stove(&mut r, 58, 4);
    kitchen_stove(&mut r, 63, 4);
    kitchen_sink(&mut r, 69, 4);
    fridge(&mut r, 74, 4);
    prep_island(&mut r, 60, 12, 9);
    crate_barrel_stack(&mut r, 74, 16);

    // SW: Fireside Reading Lounge
    fireplace_hearth(&mut r, 14, 24, 6);
    ornate_rug(&mut r, 9, 30, 16, 11, [148, 52, 42, 255], pal.trim, [176, 86, 56, 255], [242, 228, 198, 255]);
    sofa_h(&mut r, 13, 33, 8, [132, 54, 46, 255], [164, 72, 62, 255], [88, 34, 30, 255], [238, 198, 108, 255]);
    armchair(&mut r, 6, 33, [68, 118, 78, 255], [92, 148, 102, 255], [46, 82, 54, 255]);
    armchair(&mut r, 26, 33, [68, 118, 78, 255], [92, 148, 102, 255], [46, 82, 54, 255]);
    bookshelf(&mut r, 3, 28, 6);
    bookshelf(&mut r, 3, 42, 6);
    bistro_set(&mut r, 15, 42, [248, 242, 226, 255], [228, 178, 62, 255]);
    bistro_set(&mut r, 26, 42, [248, 242, 226, 255], [218, 78, 92, 255]);
    potted_plant(&mut r, 34, 45, true);

    // SE: Sunroom Garden Patio
    r.north_window(51, 24, 6, [224, 246, 255, 255], [178, 226, 248, 255], pal.wainscot_mid, pal.outline, [255, 248, 212, 34]);
    r.north_window(70, 24, 6, [224, 246, 255, 255], [178, 226, 248, 255], pal.wainscot_mid, pal.outline, [255, 248, 212, 34]);
    ornate_rug(&mut r, 52, 33, 16, 10, [64, 128, 78, 255], [228, 214, 168, 255], [88, 154, 98, 255], [244, 238, 216, 255]);
    bistro_set(&mut r, 50, 32, [244, 250, 238, 255], [238, 124, 148, 255]);
    bistro_set(&mut r, 62, 32, [244, 250, 238, 255], [238, 186, 68, 255]);
    bistro_set(&mut r, 56, 41, [244, 250, 238, 255], [126, 178, 236, 255]);
    for &(px, py) in &[(44, 45), (47, 45), (73, 45), (76, 45), (75, 29), (75, 36)] {
        potted_plant(&mut r, px, py, px >= 73);
    }
    r
}

pub(super) const GENERAL_STORE_SPOTS: [(f32, f32, &str); 5] = [
    (0.15, 0.28, "Picking ripe produce at the market"),
    (0.49, 0.28, "Browsing dry-goods aisles"),
    (0.84, 0.28, "Checking lanterns in Hardware"),
    (0.24, 0.72, "Smelling herbs in the Seed Apothecary"),
    (0.75, 0.72, "Sorting inventory in the Stockroom"),
];

pub(super) fn build_general_store(render_pixels: bool) -> HiResRoom {
    let mut r = HiResRoom::new(render_pixels);
    let pal = RoomPalette {
        outline: [32, 24, 20, 255],
        wall_top: [108, 76, 48, 255],
        plaster: [238, 228, 204, 255],
        plaster_hi: [248, 240, 222, 255],
        wainscot_top: [164, 118, 70, 255],
        wainscot_mid: [132, 90, 52, 255],
        wainscot_dk: [86, 56, 32, 255],
        trim: [218, 176, 78, 255],
        mat_main: [58, 108, 72, 255],
        mat_trim: [228, 204, 128, 255],
    };
    let oak = FloorStyle::Hardwood {
        a: [178, 134, 86, 255],
        b: [164, 120, 74, 255],
        grain: [118, 82, 48, 255],
    };
    let produce_tile = FloorStyle::CheckeredTile {
        a: [236, 232, 218, 255],
        b: [188, 208, 178, 255],
        grout: [118, 128, 112, 255],
    };
    let stock_stone = FloorStyle::StoneTile {
        base: [148, 144, 136, 255],
        hi: [180, 176, 168, 255],
        lo: [104, 100, 94, 255],
        grout: [76, 74, 70, 255],
    };

    r.build_shell(&pal, oak);
    r.fill_floor(1, 2, 24, 22, produce_tile); // NW: Produce
    r.fill_floor(41, 26, 38, 23, stock_stone); // SE: Stockroom & Office

    r.draw_h_partition(1, 79, 24, &pal);
    r.draw_v_partition(25, 2, 24, &pal);
    r.draw_v_partition(54, 2, 24, &pal);
    r.draw_v_partition(40, 26, 49, &pal);

    r.carve_v_doorway(25, 11, 5, oak, &pal);
    r.carve_v_doorway(54, 11, 5, oak, &pal);
    r.carve_h_doorway(10, 24, 5, oak, &pal);
    r.carve_h_doorway(31, 24, 5, oak, &pal);
    r.carve_h_doorway(43, 24, 5, oak, &pal);
    r.carve_h_doorway(63, 24, 5, stock_stone, &pal);
    r.carve_v_doorway(40, 35, 5, oak, &pal);

    r.north_window(34, 0, 6, [255, 250, 208, 255], [245, 226, 152, 255], pal.wainscot_mid, pal.outline, [255, 242, 176, 34]);
    r.room_plaque(6, 0, 8, pal.outline, [56, 98, 62, 255], pal.trim, [248, 242, 212, 255]);
    r.room_plaque(60, 0, 8, pal.outline, [78, 56, 38, 255], pal.trim, [248, 224, 134, 255]);

    // NW: Produce & Fresh Market
    grocery_aisle_rack(&mut r, 3, 5, 8, 2);
    grocery_aisle_rack(&mut r, 14, 5, 8, 5);
    prep_island(&mut r, 4, 14, 6);
    prep_island(&mut r, 14, 14, 6);
    fridge(&mut r, 21, 18);

    // N-Center: Dry-Goods Aisles & Checkout
    service_counter_h(&mut r, 31, 5, 17, [224, 198, 152, 255], [122, 82, 48, 255], pal.trim);
    cash_register(&mut r, 35, 5);
    cash_register(&mut r, 44, 5);
    grocery_aisle_rack(&mut r, 29, 13, 8, 7);
    grocery_aisle_rack(&mut r, 42, 13, 8, 13);
    ornate_rug(&mut r, 35, 18, 9, 5, [62, 108, 74, 255], pal.trim, [88, 138, 96, 255], [238, 228, 204, 255]);

    // NE: Hardware & Outdoors Corner
    grocery_aisle_rack(&mut r, 57, 4, 10, 19);
    glass_display_case(&mut r, 69, 4, 7, [238, 188, 62, 255]);
    crate_barrel_stack(&mut r, 58, 14);
    crate_barrel_stack(&mut r, 72, 14);
    prep_island(&mut r, 63, 14, 6);

    // SW: Seed & Garden Apothecary
    bookshelf(&mut r, 3, 28, 7);
    bookshelf(&mut r, 14, 28, 7);
    bistro_set(&mut r, 10, 38, [236, 246, 228, 255], [88, 168, 76, 255]);
    bistro_set(&mut r, 24, 38, [236, 246, 228, 255], [238, 178, 62, 255]);
    for &(px, py) in &[(4, 45), (7, 45), (32, 30), (35, 30), (34, 45)] {
        potted_plant(&mut r, px, py, true);
    }

    // SE: Stockroom & Manager's Office
    for &cx in &[46, 52, 58, 72] {
        crate_barrel_stack(&mut r, cx, 30);
    }
    office_desk(&mut r, 64, 40, true);
    bookshelf(&mut r, 71, 40, 5);
    grocery_aisle_rack(&mut r, 45, 42, 12, 29);
    r
}

pub(super) const LOGGERS_BAR_SPOTS: [(f32, f32, &str); 5] = [
    (0.18, 0.30, "Sharing stories at the mahogany bar"),
    (0.80, 0.28, "Lining up a shot in the Billiards Parlor"),
    (0.20, 0.72, "Playing music on the folk stage"),
    (0.50, 0.72, "Cozying up in a hearth booth"),
    (0.82, 0.72, "Checking barrels in the keg cellar"),
];

/// The bar's counter and what stands on it.
fn bar_counter(r: &mut HiResRoom, trim: [u8; 4]) {
    service_counter_h(r, 5, 9, 24, [156, 88, 48, 255], [90, 50, 28, 255], trim);
    beer_tap_tower(r, 10, 9);
    beer_tap_tower(r, 17, 9);
    beer_tap_tower(r, 24, 9);
    cash_register(r, 27, 9);
    menu_board(r);
}

/// Larry's menu, chalked up on a board on the counter.
fn menu_board(r: &mut HiResRoom) {
    if !r.render_pixels {
        return;
    }
    let (x, y, w, h) = crate::village::bar::MENU_BOARD;
    let (wood, wood_hi) = ([176, 118, 62, 255], [214, 158, 92, 255]);
    r.tint_rect_px(x + 2, y + h, w - 2, 3, [16, 10, 8, 90]);
    for foot in [x + 4, x + w - 8] {
        r.rect_px(foot, y + h - 1, 4, 4, OUT);
    }
    r.rect_px(x, y, w, h, OUT);
    r.rect_px(x + 1, y + 1, w - 2, h - 2, wood);
    r.hline_px(x + 1, x + w - 2, y + 1, wood_hi);
    r.rect_px(x + 3, y + 3, w - 6, h - 6, [30, 44, 40, 255]);
    r.stroke_rect_px(x + 3, y + 3, w - 6, h - 6, [20, 30, 28, 255]);
    let (dots, tw) = crate::village::sign_dots("MENU");
    for (dx, dy) in dots {
        r.rect_px(x + (w - tw * 2) / 2 + dx * 2, y + 6 + dy * 2, 2, 2, [250, 246, 226, 255]);
    }
    for (i, col) in [[255, 208, 98, 255], [198, 226, 214, 255], [240, 154, 140, 255]].into_iter().enumerate() {
        let ly = y + 19 + i as isize * 3;
        r.hline_px(x + 7, x + 22 + (i as isize * 5) % 7, ly, col);
        r.hline_px(x + w - 12, x + w - 8, ly, [250, 246, 226, 255]);
    }
}

/// Just the front of the bar (counter, taps, till and menu) with nothing round it, to be drawn
/// over whoever's behind it: where it goes in the room's picture, its size, and its pixels.
pub fn bar_front() -> ((usize, usize), (usize, usize), Vec<[u8; 4]>) {
    let (x0, y0, w, h) = (5 * 16, 112, 24 * 16, 9 * 16 + 30 - 112);
    let mut r = HiResRoom::new(true);
    r.px.fill([0; 4]);
    bar_counter(&mut r, [228, 178, 66, 255]);
    let px = (y0..y0 + h).flat_map(|y| r.px[y * INTERIOR_W + x0..y * INTERIOR_W + x0 + w].to_vec()).collect();
    ((x0, y0), (w, h), px)
}

pub(super) fn build_loggers_bar(render_pixels: bool) -> HiResRoom {
    let mut r = HiResRoom::new(render_pixels);
    let pal = RoomPalette {
        outline: [26, 16, 14, 255],
        wall_top: [78, 48, 30, 255],
        plaster: [118, 78, 48, 255],
        plaster_hi: [148, 102, 66, 255],
        wainscot_top: [228, 178, 66, 255],
        wainscot_mid: [90, 56, 34, 255],
        wainscot_dk: [60, 36, 22, 255],
        trim: [228, 178, 66, 255],
        mat_main: [148, 42, 42, 255],
        mat_trim: [238, 212, 142, 255],
    };
    let pub_wood = FloorStyle::Hardwood {
        a: [130, 86, 52, 255],
        b: [116, 76, 44, 255],
        grain: [82, 50, 30, 255],
    };
    let billiards_carpet = FloorStyle::Carpet {
        main: [36, 86, 58, 255],
        pattern: [46, 106, 72, 255],
        accent: [218, 178, 72, 255],
    };
    let cellar_stone = FloorStyle::StoneTile {
        base: [108, 102, 98, 255],
        hi: [138, 132, 126, 255],
        lo: [74, 70, 68, 255],
        grout: [52, 48, 46, 255],
    };

    r.build_shell(&pal, pub_wood);
    r.fill_floor(41, 2, 38, 22, billiards_carpet); // NE: Billiards Parlor
    r.fill_floor(55, 26, 24, 23, cellar_stone); // SE: Tavern Kitchen & Keg Cellar

    r.draw_h_partition(1, 79, 24, &pal);
    r.draw_v_partition(40, 2, 24, &pal);
    r.draw_v_partition(27, 26, 49, &pal);
    r.draw_v_partition(54, 26, 49, &pal);

    r.carve_v_doorway(40, 11, 5, pub_wood, &pal);
    r.carve_h_doorway(14, 24, 5, pub_wood, &pal);
    r.carve_h_doorway(34, 24, 5, pub_wood, &pal);
    r.carve_h_doorway(44, 24, 5, billiards_carpet, &pal);
    r.carve_h_doorway(63, 24, 5, cellar_stone, &pal);
    r.carve_v_doorway(27, 35, 5, pub_wood, &pal);
    r.carve_v_doorway(54, 35, 5, pub_wood, &pal);

    r.room_plaque(15, 0, 8, pal.outline, [34, 22, 36, 255], [255, 92, 68, 255], [92, 206, 255, 255]);
    r.room_plaque(56, 0, 7, pal.outline, [34, 56, 42, 255], pal.trim, [255, 232, 138, 255]);

    // NW: Main Taproom & Mahogany Bar
    grocery_aisle_rack(&mut r, 5, 3, 22, 31); // back-bar bottles
    bar_counter(&mut r, pal.trim);
    for (sx, sy) in crate::village::bar::STOOLS {
        bar_stool(&mut r, sx as isize, sy as isize, [158, 42, 42, 255]);
    }
    diner_booth(&mut r, 5, 17, [142, 38, 38, 255], pal.wainscot_mid);
    diner_booth(&mut r, 29, 17, [142, 38, 38, 255], pal.wainscot_mid);
    potted_plant(&mut r, 36, 5, true);

    // NE: Billiards & Darts Parlor
    pool_table(&mut r, 46, 6);
    pool_table(&mut r, 62, 6);
    pool_table(&mut r, 54, 15);
    diner_booth(&mut r, 44, 16, [126, 42, 38, 255], pal.wainscot_mid);
    bar_stool(&mut r, 73, 15, [158, 42, 42, 255]);
    bar_stool(&mut r, 73, 18, [158, 42, 42, 255]);
    wall_painting(&mut r, 45, 0, 5, 2);

    // SW: Live Folk Stage & Dance Floor
    music_stage(&mut r, 3, 28, 20, 7);
    ornate_rug(&mut r, 5, 37, 16, 9, [148, 44, 42, 255], pal.trim, [176, 68, 52, 255], [238, 224, 194, 255]);
    bistro_set(&mut r, 4, 43, [238, 226, 202, 255], [228, 122, 52, 255]);
    bistro_set(&mut r, 19, 43, [238, 226, 202, 255], [228, 122, 52, 255]);

    // Center-South: Hearth Vestibule & Booths
    fireplace_hearth(&mut r, 38, 24, 6);
    diner_booth(&mut r, 31, 32, [142, 38, 38, 255], pal.wainscot_mid);
    diner_booth(&mut r, 47, 32, [142, 38, 38, 255], pal.wainscot_mid);
    ornate_rug(&mut r, 35, 39, 12, 6, [142, 42, 42, 255], pal.trim, [172, 68, 54, 255], [238, 224, 194, 255]);

    // SE: Tavern Kitchen & Keg Cellar
    kitchen_stove(&mut r, 58, 28);
    kitchen_sink(&mut r, 65, 28);
    fridge(&mut r, 73, 28);
    prep_island(&mut r, 59, 36, 7);
    crate_barrel_stack(&mut r, 71, 36);
    crate_barrel_stack(&mut r, 71, 42);
    crate_barrel_stack(&mut r, 59, 43);
    r
}

pub(super) const ANTIQUE_SHOP_SPOTS: [(f32, f32, &str); 5] = [
    (0.16, 0.30, "Examining curios in the Grand Gallery"),
    (0.50, 0.30, "Listening to chimes in the Watchmaker Salon"),
    (0.84, 0.30, "Admiring heirloom sofas in the Showroom"),
    (0.24, 0.72, "Browsing atlases in the Rare Books Vault"),
    (0.75, 0.72, "Restoring brassware in the Workshop"),
];

pub(super) fn build_antique_shop(render_pixels: bool) -> HiResRoom {
    let mut r = HiResRoom::new(render_pixels);
    let pal = RoomPalette {
        outline: [32, 20, 22, 255],
        wall_top: [82, 48, 44, 255],
        plaster: [132, 68, 72, 255],
        plaster_hi: [158, 92, 94, 255],
        wainscot_top: [222, 182, 86, 255],
        wainscot_mid: [94, 58, 38, 255],
        wainscot_dk: [62, 36, 24, 255],
        trim: [222, 182, 86, 255],
        mat_main: [98, 44, 68, 255],
        mat_trim: [222, 182, 86, 255],
    };
    let parquet = FloorStyle::Hardwood {
        a: [148, 102, 64, 255],
        b: [128, 86, 52, 255],
        grain: [86, 54, 34, 255],
    };
    let velvet = FloorStyle::Carpet {
        main: [96, 38, 46, 255],
        pattern: [124, 52, 58, 255],
        accent: [222, 182, 86, 255],
    };
    let workshop_wood = FloorStyle::DeckPlanks {
        a: [138, 102, 68, 255],
        b: [124, 88, 58, 255],
        seam: [78, 52, 34, 255],
    };

    r.build_shell(&pal, parquet);
    r.fill_floor(26, 2, 28, 22, velvet); // N-Center: Watchmaker Salon
    r.fill_floor(41, 26, 38, 23, workshop_wood); // SE: Restoration Workshop

    r.draw_h_partition(1, 79, 24, &pal);
    r.draw_v_partition(25, 2, 24, &pal);
    r.draw_v_partition(54, 2, 24, &pal);
    r.draw_v_partition(40, 26, 49, &pal);

    r.carve_v_doorway(25, 11, 5, parquet, &pal);
    r.carve_v_doorway(54, 11, 5, parquet, &pal);
    r.carve_h_doorway(11, 24, 5, parquet, &pal);
    r.carve_h_doorway(32, 24, 5, velvet, &pal);
    r.carve_h_doorway(43, 24, 5, velvet, &pal);
    r.carve_h_doorway(63, 24, 5, workshop_wood, &pal);
    r.carve_v_doorway(40, 35, 5, parquet, &pal);

    r.north_window(5, 0, 5, [255, 246, 208, 255], [228, 206, 156, 255], pal.wainscot_mid, pal.outline, [255, 232, 170, 28]);
    r.north_window(64, 0, 5, [255, 246, 208, 255], [228, 206, 156, 255], pal.wainscot_mid, pal.outline, [255, 232, 170, 28]);
    wall_painting(&mut r, 14, 0, 6, 1);
    wall_painting(&mut r, 36, 0, 7, 0);
    r.room_plaque(56, 0, 6, pal.outline, [46, 30, 28, 255], pal.trim, [246, 224, 142, 255]);

    // NW: Grand Curio Gallery
    glass_display_case(&mut r, 4, 6, 7, [142, 222, 202, 255]);
    glass_display_case(&mut r, 14, 6, 7, [238, 194, 86, 255]);
    glass_display_case(&mut r, 4, 15, 7, [218, 128, 168, 255]);
    grandfather_clock(&mut r, 22, 4);
    potted_plant(&mut r, 22, 19, true);

    // N-Center: Clock & Watchmaker Salon
    for gx in [28, 33, 47, 51] {
        grandfather_clock(&mut r, gx, 4);
    }
    service_counter_h(&mut r, 32, 10, 15, [224, 212, 188, 255], [108, 66, 38, 255], pal.trim);
    cash_register(&mut r, 38, 10);
    glass_display_case(&mut r, 34, 16, 10, [244, 208, 86, 255]);

    // NE: Vintage Furniture Showroom
    ornate_rug(&mut r, 58, 6, 18, 14, [72, 46, 86, 255], pal.trim, [112, 68, 128, 255], [242, 228, 198, 255]);
    sofa_h(&mut r, 62, 7, 9, [78, 122, 92, 255], [104, 152, 118, 255], [52, 84, 62, 255], pal.trim);
    armchair(&mut r, 59, 13, [142, 58, 68, 255], [174, 82, 92, 255], [96, 38, 46, 255]);
    armchair(&mut r, 72, 13, [142, 58, 68, 255], [174, 82, 92, 255], [96, 38, 46, 255]);
    wardrobe(&mut r, 59, 18);

    // SW: Rare Books & Maps Vault
    bookshelf(&mut r, 3, 28, 8);
    bookshelf(&mut r, 15, 28, 8);
    bookshelf(&mut r, 3, 35, 8);
    bookshelf(&mut r, 3, 42, 8);
    ornate_rug(&mut r, 16, 34, 18, 11, [68, 92, 122, 255], pal.trim, [88, 118, 152, 255], [238, 226, 198, 255]);
    banquet_table(&mut r, 19, 37, 11, 4, [118, 74, 42, 255], [238, 226, 198, 255], false);

    // SE: Restoration Workshop & Appraisal Office
    office_desk(&mut r, 66, 29, true);
    prep_island(&mut r, 46, 30, 8);
    prep_island(&mut r, 46, 40, 8);
    crate_barrel_stack(&mut r, 72, 41);
    crate_barrel_stack(&mut r, 62, 41);
    glass_display_case(&mut r, 66, 34, 8, [224, 182, 92, 255]);
    r
}

pub(super) const CAR_DEALERSHIP_SPOTS: [(f32, f32, &str); 5] = [
    (0.14, 0.30, "Relaxing in the customer waiting lounge"),
    (0.49, 0.32, "Admiring glossy coupes in the Showroom"),
    (0.84, 0.30, "Reviewing financing in the Sales Office"),
    (0.24, 0.72, "Inspecting a lift bay in the Service Garage"),
    (0.75, 0.72, "Picking up spare parts at the counter"),
];

pub(super) fn build_car_dealership(render_pixels: bool) -> HiResRoom {
    let mut r = HiResRoom::new(render_pixels);
    let pal = RoomPalette {
        outline: [28, 34, 44, 255],
        wall_top: [62, 74, 92, 255],
        plaster: [228, 234, 240, 255],
        plaster_hi: [246, 250, 254, 255],
        wainscot_top: [44, 88, 168, 255],
        wainscot_mid: [188, 196, 206, 255],
        wainscot_dk: [122, 132, 146, 255],
        trim: [238, 196, 62, 255],
        mat_main: [44, 88, 168, 255],
        mat_trim: [248, 212, 72, 255],
    };
    let terrazzo = FloorStyle::Terrazzo {
        base: [222, 228, 234, 255],
        speck_a: [176, 186, 198, 255],
        speck_b: [142, 164, 192, 255],
    };
    let garage = FloorStyle::StoneTile {
        base: [122, 128, 134, 255],
        hi: [148, 154, 162, 255],
        lo: [92, 98, 104, 255],
        grout: [72, 76, 82, 255],
    };
    let office_carpet = FloorStyle::Carpet {
        main: [58, 78, 112, 255],
        pattern: [72, 96, 134, 255],
        accent: [212, 184, 92, 255],
    };

    r.build_shell(&pal, terrazzo);
    r.fill_floor(1, 2, 21, 22, office_carpet); // NW: Waiting Lounge
    r.fill_floor(58, 2, 21, 22, office_carpet); // NE: Sales Offices
    r.fill_floor(1, 26, 39, 23, garage); // SW: Service Garage

    r.draw_h_partition(1, 79, 24, &pal);
    r.draw_v_partition(22, 2, 24, &pal);
    r.draw_v_partition(57, 2, 24, &pal);
    r.draw_v_partition(40, 26, 49, &pal);

    r.carve_v_doorway(22, 11, 5, terrazzo, &pal);
    r.carve_v_doorway(57, 11, 5, terrazzo, &pal);
    r.carve_h_doorway(9, 24, 5, garage, &pal);
    r.carve_h_doorway(31, 24, 5, terrazzo, &pal);
    r.carve_h_doorway(44, 24, 5, terrazzo, &pal);
    r.carve_h_doorway(65, 24, 5, terrazzo, &pal);
    r.carve_v_doorway(40, 35, 5, terrazzo, &pal);

    r.north_window(25, 0, 8, [224, 244, 255, 255], [164, 214, 242, 255], [96, 112, 132, 255], pal.outline, [224, 244, 255, 36]);
    r.north_window(46, 0, 8, [224, 244, 255, 255], [164, 214, 242, 255], [96, 112, 132, 255], pal.outline, [224, 244, 255, 36]);
    r.room_plaque(35, 0, 10, pal.outline, [44, 88, 168, 255], [248, 248, 248, 255], [248, 212, 72, 255]);

    // NW: Customer Waiting Lounge
    sofa_h(&mut r, 4, 6, 8, [56, 82, 128, 255], [78, 108, 162, 255], [38, 56, 92, 255], pal.trim);
    armchair(&mut r, 15, 6, [56, 82, 128, 255], [78, 108, 162, 255], [38, 56, 92, 255]);
    tv_console(&mut r, 6, 17);
    bistro_set(&mut r, 15, 16, [246, 248, 252, 255], [44, 88, 168, 255]);
    potted_plant(&mut r, 3, 21, true);

    // N-Center: Grand Glass Showroom (3 shiny cars!)
    showroom_car(&mut r, 26, 6, [206, 52, 46, 255], [248, 128, 118, 255], true);
    showroom_car(&mut r, 46, 6, [46, 126, 198, 255], [134, 198, 248, 255], false);
    showroom_car(&mut r, 36, 16, [42, 156, 102, 255], [132, 224, 172, 255], true);
    potted_plant(&mut r, 24, 19, true);
    potted_plant(&mut r, 54, 19, true);

    // NE: Sales & Financing Offices
    office_desk(&mut r, 62, 6, true);
    office_desk(&mut r, 72, 6, true);
    office_desk(&mut r, 62, 16, true);
    office_desk(&mut r, 72, 16, true);
    bookshelf(&mut r, 68, 2, 6);

    // SW: Mechanic Service Garage
    hydraulic_lift_bay(&mut r, 4, 29);
    showroom_car(&mut r, 4, 30, [224, 174, 52, 255], [252, 224, 124, 255], true);
    hydraulic_lift_bay(&mut r, 24, 29);
    prep_island(&mut r, 5, 41, 10);
    crate_barrel_stack(&mut r, 26, 41);
    crate_barrel_stack(&mut r, 32, 41);
    // Garage tire stack markers
    r.mark_tiles(35, 30, 3, 2, CellState::Occupied);

    // SE: Parts Counter & Tire Storage
    service_counter_h(&mut r, 46, 30, 18, [222, 228, 236, 255], [44, 88, 168, 255], pal.trim);
    cash_register(&mut r, 52, 30);
    grocery_aisle_rack(&mut r, 46, 38, 11, 41);
    grocery_aisle_rack(&mut r, 62, 38, 11, 47);
    grocery_aisle_rack(&mut r, 62, 44, 11, 53);
    potted_plant(&mut r, 75, 29, true);
    r
}

pub(super) const GUN_SHOP_SPOTS: [(f32, f32, &str); 5] = [
    (0.16, 0.28, "Inspecting gear in the Supply Vault"),
    (0.50, 0.30, "Browsing behind the main glass counter"),
    (0.84, 0.28, "Tuning sights at the Gunsmith bench"),
    (0.24, 0.72, "Checking targets in the safety lounge"),
    (0.75, 0.72, "Trying out camping & fishing gear"),
];

pub(super) fn build_gun_shop(render_pixels: bool) -> HiResRoom {
    let mut r = HiResRoom::new(render_pixels);
    let pal = RoomPalette {
        outline: [28, 24, 20, 255],
        wall_top: [62, 72, 46, 255],
        plaster: [192, 180, 152, 255],
        plaster_hi: [216, 204, 174, 255],
        wainscot_top: [134, 92, 54, 255],
        wainscot_mid: [94, 62, 36, 255],
        wainscot_dk: [58, 38, 22, 255],
        trim: [226, 118, 44, 255],
        mat_main: [78, 92, 58, 255],
        mat_trim: [226, 124, 48, 255],
    };
    let pine = FloorStyle::Hardwood {
        a: [136, 102, 68, 255],
        b: [120, 88, 58, 255],
        grain: [82, 58, 36, 255],
    };
    let concrete = FloorStyle::StoneTile {
        base: [118, 120, 122, 255],
        hi: [148, 150, 152, 255],
        lo: [86, 88, 90, 255],
        grout: [64, 66, 68, 255],
    };
    let deck = FloorStyle::DeckPlanks {
        a: [162, 124, 82, 255],
        b: [146, 110, 72, 255],
        seam: [98, 72, 46, 255],
    };

    r.build_shell(&pal, pine);
    r.fill_floor(1, 2, 24, 22, concrete); // NW: Gear Vault
    r.fill_floor(55, 2, 24, 22, concrete); // NE: Gunsmith Workshop
    r.fill_floor(41, 26, 38, 23, deck); // SE: Outfitter Wing

    r.draw_h_partition(1, 79, 24, &pal);
    r.draw_v_partition(25, 2, 24, &pal);
    r.draw_v_partition(54, 2, 24, &pal);
    r.draw_v_partition(40, 26, 49, &pal);

    r.carve_v_doorway(25, 11, 5, pine, &pal);
    r.carve_v_doorway(54, 11, 5, concrete, &pal);
    r.carve_h_doorway(11, 24, 5, pine, &pal);
    r.carve_h_doorway(31, 24, 5, pine, &pal);
    r.carve_h_doorway(43, 24, 5, pine, &pal);
    r.carve_h_doorway(63, 24, 5, deck, &pal);
    r.carve_v_doorway(40, 35, 5, pine, &pal);

    r.north_window(30, 0, 6, [238, 226, 192, 255], [198, 178, 134, 255], pal.wainscot_mid, pal.outline, [236, 206, 134, 28]);
    r.north_window(44, 0, 6, [238, 226, 192, 255], [198, 178, 134, 255], pal.wainscot_mid, pal.outline, [236, 206, 134, 28]);
    r.room_plaque(37, 0, 6, pal.outline, [62, 72, 46, 255], pal.trim, [248, 228, 186, 255]);

    // NW: Supply & Ammo Vault
    locker_bank(&mut r, 3, 4, 12, [74, 84, 58, 255]);
    crate_barrel_stack(&mut r, 18, 5);
    crate_barrel_stack(&mut r, 4, 16);
    grocery_aisle_rack(&mut r, 11, 14, 9, 17);

    // N-Center: Main Display Counter & Trophy Hall
    service_counter_h(&mut r, 29, 7, 21, [206, 198, 178, 255], [78, 92, 58, 255], pal.trim);
    cash_register(&mut r, 39, 7);
    ornate_rug(&mut r, 31, 14, 17, 7, [126, 54, 40, 255], pal.trim, [158, 72, 52, 255], [232, 214, 178, 255]);
    crate_barrel_stack(&mut r, 27, 18);
    potted_plant(&mut r, 50, 19, true);

    // NE: Gunsmith Workshop
    prep_island(&mut r, 58, 6, 11);
    prep_island(&mut r, 58, 15, 11);
    locker_bank(&mut r, 72, 4, 10, [92, 96, 102, 255]);
    crate_barrel_stack(&mut r, 73, 18);

    // SW: Safety & Trophy Lounge
    fireplace_hearth(&mut r, 14, 24, 6);
    ornate_rug(&mut r, 8, 30, 18, 11, [78, 92, 58, 255], pal.trim, [106, 122, 78, 255], [236, 224, 194, 255]);
    sofa_h(&mut r, 13, 33, 8, [122, 78, 48, 255], [154, 102, 66, 255], [82, 50, 30, 255], [226, 124, 48, 255]);
    armchair(&mut r, 6, 33, [78, 92, 58, 255], [108, 124, 82, 255], [52, 62, 38, 255]);
    bookshelf(&mut r, 3, 41, 7);
    park_bench(&mut r, 26, 40, 9);

    // SE: Camping & Fishing Outfitter
    grocery_aisle_rack(&mut r, 46, 30, 11, 31);
    grocery_aisle_rack(&mut r, 62, 30, 11, 37);
    banquet_table(&mut r, 48, 40, 12, 3, [122, 78, 44, 255], [226, 124, 48, 255], false);
    crate_barrel_stack(&mut r, 69, 41);
    potted_plant(&mut r, 75, 29, true);
    r
}

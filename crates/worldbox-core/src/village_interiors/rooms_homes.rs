//! 5-room `80x50`-tile (`1280x800` px) Residential Homes & legacy Boatwright Shop interiors:
//! Craftsman House, Yellow Cottage, Ranch House, Old Trailer & Boatwright Shop.

use super::canvas::{FloorStyle, HiResRoom, RoomPalette};
use super::furniture::*;

pub(super) const CRAFTSMAN_SPOTS: [(f32, f32, &str); 5] = [
    (0.16, 0.28, "Resting in the Master Bedroom"),
    (0.50, 0.30, "Warming by the river-stone fireplace"),
    (0.84, 0.28, "Cooking in the Country Kitchen"),
    (0.24, 0.72, "Reading in the Woodworking Study"),
    (0.75, 0.72, "Relaxing on the sunlit porch & bath wing"),
];

pub(super) fn build_craftsman_house(render_pixels: bool) -> HiResRoom {
    let mut r = HiResRoom::new(render_pixels);
    let pal = RoomPalette {
        outline: [34, 24, 18, 255],
        wall_top: [88, 58, 36, 255],
        plaster: [134, 152, 122, 255],
        plaster_hi: [162, 180, 148, 255],
        wainscot_top: [168, 114, 68, 255],
        wainscot_mid: [122, 78, 44, 255],
        wainscot_dk: [78, 48, 28, 255],
        trim: [224, 184, 92, 255],
        mat_main: [148, 68, 46, 255],
        mat_trim: [238, 206, 128, 255],
    };
    let oak = FloorStyle::Hardwood {
        a: [164, 114, 68, 255],
        b: [148, 100, 58, 255],
        grain: [106, 68, 38, 255],
    };
    let kitchen_tile = FloorStyle::CheckeredTile {
        a: [242, 236, 224, 255],
        b: [198, 188, 168, 255],
        grout: [126, 118, 104, 255],
    };
    let porch = FloorStyle::DeckPlanks {
        a: [182, 138, 92, 255],
        b: [166, 124, 80, 255],
        seam: [112, 80, 48, 255],
    };

    r.build_shell(&pal, oak);
    r.fill_floor(55, 2, 24, 22, kitchen_tile); // NE: Country Kitchen
    r.fill_floor(41, 26, 38, 23, porch); // SE: Sun Porch & Bath

    r.draw_h_partition(1, 79, 24, &pal);
    r.draw_v_partition(25, 2, 24, &pal);
    r.draw_v_partition(54, 2, 24, &pal);
    r.draw_v_partition(40, 26, 49, &pal);

    r.carve_v_doorway(25, 11, 5, oak, &pal);
    r.carve_v_doorway(54, 11, 5, kitchen_tile, &pal);
    r.carve_h_doorway(11, 24, 5, oak, &pal);
    r.carve_h_doorway(31, 24, 5, oak, &pal);
    r.carve_h_doorway(43, 24, 5, oak, &pal);
    r.carve_h_doorway(63, 24, 5, porch, &pal);
    r.carve_v_doorway(40, 35, 5, oak, &pal);

    r.north_window(5, 0, 5, [255, 250, 216, 255], [222, 238, 208, 255], pal.wainscot_mid, pal.outline, [255, 242, 188, 28]);
    r.north_window(66, 0, 5, [255, 250, 216, 255], [222, 238, 208, 255], pal.wainscot_mid, pal.outline, [255, 242, 188, 28]);
    fireplace_hearth(&mut r, 37, 0, 6);

    // NW: Master Bedroom
    bed_king(&mut r, 10, 5, [156, 58, 48, 255], [224, 146, 98, 255]);
    nightstand(&mut r, 8, 5);
    nightstand(&mut r, 15, 5);
    wardrobe(&mut r, 3, 14);
    ornate_rug(&mut r, 9, 11, 10, 7, [78, 106, 74, 255], pal.trim, [112, 142, 102, 255], [238, 224, 194, 255]);

    // N-Center: Living Room
    ornate_rug(&mut r, 31, 6, 18, 11, [148, 58, 44, 255], pal.trim, [182, 86, 62, 255], [244, 232, 206, 255]);
    sofa_h(&mut r, 36, 10, 8, [68, 92, 62, 255], [96, 126, 86, 255], [46, 64, 42, 255], [232, 186, 92, 255]);
    armchair(&mut r, 29, 10, [142, 72, 48, 255], [176, 98, 68, 255], [98, 48, 32, 255]);
    armchair(&mut r, 49, 10, [142, 72, 48, 255], [176, 98, 68, 255], [98, 48, 32, 255]);
    bistro_set(&mut r, 38, 17, [246, 240, 226, 255], [224, 138, 62, 255]);

    // NE: Country Kitchen & Breakfast Nook
    kitchen_stove(&mut r, 58, 4);
    kitchen_sink(&mut r, 65, 4);
    fridge(&mut r, 74, 4);
    prep_island(&mut r, 59, 12, 9);
    banquet_table(&mut r, 68, 16, 8, 3, [126, 80, 44, 255], [248, 242, 226, 255], true);

    // SW: Woodworking Study & Den
    bookshelf(&mut r, 3, 28, 9);
    office_desk(&mut r, 16, 29, true);
    prep_island(&mut r, 5, 40, 10);
    crate_barrel_stack(&mut r, 22, 41);
    armchair(&mut r, 30, 31, [92, 118, 84, 255], [122, 152, 112, 255], [64, 82, 58, 255]);
    potted_plant(&mut r, 35, 44, true);

    // SE: Sun Porch & Full Bath
    bathtub(&mut r, 72, 28);
    vanity_sink(&mut r, 66, 28);
    toilet(&mut r, 75, 40);
    sofa_h(&mut r, 46, 31, 8, [186, 132, 78, 255], [218, 164, 106, 255], [134, 88, 48, 255], [248, 242, 224, 255]);
    bistro_set(&mut r, 52, 41, [248, 244, 232, 255], [228, 118, 82, 255]);
    potted_plant(&mut r, 44, 44, true);
    r
}

pub(super) const COTTAGE_SPOTS: [(f32, f32, &str); 5] = [
    (0.16, 0.28, "Baking tarts in the sunlit Country Kitchen"),
    (0.50, 0.30, "Curled up in the floral parlor"),
    (0.84, 0.28, "Watering herbs in the Conservatory"),
    (0.24, 0.72, "Resting under the patchwork quilt"),
    (0.75, 0.72, "Sewing quilts in the studio wing"),
];

pub(super) fn build_yellow_cottage(render_pixels: bool) -> HiResRoom {
    let mut r = HiResRoom::new(render_pixels);
    let pal = RoomPalette {
        outline: [42, 34, 28, 255],
        wall_top: [148, 128, 72, 255],
        plaster: [250, 238, 186, 255],
        plaster_hi: [255, 248, 212, 255],
        wainscot_top: [248, 244, 232, 255],
        wainscot_mid: [232, 224, 206, 255],
        wainscot_dk: [188, 178, 158, 255],
        trim: [228, 188, 78, 255],
        mat_main: [186, 86, 108, 255],
        mat_trim: [252, 244, 212, 255],
    };
    let honey = FloorStyle::Hardwood {
        a: [204, 158, 98, 255],
        b: [188, 142, 86, 255],
        grain: [142, 102, 58, 255],
    };
    let sage_tile = FloorStyle::CheckeredTile {
        a: [246, 246, 238, 255],
        b: [188, 216, 188, 255],
        grout: [128, 148, 128, 255],
    };

    r.build_shell(&pal, honey);
    r.fill_floor(1, 2, 24, 22, sage_tile); // NW: Country Kitchen
    r.fill_floor(55, 2, 24, 22, sage_tile); // NE: Conservatory

    r.draw_h_partition(1, 79, 24, &pal);
    r.draw_v_partition(25, 2, 24, &pal);
    r.draw_v_partition(54, 2, 24, &pal);
    r.draw_v_partition(40, 26, 49, &pal);

    r.carve_v_doorway(25, 11, 5, honey, &pal);
    r.carve_v_doorway(54, 11, 5, sage_tile, &pal);
    r.carve_h_doorway(11, 24, 5, honey, &pal);
    r.carve_h_doorway(31, 24, 5, honey, &pal);
    r.carve_h_doorway(43, 24, 5, honey, &pal);
    r.carve_h_doorway(63, 24, 5, sage_tile, &pal);
    r.carve_v_doorway(40, 35, 5, honey, &pal);

    r.north_window(6, 0, 5, [255, 252, 228, 255], [198, 234, 248, 255], [248, 246, 238, 255], pal.outline, [255, 244, 182, 34]);
    r.north_window(60, 0, 12, [255, 252, 228, 255], [198, 234, 248, 255], [248, 246, 238, 255], pal.outline, [255, 248, 198, 36]);
    fireplace_hearth(&mut r, 37, 0, 6);

    // NW: Sunlit Country Kitchen
    kitchen_stove(&mut r, 4, 4);
    kitchen_sink(&mut r, 11, 4);
    fridge(&mut r, 19, 4);
    prep_island(&mut r, 6, 13, 9);
    banquet_table(&mut r, 16, 17, 7, 3, [148, 102, 58, 255], [252, 246, 232, 255], true);

    // N-Center: Cozy Floral Parlor
    ornate_rug(&mut r, 31, 6, 18, 11, [202, 112, 126, 255], [248, 236, 196, 255], [228, 152, 164, 255], [252, 246, 236, 255]);
    sofa_h(&mut r, 36, 10, 8, [108, 152, 112, 255], [138, 184, 142, 255], [76, 112, 80, 255], [248, 228, 128, 255]);
    armchair(&mut r, 29, 10, [218, 142, 152, 255], [244, 176, 184, 255], [164, 96, 104, 255]);
    armchair(&mut r, 49, 10, [218, 142, 152, 255], [244, 176, 184, 255], [164, 96, 104, 255]);

    // NE: Garden Conservatory Sunroom
    for &(px, py) in &[(58, 5), (63, 5), (68, 5), (73, 5), (58, 16), (73, 16)] {
        potted_plant(&mut r, px, py, true);
    }
    bistro_set(&mut r, 63, 11, [252, 248, 240, 255], [238, 118, 152, 255]);

    // SW: Quilt Bedroom
    bed_king(&mut r, 10, 29, [238, 182, 72, 255], [206, 98, 122, 255]);
    nightstand(&mut r, 8, 29);
    nightstand(&mut r, 15, 29);
    wardrobe(&mut r, 4, 41);
    bookshelf(&mut r, 24, 28, 7);

    // SE: Sewing Studio & Clawfoot Bath
    prep_island(&mut r, 46, 31, 9);
    office_desk(&mut r, 46, 41, false);
    bathtub(&mut r, 72, 28);
    vanity_sink(&mut r, 66, 28);
    toilet(&mut r, 75, 41);
    potted_plant(&mut r, 62, 43, false);
    r
}

pub(super) const RANCH_SPOTS: [(f32, f32, &str); 5] = [
    (0.16, 0.28, "Unwinding in the Master Suite"),
    (0.50, 0.30, "Watching the game in the Great Room"),
    (0.84, 0.28, "Setting the table in the Dining Room"),
    (0.24, 0.72, "Tidying the Guest Bedroom"),
    (0.75, 0.72, "Playing billiards in the Rec Den"),
];

pub(super) fn build_ranch_house(render_pixels: bool) -> HiResRoom {
    let mut r = HiResRoom::new(render_pixels);
    let pal = RoomPalette {
        outline: [36, 28, 22, 255],
        wall_top: [92, 66, 46, 255],
        plaster: [224, 214, 194, 255],
        plaster_hi: [242, 234, 216, 255],
        wainscot_top: [168, 124, 78, 255],
        wainscot_mid: [132, 92, 54, 255],
        wainscot_dk: [88, 58, 34, 255],
        trim: [218, 178, 86, 255],
        mat_main: [188, 108, 48, 255],
        mat_trim: [244, 222, 168, 255],
    };
    let walnut = FloorStyle::Hardwood {
        a: [168, 124, 78, 255],
        b: [152, 110, 68, 255],
        grain: [108, 76, 44, 255],
    };
    let carpet = FloorStyle::Carpet {
        main: [176, 152, 116, 255],
        pattern: [194, 170, 134, 255],
        accent: [148, 92, 48, 255],
    };
    let garage = FloorStyle::StoneTile {
        base: [134, 138, 142, 255],
        hi: [162, 166, 170, 255],
        lo: [102, 106, 110, 255],
        grout: [78, 82, 86, 255],
    };

    r.build_shell(&pal, walnut);
    r.fill_floor(1, 2, 24, 22, carpet); // NW: Master Suite
    r.fill_floor(26, 2, 28, 22, carpet); // N-Center: Great Room
    r.fill_floor(41, 26, 38, 23, garage); // SE: Rec Den & Garage

    r.draw_h_partition(1, 79, 24, &pal);
    r.draw_v_partition(25, 2, 24, &pal);
    r.draw_v_partition(54, 2, 24, &pal);
    r.draw_v_partition(40, 26, 49, &pal);

    r.carve_v_doorway(25, 11, 5, walnut, &pal);
    r.carve_v_doorway(54, 11, 5, walnut, &pal);
    r.carve_h_doorway(11, 24, 5, walnut, &pal);
    r.carve_h_doorway(31, 24, 5, carpet, &pal);
    r.carve_h_doorway(43, 24, 5, carpet, &pal);
    r.carve_h_doorway(63, 24, 5, garage, &pal);
    r.carve_v_doorway(40, 35, 5, walnut, &pal);

    r.north_window(6, 0, 5, [242, 250, 255, 255], [176, 220, 244, 255], pal.wainscot_mid, pal.outline, [255, 244, 192, 28]);
    r.north_window(29, 0, 7, [242, 250, 255, 255], [176, 220, 244, 255], pal.wainscot_mid, pal.outline, [255, 244, 192, 32]);

    // NW: Master Suite
    bed_king(&mut r, 10, 5, [58, 108, 148, 255], [148, 196, 224, 255]);
    nightstand(&mut r, 8, 5);
    nightstand(&mut r, 15, 5);
    wardrobe(&mut r, 3, 14);
    office_desk(&mut r, 17, 15, true);

    // N-Center: Mid-Century Great Room
    tv_console(&mut r, 38, 4);
    ornate_rug(&mut r, 31, 8, 18, 10, [196, 112, 48, 255], [244, 226, 182, 255], [218, 142, 68, 255], [246, 234, 206, 255]);
    sofa_h(&mut r, 35, 11, 10, [68, 128, 118, 255], [96, 162, 148, 255], [46, 92, 84, 255], [238, 148, 58, 255]);
    armchair(&mut r, 29, 13, [214, 112, 48, 255], [242, 146, 76, 255], [156, 76, 30, 255]);

    // NE: Open Kitchen & Dining Room
    kitchen_stove(&mut r, 58, 4);
    kitchen_sink(&mut r, 65, 4);
    fridge(&mut r, 74, 4);
    banquet_table(&mut r, 60, 14, 12, 4, [132, 88, 52, 255], [248, 242, 228, 255], true);

    // SW: Guest Bedroom & Full Bath
    bed_single(&mut r, 6, 29, [118, 156, 88, 255], [198, 224, 156, 255]);
    wardrobe(&mut r, 13, 29);
    bathtub(&mut r, 30, 29);
    vanity_sink(&mut r, 24, 29);
    toilet(&mut r, 34, 41);
    ornate_rug(&mut r, 12, 39, 12, 7, [168, 102, 54, 255], pal.trim, [196, 132, 78, 255], [244, 232, 206, 255]);

    // SE: Rec Den & Garage Workshop
    pool_table(&mut r, 46, 30);
    prep_island(&mut r, 62, 30, 11);
    crate_barrel_stack(&mut r, 68, 41);
    crate_barrel_stack(&mut r, 74, 41);
    sofa_h(&mut r, 46, 42, 8, [122, 68, 52, 255], [152, 92, 72, 255], [84, 44, 34, 255], pal.trim);
    r
}

pub(super) const TRAILER_SPOTS: [(f32, f32, &str); 5] = [
    (0.15, 0.30, "Napping in the cozy bunk corner"),
    (0.50, 0.30, "Frying eggs in the camper galley"),
    (0.84, 0.30, "Checking the camper wet bath"),
    (0.24, 0.72, "Chilling out on the covered wood porch"),
    (0.75, 0.72, "Tinkering in the backyard shed"),
];

pub(super) fn build_old_trailer(render_pixels: bool) -> HiResRoom {
    let mut r = HiResRoom::new(render_pixels);
    let pal = RoomPalette {
        outline: [36, 32, 30, 255],
        wall_top: [128, 134, 138, 255],
        plaster: [176, 136, 92, 255],
        plaster_hi: [204, 162, 114, 255],
        wainscot_top: [196, 204, 208, 255],
        wainscot_mid: [148, 104, 64, 255],
        wainscot_dk: [98, 66, 38, 255],
        trim: [196, 204, 208, 255],
        mat_main: [188, 134, 68, 255],
        mat_trim: [244, 224, 182, 255],
    };
    let lino = FloorStyle::CheckeredTile {
        a: [228, 218, 198, 255],
        b: [168, 182, 164, 255],
        grout: [112, 116, 108, 255],
    };
    let porch = FloorStyle::DeckPlanks {
        a: [168, 128, 84, 255],
        b: [152, 114, 72, 255],
        seam: [98, 70, 44, 255],
    };
    let yard = FloorStyle::Turf {
        a: [98, 152, 74, 255],
        b: [86, 138, 64, 255],
        stripe: [116, 168, 88, 255],
    };

    r.build_shell(&pal, lino);
    r.fill_floor(1, 26, 39, 23, porch); // SW: Covered Porch
    r.fill_floor(41, 26, 38, 23, yard); // SE: Tinker Shed & Yard

    r.draw_h_partition(1, 79, 24, &pal);
    r.draw_v_partition(25, 2, 24, &pal);
    r.draw_v_partition(54, 2, 24, &pal);
    r.draw_v_partition(40, 26, 49, &pal);

    r.carve_v_doorway(25, 11, 5, lino, &pal);
    r.carve_v_doorway(54, 11, 5, lino, &pal);
    r.carve_h_doorway(11, 24, 5, porch, &pal);
    r.carve_h_doorway(31, 24, 5, lino, &pal);
    r.carve_h_doorway(43, 24, 5, lino, &pal);
    r.carve_h_doorway(63, 24, 5, yard, &pal);
    r.carve_v_doorway(40, 35, 5, porch, &pal);

    r.north_window(6, 0, 4, [248, 250, 232, 255], [186, 222, 232, 255], pal.trim, pal.outline, [255, 244, 198, 28]);
    r.north_window(37, 0, 5, [248, 250, 232, 255], [186, 222, 232, 255], pal.trim, pal.outline, [255, 244, 198, 28]);

    // NW: Bunk Bedroom
    bed_single(&mut r, 5, 5, [62, 118, 128, 255], [174, 212, 218, 255]);
    bed_single(&mut r, 15, 5, [196, 118, 62, 255], [244, 196, 128, 255]);
    wardrobe(&mut r, 6, 15);
    nightstand(&mut r, 11, 5);

    // N-Center: Camper Living & Galley
    kitchen_stove(&mut r, 28, 4);
    kitchen_sink(&mut r, 33, 4);
    fridge(&mut r, 49, 4);
    diner_booth(&mut r, 30, 14, [188, 124, 58, 255], pal.wainscot_mid);
    sofa_h(&mut r, 42, 14, 7, [98, 134, 102, 255], [132, 168, 134, 255], [68, 96, 72, 255], [238, 198, 92, 255]);

    // NE: Compact Wet Bath & Utility
    bathtub(&mut r, 72, 5);
    vanity_sink(&mut r, 64, 5);
    toilet(&mut r, 74, 15);
    grocery_aisle_rack(&mut r, 58, 14, 8, 71);

    // SW: Covered Wood Porch & Patio
    banquet_table(&mut r, 10, 32, 9, 3, [142, 98, 56, 255], [244, 236, 218, 255], false);
    park_bench(&mut r, 26, 32, 7);
    bistro_set(&mut r, 18, 41, [248, 244, 234, 255], [228, 134, 62, 255]);
    potted_plant(&mut r, 4, 44, true);

    // SE: Backyard Tinker Shed & Garden Patch
    prep_island(&mut r, 48, 30, 10);
    crate_barrel_stack(&mut r, 66, 30);
    crate_barrel_stack(&mut r, 72, 30);
    for &(px, py) in &[(46, 42), (50, 42), (54, 42), (58, 42), (62, 42)] {
        potted_plant(&mut r, px, py, true);
    }
    r
}

pub(super) const BOATWRIGHT_SPOTS: [(f32, f32, &str); 5] = [
    (0.16, 0.30, "Shaping cedar planks in the workshop"),
    (0.50, 0.30, "Inspecting a keel in the drydock"),
    (0.84, 0.30, "Stitching canvas in the Sail Loft"),
    (0.24, 0.72, "Charting currents in the Captain's Office"),
    (0.75, 0.72, "Loading oars on the Harbor Porch"),
];

pub(super) fn build_boatwright_shop(render_pixels: bool) -> HiResRoom {
    let mut r = HiResRoom::new(render_pixels);
    let pal = RoomPalette {
        outline: [28, 34, 44, 255],
        wall_top: [62, 86, 108, 255],
        plaster: [228, 234, 238, 255],
        plaster_hi: [246, 250, 252, 255],
        wainscot_top: [72, 118, 158, 255],
        wainscot_mid: [112, 78, 52, 255],
        wainscot_dk: [72, 48, 32, 255],
        trim: [228, 188, 86, 255],
        mat_main: [48, 92, 138, 255],
        mat_trim: [242, 224, 168, 255],
    };
    let deck = FloorStyle::DeckPlanks {
        a: [158, 118, 78, 255],
        b: [144, 106, 68, 255],
        seam: [94, 66, 40, 255],
    };
    r.build_shell(&pal, deck);
    r.draw_h_partition(1, 79, 24, &pal);
    r.draw_v_partition(25, 2, 24, &pal);
    r.draw_v_partition(54, 2, 24, &pal);
    r.draw_v_partition(40, 26, 49, &pal);
    r.carve_v_doorway(25, 11, 5, deck, &pal);
    r.carve_v_doorway(54, 11, 5, deck, &pal);
    r.carve_h_doorway(11, 24, 5, deck, &pal);
    r.carve_h_doorway(31, 24, 5, deck, &pal);
    r.carve_h_doorway(43, 24, 5, deck, &pal);
    r.carve_h_doorway(63, 24, 5, deck, &pal);
    r.carve_v_doorway(40, 35, 5, deck, &pal);

    r.north_window(30, 0, 6, [196, 236, 255, 255], [134, 204, 246, 255], [244, 246, 248, 255], pal.outline, [176, 224, 255, 32]);
    r.north_window(44, 0, 6, [196, 236, 255, 255], [134, 204, 246, 255], [244, 246, 248, 255], pal.outline, [176, 224, 255, 32]);

    prep_island(&mut r, 5, 8, 12);
    crate_barrel_stack(&mut r, 6, 17);
    crate_barrel_stack(&mut r, 16, 17);
    banquet_table(&mut r, 32, 9, 14, 5, [122, 74, 42, 255], [168, 114, 66, 255], false);
    ornate_rug(&mut r, 59, 6, 16, 12, [242, 238, 228, 255], pal.wainscot_top, [252, 250, 244, 255], pal.trim);
    office_desk(&mut r, 14, 30, false);
    bookshelf(&mut r, 4, 29, 7);
    crate_barrel_stack(&mut r, 48, 32);
    crate_barrel_stack(&mut r, 56, 32);
    crate_barrel_stack(&mut r, 66, 32);
    park_bench(&mut r, 52, 42, 8);
    r
}

pub(super) const LURVE_MANSION_SPOTS: [(f32, f32, &str); 5] = [
    (0.16, 0.28, "Relaxing in the Grand Master Suite"),
    (0.50, 0.30, "Admiring the marble ballroom foyer"),
    (0.84, 0.28, "Sampling dinner in the Chef's Kitchen"),
    (0.24, 0.72, "Reading beside the mansion library hearth"),
    (0.75, 0.72, "Unwinding in the conservatory & marble bath"),
];

pub(super) fn build_lurve_mansion(render_pixels: bool) -> HiResRoom {
    let mut r = HiResRoom::new(render_pixels);
    let pal = RoomPalette {
        outline: [32, 24, 20, 255],
        wall_top: [38, 72, 56, 255],
        plaster: [242, 232, 212, 255],
        plaster_hi: [252, 246, 232, 255],
        wainscot_top: [198, 168, 92, 255],
        wainscot_mid: [132, 98, 62, 255],
        wainscot_dk: [78, 56, 34, 255],
        trim: [228, 186, 78, 255],
        mat_main: [142, 42, 52, 255],
        mat_trim: [238, 200, 96, 255],
    };
    let walnut = FloorStyle::Hardwood {
        a: [142, 96, 58, 255],
        b: [126, 84, 50, 255],
        grain: [86, 56, 32, 255],
    };
    let marble = FloorStyle::CheckeredTile {
        a: [244, 240, 232, 255],
        b: [212, 206, 196, 255],
        grout: [152, 146, 138, 255],
    };
    let conservatory = FloorStyle::StoneTile {
        base: [196, 188, 174, 255],
        hi: [224, 218, 204, 255],
        lo: [156, 148, 134, 255],
        grout: [124, 116, 104, 255],
    };

    r.build_shell(&pal, walnut);
    r.fill_floor(26, 2, 28, 22, marble); // N-Center: Grand Marble Foyer & Ballroom
    r.fill_floor(55, 2, 24, 22, marble); // NE: Formal Dining & Chef's Kitchen
    r.fill_floor(41, 26, 38, 23, conservatory); // SE: Conservatory & Marble Bath

    r.draw_h_partition(1, 79, 24, &pal);
    r.draw_v_partition(25, 2, 24, &pal);
    r.draw_v_partition(54, 2, 24, &pal);
    r.draw_v_partition(40, 26, 49, &pal);

    r.carve_v_doorway(25, 11, 5, walnut, &pal);
    r.carve_v_doorway(54, 11, 5, marble, &pal);
    r.carve_h_doorway(11, 24, 5, walnut, &pal);
    r.carve_h_doorway(31, 24, 5, marble, &pal);
    r.carve_h_doorway(43, 24, 5, marble, &pal);
    r.carve_h_doorway(63, 24, 5, conservatory, &pal);
    r.carve_v_doorway(40, 35, 5, walnut, &pal);

    r.north_window(5, 0, 5, [255, 250, 224, 255], [224, 238, 218, 255], pal.wainscot_mid, pal.outline, [255, 246, 206, 34]);
    r.north_window(29, 0, 7, [255, 250, 224, 255], [224, 238, 218, 255], pal.wainscot_mid, pal.outline, [255, 246, 206, 40]);
    r.north_window(44, 0, 7, [255, 250, 224, 255], [224, 238, 218, 255], pal.wainscot_mid, pal.outline, [255, 246, 206, 40]);
    r.north_window(64, 0, 6, [255, 250, 224, 255], [224, 238, 218, 255], pal.wainscot_mid, pal.outline, [255, 246, 206, 34]);
    r.room_plaque(37, 0, 6, pal.outline, [38, 72, 56, 255], pal.trim, [248, 228, 134, 255]);

    // NW: Grand Master Suite
    bed_king(&mut r, 10, 5, [142, 42, 52, 255], [234, 198, 104, 255]);
    nightstand(&mut r, 8, 5);
    nightstand(&mut r, 15, 5);
    wardrobe(&mut r, 3, 14);
    ornate_rug(&mut r, 8, 11, 12, 8, [38, 76, 58, 255], pal.trim, [64, 114, 88, 255], [244, 236, 214, 255]);
    armchair(&mut r, 21, 17, [142, 42, 52, 255], [174, 68, 76, 255], [96, 26, 32, 255]);

    // N-Center: Marble Foyer & Ballroom
    ornate_rug(&mut r, 30, 6, 20, 12, [142, 42, 52, 255], pal.trim, [176, 68, 76, 255], [248, 238, 214, 255]);
    sofa_h(&mut r, 36, 9, 8, [38, 76, 58, 255], [64, 114, 88, 255], [26, 52, 40, 255], [234, 198, 104, 255]);
    bistro_set(&mut r, 29, 15, [250, 246, 236, 255], [228, 186, 78, 255]);
    bistro_set(&mut r, 48, 15, [250, 246, 236, 255], [228, 186, 78, 255]);
    potted_plant(&mut r, 27, 4, true);
    potted_plant(&mut r, 51, 4, true);

    // NE: Formal Dining & Chef's Kitchen
    kitchen_stove(&mut r, 58, 4);
    kitchen_sink(&mut r, 65, 4);
    fridge(&mut r, 74, 4);
    prep_island(&mut r, 59, 11, 10);
    banquet_table(&mut r, 60, 17, 14, 4, [118, 76, 44, 255], [250, 244, 232, 255], true);

    // SW: Library & Fireside Study
    fireplace_hearth(&mut r, 14, 24, 6);
    bookshelf(&mut r, 3, 28, 8);
    bookshelf(&mut r, 3, 39, 8);
    office_desk(&mut r, 18, 32, true);
    sofa_h(&mut r, 22, 41, 8, [142, 42, 52, 255], [174, 68, 76, 255], [96, 26, 32, 255], [238, 200, 96, 255]);
    grandfather_clock(&mut r, 36, 28);

    // SE: Conservatory & Marble Bath
    bathtub(&mut r, 71, 28);
    vanity_sink(&mut r, 65, 28);
    toilet(&mut r, 75, 40);
    bistro_set(&mut r, 48, 34, [250, 246, 236, 255], [134, 198, 144, 255]);
    bistro_set(&mut r, 56, 41, [250, 246, 236, 255], [238, 152, 168, 255]);
    potted_plant(&mut r, 44, 30, true);
    potted_plant(&mut r, 44, 44, true);
    potted_plant(&mut r, 66, 44, true);
    r
}

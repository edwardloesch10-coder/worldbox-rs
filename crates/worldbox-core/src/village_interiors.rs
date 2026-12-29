//! High-resolution `80x50`-tile (`1280x800` px at `16 px/tile`) 5-room interiors for all
//! 16 Classic Village buildings (plus the legacy Boatwright Shop fallback).
//!
//! Each interior is literally half the `160x100` outdoor world map at matching `1:1` pixel
//! density (64x more pixels than the old `160x100` single rooms!). Collision queries use
//! `village_interior_plane` which caches the compact `80x50` (`4,000`-cell) `PlaneGrid` via
//! `OnceLock` with zero RGBA pixel allocation.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::world::PlaneGrid;

mod canvas;
mod furniture;
mod pieces;
mod rooms_camp;
mod rooms_casino;
mod rooms_coast;
mod rooms_downtown;
mod rooms_homes;
mod rooms_resort;
mod rooms_ruins;
mod town_civic;
mod town_homes;
mod town_shops;

pub use rooms_downtown::{bar_front, gun_front};
pub use town_shops::{auction_front, bank_front, car_front, grocer_front};
pub use canvas::{INTERIOR_H, INTERIOR_PX_PER_TILE, INTERIOR_TILES_H, INTERIOR_TILES_W, INTERIOR_W};

fn build_by_key(key: &str, render_pixels: bool) -> Option<canvas::HiResRoom> {
    let room = match key {
        "redwood coffee" | "village cafe" | "cafe" => town_shops::build_redwood_coffee(render_pixels),
        "general store" => town_shops::build_general_store(render_pixels),
        "loggers bar" | "bar" => town_shops::build_loggers_bar(render_pixels),
        "antique shop" | "antiques" => town_shops::build_antique_shop(render_pixels),
        "car dealership" | "dealership" => town_shops::build_car_dealership(render_pixels),
        "auction house" => town_shops::build_auction_house(render_pixels),
        "gun shop" | "gun store" | "gunsmith" => rooms_downtown::build_gun_shop(render_pixels),
        "pioneer bank" | "bank" => town_shops::build_pioneer_bank(render_pixels),
        "library & studio" | "library" => town_civic::build_library_studio(render_pixels),
        "victorian inn" | "village inn" | "inn" => town_civic::build_victorian_inn(render_pixels),
        "town hall" | "city hall" => town_civic::build_town_hall(render_pixels),
        "elementary school" | "school" => town_civic::build_school(render_pixels),
        "community church" | "church" => town_civic::build_church(render_pixels),
        "water tower" => town_civic::build_water_tower(render_pixels),
        "town park" | "park" => town_civic::build_town_park(render_pixels),
        "baseball field" | "ball field" => town_civic::build_baseball_field(render_pixels),
        "lurve mansion" | "mansion" => town_homes::build_lurve_mansion(render_pixels),
        "craftsman house" => rooms_homes::build_craftsman_house(render_pixels),
        "yellow cottage" => town_homes::build_yellow_cottage(render_pixels),
        "ranch house" => town_homes::build_ranch_house(render_pixels),
        "old trailer" => town_homes::build_old_trailer(render_pixels),
        "boatwright shop" => rooms_homes::build_boatwright_shop(render_pixels),
        // The abandoned logging town in Walnut Grove.
        "deadfall sawmill" => rooms_ruins::build_sawmill(render_pixels),
        "sawdust burner" => rooms_ruins::build_burner(render_pixels),
        "company store" => rooms_ruins::build_store(render_pixels),
        "foreman's office" => rooms_ruins::build_office(render_pixels),
        "leaning water tower" => rooms_ruins::build_tower(render_pixels),
        "bunkhouse no. 1" => rooms_ruins::build_bunkhouse(render_pixels),
        "bunkhouse no. 2" => rooms_ruins::build_burned_bunkhouse(render_pixels),
        "cookhouse" => rooms_ruins::build_cookhouse(render_pixels),
        "engine shed" => rooms_ruins::build_engine_shed(render_pixels),
        // Lucky Bend, the casino town in River Bend.
        "golden bear casino" => rooms_casino::build_golden_bear(render_pixels),
        "royal flush hotel" => rooms_casino::build_hotel(render_pixels),
        "i do chapel" => rooms_casino::build_chapel(render_pixels),
        "starlight theater" => rooms_casino::build_theater(render_pixels),
        "high roller poker club" => rooms_casino::build_club(render_pixels),
        "all-night buffet" => rooms_casino::build_buffet(render_pixels),
        "last chance pawn" => rooms_casino::build_pawn(render_pixels),
        "lucky otter riverboat" => rooms_casino::build_riverboat(render_pixels),
        // Cold Crown, the ski resort.
        "cold crown lodge" => rooms_resort::build_lodge(render_pixels),
        "frosted mug" => rooms_resort::build_mug(render_pixels),
        "ski rental shop" => rooms_resort::build_rental(render_pixels),
        "gondola station" => rooms_resort::build_gondola(render_pixels),
        "ski patrol hut" => rooms_resort::build_patrol(render_pixels),
        "snowcat garage" => rooms_resort::build_garage(render_pixels),
        "cold crown mine" => rooms_resort::build_mine(render_pixels),
        "midway grill" => rooms_resort::build_grill(render_pixels),
        "buried chalet" => rooms_resort::build_chalet(render_pixels),
        "summit hut" => rooms_resort::build_summit(render_pixels),
        // The keeper's house by the lighthouse on North Ridge.
        "lighthouse keeper's house" => rooms_coast::build_keepers_house(render_pixels),
        // Camp Frost Hollow, the abandoned summer camp.
        "mess hall" => rooms_camp::build_mess_hall(render_pixels),
        "camp office" => rooms_camp::build_camp_office(render_pixels),
        "infirmary" => rooms_camp::build_infirmary(render_pixels),
        "camp canteen" => rooms_camp::build_canteen(render_pixels),
        "craft hut" => rooms_camp::build_craft_hut(render_pixels),
        "owl cabin" => rooms_camp::build_owl_cabin(render_pixels),
        "fox cabin" => rooms_camp::build_fox_cabin(render_pixels),
        "bear cabin" => rooms_camp::build_bear_cabin(render_pixels),
        "otter cabin" => rooms_camp::build_otter_cabin(render_pixels),
        "boathouse" => rooms_camp::build_boathouse(render_pixels),
        _ => return None,
    };
    Some(room)
}

fn canonical_key(name: &str) -> &'static str {
    let low = name.trim().to_ascii_lowercase();
    match low.as_str() {
        "redwood coffee" | "village cafe" | "cafe" => "redwood coffee",
        "general store" => "general store",
        "loggers bar" | "bar" => "loggers bar",
        "antique shop" | "antiques" => "antique shop",
        "car dealership" | "dealership" => "car dealership",
        "auction house" => "auction house",
        "gun shop" | "gun store" | "gunsmith" => "gun shop",
        "pioneer bank" | "bank" => "pioneer bank",
        "library & studio" | "library" => "library & studio",
        "victorian inn" | "village inn" | "inn" => "victorian inn",
        "town hall" | "city hall" => "town hall",
        "elementary school" | "school" => "elementary school",
        "community church" | "church" => "community church",
        "water tower" => "water tower",
        "town park" | "park" => "town park",
        "baseball field" | "ball field" => "baseball field",
        "lurve mansion" | "mansion" => "lurve mansion",
        "craftsman house" => "craftsman house",
        "yellow cottage" => "yellow cottage",
        "ranch house" => "ranch house",
        "old trailer" => "old trailer",
        "boatwright shop" => "boatwright shop",
        "deadfall sawmill" => "deadfall sawmill",
        "sawdust burner" => "sawdust burner",
        "company store" => "company store",
        "foreman's office" => "foreman's office",
        "leaning water tower" => "leaning water tower",
        "bunkhouse no. 1" => "bunkhouse no. 1",
        "bunkhouse no. 2" => "bunkhouse no. 2",
        "cookhouse" => "cookhouse",
        "engine shed" => "engine shed",
        "golden bear casino" => "golden bear casino",
        "royal flush hotel" => "royal flush hotel",
        "i do chapel" => "i do chapel",
        "starlight theater" => "starlight theater",
        "high roller poker club" => "high roller poker club",
        "all-night buffet" => "all-night buffet",
        "last chance pawn" => "last chance pawn",
        "lucky otter riverboat" => "lucky otter riverboat",
        "cold crown lodge" => "cold crown lodge",
        "frosted mug" => "frosted mug",
        "ski rental shop" => "ski rental shop",
        "gondola station" => "gondola station",
        "ski patrol hut" => "ski patrol hut",
        "snowcat garage" => "snowcat garage",
        "cold crown mine" => "cold crown mine",
        "midway grill" => "midway grill",
        "buried chalet" => "buried chalet",
        "summit hut" => "summit hut",
        "lighthouse keeper's house" => "lighthouse keeper's house",
        "mess hall" => "mess hall",
        "camp office" => "camp office",
        "infirmary" => "infirmary",
        "camp canteen" => "camp canteen",
        "craft hut" => "craft hut",
        "owl cabin" => "owl cabin",
        "fox cabin" => "fox cabin",
        "bear cabin" => "bear cabin",
        "otter cabin" => "otter cabin",
        "boathouse" => "boathouse",
        _ => "",
    }
}

/// Renders the full `1280x800` RGBA texture + `80x50` `PlaneGrid` for a Classic Village building.
/// Used by the browser client (cached with an LRU cap) and the selfie renderer.
pub fn render_village_interior(name: &str) -> Option<(usize, usize, Vec<[u8; 4]>, PlaneGrid)> {
    let key = canonical_key(name);
    if key.is_empty() {
        return None;
    }
    build_by_key(key, true).map(|r| r.finish())
}

/// Returns the statically cached `80x50` `PlaneGrid` for a Classic Village building with
/// **zero RGBA texture allocation** — safe to call on every server simulation tick.
pub fn village_interior_plane(name: &str) -> Option<&'static PlaneGrid> {
    fitted(name).map(|r| &r.0)
}

/// Somewhere to sit in a building: what it is, the middle of whoever's on it, and the floor they
/// get on to it from. Both are room positions, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomSeat {
    pub what: &'static str,
    pub at: (f32, f32),
    pub floor: (f32, f32),
}

/// Everything there is to sit on in a building, in a fixed order.
pub fn village_interior_seats(name: &str) -> &'static [RoomSeat] {
    fitted(name).map_or(&[], |r| &r.1)
}

/// The seats a room was drawn with that can be got to, each with the nearest bit of floor.
fn seats_in(drawn: &[(&'static str, isize, isize)], plane: &PlaneGrid) -> Vec<RoomSeat> {
    // The floor that can be walked to from the door
    let (dx, dy) = plane.nearest_ground_norm(0.50, 0.90);
    let door = ((dx * plane.width as f32) as usize, (dy * plane.height as f32) as usize);
    let mut open = vec![false; plane.width * plane.height];
    let mut queue = vec![door];
    open[door.1 * plane.width + door.0] = true;
    while let Some((x, y)) = queue.pop() {
        for (nx, ny) in [(x + 1, y), (x.wrapping_sub(1), y), (x, y + 1), (x, y.wrapping_sub(1))] {
            if nx < plane.width && ny < plane.height && plane.is_ground(nx, ny) && !open[ny * plane.width + nx] {
                open[ny * plane.width + nx] = true;
                queue.push((nx, ny));
            }
        }
    }
    let (w, h) = (plane.width as f32, plane.height as f32);
    drawn
        .iter()
        .filter_map(|&(what, px, py)| {
            let (sx, sy) = (px as f32 / 16.0, py as f32 / 16.0);
            // (Off the front of it, if it's all the same.)
            let gap = |i: usize| ((i % plane.width) as f32 + 0.5 - sx).hypot((i / plane.width) as f32 + 0.3 - sy);
            let i = (0..open.len()).filter(|&i| open[i]).min_by(|&a, &b| gap(a).total_cmp(&gap(b)))?;
            Some(RoomSeat {
                what,
                at: (sx / w, sy / h),
                floor: (((i % plane.width) as f32 + 0.5) / w, ((i / plane.width) as f32 + 0.5) / h),
            })
        })
        .collect()
}

/// A building's floor plan and its seats, worked out once.
fn fitted(name: &str) -> Option<&'static (PlaneGrid, Vec<RoomSeat>)> {
    static ROOMS: OnceLock<HashMap<&'static str, (PlaneGrid, Vec<RoomSeat>)>> = OnceLock::new();
    let map = ROOMS.get_or_init(|| {
        const KEYS: [&str; 60] = [
            "auction house",
            "redwood coffee",
            "general store",
            "loggers bar",
            "antique shop",
            "car dealership",
            "gun shop",
            "pioneer bank",
            "library & studio",
            "victorian inn",
            "town hall",
            "elementary school",
            "community church",
            "water tower",
            "town park",
            "baseball field",
            "lurve mansion",
            "craftsman house",
            "yellow cottage",
            "ranch house",
            "old trailer",
            "boatwright shop",
            "deadfall sawmill",
            "sawdust burner",
            "company store",
            "foreman's office",
            "leaning water tower",
            "bunkhouse no. 1",
            "bunkhouse no. 2",
            "cookhouse",
            "engine shed",
            "golden bear casino",
            "royal flush hotel",
            "i do chapel",
            "starlight theater",
            "high roller poker club",
            "all-night buffet",
            "last chance pawn",
            "lucky otter riverboat",
            "cold crown lodge",
            "frosted mug",
            "ski rental shop",
            "gondola station",
            "ski patrol hut",
            "snowcat garage",
            "cold crown mine",
            "midway grill",
            "buried chalet",
            "summit hut",
            "lighthouse keeper's house",
            "mess hall",
            "camp office",
            "infirmary",
            "camp canteen",
            "craft hut",
            "owl cabin",
            "fox cabin",
            "bear cabin",
            "otter cabin",
            "boathouse",
        ];
        let mut m = HashMap::with_capacity(KEYS.len());
        for k in KEYS {
            if let Some(room) = build_by_key(k, false) {
                let drawn = room.seats.clone();
                let plane = room.finish().3;
                let seats = seats_in(&drawn, &plane);
                m.insert(k, (plane, seats));
            }
        }
        m
    });
    let key = canonical_key(name);
    if key.is_empty() {
        None
    } else {
        map.get(key)
    }
}

/// Five room-specific indoor activity waypoints spanning all 5 wings of each building.
pub fn village_interior_spots(name: &str) -> &'static [(f32, f32, &'static str)] {
    match canonical_key(name) {
        "redwood coffee" => &town_shops::COFFEE_SPOTS,
        "general store" => &town_shops::GENERAL_STORE_SPOTS,
        "loggers bar" => &town_shops::LOGGERS_BAR_SPOTS,
        "antique shop" => &town_shops::ANTIQUE_SHOP_SPOTS,
        "car dealership" => &town_shops::CAR_DEALERSHIP_SPOTS,
        "auction house" => &town_shops::AUCTION_HOUSE_SPOTS,
        "gun shop" => &rooms_downtown::GUN_SHOP_SPOTS,
        "pioneer bank" => &town_shops::PIONEER_BANK_SPOTS,
        "library & studio" => &town_civic::LIBRARY_SPOTS,
        "victorian inn" => &town_civic::INN_SPOTS,
        "town hall" => &town_civic::TOWN_HALL_SPOTS,
        "elementary school" => &town_civic::SCHOOL_SPOTS,
        "community church" => &town_civic::CHURCH_SPOTS,
        "water tower" => &town_civic::WATER_TOWER_SPOTS,
        "town park" => &town_civic::TOWN_PARK_SPOTS,
        "baseball field" => &town_civic::BASEBALL_SPOTS,
        "lurve mansion" => &town_homes::LURVE_MANSION_SPOTS,
        "craftsman house" => &rooms_homes::CRAFTSMAN_SPOTS,
        "yellow cottage" => &town_homes::COTTAGE_SPOTS,
        "ranch house" => &town_homes::RANCH_SPOTS,
        "old trailer" => &town_homes::TRAILER_SPOTS,
        "boatwright shop" => &rooms_homes::BOATWRIGHT_SPOTS,
        "deadfall sawmill" => &rooms_ruins::SAWMILL_SPOTS,
        "sawdust burner" => &rooms_ruins::BURNER_SPOTS,
        "company store" => &rooms_ruins::STORE_SPOTS,
        "foreman's office" => &rooms_ruins::OFFICE_SPOTS,
        "leaning water tower" => &rooms_ruins::TOWER_SPOTS,
        "bunkhouse no. 1" => &rooms_ruins::BUNKHOUSE_SPOTS,
        "bunkhouse no. 2" => &rooms_ruins::BURNED_SPOTS,
        "cookhouse" => &rooms_ruins::COOKHOUSE_SPOTS,
        "engine shed" => &rooms_ruins::ENGINE_SHED_SPOTS,
        "golden bear casino" => &rooms_casino::GOLDEN_BEAR_SPOTS,
        "royal flush hotel" => &rooms_casino::HOTEL_SPOTS,
        "i do chapel" => &rooms_casino::CHAPEL_SPOTS,
        "starlight theater" => &rooms_casino::THEATER_SPOTS,
        "high roller poker club" => &rooms_casino::CLUB_SPOTS,
        "all-night buffet" => &rooms_casino::BUFFET_SPOTS,
        "last chance pawn" => &rooms_casino::PAWN_SPOTS,
        "lucky otter riverboat" => &rooms_casino::RIVERBOAT_SPOTS,
        "cold crown lodge" => &rooms_resort::LODGE_SPOTS,
        "frosted mug" => &rooms_resort::MUG_SPOTS,
        "ski rental shop" => &rooms_resort::RENTAL_SPOTS,
        "gondola station" => &rooms_resort::GONDOLA_SPOTS,
        "ski patrol hut" => &rooms_resort::PATROL_SPOTS,
        "snowcat garage" => &rooms_resort::GARAGE_SPOTS,
        "cold crown mine" => &rooms_resort::MINE_SPOTS,
        "midway grill" => &rooms_resort::GRILL_SPOTS,
        "buried chalet" => &rooms_resort::CHALET_SPOTS,
        "summit hut" => &rooms_resort::SUMMIT_SPOTS,
        "lighthouse keeper's house" => &rooms_coast::KEEPERS_SPOTS,
        "mess hall" => &rooms_camp::MESS_SPOTS,
        "camp office" => &rooms_camp::OFFICE_SPOTS,
        "infirmary" => &rooms_camp::INFIRMARY_SPOTS,
        "camp canteen" => &rooms_camp::CANTEEN_SPOTS,
        "craft hut" => &rooms_camp::CRAFT_SPOTS,
        "owl cabin" => &rooms_camp::OWL_SPOTS,
        "fox cabin" => &rooms_camp::FOX_SPOTS,
        "bear cabin" => &rooms_camp::BEAR_SPOTS,
        "otter cabin" => &rooms_camp::OTTER_SPOTS,
        "boathouse" => &rooms_camp::BOAT_SPOTS,
        _ => &[],
    }
}

/// The slot machines in this building: the top left tile of each.
pub fn casino_slots(name: &str) -> Vec<(isize, isize)> {
    build_by_key(canonical_key(name), false).map(|r| r.slots).unwrap_or_default()
}

/// Who works in this building: which of the staff (`resident_art::staff`), and the tile they stand
/// at. Only the casino town's buildings have such people.
pub fn casino_people(name: &str) -> &'static [(usize, isize, isize)] {
    match canonical_key(name) {
        "golden bear casino" => &rooms_casino::GOLDEN_BEAR_PEOPLE,
        "royal flush hotel" => &rooms_casino::HOTEL_PEOPLE,
        "i do chapel" => &rooms_casino::CHAPEL_PEOPLE,
        "starlight theater" => &rooms_casino::THEATER_PEOPLE,
        "high roller poker club" => &rooms_casino::CLUB_PEOPLE,
        "all-night buffet" => &rooms_casino::BUFFET_PEOPLE,
        "last chance pawn" => &rooms_casino::PAWN_PEOPLE,
        "lucky otter riverboat" => &rooms_casino::RIVERBOAT_PEOPLE,
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::CellState;
    use std::collections::VecDeque;

    #[test]
    fn the_casino_towns_people_have_room_to_stand() {
        let mut bad = Vec::new();
        for cs in ["Golden Bear Casino", "Royal Flush Hotel", "I Do Chapel", "Starlight Theater", "High Roller Poker Club", "All-Night Buffet", "Last Chance Pawn", "Lucky Otter Riverboat"] {
            let plane = village_interior_plane(cs).unwrap();
            assert!(casino_people(cs).len() >= 4, "{cs} is empty");
            for &(kind, x, y) in casino_people(cs) {
                assert!(kind < crate::village::resident_art::STAFF);
                if plane.cells[y as usize * plane.width + x as usize] != CellState::Ground {
                    bad.push((cs, kind, x, y));
                }
            }
        }
        assert!(bad.is_empty(), "in the furniture: {bad:#?}");
    }

    #[test]
    fn all_village_and_ruin_interiors_are_hires_multi_room_and_fully_reachable() {
        let buildings = [
            "Loggers Bar",
            "Gun Shop",
            "Pioneer Bank",
            "Car Dealership",
            "Antique Shop",
            "Library & Studio",
            "Redwood Coffee",
            "General Store",
            "Community Church",
            "Victorian Inn",
            "Town Park",
            "Town Hall",
            "Water Tower",
            "Elementary School",
            "Baseball Field",
            "Lurve Mansion",
            "Yellow Cottage",
            "Ranch House",
            "Old Trailer",
            "Auction House",
            "Deadfall Sawmill",
            "Sawdust Burner",
            "Company Store",
            "Foreman's Office",
            "Leaning Water Tower",
            "Bunkhouse No. 1",
            "Bunkhouse No. 2",
            "Cookhouse",
            "Engine Shed",
            "Golden Bear Casino",
            "Royal Flush Hotel",
            "I Do Chapel",
            "Starlight Theater",
            "High Roller Poker Club",
            "All-Night Buffet",
            "Last Chance Pawn",
            "Lucky Otter Riverboat",
            "Cold Crown Lodge",
            "Frosted Mug",
            "Ski Rental Shop",
            "Gondola Station",
            "Ski Patrol Hut",
            "Snowcat Garage",
            "Cold Crown Mine",
            "Midway Grill",
            "Buried Chalet",
            "Summit Hut",
            "Lighthouse Keeper's House",
            "Mess Hall",
            "Camp Office",
            "Infirmary",
            "Camp Canteen",
            "Craft Hut",
            "Owl Cabin",
            "Fox Cabin",
            "Bear Cabin",
            "Otter Cabin",
            "Boathouse",
        ];

        for name in buildings {
            let (w, h, px, plane) = render_village_interior(name)
                .unwrap_or_else(|| panic!("missing interior for {}", name));
            assert_eq!((w, h), (1280, 800), "{} texture dims", name);
            assert_eq!(px.len(), 1280 * 800, "{} pixel buffer size", name);
            if let Ok(dir) = std::env::var("ART_OUT") {
                std::fs::write(format!("{dir}/room-{name}.rgba"), px.concat()).unwrap();
            }
            assert_eq!((plane.width, plane.height), (80, 50), "{} plane dims", name);

            let cached = village_interior_plane(name).expect("cached plane");
            assert_eq!(cached.cells, plane.cells, "{} cached plane mismatch", name);

            // Flood-fill from front entrance foyer (40, 47)
            let (sx, sy) = plane.nearest_ground(40, 47).expect("foyer ground");
            let mut visited = vec![false; plane.width * plane.height];
            let mut q = VecDeque::new();
            visited[sy * plane.width + sx] = true;
            q.push_back((sx, sy));
            let mut reached = 0usize;
            let (mut nw, mut ne, mut sw, mut se, mut ctr) = (false, false, false, false, false);
            while let Some((x, y)) = q.pop_front() {
                reached += 1;
                if x < 32 && y < 24 { nw = true; }
                if x > 48 && y < 24 { ne = true; }
                if x < 32 && y > 26 { sw = true; }
                if x > 48 && y > 26 { se = true; }
                if (32..=48).contains(&x) && (16..=38).contains(&y) { ctr = true; }
                for (dx, dy) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)] {
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx >= 0 && ny >= 0 && (nx as usize) < plane.width && (ny as usize) < plane.height {
                        let (ux, uy) = (nx as usize, ny as usize);
                        let idx = uy * plane.width + ux;
                        if !visited[idx] && plane.cells[idx] == CellState::Ground {
                            visited[idx] = true;
                            q.push_back((ux, uy));
                        }
                    }
                }
            }
            let total = plane.width * plane.height;
            assert!(
                reached * 100 >= total * 35,
                "{} reachable floor too small: {}/{} tiles",
                name,
                reached,
                total
            );
            assert!(
                nw && ne && sw && se && ctr,
                "{} must connect all 4 quadrants + center (nw={} ne={} sw={} se={} ctr={})",
                name, nw, ne, sw, se, ctr
            );

            // Every activity waypoint snaps to a reachable Ground cell + BFS finds a valid step from foyer
            let spots = village_interior_spots(name);
            assert_eq!(spots.len(), 5, "{} must have 5 room waypoints", name);
            for &(rx, ry, act) in spots {
                let (gx, gy) = plane.nearest_ground_norm(rx, ry);
                let tx = ((gx * plane.width as f32) as usize).min(plane.width - 1);
                let ty = ((gy * plane.height as f32) as usize).min(plane.height - 1);
                assert!(
                    visited[ty * plane.width + tx],
                    "{} spot '{}' ({}, {}) -> ({}, {}) unreachable from foyer!",
                    name, act, rx, ry, tx, ty
                );
                if (sx, sy) != (tx, ty) {
                    assert!(
                        plane.next_step_toward(sx, sy, tx, ty).is_some(),
                        "{} BFS failed from foyer to '{}'",
                        name, act
                    );
                }
            }
        }
    }
}

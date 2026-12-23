//! Ways off the map, Stardew-style. The highway (at both ends) and three trails run right off
//! the edge of the town map; clicking where one leaves takes you through to a separate world:
//! an empty version of this one, with the same kind of land and nothing built on it. The road
//! or trail you left on comes in at the matching edge over there, and clicking where it leaves
//! that world brings you back to town.
//!
//! The empty worlds are ordinary worlds on the server, with ids made from the town's id and the
//! area's slug joined by `__` (`village-t592__west-highway`); [`Area::from_world_id`] reads
//! them back.

use super::{
    clear_town_meadow, clear_trees_around_roads_and_shops, paint_lane, plant_town_redwoods,
    scatter_meadow_decor, HIGHWAY_DY,
};
use crate::world::{TileKind, World, WORLD_H, WORLD_W};

/// Joins a town's world id to an area's slug to make the area's world id.
pub const WORLD_ID_JOIN: &str = "__";

/// How far in from the edge (in tiles) a click on a way off the map counts, and how far either
/// side of the road or trail.
const CLICK_DEPTH: usize = 8;
const CLICK_SPREAD: usize = 4;

/// One of the five empty worlds off the edges of the town map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    WestHighway,
    EastHighway,
    SouthWoods,
    EastMeadow,
    NorthRidge,
}

/// Which end of a way: where it leaves the town, or where it leaves the area (back to town).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaySide {
    Town,
    Area,
}

/// An edge of the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    North,
    South,
    East,
    West,
}

impl Edge {
    fn opposite(self) -> Edge {
        match self {
            Edge::North => Edge::South,
            Edge::South => Edge::North,
            Edge::East => Edge::West,
            Edge::West => Edge::East,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Edge::North => "north",
            Edge::South => "south",
            Edge::East => "east",
            Edge::West => "west",
        }
    }
}

/// The square's centre, as in `seed_classic_village`.
fn square() -> (isize, isize) {
    ((WORLD_W / 2) as isize, (WORLD_H / 2) as isize + 1)
}

/// The highway's first row (it is two wide): the same in town and out on the highway.
fn highway_row() -> usize {
    (square().1 + HIGHWAY_DY) as usize
}

impl Area {
    pub const ALL: [Area; 5] = [
        Area::WestHighway,
        Area::EastHighway,
        Area::SouthWoods,
        Area::EastMeadow,
        Area::NorthRidge,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Area::WestHighway => "West Highway",
            Area::EastHighway => "East Highway",
            Area::SouthWoods => "South Woods",
            Area::EastMeadow => "East Meadow",
            Area::NorthRidge => "North Ridge",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Area::WestHighway => "west-highway",
            Area::EastHighway => "east-highway",
            Area::SouthWoods => "south-woods",
            Area::EastMeadow => "east-meadow",
            Area::NorthRidge => "north-ridge",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Area> {
        Area::ALL.into_iter().find(|a| a.slug() == slug.trim())
    }

    /// The area an empty world's id names (`<town>__<slug>`), if it is one.
    pub fn from_world_id(world_id: &str) -> Option<Area> {
        let (_, slug) = world_id.rsplit_once(WORLD_ID_JOIN)?;
        Area::from_slug(slug)
    }

    fn is_highway(self) -> bool {
        matches!(self, Area::WestHighway | Area::EastHighway)
    }

    /// The edge of the town map this way leaves by.
    fn town_edge(self) -> Edge {
        match self {
            Area::WestHighway => Edge::West,
            Area::EastHighway | Area::EastMeadow => Edge::East,
            Area::SouthWoods => Edge::South,
            Area::NorthRidge => Edge::North,
        }
    }

    fn edge(self, side: WaySide) -> Edge {
        match side {
            WaySide::Town => self.town_edge(),
            WaySide::Area => self.town_edge().opposite(),
        }
    }

    /// The first of the two rows (east and west edges) or columns (north and south edges) the
    /// road or trail crosses the edge on: the same at both ends, so you come out where you went in.
    fn along(self) -> usize {
        let (vx, _) = square();
        match self {
            Area::WestHighway | Area::EastHighway => highway_row(),
            Area::EastMeadow => 103,
            Area::SouthWoods => (vx - 61) as usize,
            Area::NorthRidge => (vx + 9) as usize,
        }
    }
}

/// The tile where the way's road or trail meets the edge of the map, on the given side.
pub fn way_crossing(area: Area, side: WaySide) -> (usize, usize) {
    let a = area.along();
    match area.edge(side) {
        Edge::West => (0, a),
        Edge::East => (WORLD_W - 1, a),
        Edge::North => (a, 0),
        Edge::South => (a, WORLD_H - 1),
    }
}

/// The ways off the map whose end is at tile `(x, y)`: within a few tiles of the edge, on or
/// beside the road or trail. Both ends of the same spot can match (the West Highway's town end
/// is where the East Highway's area end is), so the page picks the one for the world it's in.
pub fn ways_at(x: usize, y: usize) -> Vec<(Area, WaySide)> {
    let mut out = Vec::new();
    for area in Area::ALL {
        for side in [WaySide::Town, WaySide::Area] {
            let a = area.along();
            let near = |v: usize| v + CLICK_SPREAD >= a && v <= a + 1 + CLICK_SPREAD;
            let hit = match area.edge(side) {
                Edge::West => x < CLICK_DEPTH && near(y),
                Edge::East => x + CLICK_DEPTH >= WORLD_W && near(y),
                Edge::North => y < CLICK_DEPTH && near(x),
                Edge::South => y + CLICK_DEPTH >= WORLD_H && near(x),
            };
            if hit {
                out.push((area, side));
            }
        }
    }
    out
}

/// Lays the two-wide road or trail from the edge of the map `depth` tiles in, right to the
/// map's very edge (where ordinary roads stop short).
fn lay_to_edge(world: &mut World, area: Area, side: WaySide, depth: usize) {
    let kind = if area.is_highway() { TileKind::Road } else { TileKind::Path };
    let a = area.along();
    let depth = depth.min(WORLD_W);
    for i in 0..depth {
        for j in 0..2 {
            let (x, y) = match area.edge(side) {
                Edge::West => (i, a + j),
                Edge::East => (WORLD_W.saturating_sub(1 + i), a + j),
                Edge::North => (a + j, i),
                Edge::South => (a + j, WORLD_H.saturating_sub(1 + i)),
            };
            if x < WORLD_W && y < WORLD_H && world.tile(x, y).is_land_walkable() {
                let idx = y * WORLD_W + x;
                world.tiles[idx] = kind;
                world.resource_hp[idx] = 0;
            }
        }
    }
}

/// Runs the highway's two ends and the three trails right off the edges of the town map. The
/// town's own roads and trails are laid up to here in `seed_classic_village`.
pub(super) fn lay_ways_out_of_town(world: &mut World) {
    for area in Area::ALL {
        let depth = if area.is_highway() { 4 } else { 12 };
        lay_to_edge(world, area, WaySide::Town, depth);
    }
}

/// Makes the empty world for `area`: the same land as the town's (a meadow ragged at the edges
/// in the redwoods, groves, wildflowers, boulders), with nothing built on it and no one in it.
/// The road or trail you left town on comes in at the edge facing back towards town.
pub fn seed_area(world: &mut World, area: Area) {
    let (vx, vy) = square();
    clear_town_meadow(world, vx, vy);

    if area.is_highway() {
        // The highway runs on right across this world, edge to edge.
        lay_to_edge(world, area, WaySide::Area, WORLD_W);
    } else {
        // In from the edge, then a winding trail into the middle of the meadow.
        lay_to_edge(world, area, WaySide::Area, 12);
        let a = area.along() as isize;
        let start = match area.edge(WaySide::Area) {
            Edge::North => (a, 11),
            Edge::South => (a, WORLD_H as isize - 12),
            Edge::West => (11, a),
            Edge::East => (WORLD_W as isize - 12, a),
        };
        let mid = ((start.0 + vx) / 2 + 6, (start.1 + vy) / 2 - 4);
        paint_lane(world, TileKind::Path, &[start, mid, (vx, vy)], 1.3);
    }

    clear_trees_around_roads_and_shops(world);
    plant_town_redwoods(world, vx, vy);
    scatter_meadow_decor(world, vx, vy);

    world.events.clear();
    world.push_event(format!(
        "* {} — open country past the edge of town, with nothing built on it yet. Follow the {} off the {} edge to get back to town.",
        area.name(),
        if area.is_highway() { "highway" } else { "trail" },
        area.edge(WaySide::Area).word(),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn laid(w: &World, x: usize, y: usize) -> bool {
        matches!(w.tile(x, y), TileKind::Road | TileKind::Path)
    }

    #[test]
    fn world_ids_name_their_areas() {
        assert_eq!(Area::from_world_id("village-t592__west-highway"), Some(Area::WestHighway));
        assert_eq!(Area::from_world_id("my_town__north-ridge"), Some(Area::NorthRidge));
        assert_eq!(Area::from_world_id("village-t592"), None);
        assert_eq!(Area::from_world_id("village-t592__nowhere"), None);
    }

    #[test]
    fn clicking_where_a_way_leaves_finds_it() {
        for area in Area::ALL {
            for side in [WaySide::Town, WaySide::Area] {
                let (x, y) = way_crossing(area, side);
                assert!(ways_at(x, y).contains(&(area, side)), "{:?} {:?}", area, side);
            }
        }
        assert!(ways_at(WORLD_W / 2, WORLD_H / 2).is_empty());
    }

    #[test]
    fn town_roads_run_off_the_map_at_every_way() {
        let w = World::generate_empty_with_config(42, &crate::world::WorldGenConfig::classic());
        for area in Area::ALL {
            let (x, y) = way_crossing(area, WaySide::Town);
            assert!(laid(&w, x, y), "{:?}: the road or trail must reach the edge", area);
        }
        assert_eq!(w.custom_structures.len(), 18, "no signs: the road itself is the way");
    }

    #[test]
    fn each_area_is_empty_land_with_the_road_back() {
        for seed in [7u64, 42, 31337] {
            for area in Area::ALL {
                let w = World::generate_area(seed, area);
                assert!(w.units.is_empty(), "{:?}: no one lives out here", area);
                assert!(w.custom_structures.is_empty(), "{:?}: nothing built", area);
                let (x, y) = way_crossing(area, WaySide::Area);
                assert!(laid(&w, x, y), "{:?}: the way back must reach the edge", area);
                // Connected: follow the road or trail from the edge into the middle of the map.
                let mut seen = vec![false; WORLD_W * WORLD_H];
                let mut stack = vec![(x, y)];
                let mut reached_middle = false;
                while let Some((cx, cy)) = stack.pop() {
                    if seen[cy * WORLD_W + cx] || !laid(&w, cx, cy) {
                        continue;
                    }
                    seen[cy * WORLD_W + cx] = true;
                    if cx.abs_diff(WORLD_W / 2) < 30 && (area.is_highway() || cy.abs_diff(WORLD_H / 2) < 30) {
                        reached_middle = true;
                    }
                    if cx > 0 {
                        stack.push((cx - 1, cy));
                    }
                    if cy > 0 {
                        stack.push((cx, cy - 1));
                    }
                    if cx + 1 < WORLD_W {
                        stack.push((cx + 1, cy));
                    }
                    if cy + 1 < WORLD_H {
                        stack.push((cx, cy + 1));
                    }
                }
                assert!(reached_middle, "{:?}: the way back must lead into the world", area);
                let plains = w.tiles.iter().filter(|&&t| t == TileKind::Plains).count();
                let forest = w.tiles.iter().filter(|&&t| t == TileKind::Forest).count();
                assert!(plains > WORLD_W * WORLD_H / 5, "{:?}: meadow too small ({})", area, plains);
                assert!(forest > WORLD_W * WORLD_H / 10, "{:?}: woods too thin ({})", area, forest);
            }
        }
    }
}

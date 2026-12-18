//! Northern California small-town look shared by the core, the Bevy game and the server's
//! selfie renderer: redwood ridges instead of mountains, no ore, no ocean or lakes, golden
//! summer-grass valleys.

use crate::world::{fbm, TileKind, World, WORLD_H, WORLD_W};

/// Grass colour that meadows fade into where the summer grass has turned golden.
pub const GOLDEN_GRASS: [u8; 3] = [196, 170, 96];

/// How golden the grass is at tile `(x, y)`: 0.0 = green, up to ~0.6 in the driest patches.
/// Smooth over several tiles, so meadows form broad golden patches rather than speckles.
pub fn meadow_gold(x: usize, y: usize) -> f32 {
    let n = fbm(x as f32 * 0.075 + 31.0, y as f32 * 0.075 + 7.0, 0x601D_6A55);
    let t = ((n - 0.50) / 0.16).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t) * 0.6
}

/// Turns a freshly generated world into inland Northern California country:
/// - hills and mountains become redwood-forested ridges with grassy clearings,
/// - every ore and exotic block (coal, iron, diamond, redstone, obsidian, glowstone, netherrack,
///   TNT, lava, scorched ground, clay, ice) becomes whatever natural ground surrounds it,
/// - the ocean, lakes and beaches dry out into broad golden-grass valleys dotted with redwood
///   groves, so the map is all land.
pub(crate) fn make_town_terrain(world: &mut World) {
    let seed = world.seed;

    // 1. Ridges: mostly redwood forest, with meadow clearings in smooth patches.
    for y in 0..WORLD_H {
        for x in 0..WORLD_W {
            let idx = y * WORLD_W + x;
            if matches!(world.tiles[idx], TileKind::Hills | TileKind::Mountain) {
                let n = fbm(
                    x as f32 * 0.11 + 17.0,
                    y as f32 * 0.11 + 5.0,
                    seed ^ 0x5EED_C0A5,
                );
                let new = if n > 0.40 { TileKind::Forest } else { TileKind::Plains };
                world.tiles[idx] = new;
                world.resource_hp[idx] = new.initial_resource_charges();
            }
        }
    }

    // 2. Everything else that doesn't belong takes on the ground around it.
    let before = world.tiles.clone();
    for y in 0..WORLD_H {
        for x in 0..WORLD_W {
            let idx = y * WORLD_W + x;
            let t = before[idx];
            let default = match t {
                TileKind::CoalOre
                | TileKind::IronOre
                | TileKind::DiamondOre
                | TileKind::RedstoneOre
                | TileKind::Obsidian
                | TileKind::Glowstone
                | TileKind::Netherrack
                | TileKind::TNT
                | TileKind::Lava
                | TileKind::Scorched => TileKind::Plains,
                TileKind::Clay | TileKind::Ice => TileKind::Plains,
                _ => continue,
            };
            // Neighbour majority among natural ground (and water, for ice floes).
            let mut counts = [0u8; 2]; // plains, forest
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx < 0 || ny < 0 || nx >= WORLD_W as isize || ny >= WORLD_H as isize {
                        continue;
                    }
                    match before[ny as usize * WORLD_W + nx as usize] {
                        TileKind::Plains => counts[0] += 1,
                        TileKind::Forest => counts[1] += 1,
                        _ => {}
                    }
                }
            }
            let new = if counts[1] > counts[0] { TileKind::Forest } else { default };
            world.tiles[idx] = new;
            world.resource_hp[idx] = new.initial_resource_charges();
        }
    }

    // 3. No ocean, lakes or beaches: the water and sand dry out into open golden-grass valley
    //    land, with a redwood grove here and there.
    for y in 0..WORLD_H {
        for x in 0..WORLD_W {
            let idx = y * WORLD_W + x;
            if matches!(
                world.tiles[idx],
                TileKind::DeepOcean | TileKind::ShallowWater | TileKind::Sand
            ) {
                let n = fbm(
                    x as f32 * 0.09 + 3.0,
                    y as f32 * 0.09 + 11.0,
                    seed ^ 0x0DD_BA11,
                );
                let new = if n > 0.58 { TileKind::Forest } else { TileKind::Plains };
                world.tiles[idx] = new;
                world.resource_hp[idx] = new.initial_resource_charges();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::WorldGenConfig;

    #[test]
    fn town_has_no_mountains_ore_or_water() {
        for seed in [1u64, 42, 2026, 9001] {
            let world = World::generate_empty_with_config(seed, &WorldGenConfig::classic());
            for (i, t) in world.tiles.iter().enumerate() {
                assert!(
                    !matches!(
                        t,
                        TileKind::Hills
                            | TileKind::Mountain
                            | TileKind::CoalOre
                            | TileKind::IronOre
                            | TileKind::DiamondOre
                            | TileKind::RedstoneOre
                            | TileKind::Obsidian
                            | TileKind::Glowstone
                            | TileKind::Netherrack
                            | TileKind::TNT
                            | TileKind::Lava
                            | TileKind::Ice
                            | TileKind::Clay
                            | TileKind::DeepOcean
                            | TileKind::ShallowWater
                            | TileKind::Sand
                    ),
                    "seed {seed}: tile {i} is still {:?}",
                    t
                );
            }
        }
    }

    #[test]
    fn town_stays_free_of_ore_while_running() {
        let mut world = World::generate_empty_with_config(2026, &WorldGenConfig::classic());
        for _ in 0..400 {
            world.tick();
        }
        let ore = world
            .tiles
            .iter()
            .filter(|t| {
                matches!(
                    t,
                    TileKind::CoalOre
                        | TileKind::IronOre
                        | TileKind::DiamondOre
                        | TileKind::RedstoneOre
                        | TileKind::Obsidian
                        | TileKind::Glowstone
                )
            })
            .count();
        assert_eq!(ore, 0, "ore spawned in the town while it ran");
    }

    #[test]
    fn meadow_gold_is_bounded_and_varies() {
        let mut min = f32::MAX;
        let mut max = f32::MIN;
        for y in 0..WORLD_H {
            for x in 0..WORLD_W {
                let g = meadow_gold(x, y);
                assert!((0.0..=0.6).contains(&g));
                min = min.min(g);
                max = max.max(g);
            }
        }
        assert!(min < 0.05 && max > 0.3, "meadows should mix green and golden ({min}..{max})");
    }
}

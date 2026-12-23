//! Player characters: the ones made with the page's "New character" button. Each belongs to its
//! own `player-…` user (so it gets its own token for an AI to connect with later), stands still
//! until an AI gives it something to do, and carries a character sheet: gold, gems, experience
//! and six attributes, kept in its record (`appearance.sheet`) so it is saved with it.

use serde_json::{json, Value};
use uuid::Uuid;
use worldbox_core::{Race, Unit};

use crate::db::CharacterRecord;
use crate::sim::parse_race;

/// Every player character's user id starts with this.
pub const PLAYER_USER_PREFIX: &str = "player-";

pub fn is_player(user_id: &str) -> bool {
    user_id.starts_with(PLAYER_USER_PREFIX)
}

pub const ATTRIBUTES: [&str; 6] = [
    "strength",
    "agility",
    "endurance",
    "intelligence",
    "charisma",
    "luck",
];

/// Each race's lean, added to a base of 10 (same order as `ATTRIBUTES`).
fn race_lean(race: Race) -> [i64; 6] {
    match race {
        Race::Human => [0, 0, 0, 1, 2, 1],
        Race::Elf => [-1, 3, -1, 2, 1, 0],
        Race::Dwarf => [2, -1, 3, 0, -1, 0],
        Race::Orc => [4, 0, 2, -2, -2, 0],
    }
}

/// A new character's sheet: 100 gold, no gems, no experience, and attributes of 10 plus their
/// race's lean plus a small roll (0-3) that comes from their id, so it never changes.
pub fn new_sheet(id: Uuid, race: Race) -> Value {
    let bytes = id.as_bytes();
    let lean = race_lean(race);
    let mut attrs = serde_json::Map::new();
    for (i, name) in ATTRIBUTES.iter().enumerate() {
        let roll = (bytes[i] % 4) as i64;
        attrs.insert(name.to_string(), json!((10 + lean[i] + roll).clamp(3, 20)));
    }
    json!({
        "gold": 100,
        "gems": 0,
        "experience": 0,
        "attributes": attrs,
    })
}

/// Level from experience: level n needs n x 100 more to reach the next.
/// Returns (level, experience into this level, experience this level needs).
pub fn level_for(xp: i64) -> (i64, i64, i64) {
    let mut level = 1;
    let mut left = xp.max(0);
    while left >= level * 100 {
        left -= level * 100;
        level += 1;
    }
    (level, left, level * 100)
}

/// The sheet a record carries, made now (and returned for saving) if it has none yet.
pub fn sheet_of(rec: &CharacterRecord) -> (Value, bool) {
    match rec.appearance.get("sheet") {
        Some(s) if s.is_object() => (s.clone(), false),
        _ => (new_sheet(rec.id, parse_race(&rec.race)), true),
    }
}

/// Everything the character sheet page shows: the saved sheet plus how the character is doing in
/// the world right now (health, attack, defence, speed, what they carry).
pub fn sheet_view(rec: &CharacterRecord, unit: Option<&Unit>, ai_connected: bool) -> Value {
    let (sheet, _) = sheet_of(rec);
    let xp = sheet.get("experience").and_then(Value::as_i64).unwrap_or(0);
    let (level, into, need) = level_for(xp);
    let race = parse_race(&rec.race);

    let stats = unit.map(|u| {
        json!({
            "hp": u.hp.round(),
            "max_hp": u.max_hp.round(),
            "attack": (race.base_atk() as f64 * 10.0).round() / 10.0,
            "defence_pct": ((1.0 - u.damage_multiplier() as f64) * 100.0).round(),
            "speed": (u.move_speed() as f64 * 100.0).round() / 100.0,
            "kills": u.kills,
            "age": u.age_years(),
            "traits": u.traits.summary(),
            "x": u.x.round(),
            "y": u.y.round(),
        })
    });

    let inventory = unit.map(|u| {
        let slot = |k: Option<worldbox_core::ItemKind>| k.map(|k| k.name().to_string());
        let custom: Vec<Value> = u
            .custom_items
            .iter()
            .map(|c| {
                json!({
                    "name": c.name,
                    "qty": c.qty,
                    "category": c.category,
                    "rarity": c.rarity.as_str(),
                    "rarity_label": c.rarity.label(),
                    "aura_color": c.rarity.aura_hex(),
                })
            })
            .collect();
        json!({
            "equipped": {
                "weapon": slot(u.inventory.weapon),
                "tool": slot(u.inventory.tool),
                "armor": slot(u.inventory.armor),
                "offhand": slot(u.inventory.offhand),
                "utility": slot(u.inventory.utility),
                "consumable": slot(u.inventory.consumable),
            },
            "wood": u.wood,
            "stone": u.stone,
            "boat": u.has_boat,
            "items": custom,
        })
    });

    json!({
        "id": rec.id,
        "name": rec.name,
        "race": race.name(),
        "bio": rec.bio,
        "personality": rec.personality,
        "created_at": rec.created_at,
        "gold": sheet.get("gold").cloned().unwrap_or(json!(0)),
        "gems": sheet.get("gems").cloned().unwrap_or(json!(0)),
        "experience": xp,
        "level": level,
        "level_progress": into,
        "level_needs": need,
        "attributes": sheet.get("attributes").cloned().unwrap_or(json!({})),
        "stats": stats,
        "inventory": inventory,
        "in_world": unit.is_some(),
        "ai_connected": ai_connected,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_climb_by_a_hundred_more_each_time() {
        assert_eq!(level_for(0), (1, 0, 100));
        assert_eq!(level_for(99), (1, 99, 100));
        assert_eq!(level_for(100), (2, 0, 200));
        assert_eq!(level_for(299), (2, 199, 200));
        assert_eq!(level_for(300), (3, 0, 300));
    }

    #[test]
    fn a_new_sheet_is_steady_and_in_range() {
        let id = Uuid::new_v4();
        for race in [Race::Human, Race::Elf, Race::Dwarf, Race::Orc] {
            let a = new_sheet(id, race);
            assert_eq!(a, new_sheet(id, race), "same id, same sheet");
            assert_eq!(a["gold"], 100);
            assert_eq!(a["gems"], 0);
            assert_eq!(a["experience"], 0);
            for name in ATTRIBUTES {
                let v = a["attributes"][name].as_i64().unwrap();
                assert!((3..=20).contains(&v), "{name} = {v}");
            }
        }
    }
}

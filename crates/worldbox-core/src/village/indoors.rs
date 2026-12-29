//! Getting about inside a building. A character goes in at the door and stands there: where to from
//! there is theirs to decide, by naming something in the room ("the fireplace", "the counter"), a
//! side of it, the door, or somebody in it.

use super::bar::{self, plain};
use super::seats;
use crate::world::{Unit, World};

/// What somebody's doing who isn't on their way anywhere.
pub const STANDING: &str = "Standing about";

/// Small words that don't say where.
const SMALL: [&str; 34] = [
    "the", "a", "an", "to", "at", "by", "in", "on", "of", "for", "up", "over", "near", "next", "and", "with", "from", "into", "go", "walk", "head", "stand", "move", "some", "their",
    "his", "her", "about", "round", "around", "somebody", "please", "is", "it",
];

fn telling(text: &str) -> Vec<String> {
    plain(text).split(' ').filter(|w| w.len() > 1 && !SMALL.contains(w)).map(|w| w.strip_suffix('s').filter(|w| w.len() > 3).unwrap_or(w).to_string()).collect()
}

/// The places there are to walk to in the room somebody's in, each by what's done there.
pub fn places(world: &World, u: &Unit) -> Vec<&'static str> {
    u.inside_home.map_or(Vec::new(), |(x, y)| world.home_spots_for(x, y).iter().map(|s| s.2).collect())
}

/// Where in the room a few words mean, as a room position, with what's done there.
fn find(world: &World, u: &Unit, text: &str) -> Option<((f32, f32), &'static str)> {
    let (hx, hy) = u.inside_home?;
    let words = telling(text);
    if words.is_empty() {
        return None;
    }
    let line = format!(" {} ", plain(text));
    // Somebody in there: up to them, not on top of them.
    let who = world.units.iter().filter(|o| o.id != u.id && o.hp > 0.0 && o.inside_home == Some((hx, hy)));
    if let Some(o) = who.into_iter().find(|o| {
        let name = plain(&o.name);
        line.contains(&format!(" {name} ")) || name.split(' ').any(|n| n.len() > 2 && n != "the" && words.len() == 1 && words[0] == n)
    }) {
        return Some(((o.home_room_x + 0.03, o.home_room_y + 0.02), "Talking with somebody"));
    }
    let score = |act: &str| {
        let act = telling(act);
        words.iter().filter(|w| act.iter().any(|a| a == *w || (w.len() > 3 && a.starts_with(w.as_str())))).count()
    };
    let best = world.home_spots_for(hx, hy).iter().map(|s| (score(s.2), s)).filter(|s| s.0 > 0).max_by_key(|s| s.0);
    if let Some((_, &(x, y, act))) = best {
        return Some(((x, y), act));
    }
    let any = |set: &[&str]| words.iter().any(|w| set.contains(&w.as_str()));
    Some((
        match () {
            _ if any(&["door", "doorway", "entrance", "exit"]) => (0.5, 0.88),
            _ if any(&["middle", "center", "centre"]) => (0.5, 0.5),
            _ if any(&["left"]) => (0.14, 0.5),
            _ if any(&["right"]) => (0.86, 0.5),
            _ if any(&["back"]) => (0.5, 0.3),
            _ if any(&["front"]) => (0.5, 0.78),
            _ => return None,
        },
        STANDING,
    ))
}

/// Walks to somewhere in the room they're in. `None` if there's nothing there by that name (or
/// they aren't in a room), and so nothing's done.
pub fn walk_to(world: &mut World, unit_id: u32, text: &str, now: i64) -> Option<Result<String, String>> {
    let at = world.units.iter().position(|u| u.id == unit_id)?;
    let ((x, y), act) = find(world, &world.units[at], text)?;
    let ui = match bar::awake(world, unit_id, now) {
        Ok(ui) => ui,
        Err(why) => return Some(Err(why)),
    };
    let (hx, hy) = world.units[ui].inside_home?;
    let (tx, ty) = world.interior_plane(hx, hy).map_or((x, y), |p| p.nearest_ground_norm(x, y));
    seats::get_down(world, ui);
    let u = &mut world.units[ui];
    (u.home_target_x, u.home_target_y, u.home_activity) = (tx, ty, act);
    // (Named by what's done there: that's what they're off to do.)
    if act != STANDING && plain(act) == plain(text) {
        let mut act = act.to_string();
        if let Some(c) = act.get_mut(0..1) {
            c.make_ascii_lowercase();
        }
        return Some(Ok(format!("{} is walking over, and will be {}.", u.name, act)));
    }
    let said = plain(text);
    let said = said.strip_prefix("the ").unwrap_or(&said);
    Some(Ok(format!("{} is walking over to {}{}.", u.name, if act == "Talking with somebody" { "" } else { "the " }, said)))
}

/// Walking somewhere in the room, out of a line typed to a character: "walk over to the fireplace",
/// "go and stand by the door". What comes after is what they're told to go to.
pub fn hear(said: &str) -> Option<String> {
    let line = plain(said);
    if format!(" {line} ").contains(" dont ") || line.split(' ').count() > 12 {
        return None;
    }
    let line = ["please ", "can you ", "could you ", "will you ", "ok ", "now "].iter().fold(line.as_str(), |l, w| l.strip_prefix(w).unwrap_or(l));
    let after = [
        "walk over to ", "walk up to ", "walk back to ", "walk to ", "go over to ", "go up to ", "go back to ", "go to ", "head over to ", "head to ", "move over to ", "move to ", "step up to ", "stand by ", "stand near ", "stand next to ", "stand at ",
        "go stand by ", "go and stand by ", "go stand at ", "go and stand at ", "go stand near ", "go and stand near ",
    ];
    after.iter().filter_map(|a| line.strip_prefix(a)).min_by_key(|r| r.len()).map(|r| r.trim_end_matches(" please").to_string()).filter(|r| r.len() > 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentScheduler, Race};

    const NOW: i64 = 1_700_000_000;

    #[test]
    fn people_stay_put_indoors_until_they_pick_somewhere() {
        let mut world = World::generate_for_world_id("norcal-town", 7);
        let mut sched = AgentScheduler::new();
        let id = sched.register_character(&mut world, "g".into(), "player".into(), "Guest".into(), Race::Human, String::new(), None, vec![]).unwrap().unit_id;
        world.units.iter_mut().for_each(|u| u.traits.add(crate::Traits::IMMORTAL));
        sched.step(&mut world, NOW, 600);
        let bank = bar::place_of(&world, "Pioneer Bank").unwrap();
        world.enter_home(id, bank.0, bank.1);
        let at = |w: &World| w.units.iter().find(|u| u.id == id).map(|u| (u.home_room_x, u.home_room_y, u.inside_home)).unwrap();
        let mut go = |world: &mut World, n: i64| {
            for i in 0..n {
                sched.step(world, NOW + i / 10, 600);
                world.tick();
            }
        };
        go(&mut world, 5);
        let was = at(&world);
        go(&mut world, 1500);
        assert_eq!(at(&world), was, "nobody told them to stir");
        let spots = places(&world, &world.units[0]);
        assert!(spots.len() >= 4);
        for spot in spots {
            let there = walk_to(&mut world, id, spot, NOW).expect(spot).unwrap();
            go(&mut world, 500);
            let u = &world.units[0];
            assert!((u.home_room_x - u.home_target_x).hypot(u.home_room_y - u.home_target_y) < 0.02, "{there}");
        }
        assert!(walk_to(&mut world, id, "the door", NOW).unwrap().unwrap().contains("the door"));
        assert_eq!(walk_to(&mut world, id, "the lighthouse", NOW), None);
        assert_eq!(hear("Walk over to the vault please").as_deref(), Some("the vault"));
        assert_eq!(hear("what's the vault"), None);
    }
}

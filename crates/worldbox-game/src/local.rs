//! Playing with no game server (the GitHub Pages site): the page runs the town here in the
//! browser instead of watching one a server runs. This does the server's share of the work:
//! builds the world for the world id the page is on (same seed as the server would use, so the
//! same town), moves the 15 residents in and runs their days and World Chat lines, places the
//! player's characters, and hands the page what its character sheet, quest marker, portrait and
//! map pictures need. Nothing here runs while a server is connected (authoritative mode).

use std::collections::HashMap;

use bevy::prelude::*;
use serde_json::{json, Value};
use worldbox_core::village::bank::Account;
use worldbox_core::village::casino::{Purse, Table};
use worldbox_core::village::residents::{self, TownTalk, RESIDENTS, RESIDENT_USER_ID};
use worldbox_core::village::travel::{self, Go, Mark};
use worldbox_core::village::{car_lot, seats, Spot};
use worldbox_core::{AgentScheduler, Race, TileKind, Unit, World, WORLD_H, WORLD_W};

use crate::chat::ChatRes;
use crate::SandboxRes;

#[path = "../../worldbox-server/src/icons.rs"]
#[allow(dead_code)]
mod icons;
#[path = "../../worldbox-server/src/bar_view.rs"]
mod bar_view;
#[path = "../../worldbox-server/src/shop_view.rs"]
mod shop_view;
#[path = "../../worldbox-server/src/car_view.rs"]
mod car_view;
#[path = "../../worldbox-server/src/bank_view.rs"]
mod bank_view;
#[path = "../../worldbox-server/src/travel_view.rs"]
mod travel_view;
#[path = "../../worldbox-server/src/casino_view.rs"]
mod casino_view;
#[path = "../../worldbox-server/src/selfie.rs"]
#[allow(dead_code)]
mod selfie;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
export function wb_local_pop_world() {
  const q = window.__wbLocalWorldQueue;
  if (Array.isArray(q) && q.length > 0) { const id = String(q[q.length - 1] || ''); q.length = 0; return id; }
  return '';
}
export function wb_local_pop_cmd() {
  const q = window.__wbLocalCmds;
  if (Array.isArray(q) && q.length > 0) return String(q.shift() || '');
  return '';
}
export function wb_local_publish(state) {
  try { window.__wbLocalState = JSON.parse(state); } catch (e) {}
  if (typeof window.__wbOnLocalState === 'function') { try { window.__wbOnLocalState(); } catch (e) {} }
}
export function wb_local_put(kind, key, value) {
  window[kind] = window[kind] || {};
  window[kind][key] = value;
}
export function wb_local_now_ms() { return Date.now(); }
"#)]
extern "C" {
    fn wb_local_pop_world() -> String;
    fn wb_local_pop_cmd() -> String;
    fn wb_local_publish(state: &str);
    fn wb_local_put(kind: &str, key: &str, value: &str);
    fn wb_local_now_ms() -> f64;
}

#[cfg(not(target_arch = "wasm32"))]
fn wb_local_pop_world() -> String {
    String::new()
}
#[cfg(not(target_arch = "wasm32"))]
fn wb_local_pop_cmd() -> String {
    String::new()
}
#[cfg(not(target_arch = "wasm32"))]
fn wb_local_publish(_state: &str) {}
#[cfg(not(target_arch = "wasm32"))]
fn wb_local_put(_kind: &str, _key: &str, _value: &str) {}
#[cfg(not(target_arch = "wasm32"))]
fn wb_local_now_ms() -> f64 {
    0.0
}

/// How often the residents' days are stepped (the server's step), and how many steps between
/// lines of town talk (the server's `TOWN_TALK_EVERY`).
const STEP_SECS: f32 = 0.1;
const TALK_EVERY: u64 = 100;

#[derive(Resource)]
pub struct LocalTown {
    world_id: String,
    sched: AgentScheduler,
    talk: TownTalk,
    accum: f32,
    steps: u64,
    publish_in: f32,
    /// Player character id -> its unit.
    players: HashMap<String, u32>,
    /// And its bank account, as the page last had it (the page keeps it).
    accounts: HashMap<String, Account>,
    /// And how it stands with the casinos, which the page keeps too.
    tables: HashMap<String, Table>,
}

impl Default for LocalTown {
    fn default() -> Self {
        Self {
            world_id: String::new(),
            sched: AgentScheduler::new(),
            talk: TownTalk::new(1),
            accum: 0.0,
            steps: 0,
            publish_in: 0.0,
            players: HashMap::new(),
            accounts: HashMap::new(),
            tables: HashMap::new(),
        }
    }
}

/// The server's seed for a world id (`db::deterministic_seed`), so a world looks the same here.
pub fn seed_for(world_id: &str) -> u64 {
    let mut h: u64 = 14695981039346656037;
    for b in world_id.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    ((h % 900_000) + 1000).max(1)
}

fn parse_race(raw: &str) -> Race {
    match raw.trim().to_ascii_lowercase().as_str() {
        "elf" => Race::Elf,
        "dwarf" => Race::Dwarf,
        "orc" => Race::Orc,
        _ => Race::Human,
    }
}

/// Moves the residents into a freshly built town (the server's `seed_town_residents`).
fn seed_residents(world: &mut World, sched: &mut AgentScheduler) {
    for (i, r) in RESIDENTS.iter().enumerate() {
        let Some(home) = residents::home_step(world, i) else { continue };
        let key = format!("resident-{}", i);
        let made = sched
            .register_character(
                world,
                key.clone(),
                RESIDENT_USER_ID.to_string(),
                r.name.to_string(),
                Race::Human,
                r.bio.to_string(),
                Some(home),
                vec![],
            )
            .map(|a| a.unit_id);
        if let Ok(unit_id) = made {
            let _ = sched.set_routine(&key, residents::routine(i));
            residents::move_in(world, unit_id, i);
        }
    }
}

/// Everyone who isn't inside goes in (the server's `ensure_all_units_inside_building`):
/// residents to their own place, anyone else to the nearest building with an inside.
/// (Not in open country, and not whoever's been sent out.)
fn keep_everyone_inside(world: &mut World, sched: &AgentScheduler) {
    if sched.open_country {
        return;
    }
    let out = sched.out_of_doors();
    let outside: Vec<(u32, String, f32, f32)> = world
        .units
        .iter()
        .filter(|u| u.hp > 0.0 && u.inside_home.is_none() && !out.contains(&u.id))
        .map(|u| (u.id, u.name.clone(), u.x, u.y))
        .collect();
    for (uid, name, ux, uy) in outside {
        if let Some(ri) = residents::resident_index(&name) {
            if residents::steer(world, uid, ri).is_some() {
                continue;
            }
        }
        let target = world
            .custom_structures
            .iter()
            .filter(|cs| world.interior_plane(cs.x, cs.y).is_some())
            .min_by(|a, b| {
                let da = (a.x as f32 + 0.5 - ux).powi(2) + (a.y as f32 + 0.5 - uy).powi(2);
                let db = (b.x as f32 + 0.5 - ux).powi(2) + (b.y as f32 + 0.5 - uy).powi(2);
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|cs| (cs.x, cs.y));
        if let Some((hx, hy)) = target {
            let quiet = world.events.len();
            world.enter_home(uid, hx, hy);
            world.events.truncate(quiet);
            if let Some(u) = world.units.iter_mut().find(|u| u.id == uid) {
                u.home_timer = u16::MAX;
            }
        }
    }
}

/// Builds the world for `world_id` and makes it the one on screen.
fn switch_world(sandbox: &mut SandboxRes, chat: &mut ChatRes, town: &mut LocalTown, world_id: &str) {
    let seed = seed_for(world_id);
    let mut world = World::generate_for_world_id(world_id, seed);
    let mut sched = AgentScheduler::new();
    sched.open_country = travel::open_country(Spot::from_world_id(world_id));
    seed_residents(&mut world, &mut sched);
    keep_everyone_inside(&mut world, &sched);
    sandbox.world = world;
    sandbox.mark_terrain_dirty();
    sandbox.selected_unit = None;
    sandbox.selected_dragon = None;
    sandbox.selected_kingdom = None;
    sandbox.selected_tile = None;
    sandbox.selected_home = None;
    sandbox.pending_camera_focus = true;
    chat.log.clear();
    chat.active_bubble = None;
    *town = LocalTown {
        world_id: world_id.to_string(),
        sched,
        talk: TownTalk::new(seed),
        ..Default::default()
    };
}

fn spawn_player(world: &mut World, town: &mut LocalTown, id: &str, name: &str, race: &str, bio: &str, n: usize, from: Option<Spot>) {
    if town.players.contains_key(id) {
        return;
    }
    // The same spot the server would pick: round the square, one after another.
    let angle = n as f32 * 2.399;
    let (cx, cy) = (WORLD_W as f32 / 2.0, WORLD_H as f32 / 2.0 + 1.0);
    let home = ((cx + 7.0 * angle.cos()).round().max(1.0) as usize, (cy + 5.0 * angle.sin()).round().max(1.0) as usize);
    // Out in the country, they come in by the road from where they were, or are in the middle of it.
    let here = Spot::from_world_id(&town.world_id);
    let home = if travel::open_country(here) { from.and_then(|f| travel::way_in(f, here)).map_or_else(|| travel::middle(here), |w| w.1) } else { home };
    let made = town
        .sched
        .register_character(
            world,
            id.to_string(),
            format!("player-{}", id),
            name.to_string(),
            parse_race(race),
            bio.to_string(),
            Some(home),
            vec![],
        )
        .map(|a| a.unit_id);
    if let Ok(unit_id) = made {
        town.players.insert(id.to_string(), unit_id);
        keep_everyone_inside(world, &town.sched);
    }
}

/// Gives a character back what they'd bought at the gun shop before the page was reloaded, held
/// and worn as it was (`shop` is the `shop_view::view` the page kept).
fn armed_as_before(world: &mut World, unit_id: u32, shop: &Value) {
    use worldbox_core::village::gun_shop;
    let Some(ui) = world.units.iter().position(|u| u.id == unit_id) else { return };
    for o in shop.get("owned").and_then(Value::as_array).into_iter().flatten() {
        let name = o.get("name").and_then(Value::as_str).unwrap_or("");
        let Some(i) = gun_shop::STOCK.iter().position(|g| g.name == name) else { continue };
        let Ok(id) = gun_shop::pack(world, ui, i) else { continue };
        if o.get("on").and_then(Value::as_bool) == Some(true) && !gun_shop::wear(&mut world.units[ui], id) {
            world.units[ui].held_item_id = Some(id);
        }
    }
}

/// Gives a character back their cars (`cars` is the `car_view::view` the page kept), and has them in
/// the one they were driving.
fn drives_as_before(world: &mut World, unit_id: u32, cars: &Value) {
    let lot = car_lot::shop_at(world).is_some();
    let Some(u) = world.units.iter_mut().find(|u| u.id == unit_id) else { return };
    let which = |v: Option<&Value>| v.and_then(Value::as_str).and_then(|n| car_lot::STOCK.iter().position(|r| r.name == n));
    for i in cars.get("owned").and_then(Value::as_array).into_iter().flatten().filter_map(|c| which(c.get("name"))) {
        u.cars |= 1 << i;
    }
    // (Back in town and indoors, it's back at the dealership.)
    if let Some(i) = which(cars.get("driving")).filter(|_| !(lot && u.inside_home.is_some())) {
        u.driving = i as u8 + 1;
    }
}

/// Gives a character back the drink in them and in their pack from before the page was reloaded
/// (`bar` is the `bar_view::view` the page kept).
fn drunk_as_before(world: &mut World, unit_id: u32, bar: &Value) {
    let Some(ui) = world.units.iter().position(|u| u.id == unit_id) else { return };
    let n = |v: &Value, k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
    let u = &mut world.units[ui];
    u.drinks = n(bar, "drinks").clamp(0, 9) as u8;
    u.drink_at = n(bar, "drink_at");
    u.out_until = n(bar, "out_until");
    u.last_drink = n(bar, "last_drink").clamp(0, 255) as u8;
    for c in bar.get("carrying").and_then(Value::as_array).into_iter().flatten() {
        let name = c.get("name").and_then(Value::as_str).unwrap_or("");
        if let Some(i) = worldbox_core::village::bar::find_drink(name) {
            let _ = worldbox_core::village::bar::pack(world, ui, i, n(c, "qty").clamp(1, 64) as u16);
        }
    }
}

/// What the page is told of something bought or done at the bar, the gun shop or the bank. The
/// page keeps the account (`books`) with the character, as it does the coins.
fn done_at_the_till(world: &World, uid: u32, account: &Account, table: &Table, cost: i64, text: String, now: i64) -> Value {
    let u = world.units.iter().find(|u| u.id == uid);
    json!({
        "text": text,
        "cost": cost,
        "bar": u.map(|u| bar_view::view(world, u, now)),
        "shop": u.map(|u| shop_view::view(world, u)),
        "bank": u.map(|u| bank_view::view(world, u, account, now)),
        "books": bank_view::save(account),
        "casino": u.map(|u| casino_view::view(world, u, table)),
        "tables": casino_view::save(table),
        "cars": u.map(|u| car_view::view(world, u)),
        "sitting": u.and_then(|u| seats::sitting(world, u)),
    })
}

/// Whether that's where Lucky Bend is.
fn lucky_bend(here: Spot) -> bool {
    here.slug() == Some(worldbox_core::village::casino_town::CASINO_AREA_SLUG)
}

/// The names of the buildings in town, wherever it is that's on screen.
fn town_places(town: &LocalTown, world: &World) -> Vec<String> {
    static TOWN: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let names = |w: &World| w.custom_structures.iter().map(|c| c.name.clone()).collect();
    match town.world_id.rsplit_once("__") {
        Some((id, _)) => TOWN.get_or_init(|| names(&World::generate_for_world_id(id, seed_for(id)))).clone(),
        None => names(world),
    }
}

/// Sends a character somewhere (the server's `WorldManager::go`). If it's in another world, says
/// which (`travel`), and the page takes them there and says so (`arrive`), with what's to be done
/// `then`.
fn go(world: &mut World, sched: &mut AgentScheduler, world_id: &str, id: &str, uid: u32, name: &str, go: &Go, now: i64) -> Result<String, Value> {
    let no = |why: String| json!({ "error": why });
    let here = Spot::from_world_id(world_id);
    let unit = world.units.iter().find(|u| u.id == uid).cloned().ok_or_else(|| no(format!("{name} isn't in the world right now.")))?;
    if let Some(why) = worldbox_core::village::bar::cant_move(&unit, now) {
        return Err(no(why));
    }
    // (Nobody takes the wheel after a few drinks.)
    if unit.drinks >= worldbox_core::village::bar::TIPSY {
        if let Some(c) = out_of_car(world, uid) {
            let left = format!("{name} has had too much to drink to drive, so the {c} went back to the dealership.");
            return match self::go(world, sched, world_id, id, uid, name, go, now) {
                Ok(text) => Ok(format!("{left} {text}")),
                Err(why) => Err(first_said(why, &left)),
            };
        }
    }
    let car = car_lot::driving(&unit).map(|i| car_lot::STOCK[i].name);
    let went = car.map_or("went".to_string(), |c| format!("drove the {c}"));
    let go = match go {
        Go::Way(edge) => match travel_view::way(here, *edge).map_err(no)? {
            Spot::TOWN => Go::Home,
            spot => Go::To(spot, Mark::All),
        },
        other => other.clone(),
    };
    let off = |spot: Spot, then: String| Err(json!({ "travel": "go", "slug": spot.slug().unwrap_or(""), "place": spot.name(), "then": then }));
    match go {
        Go::Home if !here.is_town() => Err(json!({ "travel": "home" })),
        Go::Home => {
            let c = sched.characters.get(id).map_or((unit.x as usize, unit.y as usize), |c| c.home);
            let far = |s: &worldbox_core::CustomStructure| (s.x as i32 - c.0 as i32).pow(2) + (s.y as i32 - c.1 as i32).pow(2);
            let door = world.custom_structures.iter().min_by_key(|s| far(s)).map(|s| (s.x, s.y)).unwrap_or(c);
            if !(car.is_some() && sched.walk(world, id, door)) && !worldbox_core::agent::go_inside(world, uid, door) {
                return Err(no(format!("{name} is in town already.")));
            }
            Ok(format!("{name} {went} home."))
        }
        Go::InTown(place) if !here.is_town() => off(Spot::TOWN, format!("in:{place}")),
        Go::InTown(place) => {
            set_down(world, sched, id, uid, &place).map_err(no)?;
            Ok(format!("{name} {went} to {}.", the(&place)))
        }
        Go::To(spot, mark) if spot != here => off(
            spot,
            match mark {
                Mark::All => String::new(),
                Mark::Inside(b) => format!("in:{b}"),
                Mark::At(x, y) => format!("at:{x},{y}"),
            },
        ),
        Go::To(spot, mark) => arrive(world, sched, id, uid, name, spot, spot, mark).map_err(no),
        Go::Outside => {
            let (x, y) = unit.inside_home.ok_or_else(|| no(format!("{name} is outside already.")))?;
            sched.walk(world, id, (x, y + 3));
            Ok(format!("{name} went outside."))
        }
        Go::Explore => {
            if !sched.roam(world, id) {
                return Err(no(format!("{name} couldn't find a way through.")));
            }
            Ok(match car {
                Some(c) => format!("{name} took the {c} out for a drive round {}.", travel_view::name(here)),
                None => format!("{name} went off to have a look round {}.", travel_view::name(here)),
            })
        }
        Go::Way(_) => unreachable!(),
    }
}

/// Out of whatever car they're in, which goes back to the dealership. What it was.
fn out_of_car(world: &mut World, uid: u32) -> Option<&'static str> {
    world.units.iter_mut().find(|u| u.id == uid).and_then(car_lot::put_back).map(|i| car_lot::STOCK[i].name)
}

/// The page's to say this too, before whatever comes of it all (or it's the whole of what's wrong).
fn first_said(mut why: Value, said: &str) -> Value {
    if why.get("error").is_none() {
        let rest = why.get("before").and_then(Value::as_str).map(|b| format!(" {b}")).unwrap_or_default();
        why["before"] = json!(format!("{said}{rest}"));
    }
    why
}

/// Sends a character somewhere in one of their cars (the server's `WorldManager::drive`). If that
/// starts with going back to town for it, the page is to ask `again` once they're there.
fn drive(world: &mut World, sched: &mut AgentScheduler, places: &[String], world_id: &str, id: &str, uid: u32, name: &str, ask: &car_view::Ask, now: i64) -> Result<String, Value> {
    let no = |why: String| json!({ "error": why });
    let here = Spot::from_world_id(world_id);
    let unit = world.units.iter().find(|u| u.id == uid).cloned().ok_or_else(|| no(format!("{name} isn't in the world right now.")))?;
    if let Some(why) = worldbox_core::village::bar::cant_move(&unit, now) {
        return Err(no(why));
    }
    let which = car_lot::could_drive(&unit, &ask.item).map_err(no)?;
    let (out, car) = (car_lot::driving(&unit) == Some(which), car_lot::STOCK[which].name);
    let to = match ask.to.trim() {
        "" => Go::Explore,
        to => travel_view::place(to, here, places).map_err(no)?,
    };
    let to = match to {
        Go::Way(edge) => match travel_view::way(here, edge).map_err(no)? {
            Spot::TOWN => Go::Home,
            spot => Go::To(spot, Mark::All),
        },
        Go::Outside => Go::Explore,
        // (Somewhere round here, once they've been back for the car.)
        Go::Explore if !here.is_town() && !out => Go::To(here, Mark::All),
        other => other,
    };
    if !out && !here.is_town() {
        let said = match &to {
            Go::To(spot, Mark::All) => spot.name().to_string(),
            Go::Home => "home".to_string(),
            _ => ask.to.clone(),
        };
        return Err(json!({ "travel": "town", "before": format!("{name} went back to town for the {car}."), "again": { "op": "car", "do": "drive", "item": car, "to": said } }));
    }
    if !out {
        car_lot::take_out(world, uid, car, now).map_err(no)?;
    }
    let done = go(world, sched, world_id, id, uid, name, &to, now);
    // (Not left sitting in it in the showroom.)
    if done.as_ref().is_err_and(|why| why.get("error").is_some()) {
        out_of_car(world, uid);
    }
    done
}

/// Has a character sit down (the server's `WorldManager::sit`), and whether they're off somewhere to
/// do it. If that's in another world, the page has them sit when they `arrive`.
fn sit(world: &mut World, sched: &mut AgentScheduler, places: &[String], world_id: &str, id: &str, uid: u32, name: &str, want: &str, to: &str, now: i64) -> Result<(String, bool), Value> {
    let no = |why: String| json!({ "error": why });
    let called = worldbox_core::village::bar::plain(to);
    let called = called.strip_prefix("the ").unwrap_or(&called).to_string();
    let named = world.custom_structures.iter().filter(|_| !called.is_empty()).find(|c| format!(" {} ", worldbox_core::village::bar::plain(&c.name)).contains(&format!(" {called} "))).map(|c| (c.x, c.y));
    if called.is_empty() || named.is_some() {
        return sched.sit(world, id, want, named, now).map(|t| (t, false)).map_err(no);
    }
    let to = travel_view::place(to, Spot::from_world_id(world_id), places).map_err(no)?;
    let went = go(world, sched, world_id, id, uid, name, &to, now).map_err(|mut why| {
        why["sit"] = json!(want);
        why
    })?;
    let sat = sit_there(world, sched, id, uid, name, want, now).map_err(no)?;
    Ok((format!("{went} {sat}"), true))
}

/// Down on a seat where they've just got to, or as soon as they've walked there.
fn sit_there(world: &mut World, sched: &mut AgentScheduler, id: &str, uid: u32, name: &str, want: &str, now: i64) -> Result<String, String> {
    if world.units.iter().any(|u| u.id == uid && u.inside_home.is_some()) {
        return sched.sit(world, id, want, None, now);
    }
    sched.sit_when_there(id, want);
    Ok(format!("{name} will sit down there."))
}

fn the(place: &str) -> String {
    if place.starts_with("The ") || place.contains("'s ") {
        place.to_string()
    } else {
        format!("the {place}")
    }
}

/// Into a building here: on foot if they're out of doors, straight in if they aren't.
fn set_down(world: &mut World, sched: &mut AgentScheduler, id: &str, uid: u32, building: &str) -> Result<(), String> {
    let door = world.custom_structures.iter().find(|c| c.name.eq_ignore_ascii_case(building)).map(|c| (c.x, c.y)).ok_or_else(|| format!("There's no {building} here."))?;
    let on_foot = world.units.iter().any(|u| u.id == uid && (u.inside_home.is_none() || car_lot::driving(u).is_some()));
    if !(on_foot && sched.walk(world, id, door)) {
        worldbox_core::agent::go_inside(world, uid, door);
    }
    Ok(())
}

/// Just come to a place (or there already): off to what they came for.
fn arrive(world: &mut World, sched: &mut AgentScheduler, id: &str, uid: u32, name: &str, from: Spot, here: Spot, mark: Mark) -> Result<String, String> {
    let car = car_of(world, uid);
    let there = match mark {
        Mark::Inside(b) if !travel::open_country(here) => straight_in(world, uid, b).is_ok(),
        Mark::Inside(b) => set_down(world, sched, id, uid, b).is_ok(),
        _ if !travel::open_country(here) => true,
        Mark::At(x, y) => sched.walk(world, id, (x, y)),
        Mark::All => sched.walk(world, id, travel::middle(here)),
    };
    if !there {
        return Err(format!("{name} couldn't find a way there."));
    }
    Ok(match mark {
        Mark::Inside(b) if from == here && !travel::open_country(here) => format!("{name} {} to {}.", car.map_or("went".to_string(), |c| format!("drove the {c}")), the(b)),
        Mark::All if from == here => format!("{name} is in {} already.", here.name()),
        _ => travel::told(name, from, here, mark, car),
    })
}

fn car_of(world: &World, uid: u32) -> Option<&'static str> {
    world.units.iter().find(|u| u.id == uid).and_then(car_lot::driving).map(|i| car_lot::STOCK[i].name)
}

/// Into a building here, with no walking to it.
fn straight_in(world: &mut World, uid: u32, building: &str) -> Result<(), String> {
    let door = world.custom_structures.iter().find(|c| c.name.eq_ignore_ascii_case(building)).map(|c| (c.x, c.y)).ok_or_else(|| format!("There's no {building} here."))?;
    worldbox_core::agent::go_inside(world, uid, door);
    Ok(())
}

/// Something at the casinos. If it's done in the other world to this one, says which that is
/// (`travel`), and the page takes them there and asks again.
fn at_the_casino(world: &mut World, here: Spot, uid: u32, name: &str, ask: &casino_view::Ask, table: &mut Table, purse: &mut Purse, seed: u64, now: i64) -> Result<String, Value> {
    let no = |why: String| json!({ "error": why });
    if *ask == casino_view::Ask::Home {
        return Err(if !here.is_town() { json!({ "travel": "home" }) } else { no(format!("{} is in town already.", name)) });
    }
    ask.check(name, table, purse).map_err(no)?;
    if !lucky_bend(here) {
        return Err(json!({ "travel": "casino" }));
    }
    casino_view::act(world, uid, table, purse, ask, seed, now).map_err(no)
}

/// (What they're driving as they set off, for the page to have them in when they get there.)
fn with_cars(mut why: Value, world: &World, uid: u32) -> Value {
    if why.get("error").is_none() {
        why["cars"] = json!(world.units.iter().find(|u| u.id == uid).map(|u| car_view::view(world, u)));
    }
    why
}

/// (Off somewhere, so the page goes along with them.)
fn with_trip(mut out: Value) -> Value {
    out["trip"] = json!(true);
    out
}

fn slugged(slug: &str) -> Spot {
    Spot::from_slug(slug).unwrap_or(Spot::TOWN)
}

fn data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", worldbox_core::b64_encode(png))
}

/// Takes the page's requests: which world to show, characters to place, pictures to draw.
pub fn local_commands(mut sandbox: ResMut<SandboxRes>, mut chat: ResMut<ChatRes>, mut town: ResMut<LocalTown>) {
    if crate::persist::is_authoritative_mode() {
        return;
    }
    let want = wb_local_pop_world();
    if !want.is_empty() && want != town.world_id {
        switch_world(&mut sandbox, &mut chat, &mut town, &want);
        town.publish_in = 0.0;
    }
    // A few requests a frame; map pictures of other worlds are slow, so at most one of those.
    let mut maps_left = 1;
    for _ in 0..8 {
        let raw = wb_local_pop_cmd();
        if raw.is_empty() {
            break;
        }
        let Ok(cmd) = serde_json::from_str::<Value>(&raw) else { continue };
        let s = |k: &str| cmd.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        match s("op").as_str() {
            "spawn" => {
                if s("world") != town.world_id {
                    continue;
                }
                let n = cmd.get("n").and_then(Value::as_u64).unwrap_or(0) as usize;
                let world = &mut sandbox.world;
                spawn_player(world, &mut town, &s("id"), &s("name"), &s("race"), &s("bio"), n, cmd.get("from").and_then(Value::as_str).map(slugged));
                if let (Some(uid), Some(bar)) = (town.players.get(&s("id")), cmd.get("bar")) {
                    drunk_as_before(world, *uid, bar);
                }
                if let (Some(uid), Some(shop)) = (town.players.get(&s("id")), cmd.get("shop")) {
                    armed_as_before(world, *uid, shop);
                }
                if let (Some(uid), Some(cars)) = (town.players.get(&s("id")), cmd.get("cars")) {
                    drives_as_before(world, *uid, cars);
                }
                town.accounts.insert(s("id"), bank_view::load(cmd.get("bank").unwrap_or(&Value::Null)));
                town.tables.insert(s("id"), casino_view::load(cmd.get("casino").unwrap_or(&Value::Null)));
                town.publish_in = 0.0;
            }
            // A line typed to a character: if it's about the bank, the gun shop or the bar, it's done
            // here and now. The page keeps the coins and the account, and says what's in them.
            "talk" => {
                let now = (wb_local_now_ms() / 1000.0) as i64;
                let table = casino_view::load(cmd.get("casino").unwrap_or(&Value::Null));
                let here = Spot::from_world_id(&town.world_id);
                let away = !here.is_town();
                let gold = cmd.get("gold").and_then(Value::as_i64).unwrap_or(0);
                let mut account = bank_view::load(cmd.get("bank").unwrap_or(&Value::Null));
                let world = &mut sandbox.world;
                let (gems, line) = (cmd.get("gems").and_then(Value::as_i64).unwrap_or(0), s("text"));
                // ("Hit" and "go home" only mean anything in the middle of a hand, or away from it.)
                let places = town_places(&town, world);
                let about_map = travel_view::wants_map(&line);
                // (Sitting down comes first: "go to the park and sit on a bench" is both.)
                let round_here: Vec<String> = world.custom_structures.iter().map(|c| c.name.clone()).chain(places.iter().cloned()).collect();
                let about_seat = if about_map { None } else { seats::hear(&line, &round_here) };
                let about_cars = if about_map || about_seat.is_some() { None } else { car_view::hear(&line) };
                if let (true, Some(&uid)) = (about_seat.is_some() || about_cars.is_some(), town.players.get(&s("id"))) {
                    let LocalTown { sched, world_id, .. } = &mut *town;
                    let (id, name) = (s("id"), s("name"));
                    let mut cost = 0;
                    let done = match (&about_seat, &about_cars) {
                        (Some(seats::Heard::Up), _) => bar_view::act(world, uid, &bar_view::Ask { what: "stand".to_string(), ..Default::default() }, gold, now).map(|(_, text)| (text, false)).map_err(|why| json!({ "error": why })),
                        (Some(seats::Heard::Sit(want, place)), _) => {
                            // ("Go to the lighthouse and sit on a bench": there, then sit.)
                            let to = place.clone().unwrap_or_else(|| match travel::hear(&line, here, &places) {
                                Some(Go::To(spot, _)) if spot != here => travel_view::name(spot).to_string(),
                                _ => String::new(),
                            });
                            sit(world, sched, &places, world_id, &id, uid, &name, want, &to, now)
                        }
                        (_, Some(car_view::Heard::Do(ask))) if ask.what == "drive" => drive(world, sched, &places, world_id, &id, uid, &name, ask, now).map(|text| (text, true)),
                        (_, Some(car_view::Heard::Do(ask))) if away && ask.needs_shop() => Err(json!({ "travel": "town" })),
                        _ => Ok(car_view::answer(world, uid, &line, gold, now).map(|(c, text)| { cost = c; (text, false) }).unwrap_or_default()),
                    };
                    let mut out = match done {
                        Ok((text, trip)) => {
                            let out = done_at_the_till(world, uid, &account, &table, cost, text, now);
                            if trip { with_trip(out) } else { out }
                        }
                        Err(why) => why.get("error").map(|w| json!({ "text": w })).unwrap_or_else(|| with_cars(why.clone(), world, uid)),
                    };
                    out["show_cars"] = json!(about_cars == Some(car_view::Heard::Stock));
                    wb_local_put("__wbLocalBar", &s("ask"), &out.to_string());
                    town.publish_in = 0.0;
                    continue;
                }
                let going = if about_map || about_cars.is_some() { None } else { travel::hear(&line, here, &places) };
                if about_map || going.is_some() {
                    let out = match (going, town.players.get(&s("id"))) {
                        (Some(to), Some(&uid)) => {
                            let LocalTown { sched, world_id, .. } = &mut *town;
                            if car_view::on_foot(&line) {
                                out_of_car(world, uid);
                            }
                            match go(world, sched, world_id, &s("id"), uid, &s("name"), &to, now) {
                                Ok(text) => with_trip(done_at_the_till(world, uid, &account, &table, 0, text, now)),
                                Err(why) => why.get("error").map(|w| json!({ "text": w })).unwrap_or_else(|| with_cars(why.clone(), world, uid)),
                            }
                        }
                        (Some(_), None) => json!({}),
                        (None, _) => json!({ "text": travel_view::MAP_LINE, "show_map": true }),
                    };
                    wb_local_put("__wbLocalBar", &s("ask"), &out.to_string());
                    town.publish_in = 0.0;
                    continue;
                }
                let casinos = casino_view::hear(&line).filter(|h| match h {
                    casino_view::Heard::Do(casino_view::Ask::Home) => away,
                    casino_view::Heard::Do(casino_view::Ask::Decide(_)) => table.hand.is_some(),
                    _ => true,
                });
                if let (Some(heard), Some(&uid)) = (&casinos, town.players.get(&s("id"))) {
                    let mut table = table;
                    let mut purse = Purse { coins: gold, gems };
                    let out = match heard {
                        casino_view::Heard::Board(game) => json!({ "text": casino_view::board_line(*game), "show_casino": game.map_or("", |g| g.key()) }),
                        casino_view::Heard::Do(ask) => {
                            let seed = cmd.get("seed").and_then(Value::as_u64).unwrap_or(1);
                            match at_the_casino(world, here, uid, &s("name"), ask, &mut table, &mut purse, seed, now) {
                                Ok(text) => {
                                    let mut out = done_at_the_till(world, uid, &account, &table, gold - purse.coins, text, now);
                                    out["gems"] = json!(purse.gems);
                                    out
                                }
                                // (Said, not shown as something gone wrong.)
                                Err(why) => why.get("error").map(|w| json!({ "text": w })).unwrap_or(why),
                            }
                        }
                    };
                    town.tables.insert(s("id"), table);
                    wb_local_put("__wbLocalBar", &s("ask"), &out.to_string());
                    town.publish_in = 0.0;
                    continue;
                }
                if away && casino_view::in_town_only(&line) {
                    wb_local_put("__wbLocalBar", &s("ask"), &json!({ "travel": "town" }).to_string());
                    continue;
                }
                let done = match town.players.get(&s("id")) {
                    Some(&uid) => bank_view::answer(world, uid, &mut account, &s("text"), gold, now)
                        .or_else(|| shop_view::answer(world, uid, &s("text"), gold, now))
                        .or_else(|| bar_view::answer(world, uid, &s("text"), gold, now).map(|a| (a.cost, a.text)))
                        .map(|(cost, text)| done_at_the_till(world, uid, &account, &table, cost, text, now)),
                    None => None,
                };
                let mut out = done.unwrap_or_else(|| json!({}));
                let bank = bank_view::hear(&s("text"));
                let shop = if bank.is_some() { None } else { shop_view::hear(&s("text")) };
                out["show_shop"] = json!(shop == Some(shop_view::Heard::Stock));
                out["show_menu"] = json!(bank.is_none() && shop.is_none() && bar_view::hear(&s("text")) == Some(bar_view::Heard::Menu));
                town.accounts.insert(s("id"), account);
                out["show_bank"] = json!(bank.is_some_and(|b| b.shows()));
                wb_local_put("__wbLocalBar", &s("ask"), &out.to_string());
                town.publish_in = 0.0;
            }
            // A bet at the casinos, a hand played on, gems bought or sold, or the trip there or back.
            "casino" => {
                let now = (wb_local_now_ms() / 1000.0) as i64;
                let n = |k: &str| cmd.get(k).and_then(Value::as_i64).unwrap_or(0);
                let mut table = casino_view::load(cmd.get("casino").unwrap_or(&Value::Null));
                let account = bank_view::load(cmd.get("bank").unwrap_or(&Value::Null));
                let here = Spot::from_world_id(&town.world_id);
                let mut purse = Purse { coins: n("gold"), gems: n("gems") };
                let in_gems = cmd.get("in_gems").and_then(Value::as_bool).unwrap_or(false);
                let seed = cmd.get("seed").and_then(Value::as_u64).unwrap_or(1);
                let world = &mut sandbox.world;
                let out = match town.players.get(&s("id")) {
                    Some(&uid) => match casino_view::Ask::one(&s("do"), &s("game"), &s("on"), cmd.get("amount").unwrap_or(&Value::Null), in_gems)
                        .map_err(|why| json!({ "error": why }))
                        .and_then(|ask| at_the_casino(world, here, uid, &s("name"), &ask, &mut table, &mut purse, seed, now))
                    {
                        Ok(text) => {
                            let mut out = done_at_the_till(world, uid, &account, &table, n("gold") - purse.coins, text, now);
                            out["gems"] = json!(purse.gems);
                            out
                        }
                        Err(why) => why,
                    },
                    None => json!({ "error": "They aren't in the town right now." }),
                };
                town.tables.insert(s("id"), table);
                wb_local_put("__wbLocalBar", &s("ask"), &out.to_string());
                town.publish_in = 0.0;
            }
            // Somewhere to go, picked off the map; or just come there, with what they came for to do.
            "go" | "arrive" => {
                let now = (wb_local_now_ms() / 1000.0) as i64;
                let table = casino_view::load(cmd.get("casino").unwrap_or(&Value::Null));
                let account = bank_view::load(cmd.get("bank").unwrap_or(&Value::Null));
                let world = &mut sandbox.world;
                let here = Spot::from_world_id(&town.world_id);
                let places = if s("op") == "go" { town_places(&town, world) } else { Vec::new() };
                let (id, name) = (s("id"), s("name"));
                let out = match town.players.get(&id).copied() {
                    Some(uid) => {
                        let LocalTown { sched, world_id, .. } = &mut *town;
                        let went = if s("op") == "go" {
                            travel_view::place(&s("to"), here, &places)
                                .map_err(|why| json!({ "error": why }))
                                .and_then(|to| go(world, sched, world_id, &id, uid, &name, &to, now))
                        } else {
                            let then = s("then");
                            let mark = match (then.strip_prefix("in:"), then.strip_prefix("at:").and_then(|t| t.split_once(','))) {
                                (Some(b), _) => travel::sights(here).into_iter().find(|n| *n == b).map(Mark::Inside),
                                (_, Some((x, y))) => x.parse().ok().zip(y.parse().ok()).map(|(x, y)| Mark::At(x, y)),
                                _ => Some(Mark::All),
                            };
                            match (mark, then.strip_prefix("in:")) {
                                (None, Some(b)) => straight_in(world, uid, b).map(|_| match cmd.get("car").and_then(Value::as_str) {
                                    Some(c) => format!("{name} drove the {c} back to {}.", the(b)),
                                    None => format!("{name} came back to town and went to {}.", the(b)),
                                }),
                                (mark, _) => arrive(world, sched, &id, uid, &name, slugged(&s("from")), here, mark.unwrap_or(Mark::All)),
                            }
                            .and_then(|text| match cmd.get("sit").and_then(Value::as_str) {
                                Some(want) => sit_there(world, sched, &id, uid, &name, want, now).map(|sat| format!("{text} {sat}")),
                                None => Ok(text),
                            })
                            .map_err(|why| json!({ "error": why }))
                        };
                        went.map_or_else(|why| with_cars(why, world, uid), |text| with_trip(done_at_the_till(world, uid, &account, &table, 0, text, now)))
                    }
                    None => json!({ "error": "They aren't in the world right now." }),
                };
                wb_local_put("__wbLocalBar", &s("ask"), &out.to_string());
                town.publish_in = 0.0;
            }
            // A car bought, sold, driven somewhere or put back; or a seat taken.
            "car" | "sit" => {
                let now = (wb_local_now_ms() / 1000.0) as i64;
                let table = casino_view::load(cmd.get("casino").unwrap_or(&Value::Null));
                let account = bank_view::load(cmd.get("bank").unwrap_or(&Value::Null));
                let gold = cmd.get("gold").and_then(Value::as_i64).unwrap_or(0);
                let world = &mut sandbox.world;
                let away = !Spot::from_world_id(&town.world_id).is_town();
                let places = town_places(&town, world);
                let (id, name) = (s("id"), s("name"));
                let out = match town.players.get(&id).copied() {
                    Some(uid) => {
                        let LocalTown { sched, world_id, .. } = &mut *town;
                        let no = |why: String| json!({ "error": why });
                        let done = if s("op") == "sit" {
                            sit(world, sched, &places, world_id, &id, uid, &name, &s("seat"), &s("to"), now).map(|(text, trip)| (0, text, trip))
                        } else {
                            car_view::Ask::one(&s("do"), &s("item"), &s("to")).map_err(no).and_then(|ask| match ask.what.as_str() {
                                "drive" => drive(world, sched, &places, world_id, &id, uid, &name, &ask, now).map(|text| (0, text, true)),
                                _ if away && ask.needs_shop() => Err(json!({ "travel": "town" })),
                                _ => car_view::act(world, uid, &ask, gold, now).map(|(cost, text)| (cost, text, false)).map_err(no),
                            })
                        };
                        match done {
                            Ok((cost, text, trip)) => {
                                let out = done_at_the_till(world, uid, &account, &table, cost, text, now);
                                if trip { with_trip(out) } else { out }
                            }
                            Err(why) => with_cars(why, world, uid),
                        }
                    }
                    None => json!({ "error": "They aren't in the world right now." }),
                };
                wb_local_put("__wbLocalBar", &s("ask"), &out.to_string());
                town.publish_in = 0.0;
            }
            "car_lot" => {
                wb_local_put("__wbLocalBar", "cars", &json!(car_view::stock()).to_string());
            }
            "casino_games" => {
                wb_local_put("__wbLocalBar", "casino", &casino_view::games().to_string());
            }
            // Coins put in the bank or taken out, or a loan.
            "bank" => {
                let now = (wb_local_now_ms() / 1000.0) as i64;
                let table = casino_view::load(cmd.get("casino").unwrap_or(&Value::Null));
                let here = Spot::from_world_id(&town.world_id);
                let away = !here.is_town();
                let gold = cmd.get("gold").and_then(Value::as_i64).unwrap_or(0);
                let mut account = bank_view::load(cmd.get("bank").unwrap_or(&Value::Null));
                let world = &mut sandbox.world;
                let out = match town.players.get(&s("id")) {
                    _ if away => json!({ "travel": "town" }),
                    Some(&uid) => match bank_view::Ask::one(&s("do"), cmd.get("amount").unwrap_or(&Value::Null))
                        .and_then(|ask| bank_view::act(world, uid, &mut account, &ask, gold, now))
                    {
                        Ok((cost, text)) => done_at_the_till(world, uid, &account, &table, cost, text, now),
                        Err(why) => json!({ "error": why }),
                    },
                    None => json!({ "error": "They aren't in the town right now." }),
                };
                town.accounts.insert(s("id"), account);
                wb_local_put("__wbLocalBar", &s("ask"), &out.to_string());
                town.publish_in = 0.0;
            }
            // A drink bought off the board, or one of theirs drunk.
            "drink" => {
                let now = (wb_local_now_ms() / 1000.0) as i64;
                let table = casino_view::load(cmd.get("casino").unwrap_or(&Value::Null));
                let here = Spot::from_world_id(&town.world_id);
                let away = !here.is_town();
                let gold = cmd.get("gold").and_then(Value::as_i64).unwrap_or(0);
                let account = bank_view::load(cmd.get("bank").unwrap_or(&Value::Null));
                let world = &mut sandbox.world;
                let out = match town.players.get(&s("id")) {
                    _ if away && casino_view::needs_bar(&s("do")) => json!({ "travel": "town" }),
                    Some(&uid) => match bar_view::Ask::one(&s("do"), &s("drink")).and_then(|ask| bar_view::act(world, uid, &ask, gold, now)) {
                        Ok((cost, text)) => done_at_the_till(world, uid, &account, &table, cost, text, now),
                        Err(why) => json!({ "error": why }),
                    },
                    None => json!({ "error": "They aren't in the town right now." }),
                };
                wb_local_put("__wbLocalBar", &s("ask"), &out.to_string());
                town.publish_in = 0.0;
            }
            // A weapon or armour bought off the price board, or one of theirs used or put away.
            "gear" => {
                let now = (wb_local_now_ms() / 1000.0) as i64;
                let table = casino_view::load(cmd.get("casino").unwrap_or(&Value::Null));
                let here = Spot::from_world_id(&town.world_id);
                let away = !here.is_town();
                let gold = cmd.get("gold").and_then(Value::as_i64).unwrap_or(0);
                let account = bank_view::load(cmd.get("bank").unwrap_or(&Value::Null));
                let world = &mut sandbox.world;
                let out = match town.players.get(&s("id")) {
                    _ if away && casino_view::needs_shop(&s("do")) => json!({ "travel": "town" }),
                    Some(&uid) => match shop_view::Ask::one(&s("do"), &s("item")).and_then(|ask| shop_view::act(world, uid, &ask, gold, now)) {
                        Ok((cost, text)) => done_at_the_till(world, uid, &account, &table, cost, text, now),
                        Err(why) => json!({ "error": why }),
                    },
                    None => json!({ "error": "They aren't in the town right now." }),
                };
                wb_local_put("__wbLocalBar", &s("ask"), &out.to_string());
                town.publish_in = 0.0;
            }
            "gun_shop" => {
                wb_local_put("__wbLocalBar", "stock", &json!(shop_view::stock()).to_string());
            }
            "bar_menu" => {
                wb_local_put("__wbLocalBar", "menu", &json!(bar_view::menu()).to_string());
            }
            "portrait" => {
                let url = match selfie::render_portrait_png(&sandbox.world, &s("name")) {
                    Ok(Some(png)) => data_url(&png),
                    _ => String::new(),
                };
                wb_local_put("__wbLocalPortraits", &s("id"), &url);
            }
            "map" => {
                let id = s("world");
                let png = if id == town.world_id {
                    selfie::render_world_map_png(&sandbox.world)
                } else {
                    if maps_left == 0 {
                        wb_local_put("__wbLocalMapsBusy", &id, "1");
                        continue;
                    }
                    maps_left -= 1;
                    selfie::render_world_map_png(&World::generate_for_world_id(&id, seed_for(&id)))
                };
                wb_local_put("__wbLocalMaps", &id, &png.map(|p| data_url(&p)).unwrap_or_default());
            }
            _ => {}
        }
    }
}

/// Runs the residents' days (and their World Chat lines) alongside the world's own ticks.
pub fn local_step(time: Res<Time>, mut sandbox: ResMut<SandboxRes>, mut town: ResMut<LocalTown>) {
    if crate::persist::is_authoritative_mode() || town.world_id.is_empty() {
        return;
    }
    town.accum += time.delta_secs().min(0.5);
    let mut n = 0;
    while town.accum >= STEP_SECS && n < 5 {
        town.accum -= STEP_SECS;
        n += 1;
        let now = (wb_local_now_ms() / 1000.0) as i64;
        let minute = worldbox_core::daytime::minute_of_day(crate::night::town_ms());
        let LocalTown { sched, talk, steps, .. } = &mut *town;
        let world = &mut sandbox.world;
        sched.step(world, now, minute);
        *steps += 1;
        if *steps % TALK_EVERY == 0 {
            residents::town_talk(world, sched, talk);
        }
        keep_everyone_inside(world, sched);
    }
    if n == 5 {
        town.accum = 0.0;
    }
}

/// The buildings, for visit quests: (name, x0, y0, x1, y1).
fn places_in(world: &World) -> Vec<(String, usize, usize, usize, usize)> {
    world
        .custom_structures
        .iter()
        .filter_map(|cs| {
            worldbox_core::custom_structure_tile_rect(cs.x, cs.y, cs.footprint)
                .map(|(x0, y0, x1, y1)| (cs.name.clone(), x0, y0, x1, y1))
        })
        .collect()
}

/// Where the gathering quests point from this character: the nearest trees and rocks.
fn gathering_targets(world: &World, u: &Unit) -> Value {
    let (ux, uy) = (u.x.max(0.0) as i64, u.y.max(0.0) as i64);
    let nearest = |want: &dyn Fn(TileKind) -> bool| -> Option<(usize, usize)> {
        let mut best: Option<(i64, usize, usize)> = None;
        for y in 0..WORLD_H {
            for x in 0..WORLD_W {
                if want(world.tile(x, y)) {
                    let d = (x as i64 - ux).pow(2) + (y as i64 - uy).pow(2);
                    if best.map_or(true, |b| d < b.0) {
                        best = Some((d, x, y));
                    }
                }
            }
        }
        best.map(|(_, x, y)| (x, y))
    };
    let spot = |name: &str, p: Option<(usize, usize)>| {
        p.map(|(x, y)| json!({ "name": name, "x": x as f64 + 0.5, "y": y as f64 + 1.0, "top": y as f64 - 1.0 }))
            .unwrap_or(Value::Null)
    };
    json!({
        "wood": spot("Trees", nearest(&|t| t == TileKind::Forest)),
        "stone": spot("Rocks", nearest(&|t| matches!(t, TileKind::Hills | TileKind::Mountain))),
    })
}

/// What the character sheet shows about a character in the world (the server's `sheet_view`
/// stats and inventory parts).
fn unit_view(world: &World, u: &Unit, race: Race, account: &Account, table: &Table) -> Value {
    use icons::{icon_data_url, item_kind_art, BOAT, STONE, WOOD};
    let inv = &u.inventory;
    let custom_weapon = u.held_item_id.and_then(|hid| {
        u.custom_items
            .iter()
            .find(|c| c.id == hid && worldbox_core::is_weapon_item(&c.category, &c.hold_style, &c.name))
    });
    let [body, head, shield] = worldbox_core::village::gun_shop::worn_items(u);
    let gear: Vec<Value> = [
        ("weapon", inv.weapon),
        ("tool", inv.tool),
        ("head", None),
        ("armor", inv.armor),
        ("offhand", inv.offhand),
        ("utility", inv.utility),
        ("consumable", inv.consumable),
    ]
    .into_iter()
    .map(|(slot, k)| match k {
        Some(k) => json!({ "slot": slot, "name": k.name(), "icon": icon_data_url(item_kind_art(k)) }),
        None => match match slot {
            "weapon" => custom_weapon,
            "head" => head,
            "armor" => body,
            "offhand" => shield,
            _ => None,
        } {
            Some(c) => json!({
                "slot": slot,
                "name": c.name,
                "qty": c.qty,
                "icon": icon_data_url(&c.art),
                "description": c.description,
                "category": c.category,
                "rarity": c.rarity.as_str(),
                "rarity_label": c.rarity.label(),
                "aura_color": c.rarity.aura_hex(),
                "from_held": slot == "weapon",
            }),
            None => json!({ "slot": slot }),
        },
    })
    .collect();
    let mut pack = Vec::new();
    if u.wood > 0 {
        pack.push(json!({ "name": "Wood", "qty": u.wood, "icon": icon_data_url(WOOD), "description": "Logs for building." }));
    }
    if u.stone > 0 {
        pack.push(json!({ "name": "Stone", "qty": u.stone, "icon": icon_data_url(STONE), "description": "Stone for building." }));
    }
    if u.has_boat {
        pack.push(json!({ "name": "Boat", "qty": 1, "icon": icon_data_url(BOAT), "description": "Lets you cross water." }));
    }
    for c in &u.custom_items {
        pack.push(json!({
            "name": c.name, "qty": c.qty, "icon": icon_data_url(&c.art), "description": c.description,
            "category": c.category, "rarity": c.rarity.as_str(), "rarity_label": c.rarity.label(),
            "aura_color": c.rarity.aura_hex(), "held": u.held_item_id == Some(c.id), "worn": u.worn.contains(&c.id),
        }));
    }
    let slot = |k: Option<worldbox_core::ItemKind>| k.map(|k| k.name().to_string());
    let weapon_name = slot(inv.weapon).or_else(|| custom_weapon.map(|c| c.name.clone()));
    let items: Vec<Value> = u
        .custom_items
        .iter()
        .map(|c| json!({ "name": c.name, "qty": c.qty, "category": c.category, "rarity": c.rarity.as_str(),
            "rarity_label": c.rarity.label(), "aura_color": c.rarity.aura_hex() }))
        .collect();
    json!({
        "stats": {
            "hp": u.hp.round(), "max_hp": u.max_hp.round(),
            "attack": ((race.base_atk() + worldbox_core::village::gun_shop::attack_of(u)) as f64 * 10.0).round() / 10.0,
            "defence_pct": ((1.0 - u.damage_multiplier() as f64) * 100.0).round(),
            "speed": (u.move_speed() as f64 * 100.0).round() / 100.0,
            "kills": u.kills, "age": u.age_years(), "traits": u.traits.summary(),
            "x": u.x.round(), "y": u.y.round(),
        },
        "inventory": {
            "equipped": {
                "weapon": weapon_name, "tool": slot(inv.tool), "armor": slot(inv.armor),
                "offhand": slot(inv.offhand), "utility": slot(inv.utility), "consumable": slot(inv.consumable),
            },
            "wood": u.wood, "stone": u.stone, "boat": u.has_boat, "items": items, "gear": gear, "pack": pack,
        },
        "x": u.x, "y": u.y, "wood": u.wood, "stone": u.stone, "kills": u.kills,
        "bar": bar_view::view(world, u, (wb_local_now_ms() / 1000.0) as i64),
        "shop": shop_view::view(world, u),
        "bank": bank_view::view(world, u, account, (wb_local_now_ms() / 1000.0) as i64),
        "casino": casino_view::view(world, u, table),
        "cars": car_view::view(world, u),
        "sitting": seats::sitting(world, u),
        "targets": gathering_targets(world, u),
    })
}

/// Tells the page, twice a second, how the player characters are doing and which are placed.
pub fn local_publish(time: Res<Time>, sandbox: Res<SandboxRes>, mut town: ResMut<LocalTown>) {
    if crate::persist::is_authoritative_mode() || town.world_id.is_empty() {
        return;
    }
    town.publish_in -= time.delta_secs();
    if town.publish_in > 0.0 {
        return;
    }
    town.publish_in = 0.5;
    let world = &sandbox.world;
    let mut players = serde_json::Map::new();
    for (id, uid) in &town.players {
        let Some(u) = world.units.iter().find(|u| u.id == *uid && u.hp > 0.0) else { continue };
        let race = town.sched.characters.get(id).map(|c| c.race).unwrap_or(Race::Human);
        players.insert(id.clone(), unit_view(world, u, race, town.accounts.get(id).unwrap_or(&Account::default()), town.tables.get(id).unwrap_or(&Table::default())));
    }
    let places: Vec<Value> = places_in(world)
        .into_iter()
        .map(|(n, x0, y0, x1, y1)| json!([n, x0, y0, x1, y1]))
        .collect();
    let names: Vec<&str> = world.units.iter().filter(|u| u.hp > 0.0).map(|u| u.name.as_str()).collect();
    let state = json!({
        "world": town.world_id,
        "names": names,
        "seed": world.seed,
        "places": places,
        "players": players,
    });
    wb_local_publish(&state.to_string());
}

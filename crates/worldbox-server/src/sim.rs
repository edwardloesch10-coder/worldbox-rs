use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::{broadcast, RwLock};
use uuid::Uuid;
use worldbox_core::daytime;
use worldbox_core::village::travel::{self, Go, Mark};
use worldbox_core::village::{car_lot, seats, Spot};
use worldbox_core::village::residents::{self, TownTalk, RESIDENTS, RESIDENT_USER_ID};
use worldbox_core::{
    format_hhmm, validate_and_normalize_routine, ActionTarget, ActiveBehavior, AdhocTask,
    AdhocTaskStatus, AgentAction, AgentActionKind, AgentCharacter, AgentScheduler, AgentStepEvent,
    OfflineAdhocSpec, OfflineAgentSpec, Race, RoutineBlock, RoutineBlockInput, World,
    WORLD_H, WORLD_W,
};

use crate::db::{AdhocTaskRecord, CharacterRecord, RoutineBlockRecord, Store};

/// How often (in 100 ms steps) one of the town's residents says something: about every 10 s.
const TOWN_TALK_EVERY: u64 = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSnapshot {
    pub character_id: String,
    pub user_id: String,
    pub unit_id: u32,
    pub name: String,
    pub race: String,
    pub bio: String,
    pub x: f32,
    pub y: f32,
    pub home_x: usize,
    pub home_y: usize,
    pub tier: String,
    pub activity: String,
    pub last_spoken: Option<String>,
    pub routine_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldSnapshot {
    pub world_id: String,
    pub tick: u64,
    pub clock_hhmm: String,
    pub total_units: usize,
    pub total_dragons: usize,
    pub agents: Vec<AgentSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnitDelta {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub hp: f32,
    pub wood: u8,
    pub stone: u8,
    pub has_boat: bool,
    pub attack_flash: u8,
    pub inside_home: Option<(usize, usize)>,
    pub home_room_x: f32,
    pub home_room_y: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BroadcastMessage {
    WorldState {
        world_id: String,
        tick: u64,
        sim_speed: u32,
        theme_line: String,
        state_b64: String,
        clock_hhmm: String,
    },
    UnitDeltas {
        world_id: String,
        tick: u64,
        sim_speed: u32,
        units: Vec<UnitDelta>,
    },
    Tick {
        world_id: String,
        tick: u64,
        clock_hhmm: String,
        agents: Vec<AgentSnapshot>,
    },
    Event {
        world_id: String,
        event_type: String,
        character_id: Option<String>,
        payload: Value,
        timestamp: String,
    },
    WorldStopped {
        world_id: String,
        reason: String,
        max_open: usize,
        open_worlds: Vec<String>,
    },
}

/// Hard development-phase cap on concurrently running room servers.
/// Any additional rooms remain fully stopped until explicitly restarted via the UI or API.
pub const MAX_OPEN_WORLDS: usize = 3;

/// The cap in force: [`MAX_OPEN_WORLDS`], unless `MAX_OPEN_WORLDS` is set in the environment (a
/// game on someone's own computer can afford more, so walking the map doesn't shut the town).
pub fn max_open_worlds() -> usize {
    static CAP: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *CAP.get_or_init(|| {
        std::env::var("MAX_OPEN_WORLDS")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .filter(|&n| n >= 1)
            .unwrap_or(MAX_OPEN_WORLDS)
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldStoppedInfo {
    pub world_id: String,
    pub reason: String,
    pub max_open: usize,
    pub open_worlds: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum WorldStartError {
    Stopped(WorldStoppedInfo),
    Internal(String),
}

impl std::fmt::Display for WorldStartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WorldStartError::Stopped(info) => write!(
                f,
                "Room server '{}' is stopped ({}). Active rooms ({}/{}): [{}]. Restart it from the UI or POST /api/worlds/{}/restart.",
                info.world_id,
                info.reason,
                info.open_worlds.len(),
                info.max_open,
                info.open_worlds.join(", "),
                info.world_id
            ),
            WorldStartError::Internal(err) => write!(f, "{}", err),
        }
    }
}

static ACTIVITY_SEQ: AtomicU64 = AtomicU64::new(1);

pub struct WorldManager {
    store: Store,
    worlds: RwLock<std::collections::HashMap<String, Arc<WorldRuntime>>>,
    stopped_worlds: RwLock<std::collections::HashSet<String>>,
    start_lock: tokio::sync::Mutex<()>,
}

/// Evict and hibernate a world after this many seconds with 0 viewers and 0 API requests.
const WORLD_IDLE_HIBERNATE_SECS: i64 = 120;

impl WorldManager {
    pub async fn start_all(store: Store) -> Arc<Self> {
        // Lazy-load worlds strictly on demand (never preload dormant DB worlds into 24/7 loops!).
        let mgr = Arc::new(Self {
            store,
            worlds: RwLock::new(std::collections::HashMap::new()),
            stopped_worlds: RwLock::new(std::collections::HashSet::new()),
            start_lock: tokio::sync::Mutex::new(()),
        });

        // Periodic idle reaper: flush & hibernate worlds with 0 viewers and no recent API activity.
        let reaper_mgr = Arc::clone(&mgr);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(30));
            loop {
                interval.tick().await;
                reaper_mgr.reap_idle_worlds().await;
            }
        });
        mgr
    }

    /// The world's runtime if it is running now (never starts one).
    pub async fn running(&self, raw_world_id: &str) -> Option<Arc<WorldRuntime>> {
        let id = crate::db::normalize_world_id(raw_world_id);
        self.worlds.read().await.get(&id).cloned()
    }

    pub async fn open_world_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.worlds.read().await.keys().cloned().collect();
        ids.sort();
        ids
    }

    pub async fn stopped_world_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.stopped_worlds.read().await.iter().cloned().collect();
        ids.sort();
        ids
    }

    pub async fn is_world_running(&self, raw_world_id: &str) -> bool {
        let id = crate::db::normalize_world_id(raw_world_id);
        self.worlds.read().await.contains_key(&id)
    }

    pub async fn is_world_stopped(&self, raw_world_id: &str) -> bool {
        let id = crate::db::normalize_world_id(raw_world_id);
        self.stopped_worlds.read().await.contains(&id)
    }

    async fn reap_idle_worlds(&self) {
        let now = Utc::now().timestamp();
        let candidates: Vec<(String, Arc<WorldRuntime>)> = self
            .worlds
            .read()
            .await
            .iter()
            .filter(|(_, rt)| {
                rt.tx.receiver_count() == 0
                    && now - rt.last_activity_epoch.load(Ordering::Relaxed)
                        >= WORLD_IDLE_HIBERNATE_SECS
            })
            .map(|(k, v)| (k.clone(), Arc::clone(v)))
            .collect();

        for (id, rt) in candidates {
            let _guard = self.start_lock.lock().await;
            // Re-check under write lock so we never evict a world that just gained a viewer
            let evicted = {
                let mut map = self.worlds.write().await;
                if let Some(cur) = map.get(&id) {
                    if cur.tx.receiver_count() == 0
                        && Utc::now().timestamp()
                            - cur.last_activity_epoch.load(Ordering::Relaxed)
                            >= WORLD_IDLE_HIBERNATE_SECS
                    {
                        map.remove(&id)
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(ev) = evicted {
                ev.stop_flag.store(true, Ordering::Relaxed);
                ev.flush_snapshot(false).await;
                eprintln!("[{}] Hibernated idle world (0 viewers)", rt.world_id);
            }
        }
    }

    /// Fully stops a running room server (flushes final snapshot to Supabase, kills its tick loop,
    /// notifies any connected WebSocket viewers with `WorldStopped`, and marks it stopped so it
    /// will not silently auto-restart until explicitly restarted).
    pub async fn stop_world(&self, raw_world_id: &str, reason: &str) -> bool {
        let _guard = self.start_lock.lock().await;
        self.stop_world_locked(raw_world_id, reason).await
    }

    async fn stop_world_locked(&self, raw_world_id: &str, reason: &str) -> bool {
        let id = crate::db::normalize_world_id(raw_world_id);
        self.stopped_worlds.write().await.insert(id.clone());

        let (removed, remaining_open) = {
            let mut map = self.worlds.write().await;
            let rem = map.remove(&id);
            let mut open: Vec<String> = map.keys().cloned().collect();
            open.sort();
            (rem, open)
        };

        if let Some(rt) = removed {
            rt.stop_flag.store(true, Ordering::Relaxed);
            let _ = rt.tx.send(BroadcastMessage::WorldStopped {
                world_id: id.clone(),
                reason: reason.to_string(),
                max_open: max_open_worlds(),
                open_worlds: remaining_open,
            });
            rt.flush_snapshot(false).await;
            eprintln!("[{}] Fully stopped room server ({})", id, reason);
            true
        } else {
            false
        }
    }

    /// Evicts and fully stops least-recently-active room(s) while open count >= MAX_OPEN_WORLDS.
    /// Prefers rooms with 0 active viewers first, then oldest activity sequence.
    async fn evict_lru_if_full_locked(&self, keep_id: Option<&str>) -> Option<String> {
        let mut last_evicted = None;
        loop {
            let victim: Option<String> = {
                let map = self.worlds.read().await;
                if map.len() < max_open_worlds() {
                    None
                } else {
                    map.iter()
                        .filter(|(k, _)| keep_id != Some(k.as_str()))
                        .min_by_key(|(k, rt)| {
                            (
                                rt.tx.receiver_count() > 0,
                                rt.last_activity_seq.load(Ordering::Relaxed),
                                (*k).clone(),
                            )
                        })
                        .map(|(k, _)| k.clone())
                }
            };
            let Some(victim_id) = victim else {
                break;
            };
            self.stop_world_locked(
                &victim_id,
                &format!("Stopped to keep at most {} active room servers during development", max_open_worlds()),
            )
            .await;
            last_evicted = Some(victim_id);
        }
        last_evicted
    }

    /// Passive world lookup/open used by WebSockets and API reads/writes.
    /// - If already running -> returns it.
    /// - If explicitly stopped OR 3 rooms are already open -> refuses to auto-start and returns
    ///   `WorldStartError::Stopped` so background tabs/polls never spin up >3 rooms or cause eviction loops.
    /// - Otherwise (< 3 open and not stopped) -> boots it on demand.
    pub async fn get_or_start_passive(
        &self,
        raw_world_id: &str,
        custom_name: Option<&str>,
    ) -> Result<Arc<WorldRuntime>, WorldStartError> {
        let id = crate::db::normalize_world_id(raw_world_id);
        if let Some(rt) = self.worlds.read().await.get(&id).cloned() {
            rt.touch();
            return Ok(rt);
        }

        let _guard = self.start_lock.lock().await;
        if let Some(rt) = self.worlds.read().await.get(&id).cloned() {
            rt.touch();
            return Ok(rt);
        }

        let open_worlds = self.open_world_ids().await;
        if self.stopped_worlds.read().await.contains(&id) {
            return Err(WorldStartError::Stopped(WorldStoppedInfo {
                world_id: id,
                reason: "This room server is currently stopped. Click Restart Server to start it again."
                    .to_string(),
                max_open: max_open_worlds(),
                open_worlds,
            }));
        }
        if open_worlds.len() >= max_open_worlds() {
            return Err(WorldStartError::Stopped(WorldStoppedInfo {
                world_id: id,
                reason: format!(
                    "Max {} active room servers are already running (dev limit). Click Restart Server to start this room and stop the oldest room.",
                    max_open_worlds()
                ),
                max_open: max_open_worlds(),
                open_worlds,
            }));
        }

        let rec = self
            .store
            .ensure_world(&id, custom_name)
            .await
            .map_err(WorldStartError::Internal)?;
        let rt = WorldRuntime::start(rec.id.clone(), rec.seed.max(1) as u64, self.store.clone(), Default::default()).await;
        self.worlds
            .write()
            .await
            .insert(rec.id.clone(), Arc::clone(&rt));
        Ok(rt)
    }

    /// Explicitly starts or restarts a room server from Supabase.
    /// If the room was already running, flushes and cleanly replaces its runtime.
    /// If 3 other rooms are running, gracefully flushes and fully stops the least-recently-used room first.
    pub async fn restart_world(
        &self,
        raw_world_id: &str,
        custom_name: Option<&str>,
    ) -> Result<(Arc<WorldRuntime>, Option<String>), String> {
        let _guard = self.start_lock.lock().await;
        let id = crate::db::normalize_world_id(raw_world_id);
        self.stopped_worlds.write().await.remove(&id);

        // If already running, flush and stop the previous runtime instance so restart is a true reload.
        let prev = self.worlds.write().await.remove(&id);
        // (Whoever was on the way somewhere goes on from where they'd got to.)
        let mut walks = worldbox_core::agent::Walks::default();
        if let Some(old_rt) = prev {
            old_rt.stop_flag.store(true, Ordering::Relaxed);
            old_rt.flush_snapshot(false).await;
            walks = old_rt.scheduler.read().await.walks();
        }

        // Enforce strict MAX_OPEN_WORLDS cap before starting this room.
        let evicted = self.evict_lru_if_full_locked(Some(&id)).await;

        let rec = self.store.ensure_world(&id, custom_name).await?;
        let rt = WorldRuntime::start(rec.id.clone(), rec.seed.max(1) as u64, self.store.clone(), walks).await;
        self.worlds
            .write()
            .await
            .insert(rec.id.clone(), Arc::clone(&rt));
        eprintln!(
            "[{}] Started/restarted room server (evicted: {:?})",
            rec.id, evicted
        );
        Ok((rt, evicted))
    }

    pub async fn get_or_start(
        &self,
        raw_world_id: &str,
        custom_name: Option<&str>,
    ) -> Result<Arc<WorldRuntime>, String> {
        self.get_or_start_passive(raw_world_id, custom_name)
            .await
            .map_err(|e| e.to_string())
    }

    /// Makes sure there's room to open the place somebody's going: if as many are open as may be, the
    /// one that's been quiet longest is put away (as it would be in a minute or two anyhow), so long
    /// as nobody's looking at it. It opens again whenever it's wanted.
    async fn make_way(&self, dest: &str, keep: &[&str]) {
        let _guard = self.start_lock.lock().await;
        // (An area shut to save room isn't shut to somebody going there.)
        if dest.contains("__") {
            self.stopped_worlds.write().await.remove(dest);
        }
        let quiet = {
            let mut map = self.worlds.write().await;
            if map.contains_key(dest) || map.len() < max_open_worlds() {
                return;
            }
            let id = map
                .iter()
                .filter(|(k, rt)| !keep.contains(&k.as_str()) && rt.tx.receiver_count() == 0)
                .min_by_key(|(k, rt)| (!k.contains("__"), rt.last_activity_seq.load(Ordering::Relaxed)))
                .map(|(k, _)| k.clone());
            id.and_then(|id| map.remove(&id))
        };
        if let Some(rt) = quiet {
            rt.stop_flag.store(true, Ordering::Relaxed);
            rt.flush_snapshot(false).await;
        }
    }

    /// Takes a character to another place on the map, or back to the town they came from, with all
    /// they have on them. They come in by the road or trail that leads there (or, at Lucky Bend and
    /// in town, are where they're wanted). Answers whether they went (they may be there already).
    pub async fn travel(&self, character_id: Uuid, spot: Spot, into: Option<&str>) -> Result<bool, String> {
        // (Nothing's bought or bet by somebody halfway there.)
        let _till = TILL.lock().await;
        let mut rec = self.store.get_character(character_id).await?.ok_or_else(|| "No such character".to_string())?;
        let town = crate::sheet::town_of(&rec);
        let dest = crate::sheet::world_of(&town, spot);
        if rec.world_id == dest {
            return Ok(false);
        }
        let shut = |_| format!("The road to {} is shut just now. Try again in a minute.", crate::travel_view::name(spot));
        let from = self.get_or_start(&rec.world_id, None).await.map_err(shut)?;
        self.make_way(&dest, &[&dest, &rec.world_id]).await;
        let to = self.get_or_start(&dest, None).await.map_err(shut)?;
        let others = self.store.list_characters_in_world(&dest).await?;
        if others.iter().any(|c| c.id != rec.id && c.name.eq_ignore_ascii_case(&rec.name)) {
            return Err(format!("There's another {} there already.", rec.name));
        }
        let _from = from.comings_and_goings.write().await;
        let _to = to.comings_and_goings.write().await;
        let unit = from.unit_of(&rec).await.ok_or_else(|| format!("{} isn't in the world right now.", rec.name))?;
        if let Some(why) = worldbox_core::village::bar::cant_move(&unit, Utc::now().timestamp()) {
            return Err(why);
        }

        // Where they'll be there, and where they lived in town for when they're back.
        if rec.appearance.get("sheet").is_none() {
            crate::sheet::spend(&mut rec, 0);
        }
        let old_unit = unit.id;
        if !spot.is_town() {
            // (Going on from one place to another, it's still the one trip.)
            if rec.appearance.pointer("/sheet/trip").is_none() {
                rec.appearance["sheet"]["trip"] = json!({ "town": town, "home_x": rec.home_x, "home_y": rec.home_y });
            }
            let door = if travel::open_country(spot) { travel::way_in(Spot::from_world_id(&rec.world_id), spot).map(|w| w.1) } else { None };
            let (x, y) = door.unwrap_or_else(|| travel::middle(spot));
            (rec.home_x, rec.home_y) = (x as i32, y as i32);
        } else if let Some(trip) = rec.appearance["sheet"].as_object_mut().and_then(|s| s.remove("trip")) {
            let n = |k: &str, or: i32| trip.get(k).and_then(Value::as_i64).map_or(or, |v| v as i32);
            (rec.home_x, rec.home_y) = (n("home_x", rec.home_x), n("home_y", rec.home_y));
        }
        rec.world_id = dest;
        let unit_id = {
            let mut world = to.world.write().await;
            let left: Vec<u32> = world.units.iter().filter(|u| u.name.eq_ignore_ascii_case(&rec.name)).map(|u| u.id).collect();
            let id = world
                .bring_in(unit, rec.home_x.max(1) as usize, rec.home_y.max(1) as usize)
                .ok_or_else(|| "There's no room for anybody else there.".to_string())?;
            for old in left {
                world.take_out(old);
            }
            if let Some(u) = world.units.iter_mut().find(|u| u.id == id) {
                u.agent_controlled = travel::open_country(spot);
            }
            id
        };
        rec.unit_id = Some(unit_id as i32);
        if let Err(e) = self.store.move_character(rec.clone()).await {
            to.world.write().await.take_out(unit_id);
            return Err(e);
        }
        {
            let mut world = from.world.write().await;
            let mut sched = from.scheduler.write().await;
            world.take_out(old_unit);
            let cid = character_id.to_string();
            sched.gone(&cid);
        }
        to.register_or_update_character(&rec).await?;
        if let Some(name) = into {
            // (Straight in at the door they're going to, rather than the nearest.)
            to.set_down(character_id, name).await;
        }
        to.keep_inside().await;
        for rt in [&to, &from] {
            *rt.dirty.write().await = true;
            rt.flush_snapshot(true).await;
        }
        Ok(true)
    }

    /// A character's world, once they're where what they're about to do is done.
    pub async fn ready_for(&self, character_id: Uuid, place: Option<Spot>) -> Result<Arc<WorldRuntime>, String> {
        if let Some(spot) = place {
            self.travel(character_id, spot, None).await?;
        }
        let rec = self.store.get_character(character_id).await?.ok_or_else(|| "No such character".to_string())?;
        self.get_or_start(&rec.world_id, None).await
    }

    /// The names of the buildings in a character's town.
    pub async fn town_places(&self, rec: &CharacterRecord) -> Vec<String> {
        match self.get_or_start(&crate::sheet::town_of(rec), None).await {
            Ok(rt) => rt.world.read().await.custom_structures.iter().map(|c| c.name.clone()).collect(),
            Err(_) => Vec::new(),
        }
    }

    /// Sends a character somewhere: to a place on the map or a building in it, out by one of the
    /// roads, home to town, outside, or off to have a look round. They go by the ways there are.
    pub async fn go(&self, character_id: Uuid, go: &Go) -> Result<Value, String> {
        let rec = self.store.get_character(character_id).await?.ok_or_else(|| "No such character".to_string())?;
        let name = rec.name.clone();
        let here = Spot::from_world_id(&rec.world_id);
        let rt = self.get_or_start(&rec.world_id, None).await?;
        let unit = rt.unit_of(&rec).await.ok_or_else(|| format!("{name} isn't in the world right now."))?;
        if let Some(why) = worldbox_core::village::bar::cant_move(&unit, Utc::now().timestamp()) {
            return Err(why);
        }
        // (Nobody takes the wheel after a few drinks.)
        let tipsy = unit.drinks >= worldbox_core::village::bar::TIPSY;
        let left = if tipsy { rt.out_of_car(character_id).await } else { None };
        let car = car_lot::driving(&unit).filter(|_| !tipsy).map(|i| car_lot::STOCK[i].name);
        let went = car.map_or("went".to_string(), |c| format!("drove the {c}"));
        let go = match go {
            Go::Way(edge) => match crate::travel_view::way(here, *edge)? {
                Spot::TOWN => Go::Home,
                spot => Go::To(spot, Mark::All),
            },
            other => other.clone(),
        };
        let text = match go {
            Go::Home if here.is_town() => {
                let door = {
                    let world = rt.world.read().await;
                    let far = |c: &worldbox_core::CustomStructure| (c.x as i32 - rec.home_x).pow(2) + (c.y as i32 - rec.home_y).pow(2);
                    world.custom_structures.iter().min_by_key(|c| far(c)).map(|c| (c.x, c.y))
                };
                let door = door.unwrap_or_default();
                if !(car.is_some() && rt.walk_to(character_id, door).await) && !rt.put_inside(character_id, door).await {
                    return Err(format!("{name} is in town already."));
                }
                format!("{name} {went} home.")
            }
            Go::Home => {
                self.travel(character_id, Spot::TOWN, None).await?;
                car.map_or(format!("{name} came back to town."), |c| format!("{name} drove the {c} back to town."))
            }
            Go::InTown(place) => {
                let back = self.travel(character_id, Spot::TOWN, Some(&place)).await?;
                if !back {
                    let on_foot = unit.inside_home.is_none() || car.is_some();
                    let door = rt.door_of(&place).await.ok_or_else(|| format!("There's no {place} in town."))?;
                    if !(on_foot && rt.walk_to(character_id, door).await) {
                        rt.put_inside(character_id, door).await;
                    }
                }
                let by = car.filter(|_| back).map_or(went, |c| format!("drove the {c} back"));
                format!("{name} {}{by} to {}{}.", if back && car.is_none() { "came back to town and " } else { "" }, if place.starts_with("The ") || place.contains("'s ") { "" } else { "the " }, place)
            }
            Go::To(spot, mark) => {
                let into = match mark {
                    Mark::Inside(b) if !travel::open_country(spot) => Some(b),
                    _ => None,
                };
                let went = self.travel(character_id, spot, into).await?;
                let there = self.ready_for(character_id, None).await?;
                if let (false, Some(b)) = (went, into) {
                    there.set_down(character_id, b).await;
                    format!("{name} {went} to the {b}.")
                } else if !went && mark == Mark::All {
                    format!("{name} is in {} already.", spot.name())
                } else {
                    if travel::open_country(spot) {
                        let to = match mark {
                            Mark::All => Some(travel::middle(spot)),
                            Mark::At(x, y) => Some((x, y)),
                            Mark::Inside(b) => there.door_of(b).await,
                        };
                        let off = match to {
                            Some(to) => there.walk_to(character_id, to).await,
                            None => false,
                        };
                        if !off {
                            return Err(format!("{name} couldn't find a way there."));
                        }
                    }
                    travel::told(&name, here, spot, mark, car)
                }
            }
            Go::Outside => {
                let Some((x, y)) = unit.inside_home else { return Err(format!("{name} is outside already.")) };
                rt.walk_to(character_id, (x, y + 3)).await;
                format!("{name} went outside.")
            }
            Go::Explore => {
                if !rt.roam(character_id).await {
                    return Err(format!("{name} couldn't find a way through."));
                }
                match car {
                    Some(c) => format!("{name} took the {c} out for a drive round {}.", crate::travel_view::name(here)),
                    None => format!("{name} went off to have a look round {}.", crate::travel_view::name(here)),
                }
            }
            Go::Way(_) => unreachable!(),
        };
        let text = left.map_or(text.clone(), |c| format!("{name} has had too much to drink to drive, so the {c} went back to the dealership. {text}"));
        let rt = self.ready_for(character_id, None).await?;
        let mut out = rt.at_the_till(character_id, |_, _, _, _| Ok((0, text))).await?;
        out["trip"] = json!(true); // (the page goes along with them)
        Ok(out)
    }

    /// Sends a character somewhere in one of their cars (`ask.to` as for [`Self::go`], or nowhere in
    /// particular). It's picked up from the dealership first, unless they're out in it already.
    pub async fn drive(&self, character_id: Uuid, ask: &crate::car_view::Ask) -> Result<Value, String> {
        let rec = self.store.get_character(character_id).await?.ok_or_else(|| "No such character".to_string())?;
        let name = rec.name.clone();
        let here = Spot::from_world_id(&rec.world_id);
        let unit = self.get_or_start(&rec.world_id, None).await?.unit_of(&rec).await.ok_or_else(|| format!("{name} isn't in the world right now."))?;
        if let Some(why) = worldbox_core::village::bar::cant_move(&unit, Utc::now().timestamp()) {
            return Err(why);
        }
        let which = car_lot::could_drive(&unit, &ask.item)?;
        let go = match ask.to.trim() {
            "" => Go::Explore,
            to => crate::travel_view::place(to, here, &self.town_places(&rec).await)?,
        };
        let go = match go {
            Go::Way(edge) => match crate::travel_view::way(here, edge)? {
                Spot::TOWN => Go::Home,
                spot => Go::To(spot, Mark::All),
            },
            Go::Outside => Go::Explore,
            // (Somewhere round here, once they've been back for the car.)
            Go::Explore if !here.is_town() && car_lot::driving(&unit) != Some(which) => Go::To(here, Mark::All),
            other => other,
        };
        let mut fetched = String::new();
        if car_lot::driving(&unit) != Some(which) {
            let car = car_lot::STOCK[which].name;
            if self.travel(character_id, Spot::TOWN, None).await? {
                fetched = format!("{name} went back to town for the {car}. ");
            }
            self.ready_for(character_id, None).await?.take_out(character_id, car).await?;
        }
        let mut done = match self.go(character_id, &go).await {
            Ok(done) => done,
            Err(why) => {
                // (Not left sitting in it in the showroom.)
                if let Ok(rt) = self.ready_for(character_id, Some(Spot::TOWN)).await {
                    rt.out_of_car(character_id).await;
                }
                return Err(why);
            }
        };
        if let Some(text) = done["text"].as_str().filter(|_| !fetched.is_empty()) {
            done["text"] = json!(format!("{fetched}{text}"));
        }
        Ok(done)
    }

    /// Something else to do with cars, wherever it's done.
    pub async fn car_act(&self, character_id: Uuid, ask: &crate::car_view::Ask) -> Result<Value, String> {
        if ask.what == "drive" {
            return self.drive(character_id, ask).await;
        }
        let rt = self.ready_for(character_id, ask.needs_shop().then_some(Spot::TOWN)).await?;
        rt.car_act(character_id, ask).await
    }

    /// Has a character go on foot from here on, if they were in a car.
    pub async fn on_foot(&self, character_id: Uuid) {
        if let Ok(rt) = self.ready_for(character_id, None).await {
            rt.out_of_car(character_id).await;
        }
    }

    /// Has a character sit down on a kind of seat (or any): in the building or the place `to` names,
    /// going there first, or wherever's nearest.
    pub async fn sit(&self, character_id: Uuid, want: &str, to: &str) -> Result<Value, String> {
        let rec = self.store.get_character(character_id).await?.ok_or_else(|| "No such character".to_string())?;
        let rt = self.get_or_start(&rec.world_id, None).await?;
        let here = Spot::from_world_id(&rec.world_id);
        let (text, trip) = if to.trim().is_empty() {
            (rt.sit(character_id, want, None).await?, false)
        } else {
            let called = worldbox_core::village::bar::plain(to);
            let called = called.strip_prefix("the ").unwrap_or(&called).to_string();
            let named = rt.world.read().await.custom_structures.iter().map(|c| c.name.clone()).find(|n| format!(" {} ", worldbox_core::village::bar::plain(n)).contains(&format!(" {called} ")));
            if let Some(b) = named {
                (rt.sit(character_id, want, Some(&b)).await?, false)
            } else {
                // Off there, and to sit when they've got there
                let go = crate::travel_view::place(to, here, &self.town_places(&rec).await)?;
                let went = self.go(character_id, &go).await?;
                let there = self.ready_for(character_id, None).await?;
                let indoors = match self.store.get_character(character_id).await? {
                    Some(rec) => there.unit_of(&rec).await.is_some_and(|u| u.inside_home.is_some()),
                    None => false,
                };
                let sat = if indoors { there.sit(character_id, want, None).await? } else {
                    there.scheduler.write().await.sit_when_there(&character_id.to_string(), want);
                    format!("{} will sit down there.", rec.name)
                };
                (format!("{} {sat}", went["text"].as_str().unwrap_or_default()), true)
            }
        };
        let rt = self.ready_for(character_id, None).await?;
        let mut out = rt.at_the_till(character_id, |_, _, _, _| Ok((0, text))).await?;
        if trip {
            out["trip"] = json!(true);
        }
        Ok(out)
    }

    /// Something at Lucky Bend's casinos, making the trip there first if need be; or the trip back.
    pub async fn casino_act(&self, character_id: Uuid, ask: &crate::casino_view::Ask) -> Result<Value, String> {
        use crate::casino_view::Ask;
        let rec = self.store.get_character(character_id).await?.ok_or_else(|| "No such character".to_string())?;
        if *ask == Ask::Home {
            if !self.travel(character_id, Spot::TOWN, None).await? {
                return Err(format!("{} is in town already.", rec.name));
            }
            let rt = self.ready_for(character_id, None).await?;
            let text = format!("{} came back to town.", rec.name);
            return rt.at_the_till(character_id, |_, _, _, _| Ok((0, text))).await;
        }
        ask.check(&rec.name, &crate::casino_view::load(&rec.appearance["sheet"]["casino"]), &purse_of(&rec))?;
        let went = self.travel(character_id, lucky_bend(), None).await?;
        let rt = self.ready_for(character_id, None).await?;
        let mut done = rt.casino_act(character_id, ask).await?;
        if let (true, Some(text)) = (went, done["text"].as_str()) {
            done["text"] = json!(format!("{} took the trip to Lucky Bend. {}", rec.name, text));
        }
        Ok(done)
    }

    pub async fn active_agent_counts(&self) -> std::collections::HashMap<String, usize> {
        let entries: Vec<(String, Arc<WorldRuntime>)> = self
            .worlds
            .read()
            .await
            .iter()
            .map(|(k, v)| (k.clone(), Arc::clone(v)))
            .collect();
        let mut counts = std::collections::HashMap::new();
        for (id, rt) in entries {
            let n = rt.world.read().await.units.iter().filter(|u| u.agent_controlled).count();
            counts.insert(id, n);
        }
        counts
    }

    pub async fn flush_all(&self) {
        let runtimes: Vec<Arc<WorldRuntime>> = self
            .worlds
            .read()
            .await
            .values()
            .cloned()
            .collect();
        for rt in runtimes {
            rt.flush_snapshot(false).await;
        }
    }
}

/// One order at a time, so the same coins can't be spent twice.
pub static TILL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// What somebody has to spend, and how they stand with those who keep a note of it.
pub struct Till {
    pub gold: i64,
    pub gems: i64,
    pub account: worldbox_core::village::bank::Account,
    pub table: worldbox_core::village::casino::Table,
}

fn purse_of(rec: &CharacterRecord) -> worldbox_core::village::casino::Purse {
    worldbox_core::village::casino::Purse { coins: crate::sheet::gold_of(rec), gems: crate::sheet::gems_of(rec) }
}

pub struct WorldRuntime {
    pub world_id: String,
    pub store: Store,
    pub world: RwLock<World>,
    pub scheduler: RwLock<AgentScheduler>,
    pub sim_speed: RwLock<u32>,
    pub theme_line: RwLock<String>,
    last_saved_tick: RwLock<u64>,
    last_saved_speed: RwLock<u32>,
    dirty: RwLock<bool>,
    step_counter: AtomicU64,
    last_activity_epoch: AtomicI64,
    last_activity_seq: AtomicU64,
    last_struct_fp: AtomicU64,
    last_motion_fp: AtomicU64,
    stop_flag: AtomicBool,
    talk: std::sync::Mutex<TownTalk>,
    /// Held while somebody's leaving for another world or arriving from one, so that what's read of
    /// who is here isn't acted on after they've gone (which would put them back, in two places).
    comings_and_goings: RwLock<()>,
    pub tx: broadcast::Sender<BroadcastMessage>,
}

impl WorldRuntime {
    pub fn touch(&self) {
        self.last_activity_epoch
            .store(Utc::now().timestamp(), Ordering::Relaxed);
        self.last_activity_seq.store(
            ACTIVITY_SEQ.fetch_add(1, Ordering::Relaxed),
            Ordering::Relaxed,
        );
    }

    pub async fn start(world_id: String, seed: u64, store: Store, walks: worldbox_core::agent::Walks) -> Arc<Self> {
        let (tx, _rx) = broadcast::channel(256);

        let (initial_world, initial_speed, initial_theme, restored_tick, needs_initial_save) =
            match store.get_world_snapshot(&world_id).await {
                Ok(Some(snap)) if !snap.state_b64.is_empty() => {
                    match World::from_snapshot_b64_with_speed(&snap.state_b64) {
                        Ok((w, spd)) => {
                            let tc = w.tick_count;
                            (w, spd, snap.theme_line, tc, false)
                        }
                        Err(err) => {
                            eprintln!(
                                "[{}] Snapshot decode failed ({}); starting empty world",
                                world_id, err
                            );
                            (
                                World::generate_for_world_id(&world_id, seed),
                                1,
                                snap.theme_line,
                                0,
                                true,
                            )
                        }
                    }
                }
                _ => (
                    World::generate_for_world_id(&world_id, seed),
                    1,
                    String::new(),
                    0,
                    true,
                ),
            };

        let init_struct_fp = compute_structural_fp(&initial_world, initial_speed);
        let init_motion_fp = compute_motion_fp(&initial_world);
        let init_talk_seed = initial_world.seed;
        let runtime = Arc::new(Self {
            world_id: world_id.clone(),
            store,
            world: RwLock::new(initial_world),
            scheduler: RwLock::new({
                let mut sched = AgentScheduler::new();
                sched.open_country = travel::open_country(Spot::from_world_id(&world_id));
                sched.walk_on_from(walks);
                sched
            }),
            sim_speed: RwLock::new(initial_speed),
            theme_line: RwLock::new(initial_theme),
            last_saved_tick: RwLock::new(restored_tick),
            last_saved_speed: RwLock::new(initial_speed),
            dirty: RwLock::new(needs_initial_save),
            step_counter: AtomicU64::new(0),
            last_activity_epoch: AtomicI64::new(Utc::now().timestamp()),
            last_activity_seq: AtomicU64::new(ACTIVITY_SEQ.fetch_add(1, Ordering::Relaxed)),
            last_struct_fp: AtomicU64::new(init_struct_fp),
            last_motion_fp: AtomicU64::new(init_motion_fp),
            stop_flag: AtomicBool::new(false),
            talk: std::sync::Mutex::new(TownTalk::new(init_talk_seed)),
            comings_and_goings: RwLock::new(()),
            tx,
        });

        runtime.seed_town_residents().await;
        runtime.sync_from_db().await;
        // (Everybody else who's here goes on with what they were doing, too.)
        for ch in runtime.store.list_characters_in_world(&runtime.world_id).await.unwrap_or_default() {
            if ch.user_id != RESIDENT_USER_ID {
                if let Err(e) = runtime.register_or_update_character(&ch).await {
                    eprintln!("[{}] {} couldn't be placed: {}", runtime.world_id, ch.name, e);
                }
            }
        }
        runtime.keep_inside().await;
        if needs_initial_save {
            runtime.flush_snapshot(true).await;
        }

        let tick_rt = Arc::clone(&runtime);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(100)); // 10 Hz
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                interval.tick().await;
                if tick_rt.stop_flag.load(Ordering::Relaxed) {
                    break;
                }
                tick_rt.step_once().await;
            }
        });

        // Dedicated background DB sync & dirty-snapshot flush task:
        // Keeps all Supabase Postgres round-trips completely off the 10 Hz simulation & WebSocket hot loop!
        let db_rt = Arc::clone(&runtime);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(1));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut sec_count: u64 = 0;
            loop {
                interval.tick().await;
                if db_rt.stop_flag.load(Ordering::Relaxed) {
                    break;
                }
                sec_count += 1;
                let has_viewers = db_rt.tx.receiver_count() > 0;
                let sync_every = if has_viewers { 2 } else { 5 };
                if sec_count % sync_every == 0 {
                    db_rt.sync_from_db().await;
                }
                if sec_count % 30 == 0 && *db_rt.dirty.read().await {
                    db_rt.flush_snapshot(false).await;
                }
            }
        });

        runtime
    }

    pub async fn set_speed(&self, speed: u32) {
        self.touch();
        let clamped = match speed {
            0 => 0,
            1 => 1,
            3 => 3,
            8 => 8,
            other => other.min(8),
        };
        *self.sim_speed.write().await = clamped;
        *self.dirty.write().await = true;
        if self.tx.receiver_count() > 0 {
            let msg = self.world_state_message().await;
            let _ = self.tx.send(msg);
        }
        self.flush_snapshot(true).await;
    }

    pub async fn set_theme_line(&self, theme_line: String) {
        self.touch();
        if theme_line.trim().is_empty() {
            return;
        }
        *self.theme_line.write().await = theme_line;
        *self.dirty.write().await = true;
        if self.tx.receiver_count() > 0 {
            let msg = self.world_state_message().await;
            let _ = self.tx.send(msg);
        }
        self.flush_snapshot(true).await;
    }

    pub async fn world_state_message(&self) -> BroadcastMessage {
        let now = Utc::now();
        let minute_of_day = daytime::minute_of_day(now.timestamp_millis());
        let sim_speed = *self.sim_speed.read().await;
        let theme_line = self.theme_line.read().await.clone();
        let world = self.world.read().await;
        let state_b64 = world.to_snapshot_b64_with_speed(sim_speed);
        BroadcastMessage::WorldState {
            world_id: self.world_id.clone(),
            tick: world.tick_count,
            sim_speed,
            theme_line,
            state_b64,
            clock_hhmm: format_hhmm(minute_of_day),
        }
    }

    pub async fn flush_snapshot(&self, force: bool) {
        let sim_speed = *self.sim_speed.read().await;
        let last_speed = *self.last_saved_speed.read().await;
        let is_dirty = *self.dirty.read().await;

        // Dirty-only persistence: never burn Supabase bandwidth re-saving an unchanged idle world!
        if !force && !is_dirty && sim_speed == last_speed {
            return;
        }

        let (tick_count, state_b64) = {
            let world = self.world.read().await;
            (world.tick_count, world.to_snapshot_b64_with_speed(sim_speed))
        };

        let theme_line = self.theme_line.read().await.clone();
        if let Err(err) = self
            .store
            .save_world_snapshot(&self.world_id, &state_b64, &theme_line, tick_count as i64)
            .await
        {
            eprintln!("[{}] Failed to save snapshot: {}", self.world_id, err);
            return;
        }

        *self.last_saved_tick.write().await = tick_count;
        *self.last_saved_speed.write().await = sim_speed;
        *self.dirty.write().await = false;
    }

    /// Moves the town's own 15 residents (`village::residents`) in: each gets a character owned by
    /// `RESIDENT_USER_ID` with their look, bio, and day, and goes inside their
    /// assigned building, which they never leave. Existing saved residents are picked up again
    /// rather than duplicated. A resident whose building isn't in this world stays away.
    pub async fn seed_town_residents(&self) {
        let saved = self
            .store
            .list_characters_in_world(&self.world_id)
            .await
            .unwrap_or_default();
        let now = Utc::now();
        let mut moved_in = 0usize;

        for (i, r) in RESIDENTS.iter().enumerate() {
            let existing = saved
                .iter()
                .find(|c| c.user_id == RESIDENT_USER_ID && c.name.eq_ignore_ascii_case(r.name))
                .cloned();
            let inputs = residents::routine(i);
            let normalized = match validate_and_normalize_routine(inputs.clone()) {
                Ok(n) => n,
                Err(err) => {
                    eprintln!("[{}] {}'s day doesn't fit: {}", self.world_id, r.name, err);
                    continue;
                }
            };

            let (cid, unit_id, home) = {
                let mut world = self.world.write().await;
                let mut sched = self.scheduler.write().await;
                if sched
                    .characters
                    .values()
                    .any(|c| c.user_id == RESIDENT_USER_ID && c.name.eq_ignore_ascii_case(r.name))
                {
                    continue;
                }
                let Some(home) = residents::home_step(&world, i) else {
                    continue;
                };
                let cid = existing.as_ref().map(|c| c.id).unwrap_or_else(Uuid::new_v4);
                let key = cid.to_string();
                let already_here = world
                    .units
                    .iter()
                    .find(|u| u.name.eq_ignore_ascii_case(r.name) && u.hp > 0.0)
                    .map(|u| u.id);
                let unit_id = match already_here {
                    Some(unit_id) => {
                        sched.characters.insert(
                            key.clone(),
                            AgentCharacter {
                                character_id: key.clone(),
                                user_id: RESIDENT_USER_ID.to_string(),
                                unit_id,
                                name: r.name.to_string(),
                                race: Race::Human,
                                bio: r.bio.to_string(),
                                home,
                                routine: vec![],
                                active: ActiveBehavior::Idle,
                                last_spoken: None,
                            },
                        );
                        unit_id
                    }
                    None => match sched.register_character(
                        &mut world,
                        key.clone(),
                        RESIDENT_USER_ID.to_string(),
                        r.name.to_string(),
                        Race::Human,
                        r.bio.to_string(),
                        Some(home),
                        vec![],
                    ) {
                        Ok(agent) => agent.unit_id,
                        Err(err) => {
                            eprintln!("[{}] {} couldn't move in: {}", self.world_id, r.name, err);
                            continue;
                        }
                    },
                };
                let _ = sched.set_routine(&key, inputs);
                let home = sched.characters.get(&key).map(|c| c.home).unwrap_or(home);
                residents::move_in(&mut world, unit_id, i);
                (cid, unit_id, home)
            };

            let (art, frames) = residents::avatar(i);
            let rec = CharacterRecord {
                id: cid,
                user_id: RESIDENT_USER_ID.to_string(),
                world_id: self.world_id.clone(),
                unit_id: Some(unit_id as i32),
                name: r.name.to_string(),
                race: "Human".to_string(),
                appearance: json!({ "avatar_art": art, "avatar_frames": frames, "avatar_fps": 0 }),
                bio: r.bio.to_string(),
                personality: r.personality.to_string(),
                home_x: home.0 as i32,
                home_y: home.1 as i32,
                created_at: existing.as_ref().map(|c| c.created_at).unwrap_or(now),
            };
            if let Err(err) = self.store.upsert_character(rec).await {
                eprintln!("[{}] Couldn't save {}: {}", self.world_id, r.name, err);
                continue;
            }
            let blocks: Vec<RoutineBlockRecord> = normalized
                .iter()
                .map(|b| RoutineBlockRecord {
                    id: Uuid::new_v4(),
                    character_id: cid,
                    start_minute: b.start_minute as i32,
                    end_minute: b.end_minute as i32,
                    action_type: b.action.kind.as_str().to_string(),
                    action_params: action_to_params_json(&b.action),
                    priority: b.priority as i32,
                })
                .collect();
            let _ = self.store.replace_routine(cid, blocks).await;
            moved_in += 1;
        }
        if moved_in > 0 {
            *self.dirty.write().await = true;
            eprintln!("[{}] Moved {} town residents in", self.world_id, moved_in);
        }
    }

    /// Synchronizes characters, optional routines, and due ad-hoc tasks written via Supabase RPCs
    /// (such as SKILL.md's `join_agent_world`, `schedule_agent_adhoc`, `set_agent_routine`) into
    /// this authoritative WorldRuntime.
    pub async fn sync_from_db(&self) {
        let _nobody_leaves = self.comings_and_goings.read().await;
        let (chars_res, routines_res, pending_res) = tokio::join!(
            self.store.list_characters_in_world(&self.world_id),
            self.store.list_routines_in_world(&self.world_id),
            self.store.list_pending_adhoc_in_world(&self.world_id),
        );
        let chars = match chars_res {
            Ok(c) => c,
            Err(_) => return,
        };
        let mut routines_by_char = routines_res.unwrap_or_default();

        let mut agent_specs: Vec<OfflineAgentSpec> = Vec::with_capacity(chars.len());
        let mut char_by_id = std::collections::HashMap::new();
        for ch in &chars {
            if ch.user_id == RESIDENT_USER_ID {
                continue;
            }
            char_by_id.insert(ch.id, ch);
            let routine_recs = routines_by_char.remove(&ch.id).unwrap_or_default();
            let blocks: Vec<RoutineBlock> = routine_recs
                .into_iter()
                .filter_map(|r| routine_record_to_core(&r).ok())
                .collect();
            agent_specs.push(OfflineAgentSpec {
                name: ch.name.clone(),
                race: parse_race(&ch.race),
                home_x: (ch.home_x.max(1) as usize).clamp(1, WORLD_W - 2),
                home_y: (ch.home_y.max(1) as usize).clamp(1, WORLD_H - 2),
                routine: blocks,
            });
        }

        let now = Utc::now();
        let minute_of_day = daytime::minute_of_day(now.timestamp_millis());
        let pending_tasks = pending_res.unwrap_or_default();

        let mut adhoc_specs: Vec<OfflineAdhocSpec> = Vec::new();
        let mut executed_records: Vec<(Uuid, Uuid, String, String, Value, Option<String>)> =
            Vec::new();
        for t in pending_tasks {
            if t.execute_at > now {
                continue;
            }
            let Some(ch) = char_by_id.get(&t.character_id) else {
                continue;
            };
            if let Ok(action) = action_from_json(&t.action_type, &t.action_params) {
                // The scheduler says what it's been given to say; saying it here too would say it twice.
                if action.kind == AgentActionKind::Say
                    && self.scheduler.read().await.adhoc_tasks.contains_key(&t.id.to_string())
                {
                    continue;
                }
                let msg = action.message.clone();
                adhoc_specs.push(OfflineAdhocSpec {
                    character_name: ch.name.clone(),
                    action,
                });
                executed_records.push((
                    t.id,
                    ch.id,
                    ch.name.clone(),
                    t.action_type.clone(),
                    t.action_params.clone(),
                    msg,
                ));
            }
        }

        let sim_speed = *self.sim_speed.read().await;
        let mut changed = false;

        if !agent_specs.is_empty() || !adhoc_specs.is_empty() {
            let mut world = self.world.write().await;
            let report = world.fast_forward_offline(
                0,
                sim_speed,
                minute_of_day,
                &agent_specs,
                &adhoc_specs,
            );
            if report.agents_synced > 0 || report.adhoc_executed > 0 {
                changed = true;
            }
            for spec in &agent_specs {
                if world.ensure_agent_alive(spec) {
                    changed = true;
                }
            }
            // If an agent spawned with `appearance.avatar_art`, automatically port it onto their Unit
            for ch in &chars {
                if let Some(av_art) = ch
                    .appearance
                    .get("avatar_art")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    if let Some(ui) = world
                        .units
                        .iter()
                        .position(|u| u.name.eq_ignore_ascii_case(&ch.name))
                    {
                        if world.units[ui].avatar_art.is_none() {
                            let av_frames: Vec<String> = ch
                                .appearance
                                .get("avatar_frames")
                                .or_else(|| ch.appearance.get("anim_frames"))
                                .and_then(|v| v.as_array())
                                .map(|arr| {
                                    arr.iter()
                                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                                        .collect()
                                })
                                .unwrap_or_default();
                            let av_fps = ch
                                .appearance
                                .get("avatar_fps")
                                .or_else(|| ch.appearance.get("anim_fps"))
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0) as u8;
                            if world
                                .set_unit_avatar(ui, Some(av_art), &av_frames, av_fps)
                                .is_ok()
                            {
                                changed = true;
                            }
                        }
                    }
                }
            }
            // (The day somebody's planned is for town, not for out in the country.)
            if !travel::open_country(Spot::from_world_id(&self.world_id)) {
                world.step_live_routines(&agent_specs);
            }
        }

        for (task_id, char_id, speaker, action_type, action_params, msg) in executed_records {
            let _ = self
                .store
                .update_adhoc_status(task_id, "completed", Some(now))
                .await;
            let _ = self
                .store
                .log_event(
                    &self.world_id,
                    Some(char_id),
                    "action_log",
                    json!({
                        "task_id": task_id.to_string(),
                        "character": speaker,
                        "action_type": action_type,
                        "params": action_params
                    }),
                )
                .await;
            if let Some(text) = msg.filter(|m| !m.trim().is_empty()) {
                let _ = self
                    .store
                    .log_event(
                        &self.world_id,
                        Some(char_id),
                        "chatter",
                        json!({ "speaker": speaker, "message": text }),
                    )
                    .await;
            }
        }

        if changed {
            *self.dirty.write().await = true;
            if self.tx.receiver_count() > 0 {
                let msg = self.world_state_message().await;
                let _ = self.tx.send(msg);
            }
        }
    }

    pub async fn register_or_update_character(
        &self,
        rec: &CharacterRecord,
    ) -> Result<(u32, usize, usize), String> {
        let race = parse_race(&rec.race);
        let mut world = self.world.write().await;
        let mut sched = self.scheduler.write().await;
        let cid = rec.id.to_string();

        if let Some(existing) = sched.characters.get_mut(&cid) {
            existing.name = rec.name.clone();
            existing.bio = rec.bio.clone();
            existing.race = race;
            if let Some(u) = world.units.iter_mut().find(|u| u.id == existing.unit_id) {
                u.name = rec.name.clone();
            }
            return Ok((existing.unit_id, existing.home.0, existing.home.1));
        }

        // Back after the world was restarted: they're still standing in it, so carry on with them.
        let here = world.units.iter().find(|u| u.hp > 0.0 && u.name.eq_ignore_ascii_case(&rec.name)).map(|u| u.id);
        if let Some(unit_id) = here {
            let home = ((rec.home_x.max(1) as usize).min(WORLD_W - 2), (rec.home_y.max(1) as usize).min(WORLD_H - 2));
            sched.characters.insert(
                cid.clone(),
                AgentCharacter {
                    character_id: cid,
                    user_id: rec.user_id.clone(),
                    unit_id,
                    name: rec.name.clone(),
                    race,
                    bio: rec.bio.clone(),
                    home,
                    routine: vec![],
                    active: ActiveBehavior::Idle,
                    last_spoken: None,
                },
            );
            return Ok((unit_id, home.0, home.1));
        }

        let agent = sched.register_character(
            &mut world,
            cid,
            rec.user_id.clone(),
            rec.name.clone(),
            race,
            rec.bio.clone(),
            Some((rec.home_x.max(1) as usize, rec.home_y.max(1) as usize)),
            vec![],
        )?;
        let made = (agent.unit_id, agent.home.0, agent.home.1);
        ensure_all_units_inside_building(&mut world, &sched);
        Ok(made)
    }

    /// Puts whoever ought to be indoors there.
    async fn keep_inside(&self) {
        let mut world = self.world.write().await;
        let sched = self.scheduler.read().await;
        ensure_all_units_inside_building(&mut world, &sched);
    }

    /// Puts a character in a building here, by its name.
    async fn set_down(&self, character_id: Uuid, building: &str) -> bool {
        match self.door_of(building).await {
            Some(door) => self.put_inside(character_id, door).await,
            None => false,
        }
    }

    async fn door_of(&self, building: &str) -> Option<(usize, usize)> {
        self.world.read().await.custom_structures.iter().find(|c| c.name.eq_ignore_ascii_case(building)).map(|c| (c.x, c.y))
    }

    async fn put_inside(&self, character_id: Uuid, door: (usize, usize)) -> bool {
        let mut world = self.world.write().await;
        let sched = self.scheduler.read().await;
        let Some(unit) = sched.characters.get(&character_id.to_string()).map(|c| c.unit_id) else { return false };
        worldbox_core::agent::go_inside(&mut world, unit, door)
    }

    /// Sends a character off on foot to somewhere in this place.
    async fn walk_to(&self, character_id: Uuid, to: (usize, usize)) -> bool {
        let mut world = self.world.write().await;
        let mut sched = self.scheduler.write().await;
        sched.walk(&mut world, &character_id.to_string(), to)
    }

    /// Sends a character off to have a look round.
    async fn roam(&self, character_id: Uuid) -> bool {
        let mut world = self.world.write().await;
        let mut sched = self.scheduler.write().await;
        sched.roam(&mut world, &character_id.to_string())
    }

    pub async fn apply_routine(
        &self,
        character_id: Uuid,
        inputs: Vec<RoutineBlockInput>,
    ) -> Result<Vec<RoutineBlock>, String> {
        let mut sched = self.scheduler.write().await;
        sched.set_routine(&character_id.to_string(), inputs)
    }

    pub async fn enqueue_adhoc(&self, task: &AdhocTaskRecord) -> Result<(), String> {
        let core_task = adhoc_record_to_core(task)?;
        let mut sched = self.scheduler.write().await;
        sched.schedule_adhoc(core_task)
    }

    pub async fn cancel_adhoc(&self, task_id: Uuid) -> Result<(), String> {
        let mut sched = self.scheduler.write().await;
        sched.cancel_adhoc(&task_id.to_string())
    }

    pub async fn snapshot(&self) -> WorldSnapshot {
        let now = Utc::now();
        let minute_of_day = daytime::minute_of_day(now.timestamp_millis());
        let world = self.world.read().await;
        let sched = self.scheduler.read().await;

        let agents = collect_agent_snapshots(&world, &sched);
        WorldSnapshot {
            world_id: self.world_id.clone(),
            tick: world.tick_count,
            clock_hhmm: format_hhmm(minute_of_day),
            total_units: world.units.len(),
            total_dragons: world.dragons.len(),
            agents,
        }
    }

    pub async fn character_snapshot(&self, character_id: Uuid) -> Option<AgentSnapshot> {
        let world = self.world.read().await;
        let sched = self.scheduler.read().await;
        let cid = character_id.to_string();
        let ch = sched.characters.get(&cid)?;
        let (x, y) = world
            .units
            .iter()
            .find(|u| u.id == ch.unit_id)
            .map(|u| (u.x, u.y))
            .unwrap_or((ch.home.0 as f32, ch.home.1 as f32));
        Some(AgentSnapshot {
            character_id: ch.character_id.clone(),
            user_id: ch.user_id.clone(),
            unit_id: ch.unit_id,
            name: ch.name.clone(),
            race: ch.race.name().to_string(),
            bio: ch.bio.clone(),
            x,
            y,
            home_x: ch.home.0,
            home_y: ch.home.1,
            tier: ch.active.tier_name().to_string(),
            activity: ch.active.label(),
            last_spoken: ch.last_spoken.clone(),
            routine_count: ch.routine.len(),
        })
    }

    pub async fn unit_of(&self, rec: &CharacterRecord) -> Option<worldbox_core::Unit> {
        let world = self.world.read().await;
        if let Some(uid) = rec.unit_id {
            if let Some(u) = world.units.iter().find(|u| u.id == uid as u32) {
                return Some(u.clone());
            }
        }
        world
            .units
            .iter()
            .find(|u| u.name.eq_ignore_ascii_case(&rec.name))
            .cloned()
    }

    /// Does something at the bar for a character, paying Larry out of their coins.
    pub async fn bar_act(&self, character_id: Uuid, ask: &crate::bar_view::Ask) -> Result<Value, String> {
        self.at_the_till(character_id, |world, unit_id, till, now| crate::bar_view::act(world, unit_id, ask, till.gold, now)).await
    }

    /// The same at the gun shop, paying Harry.
    pub async fn shop_act(&self, character_id: Uuid, ask: &crate::shop_view::Ask) -> Result<Value, String> {
        self.at_the_till(character_id, |world, unit_id, till, now| crate::shop_view::act(world, unit_id, ask, till.gold, now)).await
    }

    /// And at the dealership, with Dave.
    pub async fn car_act(&self, character_id: Uuid, ask: &crate::car_view::Ask) -> Result<Value, String> {
        self.at_the_till(character_id, |world, unit_id, till, now| crate::car_view::act(world, unit_id, ask, till.gold, now)).await
    }

    /// Has somebody get in one of their cars at the dealership here. Which it was.
    async fn take_out(&self, character_id: Uuid, item: &str) -> Result<usize, String> {
        let mut world = self.world.write().await;
        let sched = self.scheduler.read().await;
        let unit = sched.characters.get(&character_id.to_string()).map(|c| c.unit_id).ok_or("They aren't in the world right now.")?;
        car_lot::take_out(&mut world, unit, item, Utc::now().timestamp())
    }

    /// Out of whatever car they're in, which goes back to the dealership. What it was.
    async fn out_of_car(&self, character_id: Uuid) -> Option<&'static str> {
        let mut world = self.world.write().await;
        let sched = self.scheduler.read().await;
        let unit = sched.characters.get(&character_id.to_string())?.unit_id;
        world.units.iter_mut().find(|u| u.id == unit).and_then(car_lot::put_back).map(|i| car_lot::STOCK[i].name)
    }

    /// Has somebody sit down here: on this kind of seat, or in this building, or anywhere.
    async fn sit(&self, character_id: Uuid, want: &str, building: Option<&str>) -> Result<String, String> {
        let mut world = self.world.write().await;
        let mut sched = self.scheduler.write().await;
        let place = building.and_then(|b| world.custom_structures.iter().find(|c| c.name == b).map(|c| (c.x, c.y)));
        sched.sit(&mut world, &character_id.to_string(), want, place, Utc::now().timestamp())
    }

    /// And at the bank, with Bill: coins in or out of their account, and loans.
    pub async fn bank_act(&self, character_id: Uuid, ask: &crate::bank_view::Ask) -> Result<Value, String> {
        self.at_the_till(character_id, |world, unit_id, till, now| crate::bank_view::act(world, unit_id, &mut till.account, ask, till.gold, now)).await
    }

    /// And at the casinos, for coins or gems (`WorldManager::casino_act` sees they're there).
    async fn casino_act(&self, character_id: Uuid, ask: &crate::casino_view::Ask) -> Result<Value, String> {
        // Chance here is the operating system's, not the world's own: nobody can work out what's next.
        let seed = Uuid::new_v4().as_u128();
        let seed = (seed >> 64) as u64 ^ seed as u64;
        self.at_the_till(character_id, |world, unit_id, till, now| {
            let mut purse = worldbox_core::village::casino::Purse { coins: till.gold, gems: till.gems };
            let text = crate::casino_view::act(world, unit_id, &mut till.table, &mut purse, ask, seed, now)?;
            till.gems = purse.gems;
            Ok((till.gold - purse.coins, text))
        })
        .await
    }

    /// Does what a line typed to a character asks of the bank, the gun shop or the bar; `None` if there's
    /// no such asking in it, or nobody in the world to do it.
    pub async fn counter_answer(&self, character_id: Uuid, said: &str) -> Result<Option<Value>, String> {
        let mut heard = true;
        let done = self
            .at_the_till(character_id, |world, unit_id, till, now| {
                let gold = till.gold;
                if let Some(done) = crate::bank_view::answer(world, unit_id, &mut till.account, said, gold, now) {
                    return Ok(done);
                }
                if let Some(done) = crate::car_view::answer(world, unit_id, said, gold, now) {
                    return Ok(done);
                }
                if let Some(done) = crate::shop_view::answer(world, unit_id, said, gold, now) {
                    return Ok(done);
                }
                crate::bar_view::answer(world, unit_id, said, gold, now).map(|a| (a.cost, a.text)).ok_or_else(|| {
                    heard = false;
                    String::new()
                })
            })
            .await;
        match done {
            Ok(v) => Ok(Some(v)),
            Err(e) if heard && !e.is_empty() => Ok(Some(json!({ "text": e }))),
            Err(_) => Ok(None),
        }
    }

    /// Something that spends a character's coins on what it does in the world: `act` is given the
    /// world, their unit, what they have (gems and their accounts it can change) and the time, and
    /// says what it cost and what happened.
    async fn at_the_till(
        &self,
        character_id: Uuid,
        act: impl FnOnce(&mut World, u32, &mut Till, i64) -> Result<(i64, String), String>,
    ) -> Result<Value, String> {
        let _till = TILL.lock().await;
        let mut rec = self
            .store
            .get_character(character_id)
            .await?
            .ok_or_else(|| "No such character".to_string())?;
        if rec.world_id != self.world_id {
            return Err(format!("{} has just gone somewhere else. Try again.", rec.name));
        }
        let unit_id = match self.unit_of(&rec).await {
            Some(u) => u.id,
            None => return Err(format!("{} isn't in the world right now.", rec.name)),
        };
        let gold = crate::sheet::gold_of(&rec);
        let kept = crate::bank_view::load(&rec.appearance["sheet"]["bank"]);
        let kept_table = crate::casino_view::load(&rec.appearance["sheet"]["casino"]);
        let kept_gems = crate::sheet::gems_of(&rec);
        let mut till = Till { gold, gems: kept_gems, account: kept.clone(), table: kept_table.clone() };
        let (cost, text, bar, shop, bank, casino, cars, sitting) = {
            let mut world = self.world.write().await;
            let now = Utc::now().timestamp();
            let (cost, text) = act(&mut world, unit_id, &mut till, now)?;
            let view = world
                .units
                .iter()
                .find(|u| u.id == unit_id)
                .map(|u| (crate::bar_view::view(&world, u, now), crate::shop_view::view(&world, u), crate::bank_view::view(&world, u, &till.account, now), crate::casino_view::view(&world, u, &till.table), crate::car_view::view(&world, u), json!(seats::sitting(&world, u))))
                .unwrap_or_default();
            (cost, text, view.0, view.1, view.2, view.3, view.4, view.5)
        };
        *self.dirty.write().await = true;
        let at = crate::sheet::at(&rec);
        if cost != 0 || till.account != kept || till.table != kept_table || till.gems != kept_gems {
            crate::sheet::spend(&mut rec, cost);
            crate::sheet::set_gems(&mut rec, till.gems);
            if till.account != kept {
                rec.appearance["sheet"]["bank"] = crate::bank_view::save(&till.account);
            }
            if till.table != kept_table {
                rec.appearance["sheet"]["casino"] = crate::casino_view::save(&till.table);
            }
            self.store.upsert_character(rec).await?;
        }
        Ok(json!({
            "text": text, "cost": cost, "gold": gold - cost, "gems": till.gems, "gems_cost": kept_gems - till.gems,
            "bar": bar, "shop": shop, "bank": bank, "casino": casino, "cars": cars, "sitting": sitting, "at": at,
        }))
    }

    /// How a character stands with the bar, for its AI; what they can do there if they're in it.
    pub async fn bar_brief(&self, rec: &CharacterRecord) -> Value {
        let Some(u) = self.unit_of(rec).await else { return Value::Null };
        let mut v = crate::bar_view::view(&*self.world.read().await, &u, Utc::now().timestamp());
        if let Some(o) = v.as_object_mut() {
            for k in ["drink_at", "out_until", "last_drink", "in_town"] {
                o.remove(k);
            }
        }
        v["coins"] = json!(crate::sheet::gold_of(rec));
        if u.is_out() {
            v["note"] = json!("You've passed out drunk. You can't move or do anything until you wake.");
        } else if v["in_bar"] == json!(true) {
            v["note"] = json!("You're in the Loggers Bar. Larry sells drinks: call bar_menu to see them, then respond with SIT_AT_BAR, BUY_DRINK (goes in your inventory) or DRINK. SHOW_MENU puts the menu up on your player's screen.");
        } else if u.drinks >= worldbox_core::village::bar::TIPSY {
            v["note"] = json!(format!("You're {}: talk and act like it.", worldbox_core::village::bar::state(&u)));
        }
        v
    }

    /// What a character has from the gun shop, for its AI, and what it can do there if it's in it.
    pub async fn shop_brief(&self, rec: &CharacterRecord) -> Value {
        let Some(u) = self.unit_of(rec).await else { return Value::Null };
        let mut v = crate::shop_view::view(&*self.world.read().await, &u);
        if let Some(o) = v.as_object_mut() {
            o.remove("in_town");
        }
        if v["in_shop"] == json!(true) {
            v["note"] = json!("You're in the Gun Shop. Hillbilly Harry sells weapons and armour: call gun_shop to see them, then respond with BUY_GEAR (goes in your inventory), EQUIP, UNEQUIP or SELL_GEAR (he gives half its price). SHOW_GUN_SHOP puts his price board up on your player's screen.");
        }
        v
    }

    /// Which cars a character has, for its AI, and what it can do with them.
    pub async fn car_brief(&self, rec: &CharacterRecord) -> Value {
        let Some(u) = self.unit_of(rec).await else { return Value::Null };
        let mut v = crate::car_view::view(&*self.world.read().await, &u);
        if let Some(o) = v.as_object_mut() {
            o.remove("in_town");
        }
        if v["in_shop"] == json!(true) {
            v["note"] = json!("You're in the Car Dealership. Dave sells cars: call car_dealership to see them, then respond with BUY_CAR or SELL_CAR (he gives half its price). SHOW_CARS puts his price board up on your player's screen. Your cars are kept here: DRIVE takes one out, to anywhere on the map.");
        } else if u.cars != 0 {
            v["note"] = json!("Your cars are kept at the Car Dealership in town. Respond with DRIVE (params.target_poi: where to, or nothing for a drive around; params.car: which) to go by car, which is faster than walking, and PARK_CAR to send it back.");
        }
        v
    }

    /// Whether a character's sitting down, and on what, for its AI.
    pub async fn seat_brief(&self, rec: &CharacterRecord) -> Value {
        let Some(u) = self.unit_of(rec).await else { return Value::Null };
        let world = self.world.read().await;
        let mut free: Vec<&str> = u.inside_home.map_or(Vec::new(), |b| seats::in_building(&world, b).iter().map(|s| s.what).collect());
        free.sort();
        free.dedup();
        json!({ "sitting": seats::sitting(&world, &u), "to_sit_on_here": free, "note": "Respond with SIT (params.seat: the kind, like sofa, bench, pew or booth, or nothing for the nearest; params.target_poi: a building, if it's to be there) to sit on any seat in the game, and STAND_UP to get up." })
    }

    /// How a character stands with the bank, for its AI, and what it can do there.
    pub async fn bank_brief(&self, rec: &CharacterRecord) -> Value {
        let Some(u) = self.unit_of(rec).await else { return Value::Null };
        let account = crate::bank_view::load(&rec.appearance["sheet"]["bank"]);
        let mut v = crate::bank_view::view(&*self.world.read().await, &u, &account, Utc::now().timestamp());
        if let Some(o) = v.as_object_mut() {
            for k in ["in_town", "book", "to_clear", "day_minutes"] {
                o.remove(k);
            }
        }
        if v["overdue"] == json!(true) {
            v["note"] = json!("Your bank loan is overdue: it's taken out of anything you put in savings, and Bill will lend you less next time. Pay it with REPAY_LOAN.");
        } else if v["in_bank"] == json!(true) {
            v["note"] = json!("You're in Pioneer Bank. Banker Bill keeps savings and lends coins: call bank for how it works, then respond with OPEN_ACCOUNT, DEPOSIT, WITHDRAW, TAKE_LOAN or REPAY_LOAN. SHOW_BANK puts the bank's board up on your player's screen.");
        }
        v
    }

    /// Whether there's a building here that goes by that name.
    pub async fn has_place(&self, name: &str) -> bool {
        let name = name.trim().to_lowercase().replace('_', " ");
        let name = name.strip_prefix("the ").unwrap_or(&name);
        !name.is_empty() && self.world.read().await.custom_structures.iter().any(|c| c.name.to_lowercase().contains(name))
    }

    /// How a character stands with the casinos, for its AI, and what it can do there.
    pub async fn casino_brief(&self, rec: &CharacterRecord) -> Value {
        let Some(u) = self.unit_of(rec).await else { return Value::Null };
        let table = crate::casino_view::load(&rec.appearance["sheet"]["casino"]);
        let mut v = crate::casino_view::view(&*self.world.read().await, &u, &table);
        let hand = table.hand.as_ref().map(|h| {
            use worldbox_core::village::casino::{card_name, Game};
            let names = |c: &[u8]| c.iter().map(|&c| card_name(c)).collect::<Vec<_>>();
            json!({
                "game": h.game.name(), "bet": worldbox_core::village::casino::money(h.bet, h.gems), "yours": names(&h.yours), "dealer_shows": names(&h.dealers),
                "waiting_on": if h.game == Game::Poker { "PLAY_HAND or FOLD" } else { "HIT, STAND or DOUBLE_DOWN" },
            })
        });
        let last = table.last.as_ref().map(|r| r.text.clone());
        if let Some(o) = v.as_object_mut() {
            o.remove("rounds");
            o.insert("hand".into(), json!(hand));
            o.insert("last".into(), json!(last));
        }
        v["gems"] = json!(crate::sheet::gems_of(rec));
        if Spot::from_world_id(&rec.world_id) == lucky_bend() {
            v["note"] = json!("You're in Lucky Bend, the casino town. Call casino for the games and what they pay. GO_BACK_TO_TOWN takes you home, and so does anything done at the bar, the gun shop or the bank.");
        }
        v
    }

    async fn step_once(&self) {
        let step_num = self.step_counter.fetch_add(1, Ordering::Relaxed) + 1;
        let has_viewers = self.tx.receiver_count() > 0;
        if has_viewers {
            self.last_activity_epoch
                .store(Utc::now().timestamp(), Ordering::Relaxed);
        }

        let now = Utc::now();
        let now_epoch = now.timestamp();
        let minute_of_day = daytime::minute_of_day(now.timestamp_millis());
        let sim_speed = *self.sim_speed.read().await;
        let theme_line = self.theme_line.read().await.clone();

        let (step_events, tick_msg, state_msg, state_mutated) = {
            let mut world = self.world.write().await;
            let mut sched = self.scheduler.write().await;

            let evs = sched.step(&mut world, now_epoch, minute_of_day);

            if step_num % TOWN_TALK_EVERY == 0 {
                if let Ok(mut talk) = self.talk.lock() {
                    residents::town_talk(&mut world, &sched, &mut talk);
                }
            }

            ensure_all_units_inside_building(&mut world, &sched);

            // Match browser simulation pace: 20 ticks/sec at 1x (= 2 ticks per 100ms step)
            let ticks_to_run = if world.victory.is_some() {
                0
            } else {
                (2 * sim_speed).min(16)
            };
            for _ in 0..ticks_to_run {
                world.tick();
                if world.victory.is_some() {
                    break;
                }
            }

            let struct_fp = compute_structural_fp(&world, sim_speed);
            let motion_fp = compute_motion_fp(&world);
            let prev_struct = self.last_struct_fp.swap(struct_fp, Ordering::Relaxed);
            let prev_motion = self.last_motion_fp.swap(motion_fp, Ordering::Relaxed);
            let struct_changed = struct_fp != prev_struct;
            let motion_changed = motion_fp != prev_motion;
            let mutated = struct_changed || motion_changed || !evs.is_empty();

            // Event-driven WebSocket sync:
            // - Send compressed full WorldState ONLY when structural state changed (or 30s heartbeat).
            // - Send tiny UnitDeltas ONLY when at least one character actually moved/changed stats (0 B/s when idle!).
            let send_full_state = has_viewers && (struct_changed || step_num % 300 == 0);
            let send_tick = has_viewers && (struct_changed || step_num % 150 == 0);

            let t_msg = if send_tick {
                Some(BroadcastMessage::Tick {
                    world_id: self.world_id.clone(),
                    tick: world.tick_count,
                    clock_hhmm: format_hhmm(minute_of_day),
                    agents: collect_agent_snapshots(&world, &sched),
                })
            } else {
                None
            };

            let ws_msg = if send_full_state {
                Some(BroadcastMessage::WorldState {
                    world_id: self.world_id.clone(),
                    tick: world.tick_count,
                    sim_speed,
                    theme_line,
                    state_b64: world.to_snapshot_b64_with_speed(sim_speed),
                    clock_hhmm: format_hhmm(minute_of_day),
                })
            } else if has_viewers && motion_changed {
                let units: Vec<UnitDelta> = world
                    .units
                    .iter()
                    .map(|u| UnitDelta {
                        id: u.id,
                        x: u.x,
                        y: u.y,
                        hp: u.hp,
                        wood: u.wood,
                        stone: u.stone,
                        has_boat: u.has_boat,
                        attack_flash: u.attack_flash,
                        inside_home: u.inside_home,
                        home_room_x: u.home_room_x,
                        home_room_y: u.home_room_y,
                    })
                    .collect();
                Some(BroadcastMessage::UnitDeltas {
                    world_id: self.world_id.clone(),
                    tick: world.tick_count,
                    sim_speed,
                    units,
                })
            } else {
                None
            };

            (evs, t_msg, ws_msg, mutated)
        };

        if state_mutated {
            *self.dirty.write().await = true;
        }
        if let Some(msg) = state_msg {
            let _ = self.tx.send(msg);
        }
        if let Some(msg) = tick_msg {
            let _ = self.tx.send(msg);
        }

        if !step_events.is_empty() {
            let store = self.store.clone();
            let world_id = self.world_id.clone();
            let tx = self.tx.clone();
            tokio::spawn(async move {
                for ev in step_events {
                    match ev {
                        AgentStepEvent::AdhocStarted {
                            character_id,
                            task_id,
                            summary,
                        } => {
                            if let Ok(tid) = Uuid::parse_str(&task_id) {
                                let _ = store.update_adhoc_status(tid, "running", None).await;
                            }
                            let cid = Uuid::parse_str(&character_id).ok();
                            let payload = json!({ "task_id": task_id, "summary": summary });
                            let _ = store
                                .log_event(&world_id, cid, "adhoc_started", payload.clone())
                                .await;
                            let _ = tx.send(BroadcastMessage::Event {
                                world_id: world_id.clone(),
                                event_type: "adhoc_started".to_string(),
                                character_id: Some(character_id),
                                payload,
                                timestamp: now.to_rfc3339(),
                            });
                        }
                        AgentStepEvent::AdhocCompleted {
                            character_id,
                            task_id,
                            summary,
                        } => {
                            if let Ok(tid) = Uuid::parse_str(&task_id) {
                                let _ = store
                                    .update_adhoc_status(tid, "completed", Some(now))
                                    .await;
                            }
                            let cid = Uuid::parse_str(&character_id).ok();
                            let payload = json!({ "task_id": task_id, "summary": summary });
                            let _ = store
                                .log_event(&world_id, cid, "adhoc_completed", payload.clone())
                                .await;
                            let _ = tx.send(BroadcastMessage::Event {
                                world_id: world_id.clone(),
                                event_type: "adhoc_completed".to_string(),
                                character_id: Some(character_id),
                                payload,
                                timestamp: now.to_rfc3339(),
                            });
                        }
                        AgentStepEvent::AdhocExpired {
                            character_id,
                            task_id,
                        } => {
                            if let Ok(tid) = Uuid::parse_str(&task_id) {
                                let _ = store.update_adhoc_status(tid, "expired", None).await;
                            }
                            let cid = Uuid::parse_str(&character_id).ok();
                            let payload = json!({ "task_id": task_id });
                            let _ = store
                                .log_event(&world_id, cid, "adhoc_expired", payload.clone())
                                .await;
                        }
                        AgentStepEvent::RoutineStarted {
                            character_id,
                            block_id,
                            summary,
                        } => {
                            let cid = Uuid::parse_str(&character_id).ok();
                            let payload = json!({ "block_id": block_id, "summary": summary });
                            let _ = store
                                .log_event(&world_id, cid, "routine_started", payload.clone())
                                .await;
                            let _ = tx.send(BroadcastMessage::Event {
                                world_id: world_id.clone(),
                                event_type: "routine_started".to_string(),
                                character_id: Some(character_id),
                                payload,
                                timestamp: now.to_rfc3339(),
                            });
                        }
                        AgentStepEvent::EmergencyTriggered {
                            character_id,
                            reason,
                        } => {
                            let cid = Uuid::parse_str(&character_id).ok();
                            let payload = json!({ "reason": reason });
                            let _ = store
                                .log_event(&world_id, cid, "emergency_triggered", payload.clone())
                                .await;
                            let _ = tx.send(BroadcastMessage::Event {
                                world_id: world_id.clone(),
                                event_type: "emergency_triggered".to_string(),
                                character_id: Some(character_id),
                                payload,
                                timestamp: now.to_rfc3339(),
                            });
                        }
                        AgentStepEvent::CharacterSpoke {
                            character_id,
                            speaker_name,
                            message,
                            x,
                            y,
                        } => {
                            let cid = Uuid::parse_str(&character_id).ok();
                            let payload = json!({
                                "speaker": speaker_name,
                                "message": message,
                                "x": x,
                                "y": y
                            });
                            let _ = store
                                .log_event(&world_id, cid, "chatter", payload.clone())
                                .await;
                            let _ = tx.send(BroadcastMessage::Event {
                                world_id: world_id.clone(),
                                event_type: "chatter".to_string(),
                                character_id: Some(character_id),
                                payload,
                                timestamp: now.to_rfc3339(),
                            });
                        }
                    }
                }
            });
        }
    }
}

fn collect_agent_snapshots(world: &World, sched: &AgentScheduler) -> Vec<AgentSnapshot> {
    let mut out: Vec<AgentSnapshot> = sched
        .characters
        .values()
        .map(|ch| {
            let (x, y) = world
                .units
                .iter()
                .find(|u| u.id == ch.unit_id)
                .map(|u| (u.x, u.y))
                .unwrap_or((ch.home.0 as f32, ch.home.1 as f32));
            AgentSnapshot {
                character_id: ch.character_id.clone(),
                user_id: ch.user_id.clone(),
                unit_id: ch.unit_id,
                name: ch.name.clone(),
                race: ch.race.name().to_string(),
                bio: ch.bio.clone(),
                x,
                y,
                home_x: ch.home.0,
                home_y: ch.home.1,
                tier: ch.active.tier_name().to_string(),
                activity: ch.active.label(),
                last_spoken: ch.last_spoken.clone(),
                routine_count: ch.routine.len(),
            }
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn parse_race(raw: &str) -> Race {
    match raw.trim().to_ascii_lowercase().as_str() {
        "elf" => Race::Elf,
        "dwarf" => Race::Dwarf,
        "orc" => Race::Orc,
        _ => Race::Human,
    }
}

pub fn action_from_json(action_type: &str, params: &Value) -> Result<AgentAction, String> {
    let kind = AgentActionKind::parse(action_type)?;
    let target = if let Some(poi) = params.get("target_poi").and_then(Value::as_str) {
        Some(ActionTarget::Poi(poi.to_string()))
    } else if let (Some(x), Some(y)) = (
        params.get("x").and_then(Value::as_u64),
        params.get("y").and_then(Value::as_u64),
    ) {
        Some(ActionTarget::Coords(x as usize, y as usize))
    } else {
        None
    };
    let message = params
        .get("message")
        .and_then(Value::as_str)
        .map(|s| s.to_string());
    let topic = match kind {
        AgentActionKind::CreateItem => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let category = params
                .get("category")
                .and_then(Value::as_str)
                .unwrap_or("artifact");
            let description = params
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("");
            let qty = params.get("qty").and_then(Value::as_u64).unwrap_or(1) as u16;
            let art = params.get("art").and_then(Value::as_str).unwrap_or("");
            let hold_style = params
                .get("hold_style")
                .and_then(Value::as_str)
                .unwrap_or("");
            let equip = params
                .get("equip")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            Some(worldbox_core::encode_create_item_spec(
                name,
                category,
                description,
                qty,
                art,
                hold_style,
                equip,
            ))
        }
        AgentActionKind::EquipItem => params
            .get("name")
            .or_else(|| params.get("item_name"))
            .and_then(Value::as_str)
            .map(|s| s.to_string()),
        AgentActionKind::CreateStructure => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let footprint = params
                .get("footprint")
                .and_then(Value::as_u64)
                .unwrap_or(2) as u8;
            let art = params.get("art").and_then(Value::as_str).unwrap_or("");
            Some(worldbox_core::encode_create_structure_spec(
                name, footprint, art,
            ))
        }
        _ => params
            .get("topic")
            .and_then(Value::as_str)
            .map(|s| s.to_string()),
    };

    let action = AgentAction {
        kind,
        target,
        message,
        topic,
    };
    action.validate()?;
    Ok(action)
}

pub fn action_to_params_json(action: &AgentAction) -> Value {
    let mut map = serde_json::Map::new();
    match &action.target {
        Some(ActionTarget::Poi(p)) => {
            map.insert("target_poi".to_string(), Value::String(p.clone()));
        }
        Some(ActionTarget::Coords(x, y)) => {
            map.insert("x".to_string(), json!(x));
            map.insert("y".to_string(), json!(y));
        }
        None => {}
    }
    if let Some(m) = &action.message {
        map.insert("message".to_string(), Value::String(m.clone()));
    }
    if let Some(t) = &action.topic {
        map.insert("topic".to_string(), Value::String(t.clone()));
    }
    Value::Object(map)
}

pub fn routine_record_to_core(r: &RoutineBlockRecord) -> Result<RoutineBlock, String> {
    Ok(RoutineBlock {
        id: r.id.to_string(),
        start_minute: r.start_minute.clamp(0, 1439) as u16,
        end_minute: r.end_minute.clamp(1, 1440) as u16,
        action: action_from_json(&r.action_type, &r.action_params)?,
        priority: r.priority,
    })
}

pub fn adhoc_record_to_core(t: &AdhocTaskRecord) -> Result<AdhocTask, String> {
    Ok(AdhocTask {
        id: t.id.to_string(),
        character_id: t.character_id.to_string(),
        execute_at_epoch_secs: t.execute_at.timestamp(),
        ttl_seconds: t.ttl_seconds as i64,
        action: action_from_json(&t.action_type, &t.action_params)?,
        status: AdhocTaskStatus::parse(&t.status),
        created_at_epoch_secs: t.created_at.timestamp(),
    })
}

/// Fast fingerprint of non-positional world state (structures, tiles/buildings, items, chat, FX,
/// emotions, active animations, avatars). Only when this changes do we push a full snapshot.
fn compute_structural_fp(world: &World, sim_speed: u32) -> u64 {
    let mut h = DefaultHasher::new();
    sim_speed.hash(&mut h);
    world.victory.is_some().hash(&mut h);
    world.units.len().hash(&mut h);
    for u in &world.units {
        u.id.hash(&mut h);
        u.name.hash(&mut h);
        u.emotion.hash(&mut h);
        (u.seat, u.drinks, u.drink_at, u.out_until, u.last_drink).hash(&mut h);
        (u.held_item_id, u.worn, u.cars, u.driving).hash(&mut h);
        u.custom_items.len().hash(&mut h);
        for it in &u.custom_items {
            it.id.hash(&mut h);
            it.qty.hash(&mut h);
            it.rarity.to_u8().hash(&mut h);
        }
        u.avatar_art.as_deref().unwrap_or("").len().hash(&mut h);
        u.avatar_fps.hash(&mut h);
        match &u.active_anim {
            Some(a) => {
                1u8.hash(&mut h);
                a.style.hash(&mut h);
                a.name.hash(&mut h);
                a.lunge_x.hash(&mut h);
                a.target_unit_id.hash(&mut h);
            }
            None => 0u8.hash(&mut h),
        }
    }
    world.custom_structures.len().hash(&mut h);
    for cs in &world.custom_structures {
        cs.id.hash(&mut h);
        cs.x.hash(&mut h);
        cs.y.hash(&mut h);
        cs.art.len().hash(&mut h);
    }
    world.world_items.len().hash(&mut h);
    for wi in &world.world_items {
        wi.id.hash(&mut h);
        wi.inside_home.is_some().hash(&mut h);
        wi.item.rarity.to_u8().hash(&mut h);
    }
    world.chat_messages.len().hash(&mut h);
    if let Some(last) = world.chat_messages.last() {
        last.id.hash(&mut h);
    }
    world.world_fx.len().hash(&mut h);
    for fx in &world.world_fx {
        fx.id.hash(&mut h);
    }
    world.interactions.len().hash(&mut h);
    if let Some(last) = world.interactions.last() {
        last.id.hash(&mut h);
    }
    world.dragons.len().hash(&mut h);
    world.blasts.len().hash(&mut h);
    // Count terrain/building mutations (e.g. chopped trees, built walls/buildings, fire)
    let mut bld_count = 0u32;
    let mut forest_count = 0u32;
    let mut fire_count = 0u32;
    for i in 0..world.tiles.len() {
        if world.buildings[i] != worldbox_core::BuildingKind::None {
            bld_count += 1;
        }
        if world.tiles[i] == worldbox_core::TileKind::Forest {
            forest_count += 1;
        }
        if world.fire[i] > 0 {
            fire_count += 1;
        }
    }
    bld_count.hash(&mut h);
    forest_count.hash(&mut h);
    fire_count.hash(&mut h);
    h.finish()
}

/// Fast fingerprint of character positions & lightweight stats streamed in 10 Hz `UnitDeltas`.
fn compute_motion_fp(world: &World) -> u64 {
    let mut h = DefaultHasher::new();
    world.units.len().hash(&mut h);
    for u in &world.units {
        u.id.hash(&mut h);
        ((u.x * 20.0).round() as i32).hash(&mut h);
        ((u.y * 20.0).round() as i32).hash(&mut h);
        (u.hp.round() as i32).hash(&mut h);
        u.wood.hash(&mut h);
        u.stone.hash(&mut h);
        u.has_boat.hash(&mut h);
        u.attack_flash.hash(&mut h);
        u.inside_home.hash(&mut h);
        ((u.home_room_x * 400.0).round() as i32).hash(&mut h);
        ((u.home_room_y * 400.0).round() as i32).hash(&mut h);
    }
    h.finish()
}

/// Ensures every alive character in the world is inside an enterable building (and stays there
/// without timing out). Town residents always go to their assigned building; other characters go
/// to the nearest enterable building.
/// Where Lucky Bend is on the map.
pub fn lucky_bend() -> Spot {
    Spot::from_slug(worldbox_core::village::casino_town::CASINO_AREA_SLUG).unwrap()
}

/// In town, everybody's kept indoors but whoever's been sent out; in open country nobody is.
fn ensure_all_units_inside_building(world: &mut World, sched: &AgentScheduler) {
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
    if outside.is_empty() {
        return;
    }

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
            .map(|cs| (cs.x, cs.y))
            .or_else(|| {
                let mut best: Option<((usize, usize), f32)> = None;
                for y in 0..WORLD_H {
                    for x in 0..WORLD_W {
                        if world.buildings[y * WORLD_W + x].is_enterable() {
                            let d = (x as f32 + 0.5 - ux).powi(2) + (y as f32 + 0.5 - uy).powi(2);
                            if best.map(|(_, bd)| d < bd).unwrap_or(true) {
                                best = Some(((x, y), d));
                            }
                        }
                    }
                }
                best.map(|(p, _)| p)
            });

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



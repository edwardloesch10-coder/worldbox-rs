//! Getting about for real. People's own characters are never put anywhere: whatever they're sent
//! to do, in the next building or at the far end of the map, they walk there (or drive), one area
//! after another by the roads and trails there are, and do it once they've got there. The only
//! thing that puts one straight down somewhere is [`WorldManager::teleport`], and that's done for
//! nobody but the person who plays them, when they've asked for just that.

use super::*;
use worldbox_core::village::bar;

use crate::errand_view::{Errand, Goal};

/// Somebody on their way somewhere.
#[derive(Clone, Debug)]
pub struct Journey {
    /// Which one it is, so one that's been given up for another isn't gone on with.
    no: u64,
    /// The world they've got to so far.
    at: String,
    to: Spot,
    goal: Goal,
    /// What they'll do there, in the order they were asked.
    errands: Vec<Errand>,
    /// How often they've been held up on this stretch.
    tries: u8,
}

/// The most things somebody can have to do at the end of a journey.
const MOST: usize = 12;
/// How many times somebody who's got stuck looks for another way before giving up.
const TRIES: u8 = 3;
static JOURNEY_NO: AtomicU64 = AtomicU64::new(1);

/// What's come of the journeys of characters whose AI hasn't heard yet.
static ARRIVALS: std::sync::Mutex<std::collections::BTreeMap<Uuid, Vec<(i64, String)>>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// The latest that's come of each character's journeys, and when (in milliseconds), for the page.
static CAME_OF: std::sync::Mutex<std::collections::BTreeMap<Uuid, (i64, String)>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

pub fn journey_word(character_id: Uuid) -> Value {
    CAME_OF.lock().ok().and_then(|w| w.get(&character_id).map(|(at, text)| json!({ "at": at, "text": text }))).unwrap_or(Value::Null)
}

/// What's come of a character's journeys since it was last asked, for its AI.
pub fn arrivals(character_id: Uuid) -> Vec<String> {
    // (Nobody's interested in it ten minutes later.)
    let since = Utc::now().timestamp() - 600;
    let told = ARRIVALS.lock().ok().and_then(|mut a| a.remove(&character_id)).unwrap_or_default();
    told.into_iter().filter(|t| t.0 >= since).map(|t| t.1).collect()
}

/// Chance at the tables is the operating system's, not the world's own: nobody can work out what's next.
fn seed() -> u64 {
    let seed = Uuid::new_v4().as_u128();
    (seed >> 64) as u64 ^ seed as u64
}

fn gap(a: (usize, usize), b: (usize, usize)) -> usize {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))
}

fn on(u: &worldbox_core::Unit) -> (usize, usize) {
    (u.x.max(0.0) as usize, u.y.max(0.0) as usize)
}

impl WorldManager {
    /// Has everybody who's going somewhere keep going, for as long as the server's up.
    pub(super) fn keep_going(self: &Arc<Self>) {
        let mgr = Arc::clone(self);
        tokio::spawn(async move {
            let mut every = tokio::time::interval(Duration::from_millis(200));
            every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                every.tick().await;
                let going: Vec<Uuid> = mgr.journeys.lock().await.keys().copied().collect();
                for id in going {
                    mgr.advance(id).await;
                }
            }
        });
    }

    async fn journey(&self, character_id: Uuid) -> Option<Journey> {
        self.journeys.lock().await.get(&character_id).cloned()
    }

    /// Where a character's on the way to, if they are.
    pub async fn on_the_way(&self, character_id: Uuid) -> Option<String> {
        let j = self.journey(character_id).await?;
        Some(j.goal.bound_for(j.to))
    }

    /// Whatever a character was going to do, they aren't now (they're off to do something else).
    pub async fn give_up_journey(&self, character_id: Uuid) -> bool {
        self.journeys.lock().await.remove(&character_id).is_some()
    }

    async fn who(&self, character_id: Uuid) -> Result<(CharacterRecord, Arc<WorldRuntime>, worldbox_core::Unit), String> {
        let rec = self.store.get_character(character_id).await?.ok_or_else(|| "No such character".to_string())?;
        let rt = self.get_or_start(&rec.world_id, None).await?;
        let unit = rt.unit_of(&rec).await.ok_or_else(|| format!("{} isn't in the world right now.", rec.name))?;
        if let Some(why) = bar::cant_move(&unit, Utc::now().timestamp()) {
            return Err(why);
        }
        Ok((rec, rt, unit))
    }

    /// Sends a character somewhere: to a place on the map or a building in it, out by one of the
    /// roads, home to town, or outside. They go by the ways there are, all the way.
    pub async fn go(&self, character_id: Uuid, go: &Go) -> Result<Value, String> {
        let (rec, rt, unit) = self.who(character_id).await?;
        let here = Spot::from_world_id(&rec.world_id);
        let name = rec.name.clone();
        let text = match go {
            // (Nobody picks for them.)
            Go::Explore => return Err(rt.where_to(&name).await),
            Go::Stop => {
                let _road = self.roads.lock().await;
                let was = self.give_up_journey(character_id).await;
                if !rt.stop_walking(character_id).await && !was {
                    return Err(format!("{name} isn't going anywhere."));
                }
                format!("{name} stopped.")
            }
            Go::Outside => {
                let Some((x, y)) = unit.inside_home else { return Err(format!("{name} is outside already.")) };
                let _road = self.roads.lock().await;
                self.give_up_journey(character_id).await;
                rt.walk_to(character_id, (x, y + 3)).await;
                format!("{name} went outside.")
            }
            go => {
                let (to, goal) = Goal::meant(here, go)?;
                return self.set_off(character_id, to, goal, None).await;
            }
        };
        self.say_at(character_id, text).await
    }

    /// What a character's asked to do, done: here and now if it's done here, and otherwise once
    /// they've gone where it is.
    pub async fn run(&self, character_id: Uuid, errand: Errand) -> Result<Value, String> {
        self.see_to(character_id, errand, false).await
    }

    /// `arrived` is for somebody who's gone there to do it.
    async fn see_to(&self, character_id: Uuid, errand: Errand, arrived: bool) -> Result<Value, String> {
        // (What they're owed first: they may be about to spend it.)
        let auctions = matches!(&errand, Errand::Auction(_)) || matches!(&errand, Errand::Said(s) if crate::auction_view::hear(s).is_some());
        if auctions {
            self.settle(character_id).await?;
        }
        match &errand {
            Errand::Drive(which, go) => return self.drive_off(character_id, *which, go, arrived).await,
            Errand::Sit(want) => {
                let rt = self.who(character_id).await?.1;
                let text = rt.sit(character_id, want, None).await?;
                return self.say_at(character_id, text).await;
            }
            _ => {}
        }
        let rec = self.store.get_character(character_id).await?.ok_or_else(|| "No such character".to_string())?;
        if let Errand::Casino(ask) = &errand {
            ask.check(&rec.name, &crate::casino_view::load(&rec.appearance["sheet"]["casino"]), &purse_of(&rec))?;
        }
        let here = Spot::from_world_id(&rec.world_id);
        let away = errand.spot().filter(|s| *s != here);
        // Asked from somewhere else on the map, it's looked into first: there's no sense in going all
        // that way to be told they can't afford it.
        let said = match away {
            Some(spot) => self.asked_from_afar(&rec, spot, &errand).await?,
            None => {
                let rt = self.get_or_start(&rec.world_id, None).await?;
                let done = rt.at_the_till(character_id, |world, unit_id, till, now| errand.act(world, unit_id, &auction::tag(&character_id.to_string()), till, seed(), now)).await;
                match done {
                    Ok(done) => {
                        if auctions {
                            // (Coins are saved at once, so what they were for is too.)
                            rt.flush_snapshot(false).await;
                        }
                        return Ok(done);
                    }
                    Err(why) => why,
                }
            }
        };
        match travel::wanted_at(&said).map(str::to_string) {
            Some(shop) if arrived => Err(format!("{} couldn't get into {}.", rec.name, travel::the(&shop))),
            Some(shop) => self.set_off(character_id, errand.spot().unwrap_or(here), Goal::In(shop), Some(errand)).await,
            None if away.is_some() => self.say_at(character_id, said).await,
            None => Err(said),
        }
    }

    /// What'd be said to a character about something if they were in the place it's done, though not
    /// in the building: which building that is, or why it can't be done. Nothing comes of it.
    async fn asked_from_afar(&self, rec: &CharacterRecord, spot: Spot, errand: &Errand) -> Result<String, String> {
        let unit = self.who(rec.id).await?.2;
        let dest = crate::sheet::world_of(&crate::sheet::town_of(rec), spot);
        self.make_way(&dest, &[&dest, &rec.world_id]).await;
        let there = self.get_or_start(&dest, None).await?;
        let copy = there.world.read().await.to_snapshot_b64_with_speed(1);
        let mut world = World::from_snapshot_b64_with_speed(&copy).map_err(|_| "Try that again in a minute.".to_string())?.0;
        let (x, y) = travel::middle(spot);
        let unit_id = world.bring_in(unit, x, y).ok_or_else(|| "There's no room for anybody else there.".to_string())?;
        if let Some(u) = world.units.iter_mut().find(|u| u.id == unit_id) {
            u.own_mind = true;
        }
        let mut till = Till {
            gold: crate::sheet::gold_of(rec),
            gems: crate::sheet::gems_of(rec),
            account: crate::bank_view::load(&rec.appearance["sheet"]["bank"]),
            table: crate::casino_view::load(&rec.appearance["sheet"]["casino"]),
        };
        let who = auction::tag(&rec.id.to_string());
        Ok(match errand.act(&mut world, unit_id, &who, &mut till, seed(), Utc::now().timestamp()) {
            Ok((_, text)) => text,
            Err(why) if why.is_empty() => return Err(why),
            Err(why) => why,
        })
    }

    /// Something said about a character, with how it stands now, for the page.
    async fn say_at(&self, character_id: Uuid, text: String) -> Result<Value, String> {
        let rec = self.store.get_character(character_id).await?.ok_or_else(|| "No such character".to_string())?;
        let rt = self.get_or_start(&rec.world_id, None).await?;
        let mut out = rt.at_the_till(character_id, |_, _, _, _| Ok((0, text))).await?;
        out["trip"] = json!(true);
        Ok(out)
    }

    /// Starts a character off for somewhere, to do something there if there's something to do.
    async fn set_off(&self, character_id: Uuid, to: Spot, goal: Goal, errand: Option<Errand>) -> Result<Value, String> {
        let text = {
            let _road = self.roads.lock().await;
            let (rec, rt, unit) = self.who(character_id).await?;
            let name = rec.name.clone();
            let here = Spot::from_world_id(&rec.world_id);
            let end = if here == to { Some(rt.goal_tile(&rec, &goal).await.ok_or_else(|| format!("There's no {} here.", if let Goal::In(b) = &goal { b } else { "such place" }))?) } else { None };
            let there = match (&goal, end) {
                (Goal::In(_) | Goal::Home, Some(door)) => unit.inside_home == Some(door),
                (Goal::All, Some(_)) => errand.is_none(),
                _ => false,
            };
            let what = match &goal {
                Goal::Home if here == to => rt.building_at(end.unwrap_or_default()).await.map_or(String::new(), |b| travel::the(&b)),
                goal => goal.called(to),
            };
            if there {
                self.give_up_journey(character_id).await;
                return Err(match &goal {
                    Goal::In(_) => format!("{name} is in {what} already."),
                    Goal::Home => format!("{name} is home already."),
                    _ => format!("{name} is in {} already.", crate::travel_view::name(to)),
                });
            }
            // Something more to do where they're going already: they'll do that too.
            if let Some(more) = &errand {
                let mut journeys = self.journeys.lock().await;
                if let Some(j) = journeys.get_mut(&character_id).filter(|j| j.to == to && j.goal == goal && !j.errands.is_empty()) {
                    if j.errands.len() >= MOST {
                        return Err(format!("{name} has enough to see to at {what} already."));
                    }
                    // (Driving off comes last, or the rest wouldn't be done.)
                    match j.errands.last() {
                        Some(Errand::Drive(..)) if matches!(more, Errand::Drive(..)) => *j.errands.last_mut().unwrap() = more.clone(),
                        Some(Errand::Drive(..)) => j.errands.insert(j.errands.len() - 1, more.clone()),
                        _ => j.errands.push(more.clone()),
                    }
                    let text = format!("{name} is on the way to {what} already, and will do that too.");
                    drop(journeys);
                    drop(_road);
                    return self.say_at(character_id, text).await;
                }
            }
            // (Nobody takes the wheel after a few drinks.)
            let left = if unit.drinks >= bar::TIPSY { rt.out_of_car(character_id).await } else { None };
            let car = car_lot::driving(&unit).filter(|_| left.is_none()).map(|i| car_lot::STOCK[i].name);
            let j = Journey { no: JOURNEY_NO.fetch_add(1, Ordering::Relaxed), at: rec.world_id.clone(), to, goal, errands: errand.into_iter().collect(), tries: 0 };
            if !self.leg(&rt, &rec, &j).await {
                self.give_up_journey(character_id).await;
                rt.stop_walking(character_id).await;
                return Err(format!("{name} couldn't find a way there."));
            }
            let mut text = travel::setting_out(&name, here, to, &what, car, travel::how_long(here, on(&unit), to, end));
            text += j.errands.first().map_or("", Errand::note);
            self.journeys.lock().await.insert(character_id, j);
            left.map_or(text.clone(), |c| format!("{name} has had too much to drink to drive, so the {c} went back to the dealership. {text}"))
        };
        self.say_at(character_id, text).await
    }

    /// Sends a character on the next stretch of a journey: to where they're going if it's here, or
    /// else to the way out. Whether there's a way.
    async fn leg(&self, rt: &WorldRuntime, rec: &CharacterRecord, j: &Journey) -> bool {
        let here = Spot::from_world_id(&rt.world_id);
        let to = if here == j.to { rt.goal_tile(rec, &j.goal).await } else { travel::route(here, j.to).first().and_then(|next| travel::way_out(here, *next)) };
        match to {
            Some(to) => rt.walk_to(rec.id, to).await,
            None => false,
        }
    }

    /// Looks to somebody's journey: if they've come to the end of a stretch of it, on they go to the
    /// next, and if that was the last, they do what they came for.
    pub async fn advance(&self, character_id: Uuid) {
        let Some(j) = self.journey(character_id).await else { return };
        // (Nobody's left standing about because the place was shut on them.)
        if self.running(&j.at).await.is_none() {
            self.make_way(&j.at, &[&j.at]).await;
        }
        let Ok(rt) = self.get_or_start(&j.at, None).await else { return };
        rt.touch();
        if rt.is_walking(character_id).await {
            return;
        }
        let done = {
            let _road = self.roads.lock().await;
            // (They may have been sent somewhere else meanwhile.)
            if self.journey(character_id).await.map(|now| (now.no, now.at)) != Some((j.no, j.at.clone())) || rt.is_walking(character_id).await {
                return;
            }
            let rec = match self.store.get_character(character_id).await {
                Ok(Some(rec)) if rec.world_id == j.at => rec,
                Ok(_) => {
                    self.give_up_journey(character_id).await;
                    return;
                }
                Err(_) => return,
            };
            let Some(unit) = rt.unit_of(&rec).await else { return };
            // (Passed out on the way, they go on when they wake.)
            if bar::cant_move(&unit, Utc::now().timestamp()).is_some() {
                return;
            }
            let here = Spot::from_world_id(&j.at);
            let mut held_up = None;
            let mut there = false;
            let mut next = j.clone();
            if here == j.to {
                let end = rt.goal_tile(&rec, &j.goal).await;
                there = match (&j.goal, end) {
                    (Goal::In(_) | Goal::Home, Some(door)) => unit.inside_home == Some(door),
                    (_, Some(end)) => gap(on(&unit), end) <= 8,
                    _ => false,
                };
            } else if let Some(on_to) = travel::route(here, j.to).first().copied() {
                if travel::way_out(here, on_to).is_some_and(|out| unit.inside_home.is_none() && gap(on(&unit), out) <= 8) {
                    match self.travel(character_id, on_to).await {
                        Ok(_) => {
                            let town = crate::sheet::town_of(&rec);
                            next.at = crate::sheet::world_of(&town, on_to);
                            next.tries = 0;
                            let (Ok(Some(rec)), Ok(rt)) = (self.store.get_character(character_id).await, self.get_or_start(&next.at, None).await) else { return };
                            let off = self.leg(&rt, &rec, &next).await;
                            self.journeys.lock().await.insert(character_id, next);
                            if off {
                                return;
                            }
                            held_up = Some(format!("{} couldn't find a way on from {}.", rec.name, crate::travel_view::name(on_to)));
                        }
                        Err(why) => held_up = Some(why),
                    }
                }
            }
            if !there && held_up.is_none() {
                // Not there yet, for whatever reason: on they go, unless there's no getting any further.
                let mut again = j.clone();
                again.tries += 1;
                if again.tries <= TRIES && self.leg(&rt, &rec, &again).await {
                    self.journeys.lock().await.insert(character_id, again);
                    return;
                }
                held_up = Some(format!("{} couldn't get any further.", rec.name));
            }
            self.give_up_journey(character_id).await;
            match held_up {
                Some(why) => Err(why),
                None => {
                    let what = j.goal.called(j.to);
                    let car = car_lot::driving(&unit).map(|i| car_lot::STOCK[i].name);
                    Ok(if j.goal == Goal::Home { format!("{} got home.", rec.name) } else { travel::arrived(&rec.name, j.to, &what, car) })
                }
            }
        };
        let mut text = String::new();
        match done {
            Ok(there) if j.errands.is_empty() => text = there,
            Err(why) => text = why,
            Ok(_) => {
                for errand in j.errands {
                    let came = match self.see_to(character_id, errand, true).await {
                        Ok(done) => done["text"].as_str().unwrap_or_default().to_string(),
                        Err(why) => why,
                    };
                    if !came.is_empty() && !text.ends_with(&came) {
                        text = format!("{text} {came}").trim().to_string();
                    }
                }
            }
        }
        if text.is_empty() {
            return;
        }
        if let Ok(mut words) = CAME_OF.lock() {
            let now = Utc::now().timestamp_millis();
            words.retain(|_, w| now - w.0 < 60_000);
            words.insert(character_id, (now, text.clone()));
        }
        if let Ok(mut told) = ARRIVALS.lock() {
            let told = told.entry(character_id).or_default();
            told.push((Utc::now().timestamp(), text.clone()));
            let old = told.len().saturating_sub(5);
            told.drain(..old);
        }
        if let Err(e) = self.store.add_talk(character_id, "agent", &text, true).await {
            eprintln!("[{}] couldn't say where {} got to: {}", rt.world_id, character_id, e);
        }
    }

    /// Puts a character straight down somewhere, with no going there. This is only for the person
    /// who plays them, when they've asked for just this: neither the game nor an AI ever does it.
    pub async fn teleport(&self, character_id: Uuid, go: &Go) -> Result<Value, String> {
        let text = {
            let _road = self.roads.lock().await;
            let (rec, _, _) = self.who(character_id).await?;
            let (to, goal) = Goal::meant(Spot::from_world_id(&rec.world_id), go)?;
            self.give_up_journey(character_id).await;
            self.travel(character_id, to).await?;
            let (rec, rt, _) = self.who(character_id).await?;
            let tile = rt.goal_tile(&rec, &goal).await.ok_or_else(|| "There's no such place there.".to_string())?;
            if !rt.put_down(character_id, tile).await {
                return Err(format!("There's no room for {} there.", rec.name));
            }
            rt.flush_snapshot(true).await;
            goal.teleported(&rec.name, to)
        };
        let mut out = self.say_at(character_id, text).await?;
        out["teleported"] = json!(true);
        Ok(out)
    }

    /// Sends a character somewhere in one of their cars (`ask.to` as for [`Self::go`]). It's fetched
    /// from the dealership first, unless they're out in it already. With no `to`, they're sat in it
    /// outside the dealership, and where it goes is for them to say.
    pub async fn drive(&self, character_id: Uuid, ask: &crate::car_view::Ask) -> Result<Value, String> {
        let (rec, rt, unit) = self.who(character_id).await?;
        let here = Spot::from_world_id(&rec.world_id);
        let which = car_lot::could_drive(&unit, &ask.item)?;
        let out = car_lot::driving(&unit) == Some(which);
        let go = match ask.to.trim() {
            // (Out of the dealership and no further.)
            "" if !out => Go::Outside,
            "" => return Err(rt.where_to(&rec.name).await),
            to => crate::travel_view::place(to, here, &self.town_places(&rec).await)?,
        };
        let go = match go {
            // (The north of where they are now, not of where the car is.)
            Go::Way(edge) => match crate::travel_view::way(here, edge)? {
                Spot::TOWN => Go::Home,
                spot => Go::To(spot, Mark::All),
            },
            Go::Explore => return Err(rt.where_to(&rec.name).await),
            other => other,
        };
        if out || go == Go::Stop {
            return self.go(character_id, &go).await;
        }
        self.drive_off(character_id, which, &go, false).await
    }

    async fn drive_off(&self, character_id: Uuid, which: usize, go: &Go, arrived: bool) -> Result<Value, String> {
        let (rec, rt, _) = self.who(character_id).await?;
        let car = car_lot::STOCK[which].name;
        let fetch = || self.set_off(character_id, Spot::TOWN, Goal::In(car_lot::SHOP.to_string()), Some(Errand::Drive(which, go.clone())));
        if !Spot::from_world_id(&rec.world_id).is_town() {
            return fetch().await;
        }
        match rt.take_out(character_id, car).await {
            Ok(_) => {}
            Err(why) if travel::wanted_at(&why).is_some() && !arrived => return fetch().await,
            Err(why) if travel::wanted_at(&why).is_some() => return Err(format!("{} couldn't get into the Car Dealership.", rec.name)),
            Err(why) => return Err(why),
        }
        let mut done = match self.go(character_id, go).await {
            Ok(done) => done,
            Err(why) => {
                // (Not left sitting in it in the showroom.)
                rt.out_of_car(character_id).await;
                return Err(why);
            }
        };
        if *go == Go::Outside {
            done["text"] = json!(format!("{} has the {car} out in front of the Car Dealership. {}", rec.name, rt.where_to(&rec.name).await));
        }
        Ok(done)
    }

    /// Has a character sit down on a kind of seat (or any): in the building or the place `to` names,
    /// going there first, or wherever's nearest.
    pub async fn sit(&self, character_id: Uuid, want: &str, to: &str) -> Result<Value, String> {
        let (rec, rt, _) = self.who(character_id).await?;
        let mut building = None;
        if !to.trim().is_empty() {
            let called = bar::plain(to);
            let called = called.strip_prefix("the ").unwrap_or(&called).to_string();
            building = rt.world.read().await.custom_structures.iter().map(|c| c.name.clone()).find(|n| format!(" {} ", bar::plain(n)).contains(&format!(" {called} ")));
            if building.is_none() {
                // Off there, and to sit when they've got there
                let here = Spot::from_world_id(&rec.world_id);
                let go = crate::travel_view::place(to, here, &self.town_places(&rec).await)?;
                return match Goal::meant(here, &go) {
                    Ok((spot, goal)) => self.set_off(character_id, spot, goal, Some(Errand::Sit(want.to_string()))).await,
                    Err(_) => self.go(character_id, &go).await,
                };
            }
        }
        let text = {
            let _road = self.roads.lock().await;
            let text = rt.sit(character_id, want, building.as_deref()).await?;
            if rt.is_walking(character_id).await {
                self.give_up_journey(character_id).await;
            }
            text
        };
        self.say_at(character_id, text).await
    }

    /// What to do about a line a character's player typed that's about the shops, the bank or the
    /// bar; `None` if it isn't.
    pub async fn hear(&self, character_id: Uuid, said: &str) -> Option<Value> {
        match self.run(character_id, Errand::Said(said.to_string())).await {
            Ok(done) => Some(done),
            Err(why) if why.is_empty() => None,
            Err(why) => Some(json!({ "text": why })),
        }
    }

    /// Something at the bar, the gun shop, the store, the bank, the dealership, the Auction House or
    /// a casino, gone to first if need be.
    pub async fn bar_act(&self, character_id: Uuid, ask: &crate::bar_view::Ask) -> Result<Value, String> {
        self.run(character_id, Errand::Bar(ask.clone())).await
    }

    pub async fn shop_act(&self, character_id: Uuid, ask: &crate::shop_view::Ask) -> Result<Value, String> {
        self.run(character_id, Errand::Shop(ask.clone())).await
    }

    pub async fn grocer_act(&self, character_id: Uuid, ask: &crate::grocer_view::Ask) -> Result<Value, String> {
        self.run(character_id, Errand::Grocer(ask.clone())).await
    }

    pub async fn bank_act(&self, character_id: Uuid, ask: &crate::bank_view::Ask) -> Result<Value, String> {
        self.run(character_id, Errand::Bank(ask.clone())).await
    }

    pub async fn auction_act(&self, character_id: Uuid, ask: &crate::auction_view::Ask) -> Result<Value, String> {
        self.run(character_id, Errand::Auction(ask.clone())).await
    }

    pub async fn car_act(&self, character_id: Uuid, ask: &crate::car_view::Ask) -> Result<Value, String> {
        if ask.what == "drive" {
            return self.drive(character_id, ask).await;
        }
        self.run(character_id, Errand::Car(ask.clone())).await
    }

    pub async fn casino_act(&self, character_id: Uuid, ask: &crate::casino_view::Ask) -> Result<Value, String> {
        if *ask == crate::casino_view::Ask::Home {
            let rec = self.store.get_character(character_id).await?.ok_or_else(|| "No such character".to_string())?;
            if Spot::from_world_id(&rec.world_id).is_town() {
                return Err(format!("{} is in town already.", rec.name));
            }
            return self.go(character_id, &Go::Home).await;
        }
        self.run(character_id, Errand::Casino(ask.clone())).await
    }

    /// Gets a character where they're going without the wait, a step at a time all the same: for the
    /// tests. What was said when they got there.
    #[cfg(test)]
    pub async fn hurry(&self, character_id: Uuid) -> String {
        for _ in 0..200_000 {
            let Some(j) = self.journey(character_id).await else { break };
            let rt = self.get_or_start(&j.at, None).await.unwrap();
            if rt.is_walking(character_id).await {
                for _ in 0..20 {
                    rt.step_once().await;
                }
            } else {
                self.advance(character_id).await;
            }
        }
        assert!(self.journey(character_id).await.is_none(), "still on the way");
        arrivals(character_id).pop().unwrap_or_default()
    }
}

impl WorldRuntime {
    /// The tile somebody's going to in this world.
    async fn goal_tile(&self, rec: &CharacterRecord, goal: &Goal) -> Option<(usize, usize)> {
        match goal {
            Goal::All => Some(travel::middle(Spot::from_world_id(&self.world_id))),
            Goal::At(x, y) => Some((*x, *y)),
            Goal::In(b) => self.door_of(b).await,
            Goal::Home => {
                let world = self.world.read().await;
                let far = |c: &worldbox_core::CustomStructure| (c.x as i32 - rec.home_x).pow(2) + (c.y as i32 - rec.home_y).pow(2);
                world.custom_structures.iter().filter(|c| world.interior_plane(c.x, c.y).is_some()).min_by_key(|c| far(c)).map(|c| (c.x, c.y))
            }
        }
    }

    async fn building_at(&self, door: (usize, usize)) -> Option<String> {
        self.world.read().await.custom_structures.iter().find(|c| (c.x, c.y) == door).map(|c| c.name.clone())
    }

    /// Whether a character's on the way to somewhere in this world.
    pub async fn is_walking(&self, character_id: Uuid) -> bool {
        self.scheduler.read().await.walking(&character_id.to_string())
    }

    async fn stop_walking(&self, character_id: Uuid) -> bool {
        let mut world = self.world.write().await;
        self.scheduler.write().await.stop(&mut world, &character_id.to_string())
    }

    async fn put_down(&self, character_id: Uuid, at: (usize, usize)) -> bool {
        let mut world = self.world.write().await;
        self.scheduler.write().await.put_down(&mut world, &character_id.to_string(), at)
    }
}

//! The Auction House: Abe stands at the rostrum and sells whatever people bring him to the highest
//! bidder. A seller says what's going, what the bidding starts at and how long it's up for; when
//! the time's out it goes to whoever bid the most, and the house keeps [`FEE_PERCENT`] of the price.
//! Bids are paid when they're made, and come back in full if somebody goes higher.
//!
//! The townspeople bid too, on things they know the worth of, and put up a few things of their own.
//!
//! What's up is kept with the world. The coins are the caller's business, as at the bar
//! ([`super::bar`]): a bid says what it costs, and what's owed to people (their share of a sale, a
//! bid given back, something they've won) waits in [`House::dues`] until [`settle`] hands it over.
//! People are known here by a [`tag`], not by their id: everyone watching the world can see it.

use super::bar::{self, plain, Order, ROOM};
use super::{gun_shop, grocer, residents::RESIDENTS};
use crate::world::{item_name_matches, strip_rarity_prefix, CustomItem, Unit, World};

/// The Auction House's name in the town plan.
pub const SHOP: &str = "Auction House";
/// Who takes the bids.
pub const KEEPER: &str = "Auctioneer Abe";

/// What the house keeps of every sale, in the hundred.
pub const FEE_PERCENT: i64 = 15;
/// The least that bidding can start at (so that there's something left after the fee), and the most.
pub const MIN_START: i64 = 2;
pub const MAX_BID: i64 = 1_000_000_000;
/// The shortest and the longest something can be up for, in seconds.
pub const MIN_SECS: i64 = 60;
pub const MAX_SECS: i64 = 7 * 86_400;
/// The most one person can have up at once, and the house in all.
pub const MAX_EACH: usize = 12;
const MAX_LOTS: usize = 150;
/// How many of the townspeople's own things are kept up, and how long between one and the next.
const TOWN_LOTS: usize = 3;
const RESTOCK_SECS: i64 = 240;
const MAX_SALES: usize = 12;
const MAX_STACK: u16 = 64;

/// The rostrum, in tiles of the 80 x 50 room: its left end, its top and how long it is.
pub const COUNTER_TILES: (isize, isize, isize) = (31, 12, 18);
/// The floor between the curtain and the rostrum, in tiles: Abe's never anywhere else.
const BEHIND: (f32, f32, f32, f32) = (31.7, 8.0, 48.3, 11.92);
const AT_COUNTER: f32 = 11.9;
/// Where people stand to do business.
const IN_FRONT: f32 = 14.7;
/// The board on the rostrum that says what's up, in pixels of the room's picture: left, top, width
/// and height.
pub const LOTS_BOARD: (isize, isize, isize, isize) = (690, 162, 60, 38);
/// The middle of the rostrum, as a room position: where to look to see it.
pub const COUNTER: (f32, f32) = (40.0 / ROOM.0, 14.0 / ROOM.1);
/// The stands where what's up is shown: the middle of each and its top, in tiles.
pub const STANDS: [(f32, f32); 8] = [(28.0, 9.4), (52.0, 9.4), (23.5, 9.4), (56.5, 9.4), (28.0, 15.4), (52.0, 15.4), (23.5, 15.4), (56.5, 15.4)];

/// Whether this room position is on the board (give or take a fingertip).
pub fn on_lots_board(room_x: f32, room_y: f32) -> bool {
    let (px, py) = (room_x * ROOM.0 * 16.0, room_y * ROOM.1 * 16.0);
    let (x, y, w, h) = (LOTS_BOARD.0 as f32, LOTS_BOARD.1 as f32, LOTS_BOARD.2 as f32, LOTS_BOARD.3 as f32);
    px >= x - 5.0 && px <= x + w + 5.0 && py >= y - 5.0 && py <= y + h + 5.0
}

/// Or on one of the stands.
pub fn on_a_stand(room_x: f32, room_y: f32) -> bool {
    let (tx, ty) = (room_x * ROOM.0, room_y * ROOM.1);
    STANDS.iter().any(|&(x, y)| (tx - x).abs() < 1.7 && ty > y - 2.6 && ty < y + 2.2)
}

/// A townsperson's bid to come: when, whose, and the most they'll go to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub at: i64,
    pub who: u8,
    pub limit: i64,
}

/// Something that's up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lot {
    pub id: u32,
    pub item: CustomItem,
    /// Whose it is ([`tag`], nothing for one of the townspeople), and their name.
    pub seller: String,
    pub seller_name: String,
    /// What the bidding starts at, and the top bid so far (0 for none).
    pub start: i64,
    pub top: i64,
    pub bidder: String,
    pub bidder_name: String,
    pub bids: u16,
    /// When it was put up and when it ends, in Unix seconds.
    pub listed: i64,
    pub ends: i64,
    pub plan: Vec<Plan>,
}

impl Lot {
    /// The least that can be bid on it now.
    pub fn next_bid(&self) -> i64 {
        if self.bids == 0 {
            self.start
        } else {
            self.top + ((self.top * 5 + 99) / 100).max(1)
        }
    }

    /// "3 x Orchard Apple"
    pub fn what(&self) -> String {
        if self.item.qty > 1 { format!("{} x {}", self.item.qty, self.item.name) } else { self.item.name.clone() }
    }
}

/// Something the house owes somebody: coins, a thing, or just word of what happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    pub who: String,
    pub coins: i64,
    pub item: Option<CustomItem>,
    /// What to tell them (nothing if they've been told).
    pub note: String,
}

/// A sale that's been made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sale {
    pub what: String,
    pub price: i64,
    pub seller_name: String,
    pub buyer_name: String,
    pub at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct House {
    pub next_id: u32,
    pub lots: Vec<Lot>,
    pub dues: Vec<Due>,
    /// The latest last.
    pub sales: Vec<Sale>,
    pub restock_at: i64,
}

/// Who somebody is at the Auction House: made out of their character's id, which it doesn't give away.
pub fn tag(character_id: &str) -> String {
    let run = |seed: u64| {
        let h = character_id.bytes().fold(seed, |h, b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3));
        let h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        h ^ (h >> 31)
    };
    format!("{:016x}", run(0xcbf2_9ce4_8422_2325))
}

/// What the house keeps of a sale at this price: 15%, to the next whole coin.
pub fn fee(price: i64) -> i64 {
    (price * FEE_PERCENT + 99) / 100
}

/// "1 hour 30 minutes"
pub fn how_long(secs: i64) -> String {
    let secs = secs.max(0);
    let some = |n: i64, what: &str| (n > 0).then(|| format!("{n} {what}{}", if n == 1 { "" } else { "s" }));
    let parts = [(secs / 86_400, "day"), (secs % 86_400 / 3600, "hour"), (secs % 3600 / 60, "minute"), (secs % 60, "second")];
    let said: Vec<String> = parts.into_iter().filter_map(|(n, w)| some(n, w)).take(2).collect();
    if said.is_empty() { "a moment".to_string() } else { said.join(" ") }
}

/// What the townspeople reckon something's worth, if they know: what it costs in the shops.
pub fn worth(it: &CustomItem) -> Option<i64> {
    let each = gun_shop::stock_of(it)
        .map(|i| gun_shop::STOCK[i].price)
        .or_else(|| grocer::stock_of(&it.name).map(|i| grocer::STOCK[i].price))
        .or_else(|| bar::MENU.iter().find(|d| d.name.eq_ignore_ascii_case(&it.name)).map(|d| d.price))
        .or_else(|| super::curios().iter().find(|c| item_name_matches(&it.name, c.name)).map(|c| c.worth))?;
    Some(each * it.qty.max(1) as i64)
}

/// Whether something of this name has a price in town. Those aren't to be made up by anybody: they
/// could be sold here for coins.
pub fn has_a_price(name: &str) -> bool {
    grocer::stock_of(name).is_some() || bar::MENU.iter().any(|d| d.name.eq_ignore_ascii_case(name.trim())) || super::curios().iter().any(|c| item_name_matches(name, c.name))
}

/// Where the Auction House is in this world, if it has one.
pub fn shop_at(world: &World) -> Option<(usize, usize)> {
    bar::place_of(world, SHOP)
}

pub fn in_shop(world: &World, u: &Unit) -> bool {
    u.inside_home.is_some() && u.inside_home == shop_at(world)
}

/// Whether this is Abe, in his own Auction House.
pub fn keeps_shop(world: &World, u: &Unit) -> bool {
    u.name == KEEPER && in_shop(world, u)
}

// ── Abe ─────────────────────────────────────────────────────────────────────────────────────

/// Whether a room position is behind the rostrum.
pub fn behind(x: f32, y: f32) -> bool {
    let (tx, ty) = (x * ROOM.0, y * ROOM.1);
    tx >= BEHIND.0 && ty >= BEHIND.1 && tx <= BEHIND.2 && ty <= BEHIND.3
}

/// Puts Abe behind the rostrum if he's anywhere else, and heading nowhere else.
pub fn mind_the_house(u: &mut Unit) {
    if !behind(u.home_room_x, u.home_room_y) {
        (u.home_room_x, u.home_room_y) = (40.0 / ROOM.0, AT_COUNTER / ROOM.1);
    }
    if !behind(u.home_target_x, u.home_target_y) {
        (u.home_target_x, u.home_target_y) = (u.home_room_x, u.home_room_y);
        u.home_activity = "Taking bids";
    }
}

/// The nearest place along the rostrum where nothing standing on it hides him.
fn in_view(x: f32) -> f32 {
    x.clamp(35.4, 41.8)
}

const CALLING: &str = "Bringing down the gavel";

/// One tick of Abe about his work.
pub(crate) fn step_keeper(world: &mut World, ui: usize) {
    let lots = !world.auction.lots.is_empty();
    let (u, rng) = (&mut world.units[ui], &mut world.rng);
    mind_the_house(u);
    if bar::amble(u, u.home_activity == CALLING) || !rng.chance(0.028) {
        return;
    }
    let anywhere = BEHIND.0 + 0.6 + rng.next_f32() * (BEHIND.2 - BEHIND.0 - 1.2);
    let (x, y, doing) = match rng.range_usize(10) {
        0..=3 if lots => (in_view(anywhere), AT_COUNTER, "Taking bids"),
        0..=1 => (anywhere, 8.4 + rng.next_f32(), "Practising going, going, gone"),
        2..=3 => (anywhere, 9.0 + rng.next_f32(), "Holding something up to the light"),
        4 => (32.8, AT_COUNTER, "Counting out what's owed"),
        5 => (46.0, AT_COUNTER, "Chalking up the next lot"),
        6 => (in_view(anywhere), AT_COUNTER, "Polishing his gavel"),
        _ => (in_view(anywhere), AT_COUNTER, "Looking for a raised hand"),
    };
    (u.home_target_x, u.home_target_y, u.home_activity) = (x / ROOM.0, y / ROOM.1, doing);
}

/// Abe calls it out, for the whole town.
fn call(world: &mut World, line: String) {
    if let Some(ai) = world.units.iter().position(|u| keeps_shop(world, u)) {
        let a = &mut world.units[ai];
        (a.home_target_x, a.home_target_y, a.home_activity) = (in_view(a.home_room_x * ROOM.0) / ROOM.0, AT_COUNTER / ROOM.1, CALLING);
        let _ = world.push_chat_message(ai, None, &line);
    }
}

// ── The bidding ─────────────────────────────────────────────────────────────────────────────

fn give_back(house: &mut House, lot: usize, by: &str, price: i64) {
    let l = &house.lots[lot];
    if l.bids > 0 && !l.bidder.is_empty() {
        let note = format!("{by} outbid you on the {} with {price} coins, so your {} came back.", l.what(), l.top);
        house.dues.push(Due { who: l.bidder.clone(), coins: l.top, item: None, note });
    }
}

/// Who of the townspeople will bid on something worth this much while it's up, when, and how high.
fn plans(world: &mut World, worth: i64, seller: &str, now: i64, secs: i64, (least, most): (i64, i64)) -> Vec<Plan> {
    let rng = &mut world.rng;
    let who: Vec<u8> = (0..RESIDENTS.len()).filter(|&i| ![KEEPER, seller].contains(&RESIDENTS[i].name)).map(|i| i as u8).collect();
    let mut all: Vec<Plan> = (0..3 + rng.range_usize(4))
        .map(|k| {
            // (One of them always waits till near the end.)
            let when = if k == 0 { 0.9 + rng.next_f32() * 0.08 } else { 0.04 + rng.next_f32() * 0.86 };
            let of = least + rng.range_usize((most - least + 1) as usize) as i64;
            Plan { at: now + (secs as f64 * when as f64) as i64, who: who[rng.range_usize(who.len())], limit: worth * of / 100 }
        })
        .collect();
    all.sort_by_key(|p| p.at);
    all
}

/// A townsperson's turn to bid, if it's still worth it to them.
fn town_bid(house: &mut House, lot: usize, plan: &Plan) {
    let name = RESIDENTS[plan.who as usize % RESIDENTS.len()].name;
    let l = &house.lots[lot];
    let next = l.next_bid();
    if next > plan.limit || l.bidder_name == name && l.bidder.is_empty() {
        return;
    }
    let from = if l.bids == 0 { l.start } else { l.top };
    let bid = (from + (plan.limit - from) * 3 / 5).clamp(next, plan.limit);
    give_back(house, lot, name, bid);
    let l = &mut house.lots[lot];
    (l.top, l.bidder, l.bidder_name, l.bids) = (bid, String::new(), name.to_string(), l.bids.saturating_add(1));
}

/// Moves everything that's up on to `now`: the townspeople's bids that have come due, and whatever's
/// out of time.
pub fn step(world: &mut World, now: i64) {
    if world.auction.lots.is_empty() && (now < world.auction.restock_at || shop_at(world).is_none()) {
        return;
    }
    let house = &mut world.auction;
    for i in 0..house.lots.len() {
        let until = now.min(house.lots[i].ends - 1);
        let due = house.lots[i].plan.iter().take_while(|p| p.at <= until).count();
        for p in house.lots[i].plan.drain(..due).collect::<Vec<_>>() {
            town_bid(house, i, &p);
        }
    }
    let mut calls = Vec::new();
    while let Some(i) = (0..house.lots.len()).filter(|&i| house.lots[i].ends <= now).min_by_key(|&i| house.lots[i].ends) {
        let l = house.lots.remove(i);
        let what = l.what();
        if l.bids == 0 {
            if !l.seller.is_empty() {
                house.dues.push(Due { who: l.seller, coins: 0, item: Some(l.item), note: format!("Nobody bid on the {what}, so it came back. There's no fee when nothing sells.") });
            }
            continue;
        }
        let (kept, paid) = (fee(l.top), l.top - fee(l.top));
        if !l.seller.is_empty() {
            let note = format!("The {what} sold to {} for {} coins. The house kept its 15% ({kept}), and {paid} came to you.", l.bidder_name, l.top);
            house.dues.push(Due { who: l.seller, coins: paid, item: None, note });
        }
        if !l.bidder.is_empty() {
            house.dues.push(Due { who: l.bidder, coins: 0, item: Some(l.item), note: format!("You won the {what} for {} coins!", l.top) });
        }
        calls.push(format!("Going, going, gone! Sold: the {what}, to {} for {} coins.", l.bidder_name, l.top));
        house.sales.push(Sale { what, price: l.top, seller_name: l.seller_name, buyer_name: l.bidder_name, at: l.ends });
        let extra = house.sales.len().saturating_sub(MAX_SALES);
        house.sales.drain(..extra);
    }
    for line in calls {
        call(world, line);
    }
    if now >= world.auction.restock_at && shop_at(world).is_some() {
        // (Nobody catches up on what they'd have put up while the world was shut.)
        world.auction.restock_at = now + RESTOCK_SECS;
        if world.auction.lots.iter().filter(|l| l.seller.is_empty()).count() < TOWN_LOTS {
            put_up_something(world, now);
        }
    }
}

/// One of the townspeople puts up something of theirs.
fn put_up_something(world: &mut World, now: i64) {
    let r = world.rng.range_usize(100);
    let item = if r < 60 {
        let all = super::curios();
        let c = &all[world.rng.range_usize(all.len())];
        CustomItem { rarity: c.rarity, ..blank(c.name, c.category, c.description, (c.art)(), c.hold_style, 1) }
    } else if r < 80 {
        let i = world.rng.range_usize(gun_shop::STOCK.len());
        let g = &gun_shop::STOCK[i];
        // (Nobody in town parts with the best of it.)
        if g.price > 400 {
            return;
        }
        gun_shop::item(i)
    } else {
        let i = world.rng.range_usize(grocer::STOCK.len());
        let f = &grocer::STOCK[i];
        blank(f.name, "food", &format!("+{} health. {}", f.heals, f.note), grocer::food_art(i).to_string(), "tool", 2 + world.rng.range_usize(5) as u16)
    };
    if world.auction.lots.iter().any(|l| l.item.name == item.name) {
        return;
    }
    let Some(worth) = worth(&item) else { return };
    let sellers: Vec<&str> = RESIDENTS.iter().map(|r| r.name).filter(|n| *n != KEEPER).collect();
    let seller = sellers[world.rng.range_usize(sellers.len())];
    let secs = [20 * 60, 30 * 60, 45 * 60, 60 * 60, 120 * 60][world.rng.range_usize(5)];
    let start = (worth * (35 + world.rng.range_usize(25) as i64) / 100).max(MIN_START);
    // (They go for about what they're worth, so there's no living to be made selling them on.)
    let plan = plans(world, worth, seller, now, secs, (70, 104));
    add(world, item, String::new(), seller.to_string(), start, secs, plan, now);
}

fn blank(name: &str, category: &str, description: &str, art: String, hold: &str, qty: u16) -> CustomItem {
    CustomItem {
        id: 0,
        name: name.to_string(),
        category: category.to_string(),
        description: description.to_string(),
        qty,
        art,
        hold_style: hold.to_string(),
        anim_frames: Vec::new(),
        anim_fps: 0,
        anim_motion: "none".to_string(),
        rarity: crate::world::ItemRarity::Common,
    }
}

#[allow(clippy::too_many_arguments)]
fn add(world: &mut World, item: CustomItem, seller: String, seller_name: String, start: i64, secs: i64, plan: Vec<Plan>, now: i64) -> u32 {
    let house = &mut world.auction;
    house.next_id = house.next_id.wrapping_add(1).max(1);
    let id = house.next_id;
    let lot = Lot { id, item, seller, seller_name, start, top: 0, bidder: String::new(), bidder_name: String::new(), bids: 0, listed: now, ends: now + secs, plan };
    let line = format!("New lot: the {}, from {}. Bidding starts at {} coins, and it's up for {}.", lot.what(), lot.seller_name, start, how_long(secs));
    house.lots.push(lot);
    call(world, line);
    id
}

// ── What people do there ────────────────────────────────────────────────────────────────────

/// Goes to the Auction House if they aren't there already, and up to the rostrum.
pub fn go(world: &mut World, unit_id: u32, now: i64) -> Result<String, String> {
    let text = bar::go_to(world, unit_id, SHOP, now)?;
    let taken: Vec<f32> = world.units.iter().filter(|u| u.id != unit_id && in_shop(world, u)).map(|u| u.home_target_x * ROOM.0).collect();
    if let Some(u) = world.units.iter_mut().find(|u| u.id == unit_id && u.seat.is_none()) {
        let (tx, ty) = (u.home_target_x * ROOM.0, u.home_target_y * ROOM.1);
        if !((IN_FRONT - 0.7..IN_FRONT + 0.7).contains(&ty) && (BEHIND.0..BEHIND.2).contains(&tx)) {
            let x = [38.5, 41.5, 36.0, 44.0, 33.5, 46.5].into_iter().find(|x| !taken.iter().any(|p| (p - x).abs() < 1.6)).unwrap_or(38.5);
            (u.home_target_x, u.home_target_y) = (x / ROOM.0, IN_FRONT / ROOM.1);
            u.home_activity = "Watching the bidding";
        }
    }
    Ok(text)
}

/// Out of the Auction House, to its doorstep.
pub fn leave(world: &mut World, unit_id: u32, now: i64) -> Result<String, String> {
    bar::leave_shop(world, unit_id, SHOP, now)
}

/// How well a thing's name fits what somebody called it: 0 for not at all.
fn fits(name: &str, text: &str) -> usize {
    let one = |w: &str| w.strip_suffix('s').filter(|s| s.len() > 2).unwrap_or(w).to_string();
    let small = ["the", "a", "an", "my", "of", "some", "your", "that", "this", "one", "for", "on", "lot", "auction", "x"];
    let want: Vec<String> = plain(text).split(' ').filter(|w| !small.contains(w) && !w.is_empty() && !w.chars().all(|c| c.is_ascii_digit())).map(one).collect();
    if want.is_empty() {
        return 0;
    }
    if plain(strip_rarity_prefix(name)) == plain(strip_rarity_prefix(text)) {
        return 1000;
    }
    let has: Vec<String> = plain(name).split(' ').map(one).collect();
    // Every word of it that's in the name; and it has to be most of what was said.
    let hits = want.iter().filter(|w| has.contains(w)).count();
    if hits * 2 > want.len() { hits * 10 + usize::from(hits == want.len()) * 5 } else { 0 }
}

fn best<'a>(names: impl Iterator<Item = &'a str>, text: &str) -> Option<usize> {
    let all: Vec<usize> = names.map(|n| fits(n, text)).collect();
    let top = all.iter().copied().max().filter(|&m| m > 0)?;
    all.iter().position(|&f| f == top)
}

/// The thing in somebody's inventory that this means, by its place there.
pub fn carrying(u: &Unit, text: &str) -> Option<usize> {
    if let Ok(id) = text.trim().trim_start_matches('#').parse::<u32>() {
        return u.custom_items.iter().position(|it| it.id == id);
    }
    best(u.custom_items.iter().map(|it| it.name.as_str()), text)
}

/// The lot this means: its number, or what's in it.
pub fn find(world: &World, text: &str, ours: impl Fn(&Lot) -> bool) -> Option<usize> {
    let lots = &world.auction.lots;
    let words = plain(text);
    let number = words.strip_prefix("lot ").unwrap_or(&words).parse::<u32>().ok();
    if let Some(n) = number {
        return lots.iter().position(|l| l.id == n);
    }
    let which: Vec<usize> = (0..lots.len()).filter(|&i| ours(&lots[i])).collect();
    best(which.iter().map(|&i| lots[i].item.name.as_str()), text).map(|k| which[k])
}

/// Puts something of theirs up for auction: `qty` of it (0 for all they have), with the bidding
/// starting at `start`, for `secs` seconds. It's the house's to mind until it sells or comes back.
#[allow(clippy::too_many_arguments)]
pub fn list(world: &mut World, unit_id: u32, who: &str, text: &str, qty: u16, start: i64, secs: i64, now: i64) -> Result<String, String> {
    let ui = bar::awake(world, unit_id, now)?;
    if shop_at(world).is_none() {
        return Err("There's no Auction House in this world.".to_string());
    }
    step(world, now);
    let u = &world.units[ui];
    let name = u.name.clone();
    if text.trim().is_empty() {
        return Err("Say what to put up for auction.".to_string());
    }
    let at = carrying(u, text).ok_or_else(|| format!("{name} doesn't have '{}' in the inventory to auction.", text.trim()))?;
    if !(MIN_START..=MAX_BID).contains(&start) {
        return Err(format!("Bidding has to start at {MIN_START} coins or more."));
    }
    if !(MIN_SECS..=MAX_SECS).contains(&secs) {
        return Err("Something can be up for anything from 1 minute to 7 days.".to_string());
    }
    if world.auction.lots.iter().filter(|l| l.seller == who).count() >= MAX_EACH {
        return Err(format!("{name} has {MAX_EACH} things up already. One of those has to go first."));
    }
    if world.auction.lots.len() >= MAX_LOTS {
        return Err("Abe has no room for any more lots just now.".to_string());
    }
    go(world, unit_id, now)?;
    let u = &mut world.units[ui];
    let has = u.custom_items[at].qty.max(1);
    let qty = if qty == 0 { has } else { qty };
    if qty > has {
        return Err(format!("{name} only has {has} of the {}.", u.custom_items[at].name));
    }
    let mut item = u.custom_items[at].clone();
    item.qty = qty;
    if qty < has {
        u.custom_items[at].qty -= qty;
    } else {
        // (It's put down, or taken off.)
        let id = u.custom_items.remove(at).id;
        if u.held_item_id == Some(id) {
            u.held_item_id = None;
        }
        for w in &mut u.worn {
            if *w == id {
                *w = 0;
            }
        }
    }
    let plan = match worth(&item) {
        Some(w) => plans(world, w, "", now, secs, (55, 108)),
        None => Vec::new(),
    };
    let priced = !plan.is_empty();
    let id = add(world, item, who.to_string(), name.clone(), start, secs, plan, now);
    let what = world.auction.lots.iter().find(|l| l.id == id).map(Lot::what).unwrap_or_default();
    let others = if priced { "" } else { " It's one of a kind, so the townspeople don't know what to bid: it's up to other players." };
    Ok(format!("{name} put the {what} up for auction for {}, starting at {start} coins. When it sells, the house keeps 15% and the rest is {name}'s.{others}", how_long(secs)))
}

/// Bids on a lot with the bidder's `gold`: `amount`, or the least that'll do. The order's cost is
/// what they pay now (all of it back if they're outbid; just the difference if they're topping
/// their own bid).
#[allow(clippy::too_many_arguments)]
pub fn bid(world: &mut World, unit_id: u32, who: &str, text: &str, amount: Option<i64>, gold: i64, now: i64) -> Result<Order, String> {
    let ui = bar::awake(world, unit_id, now)?;
    if shop_at(world).is_none() {
        return Err("There's no Auction House in this world.".to_string());
    }
    step(world, now);
    let name = world.units[ui].name.clone();
    if world.auction.lots.is_empty() {
        return Err("There's nothing up for auction just now.".to_string());
    }
    let at = find(world, text, |l| l.seller != who).or_else(|| find(world, text, |_| true));
    let at = at.or_else(|| (text.trim().is_empty() && world.auction.lots.len() == 1).then_some(0)).ok_or_else(|| match text.trim() {
        "" => "Say which lot to bid on.".to_string(),
        t => format!("There's no '{t}' up for auction. It may have gone already."),
    })?;
    let l = &world.auction.lots[at];
    let (what, next, mine) = (l.what(), l.next_bid(), l.bids > 0 && l.bidder == who);
    if l.seller == who {
        return Err(format!("The {what} is {name}'s own. Nobody can bid on their own lot."));
    }
    if mine && amount.is_none() {
        return Err(format!("{name} has the top bid on the {what} already, at {} coins.", l.top));
    }
    let amount = amount.unwrap_or(next);
    if amount < next {
        return Err(format!("The bidding on the {what} is at {}: the next bid has to be {next} coins or more.", if l.bids == 0 { "its start".to_string() } else { format!("{} coins", l.top) }));
    }
    if amount > MAX_BID {
        return Err("That's more coins than there are.".to_string());
    }
    let cost = amount - if mine { l.top } else { 0 };
    if cost > gold {
        return Err(format!("That takes {cost} coins, and {name} has {gold}."));
    }
    let left = how_long(l.ends - now);
    go(world, unit_id, now)?;
    if !mine {
        give_back(&mut world.auction, at, &name, amount);
    }
    let l = &mut world.auction.lots[at];
    (l.top, l.bidder, l.bidder_name, l.bids) = (amount, who.to_string(), name.clone(), l.bids.saturating_add(1));
    call(world, format!("I have {amount} coins from {name} for the {what}. Do I hear {}?", world.auction.lots[at].next_bid()));
    Ok(Order { cost, text: format!("{name} bid {amount} coins on the {what}. It's the top bid, with {left} to go. If somebody goes higher, the coins come straight back.") })
}

/// Takes something of theirs back down, if nobody's bid on it yet.
pub fn cancel(world: &mut World, unit_id: u32, who: &str, text: &str, now: i64) -> Result<String, String> {
    let ui = bar::awake(world, unit_id, now)?;
    step(world, now);
    let name = world.units[ui].name.clone();
    let mine: Vec<usize> = (0..world.auction.lots.len()).filter(|&i| world.auction.lots[i].seller == who).collect();
    let at = find(world, text, |l| l.seller == who).filter(|i| mine.contains(i)).or_else(|| (text.trim().is_empty() && mine.len() == 1).then(|| mine[0]));
    let at = at.ok_or_else(|| if mine.is_empty() { format!("{name} has nothing up for auction.") } else { "Say which of their lots to take down.".to_string() })?;
    let l = &world.auction.lots[at];
    if l.bids > 0 {
        return Err(format!("Somebody's bid {} on the {}, so it has to run its course now.", l.top, l.what()));
    }
    if !receive(world, ui, world.auction.lots[at].item.clone()) {
        return Err(format!("{name} has no room in the inventory for the {}.", world.auction.lots[at].what()));
    }
    let l = world.auction.lots.remove(at);
    Ok(format!("{name} took the {} back down. It's in the inventory, and there's no fee.", l.what()))
}

/// Puts something in somebody's inventory as it is; `false` if there's no room for it.
pub fn receive(world: &mut World, ui: usize, item: CustomItem) -> bool {
    let id = world.next_custom_id;
    let u = &mut world.units[ui];
    if let Some(has) = u.custom_items.iter_mut().find(|it| it.name.eq_ignore_ascii_case(&item.name) && it.rarity == item.rarity && it.art == item.art) {
        if has.qty + item.qty > MAX_STACK {
            return false;
        }
        has.qty += item.qty;
        return true;
    }
    if u.custom_items.len() >= crate::world::MAX_CUSTOM_ITEMS_PER_UNIT {
        return false;
    }
    u.custom_items.push(CustomItem { id, ..item });
    world.next_custom_id = id.saturating_add(1);
    true
}

/// Whether the house has anything for this person (and could hand it over, if `here` is their unit).
pub fn owes(world: &World, who: &str, here: Option<u32>) -> bool {
    world.auction.dues.iter().any(|d| d.who == who && (d.coins > 0 || !d.note.is_empty() || here.is_some() && d.item.is_some()))
}

/// What came to somebody from the house.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Paid {
    pub coins: i64,
    pub notes: Vec<String>,
}

/// Hands over what's owed to somebody: things go in their inventory, if they're `here` in this world
/// with room for them (the house keeps them until then), and the coins and what to tell them are the
/// caller's to pass on.
pub fn settle(world: &mut World, who: &str, here: Option<u32>) -> Paid {
    let mut paid = Paid::default();
    let ui = here.and_then(|id| world.units.iter().position(|u| u.id == id && u.hp > 0.0));
    for mut d in std::mem::take(&mut world.auction.dues) {
        if d.who != who {
            world.auction.dues.push(d);
            continue;
        }
        paid.coins += std::mem::take(&mut d.coins);
        let mut note = std::mem::take(&mut d.note);
        if let Some(item) = d.item.take() {
            let what = item.name.clone();
            if ui.is_some_and(|ui| receive(world, ui, item.clone())) {
                note = if note.is_empty() { format!("Abe sent over the {what}. It's in your inventory.") } else { format!("{note} It's in your inventory.") };
            } else {
                if !note.is_empty() {
                    note = format!("{note} {}", if ui.is_some() { "Your inventory's full, so Abe's keeping it for you until there's room." } else { "Abe's keeping it for you until you're back in town." });
                }
                world.auction.dues.push(Due { item: Some(item), ..d });
            }
        }
        if !note.is_empty() {
            paid.notes.push(note);
        }
    }
    paid
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::village::residents::{self, RESIDENT_USER_ID};
    use crate::world::{Race, Traits};
    use crate::AgentScheduler;

    const NOW: i64 = 1_700_000_000;

    /// The town with Abe moved in, and two people with things to sell.
    fn town() -> (World, AgentScheduler, u32, [u32; 2]) {
        let mut world = World::generate_for_world_id("norcal-town", 7);
        // (Nothing of the townspeople's, unless it's asked for.)
        world.auction.restock_at = i64::MAX;
        let mut sched = AgentScheduler::new();
        let ai = residents::resident_index(KEEPER).unwrap();
        let home = residents::home_step(&world, ai).unwrap();
        let abe = sched.register_character(&mut world, "abe".into(), RESIDENT_USER_ID.into(), KEEPER.into(), Race::Human, String::new(), Some(home), vec![]).unwrap().unit_id;
        sched.set_routine("abe", residents::routine(ai)).unwrap();
        residents::move_in(&mut world, abe, ai);
        let two = ["Ann", "Bob"].map(|n| {
            let id = sched.register_character(&mut world, n.to_lowercase(), "player-1".into(), n.into(), Race::Human, String::new(), None, vec![]).unwrap().unit_id;
            world.units.iter_mut().find(|u| u.id == id).unwrap().traits = Traits(Traits::IMMORTAL);
            id
        });
        (world, sched, abe, two)
    }

    fn unit(world: &World, id: u32) -> &Unit {
        world.units.iter().find(|u| u.id == id).unwrap()
    }

    fn has(world: &World, id: u32, name: &str) -> u16 {
        unit(world, id).custom_items.iter().filter(|it| item_name_matches(&it.name, name)).map(|it| it.qty).sum()
    }

    fn craft(world: &mut World, id: u32, name: &str) {
        let ui = world.units.iter().position(|u| u.id == id).unwrap();
        world.give_custom_item(ui, name.into(), "tool".into(), "Made by hand".into(), 1, "6x6|#ff0000,#00ff00|1....1/.1..1./..22../..22../.1..1./1....1".into(), "tool".into(), true, vec![], 0, "none".into()).unwrap();
    }

    #[test]
    fn the_fee_is_fifteen_percent_of_every_sale() {
        for (price, kept) in [(2, 1), (10, 2), (20, 3), (100, 15), (101, 16), (1000, 150), (25_000, 3750)] {
            assert_eq!(fee(price), kept, "of {price}");
            assert!(price - fee(price) > 0);
        }
        assert_eq!(how_long(5400), "1 hour 30 minutes");
        assert_eq!(how_long(86_400), "1 day");
    }

    #[test]
    fn a_sale_goes_to_the_highest_bidder_when_the_time_is_up() {
        let (mut world, _, _, [ann, bob]) = town();
        craft(&mut world, ann, "Moon Kite");
        assert_eq!(unit(&world, ann).held_item_id.is_some(), true);
        let text = list(&mut world, ann, "A", "my moon kite", 0, 40, 3600, NOW).unwrap();
        assert!(text.contains("for 1 hour, starting at 40 coins") && text.contains("other players"), "{text}");
        assert_eq!((has(&world, ann, "Moon Kite"), unit(&world, ann).held_item_id), (0, None));
        assert!(in_shop(&world, unit(&world, ann)));
        // Bidding
        assert!(bid(&mut world, ann, "A", "kite", None, 900, NOW).unwrap_err().contains("own lot"));
        assert!(bid(&mut world, bob, "B", "kite", Some(39), 900, NOW).unwrap_err().contains("40 coins or more"));
        assert!(bid(&mut world, bob, "B", "kite", Some(80), 79, NOW).unwrap_err().contains("takes 80 coins"));
        assert_eq!(bid(&mut world, bob, "B", "kite", None, 900, NOW).unwrap().cost, 40);
        assert!(bid(&mut world, bob, "B", "kite", None, 900, NOW).unwrap_err().contains("top bid"));
        assert_eq!(bid(&mut world, bob, "B", "kite", Some(100), 860, NOW).unwrap().cost, 60, "just the difference");
        assert!(world.auction.dues.is_empty());
        assert!(cancel(&mut world, ann, "A", "kite", NOW).unwrap_err().contains("run its course"));
        // Somebody goes higher, and the first gets it all back
        craft(&mut world, bob, "Something Else");
        assert_eq!(bid(&mut world, bob, "C", "kite", Some(200), 860, NOW).unwrap().cost, 200);
        let back = settle(&mut world, "B", None);
        assert_eq!((back.coins, back.notes.len()), (100, 1), "{back:?}");
        // A second before the end it's still up, and then it isn't
        step(&mut world, NOW + 3599);
        assert_eq!(world.auction.lots.len(), 1);
        step(&mut world, NOW + 3600);
        assert!(world.auction.lots.is_empty());
        let paid = settle(&mut world, "A", Some(ann));
        assert_eq!(paid.coins, 170, "200 less 15%: {paid:?}");
        assert!(paid.notes[0].contains("kept its 15% (30)"), "{paid:?}");
        // What's won waits for the winner to be there
        let won = settle(&mut world, "C", None);
        assert!(won.notes[0].contains("until you're back in town"), "{won:?}");
        assert!(!owes(&world, "C", None) && owes(&world, "C", Some(bob)));
        let won = settle(&mut world, "C", Some(bob));
        assert_eq!((won.coins, has(&world, bob, "Moon Kite")), (0, 1), "{won:?}");
        assert!(!owes(&world, "C", Some(bob)) && world.auction.dues.is_empty());
        assert_eq!(world.auction.sales.last().unwrap().price, 200);
    }

    #[test]
    fn what_doesnt_sell_comes_back_with_no_fee() {
        let (mut world, _, _, [ann, _]) = town();
        craft(&mut world, ann, "Moon Kite");
        for (start, secs, why) in [(1, 3600, "2 coins or more"), (40, 59, "1 minute to 7 days"), (40, MAX_SECS + 1, "1 minute to 7 days")] {
            assert!(list(&mut world, ann, "A", "kite", 0, start, secs, NOW).unwrap_err().contains(why));
        }
        assert!(list(&mut world, ann, "A", "submarine", 0, 40, 60, NOW).unwrap_err().contains("doesn't have"));
        list(&mut world, ann, "A", "kite", 0, 40, 60, NOW).unwrap();
        step(&mut world, NOW + 60);
        let back = settle(&mut world, "A", Some(ann));
        assert_eq!((back.coins, has(&world, ann, "Moon Kite")), (0, 1), "{back:?}");
        list(&mut world, ann, "A", "kite", 0, 40, MAX_SECS, NOW + 60).unwrap();
        assert!(cancel(&mut world, ann, "A", "", NOW + 90).unwrap().contains("no fee"));
        assert_eq!((has(&world, ann, "Moon Kite"), world.auction.lots.len()), (1, 0));
    }

    #[test]
    fn some_of_a_stack_can_go_up_and_townspeople_bid_what_its_worth() {
        let (mut world, _, _, [ann, _]) = town();
        let ui = world.units.iter().position(|u| u.id == ann).unwrap();
        grocer::pack(&mut world, ui, 14, 5).unwrap(); // hams, 14 each
        let mut sold = 0;
        let mut took = 0;
        for n in 0..40i64 {
            let at = NOW + n * 10_000;
            list(&mut world, ann, "A", "ham", 2, 10, 1800, at).unwrap();
            assert_eq!(has(&world, ann, "Smoked Ham"), 3);
            step(&mut world, at + 1800);
            let paid = settle(&mut world, "A", Some(ann));
            if paid.coins > 0 {
                sold += 1;
                took += paid.coins;
                assert!(paid.coins <= 28 * 108 / 100 * 85 / 100 + 1, "more than they cost: {paid:?}");
                let ui = world.units.iter().position(|u| u.id == ann).unwrap();
                grocer::pack(&mut world, ui, 14, 2).unwrap();
            }
        }
        assert!(sold >= 38, "only {sold} of 40 sold");
        assert!((15..=24).contains(&(took / sold)), "{} coins on average for 28 coins of ham", took / sold);
    }

    #[test]
    fn townspeople_put_things_up_and_it_all_keeps() {
        let (mut world, mut sched, _, [ann, _]) = town();
        world.auction.restock_at = 0;
        let mut most = 0;
        for i in 0..60 {
            sched.step(&mut world, NOW + i * 120, 600);
            world.tick();
            most = most.max(world.auction.lots.len());
            for l in &world.auction.lots {
                assert!(l.seller.is_empty() && l.start >= MIN_START && l.ends > NOW + i * 120 && worth(&l.item).unwrap() >= l.start);
            }
        }
        assert_eq!(most, TOWN_LOTS);
        assert!(!world.auction.sales.is_empty() && world.auction.dues.is_empty());
        assert!(world.chat_messages.iter().any(|m| m.speaker_name == KEEPER && m.text.starts_with("Going, going, gone!")));
        let l = world.auction.lots[0].clone();
        let now = NOW + 60 * 120;
        let here = shop_at(&world).unwrap();
        world.enter_home(ann, here.0, here.1);
        bid(&mut world, ann, "A", &l.id.to_string(), None, 100_000, now).unwrap();
        // Kept with the world, down to the last coin owed
        world.auction.dues.push(Due { who: "Z".into(), coins: 9, item: Some(l.item.clone()), note: "Hello".into() });
        let back = World::from_snapshot_bytes(&world.to_snapshot_bytes()).unwrap();
        assert_eq!(back.auction, world.auction);
        let mut other = town().0;
        other.set_auction_bytes(&world.auction_bytes()).unwrap();
        assert_eq!(other.auction, world.auction);
        assert!(other.set_auction_bytes(&[1, 2, 3]).is_err());
    }

    #[test]
    fn abe_is_always_behind_the_rostrum() {
        let (mut world, mut sched, abe, [ann, _]) = town();
        let (sx, sy) = shop_at(&world).unwrap();
        let plane = world.interior_plane(sx, sy).unwrap();
        for i in 0..=20 {
            for k in 0..=10 {
                let (x, y) = (BEHIND.0 + (BEHIND.2 - BEHIND.0) * i as f32 / 20.0, BEHIND.1 + (BEHIND.3 - BEHIND.1) * k as f32 / 10.0);
                assert!(plane.is_ground_norm(x / ROOM.0, y / ROOM.1), "{x} {y}");
            }
        }
        go(&mut world, ann, NOW).unwrap();
        let mut been = std::collections::BTreeSet::new();
        for i in 0..6000 {
            sched.step(&mut world, NOW + i / 10, 600);
            world.tick();
            let u = unit(&world, abe);
            assert!(in_shop(&world, u) && behind(u.home_room_x, u.home_room_y), "{} {}", u.home_room_x, u.home_room_y);
            been.insert(u.home_activity);
        }
        assert!(been.len() >= 4, "{been:?}");
        let a = unit(&world, ann);
        assert!((a.home_room_y * ROOM.1 - IN_FRONT).abs() < 1.0, "at {} {}", a.home_room_x * ROOM.0, a.home_room_y * ROOM.1);
    }

    #[test]
    fn nobody_can_make_up_something_with_a_price() {
        let (mut world, _, _, [ann, _]) = town();
        let ui = world.units.iter().position(|u| u.id == ann).unwrap();
        for name in ["Smoked Ham", "Juniper Gin", "Antique Watch", "Legendary Antique Watch"] {
            let made = world.give_custom_item(ui, name.into(), "tool".into(), "Honest".into(), 1, "6x6|#ff0000,#00ff00|1....1/.1..1./..22../..22../.1..1./1....1".into(), "tool".into(), true, vec![], 0, "none".into());
            assert!(made.is_err(), "{name}");
        }
        assert_eq!(tag("a"), tag("a"));
        assert!(tag("a") != tag("b") && !tag("some-id").contains("some"));
    }
}

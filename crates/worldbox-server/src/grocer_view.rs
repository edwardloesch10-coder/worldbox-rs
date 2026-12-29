//! The General Store's groceries as the page and an AI see them: what Gwen sells, what a character
//! is carrying of it, and the things that can be done with it by name. Shared with the game's
//! server-free mode (local.rs), like `shop_view`, which it's the twin of.
#![allow(dead_code)] // (each of the two uses its own share of it)

use serde_json::{json, Value};
use worldbox_core::village::{bar, grocer};
use worldbox_core::{Unit, World};

/// Said when her price list's put up on the screen.
const LIST_LINE: &str = "Here's what Gwen sells. Click something to buy it: it goes in the inventory, to eat whenever you like.";

/// Everything Gwen sells, in the order it's on the price list, with a picture each.
pub fn stock() -> Vec<Value> {
    grocer::STOCK
        .iter()
        .enumerate()
        .map(|(i, f)| {
            json!({ "name": f.name, "kind": f.kind, "price": f.price, "note": f.note, "heals": f.heals, "drunk": f.drunk,
                "icon": super::icons::icon_data_url(grocer::food_art(i)) })
        })
        .collect()
}

/// What a character's carrying from the store, and how much good it'd do them.
pub fn view(world: &World, u: &Unit) -> Value {
    json!({
        "in_town": grocer::shop_at(world).is_some(),
        "in_shop": grocer::in_shop(world, u),
        "carrying": grocer::carried(u).iter().map(|&(i, n)| json!({ "name": grocer::STOCK[i].name, "qty": n, "heals": grocer::STOCK[i].heals, "drunk": grocer::STOCK[i].drunk })).collect::<Vec<_>>(),
        "health": u.hp.max(0.0).round(),
        "full_health": u.max_hp.round(),
    })
}

/// Something to do at the store, or with what was bought there.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Ask {
    /// "go", "leave", "buy" (into the inventory) or "eat" (one from there).
    pub what: String,
    pub item: String,
    pub qty: u16,
}

impl Ask {
    pub fn one(what: &str, item: &str, qty: u16) -> Result<Self, String> {
        match what {
            "buy" if item.trim().is_empty() => Err("Say what to buy.".to_string()),
            "buy" | "eat" => Ok(Ask { what: what.to_string(), item: item.to_string(), qty: qty.max(1) }),
            other => Err(format!("'{}' isn't something to do with groceries.", other)),
        }
    }

    /// Whether it's done at the store, and so in town.
    pub fn needs_shop(&self) -> bool {
        matches!(self.what.as_str(), "go" | "buy")
    }
}

/// Does it, with `gold` coins to spend. Returns what it cost and what happened.
pub fn act(world: &mut World, unit_id: u32, ask: &Ask, gold: i64, now: i64) -> Result<(i64, String), String> {
    match ask.what.as_str() {
        "go" => grocer::go(world, unit_id, now).map(|t| (0, t)),
        "leave" => grocer::leave(world, unit_id, now).map(|t| (0, t)),
        "buy" => grocer::buy(world, unit_id, &ask.item, ask.qty, gold, now).map(|got| (got.cost, got.text)),
        "eat" => {
            let mut text = grocer::eat(world, unit_id, &ask.item, now)?;
            for _ in 1..ask.qty.min(12) {
                match grocer::eat(world, unit_id, &ask.item, now) {
                    Ok(t) => text = t,
                    Err(_) => break,
                }
            }
            Ok((0, text))
        }
        other => Err(format!("'{}' isn't something to do at the General Store.", other)),
    }
}

/// What a line typed to a character wants of the store.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Stock,
    /// What one thing costs (its place in the stock).
    Price(usize),
    Do(Ask),
}

/// How many of something a line asks for, if it says.
pub fn count_in(line: &str) -> Option<u16> {
    const NUMBERS: [&str; 12] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    let words: Vec<&str> = line.split_whitespace().collect();
    words.iter().enumerate().find_map(|(i, w)| {
        let n = w.parse::<u16>().ok().or_else(|| NUMBERS.iter().position(|n| n == w).map(|n| n as u16 + 1));
        n.map(|n| if words.get(i + 1) == Some(&"dozen") { n.saturating_mul(12) } else { n }).or((*w == "couple").then_some(2)).or((*w == "dozen").then_some(12))
    })
}

/// Makes out what a line typed to a character wants of the store ("buy three apples", "eat the
/// pie", "what does Gwen sell?"), if anything. As with the bar, this is how the game itself follows
/// such a line when there's no AI playing the character to do it.
pub fn hear(said: &str) -> Option<Heard> {
    let line = format!(" {} ", bar::plain(said));
    let has = |any: &[&str]| any.iter().any(|w| line.contains(&format!(" {} ", w)));
    if has(&["dont", "do not", "never", "auction", "bid", "menu"]) {
        return None;
    }
    let words = line.split_whitespace().count();
    let shop = has(&["general store", "grocer", "grocers", "grocery store", "mart", "supermarket", "gwen", "gwens"]);
    let named = grocer::named_in(said);
    // (Larry's drinks are Larry's.)
    let thing = grocer::asks_for(said) && (named.is_some() || bar::named_in(said).is_none());
    let to_eat = has(&["something to eat", "anything to eat", "some lunch", "some dinner", "some breakfast", "a bite", "a bite to eat"]);
    let item = || match named {
        Some(i) => grocer::STOCK[i].name.to_string(),
        None if thing => bar::plain(said),
        None => String::new(),
    };
    let ask = |what: &str, item: String| Some(Heard::Do(Ask { what: what.to_string(), item, qty: count_in(&line).unwrap_or(1).max(1) }));

    if has(&["how much", "price of", "cost", "costs", "how many coins"]) {
        if let Some(i) = named {
            return Some(Heard::Price(i));
        }
    }
    let many = has(&["groceries", "food", "snacks", "fruit", "vegetables", "foods"]);
    let yours = has(&["your", "youre", "carrying", "inventory", "pack", "you have", "you got"]);
    if (shop || many) && !yours
        && (has(&["price", "prices", "price list", "price board", "stock", "for sale", "list", "browse", "how much"])
            || has(&["show me", "let me see", "look at"]) && words <= 9
            || has(&["what", "whats", "which"]) && (many || has(&["sell", "have", "selling", "sells", "has", "got"])))
    {
        return Some(Heard::Stock);
    }
    if words > 14 || has(&["what", "whats", "who", "why", "where", "how", "sell", "get to"]) {
        return None;
    }
    let buys = has(&["buy", "purchase", "order", "get", "grab", "fetch", "pick up", "want", "id like", "sell me"]);
    let drunk = named.is_some_and(|i| grocer::STOCK[i].drunk) && has(&["drink", "sip"]);
    let eats = has(&["eat", "munch", "munch on", "nibble", "snack on", "try", "taste", "finish"]) || drunk || has(&["have"]) && (thing || to_eat);
    if (thing || to_eat) && buys && !(eats && yours) {
        let item = if thing { item() } else { "food".to_string() };
        return ask("buy", item);
    }
    if eats && (thing || to_eat || drunk || has(&["eat it", "eat that", "eat one", "eat something", "eat up", "eat another", "eat more"]) || line.trim() == "eat") {
        return ask("eat", item());
    }
    if named.is_some() && words <= 4 && (has(&["please"]) || count_in(&line).is_some()) {
        return ask("buy", item());
    }
    if has(&["leave the general store", "leave the store", "leave the grocery store", "leave the mart", "out of the store"]) {
        return ask("leave", String::new());
    }
    if words <= 9 && (shop && has(&["go", "go to", "visit", "head to", "walk to", "see", "back to", "over to"]) || has(&["go shopping", "go grocery shopping", "do the shopping", "do some shopping"])) {
        return ask("go", String::new());
    }
    None
}

/// Does what a line asks of the store, if it's about the store at all: what it cost and what came
/// of it.
pub fn answer(world: &mut World, unit_id: u32, said: &str, gold: i64, now: i64) -> Option<(i64, String)> {
    let heard = hear(said)?;
    world.units.iter().find(|u| u.id == unit_id)?;
    Some(match heard {
        Heard::Stock => (0, LIST_LINE.to_string()),
        Heard::Price(i) => {
            let f = &grocer::STOCK[i];
            (0, format!("Gwen wants {} coin{} for the {}. It puts back {} health.", f.price, if f.price == 1 { "" } else { "s" }, f.name, f.heals))
        }
        Heard::Do(ask) => act(world, unit_id, &ask, gold, now).unwrap_or_else(|why| (0, why)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_words_are_understood() {
        let on = |what: &str, item: &str, qty: u16| Some(Heard::Do(Ask { what: what.into(), item: item.into(), qty }));
        for (said, want) in [
            ("buy an apple", on("buy", "Orchard Apple", 1)),
            ("Go to the store and buy three apples", on("buy", "Orchard Apple", 3)),
            ("get me 2 loaves of sourdough bread", on("buy", "Sourdough Loaf", 2)),
            ("buy a dozen eggs", on("buy", "Boiled Eggs", 12)),
            ("pick up some milk", on("buy", "Bottle of Milk", 1)),
            ("get something to eat", on("buy", "food", 1)),
            ("buy some fruit", on("buy", "buy some fruit", 1)),
            ("buy some groceries", on("buy", "buy some groceries", 1)),
            ("two croissants please", on("buy", "Butter Croissant", 2)),
            ("eat the pie", on("eat", "Blackberry Pie", 1)),
            ("have a doughnut", on("eat", "Pink Doughnut", 1)),
            ("eat your sandwich", on("eat", "Crab Sandwich", 1)),
            ("drink the lemonade", on("eat", "Fresh Lemonade", 1)),
            ("eat something", on("eat", "", 1)),
            ("have a snack", on("eat", "have a snack", 1)),
            ("what does Gwen sell?", Some(Heard::Stock)),
            ("show me the groceries", Some(Heard::Stock)),
            ("what food is there?", Some(Heard::Stock)),
            ("what's for sale at the general store", Some(Heard::Stock)),
            ("how much is the ham?", Some(Heard::Price(14))),
            ("go to the mart", on("go", "", 1)),
            ("go see Gwen", on("go", "", 1)),
            ("go grocery shopping", on("go", "", 1)),
        ] {
            assert_eq!(hear(said), want, "{}", said);
        }
        for said in [
            "have a beer", "buy a stout", "show me the menu", "buy a shotgun", "go to the bank", "walk to the coffee shop", "say hi to Gwen", "how are you?", "go to the quarry", "don't eat that",
            "get some wood", "buy a car", "put 50 coins in the bank", "get your rifle out", "have a seat", "go to Hop Fields", "auction the pie for an hour", "how are you doing", "get to the orchard",
        ] {
            assert_eq!(hear(said), None, "{}", said);
        }
        assert!(stock().iter().all(|c| c["icon"].as_str().unwrap().starts_with("data:image/png;base64,")));
    }
}

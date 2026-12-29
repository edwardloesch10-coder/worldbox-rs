//! The Loggers Bar and the town's shops as they're drawn: the counter goes over whoever's behind it,
//! so Larry, Harry, Bill, Dave, Gwen and Abe stand behind theirs and not on them, and the menu or board
//! on it can be opened by clicking or tapping it, as can the casinos' machines and tables. Also how
//! a drink goes down: a sip at a time until the glass is empty, and then it's gone.

use bevy::prelude::*;
use worldbox_core::village::{auction, bank, bar, car_lot, casino, grocer, gun_shop};
use worldbox_core::{Unit, World};

use crate::buildings::{active_expanded_home, INTERIOR_ROOM_H, INTERIOR_ROOM_W};
use crate::SandboxRes;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
export function wb_open_bar_menu() {
  if (typeof window !== 'undefined' && typeof window.__wbOpenBarMenu === 'function') window.__wbOpenBarMenu();
}
export function wb_open_gun_shop() {
  if (typeof window !== 'undefined' && typeof window.__wbOpenGunShop === 'function') window.__wbOpenGunShop();
}
export function wb_open_bank() {
  if (typeof window !== 'undefined' && typeof window.__wbOpenBank === 'function') window.__wbOpenBank();
}
export function wb_open_cars() {
  if (typeof window !== 'undefined' && typeof window.__wbOpenCars === 'function') window.__wbOpenCars();
}
export function wb_open_grocer() {
  if (typeof window !== 'undefined' && typeof window.__wbOpenGrocer === 'function') window.__wbOpenGrocer();
}
export function wb_open_auction() {
  if (typeof window !== 'undefined' && typeof window.__wbOpenAuction === 'function') window.__wbOpenAuction();
}
export function wb_open_casino(game) {
  if (typeof window !== 'undefined' && typeof window.__wbOpenCasino === 'function') window.__wbOpenCasino(game);
}
"#)]
extern "C" {
    /// Has the page show Larry's menu.
    pub fn wb_open_bar_menu();
    /// And Harry's price board.
    pub fn wb_open_gun_shop();
    /// And the bank's board.
    pub fn wb_open_bank();
    /// And Dave's price board.
    pub fn wb_open_cars();
    /// And Gwen's price list.
    pub fn wb_open_grocer();
    /// And what's up at the Auction House.
    pub fn wb_open_auction();
    /// And the casinos' board, at a game (by its key; "" for the cage).
    pub fn wb_open_casino(game: &str);
}
#[cfg(not(target_arch = "wasm32"))]
pub fn wb_open_bar_menu() {}
#[cfg(not(target_arch = "wasm32"))]
pub fn wb_open_gun_shop() {}
#[cfg(not(target_arch = "wasm32"))]
pub fn wb_open_bank() {}
#[cfg(not(target_arch = "wasm32"))]
pub fn wb_open_cars() {}
#[cfg(not(target_arch = "wasm32"))]
pub fn wb_open_grocer() {}
#[cfg(not(target_arch = "wasm32"))]
pub fn wb_open_auction() {}
#[cfg(not(target_arch = "wasm32"))]
pub fn wb_open_casino(_game: &str) {}

/// In front of those behind the counter, and behind those in front of it (who are at 21 and up).
const COUNTER_Z: f32 = 20.95;
/// How far back to draw those behind it.
pub const BEHIND: f32 = -0.5;

/// The counters, once they've been put up: the bar's, the gun shop's, the bank's, the car dealer's, the grocer's and the auctioneer's.
#[derive(Resource, Default)]
pub struct Counters([Option<Entity>; 6]);

/// Whether it's the bar that's open, with this building's room filling the window.
pub fn bar_is_open(sandbox: &SandboxRes) -> bool {
    active_expanded_home(sandbox).is_some_and(|home| bar::bar_at(&sandbox.world) == Some(home))
}

/// The same of the gun shop.
pub fn shop_is_open(sandbox: &SandboxRes) -> bool {
    active_expanded_home(sandbox).is_some_and(|home| gun_shop::shop_at(&sandbox.world) == Some(home))
}

/// And of the bank.
pub fn bank_is_open(sandbox: &SandboxRes) -> bool {
    active_expanded_home(sandbox).is_some_and(|home| bank::bank_at(&sandbox.world) == Some(home))
}

/// And of the Car Dealership.
pub fn cars_are_open(sandbox: &SandboxRes) -> bool {
    active_expanded_home(sandbox).is_some_and(|home| car_lot::shop_at(&sandbox.world) == Some(home))
}

/// And of the General Store.
pub fn grocer_is_open(sandbox: &SandboxRes) -> bool {
    active_expanded_home(sandbox).is_some_and(|home| grocer::shop_at(&sandbox.world) == Some(home))
}

/// And of the Auction House.
pub fn auction_is_open(sandbox: &SandboxRes) -> bool {
    active_expanded_home(sandbox).is_some_and(|home| auction::shop_at(&sandbox.world) == Some(home))
}

/// What there is to play at this spot in the casino that's open: a game's key, or "" for the cage.
pub fn casino_game_at(sandbox: &SandboxRes, room_x: f32, room_y: f32) -> Option<&'static str> {
    let (hx, hy) = active_expanded_home(sandbox)?;
    let house = sandbox.world.custom_structures.iter().find(|c| (c.x, c.y) == (hx, hy))?;
    casino::game_at(&house.name, room_x, room_y).map(|g| g.map_or("", |g| g.key()))
}

/// Whether somebody this far down the room they're in is behind a shop's counter.
pub fn is_behind_counter(world: &World, u: &Unit, room_y: f32) -> bool {
    (room_y < bar::COUNTER_BACK && bar::in_bar(world, u))
        || (room_y < gun_shop::COUNTER_BACK && gun_shop::in_shop(world, u))
        || (room_y < bank::COUNTER_BACK && bank::in_bank(world, u))
        || (car_lot::behind(u.home_room_x, room_y) && car_lot::in_shop(world, u))
        || (grocer::behind(u.home_room_x, room_y) && grocer::in_shop(world, u))
        || (auction::behind(u.home_room_x, room_y) && auction::in_shop(world, u))
}

/// Where to look to see the counter, if they're in a shop with one (or their table, in a casino).
pub fn counter_in_view(world: &World, u: &Unit) -> Option<(f32, f32)> {
    if bar::in_bar(world, u) {
        Some(bar::COUNTER)
    } else if bank::in_bank(world, u) {
        Some(bank::COUNTER)
    } else if gun_shop::in_shop(world, u) {
        Some(gun_shop::COUNTER)
    } else if car_lot::in_shop(world, u) {
        Some(car_lot::COUNTER)
    } else if grocer::in_shop(world, u) {
        Some(grocer::COUNTER)
    } else if auction::in_shop(world, u) {
        Some(auction::COUNTER)
    } else {
        casino::in_view(world, u)
    }
}

/// Puts the front of a counter up while its room is open.
pub fn sync_counters(
    mut commands: Commands,
    sandbox: Res<SandboxRes>,
    mut images: ResMut<Assets<Image>>,
    mut counters: ResMut<Counters>,
    mut vis: Query<&mut Visibility>,
) {
    let shops = [
        (bar_is_open(&sandbox), worldbox_core::bar_front as fn() -> _),
        (shop_is_open(&sandbox), worldbox_core::gun_front as fn() -> _),
        (bank_is_open(&sandbox), worldbox_core::bank_front as fn() -> _),
        (cars_are_open(&sandbox), worldbox_core::car_front as fn() -> _),
        (grocer_is_open(&sandbox), worldbox_core::grocer_front as fn() -> _),
        (auction_is_open(&sandbox), worldbox_core::auction_front as fn() -> _),
    ];
    for (slot, (open, front)) in counters.0.iter_mut().zip(shops) { match *slot {
        None if open => {
            let ((x, y), (w, h), px) = front();
            // World units to a pixel of the room's picture
            let k = Vec2::new(INTERIOR_ROOM_W / worldbox_core::INTERIOR_W as f32, INTERIOR_ROOM_H / worldbox_core::INTERIOR_H as f32);
            let size = Vec2::new(w as f32, h as f32) * k;
            let corner = Vec2::new(x as f32 * k.x - INTERIOR_ROOM_W / 2.0, INTERIOR_ROOM_H / 2.0 - y as f32 * k.y);
            let e = commands
                .spawn((
                    Sprite { image: crate::sprites::make_rgba_image(&mut images, w, h, px), custom_size: Some(size), ..default() },
                    Transform::from_xyz(corner.x + size.x / 2.0, corner.y - size.y / 2.0, COUNTER_Z),
                ))
                .id();
            *slot = Some(e);
        }
        Some(e) => {
            if let Ok(mut v) = vis.get_mut(e) {
                v.set_if_neq(if open { Visibility::Visible } else { Visibility::Hidden });
            }
        }
        None => {}
    } }
}

/// How long each sip takes, how long the empty glass is held, and how long it takes to go.
const SIP_SECS: f32 = 2.0;
const EMPTY_SECS: f32 = 1.6;
const GOING_SECS: f32 = 0.35;

/// A drink in somebody's hand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sip {
    /// How much is left in it ([`bar::FULL`] to 0).
    pub left: usize,
    /// How near their mouth it is, from 0 (held) to 1.
    pub lift: f32,
    /// It fades away at the end, from 1 to 0.
    pub here: f32,
}

/// What the glass is doing `t` seconds after they got it; `None` once it's gone.
pub fn sip_at(t: f32) -> Option<Sip> {
    let drinking = SIP_SECS * bar::FULL as f32;
    if t < drinking {
        let (n, p) = ((t / SIP_SECS) as usize, (t / SIP_SECS).fract());
        // Held for a bit, up to the mouth, and down again
        let lift = (((p - 0.3) / 0.6).clamp(0.0, 1.0) * std::f32::consts::PI).sin();
        return Some(Sip { left: bar::FULL - n - (p > 0.6) as usize, lift: lift.max(0.0), here: 1.0 });
    }
    let after = t - drinking - EMPTY_SECS;
    (after < GOING_SECS).then(|| Sip { left: 0, lift: 0.0, here: 1.0 - (after / GOING_SECS).clamp(0.0, 1.0) })
}

/// What's been seen of somebody's drinking, to know when they've been given another.
#[derive(Debug, Default, Clone, Copy)]
pub struct Drinking {
    /// How many they'd had when last looked at (`None` before the first look).
    had: Option<u8>,
    /// When the glass in their hand reached it.
    since: Option<f32>,
}

impl Drinking {
    /// Looks at them again at `now` (seconds). `settled`: they're where they'll drink it, not still
    /// on the way to their stool. Gives the glass in their hand, if there's one.
    pub fn look(&mut self, drinks: u8, out: bool, settled: bool, now: f32) -> Option<Sip> {
        if self.had.is_some_and(|had| drinks > had) {
            self.since = Some(now);
        }
        self.had = Some(drinks);
        if out {
            self.since = None;
        }
        let since = self.since?;
        if !settled {
            self.since = Some(now);
            return None;
        }
        let sip = sip_at(now - since);
        if sip.is_none() {
            self.since = None;
        }
        sip
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glass_is_drunk_and_then_gone() {
        let mut d = Drinking::default();
        assert_eq!(d.look(2, false, true, 0.0), None, "drunk before anybody was looking");
        // Another one, but they're still walking to the stool
        assert_eq!(d.look(3, false, false, 1.0), None);
        assert_eq!(d.look(3, false, false, 4.0), None);
        let seen: Vec<Option<Sip>> = (0..240).map(|i| d.look(3, false, true, 4.0 + i as f32 * 0.05)).collect();
        assert_eq!(seen[0].unwrap().left, bar::FULL);
        let left: Vec<usize> = seen.iter().flatten().map(|s| s.left).collect();
        assert!(left.windows(2).all(|p| p[0] == p[1] || p[0] == p[1] + 1), "a sip at a time");
        assert_eq!(left.last(), Some(&0));
        assert!(seen.iter().flatten().any(|s| s.lift > 0.95));
        assert_eq!(seen[239], None, "the empty's gone");
        assert_eq!(d.look(2, false, true, 20.0), None, "one wearing off isn't another drink");
        assert!(d.look(3, false, true, 21.0).is_some());
        assert_eq!(d.look(4, true, true, 21.1), None, "not lying on the floor");
        assert_eq!(d.look(0, false, true, 22.0), None);
    }
}

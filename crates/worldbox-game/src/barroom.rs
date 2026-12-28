//! The Loggers Bar as it's drawn: the counter goes over whoever's behind it, so Larry stands
//! behind his bar and not on it, and the menu on it can be opened by clicking or tapping it. Also
//! how a drink goes down: a sip at a time until the glass is empty, and then it's gone.

use bevy::prelude::*;
use worldbox_core::village::bar;

use crate::buildings::{active_expanded_home, INTERIOR_ROOM_H, INTERIOR_ROOM_W};
use crate::SandboxRes;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
export function wb_open_bar_menu() {
  if (typeof window !== 'undefined' && typeof window.__wbOpenBarMenu === 'function') window.__wbOpenBarMenu();
}
"#)]
extern "C" {
    /// Has the page show Larry's menu.
    pub fn wb_open_bar_menu();
}
#[cfg(not(target_arch = "wasm32"))]
pub fn wb_open_bar_menu() {}

/// In front of those behind the counter, and behind those in front of it (who are at 21 and up).
const COUNTER_Z: f32 = 20.95;
/// How far back to draw those behind it.
pub const BEHIND: f32 = -0.5;

#[derive(Resource, Default)]
pub struct BarRoom(Option<Entity>);

/// Whether it's the bar that's open, with this building's room filling the window.
pub fn bar_is_open(sandbox: &SandboxRes) -> bool {
    active_expanded_home(sandbox).is_some_and(|home| bar::bar_at(&sandbox.world) == Some(home))
}

/// Puts the front of the counter up while the bar is open.
pub fn sync_barroom(
    mut commands: Commands,
    sandbox: Res<SandboxRes>,
    mut images: ResMut<Assets<Image>>,
    mut room: ResMut<BarRoom>,
    mut vis: Query<&mut Visibility>,
) {
    let open = bar_is_open(&sandbox);
    match room.0 {
        None if open => {
            let ((x, y), (w, h), px) = worldbox_core::bar_front();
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
            room.0 = Some(e);
        }
        Some(e) => {
            if let Ok(mut v) = vis.get_mut(e) {
                v.set_if_neq(if open { Visibility::Visible } else { Visibility::Hidden });
            }
        }
        None => {}
    }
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

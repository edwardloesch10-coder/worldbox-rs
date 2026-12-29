//! What's up at the Auction House, each on its own stand with what's bid on it, while the room's open.

use bevy::prelude::*;
use worldbox_core::village::auction::STANDS;

use crate::buildings::{INTERIOR_ROOM_H, INTERIOR_ROOM_W};
use crate::sprites::make_rgba_image;
use crate::SandboxRes;

/// How big a thing's shown, in pixels of the room's picture, and how far down the stand's top it sits.
const SIZE: f32 = 30.0;
const SITS: f32 = 5.0;

#[derive(Resource, Default)]
pub struct Lots {
    /// What's on the stands (the lot, and what's to be paid for it so far), and what of it is drawn.
    shown: Vec<(u32, i64)>,
    drawn: Vec<Entity>,
}

pub fn sync_lots(mut commands: Commands, sandbox: Res<SandboxRes>, mut images: ResMut<Assets<Image>>, mut lots: ResMut<Lots>) {
    let up: Vec<_> = if crate::barroom::auction_is_open(&sandbox) { sandbox.world.auction.lots.iter().take(STANDS.len()).collect() } else { Vec::new() };
    let now: Vec<(u32, i64)> = up.iter().map(|l| (l.id, l.top.max(l.start))).collect();
    if now == lots.shown {
        return;
    }
    for e in lots.drawn.drain(..) {
        commands.entity(e).despawn_recursive();
    }
    let k = INTERIOR_ROOM_W / worldbox_core::INTERIOR_W as f32;
    for (lot, (x, y)) in up.iter().zip(STANDS) {
        let Ok(p) = worldbox_core::parse_pixel_art(&lot.item.art, worldbox_core::MAX_STRUCT_ART_DIM) else { continue };
        let scale = SIZE / p.width.max(p.height).max(1) as f32 * k;
        let size = Vec2::new(p.width as f32, p.height as f32) * scale;
        let at = Vec2::new(x * 16.0 * k - INTERIOR_ROOM_W / 2.0, INTERIOR_ROOM_H / 2.0 - (y * 16.0 + SITS) * k + size.y / 2.0);
        let image = make_rgba_image(&mut images, p.width, p.height, p.pixels);
        let shown = commands
            .spawn((Sprite { image, custom_size: Some(size), ..default() }, Transform::from_xyz(at.x, at.y, 20.6 + y * 0.004)))
            .with_children(|c| crate::cars::label(c, &format!("{} coins", lot.top.max(lot.start)), -size.y / 2.0 - 17.0 * k))
            .id();
        lots.drawn.push(shown);
    }
    lots.shown = now;
}

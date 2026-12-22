//! Full-screen inside view of a building: clicking a building opens its inside and the camera
//! fits it to the screen beside the World Chat, over a dark backdrop that hides the town. A bar
//! along the top names the building and who is in it, with a Close button (Esc works too).

use bevy::prelude::*;

use crate::ui::{spawn_chat_btn, ChatPanel, UiAction};
use crate::SandboxRes;

/// Space kept free around the room, in logical pixels.
pub const ROOM_MARGIN_TOP: f32 = 64.0;
pub const ROOM_MARGIN: f32 = 16.0;

#[derive(Component)]
pub struct RoomBackdrop;

#[derive(Component)]
pub struct RoomTitleBar;

#[derive(Component)]
pub struct RoomTitleText;

#[derive(Component)]
pub struct RoomWhoText;

pub fn setup_room_view(mut commands: Commands) {
    commands.spawn((
        RoomBackdrop,
        Sprite {
            color: Color::srgb(0.055, 0.050, 0.047),
            custom_size: Some(Vec2::splat(6000.0)),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, 2.52),
        Visibility::Hidden,
    ));

    commands
        .spawn((
            RoomTitleBar,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                left: Val::Px(ROOM_MARGIN),
                // Kept clear of the page's own buttons in the top right corner
                right: Val::Px(440.0),
                height: Val::Px(42.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(12.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.105, 0.110, 0.122, 0.97)),
            BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.10)),
            BorderRadius::all(Val::Px(8.0)),
            GlobalZIndex(20),
        ))
        .with_children(|bar| {
            bar.spawn((
                RoomTitleText,
                Text::new(""),
                TextFont {
                    font_size: 17.0,
                    ..default()
                },
                TextColor(Color::srgb(0.99, 0.90, 0.65)),
            ));
            bar.spawn((
                RoomWhoText,
                Text::new(""),
                TextFont {
                    font_size: 12.0,
                    ..default()
                },
                TextColor(Color::srgb(0.75, 0.77, 0.80)),
                Node {
                    flex_grow: 1.0,
                    ..default()
                },
            ));
            spawn_chat_btn(bar, "Close  (Esc)", UiAction::CloseHomeCutaway);
        });
}

/// How much of the screen's left the World Chat covers, so the room is fitted beside it.
pub fn measure_room_view_space(
    mut sandbox: ResMut<SandboxRes>,
    panel_q: Query<(&ComputedNode, &GlobalTransform, &InheritedVisibility), With<ChatPanel>>,
) {
    let mut left = ROOM_MARGIN;
    for (node, gt, vis) in panel_q.iter() {
        if !vis.get() {
            continue;
        }
        let inv = node.inverse_scale_factor();
        let size = node.size() * inv;
        if size.x <= 1.0 || size.y <= 1.0 {
            continue;
        }
        let right = gt.translation().x * inv + size.x * 0.5;
        // Only a full panel takes room; a folded-down title bar is passed over
        if size.y > 80.0 {
            left = left.max(right + ROOM_MARGIN);
        }
    }
    if (sandbox.room_view_left_px - left).abs() > 0.5 {
        sandbox.room_view_left_px = left;
    }
}

pub fn sync_room_view(
    sandbox: Res<SandboxRes>,
    mut backdrop_q: Query<(&mut Transform, &mut Visibility), With<RoomBackdrop>>,
    mut bar_q: Query<&mut Node, With<RoomTitleBar>>,
    mut title_q: Query<&mut Text, (With<RoomTitleText>, Without<RoomWhoText>)>,
    mut who_q: Query<&mut Text, (With<RoomWhoText>, Without<RoomTitleText>)>,
) {
    let world = &sandbox.world;
    let room = sandbox
        .selected_home
        .and_then(|(hx, hy)| crate::buildings::room_world_bounds(world, hx, hy).map(|b| ((hx, hy), b)));

    for (mut tf, mut vis) in backdrop_q.iter_mut() {
        let want = if room.is_some() { Visibility::Visible } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
        if let Some((_, (center, _))) = room {
            tf.translation.x = center.x;
            tf.translation.y = center.y;
        }
    }

    for mut node in bar_q.iter_mut() {
        let display = if room.is_some() { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        let left = Val::Px(sandbox.room_view_left_px);
        if node.left != left {
            node.left = left;
        }
    }

    let Some(((hx, hy), _)) = room else {
        return;
    };
    let name = world
        .custom_house_at(hx, hy)
        .map(|cs| cs.name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| world.buildings[hy * worldbox_core::WORLD_W + hx].name().to_string());
    let people: Vec<String> = world
        .units
        .iter()
        .filter(|u| u.inside_home == Some((hx, hy)))
        .map(|u| u.name.clone())
        .collect();
    let who = match people.len() {
        0 => "Nobody inside right now".to_string(),
        1 => format!("{} is here", people[0]),
        2 => format!("{} and {} are here", people[0], people[1]),
        _ => format!(
            "{} and {} are here",
            people[..people.len() - 1].join(", "),
            people[people.len() - 1]
        ),
    };
    for mut t in title_q.iter_mut() {
        if t.0 != name {
            t.0 = name.clone();
        }
    }
    for mut t in who_q.iter_mut() {
        if t.0 != who {
            t.0 = who.clone();
        }
    }
}

/// Name tags are sized for the town map; zoomed right into a room they would cover it, so there
/// they shrink to an ordinary reading size just above each person's head.
pub fn size_name_tags(
    sandbox: Res<SandboxRes>,
    mut tags: Query<(&crate::sprites::UnitNameTag, &mut Transform)>,
) {
    let f = if sandbox.selected_home.is_some() && sandbox.room_saved_cam.is_some() {
        (sandbox.zoom_scale * 3.0).clamp(0.15, 1.0)
    } else {
        1.0
    };
    for (tag, mut tf) in tags.iter_mut() {
        let (y, scale) = if f >= 1.0 {
            if tag.text { (12.7, 0.45) } else { (12.5, 1.0) }
        } else {
            let pill_y = 8.0 + 4.75 * f;
            if tag.text { (pill_y + 0.2 * f, 0.45 * f) } else { (pill_y, f) }
        };
        if (tf.translation.y - y).abs() > 0.001 || (tf.scale.x - scale).abs() > 0.001 {
            tf.translation.y = y;
            tf.scale = Vec3::new(scale, scale, 1.0);
        }
    }
}

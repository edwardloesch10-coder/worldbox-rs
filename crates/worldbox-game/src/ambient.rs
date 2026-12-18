use std::collections::{HashMap, HashSet};

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use worldbox_core::WORLD_H;

use crate::buildings::{
    active_expanded_home, custom_structure_world_bounds, is_home_open, TreeSway,
};
use crate::render::{WORLD_SPRITE_H, WORLD_SPRITE_W};
use crate::sprites::UnitVisualPool;
use crate::SandboxRes;

#[derive(Resource)]
pub struct AmbientSpriteBank {
    pub bird_frames: [Handle<Image>; 2],
    pub butterfly_frames: [[Handle<Image>; 2]; 3],
    pub smoke_puff: Handle<Image>,
    pub water_drop: Handle<Image>,
    pub warm_glow: Handle<Image>,
    pub neon_glow: Handle<Image>,
    pub flag_frames: [Handle<Image>; 2],
    pub pennant_colors: [Handle<Image>; 3],
}

#[derive(Component)]
pub struct CloudShadow {
    pub vx: f32,
    pub vy: f32,
    pub base_alpha: f32,
    pub phase: f32,
}

#[derive(Component)]
pub struct AmbientBird {
    pub center: Vec2,
    pub rx: f32,
    pub ry: f32,
    pub speed: f32,
    pub phase: f32,
    pub shadow_entity: Entity,
}

#[derive(Component)]
pub struct BirdShadow;

#[derive(Component)]
pub struct AmbientButterfly {
    pub anchor_offset: Vec2,
    pub color_idx: usize,
    pub speed: f32,
    pub phase: f32,
    pub radius: f32,
}

#[derive(Component)]
pub struct DustPuff {
    pub age: f32,
    pub max_age: f32,
    pub vx: f32,
    pub vy: f32,
}

#[derive(Resource, Default)]
pub struct DustTracker {
    pub pool: Vec<Entity>,
    pub cursor: usize,
    pub unit_step_timers: HashMap<u32, f32>,
}

#[derive(Clone, Copy)]
enum BuildingFxKind {
    ChimneySmoke { off_x: f32, off_y: f32, idx: u8 },
    WarmGlow { off_x: f32, off_y: f32, base_w: f32, base_h: f32, phase: f32 },
    NeonGlow { off_x: f32, off_y: f32, base_w: f32, base_h: f32 },
    FountainDrop { off_x: f32, off_y: f32, idx: u8 },
    FlagWave { off_x: f32, off_y: f32 },
    Pennant { off_x: f32, off_y: f32, idx: u8 },
}

struct BuildingFxEntry {
    entity: Entity,
    kind: BuildingFxKind,
}

#[derive(Resource, Default)]
pub struct BuildingAmbiencePool {
    /// structure_id -> list of animated child effect entities
    map: HashMap<u32, Vec<BuildingFxEntry>>,
}

fn make_rgba_image(
    images: &mut Assets<Image>,
    w: usize,
    h: usize,
    pixels: Vec<[u8; 4]>,
    linear: bool,
) -> Handle<Image> {
    let mut raw = Vec::with_capacity(w * h * 4);
    for p in pixels {
        raw.extend_from_slice(&p);
    }
    let mut img = Image::new(
        Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        raw,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = if linear {
        ImageSampler::linear()
    } else {
        ImageSampler::nearest()
    };
    images.add(img)
}

fn build_cloud_shadow_tex(images: &mut Assets<Image>, variant: usize) -> Handle<Image> {
    let (w, h) = (72usize, 40usize);
    let mut px = vec![[0u8; 4]; w * h];
    let lobes: &[(f32, f32, f32, f32)] = match variant % 3 {
        0 => &[
            (24.0, 21.0, 17.0, 11.0),
            (38.0, 18.0, 20.0, 13.0),
            (51.0, 22.0, 15.0, 10.0),
            (34.0, 25.0, 19.0, 9.0),
        ],
        1 => &[
            (20.0, 22.0, 15.0, 10.0),
            (34.0, 16.0, 18.0, 12.0),
            (48.0, 20.0, 17.0, 11.0),
            (56.0, 24.0, 11.0, 8.0),
        ],
        _ => &[
            (26.0, 19.0, 18.0, 12.0),
            (42.0, 21.0, 21.0, 12.0),
            (32.0, 25.0, 16.0, 9.0),
        ],
    };
    for y in 0..h {
        for x in 0..w {
            let mut strength = 0.0f32;
            for &(cx, cy, rx, ry) in lobes {
                let dx = (x as f32 - cx) / rx;
                let dy = (y as f32 - cy) / ry;
                let d2 = dx * dx + dy * dy;
                if d2 < 1.0 {
                    let s = (1.0 - d2) * (1.0 - d2);
                    strength = strength.max(s);
                }
            }
            if strength > 0.01 {
                let a = (strength * 34.0).clamp(0.0, 34.0) as u8;
                px[y * w + x] = [16, 26, 44, a];
            }
        }
    }
    make_rgba_image(images, w, h, px, true)
}

fn build_bird_frames(images: &mut Assets<Image>) -> [Handle<Image>; 2] {
    let (w, h) = (9usize, 5usize);
    let dark = [38, 44, 54, 245];
    let wing = [66, 76, 90, 240];
    let belly = [218, 214, 202, 235];

    let mut f0 = vec![[0u8; 4]; w * h];
    // Wings up
    for &(x, y, c) in &[
        (0, 0, wing),
        (1, 0, dark),
        (2, 1, dark),
        (3, 2, dark),
        (4, 2, dark),
        (4, 3, belly),
        (5, 2, dark),
        (6, 1, dark),
        (7, 0, dark),
        (8, 0, wing),
    ] {
        f0[y * w + x] = c;
    }

    let mut f1 = vec![[0u8; 4]; w * h];
    // Wings swept down/glide
    for &(x, y, c) in &[
        (0, 3, wing),
        (1, 2, dark),
        (2, 2, dark),
        (3, 1, dark),
        (4, 1, dark),
        (4, 2, belly),
        (5, 1, dark),
        (6, 2, dark),
        (7, 2, dark),
        (8, 3, wing),
    ] {
        f1[y * w + x] = c;
    }

    [
        make_rgba_image(images, w, h, f0, false),
        make_rgba_image(images, w, h, f1, false),
    ]
}

fn build_soft_disc(images: &mut Assets<Image>, size: usize, rgb: [u8; 3], max_alpha: u8, linear: bool) -> Handle<Image> {
    let mut px = vec![[0u8; 4]; size * size];
    let c = (size as f32 - 1.0) * 0.5;
    let r = (size as f32) * 0.5;
    for y in 0..size {
        for x in 0..size {
            let dx = (x as f32 - c) / r;
            let dy = (y as f32 - c) / r;
            let d2 = dx * dx + dy * dy;
            if d2 < 1.0 {
                let falloff = (1.0 - d2).powf(1.6);
                px[y * size + x] = [rgb[0], rgb[1], rgb[2], (falloff * max_alpha as f32) as u8];
            }
        }
    }
    make_rgba_image(images, size, size, px, linear)
}

fn build_butterfly_frames(images: &mut Assets<Image>, main: [u8; 3], hi: [u8; 3]) -> [Handle<Image>; 2] {
    let (w, h) = (5usize, 4usize);
    let body = [42, 34, 30, 255];
    let m = [main[0], main[1], main[2], 245];
    let l = [hi[0], hi[1], hi[2], 245];

    let mut open = vec![[0u8; 4]; w * h];
    for &(x, y, c) in &[
        (0, 0, l), (1, 0, m), (3, 0, m), (4, 0, l),
        (0, 1, m), (1, 1, m), (2, 1, body), (3, 1, m), (4, 1, m),
        (1, 2, m), (2, 2, body), (3, 2, m),
    ] {
        open[y * w + x] = c;
    }

    let mut closed = vec![[0u8; 4]; w * h];
    for &(x, y, c) in &[
        (1, 0, l), (3, 0, l),
        (1, 1, m), (2, 1, body), (3, 1, m),
        (2, 2, body),
    ] {
        closed[y * w + x] = c;
    }

    [
        make_rgba_image(images, w, h, open, false),
        make_rgba_image(images, w, h, closed, false),
    ]
}

fn build_flag_frames(images: &mut Assets<Image>) -> [Handle<Image>; 2] {
    let (w, h) = (8usize, 6usize);
    let pole = [210, 214, 220, 255];
    let red = [224, 72, 62, 255];
    let cream = [248, 242, 224, 255];
    let blue = [56, 98, 178, 255];

    let mut f0 = vec![[0u8; 4]; w * h];
    let mut f1 = vec![[0u8; 4]; w * h];
    for y in 0..h {
        f0[y * w] = pole;
        f1[y * w] = pole;
    }
    for x in 1..w {
        let wave0 = if x >= 5 { 1usize } else { 0usize };
        let wave1 = if (3..=5).contains(&x) { 1usize } else { 0usize };
        for row in 0..3usize {
            let col = if x <= 3 && row <= 1 {
                blue
            } else if row == 1 {
                cream
            } else {
                red
            };
            f0[(row + wave0) * w + x] = col;
            f1[(row + wave1) * w + x] = col;
        }
    }
    [
        make_rgba_image(images, w, h, f0, false),
        make_rgba_image(images, w, h, f1, false),
    ]
}

fn build_pennant_tex(images: &mut Assets<Image>, col: [u8; 3]) -> Handle<Image> {
    let (w, h) = (4usize, 5usize);
    let mut px = vec![[0u8; 4]; w * h];
    let c = [col[0], col[1], col[2], 245];
    let hi = [
        col[0].saturating_add(36),
        col[1].saturating_add(36),
        col[2].saturating_add(36),
        255,
    ];
    for &(x, y, clr) in &[
        (0, 0, hi), (1, 0, hi), (2, 0, hi), (3, 0, hi),
        (0, 1, c), (1, 1, c), (2, 1, c), (3, 1, c),
        (1, 2, c), (2, 2, c),
        (1, 3, c), (2, 3, c),
        (1, 4, c),
    ] {
        px[y * w + x] = clr;
    }
    make_rgba_image(images, w, h, px, false)
}

pub fn setup_ambient_world(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut dust: ResMut<DustTracker>,
) {
    let cloud_shadows = vec![
        build_cloud_shadow_tex(&mut images, 0),
        build_cloud_shadow_tex(&mut images, 1),
        build_cloud_shadow_tex(&mut images, 2),
    ];
    let bird_frames = build_bird_frames(&mut images);
    let bird_shadow = build_soft_disc(&mut images, 8, [18, 28, 36], 56, true);
    let butterfly_frames = [
        build_butterfly_frames(&mut images, [242, 148, 36], [255, 214, 96]),
        build_butterfly_frames(&mut images, [110, 198, 248], [202, 238, 255]),
        build_butterfly_frames(&mut images, [246, 224, 92], [255, 248, 186]),
    ];
    let smoke_puff = build_soft_disc(&mut images, 10, [238, 236, 232], 145, true);
    let water_drop = build_soft_disc(&mut images, 6, [174, 234, 255], 215, false);
    let warm_glow = build_soft_disc(&mut images, 20, [255, 208, 104], 96, true);
    let neon_glow = build_soft_disc(&mut images, 20, [255, 118, 72], 112, true);
    let flag_frames = build_flag_frames(&mut images);
    let pennant_colors = [
        build_pennant_tex(&mut images, [232, 72, 68]),
        build_pennant_tex(&mut images, [246, 198, 56]),
        build_pennant_tex(&mut images, [68, 148, 236]),
    ];
    let dust_puff = build_soft_disc(&mut images, 6, [212, 196, 158], 130, true);

    // 1. Slow-drifting soft cloud shadows gliding across the valley
    let cloud_specs: &[(f32, f32, f32, f32, f32, f32, usize)] = &[
        (-620.0, 290.0, 310.0, 155.0, 13.5, -2.6, 0),
        (-160.0, 110.0, 260.0, 130.0, 11.0, -2.2, 1),
        (280.0, 320.0, 340.0, 170.0, 15.2, -3.1, 2),
        (-420.0, -180.0, 280.0, 140.0, 12.4, -2.4, 1),
        (120.0, -260.0, 320.0, 160.0, 14.0, -2.8, 0),
        (560.0, -40.0, 250.0, 125.0, 11.8, -2.1, 2),
    ];
    for (i, &(x, y, cw, ch, vx, vy, variant)) in cloud_specs.iter().enumerate() {
        commands.spawn((
            Sprite {
                image: cloud_shadows[variant].clone(),
                custom_size: Some(Vec2::new(cw, ch)),
                color: Color::srgba(1.0, 1.0, 1.0, 0.85),
                ..default()
            },
            Transform::from_xyz(x, y, 3.15),
            CloudShadow {
                vx,
                vy,
                base_alpha: 0.85,
                phase: i as f32 * 1.15,
            },
        ));
    }

    // 2. Ambient birds soaring across the redwood treeline
    let bird_specs: &[(f32, f32, f32, f32, f32, f32)] = &[
        (-280.0, 210.0, 240.0, 95.0, 0.24, 0.2),
        (-255.0, 224.0, 232.0, 90.0, 0.24, 0.35),
        (290.0, 180.0, 260.0, 110.0, -0.21, 1.8),
        (-180.0, -230.0, 280.0, 95.0, 0.22, 3.1),
        (260.0, -210.0, 220.0, 105.0, -0.26, 4.4),
        (40.0, 290.0, 340.0, 75.0, 0.19, 5.2),
    ];
    for &(cx, cy, rx, ry, speed, phase) in bird_specs {
        let shadow_entity = commands
            .spawn((
                Sprite {
                    image: bird_shadow.clone(),
                    custom_size: Some(Vec2::new(7.5, 4.2)),
                    ..default()
                },
                Transform::from_xyz(cx + 12.0, cy - 26.0, 1.52),
                BirdShadow,
            ))
            .id();
        commands.spawn((
            Sprite {
                image: bird_frames[0].clone(),
                custom_size: Some(Vec2::new(10.5, 5.8)),
                ..default()
            },
            Transform::from_xyz(cx, cy, 3.65),
            AmbientBird {
                center: Vec2::new(cx, cy),
                rx,
                ry,
                speed,
                phase,
                shadow_entity,
            },
        ));
    }

    // 3. Butterflies fluttering around Town Park & sunlit meadows
    let bfly_specs: &[(f32, f32, usize, f32, f32, f32)] = &[
        (-12.0, 4.0, 0, 1.35, 0.0, 20.0),
        (14.0, -6.0, 1, 1.18, 1.2, 24.0),
        (2.0, 16.0, 2, 1.42, 2.4, 18.0),
        (-26.0, -14.0, 0, 1.12, 3.5, 22.0),
        (110.0, -85.0, 2, 1.25, 0.8, 28.0),
        (-130.0, 95.0, 1, 1.15, 2.0, 26.0),
        (165.0, 70.0, 0, 1.30, 4.1, 25.0),
        (-165.0, -105.0, 2, 1.20, 5.0, 28.0),
    ];
    for &(ox, oy, cidx, speed, phase, radius) in bfly_specs {
        commands.spawn((
            Sprite {
                image: butterfly_frames[cidx][0].clone(),
                custom_size: Some(Vec2::new(5.5, 4.4)),
                ..default()
            },
            Transform::from_xyz(ox, oy, 2.95),
            AmbientButterfly {
                anchor_offset: Vec2::new(ox, oy),
                color_idx: cidx,
                speed,
                phase,
                radius,
            },
        ));
    }

    // 4. Pre-allocated recycled pool of 24 tiny footstep dust puffs (zero runtime allocations!)
    dust.pool.clear();
    for _ in 0..24 {
        let e = commands
            .spawn((
                Sprite {
                    image: dust_puff.clone(),
                    custom_size: Some(Vec2::splat(4.0)),
                    color: Color::srgba(1.0, 1.0, 1.0, 0.0),
                    ..default()
                },
                Transform::from_xyz(0.0, 0.0, 1.94),
                Visibility::Hidden,
                DustPuff {
                    age: 1.0,
                    max_age: 0.45,
                    vx: 0.0,
                    vy: 0.0,
                },
            ))
            .id();
        dust.pool.push(e);
    }

    commands.insert_resource(AmbientSpriteBank {
        bird_frames,
        butterfly_frames,
        smoke_puff,
        water_drop,
        warm_glow,
        neon_glow,
        flag_frames,
        pennant_colors,
    });
}

/// Gently sways every coast redwood canopy in a rippling valley breeze (bottom-anchored so trunks stay planted).
pub fn animate_tree_sway(
    time: Res<Time>,
    sandbox: Res<SandboxRes>,
    mut trees: Query<(&TreeSway, &mut Transform, &mut Visibility)>,
) {
    let t = time.elapsed_secs();
    let hide = active_expanded_home(&sandbox).is_some();
    for (sway, mut tf, mut vis) in &mut trees {
        *vis = if hide {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if hide {
            continue;
        }
        let gust = (t * 1.15 + sway.base_x * 0.011 + sway.base_y * 0.007).sin() * 0.65
            + (t * 2.35 + sway.phase).sin() * 0.35;
        let angle = gust * 0.026;
        tf.rotation = Quat::from_rotation_z(angle);
        tf.translation.x = sway.base_x - angle * 18.0;
    }
}

/// Drives drifting cloud shadows, gliding birds, fluttering butterflies, and walking dust puffs at 60 FPS.
#[allow(clippy::too_many_arguments)]
pub fn animate_world_ambience(
    time: Res<Time>,
    sandbox: Res<SandboxRes>,
    bank: Res<AmbientSpriteBank>,
    unit_pool: Res<UnitVisualPool>,
    mut dust: ResMut<DustTracker>,
    mut cloud_q: Query<(&CloudShadow, &mut Transform, &mut Sprite, &mut Visibility), (Without<AmbientBird>, Without<AmbientButterfly>, Without<DustPuff>)>,
    mut bird_q: Query<(&AmbientBird, &mut Transform, &mut Sprite, &mut Visibility), (Without<CloudShadow>, Without<AmbientButterfly>, Without<DustPuff>)>,
    mut bfly_q: Query<(&AmbientButterfly, &mut Transform, &mut Sprite, &mut Visibility), (Without<CloudShadow>, Without<AmbientBird>, Without<DustPuff>)>,
    mut dust_q: Query<(&mut DustPuff, &mut Transform, &mut Sprite, &mut Visibility), (Without<CloudShadow>, Without<AmbientBird>, Without<AmbientButterfly>, Without<BirdShadow>)>,
    mut shadow_tf_q: Query<(&mut Transform, &mut Visibility), (With<BirdShadow>, Without<CloudShadow>, Without<AmbientBird>, Without<AmbientButterfly>, Without<DustPuff>)>,
) {
    let dt = time.delta_secs().min(0.1);
    let t = time.elapsed_secs();
    let hide = active_expanded_home(&sandbox).is_some();
    let half_w = WORLD_SPRITE_W * 0.5 + 220.0;
    let half_h = WORLD_SPRITE_H * 0.5 + 140.0;

    // 1. Drifting cloud shadows
    for (cloud, mut tf, mut sp, mut vis) in &mut cloud_q {
        *vis = if hide { Visibility::Hidden } else { Visibility::Inherited };
        if hide {
            continue;
        }
        tf.translation.x += cloud.vx * dt;
        tf.translation.y += cloud.vy * dt;
        if tf.translation.x > half_w {
            tf.translation.x = -half_w;
        }
        if tf.translation.y < -half_h {
            tf.translation.y = half_h;
        }
        let breathe = 0.85 + 0.15 * (t * 0.4 + cloud.phase).sin();
        sp.color = Color::srgba(1.0, 1.0, 1.0, cloud.base_alpha * breathe);
    }

    // 2. Gliding & flapping birds
    for (bird, mut tf, mut sp, mut vis) in &mut bird_q {
        *vis = if hide { Visibility::Hidden } else { Visibility::Inherited };
        if let Ok((mut stf, mut svis)) = shadow_tf_q.get_mut(bird.shadow_entity) {
            *svis = *vis;
            if !hide {
                let ang = t * bird.speed + bird.phase;
                let x = bird.center.x + ang.cos() * bird.rx;
                let y = bird.center.y + (ang * 1.15).sin() * bird.ry;
                let vx = -ang.sin() * bird.rx * bird.speed;
                tf.translation.x = x;
                tf.translation.y = y;
                sp.flip_x = vx < 0.0;

                // Intermittent wingbeats: 3 flaps then a lazy glide
                let flap_cycle = (t * 0.6 + bird.phase) % 2.4;
                let frame = if flap_cycle < 0.9 {
                    ((t * 8.5 + bird.phase) as usize) % 2
                } else {
                    1 // glide pose
                };
                sp.image = bank.bird_frames[frame].clone();

                stf.translation.x = x + 14.0;
                stf.translation.y = y - 28.0;
            }
        }
    }

    // 3. Butterflies anchored around Town Park (or town center)
    let park_center = sandbox
        .world
        .custom_structures
        .iter()
        .find(|cs| cs.name.eq_ignore_ascii_case("Town Park"))
        .map(|cs| custom_structure_world_bounds(cs, false).0)
        .unwrap_or(Vec2::new(0.0, -35.0));

    for (bfly, mut tf, mut sp, mut vis) in &mut bfly_q {
        *vis = if hide { Visibility::Hidden } else { Visibility::Inherited };
        if hide {
            continue;
        }
        let a = t * bfly.speed + bfly.phase;
        let x = park_center.x + bfly.anchor_offset.x + a.sin() * bfly.radius;
        let y = park_center.y + bfly.anchor_offset.y + (a * 2.0).sin() * (bfly.radius * 0.45)
            + (t * 4.5 + bfly.phase).sin() * 1.8;
        let vx = a.cos() * bfly.radius * bfly.speed;
        tf.translation.x = x;
        tf.translation.y = y;
        sp.flip_x = vx < 0.0;
        let fi = ((t * 11.0 + bfly.phase * 3.0) as usize) % 2;
        sp.image = bank.butterfly_frames[bfly.color_idx % 3][fi].clone();
    }

    // 4. Tiny footstep dust puffs behind walking characters
    if !hide && !dust.pool.is_empty() {
        for u in &sandbox.world.units {
            if u.inside_home.is_some() {
                continue;
            }
            let Some(uvis) = unit_pool.map.get(&u.id) else {
                continue;
            };
            if uvis.move_hold <= 0.05 {
                continue;
            }
            let timer = dust.unit_step_timers.entry(u.id).or_insert(0.0);
            *timer -= dt;
            if *timer <= 0.0 {
                *timer = 0.24;
                let idx = dust.cursor % dust.pool.len();
                dust.cursor = dust.cursor.wrapping_add(1);
                let puff_e = dust.pool[idx];
                if let Ok((mut dp, mut tf, mut sp, mut vis)) = dust_q.get_mut(puff_e) {
                    dp.age = 0.0;
                    dp.max_age = 0.42;
                    let dir = if uvis.facing_left { 1.0 } else { -1.0 };
                    dp.vx = dir * 4.5;
                    dp.vy = 5.5;
                    tf.translation.x = uvis.vis_wx + dir * 2.0;
                    tf.translation.y = uvis.vis_wy - 5.2;
                    tf.scale = Vec3::splat(0.75);
                    sp.color = Color::srgba(1.0, 1.0, 1.0, 0.72);
                    *vis = Visibility::Inherited;
                }
            }
        }
    }

    for (mut dp, mut tf, mut sp, mut vis) in &mut dust_q {
        if hide || dp.age >= dp.max_age {
            *vis = Visibility::Hidden;
            continue;
        }
        dp.age += dt;
        let p = (dp.age / dp.max_age).clamp(0.0, 1.0);
        tf.translation.x += dp.vx * dt;
        tf.translation.y += dp.vy * dt;
        tf.scale = Vec3::splat(0.75 + p * 0.85);
        sp.color = Color::srgba(1.0, 1.0, 1.0, (1.0 - p) * 0.68);
        if p >= 1.0 {
            *vis = Visibility::Hidden;
        }
    }
}

fn effects_for_building(name: &str, has_interior: bool) -> Vec<BuildingFxKind> {
    let low = name.to_ascii_lowercase();
    if low.contains("redwood coffee") || low.contains("cafe") {
        vec![
            BuildingFxKind::ChimneySmoke { off_x: 0.24, off_y: 0.42, idx: 0 },
            BuildingFxKind::ChimneySmoke { off_x: 0.24, off_y: 0.42, idx: 1 },
            BuildingFxKind::ChimneySmoke { off_x: 0.24, off_y: 0.42, idx: 2 },
            BuildingFxKind::WarmGlow { off_x: -0.14, off_y: -0.14, base_w: 14.0, base_h: 10.0, phase: 0.4 },
            BuildingFxKind::WarmGlow { off_x: 0.16, off_y: -0.14, base_w: 14.0, base_h: 10.0, phase: 1.7 },
        ]
    } else if low.contains("loggers bar") || low.contains("bar") || low.contains("tavern") {
        vec![
            BuildingFxKind::NeonGlow { off_x: 0.0, off_y: 0.16, base_w: 22.0, base_h: 11.0 },
            BuildingFxKind::WarmGlow { off_x: -0.20, off_y: -0.15, base_w: 13.0, base_h: 10.0, phase: 0.9 },
            BuildingFxKind::WarmGlow { off_x: 0.20, off_y: -0.15, base_w: 13.0, base_h: 10.0, phase: 2.3 },
        ]
    } else if low.contains("town park") || low.contains("fountain") {
        vec![
            BuildingFxKind::FountainDrop { off_x: 0.0, off_y: 0.04, idx: 0 },
            BuildingFxKind::FountainDrop { off_x: 0.0, off_y: 0.04, idx: 1 },
            BuildingFxKind::FountainDrop { off_x: 0.0, off_y: 0.04, idx: 2 },
            BuildingFxKind::FountainDrop { off_x: 0.0, off_y: 0.04, idx: 3 },
        ]
    } else if low.contains("school") {
        vec![
            BuildingFxKind::FlagWave { off_x: 0.26, off_y: 0.36 },
            BuildingFxKind::WarmGlow { off_x: 0.0, off_y: -0.14, base_w: 16.0, base_h: 10.0, phase: 1.1 },
        ]
    } else if low.contains("car dealership") || low.contains("dealership") {
        vec![
            BuildingFxKind::Pennant { off_x: -0.26, off_y: 0.20, idx: 0 },
            BuildingFxKind::Pennant { off_x: 0.0, off_y: 0.22, idx: 1 },
            BuildingFxKind::Pennant { off_x: 0.26, off_y: 0.20, idx: 2 },
        ]
    } else if low.contains("water tower") {
        vec![
            BuildingFxKind::FountainDrop { off_x: 0.04, off_y: -0.18, idx: 0 },
            BuildingFxKind::FountainDrop { off_x: -0.04, off_y: -0.18, idx: 2 },
        ]
    } else if low.contains("baseball") {
        vec![
            BuildingFxKind::FlagWave { off_x: 0.0, off_y: 0.34 },
            BuildingFxKind::Pennant { off_x: -0.28, off_y: 0.14, idx: 0 },
            BuildingFxKind::Pennant { off_x: 0.28, off_y: 0.14, idx: 2 },
        ]
    } else if low.contains("victorian inn")
        || low.contains("craftsman")
        || low.contains("cottage")
        || low.contains("ranch")
        || low.contains("trailer")
        || low.contains("house")
        || low.contains("home")
        || low.contains("inn")
    {
        vec![
            BuildingFxKind::ChimneySmoke { off_x: 0.22, off_y: 0.40, idx: 0 },
            BuildingFxKind::ChimneySmoke { off_x: 0.22, off_y: 0.40, idx: 1 },
            BuildingFxKind::ChimneySmoke { off_x: 0.22, off_y: 0.40, idx: 2 },
            BuildingFxKind::WarmGlow { off_x: -0.12, off_y: -0.14, base_w: 13.0, base_h: 10.0, phase: 0.6 },
        ]
    } else if has_interior {
        vec![
            BuildingFxKind::WarmGlow { off_x: -0.12, off_y: -0.14, base_w: 13.0, base_h: 10.0, phase: 0.3 },
            BuildingFxKind::WarmGlow { off_x: 0.14, off_y: -0.14, base_w: 13.0, base_h: 10.0, phase: 1.9 },
        ]
    } else {
        Vec::new()
    }
}

/// Gives every Classic Village building (and custom houses) lively 60 FPS animations:
/// chimney smoke wisps, glowing windows & bar neon, Town Park fountain droplets, waving flags & pennants.
pub fn sync_building_ambience(
    time: Res<Time>,
    sandbox: Res<SandboxRes>,
    bank: Res<AmbientSpriteBank>,
    mut pool: ResMut<BuildingAmbiencePool>,
    mut commands: Commands,
    mut tf_q: Query<&mut Transform>,
    mut sp_q: Query<&mut Sprite>,
    mut vis_q: Query<&mut Visibility>,
) {
    let world = &sandbox.world;
    let t = time.elapsed_secs();
    let expanded = active_expanded_home(&sandbox).is_some();

    let alive: HashSet<u32> = world.custom_structures.iter().map(|s| s.id).collect();
    let stale: Vec<u32> = pool
        .map
        .keys()
        .copied()
        .filter(|id| !alive.contains(id))
        .collect();
    for id in stale {
        if let Some(entries) = pool.map.remove(&id) {
            for entry in entries {
                commands.entity(entry.entity).despawn_recursive();
            }
        }
    }

    for cs in &world.custom_structures {
        let is_open = !cs.interior_art.is_empty() && is_home_open(&sandbox, cs.x, cs.y);
        let (center, size) = custom_structure_world_bounds(cs, false);
        let z_base = 1.65 + (cs.y as f32 / WORLD_H as f32) * 0.5 + 0.04;

        let entries = pool.map.entry(cs.id).or_insert_with(|| {
            let specs = effects_for_building(&cs.name, !cs.interior_art.is_empty());
            specs
                .into_iter()
                .map(|kind| {
                    let (img, sz) = match kind {
                        BuildingFxKind::ChimneySmoke { .. } => (bank.smoke_puff.clone(), Vec2::splat(6.5)),
                        BuildingFxKind::WarmGlow { base_w, base_h, .. } => {
                            (bank.warm_glow.clone(), Vec2::new(base_w, base_h))
                        }
                        BuildingFxKind::NeonGlow { base_w, base_h, .. } => {
                            (bank.neon_glow.clone(), Vec2::new(base_w, base_h))
                        }
                        BuildingFxKind::FountainDrop { .. } => (bank.water_drop.clone(), Vec2::splat(3.6)),
                        BuildingFxKind::FlagWave { .. } => (bank.flag_frames[0].clone(), Vec2::new(7.5, 5.6)),
                        BuildingFxKind::Pennant { idx, .. } => {
                            (bank.pennant_colors[(idx as usize) % 3].clone(), Vec2::new(4.2, 5.0))
                        }
                    };
                    let entity = commands
                        .spawn((
                            Sprite {
                                image: img,
                                custom_size: Some(sz),
                                ..default()
                            },
                            Transform::from_xyz(center.x, center.y, z_base),
                        ))
                        .id();
                    BuildingFxEntry { entity, kind }
                })
                .collect()
        });

        let show = !expanded && !is_open;
        let id_phase = cs.id as f32 * 0.73;

        for entry in entries.iter() {
            if let Ok(mut vis) = vis_q.get_mut(entry.entity) {
                *vis = if show {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
            if !show {
                continue;
            }
            match entry.kind {
                BuildingFxKind::ChimneySmoke { off_x, off_y, idx } => {
                    let cycle = ((t * 0.36 + id_phase + idx as f32 * 0.333) % 1.0 + 1.0) % 1.0;
                    let origin_x = center.x + off_x * size.x;
                    let origin_y = center.y + off_y * size.y;
                    let drift_x = cycle * 11.5 + (cycle * std::f32::consts::TAU + id_phase).sin() * 2.2;
                    let rise_y = cycle * 19.0;
                    let alpha = if cycle < 0.15 {
                        (cycle / 0.15) * 0.62
                    } else {
                        ((1.0 - cycle) / 0.85) * 0.62
                    };
                    if let Ok(mut tf) = tf_q.get_mut(entry.entity) {
                        tf.translation = Vec3::new(origin_x + drift_x, origin_y + rise_y, z_base + 0.08);
                        tf.scale = Vec3::splat(0.55 + cycle * 1.15);
                    }
                    if let Ok(mut sp) = sp_q.get_mut(entry.entity) {
                        sp.color = Color::srgba(1.0, 1.0, 1.0, alpha);
                    }
                }
                BuildingFxKind::WarmGlow { off_x, off_y, phase, .. } => {
                    let pulse = 0.55 + 0.25 * (t * 2.6 + id_phase + phase).sin()
                        + 0.10 * (t * 7.1 + phase).sin();
                    if let Ok(mut tf) = tf_q.get_mut(entry.entity) {
                        tf.translation = Vec3::new(
                            center.x + off_x * size.x,
                            center.y + off_y * size.y,
                            z_base + 0.02,
                        );
                        tf.scale = Vec3::splat(0.92 + pulse * 0.14);
                    }
                    if let Ok(mut sp) = sp_q.get_mut(entry.entity) {
                        sp.color = Color::srgba(1.0, 0.94, 0.72, 0.36 * pulse);
                    }
                }
                BuildingFxKind::NeonGlow { off_x, off_y, .. } => {
                    // Cozy neon sign buzz/pulse
                    let pulse = 0.68 + 0.24 * (t * 4.2 + id_phase).sin()
                        + 0.08 * (t * 17.0).sin();
                    if let Ok(mut tf) = tf_q.get_mut(entry.entity) {
                        tf.translation = Vec3::new(
                            center.x + off_x * size.x,
                            center.y + off_y * size.y,
                            z_base + 0.04,
                        );
                        tf.scale = Vec3::splat(0.95 + pulse * 0.12);
                    }
                    if let Ok(mut sp) = sp_q.get_mut(entry.entity) {
                        sp.color = Color::srgba(1.0, 0.62, 0.35, 0.55 * pulse);
                    }
                }
                BuildingFxKind::FountainDrop { off_x, off_y, idx } => {
                    let p = ((t * 1.45 + id_phase + idx as f32 * 0.25) % 1.0 + 1.0) % 1.0;
                    let dir = match idx % 4 {
                        0 => -1.0,
                        1 => 1.0,
                        2 => -0.5,
                        _ => 0.5,
                    };
                    let arc_x = dir * p * 7.5;
                    let arc_y = 4.0 * p * (1.0 - p) * 9.5;
                    let alpha = (1.0 - (p - 0.45).abs() * 1.8).clamp(0.0, 1.0) * 0.88;
                    if let Ok(mut tf) = tf_q.get_mut(entry.entity) {
                        tf.translation = Vec3::new(
                            center.x + off_x * size.x + arc_x,
                            center.y + off_y * size.y + arc_y,
                            z_base + 0.06,
                        );
                        tf.scale = Vec3::splat(0.75 + (1.0 - p) * 0.35);
                    }
                    if let Ok(mut sp) = sp_q.get_mut(entry.entity) {
                        sp.color = Color::srgba(0.88, 0.98, 1.0, alpha);
                    }
                }
                BuildingFxKind::FlagWave { off_x, off_y } => {
                    let fi = ((t * 4.5 + id_phase) as usize) % 2;
                    let sway = (t * 3.8 + id_phase).sin() * 0.07;
                    if let Ok(mut tf) = tf_q.get_mut(entry.entity) {
                        tf.translation = Vec3::new(
                            center.x + off_x * size.x,
                            center.y + off_y * size.y,
                            z_base + 0.07,
                        );
                        tf.rotation = Quat::from_rotation_z(sway);
                    }
                    if let Ok(mut sp) = sp_q.get_mut(entry.entity) {
                        sp.image = bank.flag_frames[fi].clone();
                    }
                }
                BuildingFxKind::Pennant { off_x, off_y, idx } => {
                    let sway = (t * 4.2 + id_phase + idx as f32 * 0.9).sin() * 0.24;
                    if let Ok(mut tf) = tf_q.get_mut(entry.entity) {
                        tf.translation = Vec3::new(
                            center.x + off_x * size.x,
                            center.y + off_y * size.y + (t * 3.0 + idx as f32).sin() * 0.4,
                            z_base + 0.06,
                        );
                        tf.rotation = Quat::from_rotation_z(sway);
                    }
                }
            }
        }
    }
}

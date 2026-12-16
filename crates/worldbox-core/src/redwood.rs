//! Coast redwood tree sprite, shared by the Bevy game (forest tiles) and the server's selfie
//! renderer so both draw the same trees.
//!
//! Each sprite is `REDWOOD_W x REDWOOD_H` RGBA pixels: a tall, straight cinnamon-red trunk with
//! fibrous vertical bark and a flared base, under a narrow spire of dark blue-green branch sprays.
//! The trunk base sits `REDWOOD_BASE_FROM_BOTTOM` pixels above the image's bottom edge.

pub const REDWOOD_W: usize = 24;
pub const REDWOOD_H: usize = 64;
/// Rows between the trunk's lowest pixel and the image's bottom edge.
pub const REDWOOD_BASE_FROM_BOTTOM: usize = 2;
/// Number of distinct looks `redwood_rgba` can draw (variant is taken modulo this).
pub const REDWOOD_VARIANTS: usize = 3;

/// Picks a variant for a forest tile, so the game and the selfie renderer agree on each tree.
pub fn redwood_variant_for_tile(gx: usize, gy: usize) -> usize {
    let hash = gx.wrapping_mul(374_761_393) ^ gy.wrapping_mul(668_265_263);
    hash % REDWOOD_VARIANTS
}

const W: usize = REDWOOD_W;
const H: usize = REDWOOD_H;

fn set_px(px: &mut [[u8; 4]], x: i32, y: i32, col: [u8; 4]) {
    if x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H {
        px[y as usize * W + x as usize] = col;
    }
}

fn fill_ellipse(px: &mut [[u8; 4]], cx: f32, cy: f32, rx: f32, ry: f32, col: [u8; 4]) {
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let y0 = (cy - ry).floor().max(0.0) as i32;
    let y1 = (cy + ry).ceil().min(H as f32 - 1.0) as i32;
    let x0 = (cx - rx).floor().max(0.0) as i32;
    let x1 = (cx + rx).ceil().min(W as f32 - 1.0) as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            // Sample at pixel centres so small sprays still cover whole pixels.
            let dx = (x as f32 + 0.5 - cx) / rx;
            let dy = (y as f32 + 0.5 - cy) / ry;
            if dx * dx + dy * dy <= 1.0 {
                px[y as usize * W + x as usize] = col;
            }
        }
    }
}

/// Small deterministic jitter in `-1.0..=1.0` for organic, non-stamped crowns.
fn jitter(variant: usize, i: usize, salt: usize) -> f32 {
    let h = (variant.wrapping_mul(2_654_435_761) ^ i.wrapping_mul(40_503) ^ salt.wrapping_mul(97))
        .wrapping_mul(2_246_822_519);
    ((h >> 7) % 201) as f32 / 100.0 - 1.0
}

/// Draws redwood `variant` (0 = full spire, 1 = shorter young tree, 2 = old-growth with a dead
/// silver top). Returns `(width, height, row-major RGBA pixels)`.
pub fn redwood_rgba(variant: usize) -> (usize, usize, Vec<[u8; 4]>) {
    let variant = variant % REDWOOD_VARIANTS;
    let mut px = vec![[0u8; 4]; W * H];

    let outline = [26, 20, 16, 255];
    let shadow_ground = [18, 30, 16, 110];

    // Cinnamon-red fibrous bark
    let bark_dark = [82, 34, 22, 255];
    let bark_streak = [118, 50, 30, 255];
    let bark_mid = [150, 68, 40, 255];
    let bark_hi = [186, 102, 62, 255];

    // Dark, slightly blue-green redwood foliage
    let leaf_deep = [18, 46, 34, 255];
    let leaf_mid = [32, 74, 48, 255];
    let leaf_hi = [54, 104, 60, 255];
    let leaf_sun = [86, 134, 72, 255];

    // Silver-grey weathered wood for the old-growth dead top
    let snag_dark = [96, 88, 80, 255];
    let snag_hi = [168, 158, 144, 255];

    // (crown top row, crown bottom row, widest half-width of the crown)
    let (top_y, crown_bottom, max_half): (i32, i32, f32) = match variant {
        0 => (3, 39, 7.3),
        1 => (12, 42, 6.4),
        _ => (8, 38, 7.0),
    };
    let base_y = (H - 1 - REDWOOD_BASE_FROM_BOTTOM) as i32;
    let cx = W as f32 / 2.0; // 12.0: trunk is centred on the boundary between columns 11 and 12

    // Soft elliptical ground shadow around the base
    fill_ellipse(&mut px, cx, base_y as f32 + 1.0, 9.5, 2.4, shadow_ground);

    // Straight trunk, thick and buttressed at the base, tapering towards the top
    let trunk_top = top_y + 1;
    for y in trunk_top..=base_y {
        let half_w: i32 = if y >= base_y - 1 {
            5
        } else if y >= base_y - 5 {
            4
        } else if y >= 40 {
            3
        } else if y >= 22 {
            2
        } else {
            1
        };
        let left = cx as i32 - half_w;
        let right = cx as i32 + half_w - 1;
        for x in left..=right {
            let col = if x == left || x == right {
                bark_dark
            } else if (x + y / 7) % 3 == 0 {
                // Long vertical furrows, offset every few rows like fibrous redwood bark
                bark_streak
            } else if x < cx as i32 {
                bark_hi
            } else {
                bark_mid
            };
            set_px(&mut px, x, y, col);
        }
    }
    // Root flare reaching into the ground
    for &(x, y, c) in &[
        (5, base_y, bark_dark),
        (6, base_y - 1, bark_streak),
        (18, base_y, bark_dark),
        (17, base_y - 1, bark_mid),
        (7, base_y + 1, bark_dark),
        (16, base_y + 1, bark_dark),
    ] {
        set_px(&mut px, x, y, c);
    }

    // Old-growth: bare, lightning-struck silver spike above the living crown
    if variant == 2 {
        for y in (top_y - 6)..=(top_y + 2) {
            set_px(&mut px, 11, y, snag_hi);
            set_px(&mut px, 12, y, snag_dark);
        }
        set_px(&mut px, 13, top_y - 3, snag_dark);
        set_px(&mut px, 14, top_y - 4, snag_dark);
        set_px(&mut px, 10, top_y - 1, snag_hi);
    }

    // Crown: staggered, slightly drooping branch sprays alternating left and right of the trunk,
    // widening down the tree, so the trunk shows between them in the lower crown.
    let span = (crown_bottom - top_y) as f32;
    let step = 3.9_f32;
    let tiers = (span / step).floor() as usize + 1;
    let mut sprays: Vec<(f32, f32, f32, f32, bool)> = Vec::new(); // (x, y, rx, ry, is_left)
    for i in 0..tiers {
        let y = top_y as f32 + i as f32 * step + jitter(variant, i, 1) * 0.6;
        let t = ((y - top_y as f32) / span).clamp(0.0, 1.0);
        let mut half = 1.4 + (max_half - 1.4) * t.powf(0.7) + jitter(variant, i, 2) * 0.7;
        if t > 0.8 {
            // Lowest limbs are shorter, giving the crown a columnar, rounded-off bottom
            half *= 1.0 - (t - 0.8) * 1.3;
        }
        let ry = 1.7 + t * 0.5;
        if t < 0.18 {
            // Solid narrow spire near the top
            sprays.push((cx, y + 0.8, half + 0.4, ry + 0.4, true));
            continue;
        }
        let left_first = (i + variant) % 2 == 0;
        let (y_left, y_right) = if left_first { (y, y + 1.7) } else { (y + 1.7, y) };
        // Each spray runs from the trunk's centre line out to the crown edge, so the other half of
        // the trunk shows between staggered sprays.
        let rx = half * 0.5 + 0.4;
        sprays.push((cx - half * 0.5, y_left, rx, ry, true));
        sprays.push((cx + half * 0.5, y_right, rx, ry, false));
    }

    // Shadowed undersides first, then body, then sunlit tops (light from upper left)
    for &(x, y, rx, ry, _) in &sprays {
        fill_ellipse(&mut px, x, y + 1.0, rx, ry, leaf_deep);
    }
    for &(x, y, rx, ry, _) in &sprays {
        fill_ellipse(&mut px, x, y, rx - 0.5, ry - 0.4, leaf_mid);
    }
    for (k, &(x, y, rx, ry, is_left)) in sprays.iter().enumerate() {
        let shift = if is_left { -rx * 0.2 } else { -rx * 0.05 };
        fill_ellipse(&mut px, x + shift, y - ry * 0.35, rx * 0.62, ry * 0.45, leaf_hi);
        if is_left && k % 2 == 0 {
            fill_ellipse(&mut px, x - rx * 0.4, y - ry * 0.5, rx * 0.3, ry * 0.3, leaf_sun);
        }
    }
    // Drooping spray tips: one pixel hanging below each outer end
    for &(x, y, rx, ry, is_left) in &sprays {
        if rx < 2.0 {
            continue;
        }
        let tip_x = if is_left { (x - rx + 0.8) as i32 } else { (x + rx - 1.2) as i32 };
        set_px(&mut px, tip_x, (y + ry + 0.6) as i32, leaf_deep);
    }

    // Crisp 1px dark outline around the opaque silhouette
    let orig = px.clone();
    for y in 0..H {
        for x in 0..W {
            if orig[y * W + x][3] == 255 {
                continue;
            }
            let touches_opaque = [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)]
                .iter()
                .any(|&(dx, dy)| {
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    nx >= 0
                        && ny >= 0
                        && (nx as usize) < W
                        && (ny as usize) < H
                        && orig[ny as usize * W + nx as usize][3] == 255
                });
            if touches_opaque {
                px[y * W + x] = outline;
            }
        }
    }

    (W, H, px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variant_is_a_full_size_tree_with_trunk_at_the_base() {
        for v in 0..REDWOOD_VARIANTS {
            let (w, h, px) = redwood_rgba(v);
            assert_eq!((w, h), (REDWOOD_W, REDWOOD_H));
            assert_eq!(px.len(), w * h);
            let base_y = h - 1 - REDWOOD_BASE_FROM_BOTTOM;
            // Trunk is opaque at the centre of the base row
            assert_eq!(px[base_y * w + w / 2][3], 255, "variant {v} has no trunk base");
            // Something opaque reaches the upper fifth of the sprite (a tall tree)
            let top_rows_opaque = px[..(h / 5) * w].iter().any(|p| p[3] == 255);
            assert!(top_rows_opaque, "variant {v} is not tall");
        }
    }

    #[test]
    fn variant_choice_is_stable_and_in_range() {
        for gx in 0..40 {
            for gy in 0..40 {
                let v = redwood_variant_for_tile(gx, gy);
                assert!(v < REDWOOD_VARIANTS);
                assert_eq!(v, redwood_variant_for_tile(gx, gy));
            }
        }
    }
}

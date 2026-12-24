//! Flourishes that several games share: a scene behind the play, ribbons
//! that trail a moving thing, wet splashes and bright sparks.

use crate::art::Art;
use crate::{Shapes, mix, rgb};

/// A number from 0 to 1 that is always the same for the same `n`, for things
/// that should look scattered but stay put from frame to frame.
pub fn chance(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x = (x ^ (x >> 15)).wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35);
    ((x ^ (x >> 16)) & 0xFFFF) as f32 / 65535.0
}

/// The first picture of a sheet, over the whole screen.
pub fn backdrop(g: &mut Shapes, art: &'static Art) {
    let (w, h) = (g.w, g.h);
    g.sprite(art, 0, w / 2.0, h / 2.0, w / 2.0, h / 2.0, 0.0, [1.0; 4]);
}

/// The first picture of a sheet, over the picture part of a library card
/// whose middle is (`cx`, `cy`), for a game's `cover`. It should be a wide
/// one: 760 by 270 texels suits it.
pub fn card(g: &mut Shapes, art: &'static Art, cx: f32, cy: f32, u: f32) {
    g.sprite(art, 0, cx, cy - 4.0 * u, 190.0 * u, 67.5 * u, 0.0, [1.0; 4]);
}

/// A ribbon of light along a path. Each point is (x, y, how strong it is
/// there): from 0 where the ribbon has faded away to 1 at its head. `wide`
/// is half its width at the head.
pub fn ribbon(g: &mut Shapes, along: &[(f32, f32, f32)], wide: f32, color: u32) {
    // A glow that fades outwards, then the ribbon, then its white-hot middle.
    for pass in 0..3 {
        for two in along.windows(2) {
            let (a, b) = (two[0], two[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let long = dx.hypot(dy);
            if long < 0.01 {
                continue;
            }
            let (nx, ny) = (-dy / long, dx / long);
            let side = |p: (f32, f32, f32), r: f32| (p.0 + nx * r, p.1 + ny * r);
            if pass == 0 {
                let (lit, clear) = (|p: (f32, f32, f32)| rgb(color, 0.5 * p.2), rgb(color, 0.0));
                for way in [-1.0, 1.0] {
                    let far = |p: (f32, f32, f32)| side(p, way * wide * 3.4 * p.2);
                    g.quad([far(a), (a.0, a.1), far(b), (b.0, b.1)], [clear, lit(a), clear, lit(b)]);
                }
                continue;
            }
            let (k, light) = if pass == 1 { (1.0, rgb(color, 0.8)) } else { (0.45, rgb(0xFFFFFF, 0.95)) };
            let (ra, rb) = (wide * k * a.2, wide * k * b.2);
            let fade = |p: (f32, f32, f32)| [light[0], light[1], light[2], light[3] * p.2.sqrt()];
            g.quad([side(a, ra), side(a, -ra), side(b, rb), side(b, -rb)], [fade(a), fade(a), fade(b), fade(b)]);
        }
    }
}

/// Wet drops thrown out from (`x`, `y`), `k` from 1 when it happened down to
/// 0. `reach` is how far they get, and `seed` makes one splash unlike another.
pub fn splash(g: &mut Shapes, x: f32, y: f32, reach: f32, colors: [u32; 2], k: f32, seed: u32) {
    let t = 1.0 - k.clamp(0.0, 1.0);
    let alpha = (k * 2.5).min(1.0);
    g.shine(x, y, reach * 0.8, reach * 0.8, rgb(colors[0], 0.35 * k));
    for i in 0..16 {
        let (a, far) = (chance(seed + i * 3) * std::f32::consts::TAU, chance(seed + i * 3 + 1).powf(0.6));
        let out = far * reach * (1.0 - (1.0 - t) * (1.0 - t)).max(0.12);
        // Up and out, and then down.
        let (px, py) = (x + a.cos() * out, y + a.sin() * out - reach * (0.5 * t - 1.1 * t * t));
        let r = reach * (0.03 + 0.075 * chance(seed + i * 3 + 2)) * (1.2 - 0.7 * far) * (0.5 + 0.5 * k);
        g.ball(px, py, r, r, 0.0, rgb(colors[(i % 2) as usize], alpha), 0.95);
    }
}

/// Bright bits thrown out round a hit, `k` from 1 when it happened down to
/// 0, from `near` its middle to `far` from it.
#[allow(clippy::too_many_arguments)]
pub fn sparks(g: &mut Shapes, x: f32, y: f32, near: f32, far: f32, color: u32, k: f32, seed: u32) {
    let u = g.unit();
    g.shine(x, y, far * 1.1, far * 1.1, rgb(color, 0.4 * k));
    for i in 0..18 {
        let a = (i as f32 + 0.6 * chance(seed + i)) / 18.0 * std::f32::consts::TAU;
        let long = near + (far - near) * (0.4 + 0.6 * chance(seed + 50 + i)) * (1.3 - 0.6 * k);
        let from = near + (long - near) * 0.7 * (1.0 - k);
        let tint = mix(rgb(color, k.sqrt()), [1.0, 1.0, 1.0, k.sqrt()], 0.3 * (i % 3) as f32);
        g.rod(x + a.cos() * from, y + a.sin() * from, x + a.cos() * long, y + a.sin() * long, 4.5 * u, 0.6 * u, tint, 0.4);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chance_is_spread_out_and_always_the_same() {
        let all: Vec<f32> = (0..1000).map(chance).collect();
        assert!(all.iter().all(|c| (0.0..=1.0).contains(c)));
        let mean = all.iter().sum::<f32>() / 1000.0;
        assert!((0.45..0.55).contains(&mean), "{mean}");
        assert_eq!(chance(7), chance(7));
    }

    #[test]
    fn a_ribbon_needs_two_places_that_are_apart() {
        let mut g = Shapes::new(100.0, 100.0);
        ribbon(&mut g, &[], 5.0, 0xFFFFFF);
        ribbon(&mut g, &[(1.0, 1.0, 1.0)], 5.0, 0xFFFFFF);
        ribbon(&mut g, &[(1.0, 1.0, 0.0), (1.0, 1.0, 1.0)], 5.0, 0xFFFFFF);
        assert_eq!(g.len(), 0);
        ribbon(&mut g, &[(1.0, 1.0, 0.0), (9.0, 1.0, 1.0)], 5.0, 0xFFFFFF);
        assert!(g.len() > 0);
    }
}

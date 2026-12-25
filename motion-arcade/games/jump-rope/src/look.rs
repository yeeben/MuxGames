//! What Jump Rope looks like: the savanna at the end of the day, where two
//! giraffes turn a vine between them. `savanna.wgsl` has the giraffes and the
//! meerkats, which the host makes into pictures once.

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::effects::{self, chance};
use arcade_sdk::{Shapes, mix, rgb};

const WGSL: &str = include_str!("savanna.wgsl");
static SAVANNA: Art = Art::scene("savanna", WGSL, (1600, 1376), &[Cell::picture(0, 0, 1600, 1000), Cell::model(0, 1016, 360, 360)]);
static CARD: Art = Art::scene("savanna card", WGSL, (760, 486), &[Cell::picture(0, 0, 760, 270), Cell::model(0, 286, 200, 200)]);
const MEERKAT: usize = 1;

/// A low sun.
const EVENING: [f32; 4] = [1.18, 1.02, 0.84, 0.45];
/// Where the giraffes hold the vine: how far in from each side of the
/// screen, and how far down.
pub const BITE: (f32, f32) = (0.184, 0.366);

/// The light of the evening over the camera picture.
pub fn draw_light(g: &mut Shapes) {
    let (w, h, u) = (g.w, g.h, g.unit());
    g.fade_rect(0.0, 0.0, w, h, rgb(0xFF9A4A, 0.22), rgb(0xFFC05A, 0.18));
    g.shine(w / 2.0, 0.28 * h, 900.0 * u, 520.0 * u, rgb(0xFFB45C, 0.18));
}

/// The giraffes, the grass and those who came to watch.
pub fn draw_savanna(g: &mut Shapes) {
    effects::backdrop(g, &SAVANNA);
}

/// A vine along `points`, `r` thick in the middle, with leaves on it.
/// `alpha` fades it, as when it is behind the players.
pub fn draw_vine(g: &mut Shapes, points: &[(f32, f32)], r: f32, alpha: f32) {
    let last = (points.len() - 1) as f32;
    let thick = |i: usize| r * (0.7 + 0.3 * (i as f32 / last * std::f32::consts::PI).sin());
    for (i, two) in points.windows(2).enumerate() {
        g.rod(two[0].0 + 0.5 * r, two[0].1 + 1.2 * r, two[1].0 + 0.5 * r, two[1].1 + 1.2 * r, 0.9 * thick(i), 0.9 * thick(i), rgb(0x1A0E04, 0.24 * alpha), 0.0);
    }
    for (i, two) in points.windows(2).enumerate() {
        g.rod(two[0].0, two[0].1, two[1].0, two[1].1, thick(i), thick(i + 1), rgb(0x5E8F2E, alpha), 0.5);
        if i % 2 == 0 {
            continue;
        }
        // A leaf, on one side and then on the other.
        let side = if i % 4 == 1 { 1.0 } else { -1.0 };
        let a = (two[1].1 - two[0].1).atan2(two[1].0 - two[0].0) + side * 0.9;
        let (x, y) = (two[0].0 + a.cos() * 2.0 * r, two[0].1 + a.sin() * 2.0 * r);
        g.ellipse(x, y, 1.8 * r, 0.72 * r, a, rgb(0x3F7A22, alpha));
        g.ellipse(x - 0.1 * r, y - 0.2 * r, 1.5 * r, 0.45 * r, a, rgb(0x93CC4A, alpha));
    }
}

/// Dust from where the vine has just brushed the ground, along `floor`, `k`
/// from 1 as it touches down to 0.
pub fn draw_dust(g: &mut Shapes, floor: &[(f32, f32)], k: f32) {
    let u = g.unit();
    for (i, &(x, y)) in floor.iter().enumerate().filter(|(i, _)| i % 2 == 0) {
        let r = (24.0 + 34.0 * (1.0 - k) + 14.0 * chance(i as u32)) * u;
        g.glow(x, y - 20.0 * u * (1.0 - k), 1.5 * r, 0.7 * r, rgb(0xE8C38A, 0.45 * k));
    }
}

/// The ball that stands for a player's feet: on the ground at `floor`, and
/// up by `rise` when they are.
pub fn draw_ball(g: &mut Shapes, x: f32, floor: f32, rise: f32, color: [f32; 4]) {
    let u = g.unit();
    let r = 19.0 * u;
    let near = 1.0 - (rise / (150.0 * u)).min(0.7);
    g.glow(x, floor + 4.0 * u, 44.0 * u * near, 13.0 * u * near, rgb(0x2A1206, 0.75 * near));
    if rise > 1.0 {
        for side in [-1.0, 0.0, 1.0] {
            // The way up.
            let (at, foot) = (x + side * 13.0 * u, floor - rise * (0.45 + 0.1 * side * side));
            g.rod(at, floor - 0.1 * rise, at, foot, 0.6 * u, 3.0 * u, rgb(0xFFF4D8, 0.7 * color[3]), 0.0);
        }
    }
    g.ball(x, floor - r - rise, r, r, 0.0, color, 0.9);
    g.arc(x, floor - r - rise, r, 2.0 * u, 1.0, mix(color, [1.0, 1.0, 1.0, color[3]], 0.6));
}

fn meerkat(g: &mut Shapes, art: &'static Art, x: f32, y: f32, size: f32, turn: f32) {
    g.sprite_in(art, MEERKAT, x, y, size, size, turn, [1.0; 4], EVENING);
}

/// A meerkat jumping a vine, over the name of the game. `now` is in seconds.
pub fn draw_emblem(g: &mut Shapes, cx: f32, cy: f32, u: f32, now: f32) {
    let vine: Vec<(f32, f32)> = (0..=24)
        .map(|i| {
            let k = i as f32 / 24.0;
            (cx + (k - 0.5) * 520.0 * u, cy + (-50.0 + 124.0 * (k * std::f32::consts::PI).sin().powf(0.7)) * u)
        })
        .collect();
    draw_vine(g, &vine, 7.0 * u, 1.0);
    let hop = (now * 4.2).sin().abs();
    g.glow(cx, cy + 74.0 * u, 60.0 * u, 12.0 * u, rgb(0x2A1206, 0.6));
    meerkat(g, &SAVANNA, cx, cy - (6.0 + 22.0 * hop) * u, 82.0 * u, 0.05 * (now * 4.2).cos());
}

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    let vine: Vec<(f32, f32)> = (0..=24)
        .map(|i| {
            let k = i as f32 / 24.0;
            (cx + (k - 0.5) * 158.0 * u, cy + (-14.0 + 66.0 * (k * std::f32::consts::PI).sin().powf(0.7)) * u)
        })
        .collect();
    draw_vine(g, &vine, 3.6 * u, 1.0);
    meerkat(g, &CARD, cx, cy - 2.0 * u, 42.0 * u, 0.06);
    effects::card(g, &CARD, cx, cy, u);
}

//! What Drum Roll looks like: up above the clouds at night, where the thunder
//! is made. `thunder.wgsl` has the sky, the drums, the gong, the moon and the
//! clouds, which the host makes into pictures once.

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::effects::{self, chance};
use arcade_sdk::party::Spot;
use arcade_sdk::{Shapes, mix, rgb};

const WGSL: &str = include_str!("thunder.wgsl");
static THUNDER: Art = Art::scene(
    "thunder",
    WGSL,
    (1600, 1892),
    &[
        Cell::picture(0, 0, 1600, 1000),
        Cell::model(0, 1016, 560, 560),
        Cell::model(576, 1016, 560, 560),
        Cell::model(1152, 1592, 300, 300),
        Cell::model(1152, 1016, 440, 440),
        Cell::model(776, 1592, 360, 240),
        Cell::model(0, 1592, 760, 300),
    ],
);
static CARD: Art = Art::scene(
    "thunder card",
    WGSL,
    (760, 660),
    &[
        Cell::picture(0, 0, 760, 270),
        Cell::model(0, 286, 200, 200),
        Cell::model(216, 286, 200, 200),
        Cell::model(432, 456, 120, 120),
        Cell::model(432, 286, 154, 154),
        Cell::model(602, 286, 150, 100),
        Cell::model(0, 502, 400, 158),
    ],
);
const DRUMS: usize = 1;
const GONG: usize = 3;
const MOON: usize = 4;
const GRUMP: usize = 5;
const BANK: usize = 6;

/// Moonlight.
const NIGHT: [f32; 4] = [0.95, 0.98, 1.2, 0.5];
/// How bright the moon itself is.
const GLOW: [f32; 4] = [1.5, 1.42, 1.15, 0.8];

/// The sky, the sea of cloud, and two clouds that would like some quiet.
pub fn draw_sky(g: &mut Shapes, now: f32) {
    let (w, u) = (g.w, g.unit());
    effects::backdrop(g, &THUNDER);
    for (x, y, size, seed) in [(130.0 * u, 300.0 * u, 1.0, 0.0), (w - 130.0 * u, 262.0 * u, -1.1, 2.0)] {
        let bob = 9.0 * (now * 0.9 + seed).sin() * u;
        g.sprite_in(&THUNDER, GRUMP, x + bob, y + 0.6 * bob, 96.0 * size * u, 64.0 * size.abs() * u, 0.04 * (now * 0.7 + seed).sin(), [1.0; 4], [0.95, 1.0, 1.35, 0.6]);
    }
}

/// Darker, for a menu to be read over.
pub fn dim(g: &mut Shapes) {
    g.fade_rect(0.0, 0.0, g.w, g.h, rgb(0x0A0C2E, 0.2), rgb(0x0A0C2E, 0.62));
}

fn moon(g: &mut Shapes, art: &'static Art, x: f32, y: f32, r: f32, turn: f32) {
    // He is a little below and to the left of the middle of his picture.
    let half = r / 0.683;
    let (sin, cos) = turn.sin_cos();
    let (dx, dy) = (0.22 * half, -0.244 * half);
    g.sprite_in(art, MOON, x + dx * cos - dy * sin, y + dx * sin + dy * cos, half, half, turn, [1.0; 4], GLOW);
}

/// The moon, `r` across from its middle, with the face at `from` in the
/// camera picture for his own. With nobody there he is asleep.
pub fn draw_moon(g: &mut Shapes, x: f32, y: f32, r: f32, from: Option<Spot>, now: f32) {
    g.shine(x, y, 2.7 * r, 2.7 * r, rgb(0xFFE3A0, 0.4));
    moon(g, &THUNDER, x, y, r, 0.03 * (now * 0.8).sin());
    if let Some((fx, fy, size)) = from {
        // Under the brim of the cap.
        let (y, r) = (y + 0.1 * r, 0.8 * r);
        g.camera_disc((fx, fy, size), x, y, r);
        for i in 0..5 {
            let k = i as f32 / 5.0;
            g.arc(x, y, r - 0.06 * r * k, 0.1 * r, 1.0, rgb(0xFFE9B0, 0.6 * (1.0 - k)));
        }
        g.fade_ellipse(x, y, r, r, 0.0, rgb(0xFFE3A0, 0.0), rgb(0xFFD98A, 0.5));
    }
}

/// The gong that hangs from the moon at `from`. `crashed` is 1 just after it
/// is struck, fading to 0.
pub fn draw_gong(g: &mut Shapes, x: f32, y: f32, r: f32, from: (f32, f32), crashed: f32) {
    let u = g.unit();
    let turn = 0.16 * crashed * (crashed * 34.0).sin();
    for side in [-1.0, 1.0] {
        let (sin, cos) = turn.sin_cos();
        let (hx, hy) = (side * 0.45 * r, -0.86 * r);
        g.rod(from.0 + side * 0.7 * r, from.1, x + hx * cos - hy * sin, y + hx * sin + hy * cos, 2.6 * u, 2.6 * u, rgb(0xE8D8B0, 1.0), 0.3);
    }
    g.glow(x, y + 0.2 * r, 1.25 * r, 1.25 * r, rgb(0x05081E, 0.4));
    g.sprite_in(&THUNDER, GONG, x, y, r / 0.94, r / 0.94, turn, [1.0; 4], [1.25, 1.12, 0.9, 0.5]);
    if crashed > 0.0 {
        effects::sparks(g, x, y, 1.05 * r, 1.9 * r, 0xFFD46A, crashed, 11);
    }
}

/// How far down from the middle of a drum's picture its skin is, and how far
/// across its rim goes, as shares of half the picture.
const SKIN: (f32, f32) = (-0.49, 0.95);

fn drum(g: &mut Shapes, art: &'static Art, which: usize, x: f32, y: f32, r: f32, struck: f32) {
    // It is squashed as it is hit.
    let (half, tall) = (r / SKIN.1 * (1.0 + 0.02 * struck), r / SKIN.1 * (1.0 - 0.05 * struck));
    g.sprite_in(art, DRUMS + which, x, y - SKIN.0 * half, half, tall, 0.0, [1.0; 4], NIGHT);
}

/// A drum, 0 the low one and 1 the high one, with the middle of its skin at
/// (`x`, `y`) and the skin `r` across from there. `struck` is 1 just after a
/// hit, fading to 0; `lightning` says whether this hit has a bolt of it.
pub fn draw_drum(g: &mut Shapes, which: usize, x: f32, y: f32, r: f32, struck: f32, lightning: bool) {
    let u = g.unit();
    g.glow(x, y + 1.05 * r, 1.25 * r, 0.42 * r, rgb(0x141440, 0.5));
    drum(g, &THUNDER, which, x, y, r, struck);
    // The cloud it sits in.
    let half = 1.36 * r;
    g.sprite_in(&THUNDER, BANK, x, y + 1.16 * r, if which == 0 { half } else { -half }, half * 0.4, 0.0, [1.0; 4], [1.02, 1.05, 1.2, 0.8]);
    if struck <= 0.0 {
        return;
    }
    let spread = 1.0 - struck;
    g.shine(x, y, 0.95 * r, 0.42 * r, rgb(0xDCE8FF, 0.6 * struck));
    // Rings running out over the skin.
    for k in 0..3 {
        let at = r * (0.16 + 0.22 * k as f32 + 0.35 * spread);
        oval(g, x, y, at.min(0.88 * r), 4.0 * u, rgb(0xFFFFFF, struck * (0.9 - 0.25 * k as f32)));
    }
    if lightning {
        bolt(g, (x + (chance(which as u32 + 3) - 0.5) * 0.9 * r, -10.0 * u), (x, y), 4.5 * u, 41 + 7 * which as u32, struck);
    }
}

/// A ring drawn on a drum's skin.
fn oval(g: &mut Shapes, x: f32, y: f32, r: f32, wide: f32, color: [f32; 4]) {
    let at = |i: u32| {
        let a = i as f32 / 36.0 * std::f32::consts::TAU;
        (x + a.cos() * r, y + a.sin() * 0.4 * r)
    };
    for i in 0..36 {
        let (a, b) = (at(i), at(i + 1));
        g.line(a.0, a.1, b.0, b.1, wide, color);
    }
}

/// Lightning from `a` to `b`, `k` from 1 as it strikes down to 0.
fn bolt(g: &mut Shapes, a: (f32, f32), b: (f32, f32), wide: f32, seed: u32, k: f32) {
    const BENDS: u32 = 9;
    let at = |i: u32| {
        let t = i as f32 / BENDS as f32;
        let off = if i == 0 || i == BENDS { 0.0 } else { (chance(seed + i) - 0.5) * 0.26 * (b.1 - a.1).hypot(b.0 - a.0) };
        (a.0 + (b.0 - a.0) * t + off, a.1 + (b.1 - a.1) * t)
    };
    let alpha = k.sqrt();
    for (r, color) in [(wide * 3.2, rgb(0x6A8CFF, 0.28 * alpha)), (wide, rgb(0xBFD4FF, 0.95 * alpha)), (wide * 0.45, rgb(0xFFFFFF, alpha))] {
        for i in 0..BENDS {
            let (p, q) = (at(i), at(i + 1));
            g.rod(p.0, p.1, q.0, q.1, r, r, color, 0.0);
        }
    }
}

/// A beater in a hand at (`x`, `y`), pointing down at the drum at `to`.
pub fn draw_beater(g: &mut Shapes, x: f32, y: f32, to: (f32, f32), long: f32, color: u32, alpha: f32) {
    let (dx, dy) = (to.0 - x, (to.1 - y).max(long * 0.6));
    let reach = dx.hypot(dy).max(1.0);
    let tip = (x + dx / reach * long, y + dy / reach * long);
    let (thick, head) = (0.055 * long, 0.13 * long);
    g.rod(x + 0.05 * long, y + 0.09 * long, tip.0 + 0.05 * long, tip.1 + 0.09 * long, thick, thick, rgb(0x05081E, 0.3 * alpha), 0.0);
    g.rod(x, y, tip.0, tip.1, thick, 0.7 * thick, rgb(0xD99A52, alpha), 0.7);
    g.ball(tip.0, tip.1, head, 0.94 * head, 0.0, rgb(0xF7E6C8, alpha), 0.35);
    g.shine(x, y, 0.42 * long, 0.42 * long, rgb(color, 0.6 * alpha));
    g.ball(x, y, 0.13 * long, 0.13 * long, 0.0, rgb(color, alpha), 0.9);
}

/// How many beats there were in the last second: `lit` of a row of `of`
/// lights that rises to the right.
pub fn draw_lights(g: &mut Shapes, cx: f32, y: f32, lit: usize, of: usize) {
    let u = g.unit();
    let step = 33.0 * u;
    let wide = of as f32 * step + 26.0 * u;
    g.soft_rrect(cx - wide / 2.0, y - 62.0 * u, wide, 92.0 * u, 22.0 * u, 10.0 * u, rgb(0x141A44, 0.8));
    for i in 0..of {
        let on = i < lit;
        let c = if i < 4 { 0x5BE08A } else if i < 8 { 0xFFC23A } else { 0xFF5A6E };
        let k = i as f32;
        let (x, by) = (cx + (k - (of - 1) as f32 / 2.0) * step, y - 2.4 * k * u);
        let (top, foot) = if on { (mix(rgb(c, 1.0), [1.0; 4], 0.35), rgb(c, 1.0)) } else { (rgb(0x3A4470, 0.92), rgb(0x2A3258, 0.92)) };
        g.fade_rrect(x - 12.0 * u, by - (8.0 + 1.6 * k) * u, 24.0 * u, (16.0 + 4.0 * k) * u, 6.0 * u, top, foot);
        if on {
            g.shine(x, by, 26.0 * u, 30.0 * u, rgb(c, 0.4));
        }
    }
}

/// Two drums, one of them just struck, over the name of the game.
pub fn draw_emblem(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    for (which, struck) in [(0, 0.8), (1, 0.0)] {
        draw_drum(g, which, cx + (which as f32 * 2.0 - 1.0) * 122.0 * u, cy, 92.0 * u, struck, which == 0);
    }
}

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    effects::card(g, &CARD, cx, cy, u);
    g.shine(cx, cy - 22.0 * u, 60.0 * u, 60.0 * u, rgb(0xFFE3A0, 0.35));
    moon(g, &CARD, cx - 2.0 * u, cy - 22.0 * u, 22.0 * u, 0.0);
    g.sprite_in(&CARD, GRUMP, cx + 124.0 * u, cy - 26.0 * u, -30.0 * u, 20.0 * u, 0.0, [1.0; 4], [0.95, 1.0, 1.35, 0.6]);
    for which in 0..2 {
        let (x, y) = (cx + (which as f32 * 2.0 - 1.0) * 58.0 * u, cy + 8.0 * u);
        drum(g, &CARD, which, x, y, 46.0 * u, 0.0);
        let half = if which == 0 { 62.0 * u } else { -62.0 * u };
        g.sprite_in(&CARD, BANK, x, y + 38.0 * u, half, 18.0 * u, 0.0, [1.0; 4], [1.02, 1.05, 1.2, 0.8]);
    }
}

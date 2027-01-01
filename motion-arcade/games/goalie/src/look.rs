//! What Goalie looks like: the Penguin Cup, on a frozen lake under the
//! northern lights. You are in goal in a pair of knitted mittens. `lake.wgsl`
//! has the lake, the penguins, the ball and the mitten, which the host makes
//! into pictures once.

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::effects::{self, chance};
use arcade_sdk::{Shapes, rgb, ui};

const WGSL: &str = include_str!("lake.wgsl");
static LAKE: Art = Art::scene(
    "lake",
    WGSL,
    (1600, 1480),
    &[
        Cell::picture(0, 0, 1600, 1000),
        Cell::model(0, 1016, 460, 460),
        Cell::model(476, 1016, 460, 460),
        Cell::picture(952, 1016, 316, 316),
        Cell::picture(1284, 1016, 316, 316),
    ],
);
static CARD: Art = Art::scene(
    "lake card",
    WGSL,
    (760, 510),
    &[Cell::picture(0, 0, 760, 270), Cell::model(0, 286, 220, 220), Cell::model(236, 286, 220, 220), Cell::picture(472, 286, 136, 136), Cell::picture(624, 286, 136, 136)],
);
const BALL: usize = 1;
const MITTEN: usize = 2;
const WAITING: usize = 3;
const KICKING: usize = 4;

/// The light of the lake at night.
const NIGHT: [f32; 4] = [1.05, 1.08, 1.18, 0.35];
/// Where the penguin who kicks stands: across and down the screen, and how
/// tall its picture is, all as shares of the screen.
const KICKER: (f32, f32, f32) = (0.4587, 0.608, 0.2826);
/// The spot the ball is kicked from, painted on the ice.
pub const SPOT: (f32, f32) = (0.488, 0.724);

/// The lake, over the whole screen.
pub fn draw_lake(g: &mut Shapes) {
    let (w, h, u) = (g.w, g.h, g.unit());
    effects::backdrop(g, &LAKE);
    for side in [-1.0, 1.0] {
        g.shine((0.5 + side * 0.1465) * w, 0.6056 * h, 60.0 * u, 60.0 * u, rgb(0xFFB45C, 0.7));
    }
}

/// Snow, falling as `now` goes on.
pub fn draw_snow(g: &mut Shapes, now: f32) {
    let (w, h, u) = (g.w, g.h, g.unit());
    for i in 0..46 {
        let r = (1.5 + 3.6 * chance(i + 333)) * u;
        let fall = (chance(i * 2 + 61) + now * (0.03 + 0.012 * r / u)).fract();
        let drift = 0.012 * (now * 0.7 + i as f32).sin();
        g.glow((chance(i * 2 + 60) + drift) * w, (fall * 1.04 - 0.02) * h, r * 1.6, r * 1.6, rgb(0xFFFFFF, 0.8));
    }
}

/// The penguin who takes the kicks. `kick` is 1 as it strikes the ball and
/// fades to 0; `ready` from 0 to 1 is its little dance before the next one.
pub fn draw_kicker(g: &mut Shapes, kick: f32, ready: f32, now: f32) {
    let (w, h) = (g.w, g.h);
    let tall = KICKER.2 * h;
    let hop = ready * 0.06 * tall * (now * 16.0).sin().abs();
    let sway = ready * 0.06 * (now * 16.0).cos();
    let (x, y, cell) = (KICKER.0 * w, KICKER.1 * h, if kick > 0.0 { KICKING } else { WAITING });
    let (half, foot) = (tall / 2.0, y + 0.367 * tall);
    // Upside down in the ice, and broken up by it.
    g.sprite(&LAKE, cell, x, 2.0 * foot - y + hop, half, -half, -sway, [0.26; 4]);
    g.glow(x, foot, 0.3 * tall, 0.05 * tall, rgb(0x0A1C3A, 0.5));
    g.sprite(&LAKE, cell, x, y - hop, half, half, sway, [1.0; 4]);
}

fn ball(g: &mut Shapes, art: &'static Art, x: f32, y: f32, r: f32, turn: f32, alpha: f32) {
    // It fills nine tenths of its picture.
    g.sprite_in(art, BALL, x, y, r / 0.9, r / 0.9, turn, [alpha; 4], [1.0, 1.05, 1.2, 0.3]);
}

/// A football that turns with `turn`.
pub fn draw_ball(g: &mut Shapes, x: f32, y: f32, r: f32, turn: f32, alpha: f32) {
    ball(g, &LAKE, x, y, r, turn, alpha);
}

/// The way a ball has come, oldest place first, each (x, y, how strong), and
/// the ice it has thrown up. `r` is the ball's size now.
pub fn draw_path(g: &mut Shapes, along: &[(f32, f32, f32)], r: f32, seed: u32) {
    effects::ribbon(g, along, 0.4 * r, 0xBFE8FF);
    for (i, &(x, y, k)) in along.iter().enumerate().skip(1) {
        let n = seed + i as u32 * 3;
        let chip = r * (0.04 + 0.08 * chance(n)) * k;
        g.ball(x + (chance(n + 1) - 0.5) * r, y + chance(n + 2) * r, chip, chip, 0.0, rgb(0xF4FAFF, 0.95 * k), 0.2);
    }
}

/// The ring where a ball will arrive, `near` from 0 as it is kicked to 1 as
/// it gets there. It fills up and closes in.
pub fn draw_ring(g: &mut Shapes, x: f32, y: f32, r: f32, near: f32) {
    let u = g.unit();
    g.shine(x, y, 1.9 * r, 1.9 * r, rgb(0xFFB020, 0.22 + 0.3 * near));
    g.circle(x, y, r, rgb(0xFFB020, 0.16));
    g.arc(x, y, r, 3.0 * u, 1.0, rgb(0xFFE9A8, 0.7));
    g.arc(x, y, r * (1.0 + 1.6 * (1.0 - near)), 8.0 * u, 1.0, rgb(0xFFC23A, 1.0));
}

fn mitten(g: &mut Shapes, art: &'static Art, x: f32, y: f32, size: f32, left: bool, light: [f32; 4]) {
    // In its picture the thumb is on the left. Thumbs point inwards.
    let flip = if left { -1.0 } else { 1.0 };
    g.sprite_in(art, MITTEN, x, y, flip * size, size, 0.16 * flip, [1.0; 4], light);
}

/// A goalkeeper's mitten with its palm on (`x`, `y`), `size` from its middle
/// to its edge. `glow` lights it after a save.
pub fn draw_mitten(g: &mut Shapes, x: f32, y: f32, size: f32, left: bool, glow: f32) {
    if glow > 0.0 {
        effects::sparks(g, x, y, 0.7 * size, 1.5 * size, 0xBFE8FF, glow, 21);
    }
    g.glow(x + 0.09 * size, y + 0.18 * size, 0.93 * size, 0.93 * size, rgb(0x061030, 0.5));
    mitten(g, &LAKE, x, y, size * (1.0 + 0.12 * glow), left, NIGHT.map(|c| c * (1.0 + 0.35 * glow)));
}

/// Where the players can see themselves: top right under the hearts, or for
/// two players, whose scores are there, at the foot of the screen.
pub fn draw_mirror(g: &mut Shapes, two: bool) {
    let (w, h, u) = (g.w, g.h, g.unit());
    let tall = if two { 118.0 } else { 144.0 } * u;
    let wide = tall * (w / h).min(1.8);
    let (x, y) = if two { ((w - wide) / 2.0, h - 28.0 * u - tall) } else { (w - ui::edge(g, 44.0) - wide, 122.0 * u) };
    ui::mirror(g, x, y, wide, tall, 0xBFE4F7);
}

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    effects::card(g, &CARD, cx, cy, u);
    // The kicker stands on the card's lake where it does on the screen's.
    let at = |x: f32, y: f32| (cx + (x - 0.5) * 1.6 * 135.0 * u, cy - 4.0 * u + (y - 0.5) * 135.0 * u);
    let (x, y) = at(KICKER.0, KICKER.1);
    g.sprite(&CARD, KICKING, x, y, KICKER.2 / 2.0 * 135.0 * u, KICKER.2 / 2.0 * 135.0 * u, 0.0, [1.0; 4]);
    for (x, left) in [(-104.0, true), (104.0, false)] {
        g.glow(cx + (x + 3.0) * u, cy + 12.0 * u, 42.0 * u, 42.0 * u, rgb(0x061030, 0.5));
        mitten(g, &CARD, cx + x * u, cy + 4.0 * u, 46.0 * u, left, NIGHT);
    }
    ball(g, &CARD, cx + 32.0 * u, cy - 22.0 * u, 20.0 * u, 0.3, 1.0);
}

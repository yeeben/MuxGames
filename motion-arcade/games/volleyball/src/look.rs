//! What Volleyball looks like: a beach, with palm leaves over one corner, a
//! parasol over the other and a crab to keep an eye on things. `beach.wgsl`
//! has all of it and the balls, which the host makes into pictures once.

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::effects;
use arcade_sdk::{Shapes, mix, rgb};

const WGSL: &str = include_str!("beach.wgsl");
static BEACH: Art = Art::scene(
    "beach",
    WGSL,
    (1600, 1456),
    &[Cell::picture(0, 0, 1600, 1000), Cell::model(0, 1016, 440, 440), Cell::model(456, 1016, 440, 440), Cell::model(912, 1016, 440, 440)],
);
static CARD: Art = Art::scene(
    "beach card",
    WGSL,
    (760, 486),
    &[Cell::picture(0, 0, 760, 270), Cell::model(0, 286, 200, 200), Cell::model(216, 286, 200, 200), Cell::model(432, 286, 200, 200)],
);
/// The middle of the afternoon.
const SUN: [f32; 4] = [1.1, 1.05, 0.96, 0.3];
/// Where the sand under the players is, from the top of the screen.
const SAND: f32 = 0.93;

/// Each ball's own colour, for the marker that shows where it will drop in.
pub const COLORS: [u32; 3] = [0x2468E0, 0xF2412E, 0x14A06A];

/// Sunlight over the camera picture, and the beach round the edges.
pub fn draw_beach(g: &mut Shapes) {
    let (w, h, u) = (g.w, g.h, g.unit());
    g.fade_rect(0.0, 0.0, w, h, rgb(0x9FE0FF, 0.14), rgb(0xFFD58A, 0.22));
    g.shine(0.14 * w, 0.0, 900.0 * u, 700.0 * u, rgb(0xFFE3A0, 0.35));
    effects::backdrop(g, &BEACH);
}

fn ball(g: &mut Shapes, art: &'static Art, x: f32, y: f32, r: f32, turn: f32, color: usize) {
    // It fills nine tenths of its picture.
    g.sprite_in(art, 1 + color % COLORS.len(), x, y, r / 0.9, r / 0.9, turn, [1.0; 4], SUN);
}

/// A volleyball. `turn` spins it, and `color` picks one of three.
pub fn draw_ball(g: &mut Shapes, x: f32, y: f32, r: f32, turn: f32, color: usize) {
    g.glow(x + 0.13 * r, y + 0.22 * r, 1.1 * r, 1.1 * r, rgb(0x20303A, 0.4));
    ball(g, &BEACH, x, y, r, turn, color);
}

/// The shadow of a ball at height `y`, on the sand under it: smaller and
/// darker the lower the ball is, so it shows where to be.
pub fn draw_shadow(g: &mut Shapes, x: f32, y: f32, r: f32) {
    let floor = SAND * g.h;
    let near = (y / floor).clamp(0.0, 1.0);
    g.glow(x, floor, r * (2.0 - 0.7 * near), 0.4 * r * (2.0 - 0.7 * near), rgb(0x4A2E10, 0.16 + 0.4 * near * near));
}

/// The path a ball has just come along, oldest place first, each place as
/// (x, y, how strong) from 0 to 1.
pub fn draw_path(g: &mut Shapes, along: &[(f32, f32, f32)], r: f32) {
    effects::ribbon(g, along, 0.36 * r, 0xFFF2C4);
}

/// The ring round a player's palm. `glow` lights it after a touch.
pub fn draw_palm(g: &mut Shapes, x: f32, y: f32, r: f32, color: u32, glow: f32) {
    let u = g.unit();
    g.shine(x, y, 1.6 * r, 1.6 * r, rgb(color, 0.35 + 0.5 * glow));
    g.fade_ellipse(x, y, r, r, 0.0, rgb(color, 0.08 + 0.2 * glow), rgb(color, 0.34 + 0.3 * glow));
    g.arc(x, y, r, 6.0 * u, 1.0, mix(rgb(color, 0.95), [1.0; 4], 0.15 + 0.6 * glow));
    g.arc(x, y, 1.14 * r, 2.5 * u, 1.0, rgb(0xFFFFFF, 0.6));
    g.ball(x, y, 7.0 * u, 7.0 * u, 0.0, rgb(0xF5F7FA, 1.0), 0.6);
}

/// The net between two players' sides, of cord on a pole, from `top` down.
pub fn draw_net(g: &mut Shapes, x: f32, top: f32) {
    let u = g.unit();
    let (half, foot, cord) = (13.0 * u, SAND * g.h, rgb(0xF6EEDC, 1.0));
    g.glow(x, foot, 40.0 * u, 12.0 * u, rgb(0x4A2E10, 0.6));
    let mut y = top;
    while y < foot - 20.0 * u {
        g.rod(x - half, y, x + half, y + 5.0 * u, 1.6 * u, 1.6 * u, cord, 0.2);
        y += 26.0 * u;
    }
    for side in [-half, half] {
        g.rod(x + side, top, x + side, foot - 20.0 * u, 1.6 * u, 1.6 * u, cord, 0.2);
    }
    g.rod(x, top - 40.0 * u, x, foot, 7.0 * u, 7.0 * u, rgb(0xF2C14E, 1.0), 0.6);
    g.fade_rrect(x - 17.0 * u, top - 10.0 * u, 34.0 * u, 20.0 * u, 5.0 * u, rgb(0xFFFFFF, 1.0), rgb(0xD8DCE2, 1.0));
}

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    effects::card(g, &CARD, cx, cy, u);
    for (color, x, y, r, turn) in [(0, -52.0, -14.0, 30.0, 0.2), (1, 22.0, -30.0, 25.0, -0.4)] {
        g.glow(cx + (x + 3.0) * u, cy + (y + 6.0) * u, r * 1.1 * u, r * 1.1 * u, rgb(0x0A2030, 0.4));
        ball(g, &CARD, cx + x * u, cy + y * u, r * u, turn, color);
    }
}

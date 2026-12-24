//! What Blade Rush looks like: you stand behind the counter of a fruit stall
//! in a night market, and the fruit flies up between you and the lanterns.
//! `market.wgsl` has the stall, which the host makes into a picture once.

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::effects::{self, chance};
use arcade_sdk::fruit::{self, Kind};
use arcade_sdk::{Shapes, rgb};

const WGSL: &str = include_str!("market.wgsl");
static STALL: Art = Art::scene("market", WGSL, (1600, 1000), &[Cell::picture(0, 0, 1600, 1000)]);
static CARD: Art = Art::scene("market card", WGSL, (760, 270), &[Cell::picture(0, 0, 760, 270)]);

/// Night over the camera picture, lanterns, and the stall round the edges.
pub fn draw_market(g: &mut Shapes, now: f32) {
    let (w, h, u) = (g.w, g.h, g.unit());
    g.fade_rect(0.0, 0.0, w, h, rgb(0x101B4A, 0.42), rgb(0x3A1420, 0.35));
    for (side, color) in [(0.1, 0xFF8A3C), (0.9, 0xFF6A3C)] {
        // The lanterns gutter a little, each in its own time.
        let glow = 1.0 + 0.08 * (now * 2.3 + side * 9.0).sin() * (now * 5.1).cos();
        g.shine(side * w, 230.0 * u, 520.0 * u, 420.0 * u, rgb(color, 0.28 * glow));
        g.shine(side * w, 250.0 * u, 190.0 * u, 170.0 * u, rgb(0xFFA24A, 0.55 * glow));
    }
    for i in 0..16 {
        // Lights far off in the market, out of focus.
        let (x, y) = (chance(i * 5 + 1) * w, (150.0 + 260.0 * chance(i * 5 + 2)) * u);
        let r = (14.0 + 30.0 * chance(i * 5 + 3)) * u;
        let color = [0xFFB45C, 0xFF7A50, 0x7FB4FF][i as usize % 3];
        g.fade_ellipse(x, y, r, r, 0.0, rgb(color, 0.16), rgb(color, 0.26));
    }
    effects::backdrop(g, &STALL);
}

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    effects::card(g, &CARD, cx, cy, u);
    fruit::draw(g, Kind::Orange, cx - 78.0 * u, cy - 4.0 * u, 22.0 * u, 0.3, false);
    // A melon, just cut.
    let (x, y, angle) = (cx, cy + 2.0 * u, -0.6f32);
    for side in [-1.0f32, 1.0] {
        let (nx, ny) = (-angle.sin() * side, angle.cos() * side);
        let (hx, hy) = (x + nx * 4.0 * u, y + ny * 4.0 * u);
        g.set_clip(0, hx, hy, nx, ny);
        fruit::draw(g, Kind::Watermelon, hx, hy, 33.0 * u, 0.5, true);
        g.clear_clip(0);
    }
    fruit::draw(g, Kind::Strawberry, cx + 74.0 * u, cy - 6.0 * u, 20.0 * u, -0.3, false);
    let cut = [(-48.0, 34.0, 0.0), (-27.0, 23.0, 0.3), (-6.0, 8.0, 0.55), (14.0, -8.0, 0.75), (32.0, -25.0, 0.9), (44.0, -40.0, 1.0)];
    effects::ribbon(g, &cut.map(|(x, y, k)| (cx + x * u, cy + y * u, k)), 2.6 * u, 0x49D6FF);
}

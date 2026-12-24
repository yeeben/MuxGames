//! What Catch looks like: a jam kitchen. Fruit drops off the shelf and into a
//! copper pan of bubbling jam that follows your palm. `kitchen.wgsl` has the
//! kitchen and the pan, which the host makes into pictures once.

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::effects;
use arcade_sdk::fruit::{self, Kind};
use arcade_sdk::{Shapes, rgb};

const WGSL: &str = include_str!("kitchen.wgsl");
static KITCHEN: Art = Art::scene("kitchen", WGSL, (1600, 1576), &[Cell::picture(0, 0, 1600, 1000), Cell::model(0, 1016, 560, 560)]);
static CARD: Art = Art::scene("kitchen card", WGSL, (760, 526), &[Cell::picture(0, 0, 760, 270), Cell::model(0, 286, 240, 240)]);
const PAN: usize = 1;

/// Warm light over the camera picture, the shelf along the top and the
/// worktop along the bottom.
pub fn draw_kitchen(g: &mut Shapes) {
    let (w, h, u) = (g.w, g.h, g.unit());
    g.fade_rect(0.0, 0.0, w, h, rgb(0x5A2E14, 0.3), rgb(0x3A1A10, 0.38));
    g.shine(0.3 * w, 120.0 * u, 900.0 * u, 620.0 * u, rgb(0xFFC27A, 0.24));
    effects::backdrop(g, &KITCHEN);
}

/// A streak above something, which shows that it is falling.
pub fn draw_streak(g: &mut Shapes, x: f32, y: f32, r: f32) {
    let light = |a: f32| rgb(0xFFE9C4, a);
    g.quad([(x - r * 0.5, y - r * 3.4), (x + r * 0.5, y - r * 3.4), (x - r * 0.8, y), (x + r * 0.8, y)], [light(0.0), light(0.0), light(0.2), light(0.2)]);
}

fn pan(g: &mut Shapes, art: &'static Art, x: f32, y: f32, half: f32, glow: f32) {
    // In its picture the pan's mouth is 0.72 across and 0.21 above the middle.
    let size = half / 0.72;
    g.sprite_in(art, PAN, x, y + 0.21 * size, size, size, 0.0, [1.0; 4], [1.08 + 0.3 * glow, 1.0 + 0.25 * glow, 0.92 + 0.2 * glow, 0.4]);
}

/// A copper pan of jam whose rim is centred on (`x`, `y`). `half` is half the
/// width of its mouth, `glow` lights it after a catch, and `now` keeps the
/// steam rising.
pub fn draw_pan(g: &mut Shapes, x: f32, y: f32, half: f32, glow: f32, now: f32) {
    g.glow(x + 0.1 * half, y + 1.1 * half, 1.6 * half, 0.5 * half, rgb(0x1A0A04, 0.6));
    pan(g, &KITCHEN, x, y, half, glow);
    for i in 0..5 {
        let t = (i as f32 / 5.0 + now * 0.35).fract();
        let sway = 0.24 * (t * 9.0 + i as f32).sin();
        let fade = (t * 5.0).min(1.0) * (1.0 - t);
        g.glow(x + (sway - 0.15) * half, y - (0.2 + 1.3 * t) * half, (0.45 + 0.45 * t) * half, (0.4 + 0.4 * t) * half, rgb(0xFFF1E0, 0.2 * fade));
    }
}

/// A gold coin, spinning about its upright axis as `turn` grows.
pub fn draw_coin(g: &mut Shapes, x: f32, y: f32, r: f32, turn: f32) {
    let (face, edge) = (turn.cos(), turn.sin());
    let squash = face.abs().max(0.12);
    // Its thickness, on the side that is turning away.
    let thick = 0.14 * r * edge * face.signum();
    g.shine(x, y, 2.1 * r, 2.1 * r, rgb(0xFFC23A, 0.4));
    g.fade_ellipse(x + thick, y, r * squash, r, 0.0, rgb(0xC07A10, 1.0), rgb(0x8A5206, 1.0));
    g.fade_ellipse(x, y, r * squash, r, 0.0, rgb(0xFFE27A, 1.0), rgb(0xE39A12, 1.0));
    g.fade_ellipse(x, y, 0.76 * r * squash, 0.76 * r, 0.0, rgb(0xFFD24A, 1.0), rgb(0xFFE99A, 1.0));
    g.glow(x - 0.3 * r * squash, y - 0.35 * r, 0.4 * r * squash, 0.4 * r, rgb(0xFFFFFF, 0.9));
    if squash > 0.5 {
        g.text_centered(x, y - 0.42 * r, 0.12 * r, "5", rgb(0xB06E0A, (squash - 0.5) * 2.0));
    }
}

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    effects::card(g, &CARD, cx, cy, u);
    fruit::draw(g, Kind::Peach, cx - 44.0 * u, cy - 14.0 * u, 18.0 * u, -0.3, false);
    fruit::draw(g, Kind::Lemon, cx + 8.0 * u, cy - 30.0 * u, 17.0 * u, 0.5, false);
    fruit::draw(g, Kind::Plum, cx + 56.0 * u, cy - 10.0 * u, 17.0 * u, 0.2, false);
    pan(g, &CARD, cx + 4.0 * u, cy + 18.0 * u, 30.0 * u, 0.0);
}

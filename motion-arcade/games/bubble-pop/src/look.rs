//! What Bubble Pop looks like: you are in the bath, up to your chest in foam,
//! with a rubber duck for a captain. `bath.wgsl` has the bath and the
//! bubbles, which the host makes into pictures once.

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::effects::{self, chance};
use arcade_sdk::{Shapes, rgb};

use crate::Tint;

const WGSL: &str = include_str!("bath.wgsl");
static BATH: Art = Art::scene(
    "bath",
    WGSL,
    (1600, 1516),
    &[Cell::picture(0, 0, 1600, 1000), Cell::picture(0, 1016, 500, 500), Cell::picture(516, 1016, 500, 500), Cell::picture(1032, 1016, 500, 500)],
);
static CARD: Art =
    Art::scene("bath card", WGSL, (760, 486), &[Cell::picture(0, 0, 760, 270), Cell::picture(0, 286, 200, 200), Cell::picture(216, 286, 200, 200)]);
const GONE: usize = 3;

/// The pale light of a bathroom, over the camera picture.
pub fn draw_steam(g: &mut Shapes) {
    let (w, h) = (g.w, g.h);
    g.fade_rect(0.0, 0.0, w, h, rgb(0xCDEBF7, 0.26), rgb(0x8FD0E6, 0.2));
}

/// The foam along the bottom of the screen, the ducks and the tap. The
/// bubbles rise from behind it.
pub fn draw_bath(g: &mut Shapes) {
    effects::backdrop(g, &BATH);
}

fn cell(tint: Tint) -> usize {
    match tint {
        Tint::Blue => 1,
        Tint::Pink => 2,
    }
}

/// One bubble of radius `r`. `wobble` from -1 to 1 squashes it, for a bubble
/// that was touched but did not pop.
pub fn draw_bubble(g: &mut Shapes, x: f32, y: f32, r: f32, tint: Tint, wobble: f32) {
    g.glow(x + 0.06 * r, y + 0.1 * r, 1.05 * r, 1.05 * r, rgb(0x10314A, 0.22));
    // It fills nine tenths of its picture.
    let (rx, ry) = (r / 0.9 * (1.0 + 0.09 * wobble), r / 0.9 * (1.0 - 0.09 * wobble));
    g.sprite(&BATH, cell(tint), x, y, rx, ry, 0.0, [1.0; 4]);
}

/// Where a bubble of radius `r` was, `k` from 0 when it popped to 1: a ring of
/// drops that spreads and falls.
pub fn draw_burst(g: &mut Shapes, x: f32, y: f32, r: f32, tint: Tint, k: f32) {
    let (fade, size) = (1.0 - k, r * (1.0 + 0.55 * k));
    let color = tint.colors().1;
    g.shine(x, y, 1.2 * r, 1.2 * r, rgb(0xFFFFFF, 0.5 * fade * fade));
    g.sprite(&BATH, GONE, x, y + 0.3 * r * k * k, size / 0.9, size / 0.9, 0.2 * k, [fade; 4]);
    for i in 0..9 {
        let a = i as f32 * 0.698 + chance(i + 40) * 0.5;
        let out = r * (0.7 + (0.5 + 0.5 * chance(i + 60)) * k);
        let drop = r * (0.05 + 0.06 * chance(i + 80)) * (1.0 - 0.5 * k);
        g.ball(x + a.cos() * out, y + a.sin() * out + 0.6 * r * k * k, drop, drop, 0.0, rgb(color, fade), 0.95);
    }
}

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    for (tint, x, y, r) in [(Tint::Blue, -92.0, -14.0, 28.0), (Tint::Pink, -20.0, -26.0, 24.0), (Tint::Blue, 40.0, -10.0, 32.0), (Tint::Pink, 112.0, -28.0, 25.0)] {
        g.sprite(&CARD, cell(tint), cx + x * u, cy + y * u, r / 0.9 * u, r / 0.9 * u, 0.0, [1.0; 4]);
    }
    effects::card(g, &CARD, cx, cy, u);
}

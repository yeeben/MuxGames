//! What Balloon Pump looks like: hot-air balloons on the edge of a canyon at
//! dawn, each with its player's face on it. `canyon.wgsl` has the canyon, a
//! balloon, a basket and a pump, which the host makes into pictures once.

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::effects;
use arcade_sdk::party::{self, Spot};
use arcade_sdk::{Shapes, rgb};

const WGSL: &str = include_str!("canyon.wgsl");
static CANYON: Art = Art::scene(
    "canyon",
    WGSL,
    (1600, 1616),
    &[Cell::picture(0, 0, 1600, 1000), Cell::model(0, 1016, 552, 600), Cell::model(568, 1016, 360, 360), Cell::model(944, 1016, 416, 260), Cell::model(944, 1292, 416, 260)],
);
static CARD: Art = Art::scene(
    "canyon card",
    WGSL,
    (760, 486),
    &[Cell::picture(0, 0, 760, 270), Cell::model(0, 286, 184, 200), Cell::model(200, 286, 120, 120), Cell::model(336, 286, 128, 80), Cell::model(480, 286, 128, 80)],
);
const BALLOON: usize = 1;
const BASKET: usize = 2;
const PUMP: usize = 3;

/// The sun coming up, over to the right.
const DAWN: [f32; 4] = [1.2, 1.04, 0.86, 0.5];

pub fn draw_canyon(g: &mut Shapes) {
    effects::backdrop(g, &CANYON);
}

/// Darker, for a menu to be read over.
pub fn dim(g: &mut Shapes) {
    g.fade_rect(0.0, 0.0, g.w, g.h, rgb(0x1E1024, 0.3), rgb(0x1E1024, 0.62));
}

/// One player's balloon, its basket and its pump.
pub struct Rig {
    /// The middle of the basket, and the ground it stands on.
    pub x: f32,
    pub ground: f32,
    /// How big the basket and the pump are: the basket is half this wide.
    pub size: f32,
    /// How far across the balloon is from its middle.
    pub r: f32,
    pub color: u32,
    /// The player's face, or where it would be if they were in view.
    pub face: Option<Option<Spot>>,
    /// 1 just after a step, fading to 0.
    pub push: f32,
    /// How far it has come up off the ground, once it is full.
    pub up: f32,
}

fn rig(g: &mut Shapes, art: &'static Art, rig: &Rig, now: f32) {
    let Rig { x, ground, size, r, color, face, push, up } = *rig;
    let sway = 0.02 * (now * 1.1 + x).sin() + 0.015 * push;
    let foot = (x + 0.62 * size, ground + 0.06 * size);
    let floor = ground - up;
    // The skirt is always as far over the basket; the balloon grows from it.
    let skirt = (x + 0.3 * size * sway, floor - 0.78 * size);
    let middle = (skirt.0 + r * 2.0 * sway, skirt.1 - 1.12 * r);
    g.glow(x + 0.03 * size, ground, 0.42 * size * (1.0 - 0.3 * (up / size).min(1.0)), 0.07 * size, rgb(0x2A0E08, 0.7));
    if up <= 0.0 {
        // The hose, from the pump along the ground and up into the skirt.
        let along = [(foot.0 - 0.16 * size, foot.1 - 0.05 * size), (x + 0.4 * size, foot.1 - 0.03 * size), (x + 0.33 * size, floor - 0.3 * size), (x + 0.24 * size, floor - 0.62 * size), (skirt.0 + 0.1 * r, skirt.1 - 0.03 * size)];
        for two in along.windows(2) {
            let fat = 0.028 * size * (1.0 + 0.35 * push);
            g.rod(two[0].0, two[0].1, two[1].0, two[1].1, fat, fat, rgb(0xF2702A, 1.0), 0.6);
        }
    }
    // The burner's flame, which roars with every step.
    let flame = 0.5 + 0.5 * push + 0.08 * (now * 23.0 + x).sin();
    let burner = floor - 0.62 * size;
    g.shine(x, burner - 0.1 * size, 0.3 * size * flame, 0.36 * size * flame, rgb(0xFF9A2E, 0.6));
    g.fade_ellipse(x, burner - 0.07 * size * flame, 0.035 * size, 0.12 * size * flame, 0.0, rgb(0xFFF0B0, 1.0), rgb(0xFF7A1E, 0.8));
    for side in [-1.0, 1.0] {
        g.rod(x + side * 0.23 * size, floor - 0.35 * size, skirt.0 + side * 0.25 * r, skirt.1, 0.009 * size, 0.009 * size, rgb(0xF0E2C0, 1.0), 0.1);
    }
    g.sprite_in(art, BASKET, x, floor - 0.35 * size, 0.36 * size, 0.36 * size, 0.0, [1.0; 4], DAWN);
    // It is 2.12 balloon widths from top to skirt, and a little of its
    // picture is left over all round.
    let (half, tall) = (r * 1.04, r * 1.04 * 600.0 / 552.0);
    g.sprite_in(art, BALLOON, middle.0, middle.1 + 0.06 * r, half * (1.0 + 0.03 * push), tall * (1.0 - 0.01 * push), sway, rgb(color, 1.0), DAWN);
    if let Some(face) = face {
        party::portrait(g, middle.0, middle.1 + 0.02 * r, 0.36 * r, color, face);
        g.arc(middle.0, middle.1 + 0.02 * r, 0.4 * r, 0.035 * r, 1.0, rgb(0xFFF1D0, 1.0));
    }
    let trodden = if push > 0.35 { 1 } else { 0 };
    g.glow(foot.0, foot.1, 0.3 * size, 0.05 * size, rgb(0x2A0E08, 0.7));
    g.sprite_in(art, PUMP + trodden, foot.0, foot.1 - 0.12 * size, 0.272 * size, 0.17 * size, 0.0, [1.0; 4], DAWN);
    if push > 0.0 && up <= 0.0 {
        // Dust, from being trodden on.
        for side in [-1.0, 1.0] {
            let far = 0.3 * size * (1.4 - 0.5 * push);
            g.glow(foot.0 + side * far, foot.1 - 0.05 * size, 0.13 * size, 0.07 * size, rgb(0xF7D3A0, 0.55 * push));
        }
    }
}

pub fn draw_rig(g: &mut Shapes, one: &Rig, now: f32) {
    rig(g, &CANYON, one, now);
}

fn three(x: f32, ground: f32, u: f32, colors: [u32; 3]) -> [Rig; 3] {
    [(0, -1.0, 0.8), (2, 1.0, 0.66), (1, 0.0, 1.0)].map(|(i, side, big): (usize, f32, f32)| Rig {
        x: x + side * 116.0 * u,
        ground: ground - 6.0 * side.abs() * u,
        size: 74.0 * u,
        r: 50.0 * big * u,
        color: colors[i],
        face: None,
        push: 0.0,
        up: 0.0,
    })
}

/// Three balloons, over the name of the game.
pub fn draw_emblem(g: &mut Shapes, cx: f32, ground: f32, u: f32, now: f32) {
    for one in three(cx, ground, u, [party::COLORS[0], party::COLORS[1], party::COLORS[3]]) {
        rig(g, &CANYON, &one, now);
    }
}

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    effects::card(g, &CARD, cx, cy, u);
    for one in three(cx, cy + 50.0 * u, 0.66 * u, [party::COLORS[0], party::COLORS[1], party::COLORS[3]]) {
        rig(g, &CARD, &one, 0.0);
    }
}

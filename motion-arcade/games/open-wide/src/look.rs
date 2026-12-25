//! What Open Wide looks like: a chrome diner at night, with a neon mouth over
//! the counter. `diner.wgsl` has the diner and the food, which the host makes
//! into pictures once. The fruit are the ones every game shares.

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::effects::{self, chance};
use arcade_sdk::{Shapes, fruit, mix, rgb};

use crate::Kind;

const WGSL: &str = include_str!("diner.wgsl");
static DINER: Art = Art::scene(
    "diner",
    WGSL,
    (1600, 1808),
    &[
        Cell::picture(0, 0, 1600, 1000),
        Cell::model(0, 1016, 388, 388),
        Cell::model(404, 1016, 388, 388),
        Cell::model(808, 1016, 388, 388),
        Cell::model(1212, 1016, 388, 388),
        Cell::model(0, 1420, 388, 388),
        Cell::model(404, 1420, 388, 388),
        Cell::model(808, 1420, 388, 388),
    ],
);
static CARD: Art = Art::scene(
    "diner card",
    WGSL,
    (760, 580),
    &[
        Cell::picture(0, 0, 760, 270),
        Cell::model(0, 286, 140, 140),
        Cell::model(152, 286, 140, 140),
        Cell::model(304, 286, 140, 140),
        Cell::model(456, 286, 140, 140),
        Cell::model(608, 286, 140, 140),
        Cell::model(0, 440, 140, 140),
        Cell::model(152, 440, 140, 140),
    ],
);

/// Neon, and one warm lamp.
const NEON: [f32; 4] = [1.1, 1.0, 1.05, 0.42];
const PINK: u32 = 0xFF4F9E;
/// What a gross thing smells like, if smells had colours.
const SICK: u32 = 0xA6D83A;

/// The light of the signs over the camera picture. It goes under everything.
pub fn draw_light(g: &mut Shapes) {
    let (w, h, u) = (g.w, g.h, g.unit());
    g.fade_rect(0.0, 0.0, w, h, rgb(0x3A1450, 0.4), rgb(0x101638, 0.26));
    g.shine(w / 2.0, 150.0 * u, 760.0 * u, 330.0 * u, rgb(PINK, 0.36));
}

/// The counter and the signs. `cheer` is 1 just after somebody eats, fading
/// to 0: the neon mouth glows.
pub fn draw_diner(g: &mut Shapes, now: f32, cheer: f32) {
    let u = g.unit();
    effects::backdrop(g, &DINER);
    let hum = 0.42 + 0.06 * (now * 2.3).sin() + 0.3 * cheer;
    g.shine(g.w / 2.0, 215.0 * u, 270.0 * u, 170.0 * u, rgb(PINK, hum));
}

fn cell(kind: Kind) -> Option<usize> {
    Some(match kind {
        Kind::Fruit(_) => return None,
        Kind::Burger => 1,
        Kind::Donut => 2,
        Kind::Fries => 3,
        Kind::Cookie => 4,
        Kind::Sock => 5,
        Kind::FishBone => 6,
        Kind::Bug => 7,
    })
}

fn thing(g: &mut Shapes, art: &'static Art, kind: Kind, x: f32, y: f32, r: f32, rot: f32) {
    match (kind, cell(kind)) {
        (Kind::Fruit(kind), _) => fruit::draw(g, kind, x, y, 1.15 * r, rot, false),
        (_, Some(cell)) => g.sprite_in(art, cell, x, y, 1.45 * r, 1.45 * r, rot, [1.0; 4], NEON),
        _ => {}
    }
}

/// One thing falling, centred on (`x`, `y`) with radius `r`.
pub fn draw_thing(g: &mut Shapes, kind: Kind, x: f32, y: f32, r: f32, rot: f32, now: f32) {
    let trail = if kind.is_gross() { SICK } else { 0xFFE6F2 };
    let (on, off) = (rgb(trail, 0.3), rgb(trail, 0.0));
    g.quad([(x - 0.45 * r, y - 3.6 * r), (x + 0.45 * r, y - 3.6 * r), (x - 0.8 * r, y), (x + 0.8 * r, y)], [off, off, on, on]);
    if kind.is_gross() {
        stink(g, x, y, r, now);
    }
    g.glow(x + 0.1 * r, y + 0.2 * r, 1.15 * r, 1.15 * r, rgb(0x12061E, 0.45));
    // Things to eat off a plate tip from side to side; the rest tumble.
    let rot = if matches!(kind, Kind::Burger | Kind::Fries) { 0.4 * rot.sin() } else { rot };
    thing(g, &DINER, kind, x, y, r, rot);
}

/// What comes off something that smells: green air, and three wavy lines.
fn stink(g: &mut Shapes, x: f32, y: f32, r: f32, now: f32) {
    g.glow(x, y, 2.0 * r, 2.0 * r, rgb(SICK, 0.42));
    for k in 0..3 {
        let from = x + (k as f32 - 1.0) * 0.62 * r;
        let at = |i: u32| (from + 0.13 * r * (i as f32 * 0.9 + k as f32 + now * 5.0).sin(), y - (0.8 + 0.13 * i as f32) * r);
        for i in 0..12 {
            let (a, b) = (at(i), at(i + 1));
            g.rod(a.0, a.1, b.0, b.1, 0.06 * r, 0.06 * r, rgb(SICK, 0.8 * (1.0 - i as f32 / 12.0)), 0.0);
        }
    }
}

/// The ring round a player's mouth, `r` across from its middle. It glows
/// while the mouth will eat, and jumps when it does: `chomp` goes from 1 to 0.
pub fn draw_mouth(g: &mut Shapes, x: f32, y: f32, r: f32, color: u32, eats: bool, chomp: f32) {
    let u = g.unit();
    let size = r * (1.0 + 0.25 * chomp);
    if eats {
        g.shine(x, y, 1.45 * size, 1.45 * size, rgb(color, 0.35 + 0.4 * chomp));
        g.arc(x, y, size, (6.0 + 4.0 * chomp) * u, 1.0, mix(rgb(color, 1.0), [1.0; 4], 0.3));
    } else {
        g.arc(x, y, size, 4.0 * u, 1.0, rgb(0xF5F7FA, 0.6));
    }
    if chomp > 0.0 {
        effects::splash(g, x, y, 2.2 * r, [0xF0B45E, 0xFFE6B0], chomp, 17);
    }
}

/// Somebody who has eaten something gross: green in the face, `k` from 1.
pub fn draw_sick(g: &mut Shapes, x: f32, y: f32, r: f32, k: f32) {
    g.fade_ellipse(x, y, r, 1.1 * r, 0.0, rgb(0x8BC34A, 0.2 * k), rgb(0x8BC34A, 0.6 * k));
    for i in 0..5 {
        let a = chance(i) * std::f32::consts::TAU + (1.0 - k) * 1.5;
        let far = r * (1.05 + 0.5 * (1.0 - k) + 0.2 * chance(i + 20));
        g.ball(x + a.cos() * far, y + a.sin() * far, 0.12 * r * k.sqrt(), 0.12 * r * k.sqrt(), 0.0, rgb(SICK, 0.8 * k), 0.8);
    }
}

/// The best of the menu, over the name of the game.
pub fn draw_emblem(g: &mut Shapes, cx: f32, cy: f32, u: f32, now: f32) {
    for (kind, x, y, r, turn) in [(Kind::Fries, -148.0, 6.0, 58.0, -0.12), (Kind::Burger, 0.0, 0.0, 74.0, -0.06), (Kind::Donut, 148.0, 4.0, 58.0, 0.2)] {
        let (x, y) = (cx + x * u, cy + (y + 5.0 * (now * 1.6 + x).sin()) * u);
        g.glow(x, y + 0.2 * r * u, 1.2 * r * u, 1.2 * r * u, rgb(0x12061E, 0.5));
        thing(g, &DINER, kind, x, y, r * u, turn);
    }
}

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    g.shine(cx, cy - 20.0 * u, 120.0 * u, 60.0 * u, rgb(PINK, 0.4));
    effects::card(g, &CARD, cx, cy, u);
    for (kind, x, y, r, turn) in [(Kind::Burger, -58.0, 0.0, 24.0, -0.12), (Kind::Fries, 4.0, 14.0, 21.0, 0.14), (Kind::Donut, 62.0, -4.0, 21.0, 0.3)] {
        let (x, y, r) = (cx + x * u, cy + y * u, r * u);
        g.glow(x, y + 0.2 * r, 1.25 * r, 1.25 * r, rgb(0x12061E, 0.5));
        thing(g, &CARD, kind, x, y, r, turn);
    }
}

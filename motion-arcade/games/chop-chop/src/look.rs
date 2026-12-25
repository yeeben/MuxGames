//! What Chop Chop looks like: the kitchen of a restaurant for rabbits, three
//! of whom have been waiting. `rabbits.wgsl` has the kitchen and everything
//! on its counter, which the host makes into pictures once.

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::effects::{self, chance};
use arcade_sdk::ui;
use arcade_sdk::{Shapes, rgb};

const WGSL: &str = include_str!("rabbits.wgsl");
static KITCHEN: Art = Art::scene(
    "kitchen",
    WGSL,
    (1600, 2042),
    &[
        Cell::picture(0, 0, 1600, 1000),
        Cell::model(0, 1016, 560, 560),
        Cell::model(0, 1592, 1100, 220),
        Cell::model(0, 1828, 1284, 214),
        Cell::model(1116, 1592, 280, 220),
        Cell::model(1300, 1828, 200, 200),
        Cell::model(576, 1016, 560, 420),
        Cell::model(1152, 1016, 440, 440),
    ],
);
static CARD: Art = Art::scene(
    "kitchen card",
    WGSL,
    (760, 660),
    &[
        Cell::picture(0, 0, 760, 270),
        Cell::model(0, 286, 180, 180),
        Cell::model(0, 482, 440, 88),
        Cell::model(0, 586, 420, 70),
        Cell::model(456, 482, 112, 88),
        Cell::model(584, 482, 80, 80),
        Cell::model(196, 286, 200, 150),
        Cell::model(412, 286, 180, 180),
    ],
);
const CLEAVER: usize = 1;
const SLAB: usize = 2;
const CARROT: usize = 3;
const LEAVES: usize = 4;
const SLICE: usize = 5;
const BOWL: usize = 6;
const POT: usize = 7;

/// Lamps over the counter.
const LAMPS: [f32; 4] = [1.14, 1.05, 0.93, 0.42];
/// The colours a carrot flies apart in.
const CHIPS: [u32; 2] = [0xFF8A1E, 0xFFC04A];
/// Where the menu on the wall is, down the screen.
const SLATE: f32 = 119.0;

/// The kitchen, and the rabbits.
pub fn draw_kitchen(g: &mut Shapes) {
    effects::backdrop(g, &KITCHEN);
}

/// Darker, for a menu to be read over.
pub fn dim(g: &mut Shapes) {
    g.fade_rect(0.0, 0.0, g.w, g.h, rgb(0x0A1614, 0.35), rgb(0x0A1614, 0.6));
}

/// The rest of the carrots and the soup, at the ends of the counter.
pub fn draw_soup(g: &mut Shapes, now: f32) {
    let (w, u) = (g.w, g.unit());
    let (bowl, pot) = (150.0 * u, w - 170.0 * u);
    g.glow(bowl, 760.0 * u, 170.0 * u, 34.0 * u, rgb(0x1E0C04, 0.6));
    g.sprite_in(&KITCHEN, BOWL, bowl, 662.0 * u, 214.0 * u, 160.5 * u, 0.0, [1.0; 4], LAMPS);
    for i in 0..6 {
        let t = (i as f32 / 6.0 + now * 0.16).fract();
        g.glow(pot + (30.0 * (t * 7.0 + now * 0.5).sin()) * u, (560.0 - 260.0 * t) * u, (60.0 + 56.0 * t) * u, (54.0 + 44.0 * t) * u, rgb(0xFFF4E6, 0.26 * (1.0 - t) * (t * 8.0).min(1.0)));
    }
    g.glow(pot, 762.0 * u, 150.0 * u, 34.0 * u, rgb(0x1E0C04, 0.6));
    g.sprite_in(&KITCHEN, POT, pot, 606.0 * u, 204.0 * u, 204.0 * u, 0.0, [1.0; 4], LAMPS);
}

/// Two lines in chalk on the menu, under how many carrots have been cut:
/// what they say, their colour, and whose they are.
pub fn draw_menu(g: &mut Shapes, carrots: &[(String, u32)], lines: [&str; 2], chalk: u32) {
    let (cx, u) = (g.w / 2.0 - 4.0 * g.unit(), g.unit());
    for (i, (text, color)) in carrots.iter().enumerate() {
        let x = cx + (i as f32 - (carrots.len() - 1) as f32 / 2.0) * 206.0 * u;
        ui::callout(g, x, SLATE * u, if carrots.len() > 1 { 3.0 } else { 4.2 } * u, text, *color, 1.0);
    }
    for (i, line) in lines.iter().enumerate() {
        g.text_centered(cx, (SLATE + 48.0 + 29.0 * i as f32) * u, 2.9 * u, line, rgb(chalk, 0.94));
    }
}

fn slice(g: &mut Shapes, art: &'static Art, x: f32, y: f32, r: f32, flat: f32, turn: f32, alpha: f32) {
    let half = r / 0.88;
    g.sprite_in(art, SLICE, x, y, half * flat, half, turn, [1.0, 1.0, 1.0, alpha], LAMPS);
}

/// A slice in the air, turning over as it goes.
pub fn draw_slice(g: &mut Shapes, x: f32, y: f32, r: f32, age: f32, alpha: f32) {
    slice(g, &KITCHEN, x, y, r, (0.35 + (age * 13.0).cos().abs()).min(1.0), age * 6.0, alpha);
}

fn slab(g: &mut Shapes, art: &'static Art, cx: f32, cy: f32, wide: f32) {
    // It fills nearly all of its picture, which is five times as wide as high.
    let half = wide / 1.96;
    g.glow(cx + 0.01 * wide, cy + 0.07 * wide, 0.56 * wide, 0.09 * wide, rgb(0x1E0C04, 0.65));
    g.sprite_in(art, SLAB, cx, cy, half, half / 5.0, 0.0, [1.0; 4], LAMPS);
}

/// A chopping board, the middle of it at (`cx`, `cy`), with `slices` slices
/// in rows along its front edge.
pub fn draw_board(g: &mut Shapes, cx: f32, cy: f32, wide: f32, slices: u32) {
    let u = g.unit();
    slab(g, &KITCHEN, cx, cy, wide);
    let (r, step) = (15.0 * u, 19.0 * u);
    let each = (wide * 0.84 / step) as u32;
    // The furthest row first, so that the nearest lies on top.
    for row in (0..3u32).rev() {
        for column in 0..slices.saturating_sub(row * each).min(each) {
            let i = row * each + column;
            let x = cx - wide * 0.42 + r + column as f32 * step + if row % 2 == 1 { 0.5 * step } else { 0.0 };
            let y = cy + wide * 0.052 - (15.0 * row as f32 - 5.0 * chance(i)) * u;
            g.ellipse(x + 2.0 * u, y + 0.5 * r, r, 0.5 * r, 0.0, rgb(0x3A1C08, 0.35));
            slice(g, &KITCHEN, x, y, r * (0.86 + 0.2 * chance(i + 90)), 1.0, chance(i + 40) * 6.0, 1.0);
        }
    }
}

fn carrot(g: &mut Shapes, art: &'static Art, left: f32, y: f32, thick: f32, end: Option<(f32, f32)>) {
    let long = 10.3 * thick;
    g.glow(left + 0.5 * end.map_or(long, |end| end.0 - left), y + 1.0 * thick, 0.56 * end.map_or(long, |end| end.0 - left), 0.5 * thick, rgb(0x3A1C08, 0.6));
    // The leaves grow out of its thick end, on the left.
    let (tall, wide) = (1.9 * thick, 1.9 * thick * 280.0 / 220.0);
    g.sprite_in(art, LEAVES, left - 0.62 * thick - 0.62 * wide, y - 0.3 * thick, wide, tall, 0.0, [1.0; 4], LAMPS);
    if let Some((x, _)) = end {
        g.set_clip(0, x, y, -1.0, 0.0);
    }
    // Its picture is six times as wide as high, and its thick end is five
    // sixths of the way from the middle to the left.
    let half = thick / 0.93;
    g.sprite_in(art, CARROT, left + 5.0 * half, y, 6.0 * half, half, 0.0, [1.0; 4], LAMPS);
    g.clear_clip(0);
    if let Some((x, r)) = end {
        // The cut end, seen a little from the side.
        slice(g, art, x, y, r, 0.42, 0.0, 1.0);
    }
}

/// A carrot lying on the board with its leaves to the left, `thick` there and
/// tapering to the right. Once some of it is off, `end` is where it is cut,
/// and how thick it is there.
pub fn draw_carrot(g: &mut Shapes, left: f32, y: f32, thick: f32, end: Option<(f32, f32)>) {
    carrot(g, &KITCHEN, left, y, thick, end);
}

/// Bits of carrot thrown up by a cut, `k` from 1 just after it to 0.
pub fn draw_chips(g: &mut Shapes, x: f32, y: f32, reach: f32, k: f32, seed: u32) {
    effects::splash(g, x, y, reach, CHIPS, k, 300 + seed);
}

fn cleaver(g: &mut Shapes, art: &'static Art, x: f32, edge: f32, size: f32, turn: f32) {
    g.sprite_in(art, CLEAVER, x + 0.2 * size, edge - 0.4 * size, size, size, turn, [1.0; 4], [1.08, 1.05, 1.02, 0.5]);
}

/// The cleaver with its edge at height `edge`, over `x`, `size` from the
/// middle of its picture to the side. `down` is 1 just after a chop, fading.
pub fn draw_cleaver(g: &mut Shapes, x: f32, edge: f32, size: f32, down: f32) {
    if down > 0.3 {
        // Where it has just come from.
        for k in 1..4 {
            let up = k as f32 * 0.17 * size;
            g.sprite_in(&KITCHEN, CLEAVER, x + 0.2 * size, edge - 0.4 * size - up, size, size, 0.06, [0.1 * down; 4], [1.0, 1.0, 1.0, 0.6]);
        }
    }
    cleaver(g, &KITCHEN, x, edge, size, 0.06 - 0.12 * (1.0 - down));
}

/// Where a player's hand is: brighter when it is ready to chop.
pub fn draw_hand(g: &mut Shapes, x: f32, y: f32, color: u32, ready: bool) {
    let u = g.unit();
    let alpha = if ready { 1.0 } else { 0.55 };
    g.shine(x, y, 84.0 * u, 84.0 * u, rgb(color, 0.6 * alpha));
    g.ball(x, y, 27.0 * u, 27.0 * u, 0.0, rgb(color, alpha), 0.9);
}

/// A carrot being cut, over the name of the game.
pub fn draw_emblem(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    slab(g, &KITCHEN, cx, cy + 34.0 * u, 560.0 * u);
    let (y, thick) = (cy + 4.0 * u, 35.0 * u);
    carrot(g, &KITCHEN, cx - 150.0 * u, y, thick, Some((cx + 40.0 * u, 24.0 * u)));
    for (i, lean) in [0.4f32, -0.5, 0.2].into_iter().enumerate() {
        slice(g, &KITCHEN, cx + (92.0 + 46.0 * i as f32) * u, y + (24.0 - 6.0 * lean) * u, (22.0 - 2.0 * i as f32) * u, 1.0, lean, 1.0);
    }
    cleaver(g, &KITCHEN, cx + 52.0 * u, y + 2.0 * u, 118.0 * u, 0.0);
}

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    effects::card(g, &CARD, cx, cy, u);
    slab(g, &CARD, cx, cy + 44.0 * u, 230.0 * u);
    let (y, thick) = (cy + 33.0 * u, 15.0 * u);
    carrot(g, &CARD, cx - 66.0 * u, y, thick, Some((cx + 24.0 * u, 10.0 * u)));
    for (i, lean) in [0.4f32, -0.5, 0.2].into_iter().enumerate() {
        slice(g, &CARD, cx + (44.0 + 19.0 * i as f32) * u, y + (9.0 - 3.0 * lean) * u, (10.0 - i as f32) * u, 1.0, lean, 1.0);
    }
    cleaver(g, &CARD, cx + 30.0 * u, y + 2.0 * u, 52.0 * u, 0.0);
}

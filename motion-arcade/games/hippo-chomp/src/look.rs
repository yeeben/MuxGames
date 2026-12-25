//! What Hippo Chomp looks like: a watering hole, and hippos in bathing caps.
//! `river.wgsl` has the water, its reeds and the two halves of a hippo's
//! head, which the host makes into pictures once.

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::effects;
use arcade_sdk::fruit::{self, Kind};
use arcade_sdk::{Shapes, mix, rgb};

const WGSL: &str = include_str!("river.wgsl");
static RIVER: Art = Art::scene("river", WGSL, (1600, 1576), &[Cell::picture(0, 0, 1600, 1000), Cell::model(0, 1016, 560, 560), Cell::model(576, 1016, 560, 560)]);
static CARD: Art = Art::scene("river card", WGSL, (760, 486), &[Cell::picture(0, 0, 760, 270), Cell::model(0, 286, 200, 200), Cell::model(216, 286, 200, 200)]);
const UPPER: usize = 1;
const LOWER: usize = 2;

/// Late in a hot afternoon.
const SUN: [f32; 4] = [1.08, 1.04, 0.97, 0.38];

/// Warm light over the camera picture, green where the water throws it back.
pub fn draw_light(g: &mut Shapes) {
    g.fade_rect(0.0, 0.0, g.w, g.h, rgb(0xFFE6A8, 0.18), rgb(0x3FA08A, 0.24));
}

/// The water, the reeds and the bird.
pub fn draw_river(g: &mut Shapes) {
    effects::backdrop(g, &RIVER);
}

/// A hippo's head in two halves: the top jaw on `top` and the bottom one on
/// `bottom`, with `axis` the way from the bottom one to the top one. `size`
/// is the player's shoulder width.
#[derive(Clone, Copy)]
pub struct Head {
    pub top: (f32, f32),
    pub bottom: (f32, f32),
    pub axis: (f32, f32),
    pub size: f32,
    pub color: u32,
}

impl Head {
    /// Half the width of a jaw's picture.
    fn half(&self) -> f32 {
        0.82 * self.size
    }

    /// The point `a` across and `b` up from `from`, in halves of a jaw's picture.
    fn at(&self, from: (f32, f32), a: f32, b: f32) -> (f32, f32) {
        let (r, axis) = (self.half(), self.axis);
        (from.0 + (-axis.1 * a + axis.0 * b) * r, from.1 + (axis.0 * a + axis.1 * b) * r)
    }

    /// How far apart the jaws are.
    fn gap(&self) -> f32 {
        (self.top.0 - self.bottom.0).hypot(self.top.1 - self.bottom.1)
    }
}

/// The inside of the mouth, which goes behind the fruit.
pub fn draw_mouth(g: &mut Shapes, head: &Head) {
    let r = head.half();
    let middle = ((head.top.0 + head.bottom.0) / 2.0, (head.top.1 + head.bottom.1) / 2.0);
    let deep = head.gap() / 2.0 + 0.8 * r;
    g.glow(middle.0 + 0.1 * r, middle.1 + 0.2 * r, 1.1 * r, deep.max(r), rgb(0x0A2018, 0.45));
    let (back, front) = (rgb(0x7A1428, 1.0), rgb(0xB8344A, 1.0));
    g.quad([head.at(head.top, -0.6, 0.1), head.at(head.top, 0.6, 0.1), head.at(head.bottom, -0.6, -0.1), head.at(head.bottom, 0.6, -0.1)], [back, back, front, front]);
    let dark = (0.34 * head.gap()).min(0.6 * r);
    g.glow(middle.0, middle.1, 1.5 * dark, 1.5 * dark, rgb(0x2A0410, 0.85));
}

fn jaws(g: &mut Shapes, art: &'static Art, head: &Head) {
    let r = head.half();
    let rot = head.axis.0.atan2(-head.axis.1);
    // The corners of the mouth: folds of cheek that stretch as it opens.
    let skin = mix(rgb(0xB58F9C, 1.0), rgb(head.color, 1.0), 0.22);
    for side in [-1.0, 1.0] {
        let (top, bottom) = (head.at(head.top, side * 0.62, 0.1), head.at(head.bottom, side * 0.6, -0.1));
        let half_way = ((head.top.0 + head.bottom.0) / 2.0, (head.top.1 + head.bottom.1) / 2.0);
        let middle = head.at(half_way, side * 0.52, 0.0);
        g.rod(top.0, top.1, middle.0, middle.1, 0.13 * r, 0.1 * r, skin, 0.4);
        g.rod(middle.0, middle.1, bottom.0, bottom.1, 0.1 * r, 0.13 * r, skin, 0.4);
    }
    let tint = rgb(head.color, 1.0);
    let (low, high) = (head.at(head.bottom, 0.0, -0.16), head.at(head.top, 0.0, 0.22));
    g.sprite_in(art, LOWER, low.0, low.1, r, r, rot, tint, SUN);
    g.sprite_in(art, UPPER, high.0, high.1, r, r, rot, tint, SUN);
}

/// The jaws themselves, which go in front of it.
pub fn draw_jaws(g: &mut Shapes, head: &Head) {
    jaws(g, &RIVER, head);
}

/// A fruit, floating by to the right when `way` is 1 and to the left at -1.
pub fn draw_fruit(g: &mut Shapes, kind: Kind, x: f32, y: f32, r: f32, rot: f32, way: f32) {
    let u = g.unit();
    for k in 0..3 {
        let (at, long) = (y + (k as f32 - 1.0) * 0.36 * r, 32.0 + 14.0 * (k % 2) as f32);
        g.line(x - way * 1.3 * r, at, x - way * (1.3 * r + long * u), at, 3.0 * u, rgb(0xFFFFFF, 0.4));
    }
    fruit::draw(g, kind, x, y, r, rot, false);
}

/// The ring round what a chomp would eat, `reach` from its middle: bright
/// when the hands have been far enough apart, and drawn in by a bite, whose
/// `bite` goes from 1 to 0.
pub fn draw_reach(g: &mut Shapes, x: f32, y: f32, reach: f32, ready: bool, bite: f32) {
    let u = g.unit();
    if bite > 0.0 {
        effects::sparks(g, x, y, 0.95 * reach, 1.35 * reach, 0xFFD54A, bite, 77);
    } else {
        let (color, alpha) = if ready { (0x7CE05A, 0.75) } else { (0xF5F7FA, 0.35) };
        g.arc(x, y, reach, 4.0 * u, 1.0, rgb(color, alpha));
    }
}

fn eating(g: &mut Shapes, art: &'static Art, x: f32, y: f32, size: f32, gap: f32) {
    let head = Head { top: (x, y - gap / 2.0), bottom: (x, y + gap / 2.0), axis: (0.0, -1.0), size, color: 0x4D8DFF };
    draw_mouth(g, &head);
    fruit::draw(g, Kind::Watermelon, x, y, 0.42 * gap, 0.3, false);
    jaws(g, art, &head);
}

/// A hippo with its mouth full, over the name of the game.
pub fn draw_emblem(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    for (kind, x, y, turn) in [(Kind::Lemon, -210.0, 10.0, 0.4), (Kind::Apple, -122.0, 30.0, -0.2), (Kind::Peach, 122.0, 30.0, 0.2), (Kind::Pineapple, 212.0, 4.0, 0.5)] {
        fruit::draw(g, kind, cx + x * u, cy + y * u, 34.0 * u, turn, false);
    }
    eating(g, &RIVER, cx, cy + 14.0 * u, 88.0 * u, 80.0 * u);
}

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    eating(g, &CARD, cx - 30.0 * u, cy - 2.0 * u, 50.0 * u, 42.0 * u);
    fruit::draw(g, Kind::Orange, cx + 44.0 * u, cy + 4.0 * u, 15.0 * u, 0.0, false);
    fruit::draw(g, Kind::Lemon, cx + 90.0 * u, cy - 14.0 * u, 14.0 * u, 0.4, false);
    effects::card(g, &CARD, cx, cy, u);
}

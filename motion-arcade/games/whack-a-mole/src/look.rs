//! What Whack-a-Mole looks like: moles in golfing jumpers have dug up the
//! eighteenth green. `green.wgsl` has the green, the moles, their holes and
//! the mallet, which the host makes into pictures once.

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::effects;
use arcade_sdk::{Shapes, rgb};

const WGSL: &str = include_str!("green.wgsl");
static GREEN: Art = Art::scene(
    "green",
    WGSL,
    (1600, 2048),
    &[
        Cell::picture(0, 0, 1600, 1000),
        Cell::model(1312, 1016, 288, 288),
        Cell::model(0, 1016, 312, 936),
        Cell::model(328, 1016, 312, 936),
        Cell::model(656, 1016, 312, 936),
        Cell::model(984, 1016, 312, 936),
        Cell::model(1312, 1320, 288, 288),
        Cell::model(1312, 1624, 288, 288),
        Cell::model(1312, 1920, 128, 128),
    ],
);
static CARD: Art = Art::scene(
    "green card",
    WGSL,
    (760, 660),
    &[
        Cell::picture(0, 0, 760, 270),
        Cell::model(500, 286, 112, 112),
        Cell::model(0, 286, 115, 345),
        Cell::model(125, 286, 115, 345),
        Cell::model(250, 286, 115, 345),
        Cell::model(375, 286, 115, 345),
        Cell::model(500, 414, 112, 112),
        Cell::model(500, 542, 112, 112),
        Cell::model(628, 286, 64, 64),
    ],
);
const MALLET: usize = 1;
const MOLE: usize = 2;
const GOLDEN: usize = 4;
const FAR_EARTH: usize = 6;
const NEAR_EARTH: usize = 7;
const PAW: usize = 8;

/// A bright morning.
const MORNING: [f32; 4] = [1.12, 1.05, 0.92, 0.35];
/// The colours the moles' jumpers come in. The golden one's is always gold.
const WOOL: [u32; 4] = [0x2F8F5B, 0x3C7FC4, 0xC8452F, 0x7B55C8];

/// Sunlight over the camera picture, and the green along the bottom.
pub fn draw_green(g: &mut Shapes) {
    let (w, h) = (g.w, g.h);
    g.fade_rect(0.0, 0.0, w, h, rgb(0xBFE6FF, 0.12), rgb(0xFFE7A0, 0.16));
    effects::backdrop(g, &GREEN);
}

/// How one mole looks.
pub struct Mole {
    /// The middle of its face, and where its hole is, down the screen.
    pub x: f32,
    pub face: f32,
    pub ground: f32,
    /// Half the width of its picture. The mole is seven tenths of that.
    pub half: f32,
    pub golden: bool,
    pub bopped: bool,
    /// Which jumper it is wearing.
    pub wool: usize,
    /// How much of the earth round its hole has been thrown up, 0 to 1, and
    /// whether it has its paws on the edge.
    pub heap: f32,
    pub paws: bool,
}

fn mole(g: &mut Shapes, art: &'static Art, m: &Mole) {
    let (x, size) = (m.x, 1.24 * m.half);
    // The earth is thrown up out of the ground, so it grows from the ground.
    let (earth, tall) = (m.ground + 0.2 * size * (1.0 - m.heap), size * m.heap.max(0.05));
    g.glow(x, m.ground + 0.2 * size, 1.1 * size, 0.5 * size, rgb(0x10200A, 0.5 * m.heap));
    g.sprite_in(art, FAR_EARTH, x, earth, size, tall, 0.0, [1.0; 4], MORNING);
    // Only what is above the near edge of the hole can be seen.
    g.set_clip(0, x, m.ground + 0.16 * size, 0.0, -1.0);
    let cell = if m.golden { GOLDEN } else { MOLE } + m.bopped as usize;
    let wool = if m.golden { 0xE0A81E } else { WOOL[m.wool % WOOL.len()] };
    // The face is 2.03 half widths above the middle of its tall picture.
    g.sprite_in(art, cell, x, m.face + 2.03 * m.half, m.half, 3.0 * m.half, 0.0, rgb(wool, 1.0), MORNING);
    g.clear_clip(0);
    g.sprite_in(art, NEAR_EARTH, x, earth, size, tall, 0.0, [1.0; 4], MORNING);
    if m.paws {
        for side in [-1.0f32, 1.0] {
            g.sprite_in(art, PAW, x + side * 0.72 * m.half, m.ground + 0.2 * size, side * 0.34 * m.half, 0.34 * m.half, 0.0, [1.0; 4], MORNING);
        }
    }
}

/// A mole in its hole, with the earth it has thrown up behind and in front.
pub fn draw_mole(g: &mut Shapes, m: &Mole) {
    mole(g, &GREEN, m);
}

/// The stars a mole sees, `k` from 1 when it is hit down to 0.
pub fn draw_stars(g: &mut Shapes, x: f32, y: f32, r: f32, k: f32) {
    effects::sparks(g, x, y, 1.1 * r, 2.1 * r, 0xFFD54A, k, 5);
}

fn mallet(g: &mut Shapes, art: &'static Art, x: f32, y: f32, size: f32, rot: f32) {
    // Its head is up and to the left of the middle of its picture.
    let (sin, cos) = rot.sin_cos();
    let (dx, dy) = (0.22 * size, 0.358 * size);
    g.sprite_in(art, MALLET, x + dx * cos - dy * sin, y + dx * sin + dy * cos, size, size, rot, [1.0; 4], MORNING);
}

/// A croquet mallet with its head on (`x`, `y`), `size` from the middle of its
/// picture to the edge. `swing` is 1 just after a hit, fading to 0.
pub fn draw_mallet(g: &mut Shapes, x: f32, y: f32, size: f32, swing: f32) {
    let rot = 0.22 - 0.75 * swing;
    g.glow(x + 0.14 * size, y + 0.27 * size, 0.8 * size, 0.65 * size, rgb(0x10200A, 0.4));
    mallet(g, &GREEN, x, y, size, rot);
}

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    effects::card(g, &CARD, cx, cy, u);
    for (n, (dx, up, golden)) in [(-84.0, 34.0, false), (4.0, 42.0, false), (92.0, 38.0, true)].into_iter().enumerate() {
        let ground = cy + 42.0 * u;
        mole(g, &CARD, &Mole { x: cx + dx * u, face: ground - up * u, ground, half: 30.0 * u, golden, bopped: n == 1, wool: n, heap: 1.0, paws: true });
    }
    mallet(g, &CARD, cx - 8.0 * u, cy - 24.0 * u, 34.0 * u, 0.0);
}

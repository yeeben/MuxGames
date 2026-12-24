//! What Hurdles looks like: a farm at the end of a summer's day. The runners
//! are children in animal suits and wellingtons, the hurdles are barn gates,
//! and hay, sunflowers and curious livestock go by on both sides.
//!
//! Nothing here changes how the game plays. `farm.wgsl` has the shapes of
//! everything solid, which the host makes into pictures once.

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::party::{self, Spot};
use arcade_sdk::{Grain, Shapes, mix, rgb, shade};

pub static ART: Art = Art::new("farm", include_str!("farm.wgsl"), (2048, 2112), &CELLS);
const CELLS: [Cell; 19] = [
    // The view past the end of the track.
    Cell::picture(0, 0, 2048, 512),
    // The hoods of the four suits (a cow, a pig, a sheep, a hen), then their backs.
    Cell::model(832, 1344, 384, 384),
    Cell::model(1216, 1344, 384, 384),
    Cell::model(1600, 1344, 384, 384),
    Cell::model(0, 1536, 384, 384),
    Cell::model(384, 1536, 320, 320),
    Cell::model(704, 1728, 320, 320),
    Cell::model(1024, 1728, 320, 320),
    Cell::model(1344, 1728, 320, 320),
    // A gate, and one knocked down.
    Cell::model(1056, 960, 832, 384),
    Cell::model(0, 1152, 832, 384),
    // Beside the track, in the order of `THINGS`.
    Cell::model(1664, 1728, 288, 288),
    Cell::model(832, 512, 224, 512),
    Cell::model(1056, 512, 448, 448),
    Cell::model(384, 1856, 224, 224),
    Cell::model(0, 512, 448, 640),
    Cell::model(448, 512, 384, 512),
    Cell::model(0, 1920, 192, 192),
    Cell::model(192, 1920, 160, 160),
];
const VIEW: usize = 0;
const HOODS: usize = 1;
const BACKS: usize = 5;
const GATE: usize = 9;
const FALLEN: usize = 10;
const SUNFLOWER: usize = 12;
const CHICKEN: usize = 14;
const TREE: usize = 15;
const TUFT: usize = 18;

/// What stands beside the track: its picture, how tall it is and how far
/// from the edge of the track, both in lane widths, and how often it comes.
const THINGS: [(usize, f32, f32, u32); 7] =
    [(11, 0.52, 0.55, 5), (SUNFLOWER, 0.86, 0.5, 8), (13, 0.62, 0.75, 4), (CHICKEN, 0.3, 0.45, 4), (TREE, 2.3, 1.7, 7), (16, 1.05, 0.8, 1), (17, 0.26, 0.45, 4)];

/// The light at the end of the day.
pub const EVENING: [f32; 4] = [1.08, 1.0, 0.9, 0.35];
const HAZE: u32 = 0xF2D49B;
const DIRT: [u32; 2] = [0xB9824A, 0x8A5A2E];
const GRASS: [u32; 2] = [0x86A93A, 0x3F7424];
const WELLIES: u32 = 0xF2B21B;

/// The view down the track: the hurdles come from the horizon towards the
/// runners, who are seen from behind, side by side, one lane each.
pub struct View {
    /// The middle of the track, the height of the horizon, and the height of
    /// the line the runners' feet are on, in pixels.
    pub cx: f32,
    pub horizon: f32,
    pub near: f32,
    /// How wide a lane is at the runners' feet.
    pub lane_w: f32,
    pub lanes: usize,
}

/// How quickly things shrink with distance: something one hurdle's approach
/// ahead looks a quarter of the size it does at the runners' feet.
const DEPTH: f32 = 3.0;
/// How far ahead a hurdle can be seen, so the next two or three are in view.
pub const SIGHT: f32 = 3.2;
/// How far ahead anything else can.
const FAR: f32 = 7.0;
/// How tall a hurdle is, as a share of its width.
pub const HURDLE_HEIGHT: f32 = 0.42;

impl View {
    pub fn new(w: f32, h: f32, lanes: usize) -> Self {
        let u = h / 900.0;
        let lanes = lanes.max(1);
        let lane_w = (0.92 * w / lanes as f32).min(if lanes == 1 { 400.0 } else { 330.0 } * u);
        Self { cx: w / 2.0, horizon: 0.3 * h, near: 0.8 * h, lane_w, lanes }
    }

    /// How big something `ahead` lane lengths in front of the runners looks,
    /// against the same thing at their feet. Things just behind them look
    /// bigger, and soon slide off the bottom of the screen.
    pub fn scale(&self, ahead: f32) -> f32 {
        1.0 / (1.0 + DEPTH * ahead).max(0.35)
    }

    /// Where on screen the ground is, `across` lane widths from the middle
    /// of the track and `ahead` lane lengths in front of the runners.
    pub fn ground(&self, across: f32, ahead: f32) -> (f32, f32) {
        let scale = self.scale(ahead);
        (self.cx + across * self.lane_w * scale, self.horizon + (self.near - self.horizon) * scale)
    }

    /// How far across the middle of a lane is.
    pub fn lane(&self, lane: usize) -> f32 {
        lane as f32 - (self.lanes as f32 - 1.0) / 2.0
    }

    /// Ground between two distances across and two scales, for `surface`:
    /// its corners, and where they are on the ground `run` lengths along.
    fn stretch(&self, left: f32, right: f32, from: f32, to: f32, run: f32) -> ([(f32, f32); 4], [[f32; 3]; 4]) {
        let corners = [(left, from), (right, from), (left, to), (right, to)];
        let at = corners.map(|(across, scale)| (self.cx + across * self.lane_w * scale, self.horizon + (self.near - self.horizon) * scale));
        (at, corners.map(|(across, scale)| [across * scale, (1.0 - scale) / DEPTH + run * scale, scale]))
    }
}

/// A number from 0 to 1 that is always the same for the same `n`.
fn chance(n: i32) -> f32 {
    let mut x = (n as u32).wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x = (x ^ (x >> 15)).wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35);
    ((x ^ (x >> 16)) & 0xFFFF) as f32 / 65535.0
}

/// How much of the evening haze lies over something at `scale`.
fn hazed(color: [f32; 4], scale: f32) -> [f32; 4] {
    mix(color, rgb(HAZE, color[3]), 0.62 * (1.0 - scale * 4.0).clamp(0.0, 1.0))
}

/// Something standing on the ground: its picture with its foot at
/// (`x`, `foot`), `tall` pixels high.
fn stand(g: &mut Shapes, cell: usize, x: f32, foot: f32, tall: f32, rot: f32, flip: bool, tint: [f32; 4], light: [f32; 4]) {
    let hh = tall / 2.0;
    let hw = hh * CELLS[cell].w as f32 / CELLS[cell].h as f32 * if flip { -1.0 } else { 1.0 };
    // Turned about its foot, not its middle.
    let (sin, cos) = rot.sin_cos();
    g.sprite_in(&ART, cell, x + sin * hh, foot - cos * hh, hw, hh, rot, tint, light);
}

/// The sky and the hills, the grass and the track running away to them, and
/// everything beside it. `now` keeps the animals moving.
pub fn draw_farm(g: &mut Shapes, view: &View, run: f32, now: f32) {
    let (w, h) = (g.w, g.h);
    // The picture's horizon is 0.07 of its height from its foot.
    let tall = (w / 4.0).max(view.horizon * 1.2);
    g.sprite(&ART, VIEW, view.cx, view.horizon - 0.43 * tall, tall * 2.0, tall / 2.0, 0.0, [1.0; 4]);

    let half = view.lanes as f32 / 2.0;
    let near = (h - view.horizon) / (view.near - view.horizon);
    let side = w / 2.0 / view.lane_w;
    let lawn = Grain { soft: 0.6, fine: 0.6, streak: 0.0, pebble: 0.25 };
    let earth = Grain { soft: 0.55, fine: 0.4, streak: 0.0, pebble: 0.24 };
    // Each in three pieces: the haze is all in the furthest part.
    for (from, to) in [(0.0, 0.08), (0.08, 0.3), (0.3, near)] {
        let tone = |c: u32| {
            let (a, b) = (hazed(rgb(c, 1.0), from), hazed(rgb(c, 1.0), to));
            [a, a, b, b]
        };
        // The grass fills the width of the screen, so its edges are not
        // lines that run to the horizon.
        let y = |scale: f32| view.horizon + (view.near - view.horizon) * scale;
        let at = [(0.0, y(from)), (w, y(from)), (0.0, y(to)), (w, y(to))];
        let uv = |x: f32, scale: f32| [x, (1.0 - scale) / DEPTH + run * scale, scale];
        g.surface(at, [uv(-side, from), uv(side, from), uv(-side, to), uv(side, to)], tone(GRASS[0]), tone(GRASS[1]), lawn, (1.3, 0.2), false);
        let (at, uvw) = view.stretch(-half - 0.1, half + 0.1, from, to, run);
        g.surface(at, uvw, tone(DIRT[0]), tone(DIRT[1]), earth, (1.0, 0.16), false);
    }
    // Where the track was raked, in bands that slide towards the runners.
    const BAND: f32 = 0.2;
    let first = ((run - 0.09) / BAND).floor() as i32;
    for band in first..first + 14 {
        let (start, end) = (band as f32 * BAND - run, (band as f32 + 0.5) * BAND - run);
        let (from, to) = (view.scale(end), view.scale(start.max(-0.096)));
        if end < -0.095 {
            continue;
        }
        let (at, _) = view.stretch(-half - 0.1, half + 0.1, from, to, 0.0);
        let dark = |scale: f32| rgb(0x4A2A10, 0.15 * (scale * 5.0).min(1.0));
        g.quad(at, [dark(from), dark(from), dark(to), dark(to)]);
        // And mown stripes on the grass, twice as long.
        if band.rem_euclid(2) == 0 {
            let (from, to) = (view.scale(end + BAND / 2.0), to);
            let y = |scale: f32| view.horizon + (view.near - view.horizon) * scale;
            for (inner, outer) in [(-half - 0.1, 0.0), (half + 0.1, w)] {
                let x = |scale: f32| view.cx + inner * view.lane_w * scale;
                let light = |scale: f32| rgb(0xE6F08A, 0.1 * (scale * 5.0).min(1.0));
                g.quad([(x(from), y(from)), (outer, y(from)), (x(to), y(to)), (outer, y(to))], [light(from), light(from), light(to), light(to)]);
            }
        }
    }
    // Chalk lines between the lanes, worn in places.
    let chalk = Grain { soft: 0.5, fine: 0.5, streak: 0.0, pebble: 0.3 };
    for line in 0..=view.lanes {
        let across = line as f32 - half;
        for (from, to) in [(0.03, 0.2), (0.2, near)] {
            let (at, mut uvw) = view.stretch(across - 0.016, across + 0.016, from, to, run);
            // No thinner than a line can be seen.
            let mut at = at;
            for i in [0, 2] {
                let thin = (1.6 - (at[i + 1].0 - at[i].0)).max(0.0) / 2.0;
                (at[i].0, at[i + 1].0) = (at[i].0 - thin, at[i + 1].0 + thin);
                (uvw[i][0], uvw[i + 1][0]) = (-uvw[i][2], uvw[i + 1][2]);
            }
            let (white, worn) = (rgb(0xFFF9EA, 0.95), rgb(0xF4E3C4, 0.45));
            g.surface(at, uvw, [white; 4], [worn; 4], chalk, (9.0, 0.3), true);
        }
    }
    g.shine(0.04 * w, view.horizon * 0.72, 0.62 * w, 0.75 * h, rgb(0xFFB04A, 0.24));
    draw_sides(g, view, run, now);
}

/// The fences on both sides, and everything beyond them, far things first.
fn draw_sides(g: &mut Shapes, view: &View, run: f32, now: f32) {
    const STEP: f32 = 0.16;
    let (w, u, half) = (g.w, g.unit(), view.lanes as f32 / 2.0);
    let all: u32 = THINGS.iter().map(|thing| thing.3).sum();
    let fence = half + 0.36;
    let first = ((run - 0.1) / STEP).ceil() as i32;
    for k in (first..first + (FAR / STEP) as i32).rev() {
        let ahead = k as f32 * STEP - run;
        let scale = view.scale(ahead);
        let light = {
            let haze = 0.5 * (1.0 - scale * 5.0).clamp(0.0, 1.0);
            let warm = mix([EVENING[0], EVENING[1], EVENING[2], 1.0], rgb(HAZE, 1.0), haze * 0.6);
            [warm[0] + 0.35 * haze, warm[1] + 0.3 * haze, warm[2] + 0.2 * haze, EVENING[3]]
        };
        for (n, side) in [(0, -1.0f32), (1, 1.0)] {
            // One of the things, more or less often.
            let seed = k * 2 + n;
            let mut pick = (chance(seed) * all as f32 * 1.12) as u32;
            let thing = THINGS.iter().enumerate().find(|(_, thing)| {
                let found = pick < thing.3;
                pick = pick.saturating_sub(thing.3);
                found
            });
            if let Some((_, &(cell, tall, out, _))) = thing {
                let across = side * (half + out + 0.3 + chance(seed + 7919) * 1.7);
                let (x, y) = view.ground(across, ahead);
                let size = view.lane_w * scale;
                let tall = tall * size * (0.85 + 0.35 * chance(seed + 104_729));
                if x > -tall && x < w + tall {
                    let sway = match cell {
                        SUNFLOWER => 0.05 * (now * 1.3 + seed as f32).sin(),
                        // Pecking, now and then.
                        CHICKEN => -0.5 * (now * 2.1 + seed as f32 * 1.7).sin().max(0.6) + 0.3,
                        _ => 0.0,
                    };
                    let foot = y + 0.03 * tall;
                    g.glow(x + 0.24 * tall, y, 0.55 * tall, 0.1 * tall, rgb(0x1E2A08, 0.55));
                    stand(g, cell, x, foot, tall, sway, chance(seed + 31) > 0.5, [1.0; 4], light);
                }
            }
            // The fence: a post, and rails to the next one along.
            let (x, y) = view.ground(side * fence, ahead);
            if x < -60.0 * u || x > w + 60.0 * u {
                continue;
            }
            let (nx, ny) = view.ground(side * fence, ahead + STEP);
            let (size, next) = (view.lane_w * scale, view.lane_w * view.scale(ahead + STEP));
            let wood = |c: u32| hazed(rgb(c, 1.0), scale * 1.6);
            for (at, thick) in [(0.13, 0.035), (0.25, 0.035)] {
                let (a, b) = ((y - (at + thick) * size, y - at * size), (ny - (at + thick) * next, ny - at * next));
                g.quad([(nx, b.0), (x, a.0), (nx, b.1), (x, a.1)], [wood(0xD3A976), wood(0xD3A976), wood(0x6E4826), wood(0x6E4826)]);
            }
            let (thick, tall) = (0.026 * size, 0.33 * size);
            g.glow(x + 1.6 * thick, y, 3.4 * thick, 0.9 * thick, rgb(0x1E2A08, 0.6));
            g.quad([(x - thick, y - tall), (x + thick, y - tall), (x - thick, y), (x + thick, y)], [wood(0xE0B884), wood(0x8A5E36), wood(0x9A6C40), wood(0x54351B)]);
            // Grass along the edge of the track.
            if scale > 0.12 {
                let (x, y) = view.ground(side * (half + 0.12 + 0.05 * chance(seed + 11)), ahead + 0.5 * STEP * chance(seed + 3));
                stand(g, TUFT, x, y + 0.01 * size, 0.14 * size, 0.0, n == 0, [1.0; 4], light);
            }
        }
    }
}

/// The finish: squares of flour across the track, and a banner over it.
pub fn draw_finish(g: &mut Shapes, view: &View, ahead: f32) {
    let size = view.lane_w * view.scale(ahead);
    let across = view.lanes as f32;
    let (left, y) = view.ground(-across / 2.0, ahead);
    let squares = view.lanes * 8;
    let side = size / 8.0;
    let check = |on: bool| if on { rgb(0xFFF8E8, 0.95) } else { rgb(0x2A1C12, 0.9) };
    for square in 0..squares * 2 {
        let (column, row) = (square % squares, square / squares);
        g.rect(left + column as f32 * side, y - (2 - row) as f32 * side * 0.5, side + 0.5, side * 0.5 + 0.5, check((column + row) % 2 == 0));
    }
    let (wide, top) = (across * size + 0.3 * size, y - 1.55 * size.max(0.0));
    let x = view.cx - wide / 2.0;
    for post in [x, x + wide] {
        g.rod(post, y, post, top - 0.06 * size, 0.045 * size, 0.04 * size, rgb(0x9A6A3C, 1.0), 0.15);
    }
    let deep = 0.34 * size;
    g.soft_rrect(x, top + 0.03 * size, wide, deep, 0.02 * size, 0.06 * size, rgb(0x000000, 0.35));
    g.fade_rect(x, top, wide, deep, rgb(0xE24A34, 1.0), rgb(0xA62318, 1.0));
    for column in 0..squares {
        g.rect(x + column as f32 * wide / squares as f32, top + deep, wide / squares as f32 + 0.5, 0.07 * size, check(column % 2 == 0));
    }
    let px = (0.75 * deep / 7.0).min(0.8 * wide / Shapes::title_width(1.0, "FINISH"));
    g.title(view.cx, top + deep / 2.0 - 3.5 * px, px, "FINISH", rgb(0xFFFFFF, 1.0), rgb(0xFFE3A6, 1.0), rgb(0x5A120C, 1.0));
}

/// A hurdle seen from the front: a barn gate standing on the ground at (`x`,
/// `ground`), `wide` across. One that was hit lies in pieces.
pub fn draw_hurdle(g: &mut Shapes, x: f32, ground: f32, wide: f32, knocked: bool) {
    // The gate reaches these shares of the way across and up its picture.
    const WIDE: f32 = 2.12 / 2.167;
    const FOOT: f32 = 0.98;
    const TOP: f32 = 0.955;
    let hw = wide / 2.0 / WIDE;
    if knocked {
        g.glow(x + 0.05 * wide, ground, 0.62 * wide, 0.1 * wide, rgb(0x2A1405, 0.5));
        g.sprite_in(&ART, FALLEN, x, ground - 0.02 * wide, hw, hw * 0.42, 0.0, [1.0; 4], EVENING);
        return;
    }
    // Its shadow: a dark line where it stands, and a soft one behind it.
    g.glow(x + 0.06 * wide, ground - 0.005 * wide, 0.6 * wide, 0.055 * wide, rgb(0x2A1405, 0.7));
    let hh = wide * HURDLE_HEIGHT / (FOOT + TOP);
    g.sprite_in(&ART, GATE, x, ground - hh * FOOT, hw, hh, 0.0, [1.0; 4], [1.12, 1.06, 0.98, 0.35]);
}

/// The colours of a suit's sleeves and paws, by player.
const FUR: [(u32, u32); party::MOST] = [(0xF6EFE2, 0x3A302B), (0xFBAABA, 0xE9788F), (0xFFF6E6, 0x3A302B), (0xFFF1CE, 0xF59A1C)];

/// A runner seen from behind, with its feet at (`x`, `feet`) and `tall` from
/// feet to shoulders: player `who` (from 0) in an animal suit and dungarees
/// in their `color`, looking back at you with their own face. `stride` turns
/// the legs and arms, `tucked` (0 to 1) lifts both feet for a jump, `lean`
/// tips it over for a stumble, and `light` colours all of it.
#[allow(clippy::too_many_arguments)]
pub fn draw_runner(g: &mut Shapes, x: f32, feet: f32, tall: f32, who: usize, color: u32, face: Option<Spot>, stride: f32, tucked: f32, lean: f32, light: [f32; 4]) {
    let who = who % FUR.len();
    let lit = |c: u32, k: f32| shade([rgb(c, 1.0)[0] * light[0], rgb(c, 1.0)[1] * light[1], rgb(c, 1.0)[2] * light[2], 1.0], k);
    let (fur, paw) = FUR[who];
    let limb = tall * 0.085;
    let tip = lean * 0.3 * tall;
    let (hips, shoulders) = (feet - 0.5 * tall, feet - tall + lean * 0.12 * tall);
    let swing = stride.sin();
    let sides = [(-1.0f32, swing.max(0.0)), (1.0, (-swing).max(0.0))];
    for (side, forward) in sides {
        // A leg: the foot comes up behind on its stride, and both come up in a jump.
        let lift = forward * (1.0 - tucked) + 0.8 * tucked;
        let hip = (x + side * 0.13 * tall, hips);
        let foot = (x + side * (0.14 + 0.12 * tucked) * tall, feet - lift * 0.3 * tall);
        let knee = ((hip.0 + foot.0) / 2.0 + side * (0.04 + 0.14 * lift) * tall, (hip.1 + foot.1) / 2.0 - lift * 0.05 * tall);
        // Turned up behind them, a foot shows the sole of its boot.
        let shin = (knee.0 + (foot.0 - knee.0) * 0.35, knee.1 + (foot.1 - knee.1) * 0.35);
        g.ball(foot.0 + side * 0.02 * tall, foot.1 - limb * 0.15, limb * 1.25, limb * (0.75 + 0.6 * lift), 0.0, lit(WELLIES, 0.8), 0.8);
        g.rod(hip.0, hip.1, knee.0, knee.1, limb * 1.25, limb * 1.05, lit(color, 0.92), 0.2);
        g.rod(shin.0, shin.1, foot.0, foot.1 - limb * 0.3, limb * 1.05, limb * 0.95, lit(WELLIES, 1.0), 0.85);
        g.rod(knee.0, knee.1, shin.0, shin.1, limb * 1.05, limb * 1.12, lit(color, 0.92), 0.2);
        if lift > 0.4 {
            g.ball(foot.0 + side * 0.02 * tall, foot.1, limb * 0.95, limb * (0.35 + 0.55 * lift), 0.0, lit(0x6B4A1E, 1.0), 0.3);
        }
    }
    for (side, forward) in sides {
        // The arm on the other side comes up with it; both go up in a jump.
        let up = (1.0 - forward) * (1.0 - tucked) * swing.abs() + tucked;
        let shoulder = (x + tip + side * 0.21 * tall, shoulders + 0.13 * tall);
        let elbow = (shoulder.0 + side * (0.15 + 0.08 * tucked) * tall, shoulder.1 + (0.18 - 0.16 * up) * tall);
        let hand = (elbow.0 + side * (0.02 + 0.08 * tucked) * tall, elbow.1 + (0.16 - 0.42 * up) * tall);
        g.rod(shoulder.0, shoulder.1, elbow.0, elbow.1, limb, limb * 0.9, lit(fur, 1.0), 0.15);
        g.rod(elbow.0, elbow.1, hand.0, hand.1, limb * 0.9, limb * 0.8, lit(fur, 1.0), 0.15);
        g.ball(hand.0, hand.1, limb * 1.05, limb * 1.05, 0.0, lit(paw, 1.0), 0.45);
    }
    let (rot, hh) = (0.3 * lean, 0.37 * tall);
    let glow = [light[0], light[1], light[2], 0.35];
    g.sprite_in(&ART, BACKS + who, x + tip / 2.0, (shoulders + hips) / 2.0 + 0.04 * tall, hh * 1.12, hh, rot, rgb(color, 1.0), glow);

    // The head: the face in the hole of the hood, which is a tenth of the
    // way below its middle and half as wide.
    let hood = 0.8 * tall;
    let (hx, hy) = (x + tip, shoulders - 0.42 * hood);
    let (fx, fy, r) = (hx - rot.sin() * 0.1 * hood, hy + rot.cos() * 0.1 * hood, 0.51 * hood);
    g.glow(hx, hy + 0.72 * hood, 0.6 * hood, 0.2 * hood, rgb(0x000000, 0.4));
    draw_face(g, fx, fy, r);
    if let Some(from) = face {
        g.camera_disc(from, fx, fy, r);
    }
    g.sprite_in(&ART, HOODS + who, hx, hy, hood, hood, rot, rgb(color, 1.0), glow);
}

/// A plain cheerful face, for when the camera has none to show.
fn draw_face(g: &mut Shapes, x: f32, y: f32, r: f32) {
    g.circle(x, y, r, rgb(0x3A2418, 1.0));
    g.ball(x, y + 0.04 * r, 0.96 * r, 0.98 * r, 0.0, rgb(0xE0A077, 1.0), 0.3);
    for side in [-1.0, 1.0] {
        g.glow(x + side * 0.5 * r, y + 0.3 * r, 0.28 * r, 0.2 * r, rgb(0xE8604E, 0.4));
        g.ellipse(x + side * 0.3 * r, y - 0.08 * r, 0.11 * r, 0.15 * r, 0.0, rgb(0x2A1A14, 1.0));
        g.circle(x + side * 0.3 * r - 0.03 * r, y - 0.14 * r, 0.04 * r, rgb(0xFFFFFF, 0.9));
    }
    g.fade_ellipse(x, y + 0.36 * r, 0.3 * r, 0.17 * r, 0.0, rgb(0x7A2020, 1.0), rgb(0x5A1414, 1.0));
    g.rect(x - 0.3 * r, y + 0.17 * r, 0.6 * r, 0.17 * r, rgb(0xDC9B72, 1.0));
}

/// Dust and chips of wood where a runner went through a gate, `k` from 1 at
/// the moment it happened down to 0.
pub fn draw_crash(g: &mut Shapes, x: f32, ground: f32, size: f32, k: f32) {
    let t = 1.0 - k;
    for i in 0..10 {
        let (a, b) = (chance(i * 3 + 1) * 2.0 - 1.0, chance(i * 3 + 2));
        let (px, py) = (x + a * size * (0.25 + 0.8 * t), ground - size * (0.1 + b * 1.5 * t * (1.25 - t)));
        g.glow(px, py, size * (0.1 + 0.16 * t), size * (0.08 + 0.12 * t), rgb(0xE3C08E, 0.6 * k));
        let turn = a * 9.0 * t + b * 6.0;
        let (sin, cos) = turn.sin_cos();
        let long = 0.07 * size;
        let color = if i % 3 == 0 { rgb(0xFAF6EA, k.min(0.5) * 2.0) } else { rgb(0xC93527, k.min(0.5) * 2.0) };
        g.line(px - cos * long, py - sin * long, px + cos * long, py + sin * long, 0.035 * size, color);
    }
}

/// What a hurdle did, over a runner's head, `k` from 1 when it happened to 0.
pub fn shout(g: &mut Shapes, x: f32, y: f32, text: &str, color: u32, k: f32) {
    let (u, alpha) = (g.unit(), k.min(0.5) * 2.0);
    let px = (4.6 + 2.2 * (k - 0.8).max(0.0) * 5.0) * u;
    let rise = 26.0 * u * (1.0 - k);
    g.title(x, y - rise - 1.5 * px, px, text, mix(rgb(color, alpha), [1.0, 1.0, 1.0, alpha], 0.65), rgb(color, alpha), rgb(0x1A120C, alpha));
}

/// A mirror in a wooden frame, where the players can see themselves while
/// the farm covers the rest of the camera picture. `heads` are where each
/// player's head is in it, with their tag and colour.
pub fn draw_mirror(g: &mut Shapes, heads: &[(Spot, String, u32)]) {
    let (w, h, u) = (g.w, g.h, g.unit());
    let (tall, frame) = (150.0 * u, 11.0 * u);
    let wide = tall * (w / h).min(1.8);
    let (x, y) = (w - 34.0 * u - frame - wide, 28.0 * u + frame);
    let (ox, oy, ow, oh) = (x - frame, y - frame, wide + 2.0 * frame, tall + 2.0 * frame);
    g.soft_rrect(ox, oy + 6.0 * u, ow, oh, 14.0 * u, 16.0 * u, rgb(0x000000, 0.5));
    g.fade_rrect(ox, oy, ow, oh, 14.0 * u, rgb(0xB57B45, 1.0), rgb(0x5E3A1C, 1.0));
    g.outline(ox, oy, ow, oh, 14.0 * u, 1.6 * u, rgb(0xFFE2B0, 0.55));
    g.rrect(x - 2.0 * u, y - 2.0 * u, wide + 4.0 * u, tall + 4.0 * u, 8.0 * u, rgb(0x2B180A, 1.0));
    g.fade_rrect(x, y, wide, tall, 6.0 * u, rgb(0x56657A, 1.0), rgb(0x2B3442, 1.0));
    let k = tall / h;
    let place = |spot: &Spot| (x + wide / 2.0 + (spot.0 - w / 2.0) * k, y + spot.1 * k, spot.2 * k);
    // Someone is there, camera or not.
    for (head, _, color) in heads {
        let (hx, hy, r) = place(head);
        if hx - r > x && hx + r < x + wide && hy + 2.0 * r < y + tall {
            let clay = mix(rgb(*color, 1.0), [1.0; 4], 0.4);
            g.fade_rrect(hx - 1.5 * r, hy + 1.1 * r, 3.0 * r, (y + tall - hy - 1.1 * r).max(0.0), r.min(20.0 * u), clay, shade(clay, 0.6));
            g.ball(hx, hy, r, 1.1 * r, 0.0, clay, 0.3);
        }
    }
    g.camera_box(x, y, wide, tall, 6.0 * u);
    // The gleam of the glass.
    g.quad([(x + 0.12 * wide, y), (x + 0.34 * wide, y), (x, y + 0.55 * tall), (x, y + tall)], [rgb(0xFFFFFF, 0.16), rgb(0xFFFFFF, 0.05), rgb(0xFFFFFF, 0.0), rgb(0xFFFFFF, 0.0)]);
    for (head, tag, color) in heads {
        let (hx, hy, r) = place(head);
        let px = 2.2 * u;
        let half = Shapes::text_width(px, tag) / 2.0 + 7.0 * u;
        let (tx, ty) = (hx.clamp(x + half, x + wide - half), (hy - r - 26.0 * u).max(y + 3.0 * u));
        g.rrect(tx - half, ty, 2.0 * half, 22.0 * u, 7.0 * u, rgb(0x10141D, 0.85));
        g.text_centered(tx, ty + 3.4 * u, px, tag, rgb(*color, 1.0));
    }
}

/// The picture on this game's library card: a cow in wellingtons clearing a
/// gate, with the farm looking on.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    let floor = cy + 48.0 * u;
    g.fade_ellipse(cx, floor + 6.0 * u, 158.0 * u, 15.0 * u, 0.0, rgb(0x86A93A, 1.0), rgb(0x3F7424, 0.9));
    g.fade_ellipse(cx, floor + 5.0 * u, 92.0 * u, 9.0 * u, 0.0, rgb(0xB9824A, 1.0), rgb(0x94632F, 0.4));
    stand(g, SUNFLOWER, cx - 128.0 * u, floor + 7.0 * u, 96.0 * u, -0.05, false, [1.0; 4], EVENING);
    stand(g, SUNFLOWER, cx - 104.0 * u, floor + 8.0 * u, 72.0 * u, 0.06, true, [1.0; 4], EVENING);
    stand(g, 11, cx + 116.0 * u, floor + 9.0 * u, 52.0 * u, 0.0, false, [1.0; 4], EVENING);
    stand(g, CHICKEN, cx + 118.0 * u, floor - 32.0 * u, 34.0 * u, 0.0, false, [1.0; 4], EVENING);
    draw_hurdle(g, cx, floor + 4.0 * u, 118.0 * u, false);
    draw_runner(g, cx, cy + 12.0 * u, 42.0 * u, 0, party::COLORS[0], None, 0.9, 1.0, 0.0, EVENING);
    stand(g, TUFT, cx - 74.0 * u, floor + 12.0 * u, 20.0 * u, 0.0, false, [1.0; 4], EVENING);
    stand(g, TUFT, cx + 74.0 * u, floor + 12.0 * u, 16.0 * u, 0.0, true, [1.0; 4], EVENING);
}

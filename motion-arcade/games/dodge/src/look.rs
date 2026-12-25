//! What Dodge looks like: a temple in the jungle that does not want visitors.
//! Stone heads fall from it and logs swing through it on ropes. `temple.wgsl`
//! has the temple, a head and a log, which the host makes into pictures once.

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::effects::{self, chance};
use arcade_sdk::{Shapes, rgb};

const WGSL: &str = include_str!("temple.wgsl");
static TEMPLE: Art = Art::scene("temple", WGSL, (1600, 1456), &[Cell::picture(0, 0, 1600, 1000), Cell::model(0, 1016, 440, 440), Cell::model(456, 1016, 1140, 190)]);
static CARD: Art = Art::scene("temple card", WGSL, (760, 486), &[Cell::picture(0, 0, 760, 270), Cell::model(0, 286, 200, 200), Cell::model(216, 286, 540, 90)]);
const HEAD: usize = 1;
const LOG: usize = 2;

/// Sun through leaves.
const SHADE: [f32; 4] = [1.1, 1.05, 0.92, 0.35];
/// Where the ground is under the players, from the top of the screen.
const GROUND: f32 = 0.807;
/// Where the torches burn: how far in from each side, and how far down.
const TORCH: (f32, f32) = (0.033, 0.508);

/// The light of the jungle over the camera picture: green, with the sun
/// coming through the leaves in shafts. It goes under everything.
pub fn draw_light(g: &mut Shapes) {
    let (w, h, u) = (g.w, g.h, g.unit());
    g.fade_rect(0.0, 0.0, w, h, rgb(0x1E4A32, 0.3), rgb(0x3A2A0E, 0.3));
    for i in 0..5 {
        let x = (0.17 + 0.16 * i as f32) * w;
        let on = rgb(0xFFF0B4, 0.13);
        g.quad([(x, 0.0), (x + 90.0 * u, 0.0), (x - 230.0 * u, h), (x - 40.0 * u, h)], [on, on, [0.0; 4], [0.0; 4]]);
    }
}

/// The temple itself, round the edges, with its torches burning.
pub fn draw_temple(g: &mut Shapes, now: f32) {
    let (w, h, u) = (g.w, g.h, g.unit());
    effects::backdrop(g, &TEMPLE);
    for (x, seed) in [(TORCH.0 * w, 0.0), ((1.0 - TORCH.0) * w, 2.1)] {
        let y = TORCH.1 * h;
        let flicker = 0.85 + 0.1 * (now * 11.0 + seed).sin() + 0.05 * (now * 27.0 + seed).sin();
        g.shine(x, y - 22.0 * u, 150.0 * u * flicker, 150.0 * u * flicker, rgb(0xFF8A2E, 0.42));
        for (size, up, color) in [(17.0, 20.0, 0xFF6A1E), (12.0, 16.0, 0xFFB52E), (6.5, 10.0, 0xFFF3C0)] {
            // Three tongues, each leaning its own way.
            let lean = 4.0 * (now * 7.0 + seed + up).sin() * up / 20.0;
            g.shine(x, y - up * u, size * 1.5 * u, size * 2.2 * u, rgb(color, 0.5));
            g.fade_ellipse(x + lean * u, y - up * u * flicker, size * 0.72 * u, size * 1.6 * u * flicker, 0.02 * lean, rgb(color, 0.95), rgb(color, 0.1));
        }
    }
}

/// Where a head is about to land: grit coming down, and its shadow on the
/// ground, `soon` from 0 as the warning starts to 1 as the head arrives.
pub fn draw_landing(g: &mut Shapes, x: f32, r: f32, soon: f32, pulse: f32, now: f32) {
    let (h, u) = (g.h, g.unit());
    let ground = GROUND * h;
    let (lit, clear) = (rgb(0xFF5A3A, 0.05 + 0.13 * soon + 0.05 * pulse), rgb(0xFF5A3A, 0.0));
    // The way down, brightest in its middle.
    for side in [-1.0, 1.0] {
        g.quad([(x + side * r, 0.0), (x, 0.0), (x + side * r, ground), (x, ground)], [clear, lit, clear, lit]);
    }
    g.glow(x, ground, r * (0.9 + 0.5 * soon), 0.28 * r * (0.9 + 0.5 * soon), rgb(0x0A0A04, 0.35 + 0.45 * soon));
    // A ring lying on it, that closes in.
    let ring = r * (1.9 - 0.8 * soon);
    let at = |i: u32| {
        let a = i as f32 / 40.0 * std::f32::consts::TAU;
        (x + a.cos() * ring, ground + a.sin() * 0.28 * ring)
    };
    for i in 0..40 {
        let (a, b) = (at(i), at(i + 1));
        g.line(a.0, a.1, b.0, b.1, 5.0 * u, rgb(0xFF6A46, 0.55 + 0.4 * pulse));
    }
    for i in 0..9 {
        let seed = i + (x as u32) * 16;
        let fall = (now * (1.1 + chance(seed)) + chance(seed + 5)).fract();
        let size = (2.5 + 5.0 * chance(seed + 9)) * u;
        g.ball(x + (chance(seed + 3) - 0.5) * 1.5 * r, 0.09 * h + fall * 0.5 * h, size, 0.8 * size, 0.0, rgb(0xA79C82, 1.0 - fall), 0.1);
    }
}

fn head(g: &mut Shapes, art: &'static Art, x: f32, y: f32, r: f32, turn: f32) {
    // It fills about seven tenths of its picture.
    g.sprite_in(art, HEAD, x, y, r / 0.72, r / 0.72, turn, [1.0; 4], SHADE);
}

/// A stone head, falling. `turn` is how far it has tipped.
pub fn draw_head(g: &mut Shapes, x: f32, y: f32, r: f32, turn: f32) {
    let (on, off) = (rgb(0xFFF4D8, 0.3), rgb(0xFFF4D8, 0.0));
    g.quad([(x - 0.5 * r, y - 4.2 * r), (x + 0.5 * r, y - 4.2 * r), (x - 0.9 * r, y), (x + 0.9 * r, y)], [off, off, on, on]);
    g.glow(x + 0.12 * r, y + 0.2 * r, 1.15 * r, 1.15 * r, rgb(0x0A0A04, 0.5));
    head(g, &TEMPLE, x, y, r, turn);
}

fn log(g: &mut Shapes, art: &'static Art, x: f32, y: f32, length: f32, thick: f32, to_right: bool) {
    // It is a little smaller than its picture, which is six times as long as
    // it is high.
    let half = if to_right { length / 1.9 } else { -length / 1.9 };
    g.sprite_in(art, LOG, x, y, half, thick / 1.72, 0.0, [1.0; 4], SHADE);
}

/// A log swinging across on its ropes, its middle at (`x`, `y`).
pub fn draw_log(g: &mut Shapes, x: f32, y: f32, length: f32, thick: f32, to_right: bool) {
    let (u, way) = (g.unit(), if to_right { 1.0 } else { -1.0 });
    let (on, off) = (rgb(0xFFF4D8, 0.42), rgb(0xFFF4D8, 0.0));
    for i in 0..7 {
        // How fast it is going, in the air behind it.
        let at = y + (i as f32 / 6.0 - 0.5) * thick * 1.1;
        let (from, long) = (x - way * length * 0.48, length * (0.3 + 0.45 * chance(i + 40)));
        let far = from - way * long;
        g.quad([(far, at - 2.0 * u), (from, at - 2.0 * u), (far, at + 2.0 * u), (from, at + 2.0 * u)], [off, on, off, on]);
    }
    g.glow(x, y + 0.35 * thick, 0.56 * length, 0.75 * thick, rgb(0x0A0A04, 0.4));
    for band in [0.36, -0.28] {
        // The ropes lean back the way it has come.
        let (foot, top) = (x + way * band * length, x + way * (band - 0.12) * length);
        g.rod(foot, y - 0.2 * thick, top - way * 0.18 * y, -20.0 * u, 5.0 * u, 4.0 * u, rgb(0xB8995E, 1.0), 0.15);
    }
    log(g, &TEMPLE, x, y, length, thick, to_right);
}

/// A piece of a head that has broken on somebody, `life` from 1 to 0.
pub fn draw_rubble(g: &mut Shapes, x: f32, y: f32, seed: u32, life: f32) {
    let r = (7.0 + 9.0 * chance(seed)) * g.unit();
    g.ball(x, y, r, r * (0.7 + 0.3 * chance(seed + 1)), chance(seed + 2) * 6.0, rgb(0x9D947C, life), 0.12);
}

/// A sign that something is coming, `pulse` from 0 to 1 and back.
pub fn draw_warning(g: &mut Shapes, x: f32, y: f32, r: f32, pulse: f32) {
    let size = r * (1.0 + 0.1 * pulse);
    g.shine(x, y, 2.3 * size, 2.3 * size, rgb(0xFF4A2E, 0.35 + 0.35 * pulse));
    g.fade_ellipse(x, y, size, size, 0.0, rgb(0xFF7A4A, 1.0), rgb(0xD8301E, 1.0));
    g.arc(x, y, size, 0.13 * r, 1.0, rgb(0xFFF0D8, 1.0));
    g.fade_rrect(x - r * 0.12, y - r * 0.6, r * 0.24, r * 0.76, r * 0.11, rgb(0xFFFFFF, 1.0), rgb(0xFFE9D8, 1.0));
    g.ball(x, y + r * 0.43, r * 0.14, r * 0.14, 0.0, rgb(0xFFF4E8, 1.0), 0.3);
}

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    effects::card(g, &CARD, cx, cy, u);
    let (x, y) = (cx - 38.0 * u, cy + 18.0 * u);
    g.glow(x, y + 7.0 * u, 88.0 * u, 20.0 * u, rgb(0x0A0A04, 0.45));
    log(g, &CARD, x, y, 160.0 * u, 27.0 * u, true);
    g.glow(cx + 88.0 * u, cy - 8.0 * u, 36.0 * u, 36.0 * u, rgb(0x0A0A04, 0.5));
    head(g, &CARD, cx + 86.0 * u, cy - 12.0 * u, 30.0 * u, -0.18);
}

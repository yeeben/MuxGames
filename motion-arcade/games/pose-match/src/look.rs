//! What Pose Match looks like: a sculpture gallery, where a marble statue
//! strikes the pose to copy, and the camera picture hangs beside it in a
//! gilded frame. `gallery.wgsl` has the room, which the host makes into a
//! picture once.

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::effects;
use arcade_sdk::figure::{Cast, Figure};
use arcade_sdk::party;
use arcade_sdk::poses::{Limbs, named};
use arcade_sdk::ui::{self, GREEN, Inset};
use arcade_sdk::{Shapes, mix, rgb, shade};

const WGSL: &str = include_str!("gallery.wgsl");
static GALLERY: Art = Art::scene("gallery", WGSL, (1600, 1000), &[Cell::picture(0, 0, 1600, 1000)]);
static CARD: Art = Art::scene("gallery card", WGSL, (760, 270), &[Cell::picture(0, 0, 760, 270)]);

/// Where the picture hangs, its left, top and size, and where the statue's
/// feet are, across and down: all as shares of the screen.
const PICTURE: (f32, f32, f32) = (0.0583, 0.135, 0.5208);
const PLINTH: (f32, f32) = (0.8245, 0.767);
/// The middles of the plate under the statue, across and down, and of the one
/// on the frame, down.
const NAME_AT: (f32, f32) = (0.8514, 0.87);
const LABEL_AT: f32 = 0.692;

const BRASS: u32 = 0xE0B050;
const ENGRAVED: u32 = 0x3A2408;
/// Lamplight on the marble.
const LAMP: [f32; 4] = [1.62, 1.53, 1.36, 0.3];

/// The camera picture in its frame.
pub fn picture(w: f32, h: f32) -> Inset {
    Inset::new(w, h, PICTURE.0, PICTURE.1, PICTURE.2)
}

/// The room, with the camera picture in the frame.
pub fn draw_gallery(g: &mut Shapes) {
    picture(g.w, g.h).draw(g);
    effects::backdrop(g, &GALLERY);
}

/// Turns the lights down behind a menu.
pub fn dim(g: &mut Shapes) {
    g.rect(0.0, 0.0, g.w, g.h, rgb(0x0A0E12, 0.45));
}

/// The statue on its plinth. `flash` is 1 when it has just been given a new
/// pose, and fades to 0.
pub fn draw_statue(g: &mut Shapes, limbs: Limbs, flash: f32) {
    let u = g.unit();
    let (x, floor) = (PLINTH.0 * g.w, PLINTH.1 * g.h);
    // With its arms out it fills the space beside the frame.
    let size = (146.0 * u).min(0.1014 * g.w);
    g.shine(x, floor - 1.9 * size, 2.2 * size, 2.6 * size, rgb(0xFFD79A, 0.1 + 0.3 * flash));
    g.glow(x + 0.12 * size, floor - 0.03 * size, 0.95 * size, 0.2 * size, rgb(0x14100C, 0.75));
    let mut statue = Figure::standing(Cast::Marble, x, floor, size, limbs);
    statue.light = LAMP;
    statue.draw(g);
}

fn engrave(g: &mut Shapes, x: f32, y: f32, px: f32, text: &str) {
    g.text_centered(x, y + 0.3 * px, px, text, rgb(0xFFE9B0, 0.8));
    g.text_centered(x, y, px, text, rgb(ENGRAVED, 1.0));
}

/// The name of the pose on the plate under the statue, and a line under it.
pub fn draw_name(g: &mut Shapes, name: &str, line: &str) {
    let (x, y, u) = (NAME_AT.0 * g.w, NAME_AT.1 * g.h, g.unit());
    let px = (4.4 * u).min(250.0 * u / Shapes::text_width(1.0, name).max(1.0));
    let up = if line.is_empty() { 0.0 } else { 9.0 * u };
    engrave(g, x, y - 3.5 * px - up, px, name);
    if !line.is_empty() {
        engrave(g, x, y + 14.0 * u, 2.1 * u, line);
    }
}

/// What the plate on the foot of the frame says.
pub fn draw_label(g: &mut Shapes, text: &str) {
    let (x, y, u) = (picture(g.w, g.h).middle(), LABEL_AT * g.h, g.unit());
    let px = 2.9 * u;
    let (w, h) = (Shapes::text_width(px, text) + 44.0 * u, 42.0 * u);
    g.soft_rrect(x - w / 2.0, y - h / 2.0 + 4.0 * u, w, h, 8.0 * u, 12.0 * u, rgb(0x000000, 0.5));
    g.fade_rrect(x - w / 2.0, y - h / 2.0, w, h, 8.0 * u, mix(rgb(BRASS, 1.0), [1.0; 4], 0.3), shade(rgb(BRASS, 1.0), 0.7));
    g.outline(x - w / 2.0, y - h / 2.0, w, h, 8.0 * u, 1.6 * u, rgb(0xFFF0C0, 0.5));
    for side in [-1.0, 1.0] {
        g.ball(x + side * (w / 2.0 - 10.0 * u), y, 3.4 * u, 3.4 * u, 0.0, rgb(0xA87A2E, 1.0), 0.8);
    }
    engrave(g, x, y - 3.5 * px, px, text);
}

/// A line of advice across the wall under the picture.
pub fn draw_hint(g: &mut Shapes, text: &str, color: u32) {
    let (picture, u) = (picture(g.w, g.h), g.unit());
    let px = (2.7 * u).min(0.62 * g.w / Shapes::text_width(1.0, text).max(1.0));
    let w = Shapes::text_width(px, text) + 44.0 * u;
    let x = (picture.middle() - w / 2.0).max(ui::edge(g, 28.0));
    let y = 0.752 * g.h;
    ui::panel(g, x, y, w, 46.0 * u, 23.0 * u, 0.9);
    g.text_centered(x + w / 2.0, y + 23.0 * u - 3.5 * px, px, text, rgb(color, 1.0));
}

/// A tick on a green button, for somebody who has the pose.
pub fn draw_tick(g: &mut Shapes, x: f32, y: f32, r: f32) {
    g.shine(x, y, 2.0 * r, 2.0 * r, rgb(GREEN, 0.5));
    g.ball(x, y, r, r, 0.0, rgb(0x35C46A, 1.0), 0.8);
    let (a, b, c) = ((x - 0.46 * r, y + 0.02 * r), (x - 0.1 * r, y + 0.4 * r), (x + 0.5 * r, y - 0.36 * r));
    g.line(a.0, a.1, b.0, b.1, 0.24 * r, [1.0; 4]);
    g.line(b.0, b.1, c.0, c.1, 0.24 * r, [1.0; 4]);
}

/// A row of statues, each on a stone of its own.
fn row(g: &mut Shapes, cx: f32, floor: f32, step: f32, size: f32, names: &[&str]) {
    for (i, name) in names.iter().enumerate() {
        let x = cx + (i as f32 - (names.len() - 1) as f32 / 2.0) * step;
        g.glow(x, floor + 0.2 * size, 1.3 * size, 0.34 * size, rgb(0x000000, 0.6));
        let stone = rgb(0xD3D2CE, 1.0);
        g.fade_ellipse(x, floor + 0.13 * size, 0.98 * size, 0.2 * size, 0.0, shade(stone, 0.55), shade(stone, 0.3));
        g.fade_ellipse(x, floor, 0.98 * size, 0.2 * size, 0.0, stone, shade(stone, 0.75));
        let mut statue = Figure::standing(Cast::Marble, x, floor, size, named(name).limbs());
        statue.light = LAMP;
        statue.draw(g);
    }
}

/// Three statues, over the name of the game.
pub fn draw_emblem(g: &mut Shapes, cx: f32, floor: f32, u: f32) {
    g.shine(cx, floor - 90.0 * u, 420.0 * u, 190.0 * u, rgb(0xFFD79A, 0.16));
    row(g, cx, floor, 210.0 * u, 58.0 * u, &["ARMS UP", "STAR", "TREE"]);
}

/// The picture on this game's library card: the statue, and two in the
/// painting who have its pose.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    effects::card(g, &CARD, cx, cy, u);
    let pose = named("FLAMINGO").limbs();
    for (x, color, hair) in [(-112.0, party::COLORS[0], 0x5A2E14), (-40.0, party::COLORS[1], 0x22181A)] {
        let mut child = Figure::standing(Cast::Vinyl { coat: color, hair, shades: false }, cx + (x - 44.0) * u, cy + 34.0 * u, 20.0 * u, pose);
        child.light = [0.95, 0.9, 0.85, 0.1];
        child.draw(g);
    }
    let mut statue = Figure::standing(Cast::Marble, cx + 32.0 * u, cy + 44.0 * u, 33.0 * u, pose);
    statue.light = LAMP;
    statue.draw(g);
}

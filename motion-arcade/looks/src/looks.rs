//! What is drawn over each scene.

use crate::{FULL, H, Look, W, sheet};
use arcade_sdk::art::{Art, Cell};
use arcade_sdk::fruit::{self, Kind};
use arcade_sdk::ui::{self, AMBER, GREEN, MUTED, PAPER};
use arcade_sdk::{Game, Input, Joint, Level, Out, Shapes, jump, mix, rgb, shade};
use hurdles::Hurdles;
use motion_arcade::library::{Cover, Entry, Library};

type Draw = fn(&mut Shapes, Option<&'static Art>);

pub fn all() -> Vec<Look> {
    let look = |id, room, scene, draw: Draw| Look { id, room, scene, draw };
    vec![
        look("library", None, None, library),
        look("blade-rush", Some((1, Some(0.42))), Some(("market", (W, H), &[FULL])), blade_rush),
        look("bubble-pop", Some((2, Some(0.8))), Some(("bath", (W, 1500), &BATH)), bubble_pop),
        look("volleyball", Some((3, Some(0.95))), Some(("beach", (W, 1500), &BEACH)), volleyball),
        look("goalie", Some((5, None)), Some(("ice", (W, 1560), &ICE)), goalie),
        look("whack-a-mole", Some((6, Some(0.95))), Some(("moles", (W, 1560), &MOLES)), whack_a_mole),
        look("pose-match", Some((7, None)), Some(("gallery", (W, H), &[FULL])), pose_match),
        look("dodge", Some((8, Some(0.8))), Some(("temple", (W, 1560), &TEMPLE)), dodge),
        look("open-wide", Some((9, Some(0.92))), Some(("diner", (1760, 1440), &DINER)), open_wide),
        look("jump-rope", Some((10, Some(0.95))), Some(("savanna", (W, H), &[FULL])), jump_rope),
        look("hurdles", Some((14, None)), None, farm_run),
        look("hurdles-stadium", Some((14, None)), Some(("stadium", (W, H), &[FULL])), |g, art| other_hurdles(g, art, 0x9FB4D8)),
        look("hurdles-rooftops", Some((14, None)), Some(("roofs", (W, H), &[FULL])), |g, art| other_hurdles(g, art, 0xC98A5A)),
        look("chop-chop", Some((4, None)), Some(("rabbits", (W, 1560), &RABBITS)), chop_chop),
        look("drum-roll", Some((5, None)), Some(("thunder", (W, H), &[FULL])), drum_roll),
        look("balloon-pump", Some((14, None)), Some(("canyon", (W, H), &[FULL])), balloon_pump),
        look("hippo-chomp", Some((15, Some(0.95))), Some(("river", (W, 1560), &RIVER)), hippo_chomp),
        look("red-light", Some((16, Some(0.8))), Some(("crossing", (W, H), &[FULL])), red_light),
        look("dance-routine", Some((17, None)), Some(("record", (W, H), &[FULL])), dance_routine),
        look("catch", Some((4, Some(0.6))), Some(("jam", (W, 1560), &JAM)), catch),
    ]
}

const BATH: [Cell; 4] = [FULL, Cell::picture(0, 1000, 500, 500), Cell::picture(500, 1000, 500, 500), Cell::picture(1000, 1000, 500, 500)];
const BEACH: [Cell; 3] = [FULL, Cell::model(0, 1000, 500, 500), Cell::model(500, 1000, 500, 500)];
const ICE: [Cell; 3] = [FULL, Cell::model(0, 1000, 560, 560), Cell::model(560, 1000, 560, 560)];
const MOLES: [Cell; 2] = [FULL, Cell::model(0, 1000, 560, 560)];
const TEMPLE: [Cell; 2] = [FULL, Cell::model(0, 1000, 560, 560)];
const DINER: [Cell; 5] = [FULL, Cell::model(0, 1000, 440, 440), Cell::model(440, 1000, 440, 440), Cell::model(880, 1000, 440, 440), Cell::model(1320, 1000, 440, 440)];
const RABBITS: [Cell; 2] = [FULL, Cell::model(0, 1000, 560, 560)];
const RIVER: [Cell; 3] = [FULL, Cell::model(0, 1000, 560, 560), Cell::model(560, 1000, 560, 560)];
const JAM: [Cell; 2] = [FULL, Cell::model(0, 1000, 560, 560)];

// ---- What several of them use ----

/// The scene's own picture, over the whole screen.
fn scene(g: &mut Shapes, art: Option<&'static Art>) -> &'static Art {
    let art = art.expect("a scene");
    let (w, h) = (g.w, g.h);
    g.sprite(art, 0, w / 2.0, h / 2.0, w / 2.0, h / 2.0, 0.0, [1.0; 4]);
    art
}

fn score(g: &mut Shapes, points: &str, below: &str) {
    let u = g.unit();
    let width = Shapes::text_width(10.0 * u, points).max(Shapes::text_width(3.0 * u, below));
    ui::panel(g, 28.0 * u, 24.0 * u, width + 40.0 * u, 134.0 * u, 20.0 * u, 0.86);
    ui::figures(g, 48.0 * u, 42.0 * u, 9.4 * u, points, rgb(0xFFE9B8, 1.0));
    g.text(48.0 * u, 124.0 * u, 3.0 * u, below, rgb(MUTED, 1.0));
}

fn chips(g: &mut Shapes, seen: &str) {
    ui::chip(g, false, &format!("{seen}   120 FPS   85 MS"), Some(GREEN));
    ui::chip(g, true, "ESC = PAUSE", None);
}

/// Points going up from where they were won.
fn points(g: &mut Shapes, x: f32, y: f32, px: f32, text: &str, color: u32) {
    let u = g.unit();
    g.title(x, y, px * u, text, mix(rgb(color, 1.0), [1.0; 4], 0.7), rgb(color, 1.0), rgb(0x1A0F14, 1.0));
}

/// A ribbon of light through `along`, widest at the end.
fn ribbon(g: &mut Shapes, along: &[(f32, f32)], wide: f32, color: u32) {
    let n = along.len() - 1;
    for (glow, k) in [(true, 3.4), (false, 1.0), (false, 0.45)] {
        for i in 0..n {
            let (a, b) = (along[i], along[i + 1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let long = dx.hypot(dy).max(0.01);
            let size = |i: usize| wide * k * (i as f32 / n as f32).powf(0.8) * if i == n { 0.35 } else { 1.0 };
            let (nx, ny) = (-dy / long, dx / long);
            let (r0, r1) = (size(i), size(i + 1));
            let at = [(a.0 + nx * r0, a.1 + ny * r0), (a.0 - nx * r0, a.1 - ny * r0), (b.0 + nx * r1, b.1 + ny * r1), (b.0 - nx * r1, b.1 - ny * r1)];
            let alpha = |i: usize| (i as f32 / n as f32).powf(0.6);
            if glow {
                g.shine((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0, r1 * 1.3 + long * 0.6, r1 * 1.3 + long * 0.6, rgb(color, 0.16 * alpha(i)));
            } else {
                let c = if k == 1.0 { rgb(color, 0.75) } else { rgb(0xFFFFFF, 0.95) };
                let fade = |i: usize| [c[0], c[1], c[2], c[3] * alpha(i)];
                g.quad(at, [fade(i), fade(i), fade(i + 1), fade(i + 1)]);
            }
        }
    }
}

/// Points on a smooth curve through four places.
fn curve(p: [(f32, f32); 4]) -> Vec<(f32, f32)> {
    (0..=24)
        .map(|i| {
            let t = i as f32 / 24.0;
            let w = [(1.0 - t).powi(3), 3.0 * t * (1.0 - t).powi(2), 3.0 * t * t * (1.0 - t), t.powi(3)];
            (0..4).fold((0.0, 0.0), |sum, i| (sum.0 + p[i].0 * w[i], sum.1 + p[i].1 * w[i]))
        })
        .collect()
}

fn chance(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x = (x ^ (x >> 15)).wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35);
    ((x ^ (x >> 16)) & 0xFFFF) as f32 / 65535.0
}

/// Wet drops thrown out from a cut, mostly the way it went.
fn drops(g: &mut Shapes, x: f32, y: f32, reach: f32, colors: [u32; 2], seed: u32) {
    g.shine(x, y, reach * 0.8, reach * 0.8, rgb(colors[0], 0.35));
    for i in 0..26 {
        let (a, far) = (chance(seed + i * 3) * std::f32::consts::TAU, chance(seed + i * 3 + 1).powf(0.6));
        let (px, py) = (x + a.cos() * far * reach, y + a.sin() * far * reach);
        let r = reach * (0.02 + 0.075 * chance(seed + i * 3 + 2)) * (1.2 - 0.7 * far);
        let color = rgb(colors[(i % 2) as usize], 1.0);
        g.rod(px - a.cos() * r * 2.2, py - a.sin() * r * 2.2, px, py, r * 0.2, r * 0.8, color, 0.9);
        g.ball(px, py, r, r, 0.0, color, 0.95);
    }
}

/// One fruit cut in two along `angle`, its halves `apart`.
#[allow(clippy::too_many_arguments)]
fn halves(g: &mut Shapes, kind: Kind, x: f32, y: f32, r: f32, angle: f32, apart: f32, spin: f32) {
    for side in [-1.0f32, 1.0] {
        let (nx, ny) = (-angle.sin() * side, angle.cos() * side);
        let (cx, cy) = (x + nx * apart, y + ny * apart);
        g.set_clip(0, cx, cy, nx, ny);
        fruit::draw(g, kind, cx, cy, r, spin, true);
        g.clear_clip(0);
        // The skin's edge shows it is a solid half.
    }
}

/// A wash of one colour over the camera picture.
fn wash(g: &mut Shapes, top: [f32; 4], bottom: [f32; 4]) {
    let (w, h) = (g.w, g.h);
    g.fade_rect(0.0, 0.0, w, h, top, bottom);
}

/// The camera picture, small, in a frame at the top right.
fn mirror(g: &mut Shapes, x: f32, y: f32, w: f32, h: f32, edge: u32) {
    let u = g.unit();
    g.soft_rrect(x + 4.0 * u, y + 8.0 * u, w, h, 14.0 * u, 26.0 * u, rgb(0x000000, 0.5));
    g.fade_rrect(x - 8.0 * u, y - 8.0 * u, w + 16.0 * u, h + 16.0 * u, 16.0 * u, mix(rgb(edge, 1.0), [1.0; 4], 0.35), shade(rgb(edge, 1.0), 0.6));
    g.camera_box(x, y, w, h, 9.0 * u);
}

/// Scores down the left, one row to a player.
fn rows(g: &mut Shapes, rows: &[(&str, u32, &str, u32)]) {
    let u = g.unit();
    for (i, (name, color, points, lives)) in rows.iter().enumerate() {
        let y = (24.0 + 58.0 * i as f32) * u;
        let w = if *lives < 9 { 340.0 } else { 236.0 } * u;
        ui::panel(g, 28.0 * u, y, w, 50.0 * u, 14.0 * u, 0.86);
        g.rrect(36.0 * u, y + 9.0 * u, 6.0 * u, 32.0 * u, 3.0 * u, rgb(*color, 1.0));
        g.text(54.0 * u, y + 15.0 * u, 3.4 * u, name, rgb(*color, 1.0));
        ui::figures(g, 250.0 * u - Shapes::text_width(5.2 * u, points), y + 9.0 * u, 5.2 * u, points, rgb(0xFFE9B8, 1.0));
        for k in 0..if *lives < 9 { 3 } else { 0 } {
            let on = k < *lives;
            fruit::heart(g, (284.0 + 32.0 * k as f32) * u, y + 25.0 * u, 13.0 * u, if on { rgb(0xFF4F6E, 1.0) } else { rgb(0x4A5060, 0.8) });
        }
    }
}

/// A player's tag, over their head.
fn tag(g: &mut Shapes, x: f32, y: f32, text: &str, color: u32) {
    let u = g.unit();
    let w = Shapes::text_width(3.6 * u, text) + 24.0 * u;
    g.fade_rrect(x - w / 2.0, y, w, 38.0 * u, 12.0 * u, mix(rgb(color, 0.95), [1.0; 4], 0.25), shade(rgb(color, 0.95), 0.75));
    g.text_centered(x, y + 8.0 * u, 3.6 * u, text, rgb(0xFFFFFF, 1.0));
}

/// Bright bits thrown out round a hit.
fn sparks(g: &mut Shapes, x: f32, y: f32, near: f32, far: f32, color: u32, seed: u32) {
    g.shine(x, y, far * 1.1, far * 1.1, rgb(color, 0.4));
    for i in 0..18 {
        let a = (i as f32 + 0.6 * chance(seed + i)) / 18.0 * std::f32::consts::TAU;
        let long = near + (far - near) * (0.4 + 0.6 * chance(seed + 50 + i));
        g.rod(x + a.cos() * near, y + a.sin() * near, x + a.cos() * long, y + a.sin() * long, 4.5 * g.unit(), 0.6 * g.unit(), mix(rgb(color, 1.0), [1.0; 4], 0.3 * (i % 3) as f32), 0.4);
    }
}

// ---- The games ----

fn blade_rush(g: &mut Shapes, art: Option<&'static Art>) {
    let u = g.unit();
    wash(g, rgb(0x101B4A, 0.42), rgb(0x3A1420, 0.35));
    g.shine(140.0 * u, 230.0 * u, 520.0 * u, 420.0 * u, rgb(0xFF8A3C, 0.3));
    g.shine(1300.0 * u, 230.0 * u, 520.0 * u, 420.0 * u, rgb(0xFF6A3C, 0.26));
    for (x, y) in [(150.0, 250.0), (1290.0, 250.0)] {
        g.shine(x * u, y * u, 190.0 * u, 170.0 * u, rgb(0xFFA24A, 0.55));
    }
    for i in 0..16 {
        // Lights far off in the market.
        let (x, y) = (chance(i * 5 + 1) * 1440.0 * u, (150.0 + 260.0 * chance(i * 5 + 2)) * u);
        let r = (14.0 + 30.0 * chance(i * 5 + 3)) * u;
        g.fade_ellipse(x, y, r, r, 0.0, rgb([0xFFB45C, 0xFF7A50, 0x7FB4FF][i as usize % 3], 0.16), rgb([0xFFB45C, 0xFF7A50, 0x7FB4FF][i as usize % 3], 0.26));
    }
    scene(g, art);
    let r = |kind: Kind| kind.radius() * 900.0 * u * 1.12;
    fruit::draw(g, Kind::Pineapple, 420.0 * u, 330.0 * u, r(Kind::Pineapple), -0.5, false);
    fruit::draw(g, Kind::Orange, 1110.0 * u, 520.0 * u, r(Kind::Orange), 0.4, false);
    fruit::draw(g, Kind::Hazard, 330.0 * u, 560.0 * u, r(Kind::Hazard), 0.3, false);
    fruit::draw(g, Kind::Strawberry, 1050.0 * u, 250.0 * u, r(Kind::Strawberry), -0.4, false);
    let cut = curve([(560.0 * u, 640.0 * u), (690.0 * u, 560.0 * u), (800.0 * u, 460.0 * u), (905.0 * u, 285.0 * u)]);
    drops(g, 640.0 * u, 585.0 * u, 120.0 * u, Kind::Watermelon.juice(), 11);
    drops(g, 800.0 * u, 440.0 * u, 100.0 * u, Kind::Kiwi.juice(), 211);
    halves(g, Kind::Watermelon, 632.0 * u, 590.0 * u, r(Kind::Watermelon) * 1.08, -0.6, 17.0 * u, 0.5);
    halves(g, Kind::Kiwi, 800.0 * u, 440.0 * u, r(Kind::Kiwi) * 1.05, -0.95, 13.0 * u, 0.2);
    ribbon(g, &cut, 9.0 * u, 0x49D6FF);
    g.shine(905.0 * u, 285.0 * u, 90.0 * u, 90.0 * u, rgb(0x9BE8FF, 0.8));
    points(g, 545.0 * u, 470.0 * u, 5.0, "+10", 0xFFB020);
    points(g, 893.0 * u, 440.0 * u, 5.0, "+10", 0xFFB020);
    points(g, 720.0 * u, 215.0 * u, 9.0, "2X COMBO", 0xFF9A1E);
    score(g, "1350", "BEST 2210");
    ui::timer_bar(g, 35.0, 60.0);
    ui::hearts(g, 2, 3);
    chips(g, "1 HAND");
}

fn bubble_pop(g: &mut Shapes, art: Option<&'static Art>) {

    let u = g.unit();
    wash(g, rgb(0xCDEBF7, 0.3), rgb(0x8FD0E6, 0.22));
    let art = art.expect("a scene");
    let bubble = |g: &mut Shapes, cell: usize, x: f32, y: f32, r: f32| {
        g.glow(x * u + 6.0 * u, y * u + 10.0 * u, r * 1.05 * u, r * 1.05 * u, rgb(0x10314A, 0.22));
        g.sprite(art, cell, x * u, y * u, r / 0.9 * u, r / 0.9 * u, 0.0, [1.0; 4]);
    };
    for (cell, x, y, r) in [(1, 250.0, 380.0, 92.0), (2, 1030.0, 250.0, 78.0), (2, 1210.0, 470.0, 108.0), (1, 960.0, 560.0, 60.0), (1, 1120.0, 640.0, 44.0), (2, 330.0, 610.0, 66.0), (2, 120.0, 560.0, 40.0), (1, 700.0, 120.0, 34.0), (1, 1330.0, 270.0, 38.0)] {
        bubble(g, cell, x, y, r);
    }
    bubble(g, 3, 512.0, 318.0, 118.0);
    g.shine(512.0 * u, 318.0 * u, 120.0 * u, 120.0 * u, rgb(0xFFFFFF, 0.5));
    let (w, h) = (g.w, g.h);
    g.sprite(art, 0, w / 2.0, h / 2.0, w / 2.0, h / 2.0, 0.0, [1.0; 4]);
    points(g, 512.0 * u, 168.0 * u, 6.4, "+21", 0x35B6FF);
    points(g, 720.0 * u, 128.0 * u, 4.4, "CHAIN 7", 0xFFB020);
    score(g, "607", "BEST 940");
    ui::timer_bar(g, 40.0, 60.0);
    chips(g, "1 HAND");
}

fn volleyball(g: &mut Shapes, art: Option<&'static Art>) {
    let u = g.unit();
    wash(g, rgb(0x9FE0FF, 0.16), rgb(0xFFD58A, 0.24));
    let sheet = art.expect("a scene");
    g.shine(200.0 * u, 0.0, 900.0 * u, 700.0 * u, rgb(0xFFE3A0, 0.35));
    // A net down the middle, of cord.
    let (x, top) = (720.0 * u, 250.0 * u);
    for row in 0..18 {
        let y = top + row as f32 * 26.0 * u;
        g.rod(x - 13.0 * u, y, x + 13.0 * u, y + 5.0 * u, 1.6 * u, 1.6 * u, rgb(0xF6EEDC, 1.0), 0.2);
    }
    for side in [-13.0, 0.0, 13.0] {
        g.rod(x + side * u, top, x + side * u, 740.0 * u, 1.6 * u, 1.6 * u, rgb(0xF6EEDC, 1.0), 0.2);
    }
    g.rod(x, top - 40.0 * u, x, 760.0 * u, 7.0 * u, 7.0 * u, rgb(0xF2C14E, 1.0), 0.6);
    g.rrect(x - 17.0 * u, top - 10.0 * u, 34.0 * u, 20.0 * u, 5.0 * u, rgb(0xFFFFFF, 1.0));
    for (cell, bx, by, r, path) in [(1, 594.0, 196.0, 62.0, [(551.0, 372.0), (556.0, 320.0), (570.0, 260.0), (594.0, 196.0)]), (2, 1030.0, 214.0, 62.0, [(1070.0, 340.0), (1067.0, 310.0), (1056.0, 268.0), (1030.0, 214.0)])] {
        ribbon(g, &curve(path.map(|p| (p.0 * u, p.1 * u))), 22.0 * u, 0xFFF2C4);
        g.glow(bx * u + 8.0 * u, by * u + 14.0 * u, r * 1.1 * u, r * 1.1 * u, rgb(0x20303A, 0.4));
        g.sprite_in(sheet, cell, bx * u, by * u, r / 0.9 * u, r / 0.9 * u, 0.3, [1.0; 4], [1.1, 1.05, 0.96, 0.3]);
    }
    for (x, y, color) in [(549.0, 398.0, 0x4D8DFF), (1070.0, 364.0, 0xFF6FB5)] {
        g.shine(x * u, y * u, 74.0 * u, 74.0 * u, rgb(color, 0.6));
        g.arc(x * u, y * u, 44.0 * u, 6.0 * u, 1.0, rgb(color, 0.95));
        g.arc(x * u, y * u, 56.0 * u, 2.5 * u, 1.0, rgb(0xFFFFFF, 0.6));
    }
    scene(g, art);
    points(g, 494.0 * u, 176.0 * u, 4.4, "X7", AMBER);
    points(g, 930.0 * u, 194.0 * u, 4.4, "X4", AMBER);
    ui::versus_scores(g, [280, 190], None);
    ui::timer_bar(g, 45.0, 60.0);
    chips(g, "2 HANDS");
}

fn catch(g: &mut Shapes, art: Option<&'static Art>) {
    let u = g.unit();
    wash(g, rgb(0x5A2E14, 0.3), rgb(0x3A1A10, 0.38));
    g.shine(420.0 * u, 120.0 * u, 900.0 * u, 620.0 * u, rgb(0xFFC27A, 0.24));
    let sheet = scene(g, art);
    let r = |kind: Kind| kind.radius() * 900.0 * u * 1.15;
    for (kind, x, y, spin) in [(Kind::Strawberry, 640.0, 380.0, 0.5), (Kind::Peach, 480.0, 250.0, -0.3), (Kind::Plum, 1010.0, 330.0, 0.3), (Kind::Hazard, 300.0, 470.0, 0.1), (Kind::Lemon, 900.0, 505.0, 0.6)] {
        // A streak above each shows it is falling.
        let (x, y, size) = (x * u, y * u, r(kind));
        let white = |a: f32| rgb(0xFFE9C4, a);
        g.quad([(x - size * 0.5, y - size * 3.4), (x + size * 0.5, y - size * 3.4), (x - size * 0.8, y), (x + size * 0.8, y)], [white(0.0), white(0.0), white(0.2), white(0.2)]);
        fruit::draw(g, kind, x, y, size, spin, false);
    }
    let (px, py) = (905.0 * u, 655.0 * u);
    g.glow(px + 14.0 * u, py + 110.0 * u, 200.0 * u, 60.0 * u, rgb(0x1A0A04, 0.7));
    g.sprite_in(sheet, 1, px, py, 178.0 * u, 178.0 * u, 0.0, [1.0; 4], [1.08, 1.0, 0.92, 0.4]);
    for i in 0..5 {
        // Steam.
        let t = i as f32 / 5.0;
        g.glow(px + (30.0 * (t * 9.0).sin() - 20.0) * u, py - (120.0 + 170.0 * t) * u, (60.0 + 60.0 * t) * u, (50.0 + 50.0 * t) * u, rgb(0xFFF1E0, 0.2 * (1.0 - t)));
    }
    drops(g, px - 20.0 * u, py - 92.0 * u, 74.0 * u, [0xE5263C, 0xFF6A78], 77);
    points(g, px - 128.0 * u, py - 175.0 * u, 6.0, "+13", GREEN);
    points(g, 720.0 * u, 128.0 * u, 4.4, "STREAK 4", AMBER);
    score(g, "231", "BEST 540");
    ui::timer_bar(g, 40.0, 60.0);
    chips(g, "1 HAND");
}

fn goalie(g: &mut Shapes, art: Option<&'static Art>) {
    let u = g.unit();
    let sheet = scene(g, art);
    for x in [509.0, 931.0] {
        g.shine(x * u, 545.0 * u, 60.0 * u, 60.0 * u, rgb(0xFFB45C, 0.7));
    }
    // Where this one will arrive, and the ball on its way there.
    let (tx, ty) = (1015.0 * u, 470.0 * u);
    g.shine(tx, ty, 150.0 * u, 150.0 * u, rgb(0xFFB020, 0.35));
    g.arc(tx, ty, 104.0 * u, 8.0 * u, 0.62, rgb(0xFFC23A, 1.0));
    g.arc(tx, ty, 104.0 * u, 3.0 * u, 1.0, rgb(0xFFE9A8, 0.6));
    let path = curve([(655.0 * u, 632.0 * u), (720.0 * u, 470.0 * u), (800.0 * u, 380.0 * u), (893.0 * u, 380.0 * u)]);
    ribbon(g, &path, 24.0 * u, 0xBFE8FF);
    for i in 0..22 {
        let p = path[(i + 2) as usize];
        let r = (2.0 + 4.0 * chance(i + 900)) * u;
        g.ball(p.0 + (chance(i + 700) - 0.5) * 60.0 * u, p.1 + (chance(i + 800) * 70.0) * u, r, r, 0.0, rgb(0xF4FAFF, 0.95), 0.2);
    }
    g.sprite_in(sheet, 1, 893.0 * u, 380.0 * u, 62.0 * u, 62.0 * u, 0.4, [1.0; 4], [1.0, 1.05, 1.2, 0.3]);
    for (x, y, flip) in [(330.0, 640.0, 1.0f32), (1130.0, 520.0, -1.0)] {
        g.glow(x * u + 12.0 * u, y * u + 24.0 * u, 128.0 * u, 128.0 * u, rgb(0x061030, 0.5));
        g.sprite_in(sheet, 2, x * u, y * u, flip * 138.0 * u, 138.0 * u, 0.16 * flip, [1.0; 4], [1.05, 1.08, 1.18, 0.35]);
    }
    for i in 0..46 {
        // Snow.
        let r = (1.5 + 3.6 * chance(i + 333)) * u;
        g.glow(chance(i * 2 + 60) * 1440.0 * u, chance(i * 2 + 61) * 900.0 * u, r * 1.6, r * 1.6, rgb(0xFFFFFF, 0.85));
    }
    score(g, "145", "BEST 280");
    points(g, 720.0 * u, 30.0 * u, 5.0, "10 SAVES IN A ROW", AMBER);
    mirror(g, 1166.0 * u, 118.0 * u, 230.0 * u, 144.0 * u, 0xBFE4F7);
    ui::hearts(g, 3, 3);
    chips(g, "2 HANDS");
}

fn whack_a_mole(g: &mut Shapes, art: Option<&'static Art>) {
    let u = g.unit();
    wash(g, rgb(0xBFE6FF, 0.12), rgb(0xFFE7A0, 0.16));
    let sheet = scene(g, art);
    let (x, y) = (690.0 * u, 470.0 * u);
    sparks(g, 668.0 * u, 560.0 * u, 88.0 * u, 158.0 * u, 0xFFD54A, 5);
    g.glow(x + 26.0 * u, y + 50.0 * u, 150.0 * u, 120.0 * u, rgb(0x10200A, 0.45));
    g.sprite_in(sheet, 1, x + 52.0 * u, y + 20.0 * u, 186.0 * u, 186.0 * u, 0.0, [1.0; 4], [1.12, 1.05, 0.92, 0.35]);
    points(g, 520.0 * u, 430.0 * u, 7.0, "+12", 0xFFB020);
    points(g, 884.0 * u, 590.0 * u, 4.6, "X2", AMBER);
    points(g, 720.0 * u, 118.0 * u, 5.4, "MOLE IN ONE!", 0x7CE05A);
    score(g, "328", "BEST 410");
    ui::timer_bar(g, 40.0, 60.0);
    chips(g, "1 HAND");
}

fn pose_match(g: &mut Shapes, art: Option<&'static Art>) {
    let u = g.unit();
    // The camera picture goes under the scene, whose frame has glass in it.
    g.camera_box(132.0 * u, 124.0 * u, 786.0 * u, 491.0 * u, 2.0 * u);
    scene(g, art);
    for (x, text, color, got) in [(264.0, "P1", 0x4D8DFF, true), (464.0, "P2", 0xFF6FB5, true), (670.0, "P3", 0xA98BFF, false)] {
        tag(g, x * u, 236.0 * u, text, color);
        if got {
            g.shine((x + 46.0) * u, 255.0 * u, 34.0 * u, 34.0 * u, rgb(GREEN, 0.6));
            g.ball((x + 46.0) * u, 255.0 * u, 17.0 * u, 17.0 * u, 0.0, rgb(0x35C46A, 1.0), 0.8);
            g.line((x + 38.0) * u, 255.0 * u, (x + 44.0) * u, 262.0 * u, 4.0 * u, [1.0; 4]);
            g.line((x + 44.0) * u, 262.0 * u, (x + 55.0) * u, 248.0 * u, 4.0 * u, [1.0; 4]);
        }
    }
    g.text_centered(1289.0 * u, 764.0 * u, 4.2 * u, "FLAMINGO", rgb(0x3A2408, 1.0));
    points(g, 566.0 * u, 300.0 * u, 5.4, "+82", 0xFFB020);
    rows(g, &[("P1", 0x4D8DFF, "452", 9), ("P2", 0xFF6FB5, "332", 9), ("P3", 0xA98BFF, "204", 9)]);
    ui::timer_bar(g, 12.0, 15.0);
    chips(g, "3 PLAYERS");
}

/// A streak above something that is falling.
fn falling(g: &mut Shapes, x: f32, y: f32, size: f32, color: u32) {
    let white = |a: f32| rgb(color, a);
    g.quad([(x - size * 0.45, y - size * 3.6), (x + size * 0.45, y - size * 3.6), (x - size * 0.8, y), (x + size * 0.8, y)], [white(0.0), white(0.0), white(0.32), white(0.32)]);
}

/// A sign that something is coming down here.
fn warning(g: &mut Shapes, x: f32, y: f32) {
    let u = g.unit();
    g.shine(x, y, 70.0 * u, 70.0 * u, rgb(0xFF4A2E, 0.6));
    g.fade_ellipse(x, y, 30.0 * u, 30.0 * u, 0.0, rgb(0xFF7A4A, 1.0), rgb(0xD8301E, 1.0));
    g.arc(x, y, 30.0 * u, 4.0 * u, 1.0, rgb(0xFFF0D8, 1.0));
    g.text_centered(x, y - 19.0 * u, 5.4 * u, "!", rgb(0xFFFFFF, 1.0));
}

fn dodge(g: &mut Shapes, art: Option<&'static Art>) {
    let u = g.unit();
    wash(g, rgb(0x1E4A32, 0.3), rgb(0x3A2A0E, 0.3));
    for i in 0..5 {
        // Shafts of light from the canopy.
        let x = (250.0 + 230.0 * i as f32) * u;
        let on = rgb(0xFFF0B4, 0.13);
        g.quad([(x, 0.0), (x + 90.0 * u, 0.0), (x - 230.0 * u, 900.0 * u), (x - 40.0 * u, 900.0 * u)], [on, on, [0.0; 4], [0.0; 4]]);
    }
    let (x, y) = (800.0 * u, 335.0 * u);
    // Where the head will land.
    g.glow(x, 726.0 * u, 120.0 * u, 34.0 * u, rgb(0x0A0A04, 0.75));
    for k in 0..3 {
        g.arc(x, 726.0 * u, (70.0 + 24.0 * k as f32) * u, 3.0 * u, 0.0, rgb(0xFF5A3A, 0.6));
    }
    let sheet = scene(g, art);
    for k in 0..7 {
        // The log's speed.
        let at = (386.0 + 20.0 * k as f32) * u;
        let long = (90.0 + 130.0 * chance(k + 40)) * u;
        let clear = rgb(0xFFF4D8, 0.0);
        g.quad([(70.0 * u, at - 2.0 * u), (70.0 * u + long, at - 2.0 * u), (70.0 * u, at + 2.0 * u), (70.0 * u + long, at + 2.0 * u)], [clear, rgb(0xFFF4D8, 0.5), clear, rgb(0xFFF4D8, 0.5)]);
    }
    falling(g, x, y, 92.0 * u, 0xFFF4D8);
    g.sprite_in(sheet, 1, x, y, 118.0 * u, 118.0 * u, -0.18, [1.0; 4], [1.1, 1.05, 0.92, 0.35]);
    for i in 0..14 {
        let r = (3.0 + 7.0 * chance(i + 500)) * u;
        g.ball(x + (chance(i + 510) - 0.5) * 220.0 * u, y - (90.0 + 190.0 * chance(i + 530)) * u, r, r * 0.8, 0.0, rgb(0x9A9078, 1.0), 0.1);
    }
    warning(g, 1190.0 * u, 196.0 * u);
    tag(g, 482.0 * u, 545.0 * u, "P1", 0x4D8DFF);
    tag(g, 990.0 * u, 296.0 * u, "P2", 0xFF6FB5);
    points(g, 600.0 * u, 470.0 * u, 6.0, "+22", 0x7CE05A);
    points(g, 1120.0 * u, 395.0 * u, 4.6, "PHEW!", 0xFFB020);
    rows(g, &[("P1", 0x4D8DFF, "112", 3), ("P2", 0xFF6FB5, "90", 2)]);
    ui::timer_bar(g, 45.0, 60.0);
    chips(g, "2 PLAYERS");
}

fn open_wide(g: &mut Shapes, art: Option<&'static Art>) {
    let u = g.unit();
    wash(g, rgb(0x3A1450, 0.42), rgb(0x101638, 0.3));
    g.shine(720.0 * u, 150.0 * u, 760.0 * u, 330.0 * u, rgb(0xFF4F9E, 0.42));
    let sheet = scene(g, art);
    g.shine(720.0 * u, 215.0 * u, 260.0 * u, 170.0 * u, rgb(0xFF4F9E, 0.5));
    for (x, y, color) in [(402.0, 520.0, 0x4D8DFF), (1038.0, 520.0, 0xFF6FB5)] {
        g.shine(x * u, y * u, 96.0 * u, 96.0 * u, rgb(color, 0.35));
        g.arc(x * u, y * u, 66.0 * u, 6.0 * u, 1.0, mix(rgb(color, 1.0), [1.0; 4], 0.3));
    }
    for (cell, x, y, r, spin) in [(1, 392.0, 336.0, 92.0, -0.12), (3, 640.0, 440.0, 78.0, 0.2), (2, 1140.0, 262.0, 84.0, 0.2), (4, 852.0, 556.0, 80.0, 0.1)] {
        falling(g, x * u, y * u, r * 0.8 * u, if cell == 4 { 0xB9E04A } else { 0xFFE6F2 });
        g.sprite_in(sheet, cell, x * u, y * u, r * u, r * u, spin, [1.0; 4], [1.08, 1.0, 1.02, 0.4]);
    }
    for k in 0..3 {
        // What comes off a sock.
        let x = (812.0 + 38.0 * k as f32) * u;
        let wave: Vec<(f32, f32)> = (0..=14).map(|i| (x + 9.0 * u * (i as f32 * 0.9 + k as f32).sin(), (478.0 - 7.0 * i as f32) * u)).collect();
        for (i, two) in wave.windows(2).enumerate() {
            g.rod(two[0].0, two[0].1, two[1].0, two[1].1, 4.0 * u, 4.0 * u, rgb(0xA6D83A, 0.7 * (1.0 - i as f32 / 14.0)), 0.0);
        }
    }
    points(g, 1286.0 * u, 440.0 * u, 6.0, "+14", 0x7CE05A);
    points(g, 1286.0 * u, 498.0 * u, 3.8, "3 IN A ROW", AMBER);
    rows(g, &[("P1", 0x4D8DFF, "36", 9), ("P2", 0xFF6FB5, "52", 9)]);
    ui::timer_bar(g, 37.0, 45.0);
    chips(g, "2 PLAYERS");
}

fn jump_rope(g: &mut Shapes, art: Option<&'static Art>) {
    let u = g.unit();
    wash(g, rgb(0xFF9A4A, 0.26), rgb(0xFFC05A, 0.2));
    g.shine(720.0 * u, 250.0 * u, 900.0 * u, 520.0 * u, rgb(0xFFB45C, 0.22));
    for x in [423.0, 720.0, 1017.0] {
        g.glow(x * u, 702.0 * u, 92.0 * u, 20.0 * u, rgb(0x2A1206, 0.6));
        for k in 0..3 {
            let side = k as f32 - 1.0;
            g.rod((x + side * 40.0) * u, 684.0 * u, (x + side * 40.0) * u, 655.0 * u, 3.0 * u, 0.6 * u, rgb(0xFFF4D8, 0.85), 0.0);
        }
    }
    // The vine, passing under them.
    let vine = curve([(268.0 * u, 366.0 * u), (222.0 * u, 925.0 * u), (1218.0 * u, 925.0 * u), (1172.0 * u, 366.0 * u)]);
    for two in vine.windows(2) {
        g.rod(two[0].0 + 5.0 * u, two[0].1 + 12.0 * u, two[1].0 + 5.0 * u, two[1].1 + 12.0 * u, 8.0 * u, 8.0 * u, rgb(0x1A0E04, 0.28), 0.0);
    }
    for (i, two) in vine.windows(2).enumerate() {
        let k = ((i as f32 - 11.5) / 12.0).abs();
        let r = (10.0 - 3.0 * k) * u;
        g.rod(two[0].0, two[0].1, two[1].0, two[1].1, r, r, rgb(0x5E8F2E, 1.0), 0.5);
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let a = (two[1].1 - two[0].1).atan2(two[1].0 - two[0].0) + side * 0.9;
        g.ellipse(two[0].0 + a.cos() * 20.0 * u, two[0].1 + a.sin() * 20.0 * u, 18.0 * u, 7.0 * u, a, rgb(0x3F7A22, 1.0));
        g.ellipse(two[0].0 + a.cos() * 20.0 * u - 1.0 * u, two[0].1 + a.sin() * 20.0 * u - 2.0 * u, 15.0 * u, 4.5 * u, a, rgb(0x93CC4A, 1.0));
    }
    scene(g, art);
    for (x, y, name, color) in [(423.0, 200.0, "P1", 0x4D8DFF), (720.0, 196.0, "P2", 0xFF6FB5), (1017.0, 200.0, "P3", 0xA98BFF)] {
        tag(g, x * u, y * u, name, color);
    }
    points(g, 720.0 * u, 120.0 * u, 5.0, "44 TURNS A MINUTE", AMBER);
    rows(g, &[("P1", 0x4D8DFF, "17", 3), ("P2", 0xFF6FB5, "17", 2), ("P3", 0xA98BFF, "15", 3)]);
    ui::timer_bar(g, 81.0, 90.0);
    chips(g, "3 PLAYERS");
}

/// Hurdles as it is in the app: the game itself, played by three stand-ins
/// who stand where the children in the camera picture are.
fn farm_run(g: &mut Shapes, _: Option<&'static Art>) {
    const DT: f32 = 1.0 / 120.0;
    const AIR: f32 = 0.42;
    let (w, h, u) = (g.w, g.h, g.unit());
    let mut game = Hurdles::new(false, 20270104);
    let mut input = Input { dt: DT, confirm: true, fps: 120.0, latency_ms: 85.0, ..Default::default() };
    let mut into = [AIR; 3];
    loop {
        let (until, next) = (game.next_hurdle(), game.passed() + 1);
        input.bodies = (0..3)
            .map(|i| {
                // The second trips on every fourth one.
                into[i] += DT;
                if into[i] >= AIR && until.is_some_and(|s| s <= AIR / 2.0 && s > AIR / 2.0 - 0.1) && (i != 1 || next % 4 != 0) {
                    into[i] = 0.0;
                }
                let x = (425.0 + 295.0 * i as f32) * u;
                let mut body = jump::stand_in(i as u32 + 1, x, 430.0 * u, 160.0 * u, jump::arc(into[i], AIR, 64.0 * u));
                body.joints[Joint::Nose as usize] = Some((x, 366.0 * u));
                body
            })
            .collect();
        if next == 8 && until.is_some_and(|s| s < 0.05) {
            break;
        }
        input.now += DT as f64;
        game.update(&input, w, h, &mut Out::default());
        input.confirm = false;
        assert!(input.now < 60.0, "the run never came to the eighth hurdle");
    }
    game.render(g, &input);
}

/// The two themes for Hurdles that were not built. Where things stand and
/// what is written is as in the game.
fn other_hurdles(g: &mut Shapes, art: Option<&'static Art>, edge: u32) {
    let u = g.unit();
    scene(g, art);
    if edge == 0x9FB4D8 {
        for (x, y, r) in [(315.0, 60.0, 260.0), (1125.0, 60.0, 260.0), (545.0, 143.0, 130.0), (895.0, 143.0, 130.0)] {
            g.shine(x * u, y * u, r * u, r * u, rgb(0xDCEBFF, 0.55));
        }
        for i in 0..60 {
            let r = 3.4 * u;
            let c = [0xFFD54A, 0xFF5CA8, 0x4D8DFF, 0x7CE05A][i as usize % 4];
            g.bar(chance(i * 3 + 70) * 1440.0 * u, chance(i * 3 + 71) * 560.0 * u, r * 1.6, r, chance(i * 3 + 72) * 6.0, rgb(c, 0.95));
        }
    }
    // Live faces in the hoods, cut from the camera picture.
    for (from, to) in [((425.0, 366.0), FACES[0]), ((720.0, 366.0), FACES[1]), ((1015.0, 366.0), FACES[2])] {
        g.camera_disc((from.0 * u, from.1 * u, 54.0 * u), to.0 * u, to.1 * u, to.2 * u);
    }
    for (x, name, color, total) in [(300.0, "P1", 0x4D8DFF, "110"), (720.0, "P2", 0xFF6FB5, "64"), (1140.0, "P3", 0xA98BFF, "98")] {
        let y = 752.0 * u;
        ui::panel(g, (x - 110.0) * u, y, 220.0 * u, 56.0 * u, 14.0 * u, 0.86);
        g.rrect((x - 100.0) * u, y + 11.0 * u, 6.0 * u, 34.0 * u, 3.0 * u, rgb(color, 1.0));
        g.text((x - 80.0) * u, y + 18.0 * u, 3.6 * u, name, rgb(color, 1.0));
        ui::figures(g, (x + 96.0) * u - Shapes::text_width(5.8 * u, total), y + 11.0 * u, 5.8 * u, total, rgb(0xFFE9B8, 1.0));
    }
    ui::panel(g, 450.0 * u, 34.0 * u, 540.0 * u, 76.0 * u, 18.0 * u, 0.86);
    ui::meter(g, 470.0 * u, 50.0 * u, 500.0 * u, 16.0 * u, 0.4, 0xFFB45C);
    g.text_centered(720.0 * u, 77.0 * u, 3.4 * u, "HURDLE 8 OF 20", rgb(PAPER, 1.0));
    mirror(g, 1154.0 * u, 38.0 * u, 244.0 * u, 152.0 * u, edge);
    chips(g, "3 PLAYERS");
}

/// Where the runners' faces are in both, and how big.
const FACES: [(f32, f32, f32); 3] = [(355.0, 398.0, 43.0), (720.0, 496.0, 46.0), (1081.0, 402.0, 43.0)];

/// A bolt of lightning from one place to another.
fn bolt(g: &mut Shapes, a: (f32, f32), b: (f32, f32), wide: f32, seed: u32) {
    let n = 9;
    let at = |i: u32| {
        let t = i as f32 / n as f32;
        let off = if i == 0 || i == n { 0.0 } else { (chance(seed + i) - 0.5) * 0.26 * (b.1 - a.1).hypot(b.0 - a.0) };
        (a.0 + (b.0 - a.0) * t + off, a.1 + (b.1 - a.1) * t)
    };
    for (r, color) in [(wide * 3.2, rgb(0x6A8CFF, 0.28)), (wide, rgb(0xBFD4FF, 0.95)), (wide * 0.45, rgb(0xFFFFFF, 1.0))] {
        for i in 0..n {
            let (p, q) = (at(i), at(i + 1));
            g.rod(p.0, p.1, q.0, q.1, r, r, color, 0.0);
        }
    }
    g.shine(b.0, b.1, wide * 22.0, wide * 12.0, rgb(0xBFD4FF, 0.9));
}

fn chop_chop(g: &mut Shapes, art: Option<&'static Art>) {
    let u = g.unit();
    let sheet = scene(g, art);
    for i in 0..6 {
        let t = i as f32 / 6.0;
        g.glow((1238.0 + 26.0 * (t * 8.0).sin()) * u, (470.0 - 250.0 * t) * u, (60.0 + 50.0 * t) * u, (54.0 + 40.0 * t) * u, rgb(0xFFF4E6, 0.2 * (1.0 - t)));
    }
    // The cleaver, on its way down.
    let (x, y) = (878.0 * u, 540.0 * u);
    for k in 0..4 {
        g.sprite_in(sheet, 1, x + 4.0 * k as f32 * u, y - 26.0 * (4 - k) as f32 * u, 170.0 * u, 170.0 * u, 0.06, [0.09, 0.09, 0.09, 0.09], [1.0, 1.0, 1.0, 0.6]);
    }
    g.sprite_in(sheet, 1, x, y, 170.0 * u, 170.0 * u, 0.06, [1.0; 4], [1.05, 1.02, 1.0, 0.45]);
    drops(g, 842.0 * u, 640.0 * u, 88.0 * u, [0xFF8A1E, 0xFFC04A], 300);
    points(g, 1050.0 * u, 575.0 * u, 6.0, "+1", 0xFFB020);
    points(g, 720.0 * u, 119.0 * u, 4.2, "11 CARROTS", 0xFF9A3C);
    g.text_centered(716.0 * u, 164.0 * u, 2.9 * u, "TODAY: CARROTS", rgb(0xF2F0E2, 0.92));
    g.text_centered(716.0 * u, 191.0 * u, 2.9 * u, "TOMORROW: CARROTS", rgb(0xF2F0E2, 0.92));
    score(g, "89", "BEST 124");
    ui::timer_bar(g, 13.0, 20.0);
    mirror(g, 1166.0 * u, 34.0 * u, 230.0 * u, 144.0 * u, 0xC98A4A);
    chips(g, "2 HANDS");
}

fn drum_roll(g: &mut Shapes, art: Option<&'static Art>) {
    let u = g.unit();
    // The player's face is the face of the moon.
    let (mx, my, r) = (720.0 * u, 236.0 * u, 86.0 * u);
    scene(g, art);
    g.camera_disc((720.0 * u, 372.0 * u, 64.0 * u), mx, my, r);
    for i in 0..5 {
        let k = i as f32 / 5.0;
        g.arc(mx, my, r - 5.0 * u * k, 8.0 * u, 1.0, rgb(0xFFE9B0, 0.5 * (1.0 - k)));
    }
    g.fade_ellipse(mx, my, r, r, 0.0, rgb(0xFFE3A0, 0.0), rgb(0xFFD98A, 0.6));
    bolt(g, (520.0 * u, 60.0 * u), (425.0 * u, 540.0 * u), 5.0 * u, 41);
    for k in 0..3 {
        let q = 1.0 + 0.34 * k as f32;
        g.arc(425.0 * u, 540.0 * u, 60.0 * q * u, 3.0 * u, 1.0, rgb(0xDCE8FF, 0.7 - 0.2 * k as f32));
    }
    for (hand, tip) in [((318.0, 366.0), (418.0, 528.0)), ((1168.0, 300.0), (1064.0, 448.0))] {
        let (hx, hy, tx, ty) = (hand.0 * u, hand.1 * u, tip.0 * u, tip.1 * u);
        g.rod(hx + 9.0 * u, hy + 16.0 * u, tx + 9.0 * u, ty + 16.0 * u, 11.0 * u, 11.0 * u, rgb(0x05081E, 0.3), 0.0);
        g.rod(hx, hy, tx, ty, 13.0 * u, 9.0 * u, rgb(0xD99A52, 1.0), 0.7);
        g.ball(tx, ty, 27.0 * u, 25.0 * u, 0.0, rgb(0xF7E6C8, 1.0), 0.35);
        g.shine(hx, hy, 80.0 * u, 80.0 * u, rgb(0x49D6FF, 0.6));
        g.ball(hx, hy, 25.0 * u, 25.0 * u, 0.0, rgb(0x49D6FF, 1.0), 0.9);
    }
    for i in 0..12 {
        // Beats a second, as a rising row of lights.
        let on = i < 8;
        let c = if i < 5 { 0x5BE08A } else { 0xFFC23A };
        let (bx, by) = ((539.0 + 33.0 * i as f32) * u, (846.0 - 2.4 * i as f32) * u);
        g.fade_rrect(bx - 12.0 * u, by - (8.0 + 1.6 * i as f32) * u, 24.0 * u, (16.0 + 4.0 * i as f32) * u, 6.0 * u, if on { mix(rgb(c, 1.0), [1.0; 4], 0.35) } else { rgb(0x3A4470, 0.9) }, if on { rgb(c, 1.0) } else { rgb(0x2A3258, 0.9) });
        if on {
            g.shine(bx, by, 26.0 * u, 30.0 * u, rgb(c, 0.4));
        }
    }
    points(g, 236.0 * u, 610.0 * u, 7.0, "BOOM!", 0xFFC23A);
    score(g, "119", "BEST 163");
    ui::timer_bar(g, 13.0, 20.0);
    chips(g, "2 HANDS");
}

fn balloon_pump(g: &mut Shapes, art: Option<&'static Art>) {
    let u = g.unit();
    scene(g, art);
    for (face, at, name, color, k, text) in [
        (425.0, BASKETS[0], "P1", 0x4D8DFF, 0.7, "35 OF 50"),
        (720.0, BASKETS[1], "P2", 0xFF6FB5, 0.44, "22 OF 50"),
        (1015.0, BASKETS[2], "P3", 0xA98BFF, 0.56, "28 OF 50"),
    ] {
        g.camera_disc((face * u, 366.0 * u, 54.0 * u), at.0 * u, at.1 * u, at.2 * u);
        g.arc(at.0 * u, at.1 * u, at.2 * u, 7.0 * u, 1.0, rgb(0xFFF1D0, 1.0));
        g.arc(at.0 * u, at.1 * u, (at.2 + 5.0) * u, 3.0 * u, 1.0, rgb(0xA8762E, 0.9));
        let y = 760.0 * u;
        ui::panel(g, (at.3 - 130.0) * u, y, 260.0 * u, 62.0 * u, 16.0 * u, 0.86);
        ui::meter(g, (at.3 - 114.0) * u, y + 12.0 * u, 228.0 * u, 15.0 * u, k, color);
        g.text((at.3 - 112.0) * u, y + 35.0 * u, 3.0 * u, name, rgb(color, 1.0));
        g.text_right((at.3 + 112.0) * u, y + 35.0 * u, 3.0 * u, text, rgb(PAPER, 1.0));
    }
    points(g, 720.0 * u, 126.0 * u, 4.6, "RUN ON THE SPOT!", 0xFFB45C);
    ui::timer_bar(g, 50.0, 60.0);
    mirror(g, 1166.0 * u, 34.0 * u, 230.0 * u, 144.0 * u, 0xC8743A);
    chips(g, "3 PLAYERS");
}

/// Where the players' faces are on their balloons, and how big.
const BASKETS: [(f32, f32, f32, f32); 3] = [(316.0, 340.0, 70.0, 335.0), (720.0, 427.0, 52.0, 720.0), (1122.0, 396.0, 60.0, 1105.0)];

fn hippo_chomp(g: &mut Shapes, art: Option<&'static Art>) {
    let u = g.unit();
    wash(g, rgb(0xFFE6A8, 0.2), rgb(0x3FA08A, 0.24));
    let sheet = art.expect("a scene");
    let r = |kind: Kind| kind.radius() * 900.0 * u * 1.1;
    for (x, upper, lower, name, color, fruit) in [(453.0, 399.0, 558.0, "P1", 0x4D8DFF, None), (838.0, 449.0, 510.0, "P2", 0xFF6FB5, Some(Kind::Orange)), (1223.0, 376.0, 575.0, "P3", 0xA98BFF, Some(Kind::Watermelon))] {
        let size = 112.0 * u;
        let (x, top, low) = (x * u, upper * u, lower * u);
        g.glow(x + 12.0 * u, (top + low) / 2.0 + 24.0 * u, size * 1.05, (low - top) / 2.0 + size * 0.8, rgb(0x0A2018, 0.45));
        // The mouth, as deep as it is open.
        g.fade_rrect(x - size * 0.6, top - size * 0.05, size * 1.2, low - top + size * 0.25, size * 0.4, rgb(0x7A1428, 1.0), rgb(0xB8344A, 1.0));
        g.glow(x, (top + low) / 2.0, size * 0.62, (low - top) * 0.5, rgb(0x2A0410, 0.8));
        // The corners of it: folds of cheek that stretch as it opens.
        for side in [-1.0, 1.0] {
            let skin = mix(rgb(0xB58F9C, 1.0), rgb(color, 1.0), 0.22);
            let middle = (x + side * size * 0.52, (top + low) / 2.0 + size * 0.05);
            g.rod(x + side * size * 0.62, top - size * 0.1, middle.0, middle.1, size * 0.13, size * 0.1, skin, 0.4);
            g.rod(middle.0, middle.1, x + side * size * 0.6, low + size * 0.12, size * 0.1, size * 0.13, skin, 0.4);
        }
        if let Some(kind) = fruit {
            fruit::draw(g, kind, x + 4.0 * u, (top + low) / 2.0 + 14.0 * u, r(kind).min((low - top) * 0.36), 0.3, false);
        }
        g.sprite_in(sheet, 2, x, low + size * 0.16, size, size, 0.0, tint(color), [1.05, 1.03, 0.98, 0.35]);
        g.sprite_in(sheet, 1, x, top - size * 0.22, size, size, 0.0, tint(color), [1.05, 1.03, 0.98, 0.35]);
        tag(g, x, top - size * 1.42, name, color);
    }
    sparks(g, 838.0 * u, 480.0 * u, 128.0 * u, 172.0 * u, 0xFFD54A, 77);
    for (kind, x, y, spin) in [(Kind::Lemon, 262.0, 520.0, 0.5), (Kind::Apple, 645.0, 565.0, 0.2), (Kind::Peach, 1030.0, 430.0, -0.3), (Kind::Pineapple, 1370.0, 430.0, 0.6)] {
        for k in 0..3 {
            g.line((x + 52.0) * u, (y - 14.0 + 14.0 * k as f32) * u, (x + 84.0 + 14.0 * (k % 2) as f32) * u, (y - 14.0 + 14.0 * k as f32) * u, 3.0 * u, rgb(0xFFFFFF, 0.45));
        }
        fruit::draw(g, kind, x * u, y * u, r(kind), spin, false);
    }
    scene(g, art);
    points(g, 838.0 * u, 236.0 * u, 5.4, "CHOMP! +1", 0x7CE05A);
    rows(g, &[("P1", 0x4D8DFF, "14", 9), ("P2", 0xFF6FB5, "9", 9), ("P3", 0xA98BFF, "13", 9)]);
    ui::timer_bar(g, 48.0, 60.0);
    chips(g, "3 PLAYERS");
}

/// A hippo a little of the player's colour.
fn tint(color: u32) -> [f32; 4] {
    mix([1.0; 4], rgb(color, 1.0), 0.3)
}

fn red_light(g: &mut Shapes, art: Option<&'static Art>) {
    let u = g.unit();
    wash(g, rgb(0x2A0A2E, 0.5), rgb(0x3A0A18, 0.42));
    g.shine(1210.0 * u, 250.0 * u, 760.0 * u, 620.0 * u, rgb(0xFF2A2A, 0.5));
    for i in 0..18 {
        // Lights of the town, out of focus in the rain.
        let c = [0xFF4F6A, 0x35C8F0, 0xFFB45C, 0xB06AFF][i as usize % 4];
        let r = (16.0 + 34.0 * chance(i * 5 + 603)) * u;
        g.fade_ellipse(chance(i * 5 + 601) * 1440.0 * u, (80.0 + 260.0 * chance(i * 5 + 602)) * u, r, r, 0.0, rgb(c, 0.13), rgb(c, 0.24));
    }
    for (x, still) in [(323.0, true), (592.0, false), (860.0, true)] {
        // A ring round each child on the floor: ice for still, red for not.
        let c = if still { 0x8FE6FF } else { 0xFF4A3A };
        g.shine(x * u, 712.0 * u, 190.0 * u, 60.0 * u, rgb(c, 0.6));
    }
    scene(g, art);
    g.shine(1245.0 * u, 229.0 * u, 230.0 * u, 230.0 * u, rgb(0xFF3A2E, 0.75));
    for i in 0..120 {
        // Rain.
        let (x, y) = (chance(i * 3 + 1201) * 1500.0 * u, chance(i * 3 + 1202) * 900.0 * u);
        let long = (22.0 + 36.0 * chance(i * 3 + 1203)) * u;
        g.quad([(x, y), (x + 1.8 * u, y), (x - long * 0.16, y + long), (x - long * 0.16 + 1.8 * u, y + long)], [rgb(0xD6E6FF, 0.0), rgb(0xD6E6FF, 0.0), rgb(0xD6E6FF, 0.42), rgb(0xD6E6FF, 0.42)]);
    }
    for (x, name, color, k, still) in [(300.0, "P1", 0x4D8DFF, 0.05, true), (610.0, "P2", 0xFF6FB5, 0.82, false), (866.0, "P3", 0xA98BFF, 0.02, true)] {
        tag(g, x * u, 266.0 * u, name, color);
        ui::panel(g, (x - 74.0) * u, 768.0 * u, 148.0 * u, 34.0 * u, 12.0 * u, 0.86);
        ui::meter(g, (x - 62.0) * u, 778.0 * u, 124.0 * u, 14.0 * u, k, if still { 0x7CE05A } else { 0xFF4A3A });
    }
    points(g, 720.0 * u, 128.0 * u, 11.0, "FREEZE!", 0xFF4A3A);
    points(g, 740.0 * u, 222.0 * u, 3.8, "I SAW THAT!", 0xFFB020);
    fruit::heart(g, 500.0 * u, 330.0 * u, 26.0 * u, rgb(0xFF4F6E, 1.0));
    g.line(486.0 * u, 306.0 * u, 504.0 * u, 330.0 * u, 5.0 * u, rgb(0x3A0A18, 1.0));
    g.line(504.0 * u, 330.0 * u, 494.0 * u, 352.0 * u, 5.0 * u, rgb(0x3A0A18, 1.0));
    rows(g, &[("P1", 0x4D8DFF, "640", 3), ("P2", 0xFF6FB5, "710", 1), ("P3", 0xA98BFF, "455", 2)]);
    ui::timer_bar(g, 34.0, 60.0);
    chips(g, "3 PLAYERS");
}

fn dance_routine(g: &mut Shapes, art: Option<&'static Art>) {
    let u = g.unit();
    let screen = SCREEN;
    g.camera_box(screen.0 * u, screen.1 * u, screen.2 * u, screen.3 * u, 2.0 * u);
    for i in 0..24 {
        // The song, as bars along the foot of the screen.
        let k = 0.25 + 0.75 * (chance(i + 2200) * 0.6 + 0.4 * (i as f32 * 0.7).sin().abs());
        let c = mix(rgb(0xFF4FA8, 0.95), rgb(0x35C8F0, 0.95), i as f32 / 23.0);
        let x = screen.0 + 8.0 + i as f32 * (screen.2 - 16.0) / 24.0;
        g.rrect(x * u, (screen.1 + screen.3 - 8.0 - 34.0 * k) * u, ((screen.2 - 16.0) / 24.0 - 5.0) * u, 34.0 * k * u, 3.0 * u, c);
    }
    scene(g, art);
    // Beams, which swing with the music.
    for (x, lean, color) in [(180.0, 250.0, 0xFF4FA8), (470.0, 120.0, 0x35C8F0), (970.0, -120.0, 0xFFC23A), (1260.0, -250.0, 0x9A6CFF)] {
        let (on, off) = (rgb(color, 0.3), rgb(color, 0.0));
        g.quad([((x - 9.0) * u, 0.0), ((x + 9.0) * u, 0.0), ((x + lean - 120.0) * u, 760.0 * u), ((x + lean + 120.0) * u, 760.0 * u)], [on, on, off, off]);
        g.shine(x * u, 4.0 * u, 80.0 * u, 50.0 * u, rgb(color, 0.9));
    }
    // The mark: rings that close in on the beat.
    let (mx, my) = (MARK.0 * u, MARK.1 * u);
    g.shine(mx, my, 210.0 * u, 74.0 * u, rgb(0xFFE08A, 0.75));
    // How each did, over their heads.
    let grades = [("GROOVY", 0xFFC23A), ("GROOVY", 0xFFC23A), ("NEARLY", 0x8FC8FF), ("GROOVY", 0xFFC23A)];
    for (i, (word, color)) in grades.iter().enumerate() {
        let x = screen.0 + screen.2 * (0.5 + (i as f32 - 1.5) * 0.2005);
        tag(g, x * u, 176.0 * u, ["P1", "P2", "P3", "P4"][i], [0x4D8DFF, 0xFF6FB5, 0xA98BFF, 0xFFA616][i]);
        points(g, x * u, 220.0 * u, 2.3, word, *color);
    }
    points(g, 720.0 * u, 128.0 * u, 4.2, "STREAK 12", AMBER);
    rows(g, &[("P1", 0x4D8DFF, "820", 9), ("P2", 0xFF6FB5, "760", 9), ("P3", 0xA98BFF, "540", 9), ("P4", 0xFFA616, "690", 9)]);
    ui::panel(g, 450.0 * u, 30.0 * u, 540.0 * u, 76.0 * u, 18.0 * u, 0.86);
    ui::meter(g, 470.0 * u, 46.0 * u, 500.0 * u, 14.0 * u, 0.38, 0xFF6FB5);
    g.text(472.0 * u, 73.0 * u, 3.2 * u, "YOUR SONG", rgb(PAPER, 1.0));
    g.text_right(968.0 * u, 73.0 * u, 3.2 * u, "1:12 OF 3:10", rgb(MUTED, 1.0));
    chips(g, "4 PLAYERS");
}

/// Where the big screen's picture is, and the mark on the record.
const SCREEN: (f32, f32, f32, f32) = (436.0, 98.0, 568.0, 355.0);
const MARK: (f32, f32) = (720.0, 755.0);

// ---- The library ----

/// The wide picture for a game's box, and the shapes that stand in front.
macro_rules! boxed {
    ($name:literal, $tall:literal, $($cell:expr),*) => {{
        const CELLS: &[Cell] = &[Cell::picture(0, 0, 1266, 450) $(, $cell)*];
        sheet($name, "", (1266, $tall), CELLS).expect("a sheet")
    }};
}

fn library(g: &mut Shapes, _: Option<&'static Art>) {
    let entry = |title: &str, tagline: &str, cover: Cover| Entry { title: title.into(), tagline: tagline.into(), scores: Vec::new(), players: (1, 2), cover: Some(cover), problem: None };
    // A picture as wide as the inside of a box, over what is behind it.
    let front = |g: &mut Shapes, art: &'static Art, cx: f32, cy: f32, u: f32| {
        g.sprite(art, 0, cx, cy - 4.0 * u, 190.0 * u, 67.5 * u, 0.0, [1.0; 4]);
    };
    let market = boxed!("market", 450,);
    let bath = boxed!("bath", 950, Cell::picture(0, 450, 400, 400), Cell::picture(400, 450, 400, 400), Cell::picture(800, 450, 400, 400));
    let beach = boxed!("beach", 850, Cell::model(0, 450, 400, 400), Cell::model(400, 450, 400, 400));
    let jam = boxed!("jam", 850, Cell::model(0, 450, 400, 400));
    let ice = boxed!("ice", 850, Cell::model(0, 450, 400, 400), Cell::model(400, 450, 400, 400));
    let moles = boxed!("moles", 850, Cell::model(0, 450, 400, 400));
    let entries = vec![
        entry("Blade Rush", "Sweep a hand through fruit", Box::new(move |g, cx, cy, u| {
            front(g, market, cx, cy, u);
            fruit::draw(g, Kind::Orange, cx - 78.0 * u, cy - 4.0 * u, 22.0 * u, 0.3, false);
            halves(g, Kind::Watermelon, cx, cy + 2.0 * u, 33.0 * u, -0.6, 4.0 * u, 0.5);
            fruit::draw(g, Kind::Strawberry, cx + 74.0 * u, cy - 6.0 * u, 20.0 * u, -0.3, false);
            ribbon(g, &curve([(cx - 48.0 * u, cy + 34.0 * u), (cx - 14.0 * u, cy + 14.0 * u), (cx + 16.0 * u, cy - 10.0 * u), (cx + 44.0 * u, cy - 40.0 * u)]), 2.6 * u, 0x49D6FF);
        })),
        entry("Bubble Pop", "Pop bubbles with your hands", Box::new(move |g, cx, cy, u| {
            for (cell, x, y, r) in [(1, -92.0, -14.0, 28.0), (2, -20.0, -26.0, 24.0), (1, 40.0, -10.0, 32.0), (2, 112.0, -28.0, 25.0)] {
                g.sprite(bath, cell, cx + x * u, cy + y * u, r / 0.9 * u, r / 0.9 * u, 0.0, [1.0; 4]);
            }
            front(g, bath, cx, cy, u);
        })),
        entry("Volleyball", "Keep the balls up with your palms", Box::new(move |g, cx, cy, u| {
            front(g, beach, cx, cy, u);
            for (cell, x, y, r, spin) in [(1, -52.0, -14.0, 30.0, 0.2), (2, 22.0, -30.0, 25.0, -0.4)] {
                g.glow(cx + (x + 3.0) * u, cy + (y + 6.0) * u, r * 1.1 * u, r * 1.1 * u, rgb(0x0A2030, 0.4));
                g.sprite(beach, cell, cx + x * u, cy + y * u, r / 0.9 * u, r / 0.9 * u, spin, [1.0; 4]);
            }
        })),
        entry("Catch", "Catch fruit in a pan", Box::new(move |g, cx, cy, u| {
            front(g, jam, cx, cy, u);
            fruit::draw(g, Kind::Peach, cx - 44.0 * u, cy - 14.0 * u, 18.0 * u, -0.3, false);
            fruit::draw(g, Kind::Lemon, cx + 8.0 * u, cy - 30.0 * u, 17.0 * u, 0.5, false);
            fruit::draw(g, Kind::Plum, cx + 56.0 * u, cy - 10.0 * u, 17.0 * u, 0.2, false);
            g.sprite(jam, 1, cx + 4.0 * u, cy + 27.0 * u, 42.0 * u, 42.0 * u, 0.0, [1.0; 4]);
        })),
        entry("Goalie", "Block shots with both hands", Box::new(move |g, cx, cy, u| {
            front(g, ice, cx, cy, u);
            for (x, flip) in [(-104.0, 1.0f32), (104.0, -1.0)] {
                g.glow(cx + (x + 3.0) * u, cy + 12.0 * u, 42.0 * u, 42.0 * u, rgb(0x061030, 0.5));
                g.sprite(ice, 2, cx + x * u, cy + 4.0 * u, flip * 46.0 * u, 46.0 * u, 0.2 * flip, [1.0; 4]);
            }
            g.sprite(ice, 1, cx + 32.0 * u, cy - 22.0 * u, 22.0 * u, 22.0 * u, 0.3, [1.0; 4]);
        })),
        entry("Whack-a-Mole", "Bop the moles as they pop up", Box::new(move |g, cx, cy, u| {
            front(g, moles, cx, cy, u);
            g.sprite(moles, 1, cx - 6.0 * u, cy - 18.0 * u, 44.0 * u, 44.0 * u, 0.0, [1.0; 4]);
        })),
    ];
    let mut library = Library::new(entries, false);
    library.set_level(Level::Kids);
    library.update(&Input::default(), g.w, g.h, &mut Out::default());
    library.render(g, &Input::default(), "ON");
}

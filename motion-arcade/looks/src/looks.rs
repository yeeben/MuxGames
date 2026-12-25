//! What is drawn over each scene.

use crate::{FULL, H, Look, W};
use arcade_sdk::art::Art;
use arcade_sdk::effects::chance;
use arcade_sdk::fruit;
use arcade_sdk::ui::{self, AMBER, GREEN, MUTED, PAPER};
use arcade_sdk::{Game, Input, Joint, Out, Shapes, jump, mix, rgb, shade};
use hurdles::Hurdles;

type Draw = fn(&mut Shapes, Option<&'static Art>);

pub fn all() -> Vec<Look> {
    let look = |id, room, scene, draw: Draw| Look { id, room, scene, draw };
    vec![
        look("pose-match", Some((7, None)), Some(("gallery", (W, H), &[FULL])), pose_match),
        look("hurdles", Some((14, None)), None, farm_run),
        look("hurdles-stadium", Some((14, None)), Some(("stadium", (W, H), &[FULL])), |g, art| other_hurdles(g, art, 0x9FB4D8)),
        look("hurdles-rooftops", Some((14, None)), Some(("roofs", (W, H), &[FULL])), |g, art| other_hurdles(g, art, 0xC98A5A)),
        look("dance-routine", Some((17, None)), Some(("record", (W, H), &[FULL])), dance_routine),
    ]
}

// ---- What several of them use ----

/// The scene's own picture, over the whole screen.
fn scene(g: &mut Shapes, art: Option<&'static Art>) -> &'static Art {
    let art = art.expect("a scene");
    let (w, h) = (g.w, g.h);
    g.sprite(art, 0, w / 2.0, h / 2.0, w / 2.0, h / 2.0, 0.0, [1.0; 4]);
    art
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

// ---- The games ----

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

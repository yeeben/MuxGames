//! What is drawn over each scene.

use crate::{FULL, H, Look, W};
use arcade_sdk::art::Art;
use arcade_sdk::effects::chance;
use arcade_sdk::ui::{self, GREEN, PAPER};
use arcade_sdk::{Game, Input, Joint, Out, Shapes, jump, mix, rgb, shade};
use hurdles::Hurdles;

type Draw = fn(&mut Shapes, Option<&'static Art>);

pub fn all() -> Vec<Look> {
    let look = |id, scene, draw: Draw| Look { id, scene, draw };
    vec![
        look("hurdles", None, farm_run),
        look("hurdles-stadium", Some(("stadium", (W, H), &[FULL])), |g, art| other_hurdles(g, art, 0x9FB4D8)),
        look("hurdles-rooftops", Some(("roofs", (W, H), &[FULL])), |g, art| other_hurdles(g, art, 0xC98A5A)),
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

/// The camera picture, small, in a frame at the top right.
fn mirror(g: &mut Shapes, x: f32, y: f32, w: f32, h: f32, edge: u32) {
    let u = g.unit();
    g.soft_rrect(x + 4.0 * u, y + 8.0 * u, w, h, 14.0 * u, 26.0 * u, rgb(0x000000, 0.5));
    g.fade_rrect(x - 8.0 * u, y - 8.0 * u, w + 16.0 * u, h + 16.0 * u, 16.0 * u, mix(rgb(edge, 1.0), [1.0; 4], 0.35), shade(rgb(edge, 1.0), 0.6));
    g.camera_box(x, y, w, h, 9.0 * u);
}

// ---- The games ----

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

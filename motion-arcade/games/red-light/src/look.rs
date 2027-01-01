//! Everything Red Light Green Light draws: a street crossing on a wet night,
//! with an officer on duty who is the traffic light. The rules are in
//! `lib.rs`; nothing here changes them. Each thing on screen has a function
//! of its own, and `round` puts them together. `crossing.wgsl` has the road
//! and the officer, which the host makes into pictures once.

use std::f32::consts::{PI, TAU};

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::effects::{self, chance};
use arcade_sdk::fruit;
use arcade_sdk::party::{self, Seat, Spot};
use arcade_sdk::ui::{self, AMBER, DIM, PAPER};
use arcade_sdk::{Input, Shapes, rgb};

use crate::movement::Watch;
use crate::{Light, RedLight, Shaker, Tuning, tuning};

const WGSL: &str = include_str!("crossing.wgsl");
static CROSSING: Art = Art::scene(
    "crossing",
    WGSL,
    (1600, 1870),
    &[Cell::picture(0, 0, 1600, 1000), Cell::picture(0, 1016, 512, 854), Cell::picture(528, 1016, 512, 854), Cell::picture(1056, 1016, 512, 854)],
);
static CARD: Art = Art::scene("crossing card", WGSL, (760, 486), &[Cell::picture(0, 0, 760, 270), Cell::picture(0, 286, 120, 200), Cell::picture(136, 286, 120, 200), Cell::picture(272, 286, 120, 200)]);

/// The lights themselves, and the ice on someone holding still.
const RED_LAMP: u32 = 0xFF2A1F;
const AMBER_LAMP: u32 = 0xFFA81C;
const GREEN_LAMP: u32 = 0x18E07A;
const ICE: u32 = 0xA8E6FF;
const CAUGHT: u32 = 0xFF4D4D;

impl Light {
    fn color(self) -> u32 {
        match self {
            Light::Green => GREEN_LAMP,
            Light::Amber => AMBER_LAMP,
            Light::Red => RED_LAMP,
        }
    }

    /// Which picture of the officer shows it, and how far down the picture
    /// the lamp is, in halves of its height.
    fn officer(self) -> (usize, f32) {
        match self {
            Light::Red => (1, -0.49),
            Light::Amber => (2, -0.16),
            Light::Green => (3, 0.19),
        }
    }
}

/// Two colours mixed: `k` 0 is all `a`, 1 is all `b`.
fn mix(a: u32, b: u32, k: f32) -> u32 {
    let part = |shift: u32| {
        let (a, b) = (((a >> shift) & 0xFF) as f32, ((b >> shift) & 0xFF) as f32);
        ((a + (b - a) * k.clamp(0.0, 1.0)).round() as u32) << shift
    };
    part(16) | part(8) | part(0)
}

/// The colour of shaking this hard, from 0 to 1: green, through yellow, to
/// a hot orange.
pub fn heat(share: f32) -> u32 {
    if share < 0.5 { mix(GREEN_LAMP, 0xFFE03A, share * 2.0) } else { mix(0xFFE03A, 0xFF5A1F, share * 2.0 - 1.0) }
}

/// A curve round (`cx`, `cy`) from one angle to another, in radians from the
/// right, clockwise.
fn sweep(g: &mut Shapes, cx: f32, cy: f32, r: f32, from: f32, to: f32, width: f32, color: [f32; 4]) {
    let steps = (((to - from).abs() / TAU * 40.0).ceil() as usize).max(2);
    let at = |i: usize| {
        let angle = from + (to - from) * i as f32 / steps as f32;
        (cx + r * angle.cos(), cy + r * angle.sin())
    };
    for i in 0..steps {
        let (a, b) = (at(i), at(i + 1));
        g.line(a.0, a.1, b.0, b.1, width, color);
    }
}

/// The town at night, out of focus behind the players, and the wet dusk over
/// the camera picture.
fn draw_town(g: &mut Shapes) {
    let (w, h, u) = (g.w, g.h, g.unit());
    g.fade_rect(0.0, 0.0, w, h, rgb(0x2A0A3E, 0.34), rgb(0x1A0A2E, 0.3));
    for i in 0..18 {
        let color = [0xFF4F6A, 0x35C8F0, 0xFFB45C, 0xB06AFF][i as usize % 4];
        let r = (16.0 + 34.0 * chance(i * 5 + 603)) * u;
        g.fade_ellipse(chance(i * 5 + 601) * w, (80.0 + 260.0 * chance(i * 5 + 602)) * u, r, r, 0.0, rgb(color, 0.07), rgb(color, 0.15));
    }
}

/// The light's colour coming in from the edges of the screen, so nobody has
/// to look round to know what it shows. `strength` is 0 to 1.
fn edge_glow(g: &mut Shapes, color: u32, strength: f32) {
    let (w, h, u) = (g.w, g.h, g.unit());
    for (deep, alpha) in [(120.0 * u, 0.5), (44.0 * u, 0.5)] {
        let (ink, none) = (rgb(color, alpha * strength), rgb(color, 0.0));
        g.fade_rect(0.0, 0.0, w, deep, ink, none);
        g.fade_rect(0.0, h - deep, w, deep, none, ink);
        g.quad([(0.0, 0.0), (deep, 0.0), (0.0, h), (deep, h)], [ink, none, ink, none]);
        g.quad([(w - deep, 0.0), (w, 0.0), (w - deep, h), (w, h)], [none, ink, none, ink]);
    }
}

/// The wet road along the front.
fn draw_street(g: &mut Shapes) {
    effects::backdrop(g, &CROSSING);
}

fn officer(g: &mut Shapes, art: &'static Art, x: f32, foot: f32, tall: f32, light: Light, strength: f32) {
    let (cell, lamp) = light.officer();
    // The picture is a little taller than what is in it.
    let (hh, hw) = (0.535 * tall, 0.535 * tall * 512.0 / 854.0);
    let y = foot - 0.928 * hh;
    // The lamp lights up the rain and the road round it.
    g.shine(x + 0.1 * hw, y + lamp * hh, 0.85 * tall, 0.8 * tall, rgb(light.color(), 0.34 * strength));
    g.glow(x + 0.36 * hw, foot, 0.2 * tall, 0.03 * tall, rgb(0x05030A, 0.75));
    g.sprite(art, cell, x, y, hw, hh, 0.0, [1.0; 4]);
    g.shine(x + 0.24 * hw, y + lamp * hh, 0.26 * tall, 0.26 * tall, rgb(light.color(), 0.6 * strength));
    g.shine(x + 0.3 * hw, foot + 0.07 * tall, 0.34 * tall, 0.08 * tall, rgb(light.color(), 0.5 * strength));
}

/// Rain, falling a little to the left.
fn draw_rain(g: &mut Shapes, now: f32) {
    let (w, h, u) = (g.w, g.h, g.unit());
    let (none, ink) = (rgb(0xD6E6FF, 0.0), rgb(0xD6E6FF, 0.36));
    for i in 0..110 {
        let long = (22.0 + 36.0 * chance(i * 3 + 1203)) * u;
        let fallen = (chance(i * 3 + 1202) + now * (1.1 + 0.6 * chance(i * 3 + 1204))).fract();
        let y = fallen * (h + 2.0 * long) - 2.0 * long;
        let x = chance(i * 3 + 1201) * 1.1 * w - 0.16 * y;
        let wide = 1.8 * u;
        g.quad([(x, y), (x + wide, y), (x - long * 0.16, y + long), (x - long * 0.16 + wide, y + long)], [none, none, ink, ink]);
    }
}

/// The crossing, for a menu to be read over.
pub fn draw_quiet(g: &mut Shapes, now: f32) {
    draw_town(g);
    draw_street(g);
    draw_rain(g, now);
}

/// A row of bars, taller to the right, the first `share` of them lit in the
/// colours `ink` gives for how far along they are.
fn bars(g: &mut Shapes, x: f32, bottom: f32, width: f32, height: f32, share: f32, ink: impl Fn(f32) -> u32) {
    const COUNT: usize = 14;
    let step = width / COUNT as f32;
    for i in 0..COUNT {
        let along = (i as f32 + 0.5) / COUNT as f32;
        let tall = height * (0.4 + 0.6 * along);
        let lit = (share * COUNT as f32 - i as f32).clamp(0.0, 1.0);
        let (left, top) = (x + i as f32 * step, bottom - tall);
        g.rrect(left, top, step * 0.68, tall, step * 0.2, rgb(0xFFFFFF, 0.14));
        if lit > 0.0 {
            g.rrect(left, top, step * 0.68, tall, step * 0.2, rgb(ink(along), lit));
        }
    }
}

/// The panel under a player's head: a word, a figure, and a meter.
fn meter(g: &mut Shapes, head: Spot, word: &str, figure: &str, share: f32, ink: impl Fn(f32) -> u32) {
    let u = g.unit();
    let (x, y, r) = head;
    let (width, top) = (196.0 * u, y + r + 14.0 * u);
    let left = x - width / 2.0;
    ui::panel(g, left, top, width, 72.0 * u, 16.0 * u, 0.86);
    g.text(left + 16.0 * u, top + 10.0 * u, 2.3 * u, word, rgb(PAPER, 0.95));
    g.text_right(left + width - 16.0 * u, top + 10.0 * u, 2.3 * u, figure, rgb(ink(share), 1.0));
    bars(g, left + 16.0 * u, top + 63.0 * u, width - 28.0 * u, 30.0 * u, share, ink);
}

/// Curves either side of the head of someone shaking: more of them, and
/// wilder, the harder they shake.
fn shake_lines(g: &mut Shapes, head: Spot, share: f32, now: f32) {
    let u = g.unit();
    let (x, y, r) = head;
    for i in 0..4 {
        let on = (share * 4.0 - i as f32).clamp(0.0, 1.0);
        if on <= 0.0 {
            break;
        }
        let wobble = (now * 26.0 + i as f32 * 1.9).sin() * 0.05 * r * share;
        let out = r * (1.24 + 0.2 * i as f32) + wobble;
        let half = 0.42 + 0.05 * i as f32;
        for middle in [0.0, PI] {
            sweep(g, x, y, out, middle - half, middle + half, 5.0 * u, rgb(heat(share), 0.9 * on));
        }
    }
}

/// A six-armed crystal of ice.
fn snowflake(g: &mut Shapes, cx: f32, cy: f32, r: f32, turn: f32, alpha: f32) {
    let ink = rgb(ICE, alpha);
    for i in 0..6 {
        let angle = turn + i as f32 * TAU / 6.0;
        let at = |out: f32, aside: f32| (cx + r * (out * angle.cos() - aside * angle.sin()), cy + r * (out * angle.sin() + aside * angle.cos()));
        let tip = at(1.0, 0.0);
        g.line(cx, cy, tip.0, tip.1, r * 0.13, ink);
        for side in [-1.0, 1.0] {
            let (from, to) = (at(0.55, 0.0), at(0.85, 0.28 * side));
            g.line(from.0, from.1, to.0, to.1, r * 0.1, ink);
        }
    }
}

/// Frost round the head of someone holding still on red.
fn frost(g: &mut Shapes, head: Spot, alpha: f32) {
    let u = g.unit();
    let (x, y, r) = head;
    g.arc(x, y, r * 1.12, 9.0 * u, 1.0, rgb(ICE, 0.5 * alpha));
    g.arc(x, y, r * 1.12, 3.0 * u, 1.0, rgb(0xFFFFFF, 0.8 * alpha));
    for (angle, out, size, turn) in [(-2.5f32, 1.42, 0.2, 0.1), (-0.6, 1.4, 0.24, 0.4), (0.35, 1.34, 0.14, 0.2), (2.75, 1.36, 0.15, 0.7)] {
        snowflake(g, x + out * r * angle.cos(), y + out * r * angle.sin(), size * r, turn, 0.95 * alpha);
    }
}

/// A heart cracked in two, its halves `apart` (0 to 1).
fn broken_heart(g: &mut Shapes, cx: f32, cy: f32, size: f32, apart: f32, alpha: f32) {
    let crack = [(0.05, -0.62), (-0.16, -0.26), (0.14, 0.02), (-0.1, 0.34), (0.02, 0.9)];
    for side in [-1.0, 1.0] {
        let (x, y) = (cx + side * apart * size * 0.34, cy + apart * size * 0.12);
        g.set_clip(0, x, y, side, 0.0);
        fruit::heart(g, x, y, size, rgb(0xFF3B57, alpha));
        g.clear_clip(0);
        for pair in crack.windows(2) {
            g.line(x + pair[0].0 * size, y + pair[0].1 * size, x + pair[1].0 * size, y + pair[1].1 * size, size * 0.12, rgb(0x2A0A10, alpha));
        }
    }
}

/// Everything drawn on one player in the camera picture.
fn player(g: &mut Shapes, game: &RedLight, seat: &Seat<Shaker>, t: &Tuning, now: f32) {
    let u = g.unit();
    let data = &seat.data;
    let Some(head) = data.head.filter(|_| seat.in_view()) else { return };
    let (x, y, r) = head;
    if data.out_at.is_some() {
        party::head_tag(g, head, &format!("{} OUT", seat.tag()), DIM, 0.8);
    } else if game.countdown > 0.0 {
        party::head_tag(g, head, &seat.tag(), seat.color(), 1.0);
        return;
    } else if data.slipped && game.light == Light::Red {
        party::head_tag(g, head, &format!("{} MOVED!", seat.tag()), CAUGHT, 1.0);
        g.arc(x, y, r * 1.14, 10.0 * u, 1.0, rgb(CAUGHT, 0.9));
    } else if game.light == Light::Red {
        // Frost once they are being watched, and before that a ring that
        // closes as their time to stop runs out.
        party::head_tag(g, head, &seat.tag(), seat.color(), 1.0);
        let moving = (Watch::strain(&data.mover, t.still) * 0.6).min(0.6).max(data.watch.sure(t.proof)).clamp(0.0, 1.0);
        let ink = |along: f32| if along < 0.45 { ICE } else { mix(0xFFD23A, CAUGHT, along * 2.0 - 1.0) };
        if game.watching() && data.settling <= 0.0 {
            frost(g, head, 1.0 - moving);
            meter(g, head, if moving < 0.45 { "FROZEN" } else { "HOLD STILL!" }, "", moving, ink);
        } else {
            let left = (1.0 - game.shown / game.watch_from.max(0.1)).clamp(0.0, 1.0);
            g.arc(x, y, r * 1.14, 9.0 * u, left, rgb(PAPER, 0.9));
            meter(g, head, "STOP!", "", 0.0, ink);
        }
    } else {
        party::head_tag(g, head, &seat.tag(), seat.color(), 1.0);
        if data.owing > 0.0 {
            meter(g, head, "NO POINTS FOR", &format!("{:.0} S", data.owing.ceil()), 0.0, |_| AMBER);
        } else {
            let share = data.meter(t);
            shake_lines(g, head, share, now);
            meter(g, head, "SHAKE", &format!("+{:.0}/S", data.rate(game.light, t)), share, heat);
        }
    }
    if data.shame > 0.0 {
        let gone = 1.0 - data.shame;
        broken_heart(g, x + r * 1.75, y - r * (0.2 + 0.9 * gone), r * 0.55, (gone * 2.5).min(1.0), (data.shame * 2.5).min(1.0));
    }
}

/// The big word at the top of the screen, and a line under it.
fn big_word(g: &mut Shapes, word: &str, line: &str, color: u32, line_color: u32) {
    let (w, u) = (g.w, g.unit());
    // It has to fit between the players' scores.
    let room = (590.0 * u).min(w - 2.0 * (ui::edge(g, 28.0) + 397.0 * u));
    let px = (10.4 * u).min(room / Shapes::title_width(1.0, word));
    ui::callout(g, w / 2.0, 162.0 * u - 4.2 * px, px, word, color, 1.0);
    if !line.is_empty() {
        ui::callout(g, w / 2.0, 206.0 * u, 3.3 * u, line, line_color, 1.0);
    }
}

/// What the big word says now.
fn draw_word(g: &mut Shapes, game: &RedLight, input: &Input) {
    if let Some((who, color, _)) = &game.called_out {
        big_word(g, who, "I SAW THAT!", *color, 0xFFB45C);
    } else if input.bodies.is_empty() {
        big_word(g, "WHERE ARE YOU?", "STAND BACK SO THE CAMERA SEES YOU", AMBER, PAPER);
    } else if game.countdown > 0.0 {
        big_word(g, "GET SET", "SHAKE WHEN THE LIGHT TURNS GREEN", PAPER, PAPER);
    } else {
        // What to do is spelled out for the first two lights of each colour.
        let early = game.reds < 2 || (game.reds == 2 && game.light == Light::Red);
        let line = |text: &'static str| if early { text } else { "" };
        match game.light {
            Light::Green => big_word(g, "SHAKE!", line("THE HARDER YOU SHAKE, THE FASTER YOU SCORE"), GREEN_LAMP, PAPER),
            Light::Amber => big_word(g, "GET READY", line("THE LIGHT IS ABOUT TO TURN RED"), AMBER_LAMP, PAPER),
            Light::Red => big_word(g, "FREEZE!", line("HOLD STILL UNTIL THE LIGHT IS GREEN"), 0xFF4A3A, PAPER),
        }
    }
}

/// A round, on top of the camera picture.
pub fn round(g: &mut Shapes, game: &RedLight, input: &Input) {
    let (w, h, u) = (g.w, g.h, g.unit());
    let now = (input.now % 3600.0) as f32;
    let t = tuning(game.level);
    let counting = game.countdown > 0.0;
    draw_town(g);

    // A new light flares, then settles. Amber blinks.
    let flare = (1.0 - game.shown * 2.5).clamp(0.0, 1.0);
    let blink = if game.light == Light::Amber { 0.6 + 0.4 * (game.shown * 15.0).cos() } else { 1.0 };
    if !counting {
        edge_glow(g, game.light.color(), blink * (0.55 + 0.45 * flare));
    }

    // The officer, who shows the light. Before the first one it is red.
    draw_street(g);
    let light = if counting { Light::Red } else { game.light };
    // With more than one playing, someone may be standing on that side: a
    // shorter officer nearer the edge does not hide their face.
    let (aside, tall) = if game.players.len() < 2 { (196.0, 590.0) } else { (112.0, 390.0) };
    officer(g, &CROSSING, w - aside * u, 0.895 * h, tall * u, light, blink * (0.8 + 0.6 * flare));
    draw_rain(g, now);

    // Someone in view who is not a player, ringed in grey.
    for body in &input.bodies {
        if !game.players.seats.iter().any(|seat| seat.id == Some(body.id)) {
            if let Some(head) = party::head_of(body) {
                g.arc(head.0, head.1, head.2, 4.0 * u, 1.0, rgb(DIM, 0.6));
            }
        }
    }
    for seat in &game.players.seats {
        player(g, game, seat, &t, now);
    }
    game.popups.draw(g);
    let shame = game.players.seats.iter().map(|seat| seat.data.shame).fold(0.0, f32::max);
    ui::hurt_flash(g, (shame * 2.0 - 0.8).clamp(0.0, 1.0));

    ui::timer_bar(g, t.seconds - game.clock, t.seconds);
    for (row, seat) in game.players.seats.iter().enumerate() {
        let player = &seat.data;
        let alpha = if seat.in_view() && player.out_at.is_none() { 1.0 } else { 0.45 };
        party::score_row(g, row, game.players.len(), &seat.tag(), seat.color(), player.score(), player.head.filter(|_| seat.in_view()), Some((player.hearts, t.hearts)), alpha);
    }
    if game.players.len() == 1 {
        let best = game.shell.scores.best().map_or("NO BEST YET".to_string(), |b| format!("BEST {b}"));
        g.text(ui::edge(g, 28.0) + 24.0 * u, 104.0 * u, 2.2 * u, &best, rgb(PAPER, 1.0));
    }

    if counting {
        ui::callout(g, w / 2.0, 270.0 * u, 20.0 * u, &format!("{}", game.countdown.ceil() as u32), PAPER, 1.0);
    }
    draw_word(g, game, input);
    ui::tracking_chip(g, input);
    ui::pause_chip(g);
}

/// The officer three times over, showing each light, with their feet on
/// `foot` and `tall` from cap to kerb.
fn three(g: &mut Shapes, art: &'static Art, cx: f32, foot: f32, tall: f32, apart: f32) {
    for (light, side) in [(Light::Amber, 0.0), (Light::Red, -1.0), (Light::Green, 1.0)] {
        officer(g, art, cx + side * apart - 0.08 * tall, foot, tall, light, 0.7);
    }
}

/// The picture over the name of the game.
pub fn draw_emblem(g: &mut Shapes, cx: f32, foot: f32, u: f32) {
    three(g, &CROSSING, cx, foot, 176.0 * u, 150.0 * u);
}

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    effects::card(g, &CARD, cx, cy, u);
    three(g, &CARD, cx, cy + 48.0 * u, 90.0 * u, 90.0 * u);
}

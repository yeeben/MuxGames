//! Everything Red Light Green Light draws during a round, and the picture on
//! its library card. The rules are in `lib.rs`; nothing here changes them.
//! Each thing on screen has a function of its own, and `round` puts them
//! together.

use std::f32::consts::{PI, TAU};

use arcade_sdk::fruit;
use arcade_sdk::party::{self, Seat, Spot};
use arcade_sdk::ui::{self, AMBER, DIM, MUTED, PANEL, PAPER};
use arcade_sdk::{Input, Shapes, rgb};

use crate::movement::Watch;
use crate::{Light, RedLight, Shaker, Tuning, tuning};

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

/// One lamp of a traffic light: a glass lens over a cluster of small bright
/// bulbs, under a hood. `lit` 0 is dark and 1 is full on.
fn lamp(g: &mut Shapes, cx: f32, cy: f32, r: f32, color: u32, lit: f32) {
    g.circle(cx, cy, r * 1.16, rgb(0x050608, 1.0));
    g.circle(cx, cy, r, rgb(mix(0x0B0D10, color, 0.16 + 0.62 * lit), 1.0));
    if lit > 0.0 {
        g.circle(cx, cy, r * 0.84, rgb(color, 0.6 * lit));
        g.circle(cx, cy, r * 0.6, rgb(mix(color, 0xFFFFFF, 0.3), 0.5 * lit));
    }
    // The bulbs, in rings from the middle out.
    let bulb = rgb(mix(mix(0x15181D, color, 0.34), mix(color, 0xFFFFFF, 0.72), lit), 0.55 + 0.4 * lit);
    g.circle(cx, cy, r * 0.075, bulb);
    for ring in 1..=4 {
        let count = ring * 6;
        for i in 0..count {
            let angle = (i as f32 + 0.5 * (ring % 2) as f32) / count as f32 * TAU;
            let out = ring as f32 * 0.215 * r;
            g.circle(cx + out * angle.cos(), cy + out * angle.sin(), r * 0.07, bulb);
        }
    }
    // The hood over the top half, its shade on the glass, and a glint.
    sweep(g, cx, cy, r * 0.93, 1.12 * PI, 1.88 * PI, r * 0.16, rgb(0x050608, 0.5));
    sweep(g, cx, cy, r * 1.12, 1.0 * PI, 2.0 * PI, r * 0.2, rgb(0x1C2026, 1.0));
    sweep(g, cx, cy, r * 1.2, 1.12 * PI, 1.88 * PI, r * 0.04, rgb(0x4B535E, 1.0));
    g.ellipse(cx - r * 0.36, cy - r * 0.42, r * 0.22, r * 0.09, -0.6, rgb(0xFFFFFF, 0.12 + 0.2 * lit));
}

/// A traffic light centred on (`cx`, `cy`) with lamps `r` across, standing
/// `upright` or lying along a beam. `lit` is how bright the red, amber and
/// green lamps are.
fn traffic_light(g: &mut Shapes, cx: f32, cy: f32, r: f32, upright: bool, lit: [f32; 3]) {
    let (long, short) = (r * 8.2, r * 3.0);
    let (bw, bh) = if upright { (short, long) } else { (long, short) };
    let places: [(f32, f32); 3] = std::array::from_fn(|i| {
        let along = (i as f32 - 1.0) * r * 2.6;
        if upright { (cx, cy + along) } else { (cx + along, cy) }
    });
    // A black plate with a yellow edge, as on a real one, and a box on it.
    let plate = |g: &mut Shapes, grow: f32, round: f32, color: u32| g.rrect(cx - bw / 2.0 - grow, cy - bh / 2.0 - grow, bw + 2.0 * grow, bh + 2.0 * grow, round, rgb(color, 1.0));
    plate(g, r * 0.16, r * 0.62, 0xD9A514);
    plate(g, r * 0.06, r * 0.54, 0x0A0B0D);
    plate(g, -r * 0.08, r * 0.44, 0x343A43);
    plate(g, -r * 0.14, r * 0.4, 0x1A1D22);
    for ((color, (x, y)), lit) in [RED_LAMP, AMBER_LAMP, GREEN_LAMP].into_iter().zip(places).zip(lit) {
        lamp(g, x, y, r, color, lit);
    }
    // The light spills out over the box.
    for ((color, (x, y)), lit) in [RED_LAMP, AMBER_LAMP, GREEN_LAMP].into_iter().zip(places).zip(lit) {
        for i in 0..18 {
            if lit > 0.0 {
                g.circle(x, y, r * (1.1 + 0.085 * i as f32), rgb(color, 0.026 * lit));
            }
        }
    }
}

/// The light's colour glowing in from the edges of the screen, so nobody
/// has to look up to know what it shows. `strength` is 0 to 1.
fn edge_glow(g: &mut Shapes, color: u32, strength: f32) {
    let (w, h, u) = (g.w, g.h, g.unit());
    let (bands, step) = (22, 4.5 * u);
    for i in 0..bands {
        let fade = 1.0 - i as f32 / bands as f32;
        let (near, ink) = (i as f32 * step, rgb(color, 0.75 * strength * fade * fade));
        g.rect(near, near, w - 2.0 * near, step, ink);
        g.rect(near, h - near - step, w - 2.0 * near, step, ink);
        g.rect(near, near + step, step, h - 2.0 * (near + step), ink);
        g.rect(w - near - step, near + step, step, h - 2.0 * (near + step), ink);
    }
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
    let (width, top) = (188.0 * u, y + r + 14.0 * u);
    let left = x - width / 2.0;
    g.rrect(left, top, width, 70.0 * u, 14.0 * u, rgb(PANEL, 0.78));
    g.text(left + 14.0 * u, top + 10.0 * u, 2.2 * u, word, rgb(PAPER, 0.95));
    g.text_right(left + width - 14.0 * u, top + 10.0 * u, 2.2 * u, figure, rgb(ink(share), 1.0));
    bars(g, left + 14.0 * u, top + 62.0 * u, width - 26.0 * u, 30.0 * u, share, ink);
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

/// The big word at the bottom of the screen, and a line under it.
fn big_word(g: &mut Shapes, word: &str, line: &str, color: u32) {
    let (w, h, u) = (g.w, g.h, g.unit());
    let (px, small) = (8.0 * u, 2.4 * u);
    let width = Shapes::text_width(px, word).max(Shapes::text_width(small, line)) + 64.0 * u;
    let tall = if line.is_empty() { 88.0 } else { 118.0 } * u;
    let top = h - 86.0 * u - tall;
    g.rrect(w / 2.0 - width / 2.0, top, width, tall, 22.0 * u, rgb(PANEL, 0.84));
    g.rrect(w / 2.0 - width / 2.0 + 24.0 * u, top + tall - 5.0 * u, width - 48.0 * u, 5.0 * u, 2.5 * u, rgb(color, 1.0));
    g.text_centered(w / 2.0, top + 17.0 * u, px, word, rgb(color, 1.0));
    g.text_centered(w / 2.0, top + 86.0 * u, small, line, rgb(MUTED, 1.0));
}

/// What the big word says now.
fn draw_word(g: &mut Shapes, game: &RedLight, input: &Input) {
    if let Some((who, color, _)) = &game.called_out {
        big_word(g, who, "", *color);
    } else if input.bodies.is_empty() {
        big_word(g, "WHERE ARE YOU?", "STAND BACK SO THE CAMERA SEES YOU", AMBER);
    } else if game.countdown > 0.0 {
        big_word(g, "GET SET", "SHAKE WHEN THE LIGHT TURNS GREEN", PAPER);
    } else {
        // What to do is spelled out for the first two lights of each colour.
        let early = game.reds < 2 || (game.reds == 2 && game.light == Light::Red);
        let line = |text: &'static str| if early { text } else { "" };
        match game.light {
            Light::Green => big_word(g, "SHAKE!", line("THE HARDER YOU SHAKE, THE FASTER YOU SCORE"), GREEN_LAMP),
            Light::Amber => big_word(g, "GET READY", line("THE LIGHT IS ABOUT TO TURN RED"), AMBER_LAMP),
            Light::Red => big_word(g, "FREEZE!", line("HOLD STILL UNTIL THE LIGHT IS GREEN"), 0xFF6257),
        }
    }
}

/// A round, on top of the camera picture.
pub fn round(g: &mut Shapes, game: &RedLight, input: &Input) {
    let (w, u) = (g.w, g.unit());
    let t = tuning(game.level);
    let counting = game.countdown > 0.0;

    // A new light flares, then settles. Amber blinks.
    let flare = (1.0 - game.shown * 2.5).clamp(0.0, 1.0);
    let blink = if game.light == Light::Amber { 0.6 + 0.4 * (game.shown * 15.0).cos() } else { 1.0 };
    if !counting {
        edge_glow(g, game.light.color(), blink * (0.55 + 0.45 * flare));
    }

    // Someone in view who is not a player, ringed in grey.
    for body in &input.bodies {
        if !game.players.seats.iter().any(|seat| seat.id == Some(body.id)) {
            if let Some(head) = party::head_of(body) {
                g.arc(head.0, head.1, head.2, 4.0 * u, 1.0, rgb(DIM, 0.6));
            }
        }
    }
    for seat in &game.players.seats {
        player(g, game, seat, &t, input.now as f32);
    }
    game.popups.draw(g);
    let shame = game.players.seats.iter().map(|seat| seat.data.shame).fold(0.0, f32::max);
    ui::hurt_flash(g, (shame * 2.0 - 0.8).clamp(0.0, 1.0));

    ui::timer_bar(g, t.seconds - game.clock, t.seconds);
    for side in [-1.0, 1.0] {
        g.rect(w / 2.0 + side * 84.0 * u - 4.0 * u, 108.0 * u, 8.0 * u, 26.0 * u, rgb(0x343A43, 1.0));
    }
    let lit = [Light::Red, Light::Amber, Light::Green].map(|light| if light == game.light { blink } else { 0.0 });
    traffic_light(g, w / 2.0, 182.0 * u, 34.0 * u, false, lit);
    for (row, seat) in game.players.seats.iter().enumerate() {
        let player = &seat.data;
        let alpha = if seat.in_view() && player.out_at.is_none() { 1.0 } else { 0.45 };
        party::score_row(g, row, game.players.len(), &seat.tag(), seat.color(), player.score(), player.head.filter(|_| seat.in_view()), Some((player.hearts, t.hearts)), alpha);
    }
    if game.players.len() == 1 {
        let best = game.shell.scores.best().map_or("NO BEST YET".to_string(), |b| format!("BEST {b}"));
        g.text(52.0 * u, 104.0 * u, 2.2 * u, &best, rgb(MUTED, 1.0));
    }

    if counting {
        g.circle(w / 2.0, 356.0 * u, 96.0 * u, rgb(PANEL, 0.88));
        g.text_centered(w / 2.0, 300.0 * u, 16.0 * u, &format!("{}", game.countdown.ceil() as u32), rgb(PAPER, 1.0));
    }
    draw_word(g, game, input);
    ui::tracking_chip(g, input);
    ui::chip(g, true, "ESC = PAUSE", None);
}

/// A person for the card: a head, a body and limbs, from places given in
/// head heights from the neck.
fn figure(g: &mut Shapes, x: f32, y: f32, s: f32, limbs: [[(f32, f32); 3]; 4], tilt: f32, color: u32) {
    let at = |(dx, dy): (f32, f32)| (x + dx * s, y + dy * s);
    let ink = rgb(color, 1.0);
    for limb in limbs {
        for pair in limb.windows(2) {
            let (a, b) = (at(pair[0]), at(pair[1]));
            g.circle(a.0, a.1, 0.17 * s, ink);
            g.line(a.0, a.1, b.0, b.1, 0.34 * s, ink);
        }
    }
    let (top, bottom) = (at((0.0, 0.3)), at((-tilt * 0.6, 1.5)));
    g.line(top.0, top.1, bottom.0, bottom.1, 0.86 * s, ink);
    g.circle(top.0, top.1, 0.43 * s, ink);
    let head = at((tilt, -0.72));
    g.circle(head.0, head.1, 0.52 * s, ink);
}

/// The picture on this game's library card: a traffic light, with someone
/// dancing on its green side and someone frozen stiff on its red one.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    let s = 21.0 * u;
    // The dancer, all elbows and knees.
    let (x, y) = (cx - 98.0 * u, cy - 14.0 * u);
    let dancer = [
        [(-0.3, 0.2), (-1.15, -0.1), (-1.2, -1.15)],
        [(0.3, 0.2), (1.1, 0.7), (1.75, 0.0)],
        [(-0.3, 1.5), (-0.95, 2.2), (-0.7, 3.1)],
        [(0.1, 1.5), (0.85, 2.1), (1.45, 2.95)],
    ];
    for i in 0..3 {
        let out = s * (2.15 + 0.42 * i as f32);
        for middle in [0.0, PI] {
            sweep(g, x, y + 0.6 * s, out, middle - 0.36, middle + 0.36, 3.4 * u, rgb(heat(0.2 + 0.4 * i as f32), 0.95 - 0.2 * i as f32));
        }
    }
    figure(g, x, y, s, dancer, 0.22, 0x35D689);
    // The other, mid-step and iced over.
    let (x, y) = (cx + 98.0 * u, cy - 14.0 * u);
    let frozen = [
        [(-0.3, 0.2), (-1.05, 0.75), (-1.2, -0.2)],
        [(0.3, 0.2), (1.05, 0.75), (1.2, -0.2)],
        [(-0.2, 1.5), (-0.35, 2.3), (-0.35, 3.1)],
        [(0.2, 1.5), (0.35, 2.3), (0.35, 3.1)],
    ];
    figure(g, x, y, s, frozen, 0.0, 0x8FD4F2);
    for (dx, dy, size, turn) in [(-1.9, -1.0, 0.42, 0.1), (1.95, -1.2, 0.52, 0.4), (2.0, 1.6, 0.36, 0.7), (-1.85, 1.8, 0.3, 0.3)] {
        snowflake(g, x + dx * s, y + dy * s, size * s, turn, 1.0);
    }
    traffic_light(g, cx, cy, 13.0 * u, true, [1.0, 0.0, 1.0]);
}

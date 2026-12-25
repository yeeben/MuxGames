//! What a round looks like: a record player as big as a stage. A toy dancer
//! in each of the poses to come rides the record round to the mark at the
//! front, one hop on every beat, and gets there as its pose lands. The
//! players are up on the big screen behind. `record.wgsl` has the stage,
//! which the host makes into a picture once.
//!
//! Every piece is a function of its own that draws from what it is handed
//! and keeps nothing, so any of them can be redrawn without touching the
//! game.

use std::f32::consts::{PI, TAU};

use arcade_sdk::art::{Art, Cell};
use arcade_sdk::effects;
use arcade_sdk::figure::{Cast, Figure};
use arcade_sdk::party::{self, Roster};
use arcade_sdk::poses::{Limbs, named};
use arcade_sdk::ui::{self, AMBER, CYAN, GREEN, Inset, PAPER};
use arcade_sdk::{Input, Rng, Shapes, mix, rgb, shade};

use crate::{IN_SIGHT, Player, Round};

const WGSL: &str = include_str!("record.wgsl");
static STAGE: Art = Art::scene("record", WGSL, (1600, 1000), &[Cell::picture(0, 0, 1600, 1000)]);
static CARD: Art = Art::scene("record card", WGSL, (760, 270), &[Cell::picture(0, 0, 760, 270)]);

/// Drawings are ahead of the sound by this many seconds, because it takes
/// that long for them to be on the screen.
pub const SCREEN_DELAY: f64 = 0.025;

/// The colours of the lights.
const HUES: [u32; 4] = [0xFF4FA3, CYAN, 0xFFC23A, 0x9A6CFF];
/// The colours of the toys, and of their hair. A pose keeps its own for the
/// whole dance.
const TOYS: [(u32, u32); 6] =
    [(0xFFC21E, 0xE8342E), (0xFF4A98, 0x6A3BE0), (0x33A9F5, 0xF2F2F2), (0x46C452, 0xFF7A2E), (0xFF8434, 0x1FA9A0), (0xA06AFF, 0xFFD23A)];

// Where things are in the scene. All of these have to agree with
// `record.wgsl`.
const EYE: [f32; 3] = [0.0, 2.25, 6.0];
/// The middle of the record, and how high its top is.
const SPIN: [f32; 3] = [0.0, 0.075, -0.75];
const RECORD: f32 = 2.95;
/// How far from the middle the dancers ride.
const ORBIT: f32 = 2.2;
/// From a toy's neck to its hips, and its stand.
const TOY: f32 = 0.46;
const STAND: f32 = 0.42;
/// From each dancer to the next, round the record.
const STEP: f32 = TAU / 5.0;

/// The big screen, as it is on the player's.
pub fn screen(w: f32, h: f32) -> Inset {
    Inset::new(w, h, 0.2729, 0.1042, 0.4541)
}

/// The scene's own camera: where a place in it is on the screen.
struct View {
    /// The height of what it looks at, and how much of the scene it sees.
    at: f32,
    wide: f32,
    middle: (f32, f32),
    half: (f32, f32),
}

impl View {
    fn stage(g: &Shapes) -> Self {
        Self { at: 1.32, wide: 0.42, middle: (g.w / 2.0, g.h / 2.0), half: (g.w / 3.2, g.h / 2.0) }
    }

    /// Across and down the screen, and how many pixels long 1 is there.
    fn see(&self, p: [f32; 3]) -> (f32, f32, f32) {
        let long = (self.at - EYE[1]).hypot(EYE[2]);
        let (down, ahead) = ((EYE[1] - self.at) / long, EYE[2] / long);
        let (x, y, z) = (p[0] - EYE[0], p[1] - EYE[1], EYE[2] - p[2]);
        let far = (z * ahead - y * down) * self.wide;
        (self.middle.0 + x / far * self.half.0, self.middle.1 - (y * ahead + z * down) / far * self.half.1, self.half.0.min(self.half.1) / far)
    }

    /// A place on the record, `round` radians to the right of the mark as
    /// seen from its middle.
    fn on_record(&self, round: f32, out: f32) -> (f32, f32, f32) {
        self.see([SPIN[0] + round.sin() * out, SPIN[1], SPIN[2] + round.cos() * out])
    }

    /// A flat circle lying on the record, `k` of the way round.
    fn ring(&self, g: &mut Shapes, middle: (f32, f32), inner: f32, outer: f32, k: f32, color: [f32; 4]) {
        let parts = (64.0 * k).ceil() as usize;
        let at = |i: usize, r: f32| {
            let a = (i as f32 / 64.0).min(k) * TAU;
            let (x, y, _) = self.see([middle.0 + a.sin() * r, SPIN[1], middle.1 + a.cos() * r]);
            (x, y)
        };
        for i in 0..parts {
            g.quad([at(i, outer), at(i, inner), at(i + 1, outer), at(i + 1, inner)], [color; 4]);
        }
    }
}

/// How a beat fades: 1 on the beat, down to 0 by the next.
fn pulse(beat: f64) -> f32 {
    (1.0 - beat.rem_euclid(1.0) as f32).powi(2)
}

/// The beat as the record keeps it: it rests for the first half of each one,
/// then moves on to the next. Also how far through that move it is.
fn hop(beat: f64) -> (f64, f32) {
    let k = ((beat.rem_euclid(1.0) - 0.5) / 0.5).clamp(0.0, 1.0);
    (beat.floor() + k * k * (3.0 - 2.0 * k), k as f32)
}

/// Which place in the dance is at the mark, on its way from one to the next.
fn turned(round: &Round, beat: f64) -> f32 {
    let slots = &round.plan.slots;
    let bar = round.song.beats.per_bar.max(1) as f64;
    let at = |i: usize| slots[i].beat as f64;
    let place = match slots.partition_point(|slot| slot.beat as f64 <= beat) {
        0 if slots.is_empty() => 0.0,
        0 => (beat - at(0)) / bar,
        i if i == slots.len() => (i - 1) as f64 + (beat - at(i - 1)) / bar,
        i => (i - 1) as f64 + (beat - at(i - 1)) / (at(i) - at(i - 1)),
    };
    place as f32
}

/// Everything in view during a round, from the back to the front.
pub fn draw(g: &mut Shapes, input: &Input, round: &Round, players: &Roster<Player>) {
    let beats = &round.song.beats;
    let beat = beats.beat_at(round.at + SCREEN_DELAY);
    let bar = (beat - beats.first as f64) / beats.per_bar as f64;
    // Nothing moves to the music in the last moments, as it fades away.
    let fading = ((round.plan.until - round.at) / round.plan.fade.max(0.1)).clamp(0.0, 1.0) as f32;
    let (steps, hopping) = hop(beat);
    let turn = turned(round, steps);

    let big = screen(g.w, g.h);
    big.draw(g);
    equaliser(g, &big, beat, fading);
    for seat in &players.seats {
        let body = input.bodies.iter().find(|body| Some(body.id) == seat.id);
        if let Some(body) = body.filter(|_| seat.data.glow > 0.0) {
            ui::draw_body(g, &big.body(body), PAPER, 0.7 * seat.data.glow);
        }
    }
    effects::backdrop(g, &STAGE);
    heads(g, &big, players);
    lights(g, bar, beat, (0.7 + 0.3 * round.cheer) * fading);

    let view = View::stage(g);
    label(g, &view, turn);
    let next = round.shown.get(round.next);
    let wait = round.time(round.next).map_or(f64::MAX, |time| beats.beat_at(time) - beat);
    mark(g, &view, if next.is_some() { wait } else { f64::MAX }, beats.per_bar, round.flash);
    let mut toys: Vec<Toy> = Vec::new();
    for (i, pose) in round.shown.iter().enumerate() {
        let slot = &round.plan.slots[i];
        // They pop up at the back, and are gone once they are round there again.
        let ahead = i as f32 - turn;
        let new = ((IN_SIGHT as f64 + 0.5 - (slot.beat as f64 - beat)) / 0.5) as f32;
        let grown = new.min((3.5 - ahead) / 0.4).min((ahead + 1.4) / 0.4).clamp(0.0, 1.0);
        if grown > 0.0 {
            let bright = if i == round.next { 1.0 } else { 0.62 };
            toys.push(Toy { round: ahead * STEP, grown, lift: if fading > 0.0 { hopping } else { 0.0 }, bright, kind: slot.step, limbs: pose.limbs() });
        }
    }
    draw_toys(g, &view, &mut toys);

    if let Some(pose) = next {
        plate(g, pose.name, wait, beats.per_bar);
    }
    song_panel(g, round);
    call(g, &big, round, beat);
    for (row, seat) in players.seats.iter().enumerate() {
        let alpha = if seat.in_view() { 1.0 } else { 0.45 };
        party::score_row(g, row, players.len(), &seat.tag(), seat.color(), seat.data.score(), seat.data.head, None, alpha);
    }
    if round.next == 0 && round.time(0).is_some_and(|time| round.at < time - 1.0) {
        welcome(g, &big, players);
    }
}

/// The stage with nobody on it.
pub fn draw_empty(g: &mut Shapes, turn: f32, now: f64) {
    screen(g.w, g.h).draw(g);
    effects::backdrop(g, &STAGE);
    let view = View::stage(g);
    label(g, &view, turn);
    lights(g, now / 3.0, now * 1.5, 0.7);
}

/// While the song is on its way: five toys going slowly round.
pub fn draw_waiting(g: &mut Shapes, input: &Input) {
    let (steps, lift) = hop(input.now * 1.5);
    // Kept small, so that it stays exact however long the app has been open.
    let turn = (steps / 8.0).rem_euclid(5.0) as f32;
    draw_empty(g, turn, input.now);
    let mut toys: Vec<Toy> = (0..5)
        .map(|i| Toy { round: (i as f32 - turn) * STEP, grown: 1.0, lift, bright: 0.8, kind: i, limbs: named(["DISCO", "LETTER Y", "MUSCLES", "STAR", "TREE"][i]).limbs() })
        .collect();
    let view = View::stage(g);
    draw_toys(g, &view, &mut toys);
    let u = g.unit();
    let (text, px) = ("PUTTING THE MUSIC ON", 5.0 * u);
    let width = Shapes::text_width(px, text) + 80.0 * u;
    ui::panel(g, g.w / 2.0 - width / 2.0, 270.0 * u, width, 88.0 * u, 26.0 * u, 0.92);
    g.text_centered(g.w / 2.0, 314.0 * u - 3.5 * px, px, text, rgb(PAPER, 1.0));
}

/// The song, as bars along the foot of the big screen.
fn equaliser(g: &mut Shapes, big: &Inset, beat: f64, strength: f32) {
    const BARS: usize = 24;
    let u = g.unit();
    let wide = big.w / BARS as f32;
    for i in 0..BARS {
        // Each bar has its own height on every beat, and falls until the next.
        let tall = effects::chance((beat.floor().rem_euclid(4096.0) as u32) * 31 + i as u32);
        let k = 0.12 + (0.2 + 0.68 * tall) * (0.25 + 0.75 * pulse(beat)) * strength;
        let color = mix(rgb(0xFF4FA8, 0.9), rgb(0x35C8F0, 0.9), i as f32 / (BARS - 1) as f32);
        g.rrect(big.x + i as f32 * wide + 2.5 * u, big.y + big.h - 44.0 * u * k, wide - 5.0 * u, 50.0 * u * k, 3.0 * u, color);
    }
}

/// Four beams from above that sweep across, there and back every four bars,
/// and the speakers, which thump on the beat.
fn lights(g: &mut Shapes, bar: f64, beat: f64, strength: f32) {
    let (w, h, u) = (g.w, g.h, g.unit());
    for (i, color) in HUES.into_iter().enumerate() {
        let from = w * [0.125, 0.326, 0.674, 0.875][i];
        let swing = ((bar / 4.0 + i as f64 * 0.31).rem_euclid(1.0) as f32 * TAU).sin();
        let to = w * [0.27, 0.42, 0.58, 0.73][i] + swing * w * 0.12;
        let (on, off) = (rgb(color, 0.17 * strength), rgb(color, 0.0));
        g.quad([(from - 9.0 * u, 0.0), (from + 9.0 * u, 0.0), (to - 120.0 * u, 0.84 * h), (to + 120.0 * u, 0.84 * h)], [on, on, off, off]);
        g.shine(from, 4.0 * u, 80.0 * u, 50.0 * u, rgb(color, 0.9 * strength));
    }
    let view = View::stage(g);
    let thump = pulse(beat) * strength;
    for (side, color) in [(-1.0, 0xFF4FA8), (1.0, 0x35C8F0)] {
        for (up, r) in [(0.7, 0.62), (2.3, 0.46)] {
            let (x, y, one) = view.see([side * 4.36, up, -3.24]);
            let r = r * one * (1.0 + 0.12 * thump);
            g.shine(x, y, 1.25 * r, 1.25 * r, rgb(color, 0.5 * thump));
        }
    }
}

/// The darker stripes of the label, which turn with the dancers.
fn label(g: &mut Shapes, view: &View, turn: f32) {
    const STRIPES: usize = 12;
    let color = rgb(0xF2661E, 0.85);
    for i in 0..STRIPES {
        // In three parts each, to follow the curve.
        for part in 0..3 {
            let a = (i as f32 + part as f32 / 6.0) / STRIPES as f32 * TAU - turn * STEP;
            let b = a + TAU / (6 * STRIPES) as f32;
            let at = |round: f32, out: f32| {
                let (x, y, _) = view.on_record(round, out);
                (x, y)
            };
            g.quad([at(a, 0.93), at(a, 0.63), at(b, 0.93), at(b, 0.63)], [color; 4]);
        }
    }
}

/// The mark at the front of the record: a ring of light that fills through
/// the last bar, and bursts as a pose lands. `wait` is how many beats are
/// left, and `flash` is 1 as it lands and fades to 0.
fn mark(g: &mut Shapes, view: &View, wait: f64, per_bar: usize, flash: f32) {
    let middle = (SPIN[0], SPIN[2] + ORBIT);
    let (x, y, one) = view.on_record(0.0, ORBIT);
    let near = (1.0 - wait as f32 / per_bar as f32).clamp(0.0, 1.0);
    let lit = near.max(flash);
    g.shine(x, y, 1.05 * one, 0.36 * one, rgb(0xFFD67A, 0.18 + 0.5 * lit));
    view.ring(g, middle, 0.47, 0.56, 1.0, rgb(0x6A4A86, 0.9));
    if flash > 0.0 {
        let out = 1.0 - flash;
        view.ring(g, middle, 0.47, 0.57, 1.0, rgb(0xFFF6D0, 1.0));
        view.ring(g, middle, 0.56 + 0.5 * out, 0.6 + 0.56 * out, 1.0, rgb(0xFFE9A0, 0.8 * flash));
        g.shine(x, y - 0.3 * one, 1.6 * one, 0.9 * one, rgb(0xFFE08A, 0.5 * flash));
    } else if near > 0.0 {
        view.ring(g, middle, 0.46, 0.57, near, rgb(0xFFE28A, 1.0));
    }
}

/// A toy dancer on the record.
struct Toy {
    /// How far round it is from the mark, in radians, to the right.
    round: f32,
    /// How much of it has come out of the record, from 0 to 1.
    grown: f32,
    /// How far through a hop it is, from 0 to 1.
    lift: f32,
    bright: f32,
    kind: usize,
    limbs: Limbs,
}

impl Toy {
    fn figure(&self, x: f32, floor: f32, size: f32) -> Figure {
        let (coat, hair) = TOYS[self.kind % TOYS.len()];
        let mut figure = Figure::standing(Cast::Vinyl { coat, hair, shades: self.kind % 2 == 0 }, x, floor, size, self.limbs);
        let k = self.bright;
        figure.light = [1.06 * k, 1.0 * k, 1.04 * k, 0.32];
        figure
    }
}

/// Every toy on its stand, the farthest first, with its reflection.
fn draw_toys(g: &mut Shapes, view: &View, toys: &mut [Toy]) {
    toys.sort_by(|a, b| a.round.cos().total_cmp(&b.round.cos()));
    for toy in toys.iter() {
        let (x, floor, one) = view.on_record(toy.round, ORBIT);
        let size = TOY * one * toy.grown;
        let (across, near) = (SPIN[0] + toy.round.sin() * ORBIT, SPIN[2] + toy.round.cos() * ORBIT);
        // The record ends in front of it, and so does its reflection.
        let edge = view.see([across, SPIN[1], SPIN[2] + (RECORD * RECORD - across * across).max(0.0).sqrt()]).1;
        let mut mirrored = toy.figure(x, floor, size);
        mirrored.alpha = 0.22;
        g.set_clip(0, x, edge, 0.0, -1.0);
        mirrored.draw_reflection(g, floor);
        g.clear_clip(0);

        let r = STAND * toy.grown;
        let (back, front) = (view.see([across, SPIN[1], near - r]).1, view.see([across, SPIN[1], near + r]).1);
        let (cy, rx, ry) = ((back + front) / 2.0, r * one, (front - back) / 2.0);
        let white = mix(rgb(0x6E5A86, 1.0), rgb(0xF6F2EA, 1.0), toy.bright);
        g.fade_ellipse(x, cy, rx, ry, 0.0, shade(white, 0.6), shade(white, 0.45));
        g.fade_ellipse(x, cy - 0.035 * one, rx, ry, 0.0, white, shade(white, 0.82));
        let up = 0.035 + 0.1 * (toy.lift * PI).sin();
        g.glow(x, floor - 0.035 * one, 0.8 * rx, 0.8 * ry, rgb(0x120A1E, 0.55));
        toy.figure(x, floor - up * one, size).draw(g);
    }
}

/// The name of the coming pose, along the front, and beside it three, two,
/// one on the beats before it lands.
fn plate(g: &mut Shapes, name: &str, wait: f64, per_bar: usize) {
    let u = g.unit();
    let px = 4.4 * u;
    let (width, y) = (Shapes::text_width(px, name) + 56.0 * u, 818.0 * u);
    let x = g.w / 2.0 - width / 2.0;
    ui::panel(g, x, y, width, 56.0 * u, 28.0 * u, 0.94);
    g.text_centered(g.w / 2.0, y + 28.0 * u - 3.5 * px, px, name, rgb(0xFFE9B8, 1.0));
    let left = wait.ceil();
    if wait <= 0.0 || left > 3.min(per_bar) as f64 {
        return;
    }
    // It jumps up on the beat.
    let fresh = (wait - (left - 1.0)).clamp(0.0, 1.0) as f32;
    let (cx, cy, r) = (x - 52.0 * u, y + 22.0 * u, (38.0 + 10.0 * fresh * fresh) * u);
    let color = [0xFF5A4E, 0xFF9A2E, 0xB07AFF][left as usize - 1];
    g.shine(cx, cy, 2.0 * r, 2.0 * r, rgb(color, 0.5 * fresh));
    g.ball(cx, cy, r, r, 0.0, rgb(color, 1.0), 0.7);
    let px = 0.19 * r;
    ui::figures(g, cx - Shapes::title_width(px, &left.to_string()) / 2.0, cy - 3.5 * px, px, &left.to_string(), rgb(PAPER, 1.0));
}

/// How far through the dance the song is, with a dot for every pose, and what
/// this part of it is called.
fn song_panel(g: &mut Shapes, round: &Round) {
    let (w, u) = (g.w, g.unit());
    let (from, until) = (round.plan.from, round.plan.until);
    let share = |time: f64| ((time - from) / (until - from).max(1.0)).clamp(0.0, 1.0) as f32;
    let (x, y, wide) = (w / 2.0 - 250.0 * u, 26.0 * u, 500.0 * u);
    ui::panel(g, x - 20.0 * u, 10.0 * u, wide + 40.0 * u, 68.0 * u, 18.0 * u, 0.9);
    ui::meter(g, x, y, wide, 12.0 * u, share(round.at), 0xFF6FB5);
    for (i, slot) in round.plan.slots.iter().enumerate() {
        let color = if i < round.next { rgb(0xFFFFFF, 0.95) } else { rgb(AMBER, 0.9) };
        g.circle(x + wide * share(round.song.beats.beats[slot.beat]), y + 6.0 * u, 3.6 * u, color);
    }
    if let Some(slot) = round.plan.slots.get(round.next) {
        g.text(x, 48.0 * u, 2.8 * u, round.plan.calls[slot.phrase].words(), rgb(AMBER, 1.0));
    }
    let left = (until - round.at).max(0.0).ceil() as u32;
    g.text_right(x + wide, 48.0 * u, 2.8 * u, &format!("{}:{:02}", left / 60, left % 60), rgb(PAPER, 1.0));
}

/// What the next part of the dance is, across the top of the big screen,
/// until its first pose lands.
fn call(g: &mut Shapes, big: &Inset, round: &Round, beat: f64) {
    let u = g.unit();
    let Some(slot) = round.plan.slots.get(round.next) else { return };
    let first = round.plan.slots.iter().find(|other| other.phrase == slot.phrase).map_or(0, |slot| slot.beat);
    let wait = first as f64 - beat;
    if wait > 0.0 && wait < 4.0 && slot.phrase > 0 {
        let words = round.plan.calls[slot.phrase].words();
        let grow = ((4.0 - wait) as f32 * 3.0).clamp(0.0, 1.0);
        let px = (8.0 * u).min(0.88 * big.w / Shapes::title_width(1.0, words)) * (0.6 + 0.4 * grow);
        ui::callout(g, big.middle(), big.y + 50.0 * u - 3.5 * px, px, words, 0xFFB84A, grow);
    }
}

/// Before the first pose: what to do, and who is in.
fn welcome(g: &mut Shapes, big: &Inset, players: &Roster<Player>) {
    let u = g.unit();
    let (text, color) = match players.len() {
        0 => ("STAND BACK SO THE CAMERA CAN SEE YOU".to_string(), AMBER),
        1 => ("MAKE EACH POSE AS IT LANDS ON THE RING".to_string(), PAPER),
        n => (format!("{n} DANCERS! MAKE EACH POSE AS IT LANDS"), PAPER),
    };
    let px = (big.w - 60.0 * u) / Shapes::text_width(1.0, &text);
    let y = big.y + big.h - 66.0 * u;
    ui::panel(g, big.x + 8.0 * u, y, big.w - 16.0 * u, 54.0 * u, 20.0 * u, 0.92);
    g.text_centered(big.middle(), y + 27.0 * u - 3.5 * px, px, &text, rgb(color, 1.0));
}

/// On the big screen, a ring round each player's head, green while they are
/// in the coming pose, and how many they have hit in a row.
fn heads(g: &mut Shapes, big: &Inset, players: &Roster<Player>) {
    let u = g.unit();
    for seat in &players.seats {
        let Some(head) = seat.data.head.map(|head| big.spot(head)) else { continue };
        let ring = seat.data.in_pose;
        if players.len() > 1 {
            party::head_tag(g, head, &seat.tag(), seat.color(), 1.0);
        }
        if ring > 0.05 {
            g.arc(head.0, head.1, head.2 + 7.0 * u, 6.0 * u, 1.0, rgb(GREEN, ring));
        }
        if seat.data.streak >= 3 {
            let text = format!("{} IN A ROW", seat.data.streak);
            let px = if players.len() > 2 { 1.9 } else { 2.3 } * u;
            let (width, y) = (Shapes::text_width(px, &text) + 20.0 * u, head.1 + head.2 + 12.0 * u);
            ui::panel(g, head.0 - width / 2.0, y, width, 28.0 * u, 14.0 * u, 0.85);
            g.text_centered(head.0, y + 14.0 * u - 3.5 * px, px, &text, rgb(AMBER, 1.0));
        }
    }
}

struct Spark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    color: u32,
    age: f32,
}

/// Scraps of coloured light that fly from a dancer who hits a pose.
pub struct Sparks {
    rng: Rng,
    list: Vec<Spark>,
}

const SPARK_SECONDS: f32 = 0.8;

impl Sparks {
    pub fn new(seed: u64) -> Self {
        Self { rng: Rng::new(seed), list: Vec::new() }
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }

    pub fn burst(&mut self, x: f32, y: f32, count: usize, color: u32, h: f32) {
        let u = h / 900.0;
        for i in 0..count {
            let angle = self.rng.range(0.0, std::f32::consts::TAU);
            let speed = self.rng.range(160.0, 420.0) * u;
            let color = if i % 3 == 0 { HUES[self.rng.below(HUES.len())] } else { color };
            self.list.push(Spark { x, y, vx: angle.cos() * speed, vy: angle.sin() * speed - 160.0 * u, color, age: 0.0 });
        }
    }

    pub fn update(&mut self, dt: f32, h: f32) {
        for spark in &mut self.list {
            spark.age += dt;
            spark.vy += 700.0 * h / 900.0 * dt;
            spark.x += spark.vx * dt;
            spark.y += spark.vy * dt;
        }
        self.list.retain(|spark| spark.age < SPARK_SECONDS);
    }

    pub fn draw(&self, g: &mut Shapes) {
        let u = g.unit();
        for spark in &self.list {
            let left = 1.0 - spark.age / SPARK_SECONDS;
            g.bar(spark.x, spark.y, 9.0 * u * left, 3.5 * u, spark.age * 9.0, rgb(spark.color, left.min(0.5) * 2.0));
        }
    }
}

/// Three small toys in a row, their feet at `floor`, who hop in turn.
pub fn draw_trio(g: &mut Shapes, cx: f32, floor: f32, step: f32, size: f32, now: f64) {
    for (i, name) in ["DISCO", "LETTER Y", "MUSCLES"].into_iter().enumerate() {
        let x = cx + (i as f32 - 1.0) * step;
        let (_, lift) = hop(now * 1.5 + i as f64 / 3.0);
        g.glow(x, floor, 0.9 * size, 0.18 * size, rgb(0x000000, 0.7));
        let toy = Toy { round: 0.0, grown: 1.0, lift, bright: 1.0, kind: i, limbs: named(name).limbs() };
        toy.figure(x, floor - 0.25 * size * (lift * PI).sin(), size).draw(g);
    }
}

/// The game's picture on its card in the library: the record, with three
/// dancers on it.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    effects::card(g, &CARD, cx, cy, u);
    let view = View { at: 0.62, wide: 0.25, middle: (cx, cy - 4.0 * u), half: (67.5 * u, 67.5 * u) };
    label(g, &view, 0.2);
    let mut toys: Vec<Toy> = [(-1.0, "MUSCLES", 1), (0.0, "DISCO", 0), (1.0, "LETTER Y", 2)]
        .map(|(round, name, kind)| Toy { round, grown: 1.0, lift: 0.0, bright: 1.0, kind, limbs: named(name).limbs() })
        .into();
    draw_toys(g, &view, &mut toys);
}

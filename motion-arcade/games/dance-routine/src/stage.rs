//! What a round looks like: a dance floor and spotlights that move with the
//! beat, over the camera picture, and a board of lights along which the poses
//! hop, a light on every beat, to the mark where they land.
//!
//! Every piece is a function of its own that draws from what it is handed
//! and keeps nothing, so any of them can be redrawn without touching the
//! game.

use arcade_sdk::party::{self, Roster};
use arcade_sdk::poses::{Pose, draw_figure, named};
use arcade_sdk::ui::{self, AMBER, CYAN, GREEN, MUTED, PANEL, PAPER};
use arcade_sdk::{Input, Rng, Shapes, rgb};

use crate::{LIGHTS, Player, Round};

/// Drawings are ahead of the sound by this many seconds, because it takes
/// that long for them to be on the screen.
pub const SCREEN_DELAY: f64 = 0.025;

const PINK: u32 = 0xFF4FA3;
const VIOLET: u32 = 0x8A5BFF;
/// The colours of the floor and the lights.
const HUES: [u32; 4] = [PINK, VIOLET, CYAN, AMBER];

/// The board's size, in design units. It fits between the players' scores,
/// and the mark is in the middle of it.
const BOARD: (f32, f32) = (824.0, 262.0);
/// The neck and the size of the figure on the mark.
const FIGURE: (f32, f32) = (92.0, 58.0);
/// The lights the poses hop along are this far down.
const TRACK: f32 = 224.0;

/// How a beat fades: 1 on the beat, down to 0 by the next.
fn pulse(beat: f64) -> f32 {
    (1.0 - beat.rem_euclid(1.0) as f32).powi(2)
}

/// Everything in view during a round, from the back to the front.
pub fn draw(g: &mut Shapes, input: &Input, round: &Round, players: &Roster<Player>) {
    let beats = &round.song.beats;
    let beat = beats.beat_at(round.at + SCREEN_DELAY);
    let bar = (beat - beats.first as f64) / beats.per_bar as f64;
    // Nothing moves to the music in the last moments, as it fades away.
    let fading = ((round.plan.until - round.at) / round.plan.fade.max(0.1)).clamp(0.0, 1.0) as f32;
    spotlights(g, bar, (0.55 + 0.45 * round.cheer) * fading);
    let spots: Vec<(f32, u32, f32)> = players.seats.iter().filter(|seat| seat.in_view()).map(|seat| (seat.x, seat.color(), seat.data.glow)).collect();
    floor(g, beat, fading, &spots);
    for seat in &players.seats {
        let body = input.bodies.iter().find(|body| Some(body.id) == seat.id);
        if let Some(body) = body.filter(|_| seat.data.glow > 0.0) {
            ui::draw_body(g, body, PAPER, 0.7 * seat.data.glow);
        }
    }
    dancers(g, players);
    song_line(g, round);

    board(g, beat, fading);
    let landed = round.flash > 0.0;
    if let Some(pose) = round.shown.get(round.next) {
        let wait = round.time(round.next).map_or(0.0, |time| beats.beat_at(time) - beat);
        mark(g, pose, wait, beats.per_bar, if landed { round.flash } else { 0.0 });
        count(g, wait, beats.per_bar);
    }
    for (slot, pose) in round.shown.iter().enumerate().skip(round.next) {
        let wait = round.plan.slots[slot].beat as f64 - beat;
        if wait > 0.0 {
            traveller(g, pose, wait);
        }
    }
    call(g, round, beat);
    scores(g, players);
    if round.next == 0 && round.time(0).is_some_and(|time| round.at < time - 1.0) {
        welcome(g, players);
    }
}

/// While the song is on its way.
pub fn draw_waiting(g: &mut Shapes, input: &Input) {
    let u = g.unit();
    g.rect(0.0, 0.0, g.w, g.h, rgb(0x080A0E, 0.5));
    string_of_lights(g, 30.0 * u, input.now);
    g.text_centered(g.w / 2.0, 400.0 * u, 6.0 * u, "PUTTING THE MUSIC ON", rgb(PAPER, 1.0));
}

/// A row of small coloured lights that light up in turn.
pub fn string_of_lights(g: &mut Shapes, y: f32, now: f64) {
    let u = g.unit();
    let step = 40.0 * u;
    let count = (g.w / step) as usize + 2;
    let turn = (now * 2.0) as usize;
    for i in 0..count {
        let lit = (i + turn) % 3 == 0;
        let color = HUES[i % HUES.len()];
        let sag = ((i as f32 * 0.7).sin() + 1.0) * 5.0 * u;
        g.circle(i as f32 * step, y + sag, 5.0 * u, rgb(color, if lit { 1.0 } else { 0.35 }));
        if lit {
            g.circle(i as f32 * step, y + sag, 11.0 * u, rgb(color, 0.2));
        }
    }
}

/// Four beams from above that sweep across, there and back every four bars.
fn spotlights(g: &mut Shapes, bar: f64, strength: f32) {
    let (w, h, u) = (g.w, g.h, g.unit());
    for (i, color) in HUES.into_iter().enumerate() {
        let from = (w * (0.14 + 0.24 * i as f32), -30.0 * u);
        let swing = ((bar / 4.0 + i as f64 * 0.31) * std::f64::consts::TAU).sin() as f32;
        let to = (w * (0.2 + 0.2 * i as f32) + swing * w * 0.22, h * 0.86);
        // Three beams in one, so that the edges are soft.
        for (wide, alpha) in [(130.0, 0.03), (90.0, 0.035), (50.0, 0.04)] {
            beam(g, from, to, wide * u, rgb(color, alpha * strength));
            g.ellipse(to.0, to.1, wide * u, wide * 0.2 * u, 0.0, rgb(color, alpha * 2.5 * strength));
        }
    }
}

/// Light from a point, `wide` to either side of where it falls.
fn beam(g: &mut Shapes, from: (f32, f32), to: (f32, f32), wide: f32, color: [f32; 4]) {
    for (slot, edge, side) in [(0, to.0 - wide, 1.0), (1, to.0 + wide, -1.0)] {
        let (dx, dy) = (edge - from.0, to.1 - from.1);
        let long = dx.hypot(dy).max(1.0);
        g.set_clip(slot, from.0, from.1, side * dy / long, -side * dx / long);
    }
    let left = from.0.min(to.0 - wide);
    let right = from.0.max(to.0 + wide);
    g.rect(left, from.1, right - left, to.1 - from.1, color);
    g.clear_clip(0);
    g.clear_clip(1);
}

/// A floor of coloured tiles seen from the front. A different set lights up
/// on each beat, and the tiles under a dancer light in their colour.
fn floor(g: &mut Shapes, beat: f64, strength: f32, dancers: &[(f32, u32, f32)]) {
    const COLUMNS: i32 = 12;
    let (w, h) = (g.w, g.h);
    // The rows meet the eye at a point above the floor.
    let eye = h * 0.52;
    let rows = [0.835, 0.878, 0.931, 1.0].map(|y: f32| y * h);
    let wide = w * 1.7 / COLUMNS as f32;
    let across = |line: i32, y: f32| w / 2.0 + (line - COLUMNS / 2) as f32 * wide * (y - eye) / (h - eye);
    let step = beat.floor() as i64;
    let glow = pulse(beat);
    for (row, y) in rows.windows(2).enumerate() {
        let (top, bottom) = (y[0], y[1]);
        for column in 0..COLUMNS {
            let edge = |line: i32| ((across(line, top), top), (across(line, bottom), bottom));
            let (left, right) = (edge(column), edge(column + 1));
            if right.0.0.max(right.1.0) < 0.0 || left.0.0.min(left.1.0) > w {
                continue;
            }
            let turn = (column as i64 + 2 * row as i64 + step).rem_euclid(4);
            let mut color = HUES[(column as usize + row) % HUES.len()];
            let mut alpha = 0.12 + if turn == 0 { 0.42 * glow * strength } else { 0.0 };
            let middle = (left.0.0 + left.1.0 + right.0.0 + right.1.0) / 4.0;
            let half = (right.1.0 - left.1.0) * 0.75;
            for &(x, theirs, just_hit) in dancers {
                if row > 0 && (x - middle).abs() < half {
                    (color, alpha) = (theirs, 0.3 + 0.25 * glow * strength + 0.4 * just_hit);
                }
            }
            tile(g, left, right, rgb(color, alpha));
        }
    }
}

type Edge = ((f32, f32), (f32, f32));

/// A four-sided tile with a level top and bottom, a little in from its edges.
fn tile(g: &mut Shapes, left: Edge, right: Edge, color: [f32; 4]) {
    let gap = 2.0 * g.unit();
    for (slot, (top, bottom), side) in [(0, left, 1.0), (1, right, -1.0)] {
        let (dx, dy) = (bottom.0 - top.0, bottom.1 - top.1);
        let long = dx.hypot(dy).max(1.0);
        g.set_clip(slot, top.0 + side * gap, top.1, side * dy / long, -side * dx / long);
    }
    let (x0, x1) = (left.0.0.min(left.1.0), right.0.0.max(right.1.0));
    g.rect(x0, left.0.1 + gap, x1 - x0, left.1.1 - left.0.1 - 2.0 * gap, color);
    g.clear_clip(0);
    g.clear_clip(1);
}

/// The dark board across the top, with lights that chase round its edge.
fn board(g: &mut Shapes, beat: f64, strength: f32) {
    let u = g.unit();
    let (wide, tall) = (BOARD.0 * u, BOARD.1 * u);
    let x = g.w / 2.0 - wide / 2.0;
    g.rrect(x, 10.0 * u, wide, tall, 30.0 * u, rgb(PANEL, 0.78));
    let step = beat.floor() as i64;
    let glow = 0.4 + 0.6 * pulse(beat) * strength;
    const ALONG: i64 = 24;
    for i in 0..ALONG {
        let cx = x + wide * (i as f32 + 0.5) / ALONG as f32;
        for (y, at) in [(10.0, i), (10.0 + BOARD.1, 2 * ALONG - i)] {
            let lit = (at - step).rem_euclid(3) == 0;
            let color = if lit { rgb(0xFFE2A0, glow) } else { rgb(0x6B5A3A, 0.8) };
            g.circle(cx, y * u, if lit { 5.5 } else { 4.0 } * u, color);
        }
    }
}

/// The mark, with the pose that lands on it next. `wait` is how many beats
/// are left, and `flash` is 1 as it lands and fades to 0.
fn mark(g: &mut Shapes, pose: &Pose, wait: f64, per_bar: usize, flash: f32) {
    let u = g.unit();
    let cx = g.w / 2.0;
    let cy = 128.0 * u;
    let near = (1.0 - wait as f32 / per_bar as f32).clamp(0.0, 1.0);
    // Rays shoot out as it lands.
    if flash > 0.0 {
        let out = 1.0 - flash;
        for i in 0..14 {
            let angle = i as f32 / 14.0 * std::f32::consts::TAU + 0.2;
            let (from, to) = ((92.0 + 60.0 * out) * u, (112.0 + 95.0 * out) * u);
            g.line(cx + angle.cos() * from, cy + angle.sin() * from, cx + angle.cos() * to, cy + angle.sin() * to, 6.0 * u * flash, rgb(AMBER, flash));
        }
    }
    g.circle(cx, cy, 106.0 * u, rgb(0x231A3B, 1.0));
    g.circle(cx, cy, 106.0 * u, rgb(VIOLET, 0.12 + 0.2 * near));
    g.circle(cx, cy, 106.0 * u, rgb(AMBER, 0.55 * flash));
    g.arc(cx, cy, 106.0 * u, 5.0 * u, 1.0, rgb(0x5B4A86, 1.0));
    if near > 0.0 && flash == 0.0 {
        g.arc(cx, cy, 106.0 * u, 7.0 * u, near, rgb(AMBER, 1.0));
    }
    let color = if flash > 0.0 { rgb(0xFFFFFF, 1.0) } else { rgb(if near > 0.0 { 0xF3EDFF } else { 0xC3B4E8 }, 1.0) };
    draw_figure(g, cx, FIGURE.0 * u, FIGURE.1 * u, pose, color, 10.0 * u);
    let px = 2.6 * u;
    let width = Shapes::text_width(px, pose.name) + 28.0 * u;
    g.rrect(cx - width / 2.0, 240.0 * u, width, 36.0 * u, 18.0 * u, rgb(0x231A3B, 1.0));
    g.text_centered(cx, 249.0 * u, px, pose.name, rgb(PAPER, 1.0));
}

/// Three, two, one, on the beats before a pose lands.
fn count(g: &mut Shapes, wait: f64, per_bar: usize) {
    let u = g.unit();
    let left = wait.ceil() as i64;
    if !(1..=3.min(per_bar as i64)).contains(&left) || wait <= 0.0 {
        return;
    }
    // It jumps up on the beat.
    let fresh = (wait - (left - 1) as f64).clamp(0.0, 1.0) as f32;
    let px = (13.0 + 5.0 * fresh * fresh) * u;
    let color = [AMBER, 0xFFD27A, PAPER][left as usize - 1];
    g.text_centered(g.w / 2.0 - 190.0 * u, 150.0 * u - 3.5 * px, px, &left.to_string(), rgb(color, 0.5 + 0.5 * fresh));
}

/// Where a pose this many beats away stands, to the right of the mark, and
/// how big it is.
fn on_track(beats: f32) -> (f32, f32) {
    let far = (beats - 1.0).max(0.0);
    (164.0 + far * 30.0, 32.0 - far * 2.0)
}

/// A pose on its way. It hops from light to light, landing on each one with
/// the beat.
fn traveller(g: &mut Shapes, pose: &Pose, wait: f64) {
    let u = g.unit();
    if wait > LIGHTS as f64 + 0.5 {
        return;
    }
    let to = (wait.ceil() - 1.0) as f32;
    let through = 1.0 - (wait as f32 - to);
    // It rests on a light for half the beat, then hops.
    let hop = ((through - 0.5) / 0.5).clamp(0.0, 1.0);
    let spot = |beats: f32| if beats < 0.5 { (0.0, FIGURE.1) } else { on_track(beats) };
    let ((x0, s0), (x1, s1)) = (spot(to + 1.0), spot(to));
    let (x, size) = (x0 + (x1 - x0) * hop, s0 + (s1 - s0) * hop);
    let cx = g.w / 2.0 + x * u;
    let lift = (hop * std::f32::consts::PI).sin() * 22.0;
    let feet = TRACK - lift + if to == 0.0 { -14.0 * hop } else { 0.0 };
    let alpha = ((LIGHTS as f64 + 0.5 - wait) as f32).clamp(0.0, 1.0);
    if hop < 0.05 {
        g.ellipse(cx, (TRACK + 8.0) * u, 20.0 * u, 6.0 * u, 0.0, rgb(AMBER, 0.5 * alpha));
    }
    draw_figure(g, cx, (feet - 2.0 * size) * u, size * u, pose, rgb(if to < 3.0 { AMBER } else { 0xC9B6FF }, alpha), (size * 0.17).max(3.5) * u);
}

/// What the phrase is: large and low down, clear of everyone's faces, as it
/// begins, and small on the board for as long as it lasts.
fn call(g: &mut Shapes, round: &Round, beat: f64) {
    let u = g.unit();
    let Some(slot) = round.plan.slots.get(round.next) else { return };
    let words = round.plan.calls[slot.phrase].words();
    let left = g.w / 2.0 - (BOARD.0 / 2.0 - 24.0) * u;
    let px = (3.2 * u).min(260.0 * u / Shapes::text_width(1.0, words));
    g.text(left, 32.0 * u, px, words, rgb(AMBER, 1.0));
    // Until its first pose lands.
    let first = round.plan.slots.iter().find(|other| other.phrase == slot.phrase).map_or(0, |slot| slot.beat);
    let wait = first as f64 - beat;
    if wait > 0.0 && wait < 4.0 && slot.phrase > 0 {
        let grow = ((4.0 - wait) as f32 * 3.0).clamp(0.0, 1.0);
        let px = 9.0 * u * (0.6 + 0.4 * grow);
        let width = Shapes::text_width(px, words) + 60.0 * u;
        g.rrect(g.w / 2.0 - width / 2.0, 640.0 * u, width, 100.0 * u, 26.0 * u, rgb(PINK, 0.85 * grow));
        g.text_centered(g.w / 2.0, 690.0 * u - 3.5 * px, px, words, rgb(PAPER, grow));
    }
}

/// Before the first pose: what to do, and who is in.
fn welcome(g: &mut Shapes, players: &Roster<Player>) {
    let u = g.unit();
    let (text, color) = match players.len() {
        0 => ("STAND BACK SO THE CAMERA CAN SEE YOU".to_string(), AMBER),
        1 => ("MAKE EACH POSE AS IT LANDS ON THE MARK".to_string(), PAPER),
        n => (format!("{n} DANCERS! MAKE EACH POSE AS IT LANDS"), PAPER),
    };
    let px = 4.0 * u;
    let width = Shapes::text_width(px, &text) + 56.0 * u;
    g.rrect(g.w / 2.0 - width / 2.0, 656.0 * u, width, 68.0 * u, 24.0 * u, rgb(PANEL, 0.8));
    g.text_centered(g.w / 2.0, 676.0 * u, px, &text, rgb(color, 1.0));
}

/// A ring round each player's head, green while they are in the coming pose,
/// and how many they have hit in a row.
fn dancers(g: &mut Shapes, players: &Roster<Player>) {
    let u = g.unit();
    for seat in &players.seats {
        let Some(head) = seat.data.head else { continue };
        let ring = seat.data.in_pose;
        if players.len() > 1 {
            party::head_tag(g, head, &seat.tag(), seat.color(), 1.0);
        }
        if ring > 0.05 {
            g.arc(head.0, head.1, head.2 + 9.0 * u, 7.0 * u, 1.0, rgb(GREEN, ring));
        }
        if seat.data.streak >= 3 {
            let text = format!("{} IN A ROW", seat.data.streak);
            let px = 2.4 * u;
            let (width, y) = (Shapes::text_width(px, &text) + 22.0 * u, head.1 + head.2 + 16.0 * u);
            g.rrect(head.0 - width / 2.0, y, width, 32.0 * u, 16.0 * u, rgb(0x231A3B, 0.85));
            g.text_centered(head.0, y + 8.0 * u, px, &text, rgb(AMBER, 1.0));
        }
    }
}

/// How far through the dance the song is, along the bottom.
fn song_line(g: &mut Shapes, round: &Round) {
    let (w, h, u) = (g.w, g.h, g.unit());
    let (from, until) = (round.plan.from, round.plan.until);
    let share = |time: f64| ((time - from) / (until - from).max(1.0)).clamp(0.0, 1.0) as f32;
    let (x, y, wide) = (w * 0.25, h - 20.0 * u, w * 0.5);
    g.rrect(x - 14.0 * u, y - 11.0 * u, wide + 28.0 * u, 26.0 * u, 13.0 * u, rgb(PANEL, 0.7));
    g.rrect(x, y, wide, 5.0 * u, 2.5 * u, rgb(0xFFFFFF, 0.2));
    g.rrect(x, y, (wide * share(round.at)).max(5.0 * u), 5.0 * u, 2.5 * u, rgb(AMBER, 1.0));
    for (i, slot) in round.plan.slots.iter().enumerate() {
        let done = i < round.next;
        g.circle(x + wide * share(round.song.beats.beats[slot.beat]), y + 2.5 * u, 4.0 * u, if done { rgb(AMBER, 1.0) } else { rgb(MUTED, 0.8) });
    }
}

fn scores(g: &mut Shapes, players: &Roster<Player>) {
    for (row, seat) in players.seats.iter().enumerate() {
        let alpha = if seat.in_view() { 1.0 } else { 0.45 };
        party::score_row(g, row, players.len(), &seat.tag(), seat.color(), seat.data.score(), seat.data.head, None, alpha);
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

/// The game's picture on its card in the library: three dancers in a pose
/// each, on a lit floor.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    for i in 0..7 {
        for row in 0..2 {
            let color = HUES[(i + 2 * row) % HUES.len()];
            let (x, y) = ((i as f32 - 3.5) * 40.0 + 2.0, 34.0 + 11.0 * row as f32);
            g.rrect(cx + x * u, cy + y * u, 36.0 * u, 8.0 * u, 3.0 * u, rgb(color, if (i + row) % 2 == 0 { 0.8 } else { 0.25 }));
        }
    }
    for (x, size, name, color) in [(-86.0, 23.0, "DISCO", CYAN), (0.0, 30.0, "LETTER Y", AMBER), (84.0, 23.0, "MUSCLES", PINK)] {
        draw_figure(g, cx + x * u, cy + (30.0 - 2.0 * size) * u, size * u, named(name), rgb(color, 1.0), size * 0.19 * u);
    }
}

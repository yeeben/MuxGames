//! Blade Rush: fruit arcs up from the bottom of the screen and you slice it
//! by sweeping a hand through it. The blade follows your palm, which the
//! camera holds on to better than a fingertip when a hand moves fast. 60 seconds, three lives, combos for three or
//! more fruit in one swipe. Slicing a spiky ball costs a life.


use std::collections::{HashMap, VecDeque};

use arcade_sdk::{Shapes, rgb};
use arcade_sdk::{DwellButton, Game, Input, Out, Pointer, Rng, Sfx, Wave, draw_pointer, note};
use arcade_sdk::ui::{self, AMBER, CYAN, INK, MUTED, PAPER, Scores};
use arcade_sdk::fruit::{self as art, Kind};

const ROUND_SECONDS: f32 = 60.0;
const LIVES: u32 = 3;
const POINTS_PER_FRUIT: u32 = 10;
/// Fruit in one swipe for it to count as a combo.
const COMBO_SIZE: u32 = 3;
/// A swipe ends when this long passes without another slice.
const COMBO_GAP: f64 = 0.3;
/// Downward pull, in screen heights per second squared. Gentle, so a fruit
/// stays in the air for over two seconds.
pub const GRAVITY: f32 = 1.1;
/// A hand must move at least this fast to cut, in screen heights per second.
/// The design doc starts at 1.5 screen widths for a fingertip. That is too
/// strict for a 30 fps camera, and a palm moves slower than the fingertip at
/// the end of it, so this starts much lower. Tune it in playtests.
const SLICE_SPEED: f32 = 0.7;
/// How long the ribbon behind a fingertip lasts.
const RIBBON_SECONDS: f64 = 0.18;

struct Flying {
    kind: Kind,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    rot: f32,
    spin: f32,
    r: f32,
}

/// One half of a sliced fruit.
struct Half {
    body: Flying,
    /// Direction of the cut's normal in the fruit's own space, pointing into this half.
    cut: f32,
}

struct Drop {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    r: f32,
    color: u32,
    age: f32,
    life: f32,
}

struct Popup {
    x: f32,
    y: f32,
    text: String,
    /// A second line turns it into a combo callout.
    bonus: Option<String>,
    color: u32,
    age: f32,
}

/// One hand's trail and its swipe in progress.
#[derive(Default)]
struct Blade {
    points: VecDeque<(f64, f32, f32)>,
    /// When this blade last made a swoosh.
    swoosh_time: f64,
    chain: u32,
    chain_time: f64,
    chain_at: (f32, f32),
    /// Whose hand it is.
    player: usize,
    /// Which way the drawn blade points, in radians; `None` until the hand
    /// has been seen, when it points straight up.
    angle: Option<f32>,
}

/// The drawn blade turns to point the way a hand moves faster than this, in
/// screen heights a second. Slower, it turns slowly back to point up.
const POINT_SPEED: f32 = 0.35;

impl Blade {
    /// Turns the drawn blade towards the way the hand has moved in the last
    /// moment, or back to upright when it is still.
    fn turn(&mut self, now: f64, dt: f32, h: f32) {
        let up = -std::f32::consts::FRAC_PI_2;
        let Some(&(t, x, y)) = self.points.back().filter(|p| now - p.0 < 0.05) else { return };
        let angle = self.angle.unwrap_or(up);
        let (target, rate) = match self.points.iter().find(|p| t - p.0 <= 0.08) {
            Some(&(t0, x0, y0)) if t > t0 && (x - x0).hypot(y - y0) / ((t - t0) as f32) > POINT_SPEED * h => ((y - y0).atan2(x - x0), 25.0),
            _ => (up, 4.0),
        };
        let turn = (target - angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.angle = Some(angle + turn * (1.0 - (-rate * dt).exp()));
    }
}

/// A sword with its tip at (`x`, `y`), pointing along `angle`, its guard and
/// pommel in `tint`.
pub fn draw_blade(g: &mut Shapes, x: f32, y: f32, angle: f32, tint: u32) {
    let u = g.unit() * 1.25;
    let (sin, cos) = angle.sin_cos();
    // A point along the blade, `along` behind the tip and `side` across it.
    let at = |along: f32, side: f32| (x - along * cos - side * sin, y - along * sin + side * cos);
    let (length, half, point) = (74.0 * u, 9.0 * u, 24.0 * u);
    // The blade, a long bar cut to a point by two clip lines through the tip.
    let steel = |g: &mut Shapes, grow: f32, color: [f32; 4]| {
        let (tx, ty) = at(-grow, 0.0);
        let (hw, pt) = (half + grow, point + grow);
        for side in [1.0, -1.0] {
            // The inside of the edge from the tip back to the full width.
            let (nx, ny) = (-hw, -pt * side);
            let (wx, wy) = (nx * cos - ny * sin, nx * sin + ny * cos);
            let n = wx.hypot(wy);
            g.set_clip(if side > 0.0 { 0 } else { 1 }, tx, ty, wx / n, wy / n);
        }
        let (cx, cy) = at(length / 2.0, 0.0);
        g.bar(cx, cy, length / 2.0 + grow, hw, angle, color);
        g.clear_clip(0);
        g.clear_clip(1);
    };
    steel(g, 3.0 * u, rgb(tint, 0.9));
    steel(g, 0.0, rgb(0xDCE5EE, 1.0));
    // The light falls on one half; a groove runs down the middle.
    let (hx, hy) = at(length * 0.55, -half * 0.45);
    g.bar(hx, hy, length * 0.42, half * 0.4, angle, rgb(0xFFFFFF, 0.55));
    let (fx, fy) = at(length * 0.6, 0.0);
    g.bar(fx, fy, length * 0.34, 1.4 * u, angle, rgb(0x8C9AA8, 1.0));
    // Guard, grip and pommel.
    let (gx, gy) = at(length + 3.0 * u, 0.0);
    g.bar(gx, gy, 4.0 * u, 20.0 * u, angle, rgb(tint, 1.0));
    let (hx, hy) = at(length + 22.0 * u, 0.0);
    g.bar(hx, hy, 16.0 * u, 5.5 * u, angle, rgb(0x4A3426, 1.0));
    for k in [0.0, 1.0, 2.0] {
        let (bx, by) = at(length + 12.0 * u + k * 10.0 * u, 0.0);
        g.bar(bx, by, 1.5 * u, 5.5 * u, angle, rgb(0x2E2018, 1.0));
    }
    let (px, py) = at(length + 42.0 * u, 0.0);
    g.circle(px, py, 7.0 * u, rgb(tint, 1.0));
    // A glint at the tip, where it cuts.
    g.circle(x, y, 3.0 * u, rgb(0xFFFFFF, 1.0));
}

#[derive(PartialEq)]
enum Phase {
    Ready,
    Playing,
    Over { previous_best: u32 },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Spike balls fly among the fruit, and slicing one costs a life.
    Classic,
    /// Fruit only: no spike balls and no lives.
    JustFruit,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Classic => "CLASSIC",
            Mode::JustFruit => "JUST FRUIT",
        }
    }
}

pub struct BladeRush {
    phase: Phase,
    /// The mode being played, or the one last played.
    mode: Mode,
    rng: Rng,
    /// One score list per mode: Classic, then Just fruit.
    scores: [Scores; 2],
    /// The start screen's Classic button.
    start: DwellButton,
    just_fruit: DwellButton,
    again: DwellButton,
    /// On the results: back to the start screen, to change mode.
    modes: DwellButton,
    library: DwellButton,
    /// Sounds made this frame, each with the screen x it came from, if any.
    sounds: Vec<(Sfx, Option<f32>)>,
    /// The whole second last ticked, in the round's closing seconds.
    last_tick: u32,
    w: f32,
    h: f32,

    score: u32,
    time_left: f32,
    lives: u32,
    sliced: u32,
    launched: u32,
    best_combo: u32,
    combos: u32,
    elapsed: f32,
    spawn_in: f32,
    /// Volleys thrown so far; every sixth is a burst.
    volleys: u32,
    /// Fruit waiting to launch: seconds to wait, and what.
    pending: Vec<(f32, Kind)>,
    fruit: Vec<Flying>,
    halves: Vec<Half>,
    drops: Vec<Drop>,
    popups: Vec<Popup>,
    blades: HashMap<u32, Blade>,
    /// Fades from 1 after a hazard is hit.
    hurt: f32,
    /// A two-player round: each slices on their own half, the same fruit is
    /// thrown on both, there are no lives, and the higher score wins.
    two: bool,
    versus: [u32; 2],
    versus_sliced: [u32; 2],
}

/// What a spike ball costs in a two-player round, where there are no lives.
const HAZARD_COST: u32 = 30;
/// Every this many volleys is a burst of between `BURST.0` and `BURST.1` fruit.
const BURST_EVERY: u32 = 6;
const BURST: (usize, usize) = (10, 15);

impl BladeRush {
    /// With `saved` false, scores are kept in memory only.
    pub fn new(saved: bool, seed: u64) -> Self {
        Self {
            phase: Phase::Ready,
            mode: Mode::Classic,
            rng: Rng::new(seed),
            scores: [Scores::load("blade-rush", saved), Scores::load("blade-rush-just-fruit", saved)],
            start: DwellButton::new(),
            just_fruit: DwellButton::new(),
            again: DwellButton::new(),
            modes: DwellButton::new(),
            library: DwellButton::new(),
            sounds: Vec::new(),
            last_tick: 0,
            w: 1440.0,
            h: 900.0,
            score: 0,
            time_left: ROUND_SECONDS,
            lives: LIVES,
            sliced: 0,
            launched: 0,
            best_combo: 0,
            combos: 0,
            elapsed: 0.0,
            spawn_in: 0.8,
            volleys: 0,
            pending: Vec::new(),
            fruit: Vec::new(),
            halves: Vec::new(),
            drops: Vec::new(),
            popups: Vec::new(),
            blades: HashMap::new(),
            hurt: 0.0,
            two: false,
            versus: [0; 2],
            versus_sliced: [0; 2],
        }
    }

    /// Adds points to whoever earned them.
    fn credit(&mut self, player: usize, points: u32) {
        if self.two {
            self.versus[player % 2] += points;
        } else {
            self.score += points;
        }
    }

    fn scores(&self) -> &Scores {
        &self.scores[self.mode as usize]
    }

    fn begin(&mut self, mode: Mode, players: u8) {
        self.mode = mode;
        self.phase = Phase::Playing;
        self.two = players == 2;
        (self.versus, self.versus_sliced) = ([0; 2], [0; 2]);
        self.score = 0;
        self.time_left = ROUND_SECONDS;
        self.lives = LIVES;
        self.sliced = 0;
        self.launched = 0;
        self.best_combo = 0;
        self.combos = 0;
        self.elapsed = 0.0;
        self.spawn_in = 0.8;
        self.volleys = 0;
        self.pending.clear();
        self.fruit.clear();
        self.halves.clear();
        self.drops.clear();
        self.popups.clear();
        self.blades.clear();
        self.hurt = 0.0;
        self.last_tick = 0;
        self.sounds.extend(ui::sfx_select().map(|s| (s, None)));
    }

    fn finish(&mut self) {
        let ids: Vec<u32> = self.blades.keys().copied().collect();
        for id in ids {
            self.end_swipe(id);
        }
        // Two-player scores are not kept: the top-five list is for one player.
        let previous_best = if self.two { 0 } else { self.scores[self.mode as usize].add(self.score) };
        let new_best = self.two || (self.score > previous_best && self.score > 0);
        self.sounds.extend(ui::sfx_round_over(new_best).into_iter().map(|s| (s, None)));
        self.fruit.clear();
        self.pending.clear();
        self.popups.clear();
        self.phase = Phase::Over { previous_best };
    }

    fn launch(&mut self, kind: Kind) {
        let (w, h) = (self.w, self.h);
        let r = kind.radius() * h;
        let gravity = GRAVITY * h;
        // With two players it goes up in the left half, and its mirror image
        // in the right half, so both get the same round.
        let (span, middle) = if self.two { (w / 2.0, w / 4.0) } else { (w, w / 2.0) };
        let x = self.rng.range(0.18, 0.82) * span;
        let y = h + r * 1.2;
        let apex = self.rng.range(0.16, 0.42) * h;
        let vy = -(2.0 * gravity * (y - apex)).sqrt();
        // Drift towards the middle so fruit stays on screen.
        let rise_seconds = -vy / gravity;
        let drift = (middle - x) * self.rng.range(0.1, 0.7);
        let flying = Flying {
            kind,
            x,
            y,
            vx: drift / rise_seconds,
            vy,
            rot: self.rng.range(0.0, std::f32::consts::TAU),
            spin: self.rng.range(-2.5, 2.5),
            r,
        };
        if self.two {
            self.fruit.push(Flying { x: w - flying.x, vx: -flying.vx, spin: -flying.spin, ..flying });
        }
        self.fruit.push(flying);
        if kind != Kind::Hazard {
            self.launched += 1;
        }
        // A soft rising note as each one leaves the ground; lower for a spike ball.
        let pitch = if kind == Kind::Hazard { 110.0 } else { 190.0 };
        self.sounds.push((Sfx::new(Wave::Sine, pitch, pitch * 1.7, 0.14, 0.1).attack(0.02), Some(x)));
    }

    fn spawn(&mut self, dt: f32) {
        let progress = (1.0 - self.time_left / ROUND_SECONDS).clamp(0.0, 1.0);
        self.spawn_in -= dt;
        if self.spawn_in <= 0.0 {
            self.volleys += 1;
            // Every sixth volley is a burst of fruit, one after another.
            let burst = self.volleys % BURST_EVERY == 0;
            // 3 to 5 at first, up to 10 by the end.
            let most = if progress < 0.25 { 5 } else if progress < 0.65 { 7 } else { 10 };
            let count = if burst { self.rng.below(BURST.1 - BURST.0 + 1) + BURST.0 } else { 3 + self.rng.below(most - 2) };
            let gap = if burst { 0.07 } else { 0.11 };
            for i in 0..count {
                let kind = Kind::FRUIT[self.rng.below(Kind::FRUIT.len())];
                self.pending.push((i as f32 * gap, kind));
            }
            if self.mode == Mode::Classic && self.elapsed > 6.0 && self.rng.unit() < 0.2 + 0.15 * progress {
                let wait = self.rng.range(0.0, 0.3);
                self.pending.push((wait, Kind::Hazard));
            }
            self.spawn_in = 1.3 - 0.55 * progress + self.rng.range(0.0, 0.3) + if burst { 1.2 } else { 0.0 };
        }
        let mut ready = Vec::new();
        self.pending.retain_mut(|(wait, kind)| {
            *wait -= dt;
            if *wait <= 0.0 {
                ready.push(*kind);
            }
            *wait > 0.0
        });
        for kind in ready {
            self.launch(kind);
        }
    }

    /// Moves everything that is in the air and drops what has left the screen.
    fn fly(&mut self, dt: f32) {
        let gravity = GRAVITY * self.h;
        let floor = self.h;
        let step = |b: &mut Flying| {
            b.vy += gravity * dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            b.rot += b.spin * dt;
        };
        self.fruit.iter_mut().for_each(step);
        self.fruit.retain(|b| b.y < floor + b.r * 2.0 || b.vy < 0.0);
        self.halves.iter_mut().for_each(|half| step(&mut half.body));
        self.halves.retain(|half| half.body.y < floor + half.body.r * 2.0);
        for drop in &mut self.drops {
            drop.vy += gravity * dt;
            drop.x += drop.vx * dt;
            drop.y += drop.vy * dt;
            drop.age += dt;
        }
        self.drops.retain(|drop| drop.age < drop.life);
        for popup in &mut self.popups {
            popup.age += dt;
            popup.y -= 60.0 * self.h / 900.0 * dt;
        }
        self.popups.retain(|popup| popup.age < if popup.bonus.is_some() { 1.5 } else { 0.8 });
        self.hurt = (self.hurt - dt * 2.5).max(0.0);
    }

    fn splash(&mut self, x: f32, y: f32, dir: (f32, f32), kind: Kind, count: usize) {
        let h = self.h;
        let colors = kind.juice();
        for i in 0..count {
            let angle = self.rng.range(0.0, std::f32::consts::TAU);
            let speed = self.rng.range(0.1, 0.5) * h;
            self.drops.push(Drop {
                x,
                y,
                vx: angle.cos() * speed + dir.0 * 0.3 * h,
                vy: angle.sin() * speed + dir.1 * 0.3 * h - 0.15 * h,
                r: self.rng.range(0.004, 0.011) * h,
                color: colors[i % 2],
                age: 0.0,
                life: self.rng.range(0.4, 0.8),
            });
        }
    }

    /// Cuts fruit `index` with a blade moving in direction `dir`.
    fn slice(&mut self, index: usize, dir: (f32, f32), blade: u32, now: f64) {
        let target = self.fruit.swap_remove(index);
        let h = self.h;
        let player = self.blades.get(&blade).map_or(0, |b| b.player);
        if target.kind == Kind::Hazard {
            if self.two {
                self.versus[player] = self.versus[player].saturating_sub(HAZARD_COST);
            } else {
                self.lives = self.lives.saturating_sub(1);
            }
            self.hurt = 1.0;
            self.sounds.push((Sfx::new(Wave::Square, 170.0, 48.0, 0.4, 0.6), Some(target.x)));
            self.sounds.push((Sfx::new(Wave::Noise, 500.0, 110.0, 0.32, 0.55), Some(target.x)));
            self.splash(target.x, target.y, dir, Kind::Hazard, 18);
            self.popups.push(Popup {
                x: target.x,
                y: target.y - target.r,
                text: if self.two { format!("OUCH! -{HAZARD_COST}") } else { "OUCH!".into() },
                bonus: None,
                color: 0xFF6B81,
                age: 0.0,
            });
            // A hazard breaks the swipe: no combo for what came before it.
            if let Some(b) = self.blades.get_mut(&blade) {
                b.chain = 0;
            }
            return;
        }

        self.credit(player, POINTS_PER_FRUIT);
        self.versus_sliced[player] += 1;
        self.sliced += 1;
        // A wet snap: a burst of hiss over a falling thump, pitched by the fruit
        // and a little higher for each fruit in the same swipe.
        let chain = self.blades.get(&blade).map_or(0, |b| b.chain) as f32;
        let pitch = note(target.kind.pitch() + chain * 2.0);
        self.sounds.push((Sfx::new(Wave::Noise, 3200.0, 900.0, 0.07, 0.5), Some(target.x)));
        self.sounds.push((Sfx::new(Wave::Sine, pitch, pitch * 0.4, 0.13, 0.5), Some(target.x)));
        self.splash(target.x, target.y, dir, target.kind, 12);
        self.popups.push(Popup {
            x: target.x,
            y: target.y - target.r * 1.3,
            text: format!("+{POINTS_PER_FRUIT}"),
            bonus: None,
            color: PAPER,
            age: 0.0,
        });

        // Two halves, pushed apart across the cut.
        let normal = (-dir.1, dir.0);
        let cut = normal.1.atan2(normal.0) - target.rot;
        for side in [1.0f32, -1.0] {
            self.halves.push(Half {
                body: Flying {
                    kind: target.kind,
                    x: target.x,
                    y: target.y,
                    vx: target.vx + normal.0 * side * 0.2 * h + dir.0 * 0.12 * h,
                    vy: target.vy + normal.1 * side * 0.2 * h + dir.1 * 0.12 * h,
                    rot: target.rot,
                    spin: target.spin + side * 3.0,
                    r: target.r,
                },
                cut: cut + if side > 0.0 { 0.0 } else { std::f32::consts::PI },
            });
        }

        if let Some(b) = self.blades.get_mut(&blade) {
            b.chain += 1;
            b.chain_time = now;
            b.chain_at = (target.x, target.y);
        }
    }

    /// Closes a blade's swipe and pays the combo bonus if it earned one.
    fn end_swipe(&mut self, blade: u32) {
        let Some(b) = self.blades.get_mut(&blade) else { return };
        let chain = std::mem::take(&mut b.chain);
        let (at, player) = (b.chain_at, b.player);
        if chain >= COMBO_SIZE {
            let bonus = chain * POINTS_PER_FRUIT;
            self.credit(player, bonus);
            self.combos += 1;
            self.best_combo = self.best_combo.max(chain);
            // A rising run of notes, one per fruit, up to five.
            for (i, step) in [3.0, 7.0, 10.0, 15.0, 19.0].into_iter().take(chain as usize).enumerate() {
                let tone = Sfx::new(Wave::Triangle, note(step), note(step), 0.2, 0.42).after(i as f32 * 0.06);
                self.sounds.push((tone, Some(at.0)));
            }
            self.popups.push(Popup {
                x: at.0.clamp(self.w * 0.15, self.w * 0.85),
                y: at.1.max(self.h * 0.2),
                text: format!("{chain}X COMBO"),
                bonus: Some(format!("+{bonus} BONUS")),
                color: AMBER,
                age: 0.0,
            });
        }
    }

    fn play(&mut self, input: &Input) {
        let (dt, now, h) = (input.dt, input.now, self.h);
        self.elapsed += dt;
        self.time_left -= dt;
        self.spawn(dt);
        self.fly(dt);

        for cursor in &input.cursors {
            let blade = self.blades.entry(cursor.id).or_default();
            blade.player = cursor.player as usize % 2;
            // A short gap in tracking still joins up, so a fast swipe that
            // Vision only catches at both ends cuts everything in between.
            let previous = blade.points.back().copied().filter(|p| now - p.0 < 0.12);
            blade.points.push_back((now, cursor.x, cursor.y));
            let Some((t0, x0, y0)) = previous else { continue };
            let (dx, dy) = (cursor.x - x0, cursor.y - y0);
            let length = dx.hypot(dy);
            let seconds = (now - t0) as f32;
            if length < 1.0 || seconds <= 0.0 || length / seconds < SLICE_SPEED * h {
                continue;
            }
            let dir = (dx / length, dy / length);
            // The whoosh of a fast swipe, at most a few times a second per hand.
            let blade = self.blades.get_mut(&cursor.id).unwrap();
            if now - blade.swoosh_time > 0.28 && length / seconds > SLICE_SPEED * h * 1.6 {
                blade.swoosh_time = now;
                self.sounds.push((Sfx::new(Wave::Noise, 700.0, 2600.0, 0.17, 0.2).attack(0.04), Some(cursor.x)));
            }
            let mut i = 0;
            while i < self.fruit.len() {
                let f = &self.fruit[i];
                // Distance from the fruit's centre to this stretch of the blade's path.
                let along = ((f.x - x0) * dir.0 + (f.y - y0) * dir.1).clamp(0.0, length);
                let gap = (f.x - x0 - dir.0 * along).hypot(f.y - y0 - dir.1 * along);
                if gap < f.r {
                    self.slice(i, dir, cursor.id, now);
                } else {
                    i += 1;
                }
            }
        }

        let ended: Vec<u32> = self
            .blades
            .iter()
            .filter(|(_, b)| b.chain > 0 && now - b.chain_time > COMBO_GAP)
            .map(|(id, _)| *id)
            .collect();
        for id in ended {
            self.end_swipe(id);
        }
        for blade in self.blades.values_mut() {
            blade.turn(now, dt, h);
            while blade.points.front().is_some_and(|p| now - p.0 > RIBBON_SECONDS) {
                blade.points.pop_front();
            }
        }
        self.blades.retain(|_, b| !b.points.is_empty() || b.chain > 0);

        let seconds_left = self.time_left.ceil() as u32;
        if seconds_left <= 5 && seconds_left > 0 && seconds_left != self.last_tick {
            self.last_tick = seconds_left;
            self.sounds.push((ui::sfx_tick(), None));
        }

        if self.time_left <= 0.0 || self.lives == 0 {
            self.time_left = self.time_left.max(0.0);
            self.finish();
        }
    }

    /// Both players' scores in a two-player round.
    pub fn versus(&self) -> [u32; 2] {
        self.versus
    }

    /// For the test bot: every fruit in the air as (x, y, vx, vy, is_hazard).
    pub fn targets(&self) -> Vec<(f32, f32, f32, f32, bool)> {
        self.fruit.iter().map(|f| (f.x, f.y, f.vx, f.vy, f.kind == Kind::Hazard)).collect()
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// For the test bot: the centre of the button that starts a round, if one
    /// is showing. On the start screen that is the Classic button.
    pub fn button(&self) -> Option<(f32, f32)> {
        let b = match self.phase {
            Phase::Ready => &self.start,
            Phase::Over { .. } => &self.again,
            Phase::Playing => return None,
        };
        Some((b.x + b.w / 2.0, b.y + b.h / 2.0))
    }

    /// For the test bot: (fruit sliced, combos, lives, score).
    pub fn progress(&self) -> (u32, u32, u32, u32) {
        (self.sliced, self.combos, self.lives, self.score)
    }

    fn draw_ribbons(&self, g: &mut Shapes, now: f64) {
        let u = g.unit();
        // Round each trail's corners (Chaikin's corner cutting, twice) so the
        // ribbon reads as one stroke even where the tracking wobbles.
        // In a two-player round each trail is its player's colour.
        let tint = |blade: &Blade| if self.two { ui::PLAYER_COLORS[blade.player] } else { CYAN };
        let trails: Vec<(u32, Vec<(f64, f32, f32)>)> = self
            .blades
            .values()
            .map(|blade| {
                let mut points: Vec<(f64, f32, f32)> = blade.points.iter().copied().collect();
                for _ in 0..2 {
                    if points.len() < 3 {
                        break;
                    }
                    let mut rounded = vec![points[0]];
                    for pair in points.windows(2) {
                        let (a, b) = (pair[0], pair[1]);
                        let mix = |k: f32| (a.0 + (b.0 - a.0) * k as f64, a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k);
                        rounded.push(mix(0.25));
                        rounded.push(mix(0.75));
                    }
                    rounded.push(*points.last().unwrap());
                    points = rounded;
                }
                (tint(blade), points)
            })
            .collect();
        let passes = [(2.8, None, 0.2), (1.4, None, 0.55), (0.5, Some(0xE9FBFF), 1.0)];
        for (scale, core, alpha) in passes {
            for (tint, trail) in &trails {
                let color = core.unwrap_or(*tint);
                for pair in trail.windows(2) {
                    let ((_, px, py), (t, x, y)) = (pair[0], pair[1]);
                    let fresh = 1.0 - ((now - t) / RIBBON_SECONDS).clamp(0.0, 1.0) as f32;
                    let width = 16.0 * u * scale * fresh.max(0.08);
                    if alpha < 1.0 {
                        // No round joints on the see-through glow: they would
                        // stack up and show as beads along the ribbon.
                        let (dx, dy) = (x - px, y - py);
                        g.bar((px + x) / 2.0, (py + y) / 2.0, dx.hypot(dy) / 2.0, width / 2.0, dy.atan2(dx), rgb(color, alpha));
                    } else {
                        g.line(px, py, x, y, width, rgb(color, alpha));
                    }
                }
            }
        }
        for blade in self.blades.values() {
            // Only where a hand is right now, not where one was last seen.
            if let Some(&(_, x, y)) = blade.points.back().filter(|p| now - p.0 < 0.05) {
                draw_blade(g, x, y, blade.angle.unwrap_or(-std::f32::consts::FRAC_PI_2), tint(blade));
            }
        }
    }

    fn draw_world(&self, g: &mut Shapes, now: f64) {
        let u = g.unit();
        for f in &self.fruit {
            art::draw(g, f.kind, f.x, f.y, f.r, f.rot, false);
        }
        for half in &self.halves {
            let b = &half.body;
            let angle = half.cut + b.rot;
            g.set_clip(0, b.x, b.y, angle.cos(), angle.sin());
            art::draw(g, b.kind, b.x, b.y, b.r, b.rot, true);
            g.clear_clip(0);
        }
        for drop in &self.drops {
            let fade = 1.0 - drop.age / drop.life;
            g.circle(drop.x, drop.y, drop.r * (0.5 + 0.5 * fade), rgb(drop.color, fade.min(1.0)));
        }
        self.draw_ribbons(g, now);
        for popup in &self.popups {
            match &popup.bonus {
                Some(bonus) => {
                    let alpha = (1.5 - popup.age).clamp(0.0, 0.3) / 0.3;
                    let px = 6.0 * u;
                    let width = Shapes::text_width(px, &popup.text);
                    g.rrect(
                        popup.x - width / 2.0 - 18.0 * u,
                        popup.y - 12.0 * u,
                        width + 36.0 * u,
                        7.0 * px + 24.0 * u,
                        14.0 * u,
                        rgb(popup.color, alpha),
                    );
                    g.text_centered(popup.x, popup.y, px, &popup.text, rgb(0x2A1A00, alpha));
                    g.text_centered(popup.x, popup.y + 7.0 * px + 22.0 * u, 4.0 * u, bonus, rgb(0xFFD47A, alpha));
                }
                None => {
                    let alpha = (0.8 - popup.age).clamp(0.0, 0.3) / 0.3;
                    g.text_centered(popup.x, popup.y, 4.0 * u, &popup.text, rgb(popup.color, alpha));
                }
            }
        }
    }

    fn draw_hud(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (self.w, self.h, g.unit());

        if self.two {
            ui::divider(g);
            ui::versus_scores(g, self.versus, None);
        } else {
            g.text(48.0 * u, 40.0 * u, 10.0 * u, &self.score.to_string(), rgb(PAPER, 1.0));
            if let Some(best) = self.scores().best() {
                g.text(48.0 * u, 126.0 * u, 2.5 * u, &format!("BEST {best}"), rgb(MUTED, 1.0));
            }
        }

        let (bar_w, bar_h) = (500.0 * u, 14.0 * u);
        let bar_x = w / 2.0 - bar_w / 2.0;
        let left = (self.time_left / ROUND_SECONDS).clamp(0.0, 1.0);
        g.rrect(bar_x, 52.0 * u, bar_w, bar_h, bar_h / 2.0, rgb(0xFFFFFF, 0.07));
        let color = if self.time_left < 10.0 { 0xFF6B81 } else { CYAN };
        g.rrect(bar_x, 52.0 * u, (bar_w * left).max(bar_h), bar_h, bar_h / 2.0, rgb(color, 1.0));
        let seconds = self.time_left.ceil() as u32;
        g.text_centered(w / 2.0, 80.0 * u, 3.0 * u, &format!("{}:{:02}", seconds / 60, seconds % 60), rgb(PAPER, 1.0));

        if self.mode == Mode::JustFruit {
            g.text_centered(w / 2.0, 112.0 * u, 2.2 * u, "JUST FRUIT", rgb(MUTED, 1.0));
        }
        // Lives only count where there are spike balls to lose them to.
        for i in (0..LIVES).filter(|_| !self.two && self.mode == Mode::Classic) {
            let x = w - 70.0 * u - (LIVES - 1 - i) as f32 * 58.0 * u;
            let color = if i < self.lives { rgb(0xFF4D6D, 1.0) } else { rgb(0x4A4F58, 1.0) };
            art::heart(g, x, 62.0 * u, 26.0 * u, color);
        }

        ui::tracking_chip(g, input);
        ui::chip(g, true, "ESC = PAUSE", None);

        if self.hurt > 0.0 {
            g.rect(0.0, 0.0, w, h, rgb(0xFF3B3B, 0.14 * self.hurt));
        }
    }

    fn draw_ready(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (self.w, self.h, g.unit());
        g.rect(0.0, 0.0, w, h, rgb(0x080A0E, 0.45));

        let row = [Kind::Apple, Kind::Orange, Kind::Watermelon, Kind::Lemon, Kind::Pear];
        for (i, kind) in row.iter().enumerate() {
            let x = w / 2.0 + (i as f32 - 2.0) * 170.0 * u;
            let tilt = (i as f32 - 2.0) * 0.18;
            art::draw(g, *kind, x, 150.0 * u, kind.radius() * h * 0.95, tilt, false);
        }
        g.text_centered(w / 2.0, 250.0 * u, 16.0 * u, "BLADE RUSH", rgb(PAPER, 1.0));
        g.text_centered(w / 2.0, 396.0 * u, 3.5 * u, "SWEEP A HAND THROUGH THE FRUIT.", rgb(PAPER, 1.0));
        let rules = if input.players == 2 {
            "60 SECONDS   2 PLAYERS: LEFT HALF AGAINST RIGHT HALF   3 FRUIT IN ONE SWIPE IS A COMBO"
        } else {
            "60 SECONDS   3 FRUIT IN ONE SWIPE IS A COMBO"
        };
        g.text_centered(w / 2.0, 446.0 * u, 2.5 * u, rules, rgb(MUTED, 1.0));

        self.start.draw(g, "CLASSIC", CYAN, INK);
        self.just_fruit.draw(g, "JUST FRUIT", 0x7BD88F, 0x0B2A14);
        let spikes = if input.players == 2 { "A SPIKE BALL COSTS 30 POINTS" } else { "DODGE THE SPIKE BALLS   3 LIVES" };
        for (button, text, index) in [(&self.start, spikes, 0), (&self.just_fruit, "NO SPIKE BALLS   NO LIVES", 1)] {
            let x = button.x + button.w / 2.0;
            g.text_centered(x, button.y + button.h + 14.0 * u, 2.0 * u, text, rgb(MUTED, 1.0));
            if let Some(best) = self.scores[index].best().filter(|_| input.players != 2) {
                g.text_centered(x, button.y + button.h + 38.0 * u, 2.0 * u, &format!("BEST {best}"), rgb(AMBER, 1.0));
            }
        }
        let hint = if input.cursors.is_empty() {
            ("NO HAND IN VIEW. RAISE A HAND, OR PRESS 1 OR 2.", AMBER)
        } else {
            ("HOLD YOUR HAND ON A MODE, OR PRESS 1 OR 2", MUTED)
        };
        g.text_centered(w / 2.0, 722.0 * u, 2.2 * u, hint.0, rgb(hint.1, 1.0));
        self.library.draw_quiet(g, "LIBRARY");
    }

    fn draw_over(&self, g: &mut Shapes, previous_best: u32) {
        if self.two {
            let rows = [("FRUIT SLICED", self.versus_sliced.map(|n| n.to_string()))];
            ui::draw_versus(g, &format!("BLADE RUSH   {}   TWO PLAYERS   ROUND OVER", self.mode.name()), self.versus, &rows);
            self.again.draw(g, "PLAY AGAIN", CYAN, INK);
            self.modes.draw_quiet(g, "MODES");
            return;
        }
        let accuracy = if self.launched > 0 { self.sliced * 100 / self.launched } else { 0 };
        ui::draw_results(
            g,
            &ui::Results {
                heading: &format!("BLADE RUSH   {}   ROUND OVER", self.mode.name()),
                score: self.score,
                previous_best,
                stats: [
                    ("FRUIT SLICED", self.sliced.to_string(), PAPER),
                    ("BEST COMBO", if self.best_combo > 0 { format!("{}X", self.best_combo) } else { "-".into() }, AMBER),
                    ("FRUIT HIT", format!("{accuracy}%"), PAPER),
                ],
                top: self.scores().top(),
            },
        );
        self.again.draw(g, "PLAY AGAIN", CYAN, INK);
        self.modes.draw_quiet(g, "MODES");
    }
}

impl Game for BladeRush {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        (self.w, self.h) = (w, h);
        let u = h / 900.0;
        match self.phase {
            Phase::Ready => {
                self.start.place(w / 2.0 - 400.0 * u, 510.0 * u, 380.0 * u, 130.0 * u);
                self.just_fruit.place(w / 2.0 + 20.0 * u, 510.0 * u, 380.0 * u, 130.0 * u);
                self.library.place(w / 2.0 - 140.0 * u, 762.0 * u, 280.0 * u, 84.0 * u);
                // Return starts the mode played last.
                if self.start.update(input) || input.typed == Some('1') || (input.confirm && self.mode == Mode::Classic) {
                    self.begin(Mode::Classic, input.players);
                } else if self.just_fruit.update(input) || input.typed == Some('2') || input.confirm {
                    self.begin(Mode::JustFruit, input.players);
                } else if self.library.update(input) {
                    out.leave = true;
                }
            }
            Phase::Playing => self.play(input),
            Phase::Over { .. } => {
                ui::place_results_buttons(&mut self.again, &mut self.modes, w, h);
                // Let the last halves and drops fall behind the results.
                self.fly(input.dt);
                self.blades.clear();
                if self.again.update(input) || input.confirm {
                    self.begin(self.mode, input.players);
                } else if self.modes.update(input) {
                    self.halves.clear();
                    self.drops.clear();
                    self.phase = Phase::Ready;
                    self.sounds.extend(ui::sfx_select().map(|s| (s, None)));
                }
            }
        }
        if out.leave {
            out.sounds.extend(ui::sfx_select());
        }
        for (sfx, x) in self.sounds.drain(..) {
            match x {
                Some(x) => out.play_at(sfx, x, w),
                None => out.play(sfx),
            }
        }
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        match self.phase {
            Phase::Ready => {
                self.draw_ready(g, input);
                input.cursors.iter().for_each(|c| draw_pointer(g, c));
            }
            Phase::Playing => {
                self.draw_world(g, input.now);
                self.draw_hud(g, input);
            }
            Phase::Over { previous_best } => {
                self.draw_world(g, input.now);
                self.draw_over(g, previous_best);
                input.cursors.iter().for_each(|c| draw_pointer(g, c));
            }
        }
    }

    fn pointer(&self) -> Pointer {
        Pointer::Palm
    }

    fn camera_brightness(&self) -> f32 {
        // The design doc dims the camera to 40% during play so fruit reads clearly.
        match self.phase {
            Phase::Playing => 0.16,
            _ => 0.1,
        }
    }

    fn in_play(&self) -> bool {
        self.phase == Phase::Playing
    }
}

arcade_sdk::export_game!(blade_rush, BladeRush, cover);

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    for (kind, dx, tilt) in [(Kind::Apple, -110.0, 0.2), (Kind::Watermelon, 0.0, -0.1), (Kind::Orange, 110.0, 0.15)] {
        art::draw(g, kind, cx + dx * u, cy, kind.radius() * 900.0 * u * 0.72, tilt, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcade_sdk::Cursor;

    const W: f32 = 1440.0;
    const H: f32 = 900.0;

    fn frame(now: f64, cursors: Vec<Cursor>) -> Input {
        Input { now, cursors, players: 2, ..Default::default() }
    }

    /// A two-player round with nothing in the air and nothing about to launch.
    fn two_player_round() -> BladeRush {
        let mut game = BladeRush::new(false, 9);
        game.update(&Input { confirm: true, players: 2, ..Default::default() }, W, H, &mut Out::default());
        assert!(game.in_play() && game.two);
        game.spawn_in = 1000.0;
        game
    }

    /// One frame, a sixtieth of a second long, with one hand at (`x`, `y`).
    fn hand_at(game: &mut BladeRush, now: f64, x: f32, y: f32) -> f32 {
        let cursor = Cursor { player: 0, id: 3, x, y };
        game.update(&Input { now, dt: 1.0 / 60.0, cursors: vec![cursor], players: 2, ..Default::default() }, W, H, &mut Out::default());
        game.blades[&3].angle.unwrap()
    }

    #[test]
    fn the_drawn_blade_points_the_way_the_hand_moves_and_upright_when_still() {
        use std::f32::consts::{FRAC_PI_2, PI};
        let near = |a: f32, b: f32| ((a - b + PI).rem_euclid(2.0 * PI) - PI).abs() < 0.15;
        let mut game = two_player_round();
        let (mut now, mut x, mut y) = (1.0, 300.0, 450.0);
        let mut angle = 0.0;
        for _ in 0..30 {
            angle = hand_at(&mut game, now, x, y);
            now += 1.0 / 60.0;
        }
        assert!(near(angle, -FRAC_PI_2), "a still hand holds the blade upright: {angle}");
        // A fast sweep to the right, then down and to the left.
        for _ in 0..15 {
            x += 20.0;
            angle = hand_at(&mut game, now, x, y);
            now += 1.0 / 60.0;
        }
        assert!(near(angle, 0.0), "pointing right: {angle}");
        for _ in 0..15 {
            (x, y) = (x - 14.0, y + 14.0);
            angle = hand_at(&mut game, now, x, y);
            now += 1.0 / 60.0;
        }
        assert!(near(angle, 0.75 * PI), "pointing down and left: {angle}");
        // A slow drift does not swing it about; it settles back upright.
        for _ in 0..90 {
            x += 1.0;
            angle = hand_at(&mut game, now, x, y);
            now += 1.0 / 60.0;
        }
        assert!(near(angle, -FRAC_PI_2), "upright again: {angle}");
    }

    /// Sweeps `player`'s hand left to right through (`x`, `y`).
    fn swipe(game: &mut BladeRush, player: u8, x: f32, y: f32, now: f64) {
        for (i, dx) in [-150.0, 150.0].into_iter().enumerate() {
            let cursor = Cursor { player, id: 7 + player as u32, x: x + dx, y };
            game.update(&frame(now + i as f64 * 0.02, vec![cursor]), W, H, &mut Out::default());
        }
    }

    #[test]
    fn with_two_players_fruit_goes_up_on_both_halves_as_mirror_images() {
        let mut game = two_player_round();
        for _ in 0..10 {
            game.launch(Kind::Apple);
        }
        assert_eq!(game.fruit.len(), 20);
        for pair in game.fruit.chunks(2) {
            assert!(pair[0].x > W / 2.0 && pair[1].x < W / 2.0);
            assert!((pair[0].x + pair[1].x - W).abs() < 0.01 && pair[0].vx == -pair[1].vx && pair[0].vy == pair[1].vy);
        }
    }

    #[test]
    fn with_two_players_a_slice_counts_for_whoever_made_it_and_a_spike_costs_points() {
        let mut game = two_player_round();
        let still = |kind: Kind, x: f32| Flying { kind, x, y: 400.0, vx: 0.0, vy: 0.0, rot: 0.0, spin: 0.0, r: 60.0 };
        game.fruit.push(still(Kind::Apple, 300.0));
        game.fruit.push(still(Kind::Apple, 1100.0));
        swipe(&mut game, 0, 300.0, 400.0, 1.0);
        assert_eq!((game.versus, game.versus_sliced), ([POINTS_PER_FRUIT, 0], [1, 0]));
        swipe(&mut game, 1, 1100.0, 400.0, 2.0);
        assert_eq!(game.versus, [POINTS_PER_FRUIT; 2]);
        // No lives in a two-player round: a spike ball takes points instead.
        game.fruit.push(still(Kind::Hazard, 1100.0));
        swipe(&mut game, 1, 1100.0, 400.0, 3.0);
        assert_eq!((game.versus, game.lives), ([POINTS_PER_FRUIT, 0], LIVES));
        assert_eq!(game.score, 0);
    }

    #[test]
    fn just_fruit_has_no_spike_balls_and_classic_does() {
        for (key, mode, spikes) in [('1', Mode::Classic, true), ('2', Mode::JustFruit, false)] {
            let mut game = BladeRush::new(false, 4);
            game.update(&Input { typed: Some(key), ..Default::default() }, W, H, &mut Out::default());
            assert!(game.in_play());
            assert_eq!(game.mode(), mode);
            // A whole round with no hands.
            let (mut seen, mut now) = (false, 0.0);
            while game.in_play() {
                now += 1.0 / 60.0;
                game.update(&Input { now, dt: 1.0 / 60.0, ..Default::default() }, W, H, &mut Out::default());
                seen |= game.targets().iter().any(|t| t.4);
            }
            assert_eq!(seen, spikes, "{mode:?}");
            assert!(game.launched > 30);
        }
    }

    #[test]
    fn each_mode_keeps_its_own_scores_and_return_repeats_the_last_mode() {
        let mut game = BladeRush::new(false, 4);
        game.update(&Input { typed: Some('2'), ..Default::default() }, W, H, &mut Out::default());
        game.score = 240;
        game.finish();
        assert_eq!((game.scores[0].best(), game.scores[1].best()), (None, Some(240)));
        // MODES on the results goes back to the start screen; Return there
        // starts Just fruit again, because it was played last.
        game.phase = Phase::Ready;
        game.update(&Input { confirm: true, ..Default::default() }, W, H, &mut Out::default());
        assert!(game.in_play());
        assert_eq!(game.mode(), Mode::JustFruit);
    }
}

//! Blade Rush: fruit arcs up from the bottom of the screen and you slice it
//! with your index fingertips. 60 seconds, three lives, combos for three or
//! more fruit in one swipe. Slicing a spiky ball costs a life.

pub mod art;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;

use crate::render::{Shapes, rgb};
use crate::sdk::{DwellButton, Game, Input, Rng, draw_pointer};
use art::Kind;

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
/// A fingertip must move at least this fast to cut, in screen heights per
/// second. The design doc starts at 1.5 screen widths; that is too strict for a
/// 30 fps camera, so this starts lower. Tune it in playtests.
const SLICE_SPEED: f32 = 0.9;
/// How long the ribbon behind a fingertip lasts.
const RIBBON_SECONDS: f64 = 0.18;

const CYAN: u32 = 0x3DD9FF;
const AMBER: u32 = 0xFFB020;
const INK: u32 = 0x04212B;
const PAPER: u32 = 0xF5F7FA;
const MUTED: u32 = 0xC9D1DC;
const PANEL: u32 = 0x0E1116;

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
    chain: u32,
    chain_time: f64,
    chain_at: (f32, f32),
}

#[derive(PartialEq)]
enum Phase {
    Ready,
    Playing,
    Over { previous_best: u32 },
}

pub struct BladeRush {
    phase: Phase,
    rng: Rng,
    /// Past scores, best first.
    scores: Vec<u32>,
    scores_path: Option<PathBuf>,
    start: DwellButton,
    again: DwellButton,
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
    /// Fruit waiting to launch: seconds to wait, and what.
    pending: Vec<(f32, Kind)>,
    fruit: Vec<Flying>,
    halves: Vec<Half>,
    drops: Vec<Drop>,
    popups: Vec<Popup>,
    blades: HashMap<u32, Blade>,
    /// Fades from 1 after a hazard is hit.
    hurt: f32,
}

impl BladeRush {
    /// `scores_path` is where past scores are kept; `None` keeps them in memory only.
    pub fn new(scores_path: Option<PathBuf>, seed: u64) -> Self {
        let mut scores: Vec<u32> = scores_path
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|text| text.lines().filter_map(|line| line.trim().parse().ok()).collect())
            .unwrap_or_default();
        scores.sort_by(|a, b| b.cmp(a));
        Self {
            phase: Phase::Ready,
            rng: Rng::new(seed),
            scores,
            scores_path,
            start: DwellButton::new(),
            again: DwellButton::new(),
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
            pending: Vec::new(),
            fruit: Vec::new(),
            halves: Vec::new(),
            drops: Vec::new(),
            popups: Vec::new(),
            blades: HashMap::new(),
            hurt: 0.0,
        }
    }

    fn begin(&mut self) {
        self.phase = Phase::Playing;
        self.score = 0;
        self.time_left = ROUND_SECONDS;
        self.lives = LIVES;
        self.sliced = 0;
        self.launched = 0;
        self.best_combo = 0;
        self.combos = 0;
        self.elapsed = 0.0;
        self.spawn_in = 0.8;
        self.pending.clear();
        self.fruit.clear();
        self.halves.clear();
        self.drops.clear();
        self.popups.clear();
        self.blades.clear();
        self.hurt = 0.0;
    }

    fn finish(&mut self) {
        let ids: Vec<u32> = self.blades.keys().copied().collect();
        for id in ids {
            self.end_swipe(id);
        }
        let previous_best = self.scores.first().copied().unwrap_or(0);
        self.scores.push(self.score);
        self.scores.sort_by(|a, b| b.cmp(a));
        self.scores.truncate(50);
        if let Some(path) = &self.scores_path {
            let text: String = self.scores.iter().map(|s| format!("{s}\n")).collect();
            let saved = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(path, text));
            if let Err(e) = saved {
                eprintln!("Could not save scores to {}: {e}", path.display());
            }
        }
        self.fruit.clear();
        self.pending.clear();
        self.popups.clear();
        self.phase = Phase::Over { previous_best };
    }

    fn launch(&mut self, kind: Kind) {
        let (w, h) = (self.w, self.h);
        let r = kind.radius() * h;
        let gravity = GRAVITY * h;
        let x = self.rng.range(0.18, 0.82) * w;
        let y = h + r * 1.2;
        let apex = self.rng.range(0.16, 0.42) * h;
        let vy = -(2.0 * gravity * (y - apex)).sqrt();
        // Drift towards the middle so fruit stays on screen.
        let rise_seconds = -vy / gravity;
        let drift = (w / 2.0 - x) * self.rng.range(0.1, 0.7);
        self.fruit.push(Flying {
            kind,
            x,
            y,
            vx: drift / rise_seconds,
            vy,
            rot: self.rng.range(0.0, std::f32::consts::TAU),
            spin: self.rng.range(-2.5, 2.5),
            r,
        });
        if kind != Kind::Hazard {
            self.launched += 1;
        }
    }

    fn spawn(&mut self, dt: f32) {
        let progress = (1.0 - self.time_left / ROUND_SECONDS).clamp(0.0, 1.0);
        self.spawn_in -= dt;
        if self.spawn_in <= 0.0 {
            let most = if progress < 0.25 { 2 } else if progress < 0.65 { 3 } else { 4 };
            let count = 1 + self.rng.below(most);
            for i in 0..count {
                let kind = Kind::FRUIT[self.rng.below(Kind::FRUIT.len())];
                self.pending.push((i as f32 * 0.14, kind));
            }
            if self.elapsed > 6.0 && self.rng.unit() < 0.2 + 0.15 * progress {
                let wait = self.rng.range(0.0, 0.3);
                self.pending.push((wait, Kind::Hazard));
            }
            self.spawn_in = 1.5 - 0.65 * progress + self.rng.range(0.0, 0.3);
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
        if target.kind == Kind::Hazard {
            self.lives = self.lives.saturating_sub(1);
            self.hurt = 1.0;
            self.splash(target.x, target.y, dir, Kind::Hazard, 18);
            self.popups.push(Popup {
                x: target.x,
                y: target.y - target.r,
                text: "OUCH!".into(),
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

        self.score += POINTS_PER_FRUIT;
        self.sliced += 1;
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
        let at = b.chain_at;
        if chain >= COMBO_SIZE {
            let bonus = chain * POINTS_PER_FRUIT;
            self.score += bonus;
            self.combos += 1;
            self.best_combo = self.best_combo.max(chain);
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
            while blade.points.front().is_some_and(|p| now - p.0 > RIBBON_SECONDS) {
                blade.points.pop_front();
            }
        }
        self.blades.retain(|_, b| !b.points.is_empty() || b.chain > 0);

        if self.time_left <= 0.0 || self.lives == 0 {
            self.time_left = self.time_left.max(0.0);
            self.finish();
        }
    }

    /// For the test bot: every fruit in the air as (x, y, vx, vy, is_hazard).
    pub fn targets(&self) -> Vec<(f32, f32, f32, f32, bool)> {
        self.fruit.iter().map(|f| (f.x, f.y, f.vx, f.vy, f.kind == Kind::Hazard)).collect()
    }

    /// For the test bot: the centre of the button that starts a round, if one is showing.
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

    fn left_edge(&self) -> f32 {
        let u = self.h / 900.0;
        (self.w / 2.0 - 600.0 * u).max(40.0 * u)
    }

    fn draw_ribbons(&self, g: &mut Shapes, now: f64) {
        let u = g.unit();
        // Round each trail's corners (Chaikin's corner cutting, twice) so the
        // ribbon reads as one stroke even where the tracking wobbles.
        let trails: Vec<Vec<(f64, f32, f32)>> = self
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
                points
            })
            .collect();
        let passes = [(2.8, CYAN, 0.2), (1.4, CYAN, 0.55), (0.5, 0xE9FBFF, 1.0)];
        for (scale, color, alpha) in passes {
            for trail in &trails {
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
            // Only where a fingertip is right now, not where one was last seen.
            if let Some(&(_, x, y)) = blade.points.back().filter(|p| now - p.0 < 0.05) {
                g.arc(x, y, 18.0 * u, 3.0 * u, 1.0, rgb(CYAN, 1.0));
                g.circle(x, y, 9.0 * u, rgb(0xFFFFFF, 1.0));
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

        g.text(48.0 * u, 40.0 * u, 10.0 * u, &self.score.to_string(), rgb(PAPER, 1.0));
        if let Some(best) = self.scores.first() {
            g.text(48.0 * u, 126.0 * u, 2.5 * u, &format!("BEST {best}"), rgb(MUTED, 1.0));
        }

        let (bar_w, bar_h) = (500.0 * u, 14.0 * u);
        let bar_x = w / 2.0 - bar_w / 2.0;
        let left = (self.time_left / ROUND_SECONDS).clamp(0.0, 1.0);
        g.rrect(bar_x, 52.0 * u, bar_w, bar_h, bar_h / 2.0, rgb(0xFFFFFF, 0.07));
        let color = if self.time_left < 10.0 { 0xFF6B81 } else { CYAN };
        g.rrect(bar_x, 52.0 * u, (bar_w * left).max(bar_h), bar_h, bar_h / 2.0, rgb(color, 1.0));
        let seconds = self.time_left.ceil() as u32;
        g.text_centered(w / 2.0, 80.0 * u, 3.0 * u, &format!("{}:{:02}", seconds / 60, seconds % 60), rgb(PAPER, 1.0));

        for i in 0..LIVES {
            let x = w - 70.0 * u - (LIVES - 1 - i) as f32 * 58.0 * u;
            let color = if i < self.lives { rgb(0xFF4D6D, 1.0) } else { rgb(0x4A4F58, 1.0) };
            art::heart(g, x, 62.0 * u, 26.0 * u, color);
        }

        let px = 2.0 * u;
        let chip = |g: &mut Shapes, right: bool, text: &str, dot: bool| {
            let pad = 16.0 * u;
            let width = Shapes::text_width(px, text) + pad * 2.0 + if dot { 20.0 * u } else { 0.0 };
            let x = if right { w - 48.0 * u - width } else { 48.0 * u };
            let y = h - 36.0 * u - 34.0 * u;
            g.rrect(x, y, width, 34.0 * u, 17.0 * u, rgb(PANEL, 0.82));
            let mut text_x = x + pad;
            if dot {
                g.circle(x + pad + 5.0 * u, y + 17.0 * u, 5.0 * u, rgb(0x4ADE80, 1.0));
                text_x += 20.0 * u;
            }
            g.text(text_x, y + 17.0 * u - 3.5 * px, px, text, rgb(MUTED, 1.0));
        };
        let hands = input.cursors.len();
        let tracking = format!(
            "{hands} {}   {:.0} FPS   {:.0} MS",
            if hands == 1 { "HAND" } else { "HANDS" },
            input.fps,
            input.latency_ms
        );
        chip(g, false, &tracking, hands > 0);
        chip(g, true, "ESC TO QUIT", false);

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
        g.text_centered(w / 2.0, 396.0 * u, 3.5 * u, "SLICE THE FRUIT. DODGE THE SPIKES.", rgb(PAPER, 1.0));
        g.text_centered(
            w / 2.0,
            446.0 * u,
            2.5 * u,
            "60 SECONDS   3 LIVES   3 FRUIT IN ONE SWIPE IS A COMBO",
            rgb(MUTED, 1.0),
        );
        if let Some(best) = self.scores.first() {
            g.text_centered(w / 2.0, 506.0 * u, 3.0 * u, &format!("BEST {best}"), rgb(AMBER, 1.0));
        }

        self.start.draw(g, "START", CYAN, INK);
        let hint = if input.cursors.is_empty() {
            ("NO HAND IN VIEW. RAISE A HAND, OR PRESS RETURN.", AMBER)
        } else {
            ("HOLD YOUR FINGER ON START, OR PRESS RETURN", MUTED)
        };
        g.text_centered(w / 2.0, 736.0 * u, 2.2 * u, hint.0, rgb(hint.1, 1.0));
        g.text_centered(w / 2.0, h - 50.0 * u, 2.0 * u, "ESC TO QUIT", rgb(0x9AA4B2, 1.0));
    }

    fn draw_over(&self, g: &mut Shapes, previous_best: u32) {
        let (w, h, u) = (self.w, self.h, g.unit());
        g.rect(0.0, 0.0, w, h, rgb(0x080A0E, 0.6));
        let x0 = self.left_edge();

        g.text(x0, 90.0 * u, 2.5 * u, "BLADE RUSH   ROUND OVER", rgb(0x9BEBFF, 1.0));
        g.text(x0, 130.0 * u, 22.0 * u, &self.score.to_string(), rgb(PAPER, 1.0));

        let new_best = self.score > previous_best && self.score > 0;
        let (badge, fill, ink) = if new_best && previous_best > 0 {
            (format!("NEW BEST   +{} OVER {previous_best}", self.score - previous_best), 0x4ADE80, 0x86EFAC)
        } else if new_best {
            ("NEW BEST".to_string(), 0x4ADE80, 0x86EFAC)
        } else {
            (format!("BEST {previous_best}"), 0xFFFFFF, MUTED)
        };
        let badge_w = Shapes::text_width(3.0 * u, &badge) + 40.0 * u;
        g.rrect(x0, 310.0 * u, badge_w, 48.0 * u, 24.0 * u, rgb(fill, 0.16));
        g.text(x0 + 20.0 * u, 310.0 * u + 24.0 * u - 10.5 * u, 3.0 * u, &badge, rgb(ink, 1.0));

        let accuracy = if self.launched > 0 { self.sliced * 100 / self.launched } else { 0 };
        let stats = [
            ("FRUIT SLICED", self.sliced.to_string(), PAPER),
            ("BEST COMBO", if self.best_combo > 0 { format!("{}X", self.best_combo) } else { "-".into() }, AMBER),
            ("FRUIT HIT", format!("{accuracy}%"), PAPER),
        ];
        for (i, (label, value, color)) in stats.iter().enumerate() {
            let x = x0 + i as f32 * 236.0 * u;
            g.rrect(x, 400.0 * u, 220.0 * u, 124.0 * u, 20.0 * u, rgb(0x1B2028, 0.92));
            g.text(x + 22.0 * u, 422.0 * u, 2.0 * u, label, rgb(MUTED, 1.0));
            g.text(x + 22.0 * u, 456.0 * u, 6.0 * u, value, rgb(*color, 1.0));
        }

        // Top five. This round's row is highlighted if it made the list.
        let panel_w = 440.0 * u;
        let px0 = (x0 + 760.0 * u).min(w - panel_w - 40.0 * u);
        g.rrect(px0, 90.0 * u, panel_w, 434.0 * u, 24.0 * u, rgb(PANEL, 0.88));
        g.text(px0 + 28.0 * u, 118.0 * u, 3.0 * u, "TOP 5 ROUNDS", rgb(PAPER, 1.0));
        let this_row = self.scores.iter().take(5).position(|&s| s == self.score);
        for (i, score) in self.scores.iter().take(5).enumerate() {
            let y = 170.0 * u + i as f32 * 66.0 * u;
            let mine = this_row == Some(i);
            if mine {
                g.rrect(px0 + 16.0 * u, y, panel_w - 32.0 * u, 56.0 * u, 14.0 * u, rgb(CYAN, 1.0));
            }
            let ink = if mine { INK } else { PAPER };
            let text_y = y + 28.0 * u - 10.5 * u;
            g.text(px0 + 34.0 * u, text_y, 3.0 * u, &format!("{}", i + 1), rgb(if mine { INK } else { 0x9AA4B2 }, 1.0));
            if mine {
                g.text(px0 + 80.0 * u, text_y + 3.5 * u, 2.0 * u, "THIS ROUND", rgb(INK, 1.0));
            }
            g.text_right(px0 + panel_w - 34.0 * u, text_y, 3.0 * u, &score.to_string(), rgb(ink, 1.0));
        }

        self.again.draw(g, "PLAY AGAIN", CYAN, INK);
        g.text(
            self.again.x + self.again.w + 36.0 * u,
            self.again.y + self.again.h / 2.0 - 7.0 * u,
            2.0 * u,
            "HOLD TO SELECT   RETURN = PLAY AGAIN   ESC = QUIT",
            rgb(0x9AA4B2, 1.0),
        );
    }
}

impl Game for BladeRush {
    fn update(&mut self, input: &Input, w: f32, h: f32) {
        (self.w, self.h) = (w, h);
        let u = h / 900.0;
        self.start.place(w / 2.0 - 180.0 * u, 590.0 * u, 360.0 * u, 110.0 * u);
        self.again.place(self.left_edge(), 620.0 * u, 380.0 * u, 110.0 * u);
        match self.phase {
            Phase::Ready => {
                if self.start.update(input) || input.confirm {
                    self.begin();
                }
            }
            Phase::Playing => self.play(input),
            Phase::Over { .. } => {
                // Let the last halves and drops fall behind the results.
                self.fly(input.dt);
                self.blades.clear();
                if self.again.update(input) || input.confirm {
                    self.begin();
                }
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

    fn camera_brightness(&self) -> f32 {
        // The design doc dims the camera to 40% during play so fruit reads clearly.
        match self.phase {
            Phase::Playing => 0.16,
            _ => 0.1,
        }
    }
}

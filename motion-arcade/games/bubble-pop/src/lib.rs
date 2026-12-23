//! Bubble Pop: bubbles drift up the screen and pop when any part of a hand
//! touches them. Where Blade Rush wants fast, exact fingertips, this wants
//! nothing more than a hand somewhere near a bubble.
//!
//! Two modes, each a 60-second round:
//!   Zen          any touch pops.
//!   Color match  a pinch pops blue bubbles, an open palm pops pink ones.

use std::collections::HashMap;

use arcade_sdk::{Shapes, rgb};
use arcade_sdk::{DwellButton, Game, Gesture, HandPose, Input, Level, Out, Rng, Sfx, Wave, draw_pointer, note};
use arcade_sdk::ui::{self, DIM, INK, MUTED, PANEL, PAPER, Scores};

const ROUND_SECONDS: f32 = 60.0;
/// Pops this close together, in seconds, build a chain.
const CHAIN_GAP: f64 = 1.0;
/// How far outside a bubble a touch still counts, as a fraction of the screen
/// height. Generous on purpose.
const TOUCH_MARGIN: f32 = 0.012;
/// This much movement in the camera picture on a bubble pops it. 1 is a hand
/// waving right there.
const MOTION_POPS: f32 = 0.5;

const BLUE: u32 = 0x4D8DFF;
const BLUE_EDGE: u32 = 0xA8C7FF;
const PINK: u32 = 0xFF6FB5;
const PINK_EDGE: u32 = 0xFFC2E0;
const PINK_INK: u32 = 0x3A0A22;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Zen,
    ColorMatch,
    /// Chosen by enrolling two players at the framing check: player 1 pops
    /// blue on the left, player 2 pops pink on the right.
    TwoPlayers,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Zen => "ZEN",
            Mode::ColorMatch => "COLOR MATCH",
            Mode::TwoPlayers => "TWO PLAYERS",
        }
    }

    /// How busy the mode is. Zen needs no thought per bubble, so it has many
    /// bubbles moving fast. Color match asks for a gesture each time, so it has
    /// fewer and slower ones.
    ///
    /// Each is tuned for the three difficulty levels: Kids has fewer, slower
    /// and bigger bubbles, Advanced more, faster and smaller ones.
    fn pace(self, level: Level) -> Pace {
        match self {
            Mode::Zen | Mode::TwoPlayers => level.pick(
                Pace { gap_at_start: 0.45, gap_at_end: 0.34, gap_jitter: 0.1, rise: 1.0, most: 18, size: (0.056, 0.09) },
                Pace { gap_at_start: 0.27, gap_at_end: 0.19, gap_jitter: 0.08, rise: 1.5, most: 30, size: SIZE },
                Pace { gap_at_start: 0.2, gap_at_end: 0.13, gap_jitter: 0.06, rise: 1.9, most: 40, size: (0.036, 0.068) },
            ),
            Mode::ColorMatch => level.pick(
                Pace { gap_at_start: 1.0, gap_at_end: 0.65, gap_jitter: 0.2, rise: 0.7, most: 9, size: (0.056, 0.09) },
                Pace { gap_at_start: 0.62, gap_at_end: 0.34, gap_jitter: 0.15, rise: 1.0, most: 16, size: SIZE },
                Pace { gap_at_start: 0.48, gap_at_end: 0.25, gap_jitter: 0.12, rise: 1.3, most: 22, size: (0.036, 0.068) },
            ),
        }
    }
}

struct Pace {
    /// Seconds between new bubbles as a round begins and as it ends, plus up
    /// to `gap_jitter` at random.
    gap_at_start: f32,
    gap_at_end: f32,
    gap_jitter: f32,
    /// How fast bubbles rise, as a multiple of the usual speed.
    rise: f32,
    /// Bubbles on screen at once, at most.
    most: usize,
    /// The smallest and biggest bubble's radius, in screen heights.
    size: (f32, f32),
}

/// The smallest and biggest bubble on Normal, in screen heights.
const SIZE: (f32, f32) = (0.042, 0.078);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tint {
    Blue,
    Pink,
}

impl Tint {
    fn colors(self) -> (u32, u32) {
        match self {
            Tint::Blue => (BLUE, BLUE_EDGE),
            Tint::Pink => (PINK, PINK_EDGE),
        }
    }

    /// The gesture that pops this colour in Color match.
    fn gesture(self) -> Gesture {
        match self {
            Tint::Blue => Gesture::Pinch,
            Tint::Pink => Gesture::OpenPalm,
        }
    }
}

struct Bubble {
    /// The line it rises along; it sways either side of this.
    x: f32,
    y: f32,
    r: f32,
    rise: f32,
    sway: f32,
    sway_rate: f32,
    age: f32,
    tint: Tint,
    /// Counts down after a touch that did not pop it, while it wobbles.
    wobble: f32,
}

impl Bubble {
    fn center(&self) -> (f32, f32) {
        (self.x + self.sway * (self.age * self.sway_rate).sin(), self.y)
    }
}

/// The spray of short strokes left where a bubble popped.
struct Burst {
    x: f32,
    y: f32,
    r: f32,
    tint: Tint,
    age: f32,
}

struct Popup {
    x: f32,
    y: f32,
    text: String,
    age: f32,
}

#[derive(PartialEq)]
enum Phase {
    Ready,
    Playing,
    Over { previous_best: u32 },
}

pub struct BubblePop {
    level: Level,
    phase: Phase,
    mode: Mode,
    rng: Rng,
    /// One score list per mode: Zen, then Color match.
    scores: [Scores; 2],
    zen: DwellButton,
    color: DwellButton,
    again: DwellButton,
    modes: DwellButton,
    library: DwellButton,
    /// One player or two, chosen on the start screen.
    choice: ui::PlayerChoice,
    w: f32,
    h: f32,

    score: u32,
    time_left: f32,
    popped: u32,
    /// Bubbles that floated off the top.
    missed: u32,
    chain: u32,
    chain_time: f64,
    best_chain: u32,
    spawn_in: f32,
    last_tick: u32,
    bubbles: Vec<Bubble>,
    bursts: Vec<Burst>,
    popups: Vec<Popup>,
    /// Where each hand's palm was on the previous frame, to catch a hand that
    /// passes right through a bubble between two frames.
    last_centers: HashMap<u32, (f32, f32)>,
    /// When the "wrong gesture" sound last played.
    last_nope: f64,
    /// In a two-player round: each player's score, chain and when it last grew.
    versus: [u32; 2],
    versus_chain: [(u32, f64); 2],
    sounds: Vec<(Sfx, Option<f32>)>,
}

impl BubblePop {
    /// With `saved` false, scores are kept in memory only.
    pub fn new(saved: bool, seed: u64) -> Self {
        Self {
            level: Level::Normal,
            phase: Phase::Ready,
            mode: Mode::Zen,
            rng: Rng::new(seed),
            scores: [Scores::load("bubble-pop-zen", saved), Scores::load("bubble-pop-color-match", saved)],
            zen: DwellButton::new(),
            color: DwellButton::new(),
            again: DwellButton::new(),
            modes: DwellButton::new(),
            library: DwellButton::new(),
            choice: ui::PlayerChoice::new(),
            w: 1440.0,
            h: 900.0,
            score: 0,
            time_left: ROUND_SECONDS,
            popped: 0,
            missed: 0,
            chain: 0,
            chain_time: 0.0,
            best_chain: 0,
            spawn_in: 0.3,
            last_tick: 0,
            bubbles: Vec::new(),
            bursts: Vec::new(),
            popups: Vec::new(),
            last_centers: HashMap::new(),
            last_nope: 0.0,
            versus: [0; 2],
            versus_chain: [(0, 0.0); 2],
            sounds: Vec::new(),
        }
    }

    fn scores(&self) -> &Scores {
        &self.scores[(self.mode as usize).min(1)]
    }

    fn begin(&mut self, mode: Mode) {
        self.mode = mode;
        self.phase = Phase::Playing;
        self.score = 0;
        self.time_left = ROUND_SECONDS;
        self.popped = 0;
        self.missed = 0;
        self.chain = 0;
        self.best_chain = 0;
        self.spawn_in = 0.3;
        self.last_tick = 0;
        self.bubbles.clear();
        self.bursts.clear();
        self.popups.clear();
        self.last_centers.clear();
        (self.versus, self.versus_chain) = ([0; 2], [(0, 0.0); 2]);
        self.sounds.extend(ui::sfx_select().map(|s| (s, None)));
    }

    fn finish(&mut self) {
        if self.mode == Mode::TwoPlayers {
            // Two-player scores are not kept: the top-five lists are for one player.
            self.sounds.extend(ui::sfx_round_over(true).into_iter().map(|s| (s, None)));
            self.popups.clear();
            self.phase = Phase::Over { previous_best: 0 };
            return;
        }
        let previous_best = self.scores[self.mode as usize].add(self.score);
        let new_best = self.score > previous_best && self.score > 0;
        self.sounds.extend(ui::sfx_round_over(new_best).into_iter().map(|s| (s, None)));
        self.popups.clear();
        self.phase = Phase::Over { previous_best };
    }

    fn spawn(&mut self) {
        let (w, h) = (self.w, self.h);
        let pace = self.mode.pace(self.level);
        let r = self.rng.range(pace.size.0, pace.size.1) * h;
        // Small bubbles rise faster, so they are the harder catch.
        let size = (r / h - pace.size.0) / (pace.size.1 - pace.size.0);
        let two = self.mode == Mode::TwoPlayers;
        let bubble = Bubble {
            x: if two { self.rng.range(0.07, 0.43) } else { self.rng.range(0.08, 0.92) } * w,
            y: h + r,
            r,
            rise: (self.rng.range(0.15, 0.2) - 0.05 * size) * h * pace.rise,
            sway: self.rng.range(0.015, 0.045) * h,
            sway_rate: self.rng.range(0.7, 1.4),
            age: self.rng.range(0.0, 6.0),
            tint: if two || self.rng.unit() < 0.5 { Tint::Blue } else { Tint::Pink },
            wobble: 0.0,
        };
        if two {
            // Player 1's blue bubble on the left, and its mirror image in
            // pink on the right for player 2, so both get the same round.
            self.bubbles.push(Bubble { x: w - bubble.x, sway: -bubble.sway, tint: Tint::Pink, ..bubble });
        }
        self.bubbles.push(bubble);
    }

    /// Moves bubbles and effects. Bubbles keep drifting behind the results.
    fn drift(&mut self, dt: f32) {
        for bubble in &mut self.bubbles {
            bubble.y -= bubble.rise * dt;
            bubble.age += dt;
            bubble.wobble = (bubble.wobble - dt).max(0.0);
        }
        let before = self.bubbles.len();
        self.bubbles.retain(|b| b.y > -b.r);
        if self.phase == Phase::Playing {
            self.missed += (before - self.bubbles.len()) as u32;
        }
        self.bursts.iter_mut().for_each(|burst| burst.age += dt);
        self.bursts.retain(|burst| burst.age < 0.35);
        for popup in &mut self.popups {
            popup.age += dt;
            popup.y -= 50.0 * self.h / 900.0 * dt;
        }
        self.popups.retain(|popup| popup.age < 0.8);
    }

    fn pop(&mut self, index: usize, now: f64) {
        let bubble = self.bubbles.swap_remove(index);
        let (x, y) = bubble.center();
        let size = bubble.r / self.h;
        let base = if size < 0.054 { 15 } else if size < 0.066 { 10 } else { 5 };
        // In a two-player round a bubble counts for the player whose colour it is.
        let two = self.mode == Mode::TwoPlayers;
        let player = bubble.tint as usize;
        let (chain, chain_time) = if two {
            let (chain, time) = &mut self.versus_chain[player];
            (chain, time)
        } else {
            (&mut self.chain, &mut self.chain_time)
        };
        *chain = if now - *chain_time < CHAIN_GAP { *chain + 1 } else { 1 };
        *chain_time = now;
        let chain = *chain;
        self.best_chain = self.best_chain.max(chain);
        let points = base + (chain - 1).min(10);
        if two {
            self.versus[player] += points;
        } else {
            self.score += points;
        }
        self.popped += 1;
        self.bursts.push(Burst { x, y, r: bubble.r, tint: bubble.tint, age: 0.0 });
        self.popups.push(Popup { x, y: y - bubble.r * 0.4, text: format!("+{points}"), age: 0.0 });

        // A rising "bloop" with a click on top. Each pop in a chain steps up a
        // five-note scale, so a run of quick pops plays a little tune.
        let step = (chain - 1).min(9) as usize;
        let scale = [0.0, 2.0, 4.0, 7.0, 9.0];
        let pitch = note(scale[step % 5] + 12.0 * (step / 5) as f32 - if size > 0.066 { 12.0 } else { 0.0 });
        self.sounds.push((Sfx::new(Wave::Sine, pitch * 0.6, pitch * 1.25, 0.11, 0.55), Some(x)));
        self.sounds.push((Sfx::new(Wave::Noise, 5200.0, 1800.0, 0.035, 0.3), Some(x)));
    }

    fn play(&mut self, input: &Input) {
        let (dt, now, h) = (input.dt, input.now, self.h);
        self.time_left -= dt;
        let progress = (1.0 - self.time_left / ROUND_SECONDS).clamp(0.0, 1.0);
        self.spawn_in -= dt;
        let pace = self.mode.pace(self.level);
        if self.spawn_in <= 0.0 && self.bubbles.len() < pace.most {
            self.spawn();
            let gap = pace.gap_at_start + (pace.gap_at_end - pace.gap_at_start) * progress;
            self.spawn_in = gap + self.rng.range(0.0, pace.gap_jitter);
        }
        self.drift(dt);

        let margin = TOUCH_MARGIN * h;
        for hand in &input.hands {
            // Every fingertip and the palm, each swept from where it was a
            // frame ago, taking the hand to have moved as one piece.
            let moved = self.last_centers.get(&hand.id).map_or((0.0, 0.0), |last| (hand.center.0 - last.0, hand.center.1 - last.1));
            let points = hand.tips.iter().copied().chain([hand.center]);
            let mut i = 0;
            let touching: Vec<(f32, f32)> = points.collect();
            while i < self.bubbles.len() {
                let bubble = &self.bubbles[i];
                let center = bubble.center();
                let reach = bubble.r + margin;
                let touched = touching.iter().any(|&p| distance_to_stretch(center, (p.0 - moved.0, p.1 - moved.1), p) < reach);
                if !touched {
                    i += 1;
                    continue;
                }
                let pops = match self.mode {
                    Mode::Zen => true,
                    Mode::ColorMatch => hand.gesture == bubble.tint.gesture(),
                    // Each player pops their own colour.
                    Mode::TwoPlayers => hand.player as usize == bubble.tint as usize,
                };
                if pops {
                    self.pop(i, now);
                    continue;
                }
                if self.mode == Mode::TwoPlayers {
                    i += 1;
                    continue;
                }
                // The wrong gesture: the bubble shivers and stays.
                let bubble = &mut self.bubbles[i];
                if bubble.wobble == 0.0 && hand.gesture != Gesture::None && now - self.last_nope > 0.45 {
                    self.last_nope = now;
                    self.sounds.push((Sfx::new(Wave::Triangle, 210.0, 150.0, 0.12, 0.22), Some(center.0)));
                }
                bubble.wobble = 0.3;
                i += 1;
            }
        }
        self.last_centers = input.hands.iter().map(|hand| (hand.id, hand.center)).collect();

        // Any movement in the camera picture pops a bubble too: wave an arm
        // through a cluster and they all go. Color match is left out, because
        // movement has no gesture.
        if self.mode != Mode::ColorMatch && input.motion.is_on() {
            let mut i = 0;
            while i < self.bubbles.len() {
                let bubble = &self.bubbles[i];
                let (x, y) = bubble.center();
                // Not until the whole bubble has risen into view.
                if y < h - bubble.r && input.motion.energy_near(x, y, bubble.r * 0.8) >= MOTION_POPS {
                    self.pop(i, now);
                } else {
                    i += 1;
                }
            }
        }

        let seconds_left = self.time_left.ceil() as u32;
        if seconds_left <= 5 && seconds_left > 0 && seconds_left != self.last_tick {
            self.last_tick = seconds_left;
            self.sounds.push((ui::sfx_tick(), None));
        }
        if self.time_left <= 0.0 {
            self.time_left = 0.0;
            self.finish();
        }
    }

    /// Both players' scores in a two-player round.
    pub fn versus(&self) -> [u32; 2] {
        self.versus
    }

    /// For the test bot: every bubble on screen as (x, y, radius, colour).
    pub fn targets(&self) -> Vec<(f32, f32, f32, Tint)> {
        self.bubbles.iter().map(|b| (b.center().0, b.center().1, b.r, b.tint)).collect()
    }

    /// For the test bot: the centre of the button that starts `mode`, while a
    /// start or results screen is showing.
    pub fn button(&self, mode: Mode) -> Option<(f32, f32)> {
        let b = match (&self.phase, mode) {
            (Phase::Playing, _) => return None,
            (Phase::Over { .. }, _) => &self.modes,
            (Phase::Ready, Mode::Zen | Mode::TwoPlayers) => &self.zen,
            (Phase::Ready, Mode::ColorMatch) => &self.color,
        };
        Some((b.x + b.w / 2.0, b.y + b.h / 2.0))
    }

    /// For the test bot: (bubbles popped, best chain, score).
    pub fn progress(&self) -> (u32, u32, u32) {
        (self.popped, self.best_chain, self.score)
    }

    /// For the test bot: bubbles that floated away unpopped.
    pub fn missed(&self) -> u32 {
        self.missed
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    fn draw_bubbles(&self, g: &mut Shapes) {
        let u = g.unit();
        for bubble in &self.bubbles {
            let (x, y) = bubble.center();
            draw_bubble(g, x, y, bubble.r, bubble.tint, bubble.wobble / 0.3 * (bubble.age * 38.0).sin());
        }
        for burst in &self.bursts {
            let k = burst.age / 0.35;
            let color = rgb(burst.tint.colors().1, 1.0 - k);
            for i in 0..8 {
                let angle = i as f32 * std::f32::consts::FRAC_PI_4;
                let (inner, outer) = (burst.r * (0.75 + 0.5 * k), burst.r * (1.0 + 0.9 * k));
                let (c, s) = (angle.cos(), angle.sin());
                g.line(burst.x + c * inner, burst.y + s * inner, burst.x + c * outer, burst.y + s * outer, 5.0 * u, color);
            }
        }
        for popup in &self.popups {
            let alpha = (0.8 - popup.age).clamp(0.0, 0.3) / 0.3;
            let px = 4.0 * u;
            let width = Shapes::text_width(px, &popup.text) + 20.0 * u;
            g.rrect(popup.x - width / 2.0, popup.y - 8.0 * u, width, 7.0 * px + 16.0 * u, 10.0 * u, rgb(PANEL, 0.7 * alpha));
            g.text_centered(popup.x, popup.y, px, &popup.text, rgb(PAPER, alpha));
        }
    }

    /// Marks each hand: a dot on every fingertip and a ring round the palm, with
    /// the gesture's name beside it in Color match.
    fn draw_hands(&self, g: &mut Shapes, hands: &[HandPose]) {
        let u = g.unit();
        for hand in hands {
            let (color, label, ink) = match (self.mode, hand.gesture) {
                (Mode::ColorMatch, Gesture::Pinch) => (BLUE, Some("PINCH"), 0xFFFFFF),
                (Mode::ColorMatch, Gesture::OpenPalm) => (PINK, Some("OPEN PALM"), PINK_INK),
                _ => (0xFFFFFF, None, INK),
            };
            for &(x, y) in &hand.tips {
                g.circle(x, y, 9.0 * u, rgb(PANEL, 0.6));
                g.circle(x, y, 6.0 * u, rgb(color, 1.0));
            }
            let (x, y) = hand.center;
            g.arc(x, y, 46.0 * u, if label.is_some() { 6.0 } else { 3.0 } * u, 1.0, rgb(color, if label.is_some() { 1.0 } else { 0.7 }));
            if let Some(label) = label {
                let px = 2.5 * u;
                let width = Shapes::text_width(px, label) + 24.0 * u;
                g.rrect(x - width / 2.0, y + 60.0 * u, width, 34.0 * u, 10.0 * u, rgb(color, 1.0));
                g.text_centered(x, y + 77.0 * u - 3.5 * px, px, label, rgb(ink, 1.0));
            }
        }
    }

    fn draw_hud(&self, g: &mut Shapes, input: &Input) {
        let (w, u) = (self.w, g.unit());

        // The camera picture is bright in this game, so the score sits on a panel.
        if self.mode == Mode::TwoPlayers {
            ui::divider(g);
            ui::versus_scores(g, self.versus, None);
        } else {
            let score = self.score.to_string();
            let score_w = Shapes::text_width(10.0 * u, &score).max(150.0 * u);
            g.rrect(28.0 * u, 24.0 * u, score_w + 40.0 * u, 134.0 * u, 20.0 * u, rgb(PANEL, 0.72));
            g.text(48.0 * u, 40.0 * u, 10.0 * u, &score, rgb(PAPER, 1.0));
            let best = self.scores().best().map_or("NO BEST YET".to_string(), |best| format!("BEST {best}"));
            g.text(48.0 * u, 126.0 * u, 2.5 * u, &best, rgb(MUTED, 1.0));
        }

        // Mode and time left.
        let (pill_w, pill_h) = (460.0 * u, 70.0 * u);
        let (px0, py0) = (w / 2.0 - pill_w / 2.0, 36.0 * u);
        g.rrect(px0, py0, pill_w, pill_h, 22.0 * u, rgb(PANEL, 0.8));
        g.text(px0 + 26.0 * u, py0 + 18.0 * u, 3.0 * u, self.mode.name(), rgb(PAPER, 1.0));
        let seconds = self.time_left.ceil() as u32;
        g.text_right(px0 + pill_w - 26.0 * u, py0 + 18.0 * u, 3.0 * u, &format!("{}:{:02}", seconds / 60, seconds % 60), rgb(PAPER, 1.0));
        let (bar_x, bar_w, bar_h) = (px0 + 26.0 * u, pill_w - 52.0 * u, 8.0 * u);
        let left = (self.time_left / ROUND_SECONDS).clamp(0.0, 1.0);
        g.rrect(bar_x, py0 + 50.0 * u, bar_w, bar_h, bar_h / 2.0, rgb(0xFFFFFF, 0.1));
        let color = if self.time_left < 10.0 { 0xFF6B81 } else { 0x3DD9FF };
        g.rrect(bar_x, py0 + 50.0 * u, (bar_w * left).max(bar_h), bar_h, bar_h / 2.0, rgb(color, 1.0));

        if self.mode != Mode::TwoPlayers && self.chain >= 3 && input.now - self.chain_time < CHAIN_GAP {
            g.text_centered(w / 2.0, py0 + pill_h + 16.0 * u, 3.0 * u, &format!("CHAIN {}", self.chain), rgb(0xFFD47A, 1.0));
        }

        if self.mode == Mode::ColorMatch {
            let (kw, kh) = (300.0 * u, 128.0 * u);
            let kx = w - 48.0 * u - kw;
            g.rrect(kx, 36.0 * u, kw, kh, 20.0 * u, rgb(PANEL, 0.8));
            g.text(kx + 20.0 * u, 54.0 * u, 2.0 * u, "GESTURE KEY", rgb(DIM, 1.0));
            for (i, (color, text)) in [(BLUE, "PINCH POPS BLUE"), (PINK, "OPEN PALM POPS PINK")].into_iter().enumerate() {
                let y = 90.0 * u + i as f32 * 34.0 * u;
                g.circle(kx + 30.0 * u, y + 7.0 * u, 9.0 * u, rgb(color, 1.0));
                g.text(kx + 50.0 * u, y, 2.0 * u, text, rgb(PAPER, 1.0));
            }
        }

        ui::tracking_chip(g, input);
        ui::chip(g, true, "ESC = PAUSE", None);
    }

    fn draw_ready(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (self.w, self.h, g.unit());
        g.rect(0.0, 0.0, w, h, rgb(0x080A0E, 0.5));

        for (i, (dx, dy, r, tint)) in [
            (-330.0, 150.0, 46.0, Tint::Pink),
            (-170.0, 110.0, 62.0, Tint::Blue),
            (0.0, 160.0, 50.0, Tint::Pink),
            (170.0, 105.0, 58.0, Tint::Blue),
            (330.0, 150.0, 44.0, Tint::Blue),
        ]
        .into_iter()
        .enumerate()
        {
            let bob = (input.now as f32 * 1.3 + i as f32 * 1.7).sin() * 8.0;
            draw_bubble(g, w / 2.0 + dx * u, (dy + bob) * u, r * u, tint, 0.0);
        }
        g.text_centered(w / 2.0, 250.0 * u, 16.0 * u, "BUBBLE POP", rgb(PAPER, 1.0));
        g.text_centered(w / 2.0, 396.0 * u, 3.5 * u, "POP BUBBLES WITH ANY PART OF YOUR HAND.", rgb(PAPER, 1.0));
        g.text_centered(w / 2.0, 446.0 * u, 2.5 * u, "60 SECONDS   QUICK POPS BUILD A CHAIN   SMALL BUBBLES SCORE MORE", rgb(MUTED, 1.0));

        ui::level_line(g, 492.0 * u, input.level);
        self.choice.draw(g, input);
        if input.players == 2 {
            self.zen.draw(g, "START", 0x3DD9FF, INK);
            g.text_centered(w / 2.0, self.zen.y + self.zen.h + 16.0 * u, 2.5 * u, "PLAYER 1 POPS BLUE ON THE LEFT   PLAYER 2 POPS PINK ON THE RIGHT", rgb(MUTED, 1.0));
        } else {
            self.zen.draw(g, "ZEN", 0x3DD9FF, INK);
            self.color.draw(g, "COLOR MATCH", PINK, PINK_INK);
        }
        let notes = [(&self.zen, "ANY TOUCH POPS", 0), (&self.color, "PINCH = BLUE   OPEN PALM = PINK", 1)];
        for (button, text, index) in notes.into_iter().filter(|_| input.players != 2) {
            let x = button.x + button.w / 2.0;
            g.text_centered(x, button.y + button.h + 14.0 * u, 2.0 * u, text, rgb(MUTED, 1.0));
            if let Some(best) = self.scores[index].best() {
                g.text_centered(x, button.y + button.h + 38.0 * u, 2.0 * u, &format!("BEST {best}"), rgb(0xFFB020, 1.0));
            }
        }

        let hint = if input.players == 2 {
            ("HOLD A HAND ON START, OR PRESS RETURN", MUTED)
        } else if input.cursors.is_empty() {
            ("NO HAND IN VIEW. RAISE A HAND, OR PRESS 1 OR 2.", 0xFFB020)
        } else {
            ("HOLD YOUR FINGER ON A MODE, OR PRESS 1 OR 2", MUTED)
        };
        g.text_centered(w / 2.0, 620.0 * u, 2.2 * u, hint.0, rgb(hint.1, 1.0));
        ui::draw_back(g, &self.library, "LIBRARY");
    }

    fn draw_over(&self, g: &mut Shapes, previous_best: u32) {
        if self.mode == Mode::TwoPlayers {
            ui::draw_versus(g, "BUBBLE POP   TWO PLAYERS   ROUND OVER", self.versus, &[]);
            self.again.draw(g, "PLAY AGAIN", 0x3DD9FF, INK);
            ui::draw_back(g, &self.modes, "START SCREEN");
            return;
        }
        let seen = self.popped + self.missed;
        let caught = if seen > 0 { self.popped * 100 / seen } else { 0 };
        ui::draw_results(
            g,
            &ui::Results {
                heading: &format!("BUBBLE POP   {}   ROUND OVER", self.mode.name()),
                score: self.score,
                previous_best,
                stats: [
                    ("BUBBLES POPPED", self.popped.to_string(), PAPER),
                    ("BEST CHAIN", if self.best_chain > 1 { self.best_chain.to_string() } else { "-".into() }, 0xFFB020),
                    ("CAUGHT", format!("{caught}%"), PAPER),
                ],
                top: self.scores().top(),
                level: self.level,
            },
        );
        self.again.draw(g, "PLAY AGAIN", 0x3DD9FF, INK);
        ui::draw_back(g, &self.modes, "MODES");
    }
}

/// Distance from point `p` to the stretch from `a` to `b`.
fn distance_to_stretch(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length_squared = dx * dx + dy * dy;
    let k = if length_squared > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length_squared).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - dx * k).hypot(p.1 - a.1 - dy * k)
}

/// One bubble: a see-through disc with a bright rim and a glint. `wobble`
/// from -1 to 1 squashes it, for a bubble that was touched but did not pop.
pub fn draw_bubble(g: &mut Shapes, x: f32, y: f32, r: f32, tint: Tint, wobble: f32) {
    let (fill, edge) = tint.colors();
    let (rx, ry) = (r * (1.0 + 0.09 * wobble), r * (1.0 - 0.09 * wobble));
    g.ellipse(x, y, rx, ry, 0.0, rgb(fill, 0.5));
    // The rim, as a ring of short strokes that follow the squash.
    let steps = 40;
    let point = |i: usize| {
        let a = i as f32 / steps as f32 * std::f32::consts::TAU;
        (x + rx * a.cos(), y + ry * a.sin())
    };
    for i in 0..steps {
        let (a, b) = (point(i), point(i + 1));
        g.line(a.0, a.1, b.0, b.1, (r * 0.055).max(2.0), rgb(edge, 1.0));
    }
    g.ellipse(x - 0.36 * r, y - 0.44 * r, 0.24 * r, 0.14 * r, -0.5, rgb(0xFFFFFF, 0.7));
}

impl Game for BubblePop {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        (self.w, self.h) = (w, h);
        let u = h / 900.0;
        self.level = input.level;
        self.scores.iter_mut().for_each(|scores| {
            scores.at(input.level);
        });
        match self.phase {
            Phase::Ready => {
                // LIBRARY, then the two modes, in one row, with the choice
                // of one player or two above them.
                let left = w / 2.0 - (300.0 + 380.0 * 2.0 + ui::BUTTON_GAP * 2.0) * u / 2.0;
                self.library.place(left, 660.0 * u, 300.0 * u, 130.0 * u);
                self.zen.place(left + (300.0 + ui::BUTTON_GAP) * u, 660.0 * u, 380.0 * u, 130.0 * u);
                self.color.place(left + (680.0 + ui::BUTTON_GAP * 2.0) * u, 660.0 * u, 380.0 * u, 130.0 * u);
                self.drift(input.dt);
                self.choice.update(input, w / 2.0, 534.0 * u, h, out);
                if input.players == 2 {
                    ui::place_back_and_main(&mut self.library, &mut self.zen, w / 2.0, 660.0 * u, 380.0 * u, 130.0 * u, h);
                    if self.zen.update(input) || input.confirm {
                        self.begin(Mode::TwoPlayers);
                    } else if self.library.update(input) {
                        out.leave = true;
                        out.sounds.extend(ui::sfx_select());
                    }
                } else if self.zen.update(input) || input.typed == Some('1') || input.confirm {
                    self.begin(Mode::Zen);
                } else if self.color.update(input) || input.typed == Some('2') {
                    self.begin(Mode::ColorMatch);
                } else if self.library.update(input) {
                    out.leave = true;
                    out.sounds.extend(ui::sfx_select());
                }
            }
            Phase::Playing => self.play(input),
            Phase::Over { .. } => {
                ui::place_results_buttons(&mut self.again, &mut self.modes, w, h);
                self.drift(input.dt);
                if self.again.update(input) || input.confirm {
                    self.begin(self.mode);
                } else if self.modes.update(input) {
                    self.bubbles.clear();
                    self.phase = Phase::Ready;
                    self.sounds.extend(ui::sfx_select().map(|s| (s, None)));
                }
            }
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
                self.draw_bubbles(g);
                self.draw_hands(g, &input.hands);
                self.draw_hud(g, input);
            }
            Phase::Over { previous_best } => {
                self.draw_bubbles(g);
                self.draw_over(g, previous_best);
                input.cursors.iter().for_each(|c| draw_pointer(g, c));
            }
        }
    }

    fn camera_brightness(&self) -> f32 {
        // The design doc shows the camera at full brightness here, so you see
        // yourself among the bubbles. It is eased back a touch so they stand out.
        match self.phase {
            Phase::Playing => 0.75,
            _ => 0.2,
        }
    }

    fn in_play(&self) -> bool {
        self.phase == Phase::Playing
    }

    fn open_palm_pauses(&self) -> bool {
        // In Color match an open palm is how you pop pink bubbles.
        self.mode != Mode::ColorMatch
    }

    fn wants_motion(&self) -> bool {
        true
    }
}

arcade_sdk::export_game!(bubble_pop, BubblePop, cover);

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    for (dx, dy, r, tint) in [(-110.0, 8.0, 40.0, Tint::Blue), (-4.0, -6.0, 50.0, Tint::Pink), (104.0, 12.0, 36.0, Tint::Blue)] {
        draw_bubble(g, cx + dx * u, cy + dy * u, r * u, tint, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(now: f64, hands: Vec<HandPose>) -> Input {
        Input { now, dt: 1.0 / 120.0, cursors: Vec::new(), hands, confirm: false, typed: None, fps: 120.0, latency_ms: 80.0, ..Default::default() }
    }

    fn hand_at(x: f32, y: f32, gesture: Gesture) -> HandPose {
        HandPose { id: 1, tips: vec![(x, y - 60.0), (x + 30.0, y - 50.0)], center: (x, y), gesture, size: 0.0, player: 0 }
    }

    /// A game in the middle of a round with one still bubble at (700, 450).
    fn game_with_bubble(mode: Mode, tint: Tint) -> BubblePop {
        let mut game = BubblePop::new(false, 5);
        game.update(&input(0.0, Vec::new()), 1440.0, 900.0, &mut Out::default());
        game.begin(mode);
        game.spawn_in = 100.0;
        game.bubbles.push(Bubble { x: 700.0, y: 450.0, r: 50.0, rise: 0.0, sway: 0.0, sway_rate: 1.0, age: 0.0, tint, wobble: 0.0 });
        game
    }

    #[test]
    fn in_zen_any_touch_pops_and_a_miss_does_not() {
        let mut game = game_with_bubble(Mode::Zen, Tint::Pink);
        let mut out = Out::default();
        game.update(&input(1.0, vec![hand_at(300.0, 450.0, Gesture::None)]), 1440.0, 900.0, &mut out);
        assert_eq!(game.progress().0, 0, "a hand far away should not pop it");
        game.update(&input(1.1, vec![hand_at(900.0, 700.0, Gesture::None)]), 1440.0, 900.0, &mut out);
        assert_eq!(game.progress().0, 0);
        // A fingertip (60 px above the palm) lands inside the bubble.
        game.update(&input(1.2, vec![hand_at(900.0, 700.0, Gesture::None)]), 1440.0, 900.0, &mut out);
        game.update(&input(1.3, vec![hand_at(710.0, 520.0, Gesture::None)]), 1440.0, 900.0, &mut out);
        let (popped, _, score) = game.progress();
        assert_eq!(popped, 1);
        assert!(score > 0);
        assert!(!out.sounds.is_empty(), "a pop should make a sound");
    }

    #[test]
    fn a_hand_passing_through_between_frames_still_pops() {
        let mut game = game_with_bubble(Mode::Zen, Tint::Blue);
        let mut out = Out::default();
        game.update(&input(1.0, vec![hand_at(400.0, 500.0, Gesture::None)]), 1440.0, 900.0, &mut out);
        game.update(&input(1.01, vec![hand_at(1000.0, 500.0, Gesture::None)]), 1440.0, 900.0, &mut out);
        assert_eq!(game.progress().0, 1);
    }

    #[test]
    fn in_color_match_only_the_right_gesture_pops() {
        for (tint, right, wrong) in [(Tint::Blue, Gesture::Pinch, Gesture::OpenPalm), (Tint::Pink, Gesture::OpenPalm, Gesture::Pinch)] {
            let mut game = game_with_bubble(Mode::ColorMatch, tint);
            let mut out = Out::default();
            game.update(&input(1.0, vec![hand_at(700.0, 480.0, wrong)]), 1440.0, 900.0, &mut out);
            game.update(&input(1.1, vec![hand_at(700.0, 480.0, Gesture::None)]), 1440.0, 900.0, &mut out);
            assert_eq!(game.progress().0, 0, "{tint:?} popped with the wrong gesture");
            game.update(&input(1.2, vec![hand_at(700.0, 480.0, right)]), 1440.0, 900.0, &mut out);
            assert_eq!(game.progress().0, 1, "{tint:?} did not pop with the right gesture");
        }
    }

    #[test]
    fn quick_pops_build_a_chain_worth_more() {
        let mut game = game_with_bubble(Mode::Zen, Tint::Blue);
        let mut out = Out::default();
        game.update(&input(1.0, vec![hand_at(700.0, 480.0, Gesture::None)]), 1440.0, 900.0, &mut out);
        let first = game.progress().2;
        game.bubbles.push(Bubble { x: 700.0, y: 450.0, r: 50.0, rise: 0.0, sway: 0.0, sway_rate: 1.0, age: 0.0, tint: Tint::Blue, wobble: 0.0 });
        game.update(&input(1.4, vec![hand_at(700.0, 480.0, Gesture::None)]), 1440.0, 900.0, &mut out);
        let (popped, chain, score) = game.progress();
        assert_eq!((popped, chain), (2, 2));
        assert_eq!(score - first, first + 1, "the second pop of a chain earns one point more");
    }

    /// A motion grid that is still everywhere except around (`x`, `y`).
    fn movement_at(x: f32, y: f32) -> arcade_sdk::Motion {
        let (columns, rows) = (64, 36);
        let mut cells = vec![0.0; columns * rows];
        let (column, row) = ((x / 1440.0 * columns as f32) as usize, (y / 900.0 * rows as f32) as usize);
        cells[row * columns + column] = 1.0;
        arcade_sdk::Motion { columns, rows, cells, w: 1440.0, h: 900.0 }
    }

    #[test]
    fn movement_on_a_bubble_pops_it_in_zen_but_not_in_color_match() {
        for (mode, pops) in [(Mode::Zen, true), (Mode::ColorMatch, false)] {
            let mut game = game_with_bubble(mode, Tint::Blue);
            let mut frame = input(1.0, Vec::new());
            // Movement somewhere else does nothing.
            frame.motion = movement_at(200.0, 200.0);
            game.update(&frame, 1440.0, 900.0, &mut Out::default());
            assert_eq!(game.bubbles.len(), 1);
            frame.motion = movement_at(700.0, 450.0);
            game.update(&frame, 1440.0, 900.0, &mut Out::default());
            assert_eq!(game.bubbles.is_empty(), pops, "{mode:?}");
        }
    }

    #[test]
    fn with_two_players_each_pops_only_their_own_colour_and_scores_apart() {
        let mut game = game_with_bubble(Mode::TwoPlayers, Tint::Blue);
        let mut pink_players_hand = hand_at(700.0, 450.0, Gesture::None);
        pink_players_hand.player = 1;
        game.update(&input(1.0, vec![pink_players_hand]), 1440.0, 900.0, &mut Out::default());
        assert_eq!((game.bubbles.len(), game.versus), (1, [0, 0]));
        game.update(&input(1.1, vec![hand_at(700.0, 450.0, Gesture::None)]), 1440.0, 900.0, &mut Out::default());
        assert!(game.bubbles.is_empty());
        assert!(game.versus[0] > 0 && game.versus[1] == 0);
        assert_eq!(game.score, 0);
    }

    #[test]
    fn a_two_player_round_gives_both_sides_mirror_image_bubbles() {
        let mut game = game_with_bubble(Mode::TwoPlayers, Tint::Blue);
        game.bubbles.clear();
        for _ in 0..20 {
            game.spawn();
        }
        let (blue, pink): (Vec<&Bubble>, Vec<&Bubble>) = game.bubbles.iter().partition(|b| b.tint == Tint::Blue);
        assert_eq!((blue.len(), pink.len()), (20, 20));
        assert!(blue.iter().all(|b| b.x < 720.0) && pink.iter().all(|b| b.x > 720.0));
        for (a, b) in blue.iter().zip(&pink) {
            assert!((a.x + b.x - 1440.0).abs() < 0.01 && a.r == b.r && a.rise == b.rise);
        }
    }


    /// For each mode: the bubbles that float away in a whole round with no
    /// hand in view, the most on screen at once and the smallest, at a level.
    fn floated(level: Level, key: char) -> (u32, usize, f32) {
        let mut game = BubblePop::new(false, 9);
        let at = |now: f64, typed| Input { level, now, typed, dt: 1.0 / 120.0, ..Default::default() };
        game.update(&at(0.0, Some(key)), 1440.0, 900.0, &mut Out::default());
        let (mut most, mut smallest) = (0, f32::MAX);
        for i in 1..(61.0 * 120.0) as usize {
            game.update(&at(i as f64 / 120.0, None), 1440.0, 900.0, &mut Out::default());
            most = most.max(game.bubbles.len());
            smallest = game.bubbles.iter().map(|b| b.r).fold(smallest, f32::min);
        }
        (game.missed(), most, smallest)
    }

    #[test]
    fn kids_has_fewer_bigger_bubbles_and_advanced_more_smaller_ones() {
        for key in ['1', '2'] {
            let (kids, normal, advanced) = (floated(Level::Kids, key), floated(Level::Normal, key), floated(Level::Advanced, key));
            assert!(kids.0 < normal.0 && normal.0 < advanced.0, "mode {key}: {kids:?} {normal:?} {advanced:?}");
            assert!(kids.1 < normal.1 && normal.1 < advanced.1, "mode {key}: {kids:?} {normal:?} {advanced:?}");
            assert!(kids.2 > normal.2 && normal.2 > advanced.2, "mode {key}: {kids:?} {normal:?} {advanced:?}");
        }
    }
}

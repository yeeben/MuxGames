//! Goalie: balls are kicked at the goal from far away and you block them with
//! your hands. A ring shows where each one will arrive, well before it does,
//! so the game is about getting a hand there in time, not about reflexes the
//! camera's delay would spoil. Three goals let in and the round is over.

use arcade_sdk::{Shapes, rgb};
use arcade_sdk::{Game, Input, Level, Out, Pointer, Rng, Sfx, Wave, note};
use arcade_sdk::ui::{self, AMBER, Front, MUTED, PAPER, Phase, Popups, Shell};

// Distances are in screen heights, times in seconds.
const LIVES: u32 = 3;
/// How long a round lasts on Kids, where there are no lives.
pub const KIDS_SECONDS: f32 = 60.0;
/// The ball's size when it reaches the goal line.
const BALL_RADIUS: f32 = 0.065;
const GLOVE_SIZE: f32 = 0.07;
/// A palm this close to where the ball arrives saves it.
const REACH: f32 = 0.125;
/// A ball waits this long on the goal line for a hand that is a touch late.
const GRACE: f32 = 0.1;
/// Seconds a shot takes to arrive: at the start, and at its quickest.
const FLIGHT: (f32, f32) = (1.7, 0.75);
/// Seconds between shots: at the start, and at its shortest.
const GAP: (f32, f32) = (1.9, 0.6);
/// From this many shots faced, two can come at once, one for each hand.
const DOUBLES_FROM: u32 = 8;
const STREAK_BONUS_MOST: u32 = 10;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Coming,
    /// Knocked away by a hand, flying off at this speed.
    Saved { vx: f32, vy: f32 },
    /// Past the hands and into the net.
    In,
}

struct Shot {
    from: (f32, f32),
    to: (f32, f32),
    flight: f32,
    age: f32,
    state: State,
    /// Since it was saved or went in.
    since: f32,
    /// Where it is while flying off after a save.
    at: (f32, f32),
    turn: f32,
    /// Whose it is to save: 0, or 1 for player 2 in a two-player round.
    side: usize,
}

impl Shot {
    /// Where the ball is drawn and how big, while it is coming.
    fn place(&self, h: f32) -> (f32, f32, f32) {
        let p = (self.age / self.flight).min(1.0);
        // Something coming straight at you seems to speed up as it nears.
        let near = p * p;
        let x = self.from.0 + (self.to.0 - self.from.0) * near;
        let y = self.from.1 + (self.to.1 - self.from.1) * near - 4.0 * p * (1.0 - p) * 0.09 * h;
        (x, y, (0.012 + (BALL_RADIUS - 0.012) * near) * h)
    }
}

/// The goal mouth: left, right, top and bottom, in pixels.
fn mouth(w: f32, h: f32) -> (f32, f32, f32, f32) {
    let half = (w * 0.44).min(h * 0.74);
    (w / 2.0 - half, w / 2.0 + half, 0.21 * h, 0.87 * h)
}

/// The numbers that differ between the difficulty levels.
struct Tuning {
    lives: u32,
    /// On Kids there are no lives: a round lasts this many seconds, a goal
    /// costs nothing, and the score is the number of shots blocked.
    timed: Option<f32>,
    /// How near the palm has to be to stop a shot, in screen heights.
    reach: f32,
    /// A shot's seconds in the air: the first, the shortest, and how much
    /// shorter each shot is than the one before.
    flight: (f32, f32, f32),
    /// The same for the seconds between shots.
    gap: (f32, f32, f32),
    /// The shot after which two can come at once, if ever.
    doubles_from: Option<u32>,
}

fn tuning(level: Level) -> Tuning {
    level.pick(
        Tuning { lives: 0, timed: Some(KIDS_SECONDS), reach: 0.165, flight: (2.3, 1.4, 0.02), gap: (2.5, 1.4, 0.03), doubles_from: None },
        Tuning { lives: LIVES, timed: None, reach: REACH, flight: (FLIGHT.0, FLIGHT.1, 0.03), gap: (GAP.0, GAP.1, 0.045), doubles_from: Some(DOUBLES_FROM) },
        Tuning { lives: LIVES, timed: None, reach: 0.11, flight: (1.45, 0.6, 0.035), gap: (1.55, 0.45, 0.05), doubles_from: Some(4) },
    )
}

pub struct Goalie {
    level: Level,
    shell: Shell,
    rng: Rng,
    shots: Vec<Shot>,
    popups: Popups,
    /// How brightly each hand's glove is lit after a save, by hand id.
    glows: Vec<(u32, f32)>,
    next_in: f32,
    /// In a two-player round each player guards half of the goal, the same
    /// shot comes at both, and each has their own lives. Everything below is
    /// kept per player; one player uses the first of each pair.
    two: bool,
    score: [u32; 2],
    lives: [u32; 2],
    faced: [u32; 2],
    saves: [u32; 2],
    streak: [u32; 2],
    best_streak: [u32; 2],
    /// Goals let in, which on Kids cost nothing.
    let_in: [u32; 2],
    /// Seconds into the round.
    clock: f32,
    flash: f32,
}

impl Goalie {
    /// With `saved` false, scores are not read from or written to disk.
    pub fn new(saved: bool, seed: u64) -> Self {
        Self {
            level: Level::Normal,
            shell: Shell::new("goalie", saved).for_one_or_two(),
            rng: Rng::new(seed),
            shots: Vec::new(),
            popups: Popups::default(),
            glows: Vec::new(),
            next_in: 1.2,
            two: false,
            score: [0; 2],
            lives: [LIVES, 0],
            faced: [0; 2],
            saves: [0; 2],
            streak: [0; 2],
            best_streak: [0; 2],
            let_in: [0; 2],
            clock: 0.0,
            flash: 0.0,
        }
    }

    fn begin(&mut self, players: u8) {
        self.shots.clear();
        self.popups.clear();
        self.two = players == 2;
        (self.next_in, self.flash) = (1.2, 0.0);
        // In a timed round nobody goes out: a "life" only says who is playing.
        let t = tuning(self.level);
        let lives = if t.timed.is_some() { 1 } else { t.lives };
        self.lives = [lives, if self.two { lives } else { 0 }];
        (self.score, self.faced, self.saves, self.streak, self.best_streak) = ([0; 2], [0; 2], [0; 2], [0; 2], [0; 2]);
        (self.let_in, self.clock) = ([0; 2], 0.0);
    }

    /// For the test bot: each ball still coming as (x and y where it will
    /// arrive, seconds until it does).
    pub fn targets(&self) -> Vec<(f32, f32, f32)> {
        self.shots
            .iter()
            .filter(|s| s.state == State::Coming)
            .map(|s| (s.to.0, s.to.1, s.flight - s.age))
            .collect()
    }

    /// Both players' scores in a two-player round.
    pub fn versus(&self) -> [u32; 2] {
        self.score
    }

    /// For the test bot: the centre of the button that starts a round, if one is showing.
    pub fn button(&self) -> Option<(f32, f32)> {
        self.shell.button()
    }

    /// For the test bot: seconds into the round.
    pub fn clock(&self) -> f32 {
        self.clock
    }

    /// For the test bot: (saves, best streak, shots faced, lives, score).
    pub fn progress(&self) -> (u32, u32, u32, u32, u32) {
        (self.saves[0], self.best_streak[0], self.faced[0], self.lives[0], self.score[0])
    }

    fn kick(&mut self, to: (f32, f32), flight: f32, w: f32, h: f32, out: &mut Out) {
        // In a two-player round the half of the goal it is aimed at says whose it is.
        let side = if self.two && to.0 > w / 2.0 { 1 } else { 0 };
        let (_, _, top, bottom) = mouth(w, h);
        let from = (w / 2.0 + self.rng.range(-0.08, 0.08) * h, top + (bottom - top) * 0.45);
        self.shots.push(Shot { from, to, flight, age: 0.0, state: State::Coming, since: 0.0, at: to, turn: 0.0, side });
        self.faced[side] += 1;
        out.play_at(Sfx::new(Wave::Sine, 160.0, 60.0, 0.12, 0.32), to.0, w);
        out.play_at(Sfx::new(Wave::Noise, 700.0, 300.0, 0.05, 0.16), to.0, w);
    }

    /// Kicks the next shot, or two at once later in a round.
    fn launch(&mut self, w: f32, h: f32, out: &mut Out) {
        let (left, right, top, bottom) = mouth(w, h);
        let r = BALL_RADIUS * h;
        let faced = self.faced[0].max(self.faced[1]);
        let t = tuning(self.level);
        let double = !self.two && t.doubles_from.is_some_and(|from| faced >= from && self.rng.unit() < (0.15 + 0.03 * (faced - from) as f32).min(0.5));
        let faced = faced as f32;
        let flight = (t.flight.0 - t.flight.2 * faced).max(t.flight.1);
        let middle = (left + right) / 2.0;
        if self.two {
            // One at player 1's half, and its mirror image at player 2's, to
            // whoever is still in.
            let to = (self.rng.range(left + r, middle - 1.5 * r), self.rng.range(top + r, bottom - r));
            if self.lives[0] > 0 {
                self.kick(to, flight, w, h, out);
            }
            if self.lives[1] > 0 {
                self.kick((2.0 * middle - to.0, to.1), flight, w, h, out);
            }
        } else if double {
            // One in each half of the goal, so each hand can take one.
            for (x0, x1) in [(left + r, middle - 2.0 * r), (middle + 2.0 * r, right - r)] {
                let to = (self.rng.range(x0, x1), self.rng.range(top + r, bottom - r));
                self.kick(to, flight + 0.15, w, h, out);
            }
        } else {
            let to = (self.rng.range(left + r, right - r), self.rng.range(top + r, bottom - r));
            self.kick(to, flight, w, h, out);
        }
        self.next_in = (t.gap.0 - t.gap.2 * faced).max(t.gap.1) + self.rng.range(0.0, 0.3) + if double { 0.3 } else { 0.0 };
    }

    fn glow(&self, id: u32) -> f32 {
        self.glows.iter().find(|g| g.0 == id).map_or(0.0, |g| g.1)
    }
}

impl Game for Goalie {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        self.level = input.level;
        if self.shell.menus(input, w, h, out) {
            self.begin(input.players);
        }
        self.popups.update(input.dt, h);
        self.flash = (self.flash - input.dt * 2.5).max(0.0);
        self.glows.iter_mut().for_each(|g| g.1 -= input.dt * 3.0);
        self.glows.retain(|g| g.1 > 0.0);
        if !self.shell.playing() {
            return;
        }
        let dt = input.dt.min(0.05);
        let u = h / 900.0;
        let timed = tuning(self.level).timed;
        self.clock += dt;

        self.next_in -= dt;
        if self.next_in <= 0.0 {
            self.launch(w, h, out);
        }

        let mut shots = std::mem::take(&mut self.shots);
        let two = self.two;
        let reach = tuning(self.level).reach;
        for shot in &mut shots {
            let side = shot.side;
            shot.turn += dt * 7.0;
            match shot.state {
                State::Coming => {
                    shot.age += dt;
                    if shot.age < shot.flight {
                        continue;
                    }
                    let blocker = input.cursors.iter().filter(|c| !two || c.player as usize == side).find(|c| (c.x - shot.to.0).hypot(c.y - shot.to.1) < reach * h);
                    if let Some(hand) = blocker {
                        // Knocked away from the hand, and upwards.
                        let (dx, dy) = (shot.to.0 - hand.x, shot.to.1 - hand.y);
                        let away = if dx.abs() + dy.abs() > 1.0 { dx.signum() } else { self.rng.range(-1.0, 1.0) };
                        shot.state = State::Saved { vx: away * 0.5 * h, vy: -0.7 * h };
                        self.saves[side] += 1;
                        // On Kids the score is simply how many were blocked.
                        let points = if timed.is_some() { 1 } else { 10 + self.streak[side].min(STREAK_BONUS_MOST) };
                        self.streak[side] += 1;
                        self.best_streak[side] = self.best_streak[side].max(self.streak[side]);
                        self.score[side] += points;
                        self.popups.add(shot.to.0, shot.to.1 - 110.0 * u, format!("+{points}"), PAPER);
                        self.glows.retain(|g| g.0 != hand.id);
                        self.glows.push((hand.id, 1.0));
                        // A slap, and a note that climbs with the streak.
                        let pitch = (self.streak[side].min(12) as f32 - 1.0) - 5.0;
                        out.play_at(Sfx::new(Wave::Noise, 1800.0, 500.0, 0.08, 0.34), shot.to.0, w);
                        out.play_at(Sfx::new(Wave::Triangle, note(pitch), note(pitch + 5.0), 0.14, 0.24), shot.to.0, w);
                    } else if shot.age >= shot.flight + GRACE {
                        shot.state = State::In;
                        self.let_in[side] += 1;
                        if timed.is_none() {
                            self.lives[side] = self.lives[side].saturating_sub(1);
                        }
                        self.streak[side] = 0;
                        self.flash = 1.0;
                        self.popups.add(shot.to.0, shot.to.1 - 110.0 * u, "GOAL", 0xFF6B81);
                        // The referee's whistle, and a thud in the net.
                        out.play(Sfx::new(Wave::Square, 1900.0, 1850.0, 0.32, 0.1));
                        out.play_at(Sfx::new(Wave::Sine, 120.0, 50.0, 0.4, 0.34), shot.to.0, w);
                    }
                }
                State::Saved { vx, vy } => {
                    shot.since += dt;
                    shot.at = (shot.at.0 + vx * dt, shot.at.1 + vy * dt);
                    shot.state = State::Saved { vx, vy: vy + 2.2 * h * dt };
                }
                State::In => shot.since += dt,
            }
        }
        shots.retain(|shot| shot.since < 0.6);
        self.shots = shots;

        if self.lives == [0; 2] || timed.is_some_and(|seconds| self.clock >= seconds) {
            self.shots.clear();
            if self.two {
                self.shell.finish_versus(out);
            } else {
                self.shell.finish(self.score[0], out);
            }
        }
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());
        match self.shell.phase {
            Phase::Ready => {
                let t = tuning(input.level);
                let rules = match t.timed {
                    Some(seconds) => format!("A RING SHOWS WHERE EACH BALL WILL ARRIVE   HOW MANY CAN YOU BLOCK IN {seconds} SECONDS?"),
                    None => format!("A RING SHOWS WHERE EACH BALL WILL ARRIVE   {} GOALS AND YOU ARE OUT", t.lives),
                };
                let front = Front { title: "GOALIE", tagline: "BLOCK EVERY SHOT WITH YOUR HANDS.", rules: &rules };
                self.shell.draw_ready(g, input, &front);
                draw_glove(g, w / 2.0 - 190.0 * u, 150.0 * u, 58.0 * u, 0.0);
                draw_soccer_ball(g, w / 2.0, 140.0 * u, 62.0 * u, 0.3, 1.0);
                draw_glove(g, w / 2.0 + 190.0 * u, 150.0 * u, 58.0 * u, 0.0);
            }
            Phase::Playing => {
                draw_goal(g);
                // Balls still far away go behind the gloves; the rings go under everything.
                for shot in self.shots.iter().filter(|s| s.state == State::Coming) {
                    let p = (shot.age / shot.flight).min(1.0);
                    let r = BALL_RADIUS * h;
                    g.circle(shot.to.0, shot.to.1, r, rgb(AMBER, 0.14));
                    g.arc(shot.to.0, shot.to.1, r * (1.0 + 1.6 * (1.0 - p)), 6.0 * u, 1.0, rgb(AMBER, 0.95));
                    g.arc(shot.to.0, shot.to.1, r, 3.0 * u, 1.0, rgb(PAPER, 0.5));
                }
                for shot in &self.shots {
                    let fade = 1.0 - (shot.since / 0.6).clamp(0.0, 1.0);
                    match shot.state {
                        State::Coming => {
                            let (x, y, r) = shot.place(h);
                            draw_soccer_ball(g, x, y, r, shot.turn, 1.0);
                        }
                        State::Saved { .. } => draw_soccer_ball(g, shot.at.0, shot.at.1, BALL_RADIUS * h, shot.turn, fade),
                        // Into the net: smaller and fainter.
                        State::In => draw_soccer_ball(g, shot.to.0, shot.to.1, BALL_RADIUS * h * (0.6 + 0.4 * fade), shot.turn, fade),
                    }
                }
                for c in &input.cursors {
                    draw_glove(g, c.x, c.y, GLOVE_SIZE * h * tuning(self.level).reach / REACH, self.glow(c.id));
                }
                ui::hurt_flash(g, self.flash);
                self.popups.draw(g);
                let timed = tuning(self.level).timed;
                if self.two {
                    ui::divider(g);
                    ui::versus_scores(g, self.score, timed.is_none().then(|| (self.lives, tuning(self.level).lives)));
                    for side in (0..2).filter(|&side| self.lives[side] == 0) {
                        g.text_centered(w * (0.25 + 0.5 * side as f32), h * 0.45, 8.0 * u, "OUT", rgb(ui::PLAYER_COLORS[side], 0.9));
                    }
                } else {
                    self.shell.draw_score(g, self.score[0]);
                    if timed.is_none() {
                        ui::hearts(g, self.lives[0], tuning(self.level).lives);
                    }
                }
                // On Kids the clock is at the top, and the hints go under it.
                let top = if let Some(seconds) = timed {
                    ui::timer_bar(g, seconds - self.clock, seconds);
                    90.0 * u
                } else {
                    0.0
                };
                if self.streak[0] >= 3 && !self.two {
                    g.text_centered(w / 2.0, top + 40.0 * u, 5.0 * u, &format!("{} SAVES IN A ROW", self.streak[0]), rgb(AMBER, 1.0));
                } else if input.cursors.is_empty() {
                    g.text_centered(w / 2.0, top + 44.0 * u, 3.0 * u, "RAISE YOUR HANDS", rgb(AMBER, 1.0));
                } else if self.saves == [0; 2] {
                    g.text_centered(w / 2.0, top + 44.0 * u, 3.0 * u, "GET A HAND TO THE RING BEFORE THE BALL", rgb(MUTED, 1.0));
                }
                ui::tracking_chip(g, input);
                ui::chip(g, true, "ESC = PAUSE", None);
            }
            Phase::Over { .. } => {
                if self.two {
                    let rows = [
                        ("SAVES", self.saves.map(|n| n.to_string())),
                        ("BEST RUN", self.best_streak.map(|n| n.to_string())),
                        ("GOALS LET IN", self.let_in.map(|n| n.to_string())),
                    ];
                    self.shell.draw_versus(g, input, "GOALIE   TWO PLAYERS   ROUND OVER", self.score, &rows);
                    return;
                }
                let stats = [
                    ("SAVES", self.saves[0].to_string(), PAPER),
                    ("BEST RUN", self.best_streak[0].to_string(), AMBER),
                    ("GOALS LET IN", self.let_in[0].to_string(), PAPER),
                ];
                self.shell.draw_over(g, input, "GOALIE   ROUND OVER", self.score[0], stats);
            }
        }
    }

    fn camera_brightness(&self) -> f32 {
        if self.shell.playing() { 0.55 } else { 0.2 }
    }

    fn pointer(&self) -> Pointer {
        Pointer::Palm
    }

    fn in_play(&self) -> bool {
        self.shell.playing()
    }

    fn open_palm_pauses(&self) -> bool {
        // This game is played with open palms, so they cannot also mean "pause".
        false
    }
}

/// The goal: a faint net, two posts, a crossbar and the goal line.
fn draw_goal(g: &mut Shapes) {
    let (w, h, u) = (g.w, g.h, g.unit());
    let (left, right, top, bottom) = mouth(w, h);
    let step = 0.085 * h;
    let net = rgb(0xFFFFFF, 0.03);
    let mut x = left + step;
    while x < right - step * 0.5 {
        g.rect(x - 1.5 * u, top, 3.0 * u, bottom - top, net);
        x += step;
    }
    let mut y = top + step;
    while y < bottom - step * 0.5 {
        g.rect(left, y - 1.5 * u, right - left, 3.0 * u, net);
        y += step;
    }
    let post = 14.0 * u;
    let white = rgb(0xF5F7FA, 0.9);
    g.rrect(left - post, top - post, post, bottom - top + post, post / 2.0, white);
    g.rrect(right, top - post, post, bottom - top + post, post / 2.0, white);
    g.rrect(left - post, top - post, right - left + post * 2.0, post, post / 2.0, white);
    g.rect(left - post * 3.0, bottom, right - left + post * 6.0, 4.0 * u, rgb(0xF5F7FA, 0.45));
}

/// A football: white with dark patches that turn with `turn`.
pub fn draw_soccer_ball(g: &mut Shapes, x: f32, y: f32, r: f32, turn: f32, alpha: f32) {
    let dark = rgb(0x1B2028, alpha);
    g.circle(x, y, r, dark);
    g.circle(x, y, r * 0.93, rgb(0xF5F7FA, alpha));
    g.circle(x, y, r * 0.27, dark);
    for i in 0..5 {
        let angle = turn + i as f32 * std::f32::consts::TAU / 5.0;
        g.circle(x + angle.cos() * r * 0.68, y + angle.sin() * r * 0.68, r * 0.19, dark);
    }
}

/// A goalkeeper's glove with its palm centred on (`x`, `y`). `glow` lights it after a save.
pub fn draw_glove(g: &mut Shapes, x: f32, y: f32, s: f32, glow: f32) {
    if glow > 0.0 {
        g.circle(x, y - s * 0.2, s * 1.7, rgb(0xFFFFFF, 0.22 * glow));
    }
    let (main, pale, cuff) = (rgb(0xFFC53D, 1.0), rgb(0xFFE08A, 1.0), rgb(0xE5383B, 1.0));
    for finger in 0..4 {
        let fx = x + (finger as f32 - 1.5) * s * 0.42;
        // The middle fingers are longer.
        let length = if finger == 1 || finger == 2 { 1.0 } else { 0.86 };
        g.rrect(fx - s * 0.18, y - s * (0.4 + 0.75 * length), s * 0.36, s * length, s * 0.18, main);
    }
    g.rrect(x - s * 0.84, y - s * 0.5, s * 1.68, s * 1.2, s * 0.3, main);
    g.rrect(x - s * 0.5, y - s * 0.22, s, s * 0.62, s * 0.2, pale);
    g.rrect(x - s * 0.7, y + s * 0.74, s * 1.4, s * 0.3, s * 0.1, cuff);
}

arcade_sdk::export_game!(goalie, Goalie, cover);

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    draw_glove(g, cx - 110.0 * u, cy + 10.0 * u, 38.0 * u, 0.0);
    draw_soccer_ball(g, cx, cy, 44.0 * u, 0.3, 1.0);
    draw_glove(g, cx + 110.0 * u, cy + 10.0 * u, 38.0 * u, 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcade_sdk::Cursor;

    const W: f32 = 1440.0;
    const H: f32 = 900.0;
    const DT: f32 = 1.0 / 120.0;

    fn frame(cursors: Vec<Cursor>, confirm: bool) -> Input {
        Input { now: 0.0, dt: DT, cursors, hands: Vec::new(), confirm, typed: None, fps: 120.0, latency_ms: 85.0, ..Default::default() }
    }

    /// Starts a round and plays `seconds` of it. With `block`, a palm goes
    /// straight to wherever the next ball will arrive.
    fn play(game: &mut Goalie, seconds: f32, block: bool) {
        game.update(&frame(Vec::new(), true), W, H, &mut Out::default());
        for _ in 0..(seconds / DT) as usize {
            let next = game.targets().into_iter().min_by(|a, b| a.2.total_cmp(&b.2));
            let cursors = match next {
                Some((x, y, _)) if block => vec![Cursor { player: 0, id: 1, x, y }],
                _ => Vec::new(),
            };
            game.update(&frame(cursors, false), W, H, &mut Out::default());
        }
    }

    #[test]
    fn a_hand_where_the_ball_arrives_saves_it() {
        let mut game = Goalie::new(false, 5);
        play(&mut game, 12.0, true);
        let (saves, best_streak, faced, lives, score) = game.progress();
        assert!(saves >= 4, "only {saves} saves in 12 seconds");
        assert_eq!(lives, LIVES);
        assert_eq!(best_streak, saves);
        assert!(faced >= saves);
        // 10 for the first, then one more for each save in the run.
        assert_eq!(score, (0..saves).map(|i| 10 + i.min(STREAK_BONUS_MOST)).sum::<u32>());
    }

    #[test]
    fn with_no_hands_three_goals_end_the_round() {
        let mut game = Goalie::new(false, 5);
        play(&mut game, 12.0, false);
        let (saves, _, faced, lives, score) = game.progress();
        assert_eq!((saves, lives, score), (0, 0, 0));
        assert!((3..=4).contains(&faced), "{faced} shots faced");
        assert!(matches!(game.shell.phase, Phase::Over { .. }));
    }

    #[test]
    fn a_hand_far_from_the_ring_lets_the_goal_in() {
        let mut game = Goalie::new(false, 5);
        game.update(&frame(Vec::new(), true), W, H, &mut Out::default());
        game.next_in = 1000.0;
        game.kick((400.0, 400.0), 1.0, W, H, &mut Out::default());
        let far = Cursor { player: 0, id: 1, x: 400.0 + REACH * H + 20.0, y: 400.0 };
        for _ in 0..(1.5 / DT) as usize {
            game.update(&frame(vec![far], false), W, H, &mut Out::default());
        }
        assert_eq!(game.progress(), (0, 0, 1, LIVES - 1, 0));
    }

    #[test]
    fn a_hand_that_arrives_a_touch_late_still_saves() {
        let mut game = Goalie::new(false, 5);
        game.update(&frame(Vec::new(), true), W, H, &mut Out::default());
        game.next_in = 1000.0;
        game.kick((400.0, 400.0), 1.0, W, H, &mut Out::default());
        for step in 0..(1.5 / DT) as usize {
            // The hand gets there 0.05 seconds after the ball.
            let cursors = if step as f32 * DT > 1.05 { vec![Cursor { player: 0, id: 1, x: 400.0, y: 400.0 }] } else { Vec::new() };
            game.update(&frame(cursors, false), W, H, &mut Out::default());
        }
        assert_eq!(game.progress().0, 1);
    }

    #[test]
    fn with_two_players_each_guards_their_own_half_and_the_round_lasts_until_both_are_out() {
        let mut game = Goalie::new(false, 5);
        let mut start = frame(Vec::new(), true);
        start.players = 2;
        game.update(&start, W, H, &mut Out::default());
        let mut both_in_play = false;
        for step in 0..(40.0 / DT) as usize {
            // Player 1 blocks every ball on their half for 20 seconds, then
            // stops. Player 2 never plays. A stray hand of player 1's sits on
            // player 2's ball, and must not count.
            let coming = game.shots.iter().filter(|s| s.state == State::Coming);
            let mut cursors: Vec<Cursor> = coming.clone().filter(|s| s.side == 1).map(|s| Cursor { player: 0, id: 2, x: s.to.0, y: s.to.1 }).collect();
            if step as f32 * DT < 20.0 {
                cursors.extend(coming.filter(|s| s.side == 0).map(|s| Cursor { player: 0, id: 1, x: s.to.0, y: s.to.1 }));
            }
            // The two shots are mirror images across the middle of the goal.
            if let [a, b] = game.shots.as_slice() {
                both_in_play |= a.side != b.side && (a.to.0 + b.to.0 - W).abs() < 0.01 && a.to.1 == b.to.1;
            }
            let mut input = frame(cursors, false);
            input.players = 2;
            game.update(&input, W, H, &mut Out::default());
            if step as f32 * DT > 12.0 && step as f32 * DT < 19.0 {
                // Player 2 went out early; player 1 plays on alone.
                assert_eq!((game.lives, game.shell.playing()), ([LIVES, 0], true));
            }
        }
        assert!(both_in_play);
        assert!(game.saves[0] >= 5 && game.score[0] > 0);
        assert_eq!((game.saves[1], game.score[1], game.lives), (0, 0, [0, 0]));
        assert!(matches!(game.shell.phase, Phase::Over { .. }));
    }


    /// How long a round lasts at a level with nobody in goal, and how many
    /// goals went in.
    fn unguarded(level: Level) -> (f32, u32) {
        let mut game = Goalie::new(false, 4);
        game.update(&Input { level, confirm: true, dt: DT, ..Default::default() }, W, H, &mut Out::default());
        let mut seconds = 0.0;
        while game.shell.playing() && seconds < 120.0 {
            game.update(&Input { level, dt: DT, ..Default::default() }, W, H, &mut Out::default());
            seconds += DT;
        }
        (seconds, game.let_in[0])
    }

    #[test]
    fn kids_play_against_the_clock_with_no_lives_and_advanced_has_faster_shots() {
        let (kids, normal, advanced) = (unguarded(Level::Kids), unguarded(Level::Normal), unguarded(Level::Advanced));
        // On Kids goals cost nothing: the round runs its minute however many go in.
        assert!((kids.0 - KIDS_SECONDS).abs() < 0.1 && kids.1 > LIVES + 5, "{kids:?}");
        assert_eq!((normal.1, advanced.1), (LIVES, LIVES));
        assert!(advanced.0 < normal.0, "{advanced:?} {normal:?}");
        // Two at once never comes on Kids, and a palm reaches further there.
        assert!(tuning(Level::Kids).doubles_from.is_none());
        assert!(tuning(Level::Kids).reach > REACH && tuning(Level::Advanced).reach < REACH);
    }

    #[test]
    fn on_kids_the_score_is_how_many_shots_were_blocked() {
        let mut game = Goalie::new(false, 4);
        game.update(&Input { level: Level::Kids, confirm: true, dt: DT, ..Default::default() }, W, H, &mut Out::default());
        // A palm on every ring for the first half minute, then nobody in goal.
        while game.shell.playing() {
            let cursors = game.targets().first().filter(|_| game.clock < 30.0).map(|t| vec![Cursor { player: 0, id: 1, x: t.0, y: t.1 }]).unwrap_or_default();
            game.update(&Input { level: Level::Kids, dt: DT, cursors, ..Default::default() }, W, H, &mut Out::default());
        }
        let (saves, best, faced, _, score) = game.progress();
        assert!(saves >= 10 && score == saves && best == saves, "{:?}", game.progress());
        // A ball may still have been in the air when the time ran out.
        assert!(faced - saves - game.let_in[0] <= 1);
        assert!(game.let_in[0] >= 8, "{} went in once nobody was in goal", game.let_in[0]);
        assert!((game.clock - KIDS_SECONDS).abs() < 0.1);
    }
}

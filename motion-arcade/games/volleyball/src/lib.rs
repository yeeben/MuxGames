//! Volleyball: keep the balls in the air with your palms for 60 seconds.
//! Each touch of a ball in a row is worth more than the last; a ball that
//! reaches the floor starts its count again and is served back in from the
//! top. More balls join as the round goes on.
//!
//! A bounce is deliberately not true physics. Any touch sends the ball back
//! up at a set speed, steered by where on the palm it landed, so the game
//! stays playable with a camera that sees the hand a tenth of a second late.

use arcade_sdk::{Shapes, rgb};
use arcade_sdk::{Game, Input, Level, Out, Pointer, Rng, Sfx, Wave, distance_to_stretch, note};
use arcade_sdk::ui::{self, AMBER, CYAN, Front, MUTED, PAPER, Phase, Popups, Shell};

// Distances are in screen heights, times in seconds.
const ROUND_SECONDS: f32 = 60.0;
const GRAVITY: f32 = 0.8;
/// How fast a ball leaves a palm, upwards. With `GRAVITY` this sends it 0.45
/// of the screen high and gives about 2.1 seconds before it is back.
const BOUNCE: f32 = 0.85;
const BALL_RADIUS: f32 = 0.05;
const PAD_RADIUS: f32 = 0.075;
/// The first touch of a ball is worth `POINTS`, the next `POINTS` more, and
/// so on, up to `MOST_POINTS` a touch.
const POINTS: u32 = 10;
const MOST_POINTS: u32 = 100;
/// How long a dropped ball takes to be served back in.
const SERVE_WAIT: f32 = 1.2;
/// A second ball joins after this many bounces in a round, then a third.
const MORE_BALLS_AFTER: [u32; 2] = [10, 30];
/// Everything runs this much faster by the time `FASTEST_AFTER` bounces are made.
const FASTEST: f32 = 1.25;
const FASTEST_AFTER: u32 = 80;
/// Each ball's panel colours.
const COLORS: [(u32, u32); 3] = [(0x2F6BFF, 0xFFC531), (0xE5383B, 0x2F6BFF), (0x1FB57A, 0xFFC531)];

struct Ball {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    turn: f32,
    /// Seconds until it drops in. Until then a marker shows where.
    wait: f32,
    /// Seconds until a palm can bounce it again.
    rest: f32,
    color: usize,
    /// Whose it is: 0, or 1 for player 2's in a two-player round.
    side: usize,
    /// Touches in a row since it was last served.
    touches: u32,
}

struct Hand {
    id: u32,
    x: f32,
    y: f32,
    /// Where it was on the previous frame.
    from: (f32, f32),
    vx: f32,
    vy: f32,
    glow: f32,
    player: usize,
}

/// The numbers that differ between the difficulty levels.
struct Tuning {
    /// The palm's size, in screen heights.
    pad: f32,
    /// How fast everything moves as a round starts, and by the time
    /// `FASTEST_AFTER` bounces are made. 1 is the pace the game was made at.
    pace: (f32, f32),
    /// The bounce counts at which one more ball joins.
    more_balls_after: &'static [u32],
}

fn tuning(level: Level) -> Tuning {
    level.pick(
        Tuning { pad: 0.1, pace: (0.78, 0.9), more_balls_after: &[25] },
        Tuning { pad: PAD_RADIUS, pace: (1.0, FASTEST), more_balls_after: &MORE_BALLS_AFTER },
        Tuning { pad: 0.065, pace: (1.12, 1.45), more_balls_after: &[5, 15] },
    )
}

pub struct Volleyball {
    level: Level,
    shell: Shell,
    rng: Rng,
    balls: Vec<Ball>,
    hands: Vec<Hand>,
    popups: Popups,
    time_left: f32,
    /// In a two-player round each player has a half of the screen with a net
    /// between, and their own balls and score. Everything below is kept per
    /// player; one player uses the first of each pair.
    two: bool,
    score: [u32; 2],
    bounces: [u32; 2],
    /// The most touches one ball has had in a row.
    best_rally: [u32; 2],
    drops: [u32; 2],
    most_balls: [u32; 2],
    flash: f32,
    colors_used: usize,
}

impl Volleyball {
    /// With `saved` false, scores are not read from or written to disk.
    pub fn new(saved: bool, seed: u64) -> Self {
        Self {
            level: Level::Normal,
            shell: Shell::new("volleyball", saved).for_one_or_two(),
            rng: Rng::new(seed),
            balls: Vec::new(),
            hands: Vec::new(),
            popups: Popups::default(),
            time_left: ROUND_SECONDS,
            two: false,
            score: [0; 2],
            bounces: [0; 2],
            best_rally: [0; 2],
            drops: [0; 2],
            most_balls: [0; 2],
            flash: 0.0,
            colors_used: 0,
        }
    }

    fn begin(&mut self, players: u8) {
        self.balls.clear();
        self.popups.clear();
        self.two = players == 2;
        self.time_left = ROUND_SECONDS;
        (self.score, self.bounces, self.best_rally, self.drops, self.most_balls) = ([0; 2], [0; 2], [0; 2], [0; 2], [0; 2]);
        (self.flash, self.colors_used) = (0.0, 0);
    }

    /// How much faster than at the start everything moves on one player's side.
    fn pace(&self, side: usize) -> f32 {
        let (start, fastest) = tuning(self.level).pace;
        start + (fastest - start) * self.bounces[side].min(FASTEST_AFTER) as f32 / FASTEST_AFTER as f32
    }

    /// The left and right walls of one player's side.
    fn walls(&self, side: usize, w: f32) -> (f32, f32) {
        match (self.two, side) {
            (false, _) => (0.0, w),
            (true, 0) => (0.0, w / 2.0),
            (true, _) => (w / 2.0, w),
        }
    }

    /// For the test bot: gravity now, in pixels per second squared.
    pub fn gravity(&self, h: f32) -> f32 {
        GRAVITY * h * self.pace(0) * self.pace(0)
    }

    /// For the test bot: each ball in play as (x, y, x speed, y speed).
    pub fn targets(&self) -> Vec<(f32, f32, f32, f32)> {
        self.balls.iter().map(|b| (b.x, b.y, b.vx, b.vy)).collect()
    }

    /// Both players' scores in a two-player round.
    pub fn versus(&self) -> [u32; 2] {
        self.score
    }

    /// For the test bot: the centre of the button that starts a round, if one is showing.
    pub fn button(&self) -> Option<(f32, f32)> {
        self.shell.button()
    }

    /// For the test bot: (bounces, most touches on one ball in a row, most
    /// balls at once, balls dropped, score).
    pub fn progress(&self) -> (u32, u32, u32, u32, u32) {
        (self.bounces[0], self.best_rally[0], self.most_balls[0], self.drops[0], self.score[0])
    }

    fn track_hands(&mut self, input: &Input, h: f32) {
        let dt = input.dt.max(1e-4);
        let hands = input
            .cursors
            .iter()
            .map(|c| {
                // A hand that jumps most of the way across the screen was
                // lost and found again; it did not sweep through the gap.
                match self.hands.iter().find(|old| old.id == c.id && (old.x - c.x).hypot(old.y - c.y) < 0.3 * h) {
                    Some(old) => Hand {
                        id: c.id,
                        x: c.x,
                        y: c.y,
                        from: (old.x, old.y),
                        vx: old.vx + ((c.x - old.x) / dt - old.vx) * 0.3,
                        vy: old.vy + ((c.y - old.y) / dt - old.vy) * 0.3,
                        glow: (old.glow - dt * 4.0).max(0.0),
                        player: c.player as usize % 2,
                    },
                    None => Hand { id: c.id, x: c.x, y: c.y, from: (c.x, c.y), vx: 0.0, vy: 0.0, glow: 0.0, player: c.player as usize % 2 },
                }
            })
            .collect();
        self.hands = hands;
    }

    fn add_ball(&mut self, side: usize, w: f32, h: f32, out: &mut Out) {
        let (left, right) = self.walls(side, w);
        let x = left + (right - left) * self.rng.range(0.3, 0.7);
        self.balls.push(Ball {
            x,
            y: -BALL_RADIUS * h,
            vx: self.rng.range(-0.08, 0.08) * h,
            vy: 0.0,
            turn: 0.0,
            wait: 1.0,
            rest: 0.0,
            color: self.colors_used,
            side,
            touches: 0,
        });
        self.colors_used += 1;
        out.play_at(Sfx::new(Wave::Triangle, note(7.0), note(7.0), 0.1, 0.2), x, w);
        out.play_at(Sfx::new(Wave::Triangle, note(12.0), note(12.0), 0.16, 0.2).after(0.1), x, w);
    }
}

impl Game for Volleyball {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        self.level = input.level;
        if self.shell.menus(input, w, h, out) {
            self.begin(input.players);
        }
        self.track_hands(input, h);
        self.popups.update(input.dt, h);
        self.flash = (self.flash - input.dt * 2.5).max(0.0);
        if !self.shell.playing() {
            return;
        }
        let dt = input.dt.min(0.05);
        let seconds_before = self.time_left.ceil();
        self.time_left -= dt;
        if self.time_left <= 0.0 {
            self.balls.clear();
            if self.two {
                self.shell.finish_versus(out);
            } else {
                self.shell.finish(self.score[0], out);
            }
            return;
        }
        if self.time_left.ceil() < seconds_before && self.time_left < 5.0 {
            out.play(ui::sfx_tick());
        }
        let (ball_r, reach) = (BALL_RADIUS * h, (BALL_RADIUS + tuning(self.level).pad) * h);
        let sides = if self.two { 2 } else { 1 };
        // Each side's pace, walls and balls in play, as the frame begins.
        let pace = [self.pace(0), self.pace(1)];
        let walls = [self.walls(0, w), self.walls(1, w)];

        for ball in &mut self.balls {
            if ball.wait > 0.0 {
                ball.wait -= dt;
                continue;
            }
            let side = ball.side;
            let (gravity, up) = (GRAVITY * h * pace[side] * pace[side], BOUNCE * h * pace[side]);
            let (left, right) = walls[side];
            ball.vy += gravity * dt;
            ball.x += ball.vx * dt;
            ball.y += ball.vy * dt;
            ball.turn += ball.vx / ball_r * dt;
            // The side walls and the ceiling send it back.
            if ball.x < left + ball_r {
                (ball.x, ball.vx) = (left + ball_r, ball.vx.abs() * 0.85);
            } else if ball.x > right - ball_r {
                (ball.x, ball.vx) = (right - ball_r, -ball.vx.abs() * 0.85);
            }
            if ball.y < ball_r && ball.vy < 0.0 {
                (ball.y, ball.vy) = (ball_r, -ball.vy * 0.5);
            }
            ball.rest -= dt;
            if ball.rest > 0.0 {
                continue;
            }
            let at = (ball.x, ball.y);
            // Only its own player's palms can reach it.
            let two = self.two;
            let Some(hand) = self
                .hands
                .iter_mut()
                .find(|hand| (!two || hand.player == side) && distance_to_stretch(at, hand.from, (hand.x, hand.y)) < reach)
            else {
                continue;
            };
            // Up it goes: steered by where on the palm it landed, and a
            // little by how the hand was moving.
            let off_centre = ((ball.x - hand.x) / reach).clamp(-1.0, 1.0);
            ball.vx = (off_centre * 0.3 * h * pace[side] + hand.vx * 0.3).clamp(-0.8 * h, 0.8 * h);
            ball.vy = -(up + (-hand.vy).clamp(0.0, h) * 0.3);
            ball.rest = 0.3;
            hand.glow = 1.0;

            self.bounces[side] += 1;
            ball.touches += 1;
            self.best_rally[side] = self.best_rally[side].max(ball.touches);
            let points = (POINTS * ball.touches).min(MOST_POINTS);
            self.score[side] += points;
            let color = if ball.touches >= 3 { AMBER } else { PAPER };
            self.popups.add(ball.x, ball.y - ball_r - 50.0 * h / 900.0, format!("+{points}"), color);
            // A rising five-note scale, so a long rally on one ball plays a tune.
            let step = (ball.touches - 1) as usize;
            let pitch = [0.0, 2.0, 4.0, 7.0, 9.0][step % 5] + 12.0 * ((step / 5) % 2) as f32 - 5.0;
            out.play_at(Sfx::new(Wave::Sine, note(pitch - 5.0), note(pitch), 0.16, 0.3), ball.x, w);
            out.play_at(Sfx::new(Wave::Noise, 900.0, 500.0, 0.04, 0.14), ball.x, w);
        }

        // Balls that reached the floor start their count again, and are
        // served back in from the top.
        for ball in self.balls.iter_mut().filter(|ball| ball.wait <= 0.0 && ball.y > h + ball_r * 2.0) {
            let (left, right) = walls[ball.side];
            let x = ball.x.clamp(left + 0.1 * (right - left), right - 0.1 * (right - left));
            self.drops[ball.side] += 1;
            self.flash = 0.6;
            let text = if ball.touches >= 3 { format!("DROPPED AFTER {}", ball.touches) } else { "DROPPED".to_string() };
            self.popups.add(x, h - 150.0 * h / 900.0, text, 0xFF6B81);
            out.play_at(Sfx::new(Wave::Triangle, 220.0, 70.0, 0.45, 0.3), x, w);
            ball.x = left + (right - left) * self.rng.range(0.3, 0.7);
            (ball.y, ball.vx, ball.vy) = (-BALL_RADIUS * h, self.rng.range(-0.08, 0.08) * h, 0.0);
            (ball.wait, ball.rest, ball.touches) = (SERVE_WAIT, 0.0, 0);
        }

        for side in 0..sides {
            let wanted = 1 + tuning(self.level).more_balls_after.iter().filter(|&&after| self.bounces[side] >= after).count();
            if self.balls.iter().filter(|b| b.side == side).count() < wanted {
                self.add_ball(side, w, h, out);
            }
            let falling = self.balls.iter().filter(|b| b.side == side && b.wait <= 0.0).count() as u32;
            self.most_balls[side] = self.most_balls[side].max(falling);
        }
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());
        match self.shell.phase {
            Phase::Ready => {
                let front = Front {
                    title: "VOLLEYBALL",
                    tagline: "KEEP THE BALLS UP WITH YOUR PALMS.",
                    rules: "60 SECONDS   EACH TOUCH IN A ROW IS WORTH MORE   A DROP STARTS THE COUNT AGAIN",
                };
                self.shell.draw_ready(g, input, &front);
                for (i, (dx, dy)) in [(-170.0, 150.0), (0.0, 120.0), (170.0, 160.0)].into_iter().enumerate() {
                    draw_ball(g, w / 2.0 + dx * u, dy * u, 52.0 * u, 0.4 * i as f32, i);
                }
            }
            Phase::Playing => {
                for ball in &self.balls {
                    if ball.wait > 0.0 {
                        // Where the next ball will drop in.
                        let pulse = 0.5 + 0.5 * (ball.wait * 12.0).sin();
                        let (main, _) = COLORS[ball.color % COLORS.len()];
                        g.arc(ball.x, 70.0 * u, BALL_RADIUS * h, 5.0 * u, 1.0, rgb(main, 0.35 + 0.5 * pulse));
                        g.line(ball.x - 16.0 * u, 62.0 * u, ball.x, 80.0 * u, 6.0 * u, rgb(main, 1.0));
                        g.line(ball.x + 16.0 * u, 62.0 * u, ball.x, 80.0 * u, 6.0 * u, rgb(main, 1.0));
                    } else {
                        draw_ball(g, ball.x, ball.y, BALL_RADIUS * h, ball.turn, ball.color);
                        if ball.touches >= 2 {
                            // Its count so far, beside it.
                            let beside = if ball.x > w - 160.0 * u { -1.0 } else { 1.0 };
                            let x = ball.x + beside * (BALL_RADIUS * h + 40.0 * u);
                            let color = if ball.touches >= 3 { AMBER } else { PAPER };
                            g.text_centered(x, ball.y - 14.0 * u, 3.0 * u, &format!("X{}", ball.touches), rgb(color, 1.0));
                        }
                    }
                }
                for hand in &self.hands {
                    let r = tuning(self.level).pad * h;
                    let color = if self.two { ui::PLAYER_COLORS[hand.player] } else { CYAN };
                    g.circle(hand.x, hand.y, r, rgb(color, 0.16 + 0.3 * hand.glow));
                    g.arc(hand.x, hand.y, r, 6.0 * u, 1.0, rgb(color, 0.95));
                    g.circle(hand.x, hand.y, 7.0 * u, rgb(PAPER, 1.0));
                }
                ui::hurt_flash(g, self.flash);
                self.popups.draw(g);
                if self.two {
                    draw_net(g, w / 2.0, h * 0.18, h);
                    ui::versus_scores(g, self.score, None);
                } else {
                    self.shell.draw_score(g, self.score[0]);
                }
                ui::timer_bar(g, self.time_left, ROUND_SECONDS);
                if input.cursors.is_empty() {
                    g.text_centered(w / 2.0, 130.0 * u, 3.0 * u, "RAISE A HAND", rgb(AMBER, 1.0));
                } else if self.bounces == [0; 2] {
                    g.text_centered(w / 2.0, 130.0 * u, 3.0 * u, "GET A PALM UNDER THE BALL", rgb(MUTED, 1.0));
                } else if self.best_rally == [1; 2] || self.best_rally.iter().all(|&n| n < 2) {
                    g.text_centered(w / 2.0, 130.0 * u, 3.0 * u, "KEEP THE SAME BALL UP: EACH TOUCH IN A ROW IS WORTH MORE", rgb(MUTED, 1.0));
                }
                ui::tracking_chip(g, input);
                ui::chip(g, true, "ESC = PAUSE", None);
            }
            Phase::Over { .. } => {
                if self.two {
                    let rows = [
                        ("TOUCHES", self.bounces.map(|n| n.to_string())),
                        ("LONGEST RALLY", self.best_rally.map(|n| n.to_string())),
                        ("DROPS", self.drops.map(|n| n.to_string())),
                    ];
                    self.shell.draw_versus(g, input, "VOLLEYBALL   TWO PLAYERS   ROUND OVER", self.score, &rows);
                    return;
                }
                let stats = [
                    ("TOUCHES", self.bounces[0].to_string(), PAPER),
                    ("LONGEST RALLY", self.best_rally[0].to_string(), AMBER),
                    ("DROPS", self.drops[0].to_string(), PAPER),
                ];
                self.shell.draw_over(g, input, "VOLLEYBALL   ROUND OVER", self.score[0], stats);
            }
        }
    }

    fn camera_brightness(&self) -> f32 {
        if self.shell.playing() { 0.6 } else { 0.2 }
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

/// A volleyball: white, with three curved bands of panels in two colours
/// swirling out from the middle. `turn` spins it; `color` picks one of
/// three colour pairs.
pub fn draw_ball(g: &mut Shapes, x: f32, y: f32, r: f32, turn: f32, color: usize) {
    let (first, second) = COLORS[color % COLORS.len()];
    g.circle(x, y, r, rgb(0xF7F7F2, 1.0));
    for k in 0..3 {
        let a = turn + k as f32 * std::f32::consts::TAU / 3.0;
        // Each band follows a circle whose middle is off to one side of the ball.
        let (cx, cy) = (x + a.cos() * r * 1.05, y + a.sin() * r * 1.05);
        let panel = if k == 1 { second } else { first };
        for (radius, width, tint) in [(r * 1.02, r * 0.3, panel), (r * 0.7, r * 0.26, if k == 1 { first } else { second })] {
            curve_in_ball(g, (x, y), r * 0.97, (cx, cy), radius, a, width, rgb(tint, 1.0));
        }
    }
    // A shine, and a soft rim.
    g.arc(x, y, r, r * 0.05, 1.0, rgb(0x2A3340, 0.4));
    g.ellipse(x - r * 0.4, y - r * 0.52, r * 0.2, r * 0.1, -0.6, rgb(0xFFFFFF, 0.7));
}

/// Part of a circle of `radius` around `centre`, the part inside the ball
/// of radius `inside` around `ball`, drawn as a thick line. `facing` is the
/// direction from the ball to `centre`.
#[allow(clippy::too_many_arguments)]
fn curve_in_ball(g: &mut Shapes, ball: (f32, f32), inside: f32, centre: (f32, f32), radius: f32, facing: f32, width: f32, color: [f32; 4]) {
    let steps = 28;
    let point = |i: usize| {
        // Sweep the half of the circle that faces the ball.
        let t = facing + std::f32::consts::PI + (i as f32 / steps as f32 - 0.5) * std::f32::consts::PI;
        (centre.0 + radius * t.cos(), centre.1 + radius * t.sin())
    };
    let within = |p: (f32, f32)| (p.0 - ball.0).hypot(p.1 - ball.1) <= inside - width * 0.45;
    for i in 0..steps {
        let (p, q) = (point(i), point(i + 1));
        if within(p) && within(q) {
            g.line(p.0, p.1, q.0, q.1, width, color);
        }
    }
}

/// The net between the two players' sides, from `top` to the bottom of the screen.
fn draw_net(g: &mut Shapes, x: f32, top: f32, h: f32) {
    let u = h / 900.0;
    let half = 14.0 * u;
    // The mesh.
    let mut y = top;
    while y < h {
        g.line(x - half, y, x + half, y, 1.5 * u, rgb(0xFFFFFF, 0.35));
        y += 22.0 * u;
    }
    for dx in [-half, 0.0, half] {
        g.line(x + dx, top, x + dx, h, 1.5 * u, rgb(0xFFFFFF, 0.35));
    }
    // The white band along the top.
    g.rect(x - half - 4.0 * u, top - 8.0 * u, half * 2.0 + 8.0 * u, 12.0 * u, rgb(0xFFFFFF, 0.9));
}

arcade_sdk::export_game!(volleyball, Volleyball, cover);

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    for (n, (dx, dy)) in [(-100.0, 10.0), (0.0, -8.0), (100.0, 14.0)].into_iter().enumerate() {
        draw_ball(g, cx + dx * u, cy + dy * u, 40.0 * u, 0.4 * n as f32, n);
    }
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

    /// Starts a round and plays `seconds` of it. With `follow`, a palm stays
    /// under the lowest ball.
    fn play(game: &mut Volleyball, seconds: f32, follow: bool) {
        game.update(&frame(Vec::new(), true), W, H, &mut Out::default());
        for _ in 0..(seconds / DT) as usize {
            let lowest = game.targets().into_iter().max_by(|a, b| a.1.total_cmp(&b.1));
            let cursors = match lowest {
                Some((x, ..)) if follow => vec![Cursor { player: 0, id: 1, x, y: H * 0.7 }],
                _ => Vec::new(),
            };
            game.update(&frame(cursors, false), W, H, &mut Out::default());
        }
    }

    #[test]
    fn each_touch_of_the_same_ball_in_a_row_is_worth_more() {
        let mut game = Volleyball::new(false, 7);
        play(&mut game, 8.0, true);
        let (bounces, best_rally, _, drops, score) = game.progress();
        assert!(bounces >= 3, "only {bounces} touches in 8 seconds");
        assert_eq!((best_rally, drops), (bounces, 0));
        // 10 + 20 + 30 + ...
        assert_eq!(score, (1..=bounces).map(|n| (POINTS * n).min(MOST_POINTS)).sum::<u32>());
        assert!(game.shell.playing());
    }

    #[test]
    fn a_dropped_ball_starts_its_count_again_and_comes_back() {
        let mut game = Volleyball::new(false, 7);
        play(&mut game, 6.0, true);
        let before = game.progress();
        assert!(before.0 >= 2);
        // Take the palm away until the ball drops.
        let mut seconds = 0.0;
        while game.progress().3 == 0 && seconds < 5.0 {
            game.update(&frame(Vec::new(), false), W, H, &mut Out::default());
            seconds += DT;
        }
        assert_eq!(game.progress().3, 1);
        assert!(game.shell.playing(), "a drop does not end the round");
        // It is served back in from the top, its count started again.
        assert_eq!(game.balls.len(), 1);
        assert_eq!((game.balls[0].touches, game.balls[0].wait), (0, SERVE_WAIT));
        play_on(&mut game, SERVE_WAIT + 0.1);
        assert!(game.balls[0].wait <= 0.0 && game.balls[0].y < H * 0.2);
        // The score so far is kept.
        assert_eq!(game.progress().4, before.4);
    }

    #[test]
    fn the_round_lasts_sixty_seconds_whatever_happens() {
        let mut game = Volleyball::new(false, 7);
        play(&mut game, 59.5, false);
        assert!(game.shell.playing());
        assert!(game.progress().3 >= 10, "with no hand the ball should keep dropping");
        play_on(&mut game, 1.0);
        assert!(matches!(game.shell.phase, Phase::Over { .. }));
    }

    fn play_on(game: &mut Volleyball, seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            game.update(&frame(Vec::new(), false), W, H, &mut Out::default());
        }
    }

    #[test]
    fn points_for_a_touch_stop_growing_at_the_most() {
        let mut game = Volleyball::new(false, 7);
        game.update(&frame(Vec::new(), true), W, H, &mut Out::default());
        game.update(&frame(Vec::new(), false), W, H, &mut Out::default());
        let ball = &mut game.balls[0];
        (ball.x, ball.y, ball.vx, ball.vy, ball.wait, ball.touches) = (700.0, 600.0, 0.0, 300.0, 0.0, 30);
        let palm = Cursor { player: 0, id: 1, x: 700.0, y: 640.0 };
        game.update(&frame(vec![palm], false), W, H, &mut Out::default());
        assert_eq!(game.score[0], MOST_POINTS);
        assert_eq!(game.balls[0].touches, 31);
    }

    #[test]
    fn a_second_ball_joins_after_enough_bounces() {
        let mut game = Volleyball::new(false, 7);
        game.update(&frame(Vec::new(), true), W, H, &mut Out::default());
        game.update(&frame(Vec::new(), false), W, H, &mut Out::default());
        assert_eq!(game.balls.len(), 1);
        game.bounces[0] = MORE_BALLS_AFTER[0];
        game.update(&frame(Vec::new(), false), W, H, &mut Out::default());
        assert_eq!(game.balls.len(), 2);
    }

    #[test]
    fn a_bounce_always_sends_the_ball_upwards() {
        let mut game = Volleyball::new(false, 7);
        game.update(&frame(Vec::new(), true), W, H, &mut Out::default());
        game.update(&frame(Vec::new(), false), W, H, &mut Out::default());
        // A ball falling fast onto the edge of a palm.
        let ball = &mut game.balls[0];
        (ball.x, ball.y, ball.vx, ball.vy, ball.wait) = (700.0, 500.0, 0.0, 1200.0, 0.0);
        let palm = Cursor { player: 0, id: 1, x: 640.0, y: 560.0 };
        game.update(&frame(vec![palm], false), W, H, &mut Out::default());
        game.update(&frame(vec![palm], false), W, H, &mut Out::default());
        let ball = &game.balls[0];
        // It leaves at about the set bounce speed, whatever speed it arrived at.
        assert!(ball.vy < -BOUNCE * H * 0.95, "the ball left at {} px/s", ball.vy);
        assert!(ball.vx > 0.0, "a ball on the right of the palm should leave to the right");
    }

    #[test]
    fn with_two_players_each_side_has_its_own_ball_and_score_and_a_palm_cannot_reach_across() {
        let mut game = Volleyball::new(false, 7);
        let mut start = frame(Vec::new(), true);
        start.players = 2;
        game.update(&start, W, H, &mut Out::default());
        for _ in 0..(14.0 / DT) as usize {
            // Player 1 keeps a palm under their own ball, and their other
            // palm under player 2's: that one must not count.
            let under = |side: usize| game.balls.iter().filter(|b| b.side == side).max_by(|a, b| a.y.total_cmp(&b.y)).map(|b| b.x);
            let cursors = [(1, under(0)), (2, under(1))]
                .into_iter()
                .filter_map(|(id, x)| x.map(|x| Cursor { player: 0, id, x, y: H * 0.7 }))
                .collect();
            let mut input = frame(cursors, false);
            input.players = 2;
            game.update(&input, W, H, &mut Out::default());
            // No ball ever crosses the net.
            assert!(game.balls.iter().all(|b| if b.side == 0 { b.x <= W / 2.0 } else { b.x >= W / 2.0 }));
        }
        assert!(game.score[0] > 0 && game.bounces[0] >= 3);
        assert_eq!(game.score[1], 0);
        assert!(game.drops[1] >= 1);
        assert!(game.shell.playing());
    }


    #[test]
    fn kids_is_slower_with_a_bigger_palm_and_fewer_balls_and_advanced_the_opposite() {
        let round = |level: Level, bounces: u32| {
            let mut game = Volleyball::new(false, 2);
            game.update(&Input { level, confirm: true, dt: DT, ..Default::default() }, W, H, &mut Out::default());
            let gravity = game.gravity(H);
            // With this many bounces made, how many balls there are.
            game.bounces[0] = bounces;
            for _ in 0..60 {
                game.update(&Input { level, dt: DT, ..Default::default() }, W, H, &mut Out::default());
            }
            (gravity, game.balls.len())
        };
        let (kids, normal, advanced) = (round(Level::Kids, 30), round(Level::Normal, 30), round(Level::Advanced, 15));
        assert!(kids.0 < normal.0 * 0.7 && normal.0 < advanced.0, "{kids:?} {normal:?} {advanced:?}");
        assert_eq!((kids.1, normal.1, advanced.1), (2, 3, 3));
        assert_eq!(round(Level::Kids, 10).1, 1);
        assert!(tuning(Level::Kids).pad > PAD_RADIUS && tuning(Level::Advanced).pad < PAD_RADIUS);
    }
}

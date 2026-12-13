//! Keep-up: bounce balls off your palms and keep them in the air. More balls
//! join as the round goes on, and a ball that reaches the floor costs a life.
//!
//! A bounce is deliberately not true physics. Any touch sends the ball back
//! up at a set speed, steered by where on the palm it landed, so the game
//! stays playable with a camera that sees the hand a tenth of a second late.

use arcade_sdk::{Shapes, rgb};
use arcade_sdk::{Game, Input, Out, Pointer, Rng, Sfx, Wave, distance_to_stretch, note};
use arcade_sdk::ui::{self, AMBER, CYAN, Front, MUTED, PAPER, Phase, Popups, Shell};

// Distances are in screen heights, times in seconds.
const GRAVITY: f32 = 0.8;
/// How fast a ball leaves a palm, upwards. With `GRAVITY` this sends it 0.45
/// of the screen high and gives about 2.1 seconds before it is back.
const BOUNCE: f32 = 0.85;
const BALL_RADIUS: f32 = 0.05;
const PAD_RADIUS: f32 = 0.075;
const LIVES: u32 = 3;
/// A second ball joins after this many bounces in a round, then a third.
const MORE_BALLS_AFTER: [u32; 2] = [10, 30];
/// Everything runs this much faster by the time `FASTEST_AFTER` bounces are made.
const FASTEST: f32 = 1.25;
const FASTEST_AFTER: u32 = 80;
/// Each ball's main and pale colour.
const COLORS: [(u32, u32); 3] = [(0xFF6B6B, 0xFFE3E3), (0x4D8DFF, 0xDCE8FF), (0xFFD23F, 0xFFF6D6)];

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

pub struct KeepUp {
    shell: Shell,
    rng: Rng,
    balls: Vec<Ball>,
    hands: Vec<Hand>,
    popups: Popups,
    /// In a two-player round each player has a half of the screen with a wall
    /// between, and their own balls, lives and score. Everything below is
    /// kept per player; one player uses the first of each pair.
    two: bool,
    score: [u32; 2],
    lives: [u32; 2],
    bounces: [u32; 2],
    rally: [u32; 2],
    best_rally: [u32; 2],
    most_balls: [u32; 2],
    flash: f32,
    colors_used: usize,
}

impl KeepUp {
    /// With `saved` false, scores are not read from or written to disk.
    pub fn new(saved: bool, seed: u64) -> Self {
        Self {
            shell: Shell::new("keep-up", saved),
            rng: Rng::new(seed),
            balls: Vec::new(),
            hands: Vec::new(),
            popups: Popups::default(),
            two: false,
            score: [0; 2],
            lives: [LIVES, 0],
            bounces: [0; 2],
            rally: [0; 2],
            best_rally: [0; 2],
            most_balls: [0; 2],
            flash: 0.0,
            colors_used: 0,
        }
    }

    fn begin(&mut self, players: u8) {
        self.balls.clear();
        self.popups.clear();
        self.two = players == 2;
        self.lives = [LIVES, if self.two { LIVES } else { 0 }];
        (self.score, self.bounces, self.rally, self.best_rally, self.most_balls) = ([0; 2], [0; 2], [0; 2], [0; 2], [0; 2]);
        (self.flash, self.colors_used) = (0.0, 0);
    }

    /// How much faster than at the start everything moves on one player's side.
    fn pace(&self, side: usize) -> f32 {
        1.0 + (FASTEST - 1.0) * self.bounces[side].min(FASTEST_AFTER) as f32 / FASTEST_AFTER as f32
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

    /// For the test bot: (bounces, best rally, most balls at once, lives, score).
    pub fn progress(&self) -> (u32, u32, u32, u32, u32) {
        (self.bounces[0], self.best_rally[0], self.most_balls[0], self.lives[0], self.score[0])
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
        });
        self.colors_used += 1;
        out.play_at(Sfx::new(Wave::Triangle, note(7.0), note(7.0), 0.1, 0.2), x, w);
        out.play_at(Sfx::new(Wave::Triangle, note(12.0), note(12.0), 0.16, 0.2).after(0.1), x, w);
    }
}

impl Game for KeepUp {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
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
        let (ball_r, reach) = (BALL_RADIUS * h, (BALL_RADIUS + PAD_RADIUS) * h);
        let sides = if self.two { 2 } else { 1 };
        // Each side's pace, walls and balls in play, as the frame begins.
        let pace = [self.pace(0), self.pace(1)];
        let walls = [self.walls(0, w), self.walls(1, w)];
        let in_play = [0, 1].map(|side| self.balls.iter().filter(|b| b.side == side).count() as u32);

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
            self.rally[side] += 1;
            self.best_rally[side] = self.best_rally[side].max(self.rally[side]);
            let points = 10 * in_play[side].max(1);
            self.score[side] += points;
            self.popups.add(ball.x, ball.y - ball_r - 50.0 * h / 900.0, format!("+{points}"), PAPER);
            // A rising five-note scale, so a long rally plays a tune.
            let step = (self.rally[side] - 1) as usize;
            let pitch = [0.0, 2.0, 4.0, 7.0, 9.0][step % 5] + 12.0 * ((step / 5) % 2) as f32 - 5.0;
            out.play_at(Sfx::new(Wave::Sine, note(pitch - 5.0), note(pitch), 0.16, 0.3), ball.x, w);
            out.play_at(Sfx::new(Wave::Noise, 900.0, 500.0, 0.04, 0.14), ball.x, w);
        }

        // Balls that reached the floor.
        let mut dropped = Vec::new();
        self.balls.retain(|ball| {
            let gone = ball.y > h + ball_r * 2.0;
            if gone {
                dropped.push((ball.x, ball.side));
            }
            !gone
        });
        for (x, side) in dropped {
            self.lives[side] = self.lives[side].saturating_sub(1);
            self.rally[side] = 0;
            self.flash = 1.0;
            let text = if self.lives[side] == 0 && self.two { "OUT" } else { "DROPPED" };
            self.popups.add(x.clamp(0.1 * w, 0.9 * w), h - 150.0 * h / 900.0, text, 0xFF6B81);
            out.play_at(Sfx::new(Wave::Triangle, 220.0, 70.0, 0.45, 0.35), x, w);
            if self.lives[side] == 0 {
                // That player is out; any other balls of theirs go too.
                self.balls.retain(|ball| ball.side != side);
            }
        }
        if (0..sides).all(|side| self.lives[side] == 0) {
            self.balls.clear();
            if self.two {
                self.shell.finish_versus(out);
            } else {
                self.shell.finish(self.score[0], out);
            }
            return;
        }

        for side in 0..sides {
            if self.lives[side] == 0 {
                continue;
            }
            let wanted = 1 + MORE_BALLS_AFTER.iter().filter(|&&after| self.bounces[side] >= after).count();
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
                    title: "KEEP-UP",
                    tagline: "BOUNCE THE BALLS OFF YOUR PALMS.",
                    rules: "3 LIVES   MORE BALLS JOIN AS YOU GO   A DROPPED BALL COSTS A LIFE",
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
                    }
                }
                for hand in &self.hands {
                    let r = PAD_RADIUS * h;
                    let color = if self.two { ui::PLAYER_COLORS[hand.player] } else { CYAN };
                    g.circle(hand.x, hand.y, r, rgb(color, 0.16 + 0.3 * hand.glow));
                    g.arc(hand.x, hand.y, r, 6.0 * u, 1.0, rgb(color, 0.95));
                    g.circle(hand.x, hand.y, 7.0 * u, rgb(PAPER, 1.0));
                }
                ui::hurt_flash(g, self.flash);
                self.popups.draw(g);
                if self.two {
                    // The wall between the two sides.
                    g.rect(w / 2.0 - 3.0 * u, 0.0, 6.0 * u, h, rgb(PAPER, 0.5));
                    ui::versus_scores(g, self.score, Some((self.lives, LIVES)));
                    for side in (0..2).filter(|&side| self.lives[side] == 0) {
                        g.text_centered(w * (0.25 + 0.5 * side as f32), h * 0.45, 8.0 * u, "OUT", rgb(ui::PLAYER_COLORS[side], 0.9));
                    }
                } else {
                    self.shell.draw_score(g, self.score[0]);
                    ui::hearts(g, self.lives[0], LIVES);
                }
                let rally = self.rally[0].max(self.rally[1]);
                if rally >= 3 && !self.two {
                    g.text_centered(w / 2.0, 40.0 * u, 5.0 * u, &format!("RALLY {rally}"), rgb(AMBER, 1.0));
                } else if input.cursors.is_empty() {
                    g.text_centered(w / 2.0, 44.0 * u, 3.0 * u, "RAISE A HAND", rgb(AMBER, 1.0));
                } else if self.bounces == [0; 2] {
                    g.text_centered(w / 2.0, 44.0 * u, 3.0 * u, "GET A PALM UNDER THE BALL", rgb(MUTED, 1.0));
                }
                ui::tracking_chip(g, input);
                ui::chip(g, true, "ESC = PAUSE", None);
            }
            Phase::Over { .. } => {
                if self.two {
                    let rows = [
                        ("BOUNCES", self.bounces.map(|n| n.to_string())),
                        ("BEST RALLY", self.best_rally.map(|n| n.to_string())),
                        ("MOST BALLS", self.most_balls.map(|n| n.to_string())),
                    ];
                    self.shell.draw_versus(g, input, "KEEP-UP   TWO PLAYERS   ROUND OVER", self.score, &rows);
                    return;
                }
                let stats = [
                    ("BOUNCES", self.bounces[0].to_string(), PAPER),
                    ("BEST RALLY", self.best_rally[0].to_string(), AMBER),
                    ("MOST BALLS", self.most_balls[0].to_string(), PAPER),
                ];
                self.shell.draw_over(g, input, "KEEP-UP   ROUND OVER", self.score[0], stats);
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

/// A ball with a pale band round it. `turn` spins the band; `color` picks
/// one of three colours.
pub fn draw_ball(g: &mut Shapes, x: f32, y: f32, r: f32, turn: f32, color: usize) {
    let (main, pale) = COLORS[color % COLORS.len()];
    g.circle(x, y, r, rgb(main, 1.0));
    g.ellipse(x, y, r * 0.96, r * 0.36, turn, rgb(pale, 1.0));
    g.ellipse(x, y, r * 0.96, r * 0.12, turn, rgb(main, 1.0));
    g.ellipse(x - r * 0.4, y - r * 0.52, r * 0.2, r * 0.1, -0.6, rgb(0xFFFFFF, 0.6));
}

arcade_sdk::export_game!(keep_up, KeepUp, cover);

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
    fn play(game: &mut KeepUp, seconds: f32, follow: bool) {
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
    fn a_palm_under_the_ball_keeps_it_up_and_scores() {
        let mut game = KeepUp::new(false, 7);
        play(&mut game, 8.0, true);
        let (bounces, best_rally, _, lives, score) = game.progress();
        assert!(bounces >= 3, "only {bounces} bounces in 8 seconds");
        assert_eq!(best_rally, bounces);
        assert_eq!(lives, LIVES);
        assert_eq!(score, bounces * 10);
        assert!(game.shell.playing());
    }

    #[test]
    fn with_no_hand_three_balls_drop_and_the_round_ends() {
        let mut game = KeepUp::new(false, 7);
        play(&mut game, 12.0, false);
        let (bounces, _, _, lives, score) = game.progress();
        assert_eq!((bounces, lives, score), (0, 0, 0));
        assert!(matches!(game.shell.phase, Phase::Over { .. }));
    }

    #[test]
    fn a_second_ball_joins_after_enough_bounces() {
        let mut game = KeepUp::new(false, 7);
        game.update(&frame(Vec::new(), true), W, H, &mut Out::default());
        game.update(&frame(Vec::new(), false), W, H, &mut Out::default());
        assert_eq!(game.balls.len(), 1);
        game.bounces[0] = MORE_BALLS_AFTER[0];
        game.update(&frame(Vec::new(), false), W, H, &mut Out::default());
        assert_eq!(game.balls.len(), 2);
    }

    #[test]
    fn a_bounce_always_sends_the_ball_upwards() {
        let mut game = KeepUp::new(false, 7);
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
    fn with_two_players_each_side_has_its_own_ball_lives_and_score() {
        let mut game = KeepUp::new(false, 7);
        let mut start = frame(Vec::new(), true);
        start.players = 2;
        game.update(&start, W, H, &mut Out::default());
        // Player 1 keeps a palm under their ball; player 2 is not playing.
        for _ in 0..(14.0 / DT) as usize {
            let mine = game.balls.iter().filter(|b| b.side == 0).max_by(|a, b| a.y.total_cmp(&b.y)).map(|b| b.x);
            let cursors = mine.map(|x| Cursor { player: 0, id: 1, x, y: H * 0.7 }).into_iter().collect();
            let mut input = frame(cursors, false);
            input.players = 2;
            game.update(&input, W, H, &mut Out::default());
            // No ball ever crosses the wall.
            assert!(game.balls.iter().all(|b| if b.side == 0 { b.x <= W / 2.0 } else { b.x >= W / 2.0 }));
        }
        assert!(game.score[0] > 0 && game.bounces[0] >= 3);
        assert_eq!((game.score[1], game.lives), (0, [LIVES, 0]));
        // Player 2 is out, but the round goes on for player 1.
        assert!(game.shell.playing());
        assert!(game.balls.iter().all(|b| b.side == 0));
    }

    #[test]
    fn a_two_player_round_ends_when_both_are_out_and_a_palm_cannot_reach_across() {
        let mut game = KeepUp::new(false, 7);
        let mut start = frame(Vec::new(), true);
        start.players = 2;
        game.update(&start, W, H, &mut Out::default());
        for _ in 0..(14.0 / DT) as usize {
            // Player 1's palm sits under player 2's ball: it must not count.
            let theirs = game.balls.iter().filter(|b| b.side == 1).max_by(|a, b| a.y.total_cmp(&b.y)).map(|b| b.x);
            let cursors = theirs.map(|x| Cursor { player: 0, id: 1, x, y: H * 0.7 }).into_iter().collect();
            let mut input = frame(cursors, false);
            input.players = 2;
            game.update(&input, W, H, &mut Out::default());
        }
        assert_eq!((game.score, game.lives), ([0, 0], [0, 0]));
        assert!(matches!(game.shell.phase, Phase::Over { .. }));
    }
}

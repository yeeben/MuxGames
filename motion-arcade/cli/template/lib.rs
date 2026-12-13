//! __NAME__: a starting point for a Motion Arcade game. A dot appears; put
//! your pointer on it to score, and another appears. 30 seconds a round.
//!
//! Everything a game can use is in `arcade_sdk`:
//! - `Input` has this frame's pointers (`cursors`), whole hands (`hands`),
//!   the motion grid if you ask for it, and how many players there are.
//! - `Shapes` is what you draw with: rectangles, circles, lines, arcs, text.
//! - `Out` plays sounds, built from `Sfx` recipes. There are no sound files.
//! - `ui::Shell` gives you the start screen, the results screen and saved
//!   scores, so the game itself is only the round.

use arcade_sdk::ui::{self, AMBER, CYAN, Front, MUTED, PAPER, Phase, Popups, Shell};
use arcade_sdk::{Game, Input, Out, Rng, Sfx, Shapes, Wave, draw_pointer, note, rgb};

const ROUND_SECONDS: f32 = 30.0;
/// The dot's radius, as a share of the screen's height.
const DOT_RADIUS: f32 = 0.06;

pub struct __TYPE__ {
    shell: Shell,
    rng: Rng,
    popups: Popups,
    /// Where the dot is, as shares of the screen's width and height.
    dot: (f32, f32),
    time_left: f32,
    score: u32,
    touched: u32,
}

impl __TYPE__ {
    /// With `saved` false, scores are kept in memory only. `seed` is for
    /// random numbers: the same seed gives the same round.
    pub fn new(saved: bool, seed: u64) -> Self {
        Self {
            shell: Shell::new("__ID__", saved),
            rng: Rng::new(seed),
            popups: Popups::default(),
            dot: (0.5, 0.5),
            time_left: ROUND_SECONDS,
            score: 0,
            touched: 0,
        }
    }

    fn move_dot(&mut self) {
        self.dot = (self.rng.range(0.12, 0.88), self.rng.range(0.25, 0.8));
    }
}

impl Game for __TYPE__ {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        // The start and results screens. True on the frame a round begins.
        if self.shell.menus(input, w, h, out) {
            (self.time_left, self.score, self.touched) = (ROUND_SECONDS, 0, 0);
            self.popups.clear();
            self.move_dot();
        }
        self.popups.update(input.dt, h);
        if !self.shell.playing() {
            return;
        }

        self.time_left -= input.dt;
        if self.time_left <= 0.0 {
            self.shell.finish(self.score, out);
            return;
        }
        let (x, y) = (self.dot.0 * w, self.dot.1 * h);
        if input.cursors.iter().any(|c| (c.x - x).hypot(c.y - y) < DOT_RADIUS * h) {
            self.score += 10;
            self.touched += 1;
            self.popups.add(x, y - 90.0 * h / 900.0, "+10", PAPER);
            // Each dot's note is a step higher than the last, over one octave.
            let pitch = note((self.touched % 12) as f32);
            out.play_at(Sfx::new(Wave::Sine, pitch, pitch * 1.5, 0.12, 0.4), x, w);
            self.move_dot();
        }
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());
        match self.shell.phase {
            Phase::Ready => {
                let front = Front {
                    title: "__UPPER__",
                    tagline: "TOUCH EACH DOT AS IT APPEARS.",
                    rules: "30 SECONDS   10 POINTS A DOT",
                };
                self.shell.draw_ready(g, input, &front);
                cover(g, w / 2.0, 150.0 * u, u);
            }
            Phase::Playing => {
                let (x, y, r) = (self.dot.0 * w, self.dot.1 * h, DOT_RADIUS * h);
                g.circle(x, y, r * 1.3, rgb(CYAN, 0.18));
                g.circle(x, y, r, rgb(CYAN, 1.0));
                g.circle(x, y, r * 0.45, rgb(PAPER, 1.0));
                input.cursors.iter().for_each(|c| draw_pointer(g, c));
                self.popups.draw(g);
                self.shell.draw_score(g, self.score);
                ui::timer_bar(g, self.time_left, ROUND_SECONDS);
                if input.cursors.is_empty() {
                    g.text_centered(w / 2.0, 130.0 * u, 3.0 * u, "RAISE A HAND", rgb(AMBER, 1.0));
                } else if self.touched == 0 {
                    g.text_centered(w / 2.0, 130.0 * u, 3.0 * u, "PUT YOUR FINGERTIP ON THE DOT", rgb(MUTED, 1.0));
                }
                ui::tracking_chip(g, input);
                ui::chip(g, true, "ESC = PAUSE", None);
            }
            Phase::Over { .. } => {
                let stats = [
                    ("DOTS TOUCHED", self.touched.to_string(), PAPER),
                    ("A DOT EVERY", if self.touched > 0 { format!("{:.1} S", ROUND_SECONDS / self.touched as f32) } else { "-".into() }, AMBER),
                    ("SECONDS", format!("{ROUND_SECONDS:.0}"), PAPER),
                ];
                self.shell.draw_over(g, input, "__UPPER__   ROUND OVER", self.score, stats);
            }
        }
    }

    fn camera_brightness(&self) -> f32 {
        if self.shell.playing() { 0.5 } else { 0.2 }
    }

    fn in_play(&self) -> bool {
        self.shell.playing()
    }

    // The next two are for hot reload. While `arcade dev` is running, saving
    // a change to this file rebuilds the game, and the app swaps the new
    // build in where the old one stood: mid-round, with the score kept.
    fn save_state(&self) -> Vec<u8> {
        if !self.shell.playing() {
            return Vec::new();
        }
        format!("{} {} {} {} {}", self.score, self.touched, self.time_left, self.dot.0, self.dot.1).into_bytes()
    }

    fn restore_state(&mut self, state: &[u8]) {
        let text = String::from_utf8_lossy(state);
        let mut parts = text.split(' ');
        let mut next = || parts.next();
        // Anything that does not read back cleanly is ignored: the bytes may
        // come from an older build that kept its state differently.
        let (Some(score), Some(touched), Some(time_left), Some(x), Some(y)) = (
            next().and_then(|p| p.parse().ok()),
            next().and_then(|p| p.parse().ok()),
            next().and_then(|p| p.parse().ok()),
            next().and_then(|p| p.parse().ok()),
            next().and_then(|p| p.parse().ok()),
        ) else {
            return;
        };
        (self.score, self.touched, self.time_left, self.dot) = (score, touched, time_left, (x, y));
        self.shell.phase = Phase::Playing;
    }
}

/// The picture on this game's library card: centred on (`cx`, `cy`), within
/// about 360 by 130 units, where one unit is `u` pixels.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    for (dx, dy, r, alpha) in [(-120.0, 14.0, 26.0, 0.35), (0.0, -6.0, 46.0, 1.0), (118.0, 18.0, 20.0, 0.35)] {
        g.circle(cx + dx * u, cy + dy * u, r * u, rgb(CYAN, alpha));
        g.circle(cx + dx * u, cy + dy * u, r * 0.45 * u, rgb(PAPER, alpha));
    }
}

// Makes this crate a game the app can load. The first name is the id in
// manifest.toml, with underscores for dashes.
arcade_sdk::export_game!(__IDENT__, __TYPE__, cover);

#[cfg(test)]
mod tests {
    use super::*;
    use arcade_sdk::Cursor;

    const W: f32 = 1440.0;
    const H: f32 = 900.0;

    fn frame(cursors: Vec<Cursor>, confirm: bool) -> Input {
        Input { cursors, confirm, ..Default::default() }
    }

    #[test]
    fn touching_the_dot_scores_and_moves_it() {
        let mut game = __TYPE__::new(false, 3);
        game.update(&frame(Vec::new(), true), W, H, &mut Out::default());
        assert!(game.in_play());
        let before = game.dot;
        let on_it = Cursor { player: 0, id: 1, x: before.0 * W, y: before.1 * H };
        game.update(&frame(vec![on_it], false), W, H, &mut Out::default());
        assert_eq!((game.score, game.touched), (10, 1));
        assert_ne!(game.dot, before);
    }

    #[test]
    fn a_round_carries_over_a_reload() {
        let mut old = __TYPE__::new(false, 3);
        old.update(&frame(Vec::new(), true), W, H, &mut Out::default());
        (old.score, old.touched, old.time_left) = (70, 7, 12.5);
        let mut new = __TYPE__::new(false, 99);
        new.restore_state(&old.save_state());
        assert!(new.in_play());
        assert_eq!((new.score, new.touched, new.time_left, new.dot), (70, 7, 12.5, old.dot));
        // Bytes that make no sense leave a game as it was.
        let mut untouched = __TYPE__::new(false, 1);
        untouched.restore_state(b"not what was saved");
        assert!(!untouched.in_play());
    }
}

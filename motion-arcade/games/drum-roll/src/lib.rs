//! Drum Roll: pound the drums as fast as you can.
//!
//! Two drums stand side by side with a cymbal behind them. Every quick
//! downward hit of a hand is a beat on the drum under it: the left drum for
//! a hand on the left, the right drum for a hand on the right. A hand has to
//! come back up before its next hit counts (see `arcade_sdk::strokes`). The
//! score is the number of beats before the time runs out, and the cymbal
//! crashes every 25.
//!
//! With two players in view each has a kit on their half of the screen, and
//! whoever plays the most beats wins.

use std::collections::VecDeque;

use arcade_sdk::strokes::Strokes;
pub use arcade_sdk::strokes::Striker as Drummer;
use arcade_sdk::ui::{self, AMBER, Front, GREEN, MUTED, PANEL, PAPER, Phase, Shell};
use arcade_sdk::{Game, Input, Level, Out, Pointer, Sfx, Shapes, Wave, rgb};

pub const ROUND_SECONDS: f32 = 30.0;
/// How far down a hand has to go for a hit, in screen heights, and how
/// quickly it has to go that far, in seconds.
pub const STROKE: f32 = 0.09;
pub const QUICK: f32 = 0.35;
/// The cymbal crashes every this many beats.
pub const CRASH_EVERY: u32 = 25;
const COUNTDOWN: f32 = 3.0;
/// The meter over a kit shows the beats in the last second, up to this many.
const METER: usize = 12;

const SKIN: u32 = 0xF2EDE1;
const RIM: u32 = 0xC9D1DC;
const BRASS: u32 = 0xE8B93A;
/// The two drums' shells: the low drum on the left, the high one on the right.
const SHELLS: [u32; 2] = [0xD9414E, 0x2F7BE0];

/// The numbers that differ between the difficulty levels.
pub struct Tuning {
    pub stroke: f32,
    pub quick: f32,
    pub seconds: f32,
}

pub fn tuning(level: Level) -> Tuning {
    level.pick(
        Tuning { stroke: 0.06, quick: 0.5, seconds: 20.0 },
        Tuning { stroke: STROKE, quick: QUICK, seconds: ROUND_SECONDS },
        Tuning { stroke: 0.12, quick: 0.3, seconds: ROUND_SECONDS },
    )
}

pub struct DrumRoll {
    level: Level,
    shell: Shell,
    two: bool,
    /// Seconds left of the count, then seconds into the round.
    countdown: f32,
    clock: f32,
    /// Reads the hits from the hands.
    hands: Strokes,
    /// Beats played by each player on each drum, left then right.
    beats: [[u32; 2]; 2],
    /// When each player's beats of the last second were, and the most there
    /// have been in any one second.
    recent: [VecDeque<f32>; 2],
    fastest: [u32; 2],
    /// 1 just after a hit, fading to 0, for each player's two drums and cymbal.
    struck: [[f32; 2]; 2],
    crashed: [f32; 2],
}

impl DrumRoll {
    /// With `saved` false, scores are not read from or written to disk.
    /// Nothing in a round is left to chance, so the seed is not used.
    pub fn new(saved: bool, _seed: u64) -> Self {
        Self {
            level: Level::Normal,
            shell: Shell::new("drum-roll", saved).for_one_or_two(),
            two: false,
            countdown: COUNTDOWN,
            clock: 0.0,
            hands: Strokes::new(),
            beats: [[0; 2]; 2],
            recent: [VecDeque::new(), VecDeque::new()],
            fastest: [0; 2],
            struck: [[0.0; 2]; 2],
            crashed: [0.0; 2],
        }
    }

    fn begin(&mut self, players: u8) {
        self.two = players == 2;
        (self.countdown, self.clock) = (COUNTDOWN, 0.0);
        (self.beats, self.fastest, self.struck, self.crashed) = ([[0; 2]; 2], [0; 2], [[0.0; 2]; 2], [0.0; 2]);
        self.recent.iter_mut().for_each(VecDeque::clear);
        self.hands.clear();
    }

    /// For the test bot: the centre of the button that starts a round, if one is showing.
    pub fn button(&self) -> Option<(f32, f32)> {
        self.shell.button()
    }

    pub fn playing(&self) -> bool {
        self.shell.playing()
    }

    /// For the test bot: seconds into the round, once the count is over.
    pub fn clock(&self) -> f32 {
        self.clock
    }

    /// Beats played by each player; a one-player round uses the first.
    pub fn versus(&self) -> [u32; 2] {
        self.beats.map(|drums| drums[0] + drums[1])
    }

    /// For the test bot: (beats, on the left drum, on the right drum, most
    /// beats in one second).
    pub fn progress(&self) -> (u32, u32, u32, u32) {
        (self.versus()[0], self.beats[0][0], self.beats[0][1], self.fastest[0])
    }

    fn update_round(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        let dt = input.dt.min(0.05);
        let t = tuning(self.level);
        let hits = self.hands.update(&input.cursors, dt, h, t.stroke, t.quick);
        self.struck.iter_mut().flatten().for_each(|s| *s = (*s - dt * 6.0).max(0.0));
        self.crashed.iter_mut().for_each(|c| *c = (*c - dt * 1.6).max(0.0));
        if self.countdown > 0.0 {
            let before = self.countdown;
            self.countdown -= dt;
            if self.countdown.ceil() < before.ceil() && self.countdown > 0.0 {
                out.play(ui::sfx_tick());
            }
            if self.countdown <= 0.0 {
                out.play(Sfx::new(Wave::Square, 990.0, 990.0, 0.25, 0.2));
            }
            return;
        }
        self.clock += dt;
        // A second is counted from just after one beat to the same moment a
        // second later, so beats exactly a second apart are not in one.
        for recent in &mut self.recent {
            while recent.front().is_some_and(|&at| self.clock - at > 0.999) {
                recent.pop_front();
            }
        }
        for hit in hits {
            let player = if self.two { hit.player.min(1) as usize } else { 0 };
            let kit = Kit::of(player, self.two, w, h);
            let drum = if hit.x < kit.cx { 0 } else { 1 };
            self.beats[player][drum] += 1;
            self.struck[player][drum] = 1.0;
            let x = kit.drum(drum).0;
            if drum == 0 {
                // The low drum: a thud.
                out.play_at(Sfx::new(Wave::Sine, 150.0, 62.0, 0.16, 0.34), x, w);
                out.play_at(Sfx::new(Wave::Noise, 900.0, 300.0, 0.03, 0.14), x, w);
            } else {
                // The high drum: a crack.
                out.play_at(Sfx::new(Wave::Noise, 3200.0, 900.0, 0.09, 0.24), x, w);
                out.play_at(Sfx::new(Wave::Triangle, 240.0, 170.0, 0.07, 0.2), x, w);
            }
            if self.versus()[player] % CRASH_EVERY == 0 {
                self.crashed[player] = 1.0;
                out.play_at(Sfx::new(Wave::Noise, 7000.0, 3000.0, 0.5, 0.16), kit.cx, w);
            }
            let recent = &mut self.recent[player];
            recent.push_back(self.clock);
            self.fastest[player] = self.fastest[player].max(recent.len() as u32);
        }
        if self.clock >= t.seconds {
            if self.two {
                self.shell.finish_versus(out);
            } else {
                self.shell.finish(self.versus()[0], out);
            }
        }
    }
}

/// Where a player's two drums and cymbal are.
struct Kit {
    cx: f32,
    /// The height of the middle of the drums' skins, how far each drum is
    /// from the middle of the kit, and how wide a skin is from its middle.
    y: f32,
    apart: f32,
    r: f32,
}

impl Kit {
    fn of(player: usize, two: bool, w: f32, h: f32) -> Self {
        let u = h / 900.0;
        if two {
            Self { cx: w * (0.25 + 0.5 * player as f32), y: h - 330.0 * u, apart: (0.115 * w).min(150.0 * u), r: (0.095 * w).min(124.0 * u) }
        } else {
            Self { cx: w / 2.0, y: h - 340.0 * u, apart: (0.2 * w).min(230.0 * u), r: (0.17 * w).min(190.0 * u) }
        }
    }

    /// The middle of a drum's skin: 0 the left drum, 1 the right.
    fn drum(&self, drum: usize) -> (f32, f32) {
        (self.cx + if drum == 0 { -self.apart } else { self.apart }, self.y)
    }
}

/// A drum seen from a little above, the middle of its skin at (`x`, `y`) and
/// the skin `r` across from its middle. `struck` is 1 just after a hit.
fn draw_drum(g: &mut Shapes, x: f32, y: f32, r: f32, shell: u32, struck: f32) {
    let (flat, deep) = (r * 0.3, r * 0.74);
    // Legs, then the shell from the skin down to its rounded bottom.
    for side in [-1.0, 1.0] {
        g.line(x + side * r * 0.5, y + deep, x + side * r * 0.82, y + deep + r * 0.5, r * 0.07, rgb(0x2B2F38, 1.0));
    }
    g.ellipse(x, y + deep, r, flat, 0.0, rgb(shell, 1.0));
    g.rect(x - r, y, 2.0 * r, deep, rgb(shell, 1.0));
    g.rect(x - r, y + deep * 0.42, 2.0 * r, deep * 0.1, rgb(0xFFFFFF, 0.25));
    g.ellipse(x, y + deep, r, flat, 0.0, rgb(0x000000, 0.18));
    for lug in 0..5 {
        let across = (lug as f32 - 2.0) / 2.4;
        let lx = x + across * r * 0.92;
        let drop = flat * (1.0 - across * across).max(0.0).sqrt();
        g.rect(lx - r * 0.025, y + drop + r * 0.04, r * 0.05, deep * 0.5, rgb(RIM, 0.9));
    }
    // The rim, and the skin, which dips and lights up when it is hit.
    g.ellipse(x, y + r * 0.03, r * 1.04, flat * 1.08, 0.0, rgb(RIM, 1.0));
    g.ellipse(x, y, r * 0.94, flat * 0.92, 0.0, rgb(SKIN, 1.0));
    g.ellipse(x, y, r * 0.94, flat * 0.92, 0.0, rgb(AMBER, 0.55 * struck));
    if struck > 0.0 {
        let spread = 1.0 - struck;
        g.ellipse(x, y, r * (0.25 + 0.6 * spread), flat * (0.25 + 0.6 * spread), 0.0, rgb(0xFFFFFF, 0.7 * struck));
        g.ellipse(x, y, r * (0.15 + 0.6 * spread), flat * (0.15 + 0.6 * spread), 0.0, rgb(SKIN, struck));
    } else {
        g.ellipse(x, y, r * 0.2, flat * 0.2, 0.0, rgb(0x000000, 0.06));
    }
}

/// A cymbal on a stand, its middle at (`x`, `y`), `r` across from its
/// middle, standing on the floor at `floor`. `crashed` is 1 just after a crash.
fn draw_cymbal(g: &mut Shapes, x: f32, y: f32, r: f32, floor: f32, crashed: f32) {
    let tilt = 0.22 * crashed * (crashed * 30.0).sin();
    g.rect(x - r * 0.03, y, r * 0.06, floor - y, rgb(0x8E98A6, 1.0));
    for side in [-1.0, 1.0] {
        g.line(x, floor - r * 0.5, x + side * r * 0.45, floor, r * 0.05, rgb(0x8E98A6, 1.0));
    }
    g.ellipse(x, y, r, r * 0.17, -0.12 + tilt, rgb(BRASS, 1.0));
    g.ellipse(x, y - r * 0.02, r * 0.7, r * 0.11, -0.12 + tilt, rgb(0xFFFFFF, 0.16 + 0.5 * crashed));
    g.ellipse(x, y - r * 0.04, r * 0.16, r * 0.07, -0.12 + tilt, rgb(0xB8860B, 1.0));
}

/// A drumstick in a hand at (`x`, `y`), pointing down at the drum at `to`.
fn draw_stick(g: &mut Shapes, x: f32, y: f32, to: (f32, f32), long: f32, color: u32, alpha: f32) {
    let (dx, dy) = (to.0 - x, (to.1 - y).max(long * 0.6));
    let reach = dx.hypot(dy).max(1.0);
    let tip = (x + dx / reach * long, y + dy / reach * long);
    g.line(x, y, tip.0, tip.1, long * 0.07, rgb(0xE6C89A, alpha));
    g.circle(tip.0, tip.1, long * 0.06, rgb(0xF3DDB8, alpha));
    g.circle(x, y, long * 0.17, rgb(color, 0.85 * alpha));
    g.arc(x, y, long * 0.22, long * 0.03, 1.0, rgb(PAPER, 0.9 * alpha));
}

impl Game for DrumRoll {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        self.level = input.level;
        if self.shell.menus(input, w, h, out) {
            self.begin(input.players);
        }
        if self.shell.playing() {
            self.update_round(input, w, h, out);
        }
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());
        match self.shell.phase {
            Phase::Ready => {
                let rules = format!("EVERY HIT DOWN IS A BEAT   BOTH HANDS COUNT   {} SECONDS", tuning(input.level).seconds);
                let front = Front { title: "DRUM ROLL", tagline: "POUND THE DRUMS AS FAST AS YOU CAN.", rules: &rules };
                self.shell.draw_ready(g, input, &front);
                cover(g, w / 2.0, 150.0 * u, u * 1.15);
            }
            Phase::Playing => {
                let t = tuning(self.level);
                let players = if self.two { 2 } else { 1 };
                for player in 0..players {
                    let kit = Kit::of(player, self.two, w, h);
                    let floor = kit.y + kit.r * 1.3;
                    g.ellipse(kit.cx, floor, kit.apart + kit.r * 1.25, kit.r * 0.3, 0.0, rgb(0x000000, 0.3));
                    draw_cymbal(g, kit.cx, kit.y - kit.r * 0.95, kit.r * 0.62, floor - kit.r * 0.2, self.crashed[player]);
                    for drum in 0..2 {
                        let (x, y) = kit.drum(drum);
                        draw_drum(g, x, y, kit.r, SHELLS[drum], self.struck[player][drum]);
                        g.text_centered(x, y + kit.r * 1.34, 2.6 * u, &self.beats[player][drum].to_string(), rgb(MUTED, 1.0));
                    }
                    // How fast they are going: a block for each beat in the last second.
                    let lit = self.recent[player].len().min(METER);
                    let (block, gap) = (kit.r * 0.14, kit.r * 0.05);
                    let left = kit.cx - (METER as f32 * (block + gap) - gap) / 2.0;
                    let top = kit.y - kit.r * 1.62;
                    for i in 0..METER {
                        let color = if i >= lit { rgb(0xFFFFFF, 0.14) } else if i < 4 { rgb(GREEN, 1.0) } else if i < 8 { rgb(AMBER, 1.0) } else { rgb(0xFF5A6E, 1.0) };
                        g.rrect(left + i as f32 * (block + gap), top - block * (0.2 * i as f32), block, block * (1.0 + 0.2 * i as f32), block * 0.25, color);
                    }
                    g.text_centered(kit.cx, top + block * 1.5, 2.2 * u, "BEATS A SECOND", rgb(MUTED, 1.0));
                    if self.crashed[player] > 0.0 {
                        let total = self.versus()[player];
                        g.text_centered(kit.cx, kit.y - kit.r * 2.25 - (1.0 - self.crashed[player]) * 30.0 * u, 6.0 * u, &format!("{total}!"), rgb(BRASS, self.crashed[player].min(0.5) * 2.0));
                    }
                }
                for c in &input.cursors {
                    let player = if self.two { c.player.min(1) as usize } else { 0 };
                    let kit = Kit::of(player, self.two, w, h);
                    let drum = if c.x < kit.cx { 0 } else { 1 };
                    let color = if self.two { ui::PLAYER_COLORS[player] } else { ui::CYAN };
                    draw_stick(g, c.x, c.y, kit.drum(drum), kit.r * 0.9, color, if self.hands.ready(c.id) { 1.0 } else { 0.5 });
                }
                if self.two {
                    ui::divider(g);
                    ui::versus_scores(g, self.versus(), None);
                } else {
                    self.shell.draw_score(g, self.versus()[0]);
                }
                ui::timer_bar(g, if self.countdown > 0.0 { t.seconds } else { t.seconds - self.clock }, t.seconds);
                if self.countdown > 0.0 {
                    g.circle(w / 2.0, 300.0 * u, 96.0 * u, rgb(PANEL, 0.88));
                    g.text_centered(w / 2.0, 300.0 * u - 56.0 * u, 16.0 * u, &format!("{}", self.countdown.ceil() as u32), rgb(PAPER, 1.0));
                }
                let hint = if input.cursors.is_empty() {
                    Some(("RAISE YOUR HANDS", AMBER))
                } else if self.countdown > 0.0 {
                    Some(("GET READY TO DRUM", MUTED))
                } else if self.versus() == [0; 2] || self.clock < 3.0 {
                    Some(("HIT DOWN, LIFT, HIT AGAIN. BOTH HANDS COUNT.", PAPER))
                } else {
                    None
                };
                if let Some((text, color)) = hint {
                    g.text_centered(w / 2.0, 130.0 * u, 3.0 * u, text, rgb(color, 1.0));
                }
                ui::tracking_chip(g, input);
                ui::chip(g, true, "ESC = PAUSE", None);
            }
            Phase::Over { .. } => {
                let seconds = tuning(self.level).seconds;
                let totals = self.versus();
                if self.two {
                    let rows = [
                        ("BEATS", totals.map(|n| n.to_string())),
                        ("MOST IN A SECOND", self.fastest.map(|n| n.to_string())),
                        ("LEFT AND RIGHT DRUM", self.beats.map(|drums| format!("{} AND {}", drums[0], drums[1]))),
                    ];
                    self.shell.draw_versus(g, input, "DRUM ROLL   TWO PLAYERS   TIME IS UP", totals, &rows);
                    return;
                }
                let stats = [
                    ("MOST IN A SECOND", self.fastest[0].to_string(), AMBER),
                    ("A SECOND", format!("{:.1}", totals[0] as f32 / seconds), PAPER),
                    ("LEFT AND RIGHT", format!("{} AND {}", self.beats[0][0], self.beats[0][1]), PAPER),
                ];
                self.shell.draw_over(g, input, "DRUM ROLL   BEATS PLAYED", totals[0], stats);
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
        // A drumming hand is often an open one.
        false
    }
}

/// The picture on this game's library card: two drums, a cymbal and a pair
/// of sticks.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    let floor = cy + 54.0 * u;
    draw_cymbal(g, cx, cy - 48.0 * u, 40.0 * u, floor, 0.0);
    draw_drum(g, cx - 62.0 * u, cy - 4.0 * u, 52.0 * u, SHELLS[0], 0.0);
    draw_drum(g, cx + 62.0 * u, cy - 4.0 * u, 52.0 * u, SHELLS[1], 0.6);
    g.line(cx - 132.0 * u, cy - 62.0 * u, cx - 76.0 * u, cy - 14.0 * u, 5.0 * u, rgb(0xE6C89A, 1.0));
    g.circle(cx - 76.0 * u, cy - 14.0 * u, 5.0 * u, rgb(0xF3DDB8, 1.0));
    g.line(cx + 132.0 * u, cy - 50.0 * u, cx + 72.0 * u, cy - 8.0 * u, 5.0 * u, rgb(0xE6C89A, 1.0));
    g.circle(cx + 72.0 * u, cy - 8.0 * u, 5.0 * u, rgb(0xF3DDB8, 1.0));
}

arcade_sdk::export_game!(drum_roll, DrumRoll, cover);

#[cfg(test)]
mod tests {
    use super::*;
    use arcade_sdk::Sfx;

    const W: f32 = 1440.0;
    const H: f32 = 900.0;
    const DT: f32 = 1.0 / 60.0;

    /// Plays a round with stand-in hands, each (drummer, hand id, player),
    /// until it ends, and returns the game and every sound it made. The
    /// hands start drumming when the count is over.
    fn play(level: Level, players: u8, hands: &[(Drummer, u32, u8)]) -> (DrumRoll, Vec<Sfx>) {
        let mut game = DrumRoll::new(false, 1);
        let mut out = Out::default();
        let cursors = |game: &DrumRoll| hands.iter().map(|(drummer, id, player)| drummer.hand(*id, *player, game.clock(), H)).collect::<Vec<_>>();
        game.update(&Input { dt: DT, level, players, cursors: cursors(&game), confirm: true, ..Default::default() }, W, H, &mut out);
        for _ in 0..(60.0 / DT) as usize {
            if !game.playing() {
                break;
            }
            game.update(&Input { dt: DT, level, players, cursors: cursors(&game), ..Default::default() }, W, H, &mut out);
        }
        assert!(matches!(game.shell.phase, Phase::Over { .. }), "the round never ended");
        (game, out.sounds)
    }

    #[test]
    fn every_hit_is_a_beat_for_thirty_seconds() {
        let (game, _) = play(Level::Normal, 1, &[(Drummer::new(500.0, 4.0, 0.2), 1, 0)]);
        let (beats, left, right, fastest) = game.progress();
        // Four hits a second for thirty seconds, all on the left drum.
        assert!(beats.abs_diff(120) <= 2, "{beats} beats");
        assert_eq!((left, right), (beats, 0));
        // Four, or five when a hit lands a frame early.
        assert!((4..=5).contains(&fastest), "{fastest} in the quickest second");
        assert!((game.clock() - ROUND_SECONDS).abs() < 0.1);
    }

    #[test]
    fn a_hand_plays_the_drum_on_its_side_and_two_hands_play_both() {
        let (game, _) = play(Level::Normal, 1, &[(Drummer::new(500.0, 3.0, 0.2), 1, 0), (Drummer::new(940.0, 2.0, 0.2), 2, 0)]);
        let (beats, left, right, _) = game.progress();
        assert!(left.abs_diff(90) <= 2 && right.abs_diff(60) <= 2, "{left} on the left, {right} on the right");
        assert_eq!(beats, left + right);
    }

    #[test]
    fn the_cymbal_crashes_every_25_beats() {
        let (game, sounds) = play(Level::Normal, 1, &[(Drummer::new(500.0, 4.0, 0.2), 1, 0)]);
        // A crash is the only sound that lasts half a second.
        let crashes = sounds.iter().filter(|sfx| sfx.seconds == 0.5).count() as u32;
        assert_eq!(crashes, game.progress().0 / CRASH_EVERY);
        assert!(crashes >= 4);
    }

    #[test]
    fn a_hand_held_still_or_only_trembling_plays_nothing() {
        assert_eq!(play(Level::Normal, 1, &[(Drummer::new(700.0, 0.0, 0.2), 1, 0)]).0.progress().0, 0);
        assert_eq!(play(Level::Normal, 1, &[(Drummer::new(700.0, 5.0, 0.04), 1, 0)]).0.progress().0, 0);
    }

    #[test]
    fn with_two_players_each_has_a_kit_and_the_most_beats_wins() {
        // Player 1 on the left drum of the left kit, player 2 on the right drum of the right kit.
        let (game, _) = play(Level::Normal, 2, &[(Drummer::new(250.0, 2.0, 0.2), 1, 0), (Drummer::new(1200.0, 3.0, 0.2), 2, 1)]);
        let [one, two] = game.versus();
        assert!(one.abs_diff(60) <= 2 && two.abs_diff(90) <= 2, "{one} against {two}");
        assert_eq!((game.beats[0][1], game.beats[1][0]), (0, 0));
    }

    #[test]
    fn nothing_is_played_before_the_count_is_over() {
        let mut game = DrumRoll::new(false, 1);
        let drummer = Drummer::new(700.0, 4.0, 0.2);
        let mut seconds = 0.0;
        game.update(&Input { dt: DT, confirm: true, cursors: vec![drummer.hand(1, 0, seconds, H)], ..Default::default() }, W, H, &mut Out::default());
        while game.countdown > 0.05 {
            seconds += DT;
            game.update(&Input { dt: DT, cursors: vec![drummer.hand(1, 0, seconds, H)], ..Default::default() }, W, H, &mut Out::default());
        }
        assert_eq!(game.progress().0, 0);
    }

    #[test]
    fn kids_play_a_shorter_round_with_a_smaller_hit_and_advanced_needs_a_bigger_one() {
        let (k, n, a) = (tuning(Level::Kids), tuning(Level::Normal), tuning(Level::Advanced));
        assert!(k.stroke < n.stroke && n.stroke < a.stroke && k.quick > n.quick && n.quick > a.quick && k.seconds < n.seconds);
        // A small hit, a twelfth of the screen: enough on Kids only.
        let small = |level| play(level, 1, &[(Drummer::new(500.0, 3.0, 0.08), 1, 0)]).0;
        let kids = small(Level::Kids);
        assert!(kids.progress().0.abs_diff(60) <= 2 && (kids.clock() - 20.0).abs() < 0.1, "{:?}", kids.progress());
        assert_eq!((small(Level::Normal).progress().0, small(Level::Advanced).progress().0), (0, 0));
    }
}

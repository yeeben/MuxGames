//! Drum Roll: pound the drums as fast as you can.
//!
//! Two drums stand side by side on the clouds with a gong behind them. Every quick
//! downward hit of a hand is a beat on the drum under it: the left drum for
//! a hand on the left, the right drum for a hand on the right. A hand has to
//! come back up before its next hit counts (see `arcade_sdk::strokes`). The
//! score is the number of beats before the time runs out, and the gong
//! crashes every 25.
//!
//! With two players in view each has a kit on their half of the screen, and
//! whoever plays the most beats wins.

mod look;

use std::collections::VecDeque;

use arcade_sdk::party;
use arcade_sdk::strokes::Strokes;
pub use arcade_sdk::strokes::Striker as Drummer;
use arcade_sdk::ui::{self, AMBER, Front, PAPER, Phase, Shell};
use arcade_sdk::{Game, Input, Level, Out, Pointer, Sfx, Shapes, Wave};

pub const ROUND_SECONDS: f32 = 30.0;
/// How far down a hand has to go for a hit, in screen heights, and how
/// quickly it has to go that far, in seconds.
pub const STROKE: f32 = 0.09;
pub const QUICK: f32 = 0.35;
/// The gong crashes every this many beats.
pub const CRASH_EVERY: u32 = 25;
const COUNTDOWN: f32 = 3.0;
/// The lights under a kit show the beats in the last second, up to this many.
const METER: usize = 12;

/// One hit in this many on a drum brings lightning down on it. One on every
/// hit would flicker, which is bad for some people's eyes.
const BOLT_EVERY: u32 = 3;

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
    /// 1 just after a hit, fading to 0, for each player's two drums and gong.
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
            if ui::count_down(&mut self.countdown, dt, out) {
                out.play(ui::sfx_go());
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

/// Where a player's two drums and gong are.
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
            Self { cx: w * (0.25 + 0.5 * player as f32), y: h - 336.0 * u, apart: (0.114 * w).min(164.0 * u), r: (0.108 * w).min(156.0 * u) }
        } else {
            Self { cx: w / 2.0, y: h - 352.0 * u, apart: (0.2 * w).min(288.0 * u), r: (0.18 * w).min(260.0 * u) }
        }
    }

    /// The middle of a drum's skin: 0 the left drum, 1 the right.
    fn drum(&self, drum: usize) -> (f32, f32) {
        (self.cx + if drum == 0 { -self.apart } else { self.apart }, self.y)
    }
}

impl DrumRoll {
    /// One player's drums and gong, and the moon with their face over them.
    fn draw_kit(&self, g: &mut Shapes, input: &Input, player: usize, now: f32) {
        let (w, h, u) = (g.w, g.h, g.unit());
        let kit = Kit::of(player, self.two, w, h);
        let (moon, size) = ((kit.cx, if self.two { 246.0 } else { 248.0 } * u), if self.two { 72.0 } else { 88.0 } * u);
        let face = input
            .bodies
            .iter()
            .filter_map(party::head_of)
            .filter(|head| !self.two || (head.0 < w / 2.0) == (player == 0))
            .min_by(|a, b| (a.0 - kit.cx).abs().total_cmp(&(b.0 - kit.cx).abs()));
        let gong = (kit.cx, kit.y - 0.26 * kit.r, 0.34 * kit.r);
        look::draw_gong(g, gong.0, gong.1, gong.2, (moon.0, moon.1 + 0.75 * size), self.crashed[player]);
        look::draw_moon(g, moon.0, moon.1, size, face, now);
        if self.countdown > 0.0 {
            ui::callout(g, moon.0, moon.1 - 0.52 * size, size / 6.0, &format!("{}", self.countdown.ceil() as u32), PAPER, 1.0);
        }
        for drum in 0..2 {
            let (x, y) = kit.drum(drum);
            let beats = self.beats[player][drum];
            look::draw_drum(g, drum, x, y, kit.r, self.struck[player][drum], beats % BOLT_EVERY == 1);
            ui::callout(g, x, y + 0.6 * kit.r, 0.024 * kit.r, &beats.to_string(), PAPER, 1.0);
        }
        // How fast they are going: a light for each beat in the last second.
        look::draw_lights(g, kit.cx, h - if self.two { 104.0 } else { 54.0 } * u, self.recent[player].len().min(METER), METER);
        let crashed = self.crashed[player];
        if crashed > 0.0 {
            let up = (1.0 - crashed) * 30.0 * u;
            ui::callout(g, kit.cx, gong.1 - 34.0 * u - up, 7.0 * u, &format!("BOOM! {}", self.versus()[player]), AMBER, crashed.min(0.5) * 2.0);
        }
    }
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
        let now = (input.now % 3600.0) as f32;
        match self.shell.phase {
            Phase::Ready => {
                look::draw_sky(g, now);
                look::dim(g);
                let rules = format!("EVERY HIT DOWN IS A BEAT   BOTH HANDS COUNT   {} SECONDS", tuning(input.level).seconds);
                let front = Front { title: "DRUM ROLL", tagline: "POUND THE DRUMS AS FAST AS YOU CAN.", rules: &rules };
                self.shell.draw_ready(g, input, &front);
                look::draw_emblem(g, w / 2.0, 96.0 * u, u);
            }
            Phase::Playing => {
                let t = tuning(self.level);
                look::draw_sky(g, now);
                for player in 0..if self.two { 2 } else { 1 } {
                    self.draw_kit(g, input, player, now);
                }
                for c in &input.cursors {
                    let player = if self.two { c.player.min(1) as usize } else { 0 };
                    let kit = Kit::of(player, self.two, w, h);
                    let drum = if c.x < kit.cx { 0 } else { 1 };
                    let color = if self.two { ui::PLAYER_COLORS[player] } else { ui::CYAN };
                    look::draw_beater(g, c.x, c.y, kit.drum(drum), kit.r * 0.72, color, if self.hands.ready(c.id) { 1.0 } else { 0.6 });
                }
                if self.two {
                    ui::divider(g);
                    ui::versus_scores(g, self.versus(), None);
                } else {
                    self.shell.draw_score(g, self.versus()[0]);
                }
                ui::timer_bar(g, if self.countdown > 0.0 { t.seconds } else { t.seconds - self.clock }, t.seconds);
                let hint = if input.cursors.is_empty() {
                    Some(("RAISE YOUR HANDS", AMBER))
                } else if self.countdown > 0.0 {
                    Some(("GET READY TO DRUM", PAPER))
                } else if self.versus() == [0; 2] || self.clock < 3.0 {
                    Some(("HIT DOWN, LIFT, HIT AGAIN. BOTH HANDS COUNT.", PAPER))
                } else {
                    None
                };
                if let Some((text, color)) = hint {
                    ui::callout(g, w / 2.0, 366.0 * u, 3.8 * u, text, color, 1.0);
                }
                ui::tracking_chip(g, input);
                ui::chip(g, true, "ESC = PAUSE", None);
            }
            Phase::Over { .. } => {
                look::draw_sky(g, now);
                look::dim(g);
                let seconds = tuning(self.level).seconds;
                let totals = self.versus();
                if self.two {
                    let rows = [
                        ("BEATS", totals.map(|n| n.to_string())),
                        ("MOST IN A SECOND", self.fastest.map(|n| n.to_string())),
                        ("LEFT AND RIGHT DRUM", self.beats.map(|drums| format!("{} AND {}", drums[0], drums[1]))),
                    ];
                    self.shell.draw_versus(g, "DRUM ROLL   TWO PLAYERS   TIME IS UP", totals, &rows);
                    return;
                }
                let stats = [
                    ("MOST IN A SECOND", self.fastest[0].to_string(), AMBER),
                    ("A SECOND", format!("{:.1}", totals[0] as f32 / seconds), PAPER),
                    ("LEFT AND RIGHT", format!("{} AND {}", self.beats[0][0], self.beats[0][1]), PAPER),
                ];
                self.shell.draw_over(g, "DRUM ROLL   BEATS PLAYED", totals[0], stats);
            }
        }
    }

    fn camera_brightness(&self) -> f32 {
        if self.shell.playing() { 0.6 } else { 0.2 }
    }

    fn pointer(&self) -> Pointer {
        Pointer::Palm
    }

    /// For the players' faces. Nothing is played with them.
    fn wants_bodies(&self) -> bool {
        true
    }

    fn in_play(&self) -> bool {
        self.shell.playing()
    }
}

pub use look::cover;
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
            if !game.in_play() {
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
    fn the_gong_crashes_every_25_beats() {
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

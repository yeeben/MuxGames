//! Chop Chop: chop carrots as fast as you can.
//!
//! A carrot lies on a chopping board, and three rabbits are waiting for it. Every quick downward chop of a hand
//! cuts one slice off it, and a hand has to come back up before its next
//! chop counts (see `arcade_sdk::strokes`). When a carrot is all slices the
//! next one is already there.
//! The score is the number of slices cut before the time runs out.
//!
//! With two players in view each has a board on their half of the screen,
//! and whoever cuts the most slices wins.

mod look;

use std::collections::VecDeque;

use arcade_sdk::strokes::Strokes;
pub use arcade_sdk::strokes::Striker as Chopper;
use arcade_sdk::ui::{self, AMBER, Front, PAPER, Phase, Shell};
use arcade_sdk::{Game, Input, Level, Out, Pointer, Sfx, Shapes, Wave, note};

pub const ROUND_SECONDS: f32 = 30.0;
/// How far down a hand has to go for a chop, in screen heights, and how
/// quickly it has to go that far, in seconds.
pub const STROKE: f32 = 0.10;
pub const QUICK: f32 = 0.35;
/// How many slices are in a carrot.
pub const SLICES: u32 = 8;
const COUNTDOWN: f32 = 3.0;

/// The numbers that differ between the difficulty levels.
pub struct Tuning {
    pub stroke: f32,
    pub quick: f32,
    pub slices: u32,
}

pub fn tuning(level: Level) -> Tuning {
    level.pick(
        Tuning { stroke: 0.07, quick: 0.5, slices: 6 },
        Tuning { stroke: STROKE, quick: QUICK, slices: SLICES },
        Tuning { stroke: 0.14, quick: 0.3, slices: 10 },
    )
}

/// A slice in the air, on its way off the board.
struct Slice {
    player: usize,
    at: (f32, f32),
    v: (f32, f32),
    r: f32,
    age: f32,
}

pub struct ChopChop {
    level: Level,
    shell: Shell,
    two: bool,
    /// Seconds left of the count, then seconds into the round.
    countdown: f32,
    clock: f32,
    /// Reads the chops from the hands (see `arcade_sdk::strokes`).
    hands: Strokes,
    /// Slices cut by each player, and each one's quickest second.
    score: [u32; 2],
    recent: [VecDeque<f32>; 2],
    fastest: [u32; 2],
    /// 1 just after a chop, fading to 0: the knife is down.
    knife: [f32; 2],
    flying: Vec<Slice>,
}

impl ChopChop {
    /// With `saved` false, scores are not read from or written to disk.
    /// Nothing in a round is left to chance, so the seed is not used.
    pub fn new(saved: bool, _seed: u64) -> Self {
        Self {
            level: Level::Normal,
            shell: Shell::new("chop-chop", saved).for_one_or_two(),
            two: false,
            countdown: COUNTDOWN,
            clock: 0.0,
            hands: Strokes::new(),
            score: [0; 2],
            recent: [VecDeque::new(), VecDeque::new()],
            fastest: [0; 2],
            knife: [0.0; 2],
            flying: Vec::new(),
        }
    }

    fn begin(&mut self, players: u8) {
        self.two = players == 2;
        (self.countdown, self.clock) = (COUNTDOWN, 0.0);
        (self.score, self.fastest, self.knife) = ([0; 2], [0; 2], [0.0; 2]);
        self.recent.iter_mut().for_each(VecDeque::clear);
        self.hands.clear();
        self.flying.clear();
    }

    /// For the test bot: the centre of the button that starts a round, if one is showing.
    pub fn button(&self) -> Option<(f32, f32)> {
        self.shell.button()
    }

    /// For the test bot: seconds into the round, once the count is over.
    pub fn clock(&self) -> f32 {
        self.clock
    }

    /// Slices cut by each player; a one-player round uses the first.
    pub fn versus(&self) -> [u32; 2] {
        self.score
    }

    /// For the test bot: (slices, whole carrots, most slices in one second).
    pub fn progress(&self) -> (u32, u32, u32) {
        (self.score[0], self.score[0] / tuning(self.level).slices, self.fastest[0])
    }

    fn update_round(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        let dt = input.dt.min(0.05);
        let u = h / 900.0;
        let t = tuning(self.level);
        let two = self.two;
        let chopped: Vec<usize> = self.hands.update(&input.cursors, dt, h, t.stroke, t.quick).iter().map(|chop| if two { chop.player.min(1) as usize } else { 0 }).collect();
        self.knife.iter_mut().for_each(|k| *k = (*k - dt * 7.0).max(0.0));
        for slice in &mut self.flying {
            slice.age += dt;
            slice.v.1 += 2200.0 * u * dt;
            slice.at = (slice.at.0 + slice.v.0 * dt, slice.at.1 + slice.v.1 * dt);
        }
        self.flying.retain(|slice| slice.age < 0.45);

        if self.countdown > 0.0 {
            if ui::count_down(&mut self.countdown, dt, out) {
                out.play(ui::sfx_go());
            }
            return;
        }
        self.clock += dt;
        for player in chopped {
            let board = Board::of(player, self.two, w, h);
            let cut = self.score[player] % t.slices;
            let (x, r) = board.cut(cut + 1, t.slices);
            self.score[player] += 1;
            self.knife[player] = 1.0;
            let n = self.score[player] as f32;
            self.flying.push(Slice { player, at: (x + 10.0 * u, board.carrot_y), v: ((240.0 + 60.0 * (n * 2.4).sin()) * u, -(420.0 + 90.0 * (n * 1.7).cos()) * u), r, age: 0.0 });
            // A knock on the board, and a note when the carrot is finished.
            out.play_at(Sfx::new(Wave::Noise, 2400.0, 600.0, 0.04, 0.3), board.cx, w);
            out.play_at(Sfx::new(Wave::Sine, 190.0, 110.0, 0.07, 0.3), board.cx, w);
            if self.score[player] % t.slices == 0 {
                out.play_at(Sfx::new(Wave::Triangle, note(7.0), note(12.0), 0.14, 0.2), board.cx, w);
            }
            let recent = &mut self.recent[player];
            recent.push_back(self.clock);
            // Chops exactly a second apart are not in the same second.
            while recent.front().is_some_and(|&at| self.clock - at > 0.999) {
                recent.pop_front();
            }
            self.fastest[player] = self.fastest[player].max(recent.len() as u32);
        }
        if self.clock >= ROUND_SECONDS {
            self.flying.clear();
            if self.two {
                self.shell.finish_versus(out);
            } else {
                self.shell.finish(self.score[0], out);
            }
        }
    }
}

/// Where a player's chopping board is.
struct Board {
    cx: f32,
    /// The board's top edge and its width.
    top: f32,
    wide: f32,
    /// The height of the middle of the carrot, and its ends.
    carrot_y: f32,
    left: f32,
    right: f32,
    /// How thick the carrot is at its top end.
    thick: f32,
}

impl Board {
    fn of(player: usize, two: bool, w: f32, h: f32) -> Self {
        let u = h / 900.0;
        let (cx, wide) = if two { (w * (0.25 + 0.5 * player as f32), (0.44 * w).min(560.0 * u)) } else { (w / 2.0, (0.8 * w).min(840.0 * u)) };
        let (top, thick) = (h - 256.0 * u, 0.062 * wide);
        Self { cx, top, wide, carrot_y: top + 0.03 * wide, left: cx - wide * 0.34, right: cx + wide * 0.3, thick }
    }

    /// How thick the carrot is at `x`: it tapers to the tip, on the right.
    fn thick_at(&self, x: f32) -> f32 {
        self.thick * (1.0 - 0.6 * ((x - self.left) / (self.right - self.left)).clamp(0.0, 1.0))
    }

    /// Where the carrot ends once `cut` of its `slices` are off, and how
    /// thick it is there. Slices come off the tip first.
    fn cut(&self, cut: u32, slices: u32) -> (f32, f32) {
        let x = self.right - (self.right - self.left) * 0.86 * cut as f32 / slices as f32;
        (x, self.thick_at(x))
    }
}

impl Game for ChopChop {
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
                look::draw_kitchen(g);
                look::dim(g);
                let rules = format!("EVERY CHOP CUTS A SLICE   LIFT YOUR HAND TO CHOP AGAIN   {ROUND_SECONDS} SECONDS");
                let front = Front { title: "CHOP CHOP", tagline: "CHOP THE CARROTS AS FAST AS YOU CAN.", rules: &rules };
                self.shell.draw_ready(g, input, &front);
                look::draw_emblem(g, w / 2.0, 130.0 * u, u);
            }
            Phase::Playing => {
                let t = tuning(self.level);
                look::draw_kitchen(g);
                if !self.two {
                    look::draw_soup(g, now);
                }
                for player in 0..if self.two { 2 } else { 1 } {
                    let board = Board::of(player, self.two, w, h);
                    look::draw_board(g, board.cx, board.top + 0.1 * board.wide, board.wide, self.score[player]);
                    let cut = self.score[player] % t.slices;
                    let (end, r) = board.cut(cut, t.slices);
                    look::draw_carrot(g, board.left, board.carrot_y, board.thick, (cut > 0).then_some((end, r)));
                    // The cleaver is over where the next cut will be, and
                    // comes down on the board with every chop.
                    let (next, _) = board.cut(cut + 1, t.slices);
                    let down = self.knife[player];
                    let size = if self.two { 116.0 } else { 170.0 } * u;
                    look::draw_cleaver(g, next, board.carrot_y + r - (1.0 - down) * (r * 2.0 + 0.5 * size), size, down);
                    if down > 0.0 {
                        look::draw_chips(g, if cut > 0 { end } else { next }, board.carrot_y, 1.8 * board.thick, down, self.score[player]);
                    }
                    for slice in self.flying.iter().filter(|slice| slice.player == player) {
                        look::draw_slice(g, slice.at.0, slice.at.1, slice.r, slice.age, 1.0 - (slice.age / 0.45).powi(2));
                    }
                    if let Some(last) = self.flying.iter().rev().find(|slice| slice.player == player) {
                        ui::points(g, board.right + 1.4 * board.thick, board.carrot_y - (70.0 + 60.0 * last.age) * u, 5.4 * u, "+1", 0xFFB020, last.age, 0.45);
                    }
                }
                for c in &input.cursors {
                    let color = if self.two { ui::PLAYER_COLORS[c.player.min(1) as usize] } else { ui::CYAN };
                    look::draw_hand(g, c.x, c.y, color, self.hands.ready(c.id));
                }
                if self.two {
                    ui::versus_scores(g, self.score, None);
                    // Between the clock and player 2's score, or under that on a
                    // screen with no room there.
                    let (from, to) = (w / 2.0 + 270.0 * u, w - ui::edge(g, 28.0) - 250.0 * u);
                    let (x, y) = if to - from > 160.0 * u { ((from + to) / 2.0 - 68.0 * u, 36.0 * u) } else { (w - ui::edge(g, 28.0) - 136.0 * u, 184.0 * u) };
                    ui::mirror(g, x, y, 136.0 * u, 85.0 * u, 0xC98A4A);
                } else {
                    self.shell.draw_score(g, self.score[0]);
                    ui::mirror(g, w - ui::edge(g, 44.0) - 230.0 * u, 34.0 * u, 230.0 * u, 144.0 * u, 0xC98A4A);
                }
                ui::timer_bar(g, if self.countdown > 0.0 { ROUND_SECONDS } else { ROUND_SECONDS - self.clock }, ROUND_SECONDS);
                let (lines, chalk) = if input.cursors.is_empty() {
                    (["RAISE YOUR HANDS", ""], AMBER)
                } else if self.countdown > 0.0 {
                    (["GET READY", "TO CHOP"], PAPER)
                } else if self.score == [0; 2] || self.clock < 3.0 {
                    (["CHOP, LIFT, CHOP AGAIN", "BOTH HANDS COUNT"], PAPER)
                } else {
                    (["TODAY: CARROTS", "TOMORROW: CARROTS"], 0xF2F0E2)
                };
                let carrots = |player: usize| match self.score[player] / t.slices {
                    1 => "1 CARROT".to_string(),
                    n => format!("{n} CARROTS"),
                };
                if self.two {
                    look::draw_menu(g, &[0, 1].map(|player| (carrots(player), ui::PLAYER_COLORS[player])), lines, chalk);
                } else {
                    look::draw_menu(g, &[(carrots(0), 0xFF9A3C)], lines, chalk);
                }
                if self.countdown > 0.0 {
                    ui::callout(g, w / 2.0, 330.0 * u, 18.0 * u, &format!("{}", self.countdown.ceil() as u32), PAPER, 1.0);
                }
                ui::tracking_chip(g, input);
                ui::pause_chip(g);
            }
            Phase::Over { .. } => {
                look::draw_kitchen(g);
                look::dim(g);
                let slices = tuning(self.level).slices;
                if self.two {
                    let rows = [
                        ("SLICES", self.score.map(|n| n.to_string())),
                        ("WHOLE CARROTS", self.score.map(|n| (n / slices).to_string())),
                        ("MOST IN A SECOND", self.fastest.map(|n| n.to_string())),
                    ];
                    self.shell.draw_versus(g, "CHOP CHOP   TWO PLAYERS   TIME IS UP", self.score, &rows);
                    return;
                }
                let stats = [
                    ("WHOLE CARROTS", (self.score[0] / slices).to_string(), PAPER),
                    ("MOST IN A SECOND", self.fastest[0].to_string(), AMBER),
                    ("A SECOND", format!("{:.1}", self.score[0] as f32 / ROUND_SECONDS), PAPER),
                ];
                self.shell.draw_over(g, "CHOP CHOP   SLICES CUT", self.score[0], stats);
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
}

pub use look::cover;
arcade_sdk::export_game!(chop_chop, ChopChop, cover);

#[cfg(test)]
mod tests {
    use super::*;
    use arcade_sdk::Cursor;

    const W: f32 = 1440.0;
    const H: f32 = 900.0;
    const DT: f32 = 1.0 / 60.0;

    /// Plays a round with stand-in hands, each (chopper, hand id, player),
    /// until it ends. They start chopping when the count is over.
    fn play(level: Level, players: u8, hands: &[(Chopper, u32, u8)]) -> ChopChop {
        let mut game = ChopChop::new(false, 1);
        let cursors = |game: &ChopChop| hands.iter().map(|(chopper, id, player)| chopper.hand(*id, *player, game.clock(), H)).collect::<Vec<_>>();
        game.update(&Input { dt: DT, level, players, cursors: cursors(&game), confirm: true, ..Default::default() }, W, H, &mut Out::default());
        for _ in 0..(60.0 / DT) as usize {
            if !game.in_play() {
                break;
            }
            game.update(&Input { dt: DT, level, players, cursors: cursors(&game), ..Default::default() }, W, H, &mut Out::default());
        }
        assert!(matches!(game.shell.phase, Phase::Over { .. }), "the round never ended");
        game
    }

    #[test]
    fn every_chop_cuts_one_slice_for_thirty_seconds() {
        let game = play(Level::Normal, 1, &[(Chopper::new(700.0, 3.0, 0.2), 1, 0)]);
        let (slices, carrots, fastest) = game.progress();
        // Three chops a second for thirty seconds.
        assert!(slices.abs_diff(90) <= 2, "{slices} slices");
        assert_eq!(carrots, slices / SLICES);
        // Three, or four when a chop lands a frame early.
        assert!((3..=4).contains(&fastest), "{fastest} in the quickest second");
        assert!((game.clock() - ROUND_SECONDS).abs() < 0.1);
    }

    #[test]
    fn two_hands_chop_twice_as_much_as_one() {
        let one = play(Level::Normal, 1, &[(Chopper::new(500.0, 2.0, 0.2), 1, 0)]).progress().0;
        let two = play(Level::Normal, 1, &[(Chopper::new(500.0, 2.0, 0.2), 1, 0), (Chopper::new(900.0, 2.5, 0.2), 2, 0)]).progress().0;
        assert!(one.abs_diff(60) <= 2 && two.abs_diff(135) <= 4, "{one} then {two}");
    }

    #[test]
    fn a_hand_held_still_or_moved_slowly_or_only_a_little_cuts_nothing() {
        // Still.
        assert_eq!(play(Level::Normal, 1, &[(Chopper::new(700.0, 0.0, 0.2), 1, 0)]).progress().0, 0);
        // A slow wave up and down: far enough, but never quickly enough.
        assert_eq!(play(Level::Normal, 1, &[(Chopper::new(700.0, 0.2, 0.2), 1, 0)]).progress().0, 0);
        // Quick but small: a tremble, not a chop.
        assert_eq!(play(Level::Normal, 1, &[(Chopper::new(700.0, 4.0, 0.05), 1, 0)]).progress().0, 0);
    }

    #[test]
    fn a_hand_has_to_come_back_up_before_it_can_chop_again() {
        let mut game = ChopChop::new(false, 1);
        let step = |game: &mut ChopChop, y: f32, confirm: bool| {
            let cursors = vec![Cursor { player: 0, id: 1, x: 700.0, y }];
            game.update(&Input { dt: DT, cursors, confirm, ..Default::default() }, W, H, &mut Out::default());
        };
        step(&mut game, 300.0, true);
        while game.countdown > 0.0 {
            step(&mut game, 300.0, false);
        }
        // Down 180 pixels in a tenth of a second: one chop, however far it goes.
        for frame in 0..6 {
            step(&mut game, 300.0 + 30.0 * (frame + 1) as f32, false);
        }
        assert_eq!(game.progress().0, 1);
        // Further down still, and staying down: no more.
        for frame in 0..30 {
            step(&mut game, (480.0 + 20.0 * frame as f32).min(700.0), false);
        }
        assert_eq!(game.progress().0, 1);
        // Up a little and down again is not enough of a lift.
        step(&mut game, 680.0, false);
        step(&mut game, 700.0, false);
        assert_eq!(game.progress().0, 1);
        // Back up, then down again: the second slice.
        for frame in 0..6 {
            step(&mut game, 700.0 - 40.0 * (frame + 1) as f32, false);
        }
        for frame in 0..6 {
            step(&mut game, 460.0 + 30.0 * (frame + 1) as f32, false);
        }
        assert_eq!(game.progress().0, 2);
    }

    #[test]
    fn a_hand_the_camera_loses_for_a_moment_mid_chop_still_chops() {
        let mut game = ChopChop::new(false, 1);
        let chopper = Chopper::new(700.0, 2.0, 0.2);
        game.update(&Input { dt: DT, confirm: true, ..Default::default() }, W, H, &mut Out::default());
        let mut frame = 0u32;
        while game.in_play() && frame < 60 * 60 {
            // Out of sight for the fast part of every chop, and back with a new id.
            let into = (game.clock() * 2.0).fract();
            let hidden = game.countdown <= 0.0 && into > 0.05 && into < 0.25;
            let id = 1 + (game.clock() * 2.0) as u32 * 2 + if into >= 0.25 { 1 } else { 0 };
            let cursors = if hidden { Vec::new() } else { vec![chopper.hand(id, 0, game.clock(), H)] };
            game.update(&Input { dt: DT, cursors, ..Default::default() }, W, H, &mut Out::default());
            frame += 1;
        }
        let slices = game.progress().0;
        assert!(slices.abs_diff(60) <= 2, "{slices} slices");
    }

    #[test]
    fn with_two_players_each_chops_their_own_carrot_and_the_most_slices_wins() {
        let game = play(Level::Normal, 2, &[(Chopper::new(360.0, 2.0, 0.2), 1, 0), (Chopper::new(1080.0, 3.0, 0.2), 2, 1)]);
        let [left, right] = game.versus();
        assert!(left.abs_diff(60) <= 2 && right.abs_diff(90) <= 2, "{left} against {right}");
    }

    #[test]
    fn nothing_is_cut_before_the_count_is_over() {
        let mut game = ChopChop::new(false, 1);
        let chopper = Chopper::new(700.0, 4.0, 0.2);
        let mut seconds = 0.0;
        game.update(&Input { dt: DT, confirm: true, cursors: vec![chopper.hand(1, 0, seconds, H)], ..Default::default() }, W, H, &mut Out::default());
        while game.countdown > 0.05 {
            seconds += DT;
            game.update(&Input { dt: DT, cursors: vec![chopper.hand(1, 0, seconds, H)], ..Default::default() }, W, H, &mut Out::default());
        }
        assert_eq!(game.progress().0, 0);
    }

    #[test]
    fn kids_can_chop_with_a_smaller_slower_stroke_and_advanced_needs_a_bigger_one() {
        let (k, n, a) = (tuning(Level::Kids), tuning(Level::Normal), tuning(Level::Advanced));
        assert!(k.stroke < n.stroke && n.stroke < a.stroke && k.quick > n.quick && n.quick > a.quick);
        // A small chop, an eleventh of the screen: enough on Kids only.
        let small = |level| play(level, 1, &[(Chopper::new(700.0, 3.0, 0.09), 1, 0)]).progress().0;
        assert!(small(Level::Kids) >= 85, "{}", small(Level::Kids));
        assert_eq!((small(Level::Normal), small(Level::Advanced)), (0, 0));
        // A carrot is fewer slices on Kids.
        let carrots = |level| play(level, 1, &[(Chopper::new(700.0, 2.0, 0.25), 1, 0)]).progress().1;
        assert!(carrots(Level::Kids) > carrots(Level::Normal) && carrots(Level::Normal) > carrots(Level::Advanced));
    }
}

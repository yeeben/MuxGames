//! Chop Chop: chop carrots as fast as you can.
//!
//! A carrot lies on a chopping board. Every quick downward chop of a hand
//! cuts one slice off it, and a hand has to come back up before its next
//! chop counts. When a carrot is all slices the next one is already there.
//! The score is the number of slices cut before the time runs out.
//!
//! With two players in view each has a board on their half of the screen,
//! and whoever cuts the most slices wins.

use std::collections::VecDeque;

use arcade_sdk::ui::{self, AMBER, Front, MUTED, PANEL, PAPER, Phase, Shell};
use arcade_sdk::{Cursor, Game, Input, Level, Out, Pointer, Sfx, Shapes, Wave, note, rgb};

pub const ROUND_SECONDS: f32 = 30.0;
/// How far down a hand has to go for a chop, in screen heights, and how
/// quickly it has to go that far, in seconds.
pub const STROKE: f32 = 0.10;
pub const QUICK: f32 = 0.35;
/// How many slices are in a carrot.
pub const SLICES: u32 = 8;
/// A hand has to come back up by this share of a stroke before it can chop again.
const BACK_UP: f32 = 0.5;
const COUNTDOWN: f32 = 3.0;
/// A hand lost for less than this is the same hand when it is seen again
/// nearby. The camera often loses a hand in the middle of a fast chop.
const LOST: f32 = 0.3;

const ORANGE: u32 = 0xFF8A2A;
const ORANGE_PALE: u32 = 0xFFB25E;
const LEAF: u32 = 0x4CAF50;
const WOOD: u32 = 0xB98352;
const WOOD_DARK: u32 = 0x8F6038;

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

/// One hand being watched for chops.
struct Hand {
    id: u32,
    player: usize,
    x: f32,
    /// When each reading was taken, and how far down the screen the hand was.
    heights: VecDeque<(f32, f32)>,
    /// Ready to chop. After a chop it is not, until the hand has come back up.
    ready: bool,
    /// The lowest the hand has been since its last chop.
    lowest: f32,
    unseen: f32,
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
    hands: Vec<Hand>,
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
            hands: Vec::new(),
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

    pub fn playing(&self) -> bool {
        self.shell.playing()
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

    /// Takes in this frame's hands and says which players chopped.
    fn watch(&mut self, cursors: &[Cursor], dt: f32, h: f32) -> Vec<usize> {
        let t = tuning(self.level);
        let now = self.clock + (COUNTDOWN - self.countdown.max(0.0));
        let mut chopped = Vec::new();
        self.hands.iter_mut().for_each(|hand| hand.unseen += dt);
        for c in cursors {
            let player = if self.two { c.player.min(1) as usize } else { 0 };
            let known = self.hands.iter().position(|hand| hand.id == c.id).or_else(|| {
                // A hand seen again close to where one was just lost.
                self.hands.iter().position(|hand| hand.unseen > dt * 1.5 && hand.player == player && (hand.x - c.x).abs() < 0.15 * h && !cursors.iter().any(|c| c.id == hand.id))
            });
            let i = known.unwrap_or_else(|| {
                self.hands.push(Hand { id: c.id, player, x: c.x, heights: VecDeque::new(), ready: true, lowest: c.y, unseen: 0.0 });
                self.hands.len() - 1
            });
            let hand = &mut self.hands[i];
            (hand.id, hand.player, hand.x, hand.unseen) = (c.id, player, c.x, 0.0);
            hand.heights.push_back((now, c.y));
            while hand.heights.front().is_some_and(|&(at, _)| now - at > t.quick) {
                hand.heights.pop_front();
            }
            if hand.ready {
                // Down the screen is a bigger y.
                let highest = hand.heights.iter().map(|&(_, y)| y).fold(f32::MAX, f32::min);
                if c.y - highest >= t.stroke * h {
                    (hand.ready, hand.lowest) = (false, c.y);
                    chopped.push(player);
                }
            } else {
                hand.lowest = hand.lowest.max(c.y);
                if hand.lowest - c.y >= BACK_UP * t.stroke * h {
                    hand.ready = true;
                    // Only what it does from here on counts towards the next chop.
                    hand.heights.clear();
                    hand.heights.push_back((now, c.y));
                }
            }
        }
        self.hands.retain(|hand| hand.unseen <= LOST);
        chopped
    }

    fn update_round(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        let dt = input.dt.min(0.05);
        let u = h / 900.0;
        let t = tuning(self.level);
        let chopped = self.watch(&input.cursors, dt, h);
        self.knife.iter_mut().for_each(|k| *k = (*k - dt * 7.0).max(0.0));
        for slice in &mut self.flying {
            slice.age += dt;
            slice.v.1 += 2200.0 * u * dt;
            slice.at = (slice.at.0 + slice.v.0 * dt, slice.at.1 + slice.v.1 * dt);
        }
        self.flying.retain(|slice| slice.age < 0.45);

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
            while recent.front().is_some_and(|&at| self.clock - at > 1.0) {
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
    /// The board's top edge, its width and its height.
    top: f32,
    wide: f32,
    tall: f32,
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
        let (cx, wide) = if two { (w * (0.25 + 0.5 * player as f32), (0.44 * w).min(560.0 * u)) } else { (w / 2.0, (0.8 * w).min(760.0 * u)) };
        let (top, tall) = (h - 270.0 * u, 150.0 * u);
        let thick = 46.0 * u;
        Self { cx, top, wide, tall, carrot_y: top + 40.0 * u - thick, left: cx - wide * 0.34, right: cx + wide * 0.3, thick }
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

/// A slice of carrot seen flat on: a disc with a paler middle.
fn draw_slice(g: &mut Shapes, x: f32, y: f32, r: f32, alpha: f32) {
    g.circle(x, y, r, rgb(ORANGE, alpha));
    g.circle(x, y, r * 0.62, rgb(ORANGE_PALE, alpha));
    g.circle(x, y, r * 0.2, rgb(ORANGE, alpha));
}

/// A carrot lying from `left` to `right` with its leaves on the left,
/// `thick` at that end and tapering to the right, cut off at `end`.
fn draw_carrot(g: &mut Shapes, left: f32, right: f32, y: f32, thick: f32, end: f32) {
    let thick_at = |x: f32| thick * (1.0 - 0.6 * ((x - left) / (right - left)).clamp(0.0, 1.0));
    for (turn, long) in [(-0.5f32, 1.0), (0.0, 1.25), (0.45, 0.95)] {
        let reach = thick * 1.1 * long;
        g.ellipse(left - reach * 0.8 * turn.cos(), y + reach * 0.8 * turn.sin(), reach, thick * 0.3, -turn, rgb(LEAF, 1.0));
    }
    let whole = end >= right - 1.0;
    let step = thick * 0.25;
    let mut x = left;
    while x <= end {
        g.circle(x, y, thick_at(x), rgb(ORANGE, 1.0));
        x += step;
    }
    // The lines across a carrot's skin.
    let mut x = left + thick * 0.9;
    while x < end - thick * 0.3 {
        g.rect(x, y - thick_at(x) * 0.9, thick * 0.07, thick_at(x) * 0.7, rgb(0xE06A10, 0.8));
        x += thick * 1.3;
    }
    if whole {
        g.circle(right + thick_at(right) * 0.5, y, thick_at(right) * 0.7, rgb(ORANGE, 1.0));
    } else {
        // The cut end, seen a little from the side.
        let r = thick_at(end);
        g.ellipse(end + r * 0.2, y, r * 0.5, r, 0.0, rgb(ORANGE_PALE, 1.0));
        g.ellipse(end + r * 0.2, y, r * 0.2, r * 0.45, 0.0, rgb(ORANGE, 1.0));
    }
}

/// A kitchen knife with the edge of its blade at height `edge`, cutting at `x`.
fn draw_knife(g: &mut Shapes, x: f32, edge: f32, size: f32) {
    let (long, deep) = (size * 1.5, size * 0.5);
    g.rrect(x - long * 0.2, edge - deep, long, deep, size * 0.06, rgb(0xDCE3EA, 1.0));
    g.rect(x - long * 0.2, edge - deep * 0.22, long, deep * 0.22, rgb(0xF5F7FA, 1.0));
    g.rrect(x + long * 0.8 - size * 0.04, edge - deep * 0.95, size * 0.85, deep * 0.5, deep * 0.2, rgb(0x2B2F38, 1.0));
    for rivet in 0..2 {
        g.circle(x + long * 0.8 + size * (0.2 + 0.36 * rivet as f32), edge - deep * 0.7, size * 0.04, rgb(0xC9D1DC, 1.0));
    }
}

/// A chopping board, with a bowl beside it holding `slices` slices.
fn draw_board(g: &mut Shapes, board: &Board, slices: u32) {
    let u = g.unit();
    g.rrect(board.cx - board.wide / 2.0, board.top + 10.0 * u, board.wide, board.tall, 22.0 * u, rgb(WOOD_DARK, 1.0));
    g.rrect(board.cx - board.wide / 2.0, board.top, board.wide, board.tall - 6.0 * u, 22.0 * u, rgb(WOOD, 1.0));
    for grain in 0..3 {
        let y = board.top + (34.0 + 36.0 * grain as f32) * u;
        g.rect(board.cx - board.wide * 0.42, y, board.wide * 0.84, 2.0 * u, rgb(WOOD_DARK, 0.35));
    }
    // The slices cut so far, in rows along the front of the board.
    let r = 13.0 * u;
    let each = ((board.wide * 0.86) / (r * 1.5)) as u32;
    for i in 0..slices.min(each * 3) {
        let (column, row) = (i % each, i / each);
        let x = board.cx - board.wide * 0.43 + r + column as f32 * r * 1.5 + if row % 2 == 1 { r * 0.75 } else { 0.0 };
        draw_slice(g, x, board.top + board.tall - 30.0 * u - row as f32 * r * 0.9, r, 1.0);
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
        match self.shell.phase {
            Phase::Ready => {
                let rules = format!("EVERY CHOP CUTS A SLICE   LIFT YOUR HAND TO CHOP AGAIN   {ROUND_SECONDS} SECONDS");
                let front = Front { title: "CHOP CHOP", tagline: "CHOP THE CARROTS AS FAST AS YOU CAN.", rules: &rules };
                self.shell.draw_ready(g, input, &front);
                cover(g, w / 2.0, 150.0 * u, u * 1.2);
            }
            Phase::Playing => {
                let t = tuning(self.level);
                for player in 0..if self.two { 2 } else { 1 } {
                    let board = Board::of(player, self.two, w, h);
                    draw_board(g, &board, self.score[player]);
                    let cut = self.score[player] % t.slices;
                    let (end, r) = board.cut(cut, t.slices);
                    draw_carrot(g, board.left, board.right, board.carrot_y, board.thick, end);
                    // The knife is over where the next cut will be, and comes
                    // down on the board with every chop.
                    let (next, _) = board.cut(cut + 1, t.slices);
                    let down = self.knife[player];
                    let floor = board.top + 38.0 * u;
                    // Smaller with two boards, so player 2's stays on the screen.
                    draw_knife(g, next, floor - (1.0 - down) * (r * 2.0 + 90.0 * u), if self.two { 84.0 } else { 120.0 } * u);
                    for slice in self.flying.iter().filter(|slice| slice.player == player) {
                        draw_slice(g, slice.at.0, slice.at.1, slice.r, 1.0 - (slice.age / 0.45).powi(2));
                    }
                    let carrots = self.score[player] / t.slices;
                    let color = if self.two { ui::PLAYER_COLORS[player] } else { PAPER };
                    let text = if carrots == 1 { "1 CARROT".to_string() } else { format!("{carrots} CARROTS") };
                    g.text_centered(board.cx, board.top + board.tall + 26.0 * u, 2.8 * u, &text, rgb(color, 1.0));
                }
                for c in &input.cursors {
                    let ready = self.hands.iter().find(|hand| hand.id == c.id).is_none_or(|hand| hand.ready);
                    let color = if self.two { ui::PLAYER_COLORS[c.player.min(1) as usize] } else { ui::CYAN };
                    g.circle(c.x, c.y, 30.0 * u, rgb(color, if ready { 0.85 } else { 0.4 }));
                    g.arc(c.x, c.y, 38.0 * u, 5.0 * u, 1.0, rgb(PAPER, if ready { 0.9 } else { 0.4 }));
                }
                if self.two {
                    ui::divider(g);
                    ui::versus_scores(g, self.score, None);
                } else {
                    self.shell.draw_score(g, self.score[0]);
                }
                ui::timer_bar(g, if self.countdown > 0.0 { ROUND_SECONDS } else { ROUND_SECONDS - self.clock }, ROUND_SECONDS);
                if self.countdown > 0.0 {
                    g.circle(w / 2.0, 330.0 * u, 96.0 * u, rgb(PANEL, 0.88));
                    g.text_centered(w / 2.0, 330.0 * u - 56.0 * u, 16.0 * u, &format!("{}", self.countdown.ceil() as u32), rgb(PAPER, 1.0));
                }
                let hint = if input.cursors.is_empty() {
                    Some(("RAISE YOUR HANDS", AMBER))
                } else if self.countdown > 0.0 {
                    Some(("GET READY TO CHOP", MUTED))
                } else if self.score == [0; 2] || self.clock < 3.0 {
                    Some(("CHOP DOWN, LIFT, CHOP AGAIN. BOTH HANDS COUNT.", PAPER))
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
                let slices = tuning(self.level).slices;
                if self.two {
                    let rows = [
                        ("SLICES", self.score.map(|n| n.to_string())),
                        ("WHOLE CARROTS", self.score.map(|n| (n / slices).to_string())),
                        ("MOST IN A SECOND", self.fastest.map(|n| n.to_string())),
                    ];
                    self.shell.draw_versus(g, input, "CHOP CHOP   TWO PLAYERS   TIME IS UP", self.score, &rows);
                    return;
                }
                let stats = [
                    ("WHOLE CARROTS", (self.score[0] / slices).to_string(), PAPER),
                    ("MOST IN A SECOND", self.fastest[0].to_string(), AMBER),
                    ("A SECOND", format!("{:.1}", self.score[0] as f32 / ROUND_SECONDS), PAPER),
                ];
                self.shell.draw_over(g, input, "CHOP CHOP   SLICES CUT", self.score[0], stats);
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
        // A chopping hand is often an open one.
        false
    }
}

/// The picture on this game's library card: a carrot on a board, half of
/// it in slices, and a knife over it.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    g.rrect(cx - 150.0 * u, cy + 22.0 * u, 300.0 * u, 34.0 * u, 10.0 * u, rgb(WOOD_DARK, 1.0));
    g.rrect(cx - 150.0 * u, cy + 16.0 * u, 300.0 * u, 34.0 * u, 10.0 * u, rgb(WOOD, 1.0));
    let (left, right) = (cx - 96.0 * u, cx + 110.0 * u);
    draw_carrot(g, left, right, cy - 4.0 * u, 21.0 * u, cx + 6.0 * u);
    for (i, lean) in [0.0f32, 4.0, 2.0].into_iter().enumerate() {
        draw_slice(g, cx + (52.0 + 34.0 * i as f32) * u, cy + (2.0 - lean) * u, (14.0 - 2.0 * i as f32) * u, 1.0);
    }
    draw_knife(g, cx + 22.0 * u, cy - 26.0 * u, 62.0 * u);
}

/// A stand-in hand that chops up and down, for tests and the scripted checks.
pub struct Chopper {
    pub x: f32,
    /// Chops a second, and how far each one travels, in screen heights.
    pub rate: f32,
    pub travel: f32,
}

impl Chopper {
    pub fn new(x: f32, rate: f32, travel: f32) -> Self {
        Self { x, rate, travel }
    }

    /// The hand `seconds` into its chopping, on a screen `h` high: it comes
    /// down fast and goes back up more slowly.
    pub fn hand(&self, id: u32, player: u8, seconds: f32, h: f32) -> Cursor {
        let into = (seconds * self.rate).max(0.0).fract();
        let down = if into < 0.3 { into / 0.3 } else { 1.0 - (into - 0.3) / 0.7 };
        Cursor { player, id, x: self.x, y: (0.5 + self.travel * (down - 0.5)) * h }
    }
}

arcade_sdk::export_game!(chop_chop, ChopChop, cover);

#[cfg(test)]
mod tests {
    use super::*;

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
            if !game.playing() {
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
        while game.playing() && frame < 60 * 60 {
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

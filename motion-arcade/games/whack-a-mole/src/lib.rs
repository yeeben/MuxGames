//! Whack-a-Mole: moles pop out of nine holes and you bop them with a mallet
//! that follows your palm. 60 seconds, no lives. Moles come faster and stay
//! up for less time as the round goes on, and soon come two at a time.

use arcade_sdk::ui::{self, AMBER, Front, MUTED, PAPER, Phase, Popups, Shell};
use arcade_sdk::{Game, Input, Out, Pointer, Rng, Sfx, Shapes, Wave, note, rgb};

// Distances are in screen heights, times in seconds.
const ROUND_SECONDS: f32 = 60.0;
const MOLE_RADIUS: f32 = 0.062;
/// A palm this close to a mole's head bops it.
const REACH: f32 = 0.105;
/// How long a mole takes to pop up, and to sink again.
const RISE: f32 = 0.16;
/// How long a mole stays up: at the start of a round, and at the end.
const UP: (f32, f32) = (2.0, 1.2);
/// The wait between moles: at the start of a round, and at the end.
const GAP: (f32, f32) = (1.2, 0.6);
const POINTS: u32 = 10;
const MOST_STREAK_BONUS: u32 = 10;
/// A golden mole is rare, ducks back sooner and is worth this much.
const GOLD_POINTS: u32 = 50;
const GOLD_CHANCE: f32 = 0.08;
/// How long a bopped mole stays in view, seeing stars.
const DAZED: f32 = 0.4;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Up,
    /// Bopped, this many seconds ago.
    Bopped(f32),
}

struct Mole {
    hole: usize,
    /// Whose half it is in: 0, or 1 for player 2 in a two-player round.
    side: usize,
    gold: bool,
    /// Seconds since it started to pop up.
    age: f32,
    /// How long it stays before it has sunk again.
    stay: f32,
    state: State,
}

impl Mole {
    /// How far out of its hole it is, 0 to 1.
    fn out(&self) -> f32 {
        match self.state {
            State::Up => (self.age / RISE).min((self.stay - self.age) / RISE).clamp(0.0, 1.0),
            State::Bopped(since) => (1.0 - since / DAZED).clamp(0.0, 1.0) * 0.8,
        }
    }
}

/// Where the holes are: nine for one player, six on each half for two. Each
/// is the middle of the hole's mouth, in pixels. Player 2's are player 1's
/// mirrored, hole for hole.
fn holes(two: bool, side: usize, w: f32, h: f32) -> Vec<(f32, f32)> {
    let columns: &[f32] = if two { &[0.13, 0.36] } else { &[0.2, 0.5, 0.8] };
    let mut list = Vec::new();
    for row in [0.42, 0.62, 0.82] {
        for &column in columns {
            let x = if side == 1 { 1.0 - column } else { column };
            list.push((x * w, row * h));
        }
    }
    list
}

/// The middle of a mole's head when it is fully out of the hole at (`x`, `y`).
fn head(x: f32, y: f32, h: f32) -> (f32, f32) {
    (x, y - MOLE_RADIUS * h * 1.05)
}

pub struct WhackAMole {
    shell: Shell,
    rng: Rng,
    moles: Vec<Mole>,
    popups: Popups,
    /// How far through its swing each hand's mallet is, by hand id: 1 just
    /// after a bop, fading to 0.
    swings: Vec<(u32, f32)>,
    time_left: f32,
    next_in: f32,
    /// In a two-player round each player has six holes on their half and
    /// the same moles pop up in both. Everything below is kept per player;
    /// one player uses the first of each pair.
    two: bool,
    score: [u32; 2],
    bopped: [u32; 2],
    escaped: [u32; 2],
    golden: [u32; 2],
    streak: [u32; 2],
    best_streak: [u32; 2],
}

impl WhackAMole {
    /// With `saved` false, scores are not read from or written to disk.
    pub fn new(saved: bool, seed: u64) -> Self {
        Self {
            shell: Shell::new("whack-a-mole", saved),
            rng: Rng::new(seed),
            moles: Vec::new(),
            popups: Popups::default(),
            swings: Vec::new(),
            time_left: ROUND_SECONDS,
            next_in: 0.8,
            two: false,
            score: [0; 2],
            bopped: [0; 2],
            escaped: [0; 2],
            golden: [0; 2],
            streak: [0; 2],
            best_streak: [0; 2],
        }
    }

    fn begin(&mut self, players: u8) {
        self.moles.clear();
        self.popups.clear();
        self.two = players == 2;
        (self.time_left, self.next_in) = (ROUND_SECONDS, 0.8);
        (self.score, self.bopped, self.escaped) = ([0; 2], [0; 2], [0; 2]);
        (self.golden, self.streak, self.best_streak) = ([0; 2], [0; 2], [0; 2]);
    }

    /// Both players' scores in a two-player round.
    pub fn versus(&self) -> [u32; 2] {
        self.score
    }

    /// For the test bot: the centre of the button that starts a round, if one is showing.
    pub fn button(&self) -> Option<(f32, f32)> {
        self.shell.button()
    }

    /// For the test bot: every mole that can be bopped right now, as (x and
    /// y of its head, whose half it is in, whether it is golden).
    pub fn targets(&self, w: f32, h: f32) -> Vec<(f32, f32, usize, bool)> {
        self.moles
            .iter()
            .filter(|mole| mole.state == State::Up && mole.out() > 0.5)
            .map(|mole| {
                let (x, y) = holes(self.two, mole.side, w, h)[mole.hole];
                let (x, y) = head(x, y, h);
                (x, y, mole.side, mole.gold)
            })
            .collect()
    }

    /// For the test bot: (moles bopped, moles that got away, golden moles
    /// bopped, best streak, score).
    pub fn progress(&self) -> (u32, u32, u32, u32, u32) {
        (self.bopped[0], self.escaped[0], self.golden[0], self.best_streak[0], self.score[0])
    }

    /// Sends a mole up hole `hole`, and its twin on player 2's half.
    fn pop_up(&mut self, hole: usize, gold: bool, stay: f32, w: f32, h: f32, out: &mut Out) {
        for side in 0..if self.two { 2 } else { 1 } {
            self.moles.push(Mole { hole, side, gold, age: 0.0, stay, state: State::Up });
            let x = holes(self.two, side, w, h)[hole].0;
            let pitch = if gold { 12.0 } else { 0.0 };
            out.play_at(Sfx::new(Wave::Sine, note(pitch - 9.0), note(pitch - 2.0), 0.09, 0.16), x, w);
        }
    }

    /// Picks a hole for the next mole: an empty one with no hand waiting
    /// over it, so a mallet parked on a hole earns nothing.
    fn spawn(&mut self, progress: f32, input: &Input, w: f32, h: f32, out: &mut Out) {
        let sides = if self.two { 2 } else { 1 };
        let count = holes(self.two, 0, w, h).len();
        let free: Vec<usize> = (0..count)
            .filter(|&hole| {
                (0..sides).all(|side| {
                    let (x, y) = holes(self.two, side, w, h)[hole];
                    let (hx, hy) = head(x, y, h);
                    let taken = self.moles.iter().any(|mole| mole.hole == hole && mole.side == side);
                    let covered = input.cursors.iter().any(|c| (c.x - hx).hypot(c.y - hy) < REACH * h * 1.3);
                    !taken && !covered
                })
            })
            .collect();
        if free.is_empty() {
            return;
        }
        let hole = free[self.rng.below(free.len())];
        let gold = progress > 0.1 && self.rng.unit() < GOLD_CHANCE;
        let stay = (UP.0 + (UP.1 - UP.0) * progress) * if gold { 0.65 } else { 1.0 };
        self.pop_up(hole, gold, stay, w, h, out);
    }

    fn swing(&self, id: u32) -> f32 {
        self.swings.iter().find(|s| s.0 == id).map_or(0.0, |s| s.1)
    }
}

impl Game for WhackAMole {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        if self.shell.menus(input, w, h, out) {
            self.begin(input.players);
        }
        self.popups.update(input.dt, h);
        self.swings.iter_mut().for_each(|s| s.1 -= input.dt * 5.0);
        self.swings.retain(|s| s.1 > 0.0);
        if !self.shell.playing() {
            return;
        }
        let dt = input.dt.min(0.05);
        let u = h / 900.0;

        let seconds_before = self.time_left.ceil();
        self.time_left -= dt;
        if self.time_left <= 0.0 {
            self.moles.clear();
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
        let progress = 1.0 - self.time_left / ROUND_SECONDS;

        // One mole at a time to begin with, then up to two.
        let most = if progress < 0.2 { 1 } else { 2 };
        self.next_in -= dt;
        let up_now = self.moles.iter().filter(|mole| mole.side == 0 && mole.state == State::Up).count();
        if self.next_in <= 0.0 && up_now < most {
            self.spawn(progress, input, w, h, out);
            self.next_in = GAP.0 + (GAP.1 - GAP.0) * progress + self.rng.range(0.0, 0.25);
        }

        let two = self.two;
        let mut moles = std::mem::take(&mut self.moles);
        moles.retain_mut(|mole| {
            let side = mole.side;
            let (x, y) = holes(two, side, w, h)[mole.hole];
            let (hx, hy) = head(x, y, h);
            match mole.state {
                State::Bopped(since) => {
                    mole.state = State::Bopped(since + dt);
                    since + dt < DAZED
                }
                State::Up => {
                    mole.age += dt;
                    // Only its own player's mallet, and only once it is
                    // far enough out of the hole to hit.
                    let mallet = input
                        .cursors
                        .iter()
                        .filter(|c| !two || c.player as usize == side)
                        .find(|c| mole.out() > 0.5 && (c.x - hx).hypot(c.y - hy) < REACH * h);
                    if let Some(mallet) = mallet {
                        mole.state = State::Bopped(0.0);
                        let points = self.streak[side].min(MOST_STREAK_BONUS) + if mole.gold { GOLD_POINTS } else { POINTS };
                        self.score[side] += points;
                        self.bopped[side] += 1;
                        self.golden[side] += mole.gold as u32;
                        self.streak[side] += 1;
                        self.best_streak[side] = self.best_streak[side].max(self.streak[side]);
                        self.popups.add(hx, hy - 120.0 * u, format!("+{points}"), if mole.gold { AMBER } else { PAPER });
                        self.swings.retain(|s| s.0 != mallet.id);
                        self.swings.push((mallet.id, 1.0));
                        // A hollow bonk, a little higher with each one in a streak.
                        let pitch = note(self.streak[side].min(12) as f32 - 19.0);
                        out.play_at(Sfx::new(Wave::Square, pitch * 1.5, pitch * 0.7, 0.11, 0.3), hx, w);
                        out.play_at(Sfx::new(Wave::Noise, 900.0, 300.0, 0.06, 0.3), hx, w);
                        if mole.gold {
                            for (i, step) in [12.0, 16.0, 19.0, 24.0].into_iter().enumerate() {
                                out.play_at(Sfx::new(Wave::Triangle, note(step), note(step), 0.14, 0.2).after(0.06 * i as f32), hx, w);
                            }
                        }
                        return true;
                    }
                    if mole.age >= mole.stay {
                        // It got away.
                        self.escaped[side] += 1;
                        self.streak[side] = 0;
                        out.play_at(Sfx::new(Wave::Triangle, 260.0, 180.0, 0.14, 0.1), hx, w);
                        return false;
                    }
                    true
                }
            }
        });
        self.moles = moles;
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());
        match self.shell.phase {
            Phase::Ready => {
                let front = Front {
                    title: "WHACK-A-MOLE",
                    tagline: "BOP THE MOLES AS THEY POP UP.",
                    rules: "60 SECONDS   NO LIVES   A GOLDEN MOLE IS WORTH FIVE",
                };
                self.shell.draw_ready(g, input, &front);
                cover(g, w / 2.0, 150.0 * u, u * 1.25);
            }
            Phase::Playing => {
                let sides = if self.two { 2 } else { 1 };
                for side in 0..sides {
                    for (index, &(x, y)) in holes(self.two, side, w, h).iter().enumerate() {
                        let mole = self.moles.iter().find(|mole| mole.hole == index && mole.side == side);
                        draw_hole(g, x, y, MOLE_RADIUS * h, mole.map(|mole| (mole.out(), mole.gold, mole.state != State::Up)));
                    }
                }
                for c in &input.cursors {
                    draw_mallet(g, c.x, c.y, MOLE_RADIUS * h, self.swing(c.id));
                }
                self.popups.draw(g);
                if self.two {
                    ui::divider(g);
                    ui::versus_scores(g, self.score, None);
                } else {
                    self.shell.draw_score(g, self.score[0]);
                }
                ui::timer_bar(g, self.time_left, ROUND_SECONDS);
                if self.streak[0] >= 3 && !self.two {
                    g.text_centered(w / 2.0, 126.0 * u, 4.0 * u, &format!("STREAK {}", self.streak[0]), rgb(AMBER, 1.0));
                } else if input.cursors.is_empty() {
                    g.text_centered(w / 2.0, 130.0 * u, 3.0 * u, "RAISE A HAND", rgb(AMBER, 1.0));
                } else if self.bopped == [0; 2] {
                    g.text_centered(w / 2.0, 130.0 * u, 3.0 * u, "THE MALLET FOLLOWS YOUR PALM", rgb(MUTED, 1.0));
                }
                ui::tracking_chip(g, input);
                ui::chip(g, true, "ESC = PAUSE", None);
            }
            Phase::Over { .. } => {
                if self.two {
                    let rows = [
                        ("MOLES BOPPED", self.bopped.map(|n| n.to_string())),
                        ("BEST STREAK", self.best_streak.map(|n| n.to_string())),
                        ("GOLDEN MOLES", self.golden.map(|n| n.to_string())),
                    ];
                    self.shell.draw_versus(g, input, "WHACK-A-MOLE   TWO PLAYERS   ROUND OVER", self.score, &rows);
                    return;
                }
                let stats = [
                    ("MOLES BOPPED", self.bopped[0].to_string(), PAPER),
                    ("BEST STREAK", self.best_streak[0].to_string(), AMBER),
                    ("GOT AWAY", self.escaped[0].to_string(), PAPER),
                ];
                self.shell.draw_over(g, input, "WHACK-A-MOLE   ROUND OVER", self.score[0], stats);
            }
        }
    }

    fn camera_brightness(&self) -> f32 {
        if self.shell.playing() { 0.5 } else { 0.2 }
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

/// A hole with its mound of earth, mouth centred on (`x`, `y`). `r` is a
/// mole's radius. `mole` is the one in it, if any: how far out it is (0 to
/// 1), whether it is golden, and whether it has just been bopped.
fn draw_hole(g: &mut Shapes, x: f32, y: f32, r: f32, mole: Option<(f32, bool, bool)>) {
    let (earth, dark) = (rgb(0x6B4A2F, 1.0), rgb(0x1A120C, 1.0));
    // The back of the mound and the mouth of the hole.
    g.ellipse(x, y, r * 1.75, r * 0.6, 0.0, earth);
    g.ellipse(x, y, r * 1.35, r * 0.42, 0.0, dark);
    if let Some((out, gold, bopped)) = mole {
        // The mole shows only above the mouth of the hole.
        g.set_clip(0, x, y, 0.0, -1.0);
        draw_mole(g, x, y - out * r * 2.05 + r * 1.2, r, gold, bopped);
        g.clear_clip(0);
        if bopped {
            // Seeing stars.
            let top = y - out * r * 2.05;
            for i in 0..5 {
                let angle = -std::f32::consts::PI * (0.1 + 0.2 * i as f32);
                let (dx, dy) = (angle.cos() * r * 1.5, angle.sin() * r * 1.1);
                g.bar(x + dx, top + r * 0.5 + dy, r * 0.16, r * 0.05, angle, rgb(0xFFD23F, 1.0));
                g.bar(x + dx, top + r * 0.5 + dy, r * 0.16, r * 0.05, angle + 1.57, rgb(0xFFD23F, 1.0));
            }
        }
    }
    // The front of the mound, over the mole's lower half.
    g.set_clip(0, x, y, 0.0, 1.0);
    g.ellipse(x, y, r * 1.75, r * 0.6, 0.0, earth);
    g.ellipse(x - r * 0.5, y + r * 0.2, r * 0.9, r * 0.2, 0.0, rgb(0x7D5839, 1.0));
    g.clear_clip(0);
}

/// A mole, its body centred on (`x`, `y`).
fn draw_mole(g: &mut Shapes, x: f32, y: f32, r: f32, gold: bool, bopped: bool) {
    let (fur, pale) = if gold { (0xF2B705, 0xFFE9A6) } else { (0x8B5E3C, 0xD9B38C) };
    let dark = rgb(0x2B1B10, 1.0);
    g.ellipse(x, y, r, r * 1.2, 0.0, rgb(fur, 1.0));
    // Muzzle, nose and two front teeth.
    g.ellipse(x, y - r * 0.38, r * 0.5, r * 0.36, 0.0, rgb(pale, 1.0));
    g.rect(x - r * 0.15, y - r * 0.34, r * 0.13, r * 0.2, rgb(0xFFFFFF, 1.0));
    g.rect(x + r * 0.02, y - r * 0.34, r * 0.13, r * 0.2, rgb(0xFFFFFF, 1.0));
    g.ellipse(x, y - r * 0.5, r * 0.17, r * 0.12, 0.0, rgb(0xFF8FA3, 1.0));
    for side in [-1.0, 1.0] {
        let (ex, ey) = (x + side * r * 0.4, y - r * 0.78);
        if bopped {
            // Crossed-out eyes.
            g.bar(ex, ey, r * 0.15, r * 0.035, 0.785, dark);
            g.bar(ex, ey, r * 0.15, r * 0.035, -0.785, dark);
        } else {
            g.circle(ex, ey, r * 0.11, dark);
            g.circle(ex + r * 0.03, ey - r * 0.03, r * 0.035, rgb(0xFFFFFF, 1.0));
        }
        // Whiskers.
        g.bar(x + side * r * 0.72, y - r * 0.42, r * 0.2, r * 0.018, side * -0.15, dark);
        g.bar(x + side * r * 0.72, y - r * 0.3, r * 0.2, r * 0.018, side * 0.15, dark);
    }
    if gold {
        // A glint.
        g.ellipse(x - r * 0.5, y - r * 0.95, r * 0.1, r * 0.22, 0.5, rgb(0xFFFFFF, 0.8));
    }
}

/// A mallet with its head on (`x`, `y`). `swing` tips it forward just after a bop.
fn draw_mallet(g: &mut Shapes, x: f32, y: f32, r: f32, swing: f32) {
    let angle = -0.45 + 0.75 * swing;
    // The handle runs away from the head, down and to the right.
    let (dx, dy) = (-angle.sin(), angle.cos());
    let length = r * 2.2;
    g.bar(x + dx * (r * 0.45 + length / 2.0), y + dy * (r * 0.45 + length / 2.0), r * 0.13, length / 2.0, angle, rgb(0xC98F4E, 1.0));
    g.bar(x, y, r * 0.95, r * 0.5, angle, rgb(0xE5383B, 1.0));
    for end in [-1.0, 1.0] {
        let (cx, cy) = (x + angle.cos() * end * r * 0.78, y + angle.sin() * end * r * 0.78);
        g.bar(cx, cy, r * 0.17, r * 0.5, angle, rgb(0xFFD23F, 1.0));
    }
    if swing > 0.0 {
        g.circle(x, y, r * 1.3, rgb(0xFFFFFF, 0.18 * swing));
    }
}

/// The picture on this game's library card.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    let r = 34.0 * u;
    draw_hole(g, cx - 118.0 * u, cy + 34.0 * u, r, Some((0.45, false, false)));
    draw_hole(g, cx, cy + 34.0 * u, r, Some((1.0, false, false)));
    draw_hole(g, cx + 118.0 * u, cy + 34.0 * u, r, Some((0.8, true, false)));
    // On the left, clear of the corner where the library card says how many can play.
    draw_mallet(g, cx - 66.0 * u, cy - 40.0 * u, r * 0.8, 0.0);
}

arcade_sdk::export_game!(whack_a_mole, WhackAMole, cover);

#[cfg(test)]
mod tests {
    use super::*;
    use arcade_sdk::Cursor;

    const W: f32 = 1440.0;
    const H: f32 = 900.0;
    const DT: f32 = 1.0 / 120.0;

    fn frame(cursors: Vec<Cursor>, confirm: bool, players: u8) -> Input {
        Input { dt: DT, cursors, confirm, players, ..Default::default() }
    }

    /// A round that has just begun, with no mole due for a long time.
    fn quiet_round(players: u8) -> WhackAMole {
        let mut game = WhackAMole::new(false, 11);
        game.update(&frame(Vec::new(), true, players), W, H, &mut Out::default());
        assert!(game.in_play());
        game.next_in = 1000.0;
        game
    }

    fn run(game: &mut WhackAMole, seconds: f32, players: u8, cursors: impl Fn(&WhackAMole) -> Vec<Cursor>) {
        for _ in 0..(seconds / DT) as usize {
            let cursors = cursors(game);
            game.update(&frame(cursors, false, players), W, H, &mut Out::default());
        }
    }

    #[test]
    fn a_palm_on_a_mole_bops_it_once_it_is_out_of_its_hole() {
        let mut game = quiet_round(1);
        game.pop_up(4, false, 1.5, W, H, &mut Out::default());
        let (x, y) = holes(false, 0, W, H)[4];
        let (hx, hy) = head(x, y, H);
        let palm = vec![Cursor { player: 0, id: 1, x: hx, y: hy }];
        // Not while it has barely started to come up.
        game.update(&frame(palm.clone(), false, 1), W, H, &mut Out::default());
        assert_eq!(game.progress().0, 0);
        run(&mut game, 0.3, 1, |_| palm.clone());
        assert_eq!(game.progress(), (1, 0, 0, 1, POINTS));
        // A bopped mole cannot be bopped again, and is soon gone.
        run(&mut game, 1.0, 1, |_| palm.clone());
        assert_eq!(game.progress().0, 1);
        assert!(game.moles.is_empty());
    }

    #[test]
    fn a_mole_left_alone_gets_away_and_ends_the_streak() {
        let mut game = quiet_round(1);
        game.streak[0] = 4;
        game.pop_up(0, false, 1.0, W, H, &mut Out::default());
        // A palm too far away to count.
        let (x, y) = holes(false, 0, W, H)[0];
        let far = vec![Cursor { player: 0, id: 1, x: x + REACH * H + 40.0, y: head(x, y, H).1 }];
        run(&mut game, 1.2, 1, |_| far.clone());
        assert_eq!(game.progress(), (0, 1, 0, 0, 0));
        assert_eq!(game.streak[0], 0);
    }

    #[test]
    fn a_streak_adds_points_and_a_golden_mole_is_worth_more() {
        let mut game = quiet_round(1);
        let on_any = |game: &WhackAMole| game.targets(W, H).first().map(|t| Cursor { player: 0, id: 1, x: t.0, y: t.1 }).into_iter().collect();
        for hole in [0, 4, 8] {
            game.pop_up(hole, false, 1.5, W, H, &mut Out::default());
            run(&mut game, 0.8, 1, on_any);
        }
        assert_eq!(game.progress(), (3, 0, 0, 3, POINTS * 3 + 1 + 2));
        game.pop_up(2, true, 1.5, W, H, &mut Out::default());
        run(&mut game, 0.8, 1, on_any);
        assert_eq!(game.progress(), (4, 0, 1, 4, POINTS * 3 + 3 + GOLD_POINTS + 3));
    }

    #[test]
    fn no_mole_comes_up_under_a_waiting_hand() {
        let mut game = WhackAMole::new(false, 11);
        game.update(&frame(Vec::new(), true, 1), W, H, &mut Out::default());
        // Hands parked on eight of the nine holes for a whole round.
        let spots = holes(false, 0, W, H);
        let parked: Vec<Cursor> = spots.iter().take(8).enumerate().map(|(i, &(x, y))| Cursor { player: 0, id: i as u32, x, y: head(x, y, H).1 }).collect();
        let mut seen = 0;
        while game.in_play() {
            game.update(&frame(parked.clone(), false, 1), W, H, &mut Out::default());
            assert!(game.moles.iter().all(|mole| mole.hole == 8));
            seen += game.moles.len();
        }
        assert!(seen > 0);
        assert_eq!(game.progress().0, 0);
    }

    #[test]
    fn a_round_lasts_a_minute_and_speeds_up() {
        let mut game = WhackAMole::new(false, 11);
        game.update(&frame(Vec::new(), true, 1), W, H, &mut Out::default());
        let (mut early, mut late, mut most, mut seconds) = (0, 0, 0, 0.0);
        while game.in_play() {
            seconds += DT;
            let before = game.escaped[0];
            game.update(&frame(Vec::new(), false, 1), W, H, &mut Out::default());
            most = most.max(game.moles.len());
            if seconds < 20.0 {
                early += game.escaped[0] - before;
            } else if seconds > 40.0 {
                late += game.escaped[0] - before;
            }
        }
        assert!((59.5..60.5).contains(&seconds), "{seconds}");
        assert!(late > early + 5, "{early} moles in the first 20 seconds, {late} in the last 20");
        assert_eq!(most, 2);
        assert!(matches!(game.shell.phase, Phase::Over { .. }));
    }

    #[test]
    fn with_two_players_the_same_mole_pops_up_on_both_halves_and_each_bops_their_own() {
        let mut game = quiet_round(2);
        game.pop_up(3, false, 1.5, W, H, &mut Out::default());
        let moles = game.targets(W, H);
        assert!(moles.is_empty());
        run(&mut game, 0.3, 2, |_| Vec::new());
        let moles = game.targets(W, H);
        assert_eq!(moles.len(), 2);
        assert!((moles[0].0 + moles[1].0 - W).abs() < 0.01 && moles[0].1 == moles[1].1);
        // Player 1 has a mallet on each mole; only the one on their half counts.
        let both: Vec<Cursor> = moles.iter().enumerate().map(|(i, m)| Cursor { player: 0, id: i as u32, x: m.0, y: m.1 }).collect();
        run(&mut game, 0.1, 2, |_| both.clone());
        assert_eq!((game.bopped, game.score), ([1, 0], [POINTS, 0]));
        // Player 2's own mallet does.
        let theirs = vec![Cursor { player: 1, id: 9, x: moles[1].0, y: moles[1].1 }];
        run(&mut game, 0.1, 2, |_| theirs.clone());
        assert_eq!((game.bopped, game.score), ([1, 1], [POINTS, POINTS]));
    }
}

//! Whack-a-Mole: moles pop up from the earth along the bottom of the screen
//! and you hit them with a mallet that follows your palm. A mole can be hit
//! again and again until it ducks: lift the mallet clear and bring it back.
//! 60 seconds, no lives. Moles come faster and stay up for less time as the
//! round goes on, and soon come two and three at a time.

use arcade_sdk::ui::{self, AMBER, Front, MUTED, PAPER, Phase, Popups, Shell};
use arcade_sdk::{Game, Input, Level, Out, Pointer, Rng, Sfx, Shapes, Wave, note, rgb};

// Distances are in screen heights, times in seconds.
const ROUND_SECONDS: f32 = 60.0;
const MOLE_RADIUS: f32 = 0.075;
/// A mallet this close to the middle of a mole's face hits it.
pub const REACH: f32 = 0.115;
/// To hit the same mole again a mallet first has to lift this many times
/// `REACH` away from it.
pub const LIFT: f32 = 1.3;
/// The shortest time between two hits on one mole.
const REST: f32 = 0.12;
/// How long a mole takes to come up, and to duck again.
const RISE: f32 = 0.25;
/// How high a mole's face comes, as a share of the screen's height from the
/// top: the highest and the lowest.
const RISE_TO: (f32, f32) = (0.56, 0.72);
/// Where the earth begins, from the top.
const GROUND: f32 = 0.9;
/// How long a mole stays up: at the start of a round, and at the end.
const UP: (f32, f32) = (2.8, 1.7);
/// The wait between moles: at the start of a round, and at the end.
const GAP: (f32, f32) = (1.3, 0.6);
/// The first hit on a mole is worth `POINTS`, and each one after it
/// `HIT_BONUS` more than the last, up to `MOST_POINTS`.
const POINTS: u32 = 10;
const HIT_BONUS: u32 = 2;
const MOST_POINTS: u32 = 20;
/// A golden mole is rare, ducks sooner, and each hit on it is worth this
/// many times as much.
const GOLD_TIMES: u32 = 3;
const GOLD_CHANCE: f32 = 0.08;
/// How long a mole stays squashed after a hit.
const DAZED: f32 = 0.25;

struct Mole {
    /// Where it comes up, as a share of the screen's width. Player 2's is
    /// mirrored on screen.
    x: f32,
    /// How high its face comes, as a share of the screen's height.
    rise: f32,
    /// Whose half it is in: 0, or 1 for player 2 in a two-player round.
    side: usize,
    gold: bool,
    /// Seconds since it started to come up.
    age: f32,
    /// How long before it has ducked again.
    stay: f32,
    hits: u32,
    /// 1 just after a hit, fading to 0.
    dazed: f32,
    /// Seconds until it can be hit again.
    rest: f32,
    /// The hands whose mallets have hit it and not yet lifted clear.
    touching: Vec<u32>,
}

impl Mole {
    /// How far out of the ground it is, 0 to 1.
    fn out(&self) -> f32 {
        let t = (self.age / RISE).min((self.stay - self.age) / RISE).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// The middle of its face, in pixels, not counting the squash of a hit.
    fn face(&self, w: f32, h: f32) -> (f32, f32) {
        let x = if self.side == 1 { 1.0 - self.x } else { self.x };
        let hidden = h + MOLE_RADIUS * h * 0.9;
        (x * w, hidden + (self.rise * h - hidden) * self.out())
    }
}

/// The numbers that differ between the difficulty levels. Pairs are the
/// value as a round starts and as it ends.
struct Tuning {
    /// How near a mole's face the palm has to be to hit it, and how far it
    /// has to lift away before it can hit again, in screen heights. Kids
    /// has a bigger reach but only a little more lift than Normal, so the
    /// same small bounce of the hand hits again.
    reach: f32,
    lift: f32,
    /// Seconds a mole stays up.
    up: (f32, f32),
    /// Seconds between one mole and the next.
    gap: (f32, f32),
    /// The shares of the round after which two moles, then three, can be
    /// up at once. More than 1 means never.
    two_from: f32,
    three_from: f32,
}

fn tuning(level: Level) -> Tuning {
    level.pick(
        Tuning { reach: 0.135, lift: 0.165, up: (3.8, 2.8), gap: (1.6, 1.0), two_from: 0.35, three_from: 2.0 },
        Tuning { reach: REACH, lift: REACH * LIFT, up: UP, gap: GAP, two_from: 0.15, three_from: 0.6 },
        Tuning { reach: 0.1, lift: 0.1 * LIFT, up: (2.1, 1.2), gap: (0.95, 0.4), two_from: 0.0, three_from: 0.3 },
    )
}

pub struct WhackAMole {
    level: Level,
    shell: Shell,
    rng: Rng,
    moles: Vec<Mole>,
    popups: Popups,
    /// How far through its swing each hand's mallet is, by hand id: 1 just
    /// after a hit, fading to 0.
    swings: Vec<(u32, f32)>,
    time_left: f32,
    next_in: f32,
    /// How long a mole has been due with nowhere to come up.
    stuck: f32,
    /// In a two-player round each player has their own half and the same
    /// moles come up in both. Everything below is kept per player; one
    /// player uses the first of each pair.
    two: bool,
    score: [u32; 2],
    hits: [u32; 2],
    /// Moles hit at least once.
    moles_hit: [u32; 2],
    /// Moles that ducked without being hit.
    escaped: [u32; 2],
    /// The most hits landed on one mole.
    most_on_one: [u32; 2],
}

impl WhackAMole {
    /// With `saved` false, scores are not read from or written to disk.
    pub fn new(saved: bool, seed: u64) -> Self {
        Self {
            level: Level::Normal,
            shell: Shell::new("whack-a-mole", saved).for_one_or_two(),
            rng: Rng::new(seed),
            moles: Vec::new(),
            popups: Popups::default(),
            swings: Vec::new(),
            time_left: ROUND_SECONDS,
            next_in: 0.8,
            stuck: 0.0,
            two: false,
            score: [0; 2],
            hits: [0; 2],
            moles_hit: [0; 2],
            escaped: [0; 2],
            most_on_one: [0; 2],
        }
    }

    fn begin(&mut self, players: u8) {
        self.moles.clear();
        self.popups.clear();
        self.two = players == 2;
        (self.time_left, self.next_in, self.stuck) = (ROUND_SECONDS, 0.8, 0.0);
        (self.score, self.hits, self.moles_hit) = ([0; 2], [0; 2], [0; 2]);
        (self.escaped, self.most_on_one) = ([0; 2], [0; 2]);
    }

    /// Both players' scores in a two-player round.
    pub fn versus(&self) -> [u32; 2] {
        self.score
    }

    /// For the test bot: the centre of the button that starts a round, if one is showing.
    pub fn button(&self) -> Option<(f32, f32)> {
        self.shell.button()
    }

    /// For the test bot: every mole that can be hit right now, as (x and y
    /// of the middle of its face, whose half it is in, whether it is golden).
    pub fn targets(&self, w: f32, h: f32) -> Vec<(f32, f32, usize, bool)> {
        self.moles
            .iter()
            .filter(|mole| mole.out() > 0.5)
            .map(|mole| {
                let (x, y) = mole.face(w, h);
                (x, y, mole.side, mole.gold)
            })
            .collect()
    }

    /// For the test bot: how far from a mole's face a palm has to lift to
    /// hit it again at a level, in screen heights.
    pub fn lift(level: Level) -> f32 {
        tuning(level).lift
    }

    /// For the test bot: (hits, moles hit, moles that got away, most hits
    /// on one mole, score).
    pub fn progress(&self) -> (u32, u32, u32, u32, u32) {
        (self.hits[0], self.moles_hit[0], self.escaped[0], self.most_on_one[0], self.score[0])
    }

    /// Sends a mole up at `x`, and its twin on player 2's half.
    fn pop_up(&mut self, x: f32, rise: f32, gold: bool, stay: f32, w: f32, out: &mut Out) {
        for side in 0..if self.two { 2 } else { 1 } {
            let mole = Mole { x, rise, side, gold, age: 0.0, stay, hits: 0, dazed: 0.0, rest: 0.0, touching: Vec::new() };
            let at = if side == 1 { (1.0 - x) * w } else { x * w };
            self.moles.push(mole);
            let pitch = if gold { 12.0 } else { 0.0 };
            out.play_at(Sfx::new(Wave::Sine, note(pitch - 9.0), note(pitch - 2.0), 0.09, 0.16), at, w);
        }
    }

    /// Picks a place for the next mole: clear of the moles already up, and
    /// not under a hand that is waiting low on the screen, so a mallet
    /// parked in one spot earns nothing. Says whether it found one.
    fn spawn(&mut self, progress: f32, input: &Input, w: f32, h: f32, out: &mut Out) -> bool {
        let sides = if self.two { 2 } else { 1 };
        let (low, high, apart) = if self.two { (0.09, 0.41, 0.15) } else { (0.1, 0.9, 0.17) };
        // After a second of finding nowhere, the hands are ignored: two
        // hands held low could otherwise stop every mole.
        let mind_hands = self.stuck < 1.0;
        for _ in 0..12 {
            let x = self.rng.range(low, high);
            let rise = self.rng.range(RISE_TO.0, RISE_TO.1);
            let clear = self.moles.iter().all(|mole| (mole.x - x).abs() >= apart);
            let covered = mind_hands
                && (0..sides).any(|side| {
                    let at = if side == 1 { (1.0 - x) * w } else { x * w };
                    input.cursors.iter().any(|c| c.y > 0.4 * h && (c.x - at).abs() < tuning(self.level).reach * h * 1.4)
                });
            if clear && !covered {
                let gold = progress > 0.1 && self.rng.unit() < GOLD_CHANCE;
                let up = tuning(self.level).up;
                let stay = (up.0 + (up.1 - up.0) * progress) * if gold { 0.7 } else { 1.0 };
                self.pop_up(x, rise, gold, stay, w, out);
                return true;
            }
        }
        false
    }

    fn swing(&self, id: u32) -> f32 {
        self.swings.iter().find(|s| s.0 == id).map_or(0.0, |s| s.1)
    }
}

impl Game for WhackAMole {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        self.level = input.level;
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

        // One mole at a time to begin with, then two, then three. A
        // two-player half only has room for two.
        let t = tuning(self.level);
        let most = if progress < t.two_from { 1 } else if progress < t.three_from || self.two { 2 } else { 3 };
        self.next_in -= dt;
        let up_now = self.moles.iter().filter(|mole| mole.side == 0).count();
        if self.next_in <= 0.0 && up_now < most {
            if self.spawn(progress, input, w, h, out) {
                self.next_in = t.gap.0 + (t.gap.1 - t.gap.0) * progress + self.rng.range(0.0, 0.25);
                self.stuck = 0.0;
            } else {
                self.stuck += dt;
            }
        }

        let two = self.two;
        let mut moles = std::mem::take(&mut self.moles);
        moles.retain_mut(|mole| {
            let side = mole.side;
            mole.age += dt;
            mole.rest -= dt;
            mole.dazed = (mole.dazed - dt / DAZED).max(0.0);
            if mole.age >= mole.stay {
                if mole.hits == 0 {
                    // It got away.
                    self.escaped[side] += 1;
                    out.play_at(Sfx::new(Wave::Triangle, 260.0, 180.0, 0.14, 0.1), mole.face(w, h).0, w);
                }
                return false;
            }
            let (fx, fy) = mole.face(w, h);
            let near = |id: u32, reach: f32| input.cursors.iter().any(|c| c.id == id && (c.x - fx).hypot(c.y - fy) < reach * h);
            // A mallet that has lifted clear, or gone, may hit again.
            mole.touching.retain(|&id| near(id, t.lift));
            // Only its own player's mallet, and only once the mole is far
            // enough out of the ground to hit.
            let mallet = input
                .cursors
                .iter()
                .filter(|c| !two || c.player as usize == side)
                .find(|c| mole.out() > 0.5 && mole.rest <= 0.0 && near(c.id, t.reach) && !mole.touching.contains(&c.id));
            if let Some(mallet) = mallet {
                mole.touching.push(mallet.id);
                mole.hits += 1;
                (mole.dazed, mole.rest) = (1.0, REST);
                let points = (POINTS + HIT_BONUS * (mole.hits - 1)).min(MOST_POINTS) * if mole.gold { GOLD_TIMES } else { 1 };
                self.score[side] += points;
                self.hits[side] += 1;
                self.moles_hit[side] += (mole.hits == 1) as u32;
                self.most_on_one[side] = self.most_on_one[side].max(mole.hits);
                self.popups.add(fx, fy - 170.0 * u, format!("+{points}"), if mole.gold { AMBER } else { PAPER });
                self.swings.retain(|s| s.0 != mallet.id);
                self.swings.push((mallet.id, 1.0));
                // A hollow bonk, a little higher with each hit on the same mole.
                let pitch = note(mole.hits.min(12) as f32 * 2.0 - 21.0);
                out.play_at(Sfx::new(Wave::Square, pitch * 1.5, pitch * 0.7, 0.11, 0.3), fx, w);
                out.play_at(Sfx::new(Wave::Noise, 900.0, 300.0, 0.06, 0.3), fx, w);
                if mole.gold {
                    out.play_at(Sfx::new(Wave::Triangle, note(19.0), note(24.0), 0.14, 0.2).after(0.03), fx, w);
                }
            }
            true
        });
        self.moles = moles;
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());
        match self.shell.phase {
            Phase::Ready => {
                let front = Front {
                    title: "WHACK-A-MOLE",
                    tagline: "HIT THE MOLES AS THEY POP UP.",
                    rules: "60 SECONDS   NO LIVES   KEEP HITTING A MOLE UNTIL IT DUCKS",
                };
                self.shell.draw_ready(g, input, &front);
                cover(g, w / 2.0, 150.0 * u, u * 1.25);
            }
            Phase::Playing => {
                let r = MOLE_RADIUS * h;
                for mole in &self.moles {
                    let (x, y) = mole.face(w, h);
                    // A hit squashes it down for a moment.
                    let y = y + mole.dazed * r * 0.35;
                    draw_mole(g, x, y + r * 0.45, r, mole.gold, mole.dazed > 0.0, h);
                    if mole.dazed > 0.0 {
                        draw_stars(g, x, y - r * 0.6, r);
                    }
                    if mole.hits >= 2 && mole.out() > 0.5 {
                        // How many times it has been hit, beside it, on the
                        // side with more room.
                        let beside = if x > w / 2.0 { -1.0 } else { 1.0 };
                        g.text_centered(x + beside * r * 1.9, y - r * 0.2, 4.0 * u, &format!("X{}", mole.hits), rgb(AMBER, 1.0));
                    }
                }
                draw_ground(g, 0.0, GROUND * h, w, h - GROUND * h);
                for mole in &self.moles {
                    draw_mound(g, mole.face(w, h).0, GROUND * h, r);
                }
                for c in &input.cursors {
                    draw_mallet(g, c.x, c.y, r * 0.8, self.swing(c.id));
                }
                self.popups.draw(g);
                if self.two {
                    ui::divider(g);
                    ui::versus_scores(g, self.score, None);
                } else {
                    self.shell.draw_score(g, self.score[0]);
                }
                ui::timer_bar(g, self.time_left, ROUND_SECONDS);
                if input.cursors.is_empty() {
                    g.text_centered(w / 2.0, 130.0 * u, 3.0 * u, "RAISE A HAND", rgb(AMBER, 1.0));
                } else if self.hits == [0; 2] {
                    g.text_centered(w / 2.0, 130.0 * u, 3.0 * u, "THE MALLET FOLLOWS YOUR PALM", rgb(MUTED, 1.0));
                } else if self.most_on_one.iter().all(|&most| most < 2) {
                    g.text_centered(w / 2.0, 130.0 * u, 3.0 * u, "LIFT THE MALLET AND HIT THE SAME MOLE AGAIN", rgb(MUTED, 1.0));
                }
                ui::tracking_chip(g, input);
                ui::chip(g, true, "ESC = PAUSE", None);
            }
            Phase::Over { .. } => {
                if self.two {
                    let rows = [
                        ("HITS", self.hits.map(|n| n.to_string())),
                        ("MOST ON ONE MOLE", self.most_on_one.map(|n| n.to_string())),
                        ("MOLES THAT GOT AWAY", self.escaped.map(|n| n.to_string())),
                    ];
                    self.shell.draw_versus(g, input, "WHACK-A-MOLE   TWO PLAYERS   ROUND OVER", self.score, &rows);
                    return;
                }
                let stats = [
                    ("HITS", self.hits[0].to_string(), PAPER),
                    ("MOST ON ONE", self.most_on_one[0].to_string(), AMBER),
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

const EARTH: u32 = 0x6B4A2F;

/// A strip of earth for the moles to come up behind.
fn draw_ground(g: &mut Shapes, x: f32, y: f32, w: f32, depth: f32) {
    g.rect(x, y, w, depth, rgb(EARTH, 1.0));
    g.rect(x, y, w, depth * 0.14, rgb(0x7D5839, 1.0));
    // A few darker clods, the same every frame.
    let mut at = x + depth * 0.9;
    let mut i = 0;
    while at < x + w - depth * 0.5 {
        let down = 0.45 + 0.25 * ((i * 7 % 5) as f32 / 4.0);
        g.ellipse(at, y + depth * down, depth * 0.3, depth * 0.09, 0.0, rgb(0x5A3D26, 1.0));
        at += depth * (1.7 + (i * 3 % 4) as f32 * 0.5);
        i += 1;
    }
}

/// The earth a mole has pushed up, in front of it.
fn draw_mound(g: &mut Shapes, x: f32, y: f32, r: f32) {
    g.ellipse(x, y + r * 0.12, r * 1.6, r * 0.42, 0.0, rgb(EARTH, 1.0));
    g.ellipse(x - r * 0.4, y - r * 0.02, r * 0.8, r * 0.16, 0.0, rgb(0x7D5839, 1.0));
}

/// The stars a mole sees just after a hit, around (`x`, `y`).
fn draw_stars(g: &mut Shapes, x: f32, y: f32, r: f32) {
    for i in 0..5 {
        let angle = -std::f32::consts::PI * (0.1 + 0.2 * i as f32);
        let (sx, sy) = (x + angle.cos() * r * 1.5, y + angle.sin() * r * 1.0);
        g.bar(sx, sy, r * 0.16, r * 0.05, angle, rgb(0xFFD23F, 1.0));
        g.bar(sx, sy, r * 0.16, r * 0.05, angle + 1.57, rgb(0xFFD23F, 1.0));
    }
}

/// A mole, the middle of its head on (`x`, `y`) and its body running down
/// to `body_to`.
fn draw_mole(g: &mut Shapes, x: f32, y: f32, r: f32, gold: bool, bopped: bool, body_to: f32) {
    let (fur, pale) = if gold { (0xF2B705, 0xFFE9A6) } else { (0x8B5E3C, 0xD9B38C) };
    let dark = rgb(0x2B1B10, 1.0);
    if body_to > y {
        g.rect(x - r, y, r * 2.0, body_to - y, rgb(fur, 1.0));
        // A paler belly.
        g.rect(x - r * 0.55, y + r * 0.5, r * 1.1, (body_to - y - r * 0.5).max(0.0), rgb(pale, 0.55));
        g.ellipse(x, y + r * 0.5, r * 0.55, r * 0.3, 0.0, rgb(pale, 0.55));
    }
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
    let r = 30.0 * u;
    let ground = cy + 30.0 * u;
    // The moles show only above the earth.
    g.set_clip(0, cx, ground + 10.0 * u, 0.0, -1.0);
    for (dx, up, gold) in [(-98.0, 0.35, false), (0.0, 1.0, false), (98.0, 0.7, true)] {
        draw_mole(g, cx + dx * u, ground + r * 0.9 - up * r * 1.9, r, gold, false, ground + r * 0.5);
    }
    g.clear_clip(0);
    g.rrect(cx - 150.0 * u, ground, 300.0 * u, 30.0 * u, 12.0 * u, rgb(EARTH, 1.0));
    g.rrect(cx - 150.0 * u, ground, 300.0 * u, 9.0 * u, 4.5 * u, rgb(0x7D5839, 1.0));
    // On the left, clear of the corner where the library card says how many can play.
    draw_mallet(g, cx - 62.0 * u, cy - 40.0 * u, r * 0.85, 0.0);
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

    fn run(game: &mut WhackAMole, seconds: f32, players: u8, cursors: &[Cursor]) {
        for _ in 0..(seconds / DT).round() as usize {
            game.update(&frame(cursors.to_vec(), false, players), W, H, &mut Out::default());
        }
    }

    /// A mole at `x`, already fully up.
    fn mole_up(game: &mut WhackAMole, x: f32, gold: bool, stay: f32, players: u8) -> (f32, f32) {
        game.pop_up(x, 0.65, gold, stay, W, &mut Out::default());
        run(game, RISE, players, &[]);
        (x * W, 0.65 * H)
    }

    fn palm(player: u8, x: f32, y: f32) -> Cursor {
        Cursor { player, id: player as u32 + 1, x, y }
    }

    #[test]
    fn moles_come_up_from_the_bottom_of_the_screen() {
        let mut game = quiet_round(1);
        game.pop_up(0.5, 0.6, false, 2.0, W, &mut Out::default());
        // Hidden below the bottom edge to begin with, and not yet hittable.
        assert!(game.moles[0].face(W, H).1 > H);
        assert!(game.targets(W, H).is_empty());
        let mut last = f32::MAX;
        for _ in 0..(RISE / DT) as usize + 2 {
            run(&mut game, DT, 1, &[]);
            let y = game.moles[0].face(W, H).1;
            assert!(y <= last);
            last = y;
        }
        assert!((last - 0.6 * H).abs() < 1.0);
        // And it goes back down the same way.
        run(&mut game, 2.0 - RISE - DT * 4.0, 1, &[]);
        assert!(game.moles[0].face(W, H).1 > H * 0.95);
    }

    #[test]
    fn a_mallet_resting_on_a_mole_hits_it_once() {
        let mut game = quiet_round(1);
        let (x, y) = mole_up(&mut game, 0.5, false, 3.0, 1);
        run(&mut game, 1.0, 1, &[palm(0, x, y)]);
        assert_eq!(game.progress(), (1, 1, 0, 1, POINTS));
    }

    #[test]
    fn lifting_the_mallet_and_bringing_it_back_hits_the_same_mole_again() {
        let mut game = quiet_round(1);
        let (x, y) = mole_up(&mut game, 0.5, false, 3.0, 1);
        let lifted = y - REACH * H * (LIFT + 0.1);
        for _ in 0..4 {
            run(&mut game, 0.15, 1, &[palm(0, x, y)]);
            run(&mut game, 0.15, 1, &[palm(0, x, lifted)]);
        }
        // 10, 12, 14 and 16 points.
        assert_eq!(game.progress(), (4, 1, 0, 4, 52));
        // A small wobble on the mole is not a lift.
        run(&mut game, 0.15, 1, &[palm(0, x, y)]);
        run(&mut game, 0.15, 1, &[palm(0, x, y - REACH * H * 1.1)]);
        run(&mut game, 0.15, 1, &[palm(0, x, y)]);
        assert_eq!(game.progress().0, 5);
        // Each hit is worth more than the last, up to a limit.
        game.moles[0].hits = 30;
        run(&mut game, 0.15, 1, &[palm(0, x, lifted)]);
        let before = game.progress().4;
        run(&mut game, 0.15, 1, &[palm(0, x, y)]);
        assert_eq!(game.progress().4 - before, MOST_POINTS);
    }

    #[test]
    fn a_mole_ducks_when_its_time_is_up_however_often_it_was_hit() {
        let mut game = quiet_round(1);
        let (x, y) = mole_up(&mut game, 0.3, false, 1.5, 1);
        run(&mut game, 0.2, 1, &[palm(0, x, y)]);
        run(&mut game, 1.5, 1, &[palm(0, x, y)]);
        assert!(game.moles.is_empty());
        // It was hit, so it did not get away. One that nobody touches does.
        assert_eq!(game.progress(), (1, 1, 0, 1, POINTS));
        mole_up(&mut game, 0.7, false, 1.0, 1);
        run(&mut game, 1.2, 1, &[palm(0, 100.0, 100.0)]);
        assert_eq!(game.progress(), (1, 1, 1, 1, POINTS));
    }

    #[test]
    fn a_golden_mole_is_worth_three_times_as_much() {
        let mut game = quiet_round(1);
        let (x, y) = mole_up(&mut game, 0.5, true, 3.0, 1);
        run(&mut game, 0.15, 1, &[palm(0, x, y)]);
        run(&mut game, 0.15, 1, &[palm(0, x, y - 300.0)]);
        run(&mut game, 0.15, 1, &[palm(0, x, y)]);
        assert_eq!(game.progress().4, (POINTS + POINTS + HIT_BONUS) * GOLD_TIMES);
    }

    #[test]
    fn a_hand_parked_low_on_the_screen_earns_nothing() {
        let mut game = WhackAMole::new(false, 11);
        game.update(&frame(Vec::new(), true, 1), W, H, &mut Out::default());
        let parked = [palm(0, 0.5 * W, 0.66 * H)];
        while game.in_play() {
            game.update(&frame(parked.to_vec(), false, 1), W, H, &mut Out::default());
        }
        let (hits, _, escaped, _, score) = game.progress();
        assert_eq!((hits, score), (0, 0));
        assert!(escaped > 20, "{escaped} moles came up");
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
            // Moles up together are never on top of each other.
            for (i, a) in game.moles.iter().enumerate() {
                assert!(game.moles[..i].iter().all(|b| (a.x - b.x).abs() * W > MOLE_RADIUS * H * 2.0));
            }
            if seconds < 20.0 {
                early += game.escaped[0] - before;
            } else if seconds > 40.0 {
                late += game.escaped[0] - before;
            }
        }
        assert!((59.5..60.5).contains(&seconds), "{seconds}");
        assert!(late > early + 5, "{early} moles in the first 20 seconds, {late} in the last 20");
        assert_eq!(most, 3);
        assert!(matches!(game.shell.phase, Phase::Over { .. }));
    }

    #[test]
    fn with_two_players_the_same_mole_comes_up_on_both_halves_and_each_hits_their_own() {
        let mut game = quiet_round(2);
        let (x, y) = mole_up(&mut game, 0.3, false, 3.0, 2);
        let moles = game.targets(W, H);
        assert_eq!(moles.len(), 2);
        assert!((moles[0].0 + moles[1].0 - W).abs() < 0.01 && moles[0].1 == moles[1].1);
        // Player 1 has a mallet on each mole; only the one on their half counts.
        let both = [Cursor { player: 0, id: 1, x, y }, Cursor { player: 0, id: 2, x: W - x, y }];
        run(&mut game, 0.2, 2, &both);
        assert_eq!((game.hits, game.score), ([1, 0], [POINTS, 0]));
        // Player 2's own mallet does.
        run(&mut game, 0.2, 2, &[palm(1, W - x, y)]);
        assert_eq!((game.hits, game.score), ([1, 1], [POINTS, POINTS]));
    }


    /// The moles that come up in a whole round with no hand in view, and the
    /// most that are up at once, at a level.
    fn came_up(level: Level) -> (u32, usize) {
        let mut game = WhackAMole::new(false, 6);
        game.update(&Input { level, confirm: true, dt: DT, ..Default::default() }, W, H, &mut Out::default());
        let mut most = 0;
        for _ in 0..(61.0 / DT) as usize {
            game.update(&Input { level, dt: DT, ..Default::default() }, W, H, &mut Out::default());
            most = most.max(game.moles.len());
        }
        assert!(!game.shell.playing());
        (game.progress().2, most)
    }

    #[test]
    fn kids_has_fewer_moles_that_stay_up_longer_and_advanced_the_opposite() {
        let (kids, normal, advanced) = (came_up(Level::Kids), came_up(Level::Normal), came_up(Level::Advanced));
        assert!(kids.0 < normal.0 && normal.0 < advanced.0, "{kids:?} {normal:?} {advanced:?}");
        assert_eq!((kids.1, normal.1, advanced.1), (2, 3, 3));
        assert!(kids.0 >= 20, "a Kids round still has plenty to hit: {kids:?}");
        let (k, a) = (tuning(Level::Kids), tuning(Level::Advanced));
        assert!(k.up.1 >= UP.0 && a.up.0 < UP.0 && k.reach > REACH && a.reach < REACH);
    }
}

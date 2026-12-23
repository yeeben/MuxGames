//! Dodge: rocks fall and bars fly at everyone in view; get out of the way.
//!
//! The host tracks every body the camera can see, and everyone in view
//! plays, up to four. Each player gets their own rocks, aimed at them: a
//! rock falls where they stand, so they step aside. Every few seconds a bar
//! flies across the whole screen at one player's head height, each player in
//! turn, so everyone that tall ducks. A warning shows where each will come. Only the head and the body between the shoulders
//! and hips can be hit, not the arms. A hit costs one of 3 lives; each
//! obstacle dodged scores, more for each one in a row. A round lasts 60
//! seconds, and the obstacles come faster and more often as it goes.

use arcade_sdk::ui::{self, AMBER, DIM, Front, GREEN, MUTED, PANEL, PAPER, Phase, Popups, Shell, Standing};
use arcade_sdk::{Body, Game, Input, Joint, Level, Out, Pointer, Rng, Sfx, Shapes, Wave, note, rgb};

pub const ROUND_SECONDS: f32 = 60.0;
pub const LIVES: u32 = 3;
/// After a hit, a player cannot be hit again for this long.
pub const SAFE_SECONDS: f32 = 1.2;
/// A dodge scores this, and this much more for each dodge before it in a
/// row, up to `MOST_POINTS`.
pub const POINTS: u32 = 10;
pub const STREAK_POINTS: u32 = 2;
pub const MOST_POINTS: u32 = 30;
pub const MOST_PLAYERS: usize = 4;
/// The count before the first obstacle.
const COUNTDOWN: f32 = 3.0;
/// How long the warning shows before a rock drops or a bar sets off.
pub const ROCK_WARNING: f32 = 0.8;
pub const BAR_WARNING: f32 = 1.0;
/// Bars only start this far into the round, so the first ones are rocks.
/// After that they come from alternate sides, one for the whole room at a
/// time, aimed at each player in turn.
pub const BARS_AFTER: f32 = 8.0;
/// The time between one rock and the next for each player, and between one
/// bar and the next, at the start and at the end of the round.
pub const GAP: (f32, f32) = (2.4, 1.2);
pub const BAR_GAP: (f32, f32) = (6.0, 3.0);
/// How long a rock takes from the top of the screen to the bottom, and a bar
/// from one side to the other, at the start and at the end of the round.
const FALL: (f32, f32) = (1.2, 0.8);
const FLY: (f32, f32) = (1.1, 0.75);
/// Sizes, in shoulder widths of the player aimed at: a rock's radius, a
/// bar's thickness, and how far off a rock may land from where they stood.
const ROCK_SIZE: f32 = 0.5;
const BAR_SIZE: f32 = 0.55;
const AIM_SPREAD: f32 = 0.25;
/// The head's radius, in shoulder widths.
const HEAD_SIZE: f32 = 0.35;
const COLORS: [u32; MOST_PLAYERS] = [0x4D8DFF, 0xFF6FB5, 0xB18CFF, 0xFFB020];
const RED: u32 = 0xFF4D5E;

/// The numbers that differ between the difficulty levels. Pairs are the
/// value at the start and at the end of the round.
struct Tuning {
    lives: u32,
    /// How long the warning shows before a rock drops or a bar sets off.
    rock_warning: f32,
    bar_warning: f32,
    /// How far into the round the first bar comes.
    bars_after: f32,
    /// The time between one rock and the next for each player, and between
    /// one bar and the next.
    gap: (f32, f32),
    bar_gap: (f32, f32),
    /// How long a rock takes to fall and a bar to cross.
    fall: (f32, f32),
    fly: (f32, f32),
}

fn tuning(level: Level) -> Tuning {
    level.pick(
        Tuning { lives: 5, rock_warning: 1.2, bar_warning: 1.5, bars_after: 20.0, gap: (3.4, 2.2), bar_gap: (10.0, 6.0), fall: (1.7, 1.25), fly: (1.6, 1.2) },
        Tuning { lives: LIVES, rock_warning: ROCK_WARNING, bar_warning: BAR_WARNING, bars_after: BARS_AFTER, gap: GAP, bar_gap: BAR_GAP, fall: FALL, fly: FLY },
        Tuning { lives: LIVES, rock_warning: 0.6, bar_warning: 0.8, bars_after: 5.0, gap: (1.8, 0.85), bar_gap: (4.5, 2.2), fall: (1.0, 0.65), fly: (0.95, 0.6) },
    )
}

fn lerp(range: (f32, f32), k: f32) -> f32 {
    range.0 + (range.1 - range.0) * k.clamp(0.0, 1.0)
}

/// What can be hit of a body: its head, and its trunk from the shoulders to
/// the hips. Arms are left out, so a flailing hand is never a hit.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub head: (f32, f32),
    pub head_r: f32,
    /// Left, top, right and bottom.
    pub trunk: (f32, f32, f32, f32),
    /// The distance between the shoulders: how big the person looks.
    pub shoulders: f32,
}

impl Target {
    pub fn of(body: &Body) -> Option<Self> {
        let (a, b) = (body.joint(Joint::LeftShoulder)?, body.joint(Joint::RightShoulder)?);
        let shoulders = ui::shoulder_width(body)?.max(1.0);
        let top = a.1.min(b.1);
        let hips = [Joint::LeftHip, Joint::RightHip].iter().filter_map(|&j| body.joint(j)).map(|p| p.1).reduce(f32::max);
        let bottom = hips.unwrap_or(top + shoulders * 1.3).max(top + shoulders * 0.5);
        let head = body.joint(Joint::Nose).unwrap_or(((a.0 + b.0) / 2.0, top - shoulders * 0.5));
        Some(Self { head, head_r: shoulders * HEAD_SIZE, trunk: (a.0.min(b.0), top, a.0.max(b.0), bottom), shoulders })
    }

    fn middle(&self) -> f32 {
        (self.trunk.0 + self.trunk.2) / 2.0
    }

    /// Whether a circle touches the head or the trunk.
    fn touches_circle(&self, x: f32, y: f32, r: f32) -> bool {
        let head = (x - self.head.0).hypot(y - self.head.1) < r + self.head_r;
        let (l, t, rt, b) = self.trunk;
        let (cx, cy) = (x.clamp(l, rt), y.clamp(t, b));
        head || (x - cx).hypot(y - cy) < r
    }

    /// Whether a box (left, top, right, bottom) touches the head or the trunk.
    fn touches_box(&self, (l, t, r, b): (f32, f32, f32, f32)) -> bool {
        let (cx, cy) = (self.head.0.clamp(l, r), self.head.1.clamp(t, b));
        let head = (self.head.0 - cx).hypot(self.head.1 - cy) < self.head_r;
        let (tl, tt, tr, tb) = self.trunk;
        head || (l < tr && r > tl && t < tb && b > tt)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Falls straight down: step aside.
    Rock,
    /// Flies across at head height: duck.
    Bar,
}

/// Something coming at a player.
#[derive(Clone, Debug)]
pub struct Obstacle {
    pub kind: Kind,
    /// The player it is aimed at, by number from 1.
    pub target: usize,
    /// Seconds of warning left; 0 once it is moving.
    pub warning: f32,
    /// Seconds since it set off.
    pub moving: f32,
    /// How long it takes to cross the screen.
    pub crossing: f32,
    /// A rock's centre, or a bar's middle across the screen and its height.
    pub x: f32,
    pub y: f32,
    /// A rock's radius, or a bar's thickness.
    pub size: f32,
    /// A bar's length, and whether it comes from the screen's left.
    pub length: f32,
    pub from_left: bool,
    /// The players it has hit, by number.
    hit: Vec<usize>,
}

impl Obstacle {
    /// For a bar: its box (left, top, right, bottom).
    fn bar_box(&self) -> (f32, f32, f32, f32) {
        (self.x - self.length / 2.0, self.y - self.size / 2.0, self.x + self.length / 2.0, self.y + self.size / 2.0)
    }

    fn touches(&self, target: &Target) -> bool {
        match self.kind {
            Kind::Rock => target.touches_circle(self.x, self.y, self.size),
            Kind::Bar => target.touches_box(self.bar_box()),
        }
    }
}

struct Player {
    body: Option<u32>,
    /// Where they were last seen, across the screen, and what can be hit.
    x: f32,
    target: Option<Target>,
    /// The height of their head when standing up: the highest it has been
    /// lately. Bars fly at this height, so that someone still crouching from
    /// the last bar is not given one they cannot get under.
    standing: Option<f32>,
    number: usize,
    score: u32,
    lives: u32,
    streak: u32,
    best_streak: u32,
    dodged: u32,
    hits: u32,
    /// Seconds they cannot be hit for, after a hit.
    safe: f32,
    /// Seconds until their next rock.
    next: f32,
    unseen: f32,
    /// Seconds into the round when they lost their last life.
    out_at: Option<f32>,
    /// 1 just after a hit, fading to 0.
    flash: f32,
}

impl Player {
    fn color(&self) -> u32 {
        COLORS[(self.number - 1) % COLORS.len()]
    }

    fn label(&self) -> String {
        format!("PLAYER {}", self.number)
    }

    fn playing(&self) -> bool {
        self.lives > 0
    }
}

pub struct Dodge {
    level: Level,
    shell: Shell,
    rng: Rng,
    /// Seconds left of the count, then seconds into the round.
    countdown: f32,
    clock: f32,
    players: Vec<Player>,
    obstacles: Vec<Obstacle>,
    /// Seconds into the round of the next bar, and how many have flown.
    next_bar: f32,
    bars: usize,
    /// Rock pieces flying apart: x, y, speed x, speed y, life.
    pieces: Vec<(f32, f32, f32, f32, f32)>,
    popups: Popups,
}

impl Dodge {
    /// With `saved` false, scores are not read from or written to disk.
    pub fn new(saved: bool, seed: u64) -> Self {
        Self {
            level: Level::Normal,
            shell: Shell::new("dodge", saved),
            rng: Rng::new(seed),
            countdown: COUNTDOWN,
            clock: 0.0,
            players: Vec::new(),
            obstacles: Vec::new(),
            next_bar: BARS_AFTER,
            bars: 0,
            pieces: Vec::new(),
            popups: Popups::default(),
        }
    }

    fn begin(&mut self) {
        (self.countdown, self.clock) = (COUNTDOWN, 0.0);
        (self.next_bar, self.bars) = (tuning(self.level).bars_after, 0);
        self.players.clear();
        self.obstacles.clear();
        self.pieces.clear();
        self.popups.clear();
    }

    /// For the test bot: the centre of the button that starts a round, if one is showing.
    pub fn button(&self) -> Option<(f32, f32)> {
        self.shell.button()
    }

    /// For the test bot: what is coming, and at whom.
    pub fn obstacles(&self) -> &[Obstacle] {
        &self.obstacles
    }

    /// For the test bot: each player's (score, dodged, hits, lives), by number.
    pub fn standings(&self) -> Vec<(u32, u32, u32, u32)> {
        self.players.iter().map(|p| (p.score, p.dodged, p.hits, p.lives)).collect()
    }

    /// For the test bot: seconds into the round, once the count is over.
    pub fn clock(&self) -> f32 {
        self.clock
    }

    /// Matches the bodies in view to the players, as Pose Match does: by the
    /// host's id, then a lost player to the nearest new body where they were.
    /// Anyone else in view joins during the count, up to `MOST_PLAYERS`.
    fn find_players<'a>(&mut self, bodies: &'a [Body], dt: f32, w: f32) -> Vec<Option<&'a Body>> {
        let mut free: Vec<&Body> = bodies.iter().filter(|b| b.center().is_some()).collect();
        let mut seen: Vec<Option<&Body>> = vec![None; self.players.len()];
        for (player, slot) in self.players.iter().zip(seen.iter_mut()) {
            if let Some(i) = free.iter().position(|b| Some(b.id) == player.body) {
                *slot = Some(free.remove(i));
            }
        }
        for (player, slot) in self.players.iter().zip(seen.iter_mut()).filter(|(_, slot)| slot.is_none()) {
            let nearest = free
                .iter()
                .enumerate()
                .map(|(i, b)| (i, (b.center().unwrap().0 - player.x).abs()))
                .filter(|&(_, d)| d < 0.12 * w)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((i, _)) = nearest {
                *slot = Some(free.remove(i));
            }
        }
        // Newcomers join before the first obstacle, not in the middle of a round.
        let joining = self.countdown > 0.0;
        for body in free.into_iter().filter(|_| joining) {
            if self.players.len() >= MOST_PLAYERS {
                break;
            }
            self.players.push(Player {
                body: Some(body.id),
                x: body.center().unwrap().0,
                target: None,
                standing: None,
                number: self.players.len() + 1,
                score: 0,
                lives: tuning(self.level).lives,
                streak: 0,
                best_streak: 0,
                dodged: 0,
                hits: 0,
                safe: 0.0,
                next: 1.0,
                unseen: 0.0,
                out_at: None,
                flash: 0.0,
            });
            seen.push(Some(body));
        }
        for (player, body) in self.players.iter_mut().zip(&seen) {
            match body {
                Some(body) => {
                    player.body = Some(body.id);
                    player.x = body.center().unwrap().0;
                    player.target = Target::of(body);
                    player.unseen = 0.0;
                    if let Some(target) = player.target {
                        // Up at once; down only slowly, over a few seconds.
                        let head = target.head.1;
                        let standing = player.standing.get_or_insert(head);
                        *standing = if head < *standing { head } else { *standing + (head - *standing) * (dt * 0.4).min(1.0) };
                    }
                }
                None => {
                    (player.body, player.target) = (None, None);
                    player.unseen += dt;
                }
            }
        }
        seen
    }

    /// A new rock, or bar, aimed at `player`.
    fn launch(&mut self, player: usize, bar: bool, w: f32, out: &mut Out) {
        let Some(target) = self.players[player].target else { return };
        let k = self.clock / ROUND_SECONDS;
        let t = tuning(self.level);
        let from_left = self.bars % 2 == 0;
        let s = target.shoulders;
        let obstacle = if bar {
            let length = (w * 0.3).max(s * 3.0);
            Obstacle {
                kind: Kind::Bar,
                target: self.players[player].number,
                warning: t.bar_warning,
                moving: 0.0,
                crossing: lerp(t.fly, k),
                x: if from_left { -length / 2.0 } else { w + length / 2.0 },
                y: self.players[player].standing.unwrap_or(target.head.1),
                size: s * BAR_SIZE,
                length,
                from_left,
                hit: Vec::new(),
            }
        } else {
            let r = s * ROCK_SIZE;
            let x = (target.middle() + self.rng.range(-AIM_SPREAD, AIM_SPREAD) * s).clamp(r, w - r);
            Obstacle {
                kind: Kind::Rock,
                target: self.players[player].number,
                warning: t.rock_warning,
                moving: 0.0,
                crossing: lerp(t.fall, k),
                x,
                y: -r,
                size: r,
                length: 0.0,
                from_left: false,
                hit: Vec::new(),
            }
        };
        out.play_at(Sfx::new(Wave::Square, 880.0, 880.0, 0.06, 0.08), obstacle.x.clamp(0.0, w), w);
        out.play_at(Sfx::new(Wave::Square, 880.0, 880.0, 0.06, 0.08).after(0.12), obstacle.x.clamp(0.0, w), w);
        self.obstacles.push(obstacle);
    }

    fn finish(&mut self, out: &mut Out) {
        if self.players.len() >= 2 {
            self.shell.finish_versus(out);
        } else {
            let score = self.players.first().map_or(0, |p| p.score);
            self.shell.finish(score, out);
        }
    }

    fn update_round(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        let dt = input.dt.min(0.05);
        self.find_players(&input.bodies, dt, w);
        if self.countdown > 0.0 {
            let before = self.countdown;
            self.countdown -= dt;
            if self.countdown.ceil() < before.ceil() && self.countdown > 0.0 {
                out.play(ui::sfx_tick());
            }
            if self.countdown <= 0.0 {
                // Number the players from the left, as they stand now.
                self.players.sort_by(|a, b| a.x.total_cmp(&b.x));
                self.players.iter_mut().enumerate().for_each(|(i, p)| p.number = i + 1);
            }
            return;
        }
        self.clock += dt;

        // Each player still in, and in view, gets their own rocks.
        let k = self.clock / ROUND_SECONDS;
        let t = tuning(self.level);
        for i in 0..self.players.len() {
            let player = &mut self.players[i];
            player.safe = (player.safe - dt).max(0.0);
            player.flash = (player.flash - dt * 2.0).max(0.0);
            if !player.playing() || player.target.is_none() {
                continue;
            }
            player.next -= dt;
            if player.next <= 0.0 {
                player.next = lerp(t.gap, k) * self.rng.range(0.8, 1.2);
                self.launch(i, false, w, out);
            }
        }
        // Bars, for the whole room, at each player's height in turn.
        if self.clock >= self.next_bar {
            let ready: Vec<usize> = (0..self.players.len()).filter(|&i| self.players[i].playing() && self.players[i].target.is_some()).collect();
            if !ready.is_empty() {
                let player = ready[self.bars % ready.len()];
                self.launch(player, true, w, out);
                self.bars += 1;
                self.next_bar = self.clock + lerp(t.bar_gap, k) * self.rng.range(0.85, 1.15);
            }
        }

        // Move the obstacles, and see what they hit.
        for obstacle in &mut self.obstacles {
            if obstacle.warning > 0.0 {
                obstacle.warning = (obstacle.warning - dt).max(0.0);
                if obstacle.warning == 0.0 && obstacle.kind == Kind::Bar {
                    out.play_at(Sfx::new(Wave::Noise, 900.0, 300.0, obstacle.crossing, 0.18), w / 2.0, w);
                }
                continue;
            }
            obstacle.moving += dt;
            let along = obstacle.moving / obstacle.crossing;
            match obstacle.kind {
                Kind::Rock => obstacle.y = -obstacle.size + (h + 2.0 * obstacle.size) * along,
                Kind::Bar => {
                    let span = w + obstacle.length;
                    let x = -obstacle.length / 2.0 + span * along;
                    obstacle.x = if obstacle.from_left { x } else { w - x };
                }
            }
        }
        let mut shattered = Vec::new();
        for (o, obstacle) in self.obstacles.iter_mut().enumerate() {
            if obstacle.warning > 0.0 {
                continue;
            }
            for player in self.players.iter_mut() {
                let Some(target) = player.target else { continue };
                if !player.playing() || player.safe > 0.0 || obstacle.hit.contains(&player.number) || !obstacle.touches(&target) {
                    continue;
                }
                obstacle.hit.push(player.number);
                player.lives -= 1;
                player.hits += 1;
                player.streak = 0;
                player.safe = SAFE_SECONDS;
                player.flash = 1.0;
                let text = if player.lives == 0 { "OUT".to_string() } else { "HIT".to_string() };
                self.popups.add(target.head.0, target.head.1 - target.shoulders, text, RED);
                out.play_at(Sfx::new(Wave::Square, 220.0, 70.0, 0.3, 0.3), target.head.0, w);
                out.play_at(Sfx::new(Wave::Noise, 400.0, 100.0, 0.25, 0.25), target.head.0, w);
                if player.lives == 0 {
                    player.out_at = Some(self.clock);
                }
                if obstacle.kind == Kind::Rock {
                    shattered.push(o);
                }
            }
        }
        for &o in shattered.iter().rev() {
            let rock = self.obstacles.remove(o);
            self.shatter(&rock);
            // A rock that broke on someone has done its work.
            self.resolve(&rock, h, w, out);
        }

        // Obstacles that have crossed the screen are over: a dodge for the
        // player they were aimed at, if it missed them.
        let mut i = 0;
        while i < self.obstacles.len() {
            let o = &self.obstacles[i];
            let gone = o.warning == 0.0 && o.moving >= o.crossing;
            if gone {
                let obstacle = self.obstacles.remove(i);
                if obstacle.kind == Kind::Rock {
                    out.play_at(Sfx::new(Wave::Triangle, 110.0, 55.0, 0.2, 0.2), obstacle.x, w);
                }
                self.resolve(&obstacle, h, w, out);
            } else {
                i += 1;
            }
        }
        for piece in &mut self.pieces {
            piece.3 += 1600.0 * dt;
            (piece.0, piece.1, piece.4) = (piece.0 + piece.2 * dt, piece.1 + piece.3 * dt, piece.4 - dt);
        }
        self.pieces.retain(|p| p.4 > 0.0);

        let anyone_in = self.players.iter().any(Player::playing);
        if self.clock >= ROUND_SECONDS || (!self.players.is_empty() && !anyone_in) {
            self.obstacles.clear();
            self.finish(out);
        }
    }

    /// Scores an obstacle that is over, for the player it was aimed at.
    /// Scores an obstacle that is over: a dodge for the player it was aimed
    /// at, and for a bar, for anyone else standing tall enough that it would
    /// have hit them.
    fn resolve(&mut self, obstacle: &Obstacle, h: f32, w: f32, out: &mut Out) {
        let _ = h;
        for player in self.players.iter_mut() {
            // Nothing for one they could not have dodged, being out of view or out.
            let Some(target) = player.target else { continue };
            if obstacle.hit.contains(&player.number) || !player.playing() {
                continue;
            }
            let in_its_way = obstacle.target == player.number
                || (obstacle.kind == Kind::Bar
                    && player.standing.is_some_and(|y| (y - obstacle.y).abs() < obstacle.size / 2.0 + target.head_r));
            if !in_its_way {
                continue;
            }
            let points = (POINTS + STREAK_POINTS * player.streak).min(MOST_POINTS);
            player.score += points;
            player.dodged += 1;
            player.streak += 1;
            player.best_streak = player.best_streak.max(player.streak);
            self.popups.add(target.head.0, target.head.1 - target.shoulders * 0.9, format!("+{points}"), GREEN);
            let step = player.streak.min(12) as f32;
            out.play_at(Sfx::new(Wave::Sine, note(12.0 + step), note(12.0 + step), 0.12, 0.18), target.head.0, w);
        }
    }

    fn shatter(&mut self, rock: &Obstacle) {
        for i in 0..10 {
            let a = i as f32 / 10.0 * std::f32::consts::TAU + self.rng.range(-0.3, 0.3);
            let speed = self.rng.range(250.0, 600.0);
            self.pieces.push((rock.x, rock.y, a.cos() * speed, a.sin() * speed - 300.0, self.rng.range(0.4, 0.7)));
        }
    }
}

impl Game for Dodge {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        self.level = input.level;
        if self.shell.menus(input, w, h, out) {
            self.begin();
        }
        self.popups.update(input.dt, h);
        if self.shell.playing() {
            self.update_round(input, w, h, out);
        }
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, u) = (g.w, g.unit());
        match self.shell.phase {
            Phase::Ready => {
                let rules = format!("60 SECONDS   {} LIVES   EVERY DODGE IN A ROW SCORES MORE", tuning(input.level).lives);
                let front = Front { title: "DODGE", tagline: "STEP ASIDE FROM THE ROCKS. DUCK UNDER THE BARS.", rules: &rules };
                self.shell.draw_ready(g, input, &front);
                cover(g, w / 2.0, 150.0 * u, u * 1.25);
                let people = match input.bodies.len() {
                    0 => ("NOBODY IN VIEW YET. STAND BACK SO THE CAMERA SEES YOUR HEAD AND BODY.".to_string(), AMBER),
                    1 => ("1 PERSON IN VIEW. EVERYONE IN VIEW PLAYS, UP TO 4.".to_string(), GREEN),
                    n => (format!("{n} PEOPLE IN VIEW. EVERYONE IN VIEW PLAYS, UP TO 4."), GREEN),
                };
                g.text_centered(w / 2.0, 552.0 * u, 2.4 * u, &people.0, rgb(people.1, 1.0));
            }
            Phase::Playing => self.render_round(g, input),
            Phase::Over { .. } => {
                if self.players.len() >= 2 {
                    let standings: Vec<Standing> = self
                        .players
                        .iter()
                        .map(|p| Standing { label: p.label(), color: p.color(), score: p.score, detail: summary(p), portrait: None })
                        .collect();
                    self.shell.draw_standings(g, input, "DODGE   ROUND OVER", &standings);
                    return;
                }
                let player = self.players.first();
                let stats = [
                    ("DODGED", player.map_or(0, |p| p.dodged).to_string(), PAPER),
                    ("BEST RUN", player.map_or(0, |p| p.best_streak).to_string(), AMBER),
                    ("HITS", player.map_or(0, |p| p.hits).to_string(), PAPER),
                ];
                let score = player.map_or(0, |p| p.score);
                self.shell.draw_over(g, input, "DODGE   ROUND OVER", score, stats);
            }
        }
    }

    fn camera_brightness(&self) -> f32 {
        if self.shell.playing() { 0.7 } else { 0.3 }
    }

    fn pointer(&self) -> Pointer {
        Pointer::Palm
    }

    fn in_play(&self) -> bool {
        self.shell.playing()
    }

    fn open_palm_pauses(&self) -> bool {
        // Hands go everywhere while dodging.
        false
    }

    fn wants_bodies(&self) -> bool {
        true
    }
}

impl Dodge {
    fn render_round(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());

        // Warnings, under everything else.
        for o in self.obstacles.iter().filter(|o| o.warning > 0.0) {
            let pulse = 0.5 + 0.5 * (o.warning * 18.0).sin();
            match o.kind {
                // Its sign is drawn last, over the scores.
                Kind::Rock => g.rect(o.x - o.size, 0.0, o.size * 2.0, h, rgb(RED, 0.06 + 0.05 * pulse)),
                Kind::Bar => {
                    g.rect(0.0, o.y - o.size / 2.0, w, o.size, rgb(RED, 0.1 + 0.1 * pulse));
                    let x = if o.from_left { 60.0 * u } else { w - 60.0 * u };
                    draw_warning(g, x, o.y, 30.0 * u, pulse);
                    let text_x = if o.from_left { 110.0 * u } else { w - 110.0 * u - Shapes::text_width(3.0 * u, "DUCK!") };
                    g.text(text_x, o.y - 10.5 * u, 3.0 * u, "DUCK!", rgb(PAPER, 0.6 + 0.4 * pulse));
                }
            }
        }

        // Everyone's skeleton, with what can be hit shaded in.
        for body in &input.bodies {
            let player = self.players.iter().find(|p| p.body == Some(body.id));
            let (color, alpha) = match player {
                Some(p) if !p.playing() => (DIM, 0.5),
                // Blinking while safe after a hit.
                Some(p) if p.safe > 0.0 && (p.safe * 10.0) as i32 % 2 == 0 => (RED, 0.5),
                Some(p) => (p.color(), 1.0),
                None => (DIM, 0.6),
            };
            if let (Some(target), Some(_)) = (Target::of(body), player) {
                let (l, t, r, b) = target.trunk;
                g.rrect(l, t, r - l, b - t, 10.0 * u, rgb(color, 0.16 * alpha));
                g.circle(target.head.0, target.head.1, target.head_r, rgb(color, 0.2 * alpha));
            }
            ui::draw_body(g, body, color, alpha);
            let (Some(player), Some(target)) = (player, Target::of(body)) else { continue };
            let label_y = target.head.1 - target.head_r - 44.0 * u;
            let label = if player.playing() { format!("P{}", player.number) } else { format!("P{} OUT", player.number) };
            g.text_centered(target.head.0, label_y, 2.8 * u, &label, rgb(if player.playing() { player.color() } else { DIM }, 1.0));
            if player.flash > 0.0 {
                g.circle(target.head.0, target.head.1, target.head_r * (1.0 + player.flash), rgb(RED, 0.4 * player.flash));
            }
        }

        // The obstacles.
        for o in self.obstacles.iter().filter(|o| o.warning == 0.0) {
            match o.kind {
                Kind::Rock => draw_rock(g, o.x, o.y, o.size),
                Kind::Bar => {
                    let (l, t, r, _) = o.bar_box();
                    // Streaks behind it, the way it has come.
                    for (i, frac) in [0.2, 0.5, 0.8].into_iter().enumerate() {
                        let long = o.length * (0.7 - 0.15 * i as f32);
                        let y = t + o.size * frac;
                        let (x0, x1) = if o.from_left { (l - long, l) } else { (r, r + long) };
                        g.line(x0, y, x1, y, 4.0 * u, rgb(0xFFFFFF, 0.22 - 0.05 * i as f32));
                    }
                    draw_bar(g, l, t, r - l, o.size);
                }
            }
        }
        for &(x, y, _, _, life) in &self.pieces {
            g.circle(x, y, 9.0 * u * life.min(0.5) * 2.0, rgb(0x8A8F98, life.min(0.5) * 2.0));
        }

        ui::timer_bar(g, if self.countdown > 0.0 { ROUND_SECONDS } else { ROUND_SECONDS - self.clock }, ROUND_SECONDS);

        // Scores and lives, top left.
        for (i, player) in self.players.iter().enumerate() {
            let y = 24.0 * u + i as f32 * 74.0 * u;
            let alpha = if player.playing() && player.unseen < 1.0 { 1.0 } else { 0.45 };
            g.rrect(28.0 * u, y, 330.0 * u, 64.0 * u, 16.0 * u, rgb(PANEL, 0.78));
            g.rect(28.0 * u, y + 12.0 * u, 7.0 * u, 40.0 * u, rgb(player.color(), alpha));
            g.text(52.0 * u, y + 22.0 * u, 2.4 * u, &format!("P{}", player.number), rgb(player.color(), alpha));
            g.text_right(220.0 * u, y + 14.0 * u, 5.0 * u, &player.score.to_string(), rgb(PAPER, alpha));
            // Three hearts as they were; more are drawn smaller, to fit the panel.
            let lives = tuning(self.level).lives;
            let (step, size, x0) = if lives <= 3 { (34.0, 13.0, 252.0) } else { (23.0, 10.0, 246.0) };
            for life in 0..lives {
                let color = if life < player.lives { rgb(0xFF4D6D, alpha) } else { rgb(0x4A4F58, 1.0) };
                arcade_sdk::fruit::heart(g, (x0 + life as f32 * step) * u, y + 34.0 * u, size * u, color);
            }
        }
        if self.players.len() == 1 {
            let best = self.shell.scores.best().map_or("NO BEST YET".to_string(), |b| format!("BEST {b}"));
            g.text(52.0 * u, 100.0 * u, 2.2 * u, &best, rgb(MUTED, 1.0));
        }
        // A rock's sign at the top of its column, or under the scores and the
        // clock where it would cover them.
        let below_scores = 24.0 * u + self.players.len() as f32 * 74.0 * u + 40.0 * u;
        for o in self.obstacles.iter().filter(|o| o.warning > 0.0 && o.kind == Kind::Rock) {
            let y = if o.x < 400.0 * u { below_scores } else if (o.x - w / 2.0).abs() < 300.0 * u { 150.0 * u } else { 46.0 * u };
            draw_warning(g, o.x, y, 30.0 * u, 0.5 + 0.5 * (o.warning * 18.0).sin());
        }
        self.popups.draw(g);

        if self.countdown > 0.0 {
            g.text_centered(w / 2.0, h * 0.5 - 100.0 * u, 20.0 * u, &format!("{}", self.countdown.ceil() as u32), rgb(PAPER, 1.0));
            g.text_centered(w / 2.0, h * 0.5 + 60.0 * u, 3.0 * u, "ROCKS FALL: STEP ASIDE.   BARS FLY: DUCK.", rgb(MUTED, 1.0));
        }
        let hint = if input.bodies.is_empty() {
            Some(("STAND BACK SO THE CAMERA SEES YOUR HEAD AND BODY", AMBER))
        } else if self.countdown <= 0.0 && self.clock < 4.0 {
            Some(("ONLY YOUR HEAD AND BODY CAN BE HIT, NOT YOUR ARMS", MUTED))
        } else {
            None
        };
        if let Some((text, color)) = hint {
            g.text_centered(w / 2.0, h - 120.0 * u, 3.0 * u, text, rgb(color, 1.0));
        }
        ui::tracking_chip(g, input);
        ui::chip(g, true, "ESC = PAUSE", None);
    }
}

/// One line about a player's round, for the results.
fn summary(player: &Player) -> String {
    let end = match player.out_at {
        Some(t) => format!("OUT AFTER {} S", t as u32),
        None if player.lives == 1 => "1 LIFE LEFT".to_string(),
        None => format!("{} LIVES LEFT", player.lives),
    };
    format!("{} DODGED   BEST RUN {}   {end}", player.dodged, player.best_streak)
}

/// A red warning sign: a circle with an exclamation mark.
fn draw_warning(g: &mut Shapes, x: f32, y: f32, r: f32, pulse: f32) {
    g.circle(x, y, r * (1.0 + 0.1 * pulse), rgb(RED, 0.9));
    g.rrect(x - r * 0.12, y - r * 0.62, r * 0.24, r * 0.78, r * 0.1, rgb(PAPER, 1.0));
    g.circle(x, y + r * 0.45, r * 0.14, rgb(PAPER, 1.0));
}

fn draw_rock(g: &mut Shapes, x: f32, y: f32, r: f32) {
    g.circle(x + r * 0.08, y + r * 0.1, r, rgb(0x000000, 0.25));
    g.circle(x, y, r, rgb(0x7D828C, 1.0));
    g.circle(x - r * 0.15, y - r * 0.18, r * 0.78, rgb(0x969BA5, 1.0));
    g.circle(x + r * 0.35, y + r * 0.3, r * 0.2, rgb(0x5E636C, 1.0));
    g.circle(x - r * 0.4, y + r * 0.25, r * 0.13, rgb(0x5E636C, 1.0));
    g.circle(x + r * 0.05, y - r * 0.4, r * 0.15, rgb(0x6C717A, 1.0));
    g.circle(x - r * 0.35, y - r * 0.4, r * 0.16, rgb(0xC3C7CF, 0.8));
}

/// A yellow bar with dark warning stripes, (`x`, `y`) its top left.
fn draw_bar(g: &mut Shapes, x: f32, y: f32, length: f32, thick: f32) {
    let edge = (thick * 0.12).max(2.0);
    g.rrect(x - edge, y - edge, length + 2.0 * edge, thick + 2.0 * edge, thick / 2.0 + edge, rgb(0x14171D, 1.0));
    g.rrect(x, y, length, thick, thick / 2.0, rgb(0xFFC531, 1.0));
    let stripe = thick * 0.9;
    let mut sx = x + thick * 0.6;
    while sx + stripe * 0.5 < x + length - thick * 0.6 {
        g.rect(sx, y, stripe * 0.5, thick, rgb(0x1F2430, 1.0));
        sx += stripe;
    }
    g.rrect(x + thick * 0.3, y + thick * 0.12, length - thick * 0.6, thick * 0.16, thick * 0.08, rgb(0xFFFFFF, 0.35));
}

/// The picture on this game's library card: a figure ducking under a bar
/// with a rock falling beside it.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    let color = rgb(COLORS[0], 1.0);
    // A figure crouching: head low, knees bent.
    let (x, y) = (cx - 20.0 * u, cy + 16.0 * u);
    g.circle(x, y - 26.0 * u, 11.0 * u, color);
    g.line(x, y - 14.0 * u, x + 6.0 * u, y + 14.0 * u, 5.0 * u, color);
    g.line(x + 6.0 * u, y + 14.0 * u, x - 10.0 * u, y + 26.0 * u, 5.0 * u, color);
    g.line(x - 10.0 * u, y + 26.0 * u, x - 4.0 * u, y + 42.0 * u, 5.0 * u, color);
    g.line(x + 6.0 * u, y + 14.0 * u, x + 22.0 * u, y + 28.0 * u, 5.0 * u, color);
    g.line(x + 22.0 * u, y + 28.0 * u, x + 20.0 * u, y + 42.0 * u, 5.0 * u, color);
    g.line(x + 1.0 * u, y - 6.0 * u, x - 18.0 * u, y + 4.0 * u, 5.0 * u, color);
    g.line(x + 1.0 * u, y - 6.0 * u, x + 20.0 * u, y + 2.0 * u, 5.0 * u, color);
    // The bar flying over it, and a rock coming down.
    for (i, frac) in [0.2, 0.5, 0.8].into_iter().enumerate() {
        let y = cy - 36.0 * u + 18.0 * u * frac;
        g.line(cx - 140.0 * u + 15.0 * i as f32 * u, y, cx - 84.0 * u, y, 2.5 * u, rgb(0xFFFFFF, 0.3 - 0.07 * i as f32));
    }
    draw_bar(g, cx - 80.0 * u, cy - 36.0 * u, 150.0 * u, 18.0 * u);
    draw_rock(g, cx + 100.0 * u, cy + 10.0 * u, 22.0 * u);
}

arcade_sdk::export_game!(dodge, Dodge, cover);

/// A person standing up straight with arms at their sides, their neck at
/// (`x`, `y`), `size` pixels from neck to hips; `duck` lowers the upper body
/// by that many pixels. For tests and the scripted checks.
pub fn standing_body(id: u32, x: f32, y: f32, size: f32, duck: f32) -> Body {
    let mut body = Body { id, joints: [None; Joint::COUNT] };
    let y = y + duck;
    let points = [
        (Joint::Nose, (0.0, -0.4)),
        (Joint::Neck, (0.0, 0.0)),
        (Joint::LeftShoulder, (-0.4, 0.0)),
        (Joint::RightShoulder, (0.4, 0.0)),
        (Joint::LeftElbow, (-0.45, 0.55)),
        (Joint::RightElbow, (0.45, 0.55)),
        (Joint::LeftWrist, (-0.47, 1.05)),
        (Joint::RightWrist, (0.47, 1.05)),
        (Joint::LeftHip, (-0.28, 1.0)),
        (Joint::RightHip, (0.28, 1.0)),
    ];
    for (joint, (dx, dy)) in points {
        body.joints[joint as usize] = Some((x + dx * size, y + dy * size));
    }
    // The feet stay on the floor when ducking: the knees bend.
    let floor = y - duck + 2.1 * size;
    for (knee, ankle, side) in [(Joint::LeftKnee, Joint::LeftAnkle, -1.0), (Joint::RightKnee, Joint::RightAnkle, 1.0)] {
        let hip_y = y + size;
        body.joints[knee as usize] = Some((x + side * (0.3 + 0.4 * duck / size).min(0.7) * size, (hip_y + floor) / 2.0));
        body.joints[ankle as usize] = Some((x + side * 0.32 * size, floor));
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 1440.0;
    const H: f32 = 900.0;
    const DT: f32 = 1.0 / 120.0;
    const SIZE: f32 = 150.0;

    fn frame(bodies: Vec<Body>, confirm: bool) -> Input {
        Input { dt: DT, bodies, confirm, ..Default::default() }
    }

    /// A round past its count, with people standing at these places.
    fn round_with(people: &[f32]) -> Dodge {
        let mut game = Dodge::new(false, 7);
        let bodies = || people.iter().enumerate().map(|(i, &x)| standing_body(i as u32 + 1, x, 350.0, SIZE, 0.0)).collect::<Vec<_>>();
        game.update(&frame(bodies(), true), W, H, &mut Out::default());
        while game.countdown > 0.0 {
            game.update(&frame(bodies(), false), W, H, &mut Out::default());
        }
        game
    }

    /// Stand-in people: where each stands, and how long after an obstacle
    /// aimed at them is first warned of they move out of its way (`None` for
    /// someone who never moves). Players are numbered from the left, so list
    /// them from the left.
    struct Crowd {
        people: Vec<(f32, Option<f32>)>,
        /// How far each has stepped aside, and ducked.
        moves: Vec<(f32, f32)>,
    }

    impl Crowd {
        fn new(people: &[(f32, Option<f32>)]) -> Self {
            Self { people: people.to_vec(), moves: vec![(0.0, 0.0); people.len()] }
        }

        fn bodies(&self) -> Vec<Body> {
            self.people
                .iter()
                .enumerate()
                .map(|(i, &(home, _))| standing_body(i as u32 + 1, home + self.moves[i].0, 350.0, SIZE, self.moves[i].1))
                .collect()
        }

        /// Starts a round with these people and plays out the count.
        fn start(&self, seed: u64) -> Dodge {
            let mut game = Dodge::new(false, seed);
            game.update(&frame(self.bodies(), true), W, H, &mut Out::default());
            while game.countdown > 0.0 {
                game.update(&frame(self.bodies(), false), W, H, &mut Out::default());
            }
            game
        }

        fn play(&mut self, game: &mut Dodge, seconds: f32) {
            for _ in 0..(seconds / DT).round() as usize {
                if !game.shell.playing() {
                    return;
                }
                for (i, &(home, react)) in self.people.iter().enumerate() {
                    let Some(react) = react else { continue };
                    let noticed: Vec<&Obstacle> = game.obstacles().iter().filter(|o| warned_for(o) >= react).collect();
                    // Rocks still above their head; the rest have gone by.
                    let rocks: Vec<f32> = noticed.iter().filter(|o| o.kind == Kind::Rock && o.y < 350.0).map(|o| o.x).collect();
                    let x = clear_of(&rocks, home, home + self.moves[i].0, W);
                    let duck = if noticed.iter().any(|o| o.kind == Kind::Bar) { 0.9 * SIZE } else { 0.0 };
                    let want = (x - home, duck);
                    let step = 6.0 * SIZE * DT;
                    let m = &mut self.moves[i];
                    m.0 += (want.0 - m.0).clamp(-step, step);
                    m.1 += (want.1 - m.1).clamp(-step, step);
                }
                game.update(&frame(self.bodies(), false), W, H, &mut Out::default());
            }
        }
    }

    /// How long an obstacle has been showing, warning included.
    pub(crate) fn warned_for(o: &Obstacle) -> f32 {
        let warning = if o.kind == Kind::Rock { ROCK_WARNING } else { BAR_WARNING };
        warning - o.warning + o.moving
    }

    /// Where to stand, as near as can be to where they are, so that none of
    /// these rocks lands on them: a long step from each, on the screen, and
    /// within a stride of their own place, as people keep to their own
    /// patch of floor.
    pub(crate) fn clear_of(rocks: &[f32], home: f32, now: f32, w: f32) -> f32 {
        let gap = 1.6 * SIZE;
        let mut spots = vec![home, now];
        rocks.iter().for_each(|&r| spots.extend([r - gap, r + gap]));
        spots
            .into_iter()
            .filter(|&x| x > 80.0 && x < w - 80.0 && (x - home).abs() <= 3.0 * SIZE)
            .filter(|&x| rocks.iter().all(|&r| (x - r).abs() >= gap - 1.0))
            .min_by(|a, b| (a - now).abs().total_cmp(&(b - now).abs()))
            .unwrap_or(now)
    }

    #[test]
    fn a_rock_falling_on_you_hits_and_one_beside_you_does_not() {
        let target = Target::of(&standing_body(1, 700.0, 350.0, SIZE, 0.0)).unwrap();
        assert!(target.touches_circle(700.0, 250.0, 40.0), "on the head");
        assert!(target.touches_circle(700.0, 450.0, 40.0), "on the body");
        assert!(!target.touches_circle(700.0 + 2.0 * SIZE, 300.0, 40.0), "a step to the side");
        // An arm is not a target: a rock by the wrist misses.
        assert!(!target.touches_circle(700.0 - 0.47 * SIZE - 30.0, 350.0 + 1.05 * SIZE, 20.0));
    }

    #[test]
    fn ducking_takes_the_head_out_of_a_bar_s_way() {
        let standing = Target::of(&standing_body(1, 700.0, 350.0, SIZE, 0.0)).unwrap();
        let ducked = Target::of(&standing_body(1, 700.0, 350.0, SIZE, 0.9 * SIZE)).unwrap();
        let thick = standing.shoulders * BAR_SIZE;
        let bar = (500.0, standing.head.1 - thick / 2.0, 900.0, standing.head.1 + thick / 2.0);
        assert!(standing.touches_box(bar));
        assert!(!ducked.touches_box(bar));
    }

    #[test]
    fn standing_still_loses_three_lives_and_ends_the_round() {
        let mut crowd = Crowd::new(&[(700.0, None)]);
        let mut game = crowd.start(7);
        crowd.play(&mut game, ROUND_SECONDS);
        let (score, dodged, hits, lives) = game.standings()[0];
        assert_eq!((hits, lives), (LIVES, 0));
        assert!(matches!(game.shell.phase, Phase::Over { .. }), "the round ends when everyone is out");
        assert!(game.clock < ROUND_SECONDS);
        // Some rocks land a little to the side and miss.
        assert_eq!(score > 0, dodged > 0);
    }

    #[test]
    fn dodging_in_time_survives_the_round_and_a_run_scores_more_each_time() {
        let mut crowd = Crowd::new(&[(700.0, Some(0.2))]);
        let mut game = crowd.start(7);
        crowd.play(&mut game, ROUND_SECONDS + 1.0);
        let (score, dodged, hits, lives) = game.standings()[0];
        assert_eq!((hits, lives), (0, LIVES));
        assert!(dodged >= 30, "{dodged} dodged");
        // 10, 12, 14 ... up to 30 a dodge.
        let expected: u32 = (0..dodged).map(|n| (POINTS + STREAK_POINTS * n).min(MOST_POINTS)).sum();
        assert_eq!(score, expected);
        assert!(matches!(game.shell.phase, Phase::Over { .. }));
    }

    #[test]
    fn bars_start_after_the_first_seconds_and_come_from_both_sides() {
        let mut crowd = Crowd::new(&[(700.0, Some(0.2))]);
        let mut game = crowd.start(7);
        let (mut first_bar, mut sides) = (None, [false; 2]);
        while game.shell.playing() && game.clock < 40.0 {
            crowd.play(&mut game, 0.1);
            for o in game.obstacles().iter().filter(|o| o.kind == Kind::Bar) {
                first_bar.get_or_insert(game.clock);
                sides[o.from_left as usize] = true;
            }
        }
        assert!(first_bar.is_some_and(|t| t >= BARS_AFTER), "{first_bar:?}");
        assert_eq!(sides, [true, true]);
    }

    #[test]
    fn obstacles_come_faster_as_the_round_goes_on() {
        let mut crowd = Crowd::new(&[(700.0, Some(0.2))]);
        let mut game = crowd.start(7);
        // Counts the obstacles that appear in the next `seconds`.
        let mut launched = |game: &mut Dodge, seconds: f32| {
            let mut seen = 0;
            for _ in 0..(seconds / DT) as usize {
                let warned: Vec<f32> = game.obstacles().iter().map(|o| o.warning).collect();
                crowd.play(game, DT);
                // A new one starts with a full warning; the others count down.
                seen += game.obstacles().iter().filter(|o| o.warning >= BAR_WARNING.min(ROCK_WARNING) - DT && !warned.contains(&o.warning)).count();
            }
            seen
        };
        let early = launched(&mut game, 15.0);
        launched(&mut game, 30.0);
        let late = launched(&mut game, 14.0);
        assert!(late > early, "{early} in the first 15 s, {late} in the last");
    }

    #[test]
    fn everyone_gets_their_own_obstacles_and_the_best_dodger_wins() {
        let game = round_with(&[1150.0, 300.0, 700.0]);
        // Numbered from the left, whatever order they came into view in.
        let order: Vec<_> = game.players.iter().map(|p| p.x.round()).collect();
        assert_eq!(order, [300.0, 700.0, 1150.0]);

        // A quick player, one who never moves, and a slow one.
        let mut crowd = Crowd::new(&[(200.0, Some(0.15)), (720.0, None), (1240.0, Some(1.0))]);
        let mut game = crowd.start(7);
        crowd.play(&mut game, ROUND_SECONDS + 1.0);
        let s = game.standings();
        assert!(s[0].0 > s[2].0 && s[2].0 > s[1].0, "{s:?}");
        assert_eq!(s[1].3, 0, "player 2 never moved and is out");
        assert!(s[0].1 > 15 && s[2].1 > 5, "{s:?}");
        assert!(s[0].2 < s[2].2, "{s:?}");
    }

    #[test]
    fn nobody_joins_once_the_round_is_under_way() {
        let mut game = round_with(&[700.0]);
        let bodies = vec![standing_body(1, 700.0, 350.0, SIZE, 0.0), standing_body(2, 1200.0, 350.0, SIZE, 0.0)];
        game.update(&frame(bodies, false), W, H, &mut Out::default());
        assert_eq!(game.players.len(), 1);
    }


    /// For someone who never moves, at a level: the hits it takes to put
    /// them out, and how far into the round that is.
    fn stood_still(level: Level) -> (u32, f32) {
        let mut game = Dodge::new(false, 7);
        let at = |confirm| Input { level, confirm, dt: DT, bodies: vec![standing_body(1, 700.0, 350.0, SIZE, 0.0)], ..Default::default() };
        game.update(&at(true), W, H, &mut Out::default());
        for _ in 0..(70.0 / DT) as usize {
            if !game.shell.playing() {
                break;
            }
            game.update(&at(false), W, H, &mut Out::default());
        }
        (game.standings()[0].2, game.clock)
    }

    #[test]
    fn kids_has_more_lives_and_a_slower_round_and_advanced_a_faster_one() {
        let (kids, normal, advanced) = (stood_still(Level::Kids), stood_still(Level::Normal), stood_still(Level::Advanced));
        assert_eq!((kids.0, normal.0, advanced.0), (5, LIVES, LIVES));
        assert!(kids.1 > normal.1 * 1.5 && advanced.1 < normal.1, "{kids:?} {normal:?} {advanced:?}");
        // Longer warnings on Kids, and no bar until well into the round.
        let (k, a) = (tuning(Level::Kids), tuning(Level::Advanced));
        assert!(k.rock_warning > ROCK_WARNING && k.bar_warning > BAR_WARNING && k.bars_after > 2.0 * BARS_AFTER);
        assert!(a.rock_warning < ROCK_WARNING && a.bar_warning < BAR_WARNING && a.bars_after < BARS_AFTER);
    }
}

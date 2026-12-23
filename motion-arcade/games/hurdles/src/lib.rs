//! Hurdles: everyone in view runs a lane of hurdles and jumps each one.
//!
//! The host tracks every body the camera can see, and everyone in view
//! plays, up to four. The track runs away from you to the horizon, with a
//! lane for each player side by side and a runner in each, seen from behind,
//! whose head is the player's own face. The runners run by themselves; the
//! hurdles come towards them out of the distance, the same in every lane,
//! and each player jumps on the spot to send their runner over each one. A hurdle cleared scores, more for each
//! one in a row; a hurdle hit is knocked over and scores nothing. A round is
//! 20 hurdles, which come quicker and closer together as it goes, and
//! clearing every one earns a bonus.
//!
//! A jump is read from the shoulders (see `arcade_sdk::jump`), so the camera
//! need not see anyone's feet.

use arcade_sdk::jump::Jumper;
use arcade_sdk::party::{self, Roster, Seat, Spot};
use arcade_sdk::ui::{self, AMBER, Front, GREEN, MUTED, PANEL, PAPER, Phase, Shell, Standing};
use arcade_sdk::{Game, Input, Level, Out, Pointer, Rng, Sfx, Shapes, Wave, note, rgb};

pub const HURDLES: usize = 20;
/// A hurdle cleared scores this, and this much more for each one cleared
/// before it in a row, up to `MOST_POINTS`.
pub const POINTS: u32 = 10;
pub const STREAK_POINTS: u32 = 2;
pub const MOST_POINTS: u32 = 20;
/// For clearing every hurdle.
pub const CLEAN_BONUS: u32 = 50;
/// How long a hurdle takes to come down the lane to the runner, and the
/// time between one hurdle and the next, at the start and at the end.
pub const APPROACH: (f32, f32) = (2.2, 1.5);
pub const GAP: (f32, f32) = (2.3, 1.2);
/// How much shorter or longer than that a gap may be, as a share of it.
pub const VARY: f32 = 0.25;
/// No two hurdles come closer together than this, so there is always time
/// to land and jump again.
pub const LEAST_GAP: f32 = 0.75;
/// How far the shoulders must rise to count as in the air, in shoulder widths.
pub const TAKE_OFF: f32 = 0.22;
/// Being in the air this long before or after a hurdle passes still counts.
pub const GRACE: f32 = 0.15;
/// The count before the run, and the time before the first hurdle arrives.
const COUNTDOWN: f32 = 3.0;
const LEAD_IN: f32 = 2.5;
/// How long the run goes on after the last hurdle, to the finish line.
const RUN_OUT: f32 = 1.4;
/// The camera shows a jump a little after it happens, so a hurdle is judged
/// that much later. No more than this is allowed for.
const MOST_DELAY: f32 = 0.2;
/// Someone out of view for this long is not judged.
const AWAY: f32 = 1.0;
const RED: u32 = 0xFF4D5E;
const TRACK: u32 = 0xB5523B;
const TRACK_DARK: u32 = 0xA5482F;

/// The numbers that differ between the difficulty levels. Pairs are the
/// value at the start and at the end of the run.
pub struct Tuning {
    pub hurdles: usize,
    pub approach: (f32, f32),
    pub gap: (f32, f32),
    pub vary: f32,
    pub take_off: f32,
    pub grace: f32,
}

pub fn tuning(level: Level) -> Tuning {
    level.pick(
        Tuning { hurdles: 12, approach: (3.0, 2.4), gap: (3.0, 2.2), vary: 0.1, take_off: 0.15, grace: 0.25 },
        Tuning { hurdles: HURDLES, approach: APPROACH, gap: GAP, vary: VARY, take_off: TAKE_OFF, grace: GRACE },
        Tuning { hurdles: 28, approach: (1.6, 1.0), gap: (1.7, 0.8), vary: 0.3, take_off: 0.3, grace: 0.1 },
    )
}

fn lerp(range: (f32, f32), k: f32) -> f32 {
    range.0 + (range.1 - range.0) * k.clamp(0.0, 1.0)
}

/// What the game keeps for each player.
#[derive(Default)]
pub struct Runner {
    jumper: Jumper,
    head: Option<Spot>,
    pub score: u32,
    pub cleared: u32,
    pub hits: u32,
    streak: u32,
    pub best_streak: u32,
    /// Whether they earned the bonus for clearing every hurdle.
    pub clean: bool,
    /// When they were last in the air, in seconds into the run.
    air_at: f32,
    /// How each hurdle went for them, once it is judged: cleared or hit.
    /// `None` for one that passed while they were out of view.
    went: Vec<Option<bool>>,
    /// 1 just after hitting a hurdle, or clearing one, fading to 0.
    stumble: f32,
    cheer: f32,
    /// The points for the hurdle just cleared, shown by the runner.
    last_points: u32,
}

pub struct Hurdles {
    level: Level,
    shell: Shell,
    rng: Rng,
    /// Seconds left of the count, then seconds into the run.
    countdown: f32,
    clock: f32,
    players: Roster<Runner>,
    /// When each hurdle reaches the runners, in seconds into the run, and
    /// how far down the track that is: 1.0 is the length of a lane.
    times: Vec<f32>,
    places: Vec<f32>,
    /// How far the runners have run, in lane lengths.
    run: f32,
    /// How many hurdles have reached the runners, and how many are judged.
    passed: usize,
    judged: usize,
    /// When each hurdle really passed, for judging.
    passed_at: Vec<f32>,
}

impl Hurdles {
    /// With `saved` false, scores are not read from or written to disk.
    pub fn new(saved: bool, seed: u64) -> Self {
        let mut game = Self {
            level: Level::Normal,
            shell: Shell::new("hurdles", saved),
            rng: Rng::new(seed),
            countdown: COUNTDOWN,
            clock: 0.0,
            players: Roster::new(),
            times: Vec::new(),
            places: Vec::new(),
            run: 0.0,
            passed: 0,
            judged: 0,
            passed_at: Vec::new(),
        };
        game.lay_course();
        game
    }

    /// How fast the runners are going `seconds` into the run, in lane
    /// lengths a second: quicker as the run goes on.
    fn speed(&self, seconds: f32) -> f32 {
        let t = tuning(self.level);
        let last = self.times.last().copied().unwrap_or(1.0).max(1.0);
        1.0 / lerp(t.approach, seconds / last)
    }

    /// Sets out the round's hurdles: when each one reaches the runners, and
    /// so where on the track it stands.
    fn lay_course(&mut self) {
        let t = tuning(self.level);
        self.times.clear();
        let mut at = LEAD_IN;
        for i in 0..t.hurdles {
            self.times.push(at);
            let k = i as f32 / (t.hurdles.max(2) - 1) as f32;
            at += (lerp(t.gap, k) * self.rng.range(1.0 - t.vary, 1.0 + t.vary)).max(LEAST_GAP);
        }
        // Where the runners will be at each of those moments, running at
        // their changing speed.
        self.places.clear();
        let (mut run, mut clock) = (0.0f32, 0.0f32);
        const STEP: f32 = 1.0 / 240.0;
        for &time in &self.times.clone() {
            while clock < time {
                run += self.speed(clock) * STEP;
                clock += STEP;
            }
            self.places.push(run);
        }
    }

    fn begin(&mut self) {
        (self.countdown, self.clock, self.run, self.passed, self.judged) = (COUNTDOWN, 0.0, 0.0, 0, 0);
        self.players.clear();
        self.passed_at.clear();
        self.lay_course();
    }

    /// For the test bot: the centre of the button that starts a round, if one is showing.
    pub fn button(&self) -> Option<(f32, f32)> {
        self.shell.button()
    }

    pub fn playing(&self) -> bool {
        self.shell.playing()
    }

    /// For the test bot: seconds into the run, once the count is over.
    pub fn clock(&self) -> f32 {
        self.clock
    }

    /// For the test bot: how many hurdles have reached the runners.
    pub fn passed(&self) -> usize {
        self.passed
    }

    /// How many hurdles the round has.
    pub fn hurdles(&self) -> usize {
        self.times.len()
    }

    /// For the test bot: how long until the next hurdle reaches the
    /// runners. `None` during the count and after the last hurdle.
    pub fn next_hurdle(&self) -> Option<f32> {
        let place = *self.places.get(self.passed)?;
        (self.countdown <= 0.0).then_some((place - self.run) / self.speed(self.clock))
    }

    /// For the test bot: each player's (score, cleared, hit, best run), by number.
    pub fn standings(&self) -> Vec<(u32, u32, u32, u32)> {
        self.players.seats.iter().map(|s| (s.data.score, s.data.cleared, s.data.hits, s.data.best_streak)).collect()
    }

    fn update_round(&mut self, input: &Input, w: f32, _h: f32, out: &mut Out) {
        let dt = input.dt.min(0.05);
        let t = tuning(self.level);
        let people: Vec<(u32, f32, f32)> = input.bodies.iter().filter_map(|b| b.center().map(|c| (b.id, c.0, c.1))).collect();
        let seen: Vec<usize> = (0..input.bodies.len()).filter(|&i| input.bodies[i].center().is_some()).collect();
        // Newcomers join before the run starts, not in the middle of it.
        let sitting = self.players.seat(&people, self.countdown > 0.0, dt, w, || Runner { air_at: -10.0, ..Default::default() });
        for (seat, person) in self.players.seats.iter_mut().zip(&sitting) {
            let body = person.map(|i| &input.bodies[seen[i]]);
            let runner = &mut seat.data;
            runner.jumper.update(body, dt, t.take_off);
            runner.head = body.and_then(party::head_of);
            runner.stumble = (runner.stumble - dt * 1.6).max(0.0);
            runner.cheer = (runner.cheer - dt * 1.4).max(0.0);
        }
        if self.countdown > 0.0 {
            let before = self.countdown;
            self.countdown -= dt;
            if self.countdown.ceil() < before.ceil() && self.countdown > 0.0 {
                out.play(ui::sfx_tick());
            }
            if self.countdown <= 0.0 {
                self.players.number_from_left();
                out.play(Sfx::new(Wave::Square, 990.0, 990.0, 0.25, 0.2));
            }
            return;
        }
        self.clock += dt;
        self.run += self.speed(self.clock) * dt;
        for seat in &mut self.players.seats {
            if seat.data.jumper.airborne {
                seat.data.air_at = self.clock;
            }
        }
        while self.places.get(self.passed).is_some_and(|&place| self.run >= place) {
            self.passed += 1;
            self.passed_at.push(self.clock);
        }

        // Judge each hurdle once the camera has had time to show the jump.
        let wait = t.grace + (input.latency_ms / 1000.0).clamp(0.0, MOST_DELAY);
        while self.judged < self.passed && self.clock >= self.passed_at[self.judged] + wait {
            let at = self.passed_at[self.judged];
            self.judged += 1;
            for (lane, seat) in self.players.seats.iter_mut().enumerate() {
                let runner = &mut seat.data;
                let pan = (lane as f32 + 0.5) / 4.0 * w;
                if seat.unseen > AWAY {
                    runner.went.push(None);
                    continue;
                }
                let over = runner.air_at >= at - t.grace;
                runner.went.push(Some(over));
                if over {
                    let points = (POINTS + STREAK_POINTS * runner.streak).min(MOST_POINTS);
                    runner.score += points;
                    (runner.cleared, runner.streak, runner.cheer, runner.last_points) = (runner.cleared + 1, runner.streak + 1, 1.0, points);
                    runner.best_streak = runner.best_streak.max(runner.streak);
                    let step = runner.streak.min(10) as f32;
                    out.play_at(Sfx::new(Wave::Triangle, note(3.0 + step), note(3.0 + step), 0.12, 0.22), pan, w);
                } else {
                    (runner.hits, runner.streak, runner.stumble) = (runner.hits + 1, 0, 1.0);
                    out.play_at(Sfx::new(Wave::Noise, 500.0, 120.0, 0.25, 0.3), pan, w);
                    out.play_at(Sfx::new(Wave::Square, 200.0, 80.0, 0.2, 0.22), pan, w);
                }
            }
        }

        let last = self.times.last().copied().unwrap_or(0.0);
        if self.judged == self.times.len() && self.clock >= last + RUN_OUT {
            for seat in &mut self.players.seats {
                let runner = &mut seat.data;
                if runner.cleared as usize == self.times.len() {
                    runner.clean = true;
                    runner.score += CLEAN_BONUS;
                }
            }
            if self.players.len() >= 2 {
                self.shell.finish_versus(out);
            } else {
                let score = self.players.seats.first().map_or(0, |seat| seat.data.score);
                self.shell.finish(score, out);
            }
        }
    }
}

/// One line about a player's run, for the results.
fn summary(seat: &Seat<Runner>, hurdles: usize) -> String {
    let p = &seat.data;
    let clean = if p.clean { format!("   CLEAN RUN +{CLEAN_BONUS}") } else { String::new() };
    format!("{} OF {hurdles} CLEARED   BEST RUN {}{clean}", p.cleared, p.best_streak)
}

impl Game for Hurdles {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        if self.level != input.level && !self.shell.playing() {
            // The course is as long as the level says.
            self.level = input.level;
            self.lay_course();
        }
        if self.shell.menus(input, w, h, out) {
            self.level = input.level;
            self.begin();
        }
        if self.shell.playing() {
            self.update_round(input, w, h, out);
        } else {
            // On the menus the players' pictures follow their heads.
            let people: Vec<(u32, f32, f32)> = input.bodies.iter().filter_map(|b| b.center().map(|c| (b.id, c.0, c.1))).collect();
            let seen: Vec<usize> = (0..input.bodies.len()).filter(|&i| input.bodies[i].center().is_some()).collect();
            let sitting = self.players.seat(&people, false, input.dt, w, Runner::default);
            for (seat, person) in self.players.seats.iter_mut().zip(&sitting) {
                seat.data.head = person.and_then(|i| party::head_of(&input.bodies[seen[i]]));
            }
        }
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, u) = (g.w, g.unit());
        match self.shell.phase {
            Phase::Ready => {
                let t = tuning(input.level);
                let rules = format!("{} HURDLES   EVERY ONE IN A ROW SCORES MORE   CLEAR THEM ALL FOR +{CLEAN_BONUS}", t.hurdles);
                let front = Front { title: "HURDLES", tagline: "JUMP ON THE SPOT TO SEND YOUR RUNNER OVER EACH HURDLE.", rules: &rules };
                self.shell.draw_ready(g, input, &front);
                cover(g, w / 2.0, 150.0 * u, u * 1.25);
                let people = match input.bodies.len() {
                    0 => ("NOBODY IN VIEW YET. STAND BACK SO THE CAMERA SEES YOUR HEAD AND SHOULDERS.".to_string(), AMBER),
                    1 => ("1 PERSON IN VIEW. EVERYONE IN VIEW GETS A LANE, UP TO 4.".to_string(), GREEN),
                    n => (format!("{n} PEOPLE IN VIEW. EVERYONE IN VIEW GETS A LANE, UP TO 4."), GREEN),
                };
                g.text_centered(w / 2.0, 552.0 * u, 2.4 * u, &people.0, rgb(people.1, 1.0));
            }
            Phase::Playing => self.render_round(g, input),
            Phase::Over { .. } => {
                if self.players.len() >= 2 {
                    let standings: Vec<Standing> = self
                        .players
                        .seats
                        .iter()
                        .map(|seat| Standing {
                            label: seat.label(),
                            color: seat.color(),
                            score: seat.data.score,
                            detail: summary(seat, self.times.len()),
                            portrait: Some(seat.data.head),
                        })
                        .collect();
                    self.shell.draw_standings(g, input, "HURDLES   RACE OVER", &standings);
                    return;
                }
                let player = self.players.seats.first().map(|seat| &seat.data);
                let stats = [
                    ("CLEARED", format!("{} OF {}", player.map_or(0, |p| p.cleared), self.times.len()), PAPER),
                    ("BEST RUN", player.map_or(0, |p| p.best_streak).to_string(), AMBER),
                    ("CLEAN RUN", if player.is_some_and(|p| p.clean) { format!("+{CLEAN_BONUS}") } else { "NO".to_string() }, if player.is_some_and(|p| p.clean) { GREEN } else { PAPER }),
                ];
                self.shell.draw_over(g, input, "HURDLES   RACE OVER", player.map_or(0, |p| p.score), stats);
            }
        }
    }

    fn camera_brightness(&self) -> f32 {
        if self.shell.playing() { 0.5 } else { 0.3 }
    }

    fn pointer(&self) -> Pointer {
        Pointer::Palm
    }

    fn in_play(&self) -> bool {
        self.shell.playing()
    }

    fn open_palm_pauses(&self) -> bool {
        // Hands go everywhere while jumping.
        false
    }

    fn wants_bodies(&self) -> bool {
        true
    }
}

/// The view down the track: the hurdles come from the horizon towards the
/// runners, who are seen from behind, side by side, one lane each.
struct View {
    /// The middle of the track, the height of the horizon, and the height of
    /// the line the runners' feet are on, in pixels.
    cx: f32,
    horizon: f32,
    near: f32,
    /// How wide a lane is at the runners' feet.
    lane_w: f32,
    lanes: usize,
}

/// How quickly things shrink with distance: something one hurdle's approach
/// ahead looks a quarter of the size it does at the runners' feet.
const DEPTH: f32 = 3.0;
/// How far ahead a hurdle can be seen, so the next two or three are in view.
const SIGHT: f32 = 3.2;

impl View {
    fn new(w: f32, h: f32, lanes: usize) -> Self {
        let u = h / 900.0;
        let lanes = lanes.max(1);
        let lane_w = (0.92 * w / lanes as f32).min(if lanes == 1 { 400.0 } else { 330.0 } * u);
        Self { cx: w / 2.0, horizon: 0.3 * h, near: 0.8 * h, lane_w, lanes }
    }

    /// How big something `ahead` lane lengths in front of the runners looks,
    /// against the same thing at their feet. Things just behind them look
    /// bigger, and soon slide off the bottom of the screen.
    fn scale(&self, ahead: f32) -> f32 {
        1.0 / (1.0 + DEPTH * ahead).max(0.35)
    }

    /// How far ahead the ground at screen height `y` is.
    fn ahead_at(&self, y: f32) -> f32 {
        let scale = ((y - self.horizon) / (self.near - self.horizon)).max(0.001);
        (1.0 / scale - 1.0) / DEPTH
    }

    /// Where on screen the ground is, `across` lane widths from the middle
    /// of the track and `ahead` lane lengths in front of the runners.
    fn ground(&self, across: f32, ahead: f32) -> (f32, f32) {
        let scale = self.scale(ahead);
        (self.cx + across * self.lane_w * scale, self.horizon + (self.near - self.horizon) * scale)
    }

    /// How far across the middle of a lane is.
    fn lane(&self, lane: usize) -> f32 {
        lane as f32 - (self.lanes as f32 - 1.0) / 2.0
    }
}

/// The track, in bands that slide towards the runners as they run, with a
/// white line between the lanes.
fn draw_track(g: &mut Shapes, view: &View, run: f32) {
    let (h, u) = (g.h, g.unit());
    let half = view.lanes as f32 / 2.0;
    let step = 6.0 * u;
    let mut y = view.horizon + step;
    while y < h {
        let ahead = view.ahead_at(y + step / 2.0);
        let band = ((ahead + run) / 0.1).floor() as i64;
        let half_w = half * view.lane_w * view.scale(ahead);
        g.rect(view.cx - half_w, y, 2.0 * half_w, step + 1.0, rgb(if band.rem_euclid(2) == 0 { TRACK } else { TRACK_DARK }, 0.95));
        y += step;
    }
    let (far, near) = (view.ahead_at(view.horizon + step), view.ahead_at(h));
    for line in 0..=view.lanes {
        let across = line as f32 - half;
        let (a, b) = (view.ground(across, far), view.ground(across, near));
        g.line(a.0, a.1, b.0, b.1, 4.0 * u, rgb(PAPER, 0.85));
    }
}

/// A hurdle seen from the front, standing on the ground at (`x`, `ground`),
/// `wide` across. One that was hit lies flat.
fn draw_hurdle(g: &mut Shapes, x: f32, ground: f32, wide: f32, knocked: bool) {
    let tall = wide * HURDLE_HEIGHT;
    let bar = tall * 0.3;
    let post = wide * 0.05;
    let top = if knocked { ground - bar * 0.7 } else { ground - tall };
    if !knocked {
        for side in [-1.0, 1.0] {
            g.rect(x + side * (wide / 2.0 - post) - post / 2.0, top, post, tall, rgb(0x2B2F38, 1.0));
            g.rect(x + side * (wide / 2.0 - post) - post * 1.5, ground - post * 0.6, post * 3.0, post * 0.6, rgb(0x2B2F38, 1.0));
        }
    }
    let height = if knocked { bar * 0.7 } else { bar };
    g.rrect(x - wide / 2.0, top, wide, height, height * 0.2, rgb(if knocked { 0xC9C4B8 } else { 0xF5F2EA }, 1.0));
    for stripe in 0..5 {
        let left = x - wide / 2.0 + wide * (0.08 + 0.19 * stripe as f32);
        g.rect(left, top, wide * 0.08, height, rgb(RED, if knocked { 0.7 } else { 1.0 }));
    }
}

/// How tall a hurdle is, as a share of its width.
const HURDLE_HEIGHT: f32 = 0.42;

/// A runner seen from behind: a figure in `color` with its feet at (`x`,
/// `feet`), `tall` from feet to shoulders, and a big head that is the
/// player's own face. `stride` turns the legs and arms, `tucked` (0 to 1)
/// lifts both feet for a jump, and `lean` tips it over for a stumble.
#[allow(clippy::too_many_arguments)]
fn draw_runner(g: &mut Shapes, x: f32, feet: f32, tall: f32, color: u32, face: Option<Spot>, stride: f32, tucked: f32, lean: f32) {
    let ink = rgb(color, 1.0);
    let dark = rgb(0x14171D, 0.35);
    let limb = tall * 0.13;
    let tip = lean * 0.3 * tall;
    let (hips, shoulders) = (feet - 0.5 * tall, feet - tall + lean * 0.12 * tall);
    let swing = stride.sin();
    for (side, forward) in [(-1.0f32, swing.max(0.0)), (1.0, (-swing).max(0.0))] {
        // A leg: the foot comes up behind on its stride, and both come up in a jump.
        let lift = forward * (1.0 - tucked) + 0.8 * tucked;
        let hip = (x + side * 0.13 * tall, hips);
        let foot = (x + side * (0.14 + 0.12 * tucked) * tall, feet - lift * 0.3 * tall);
        let knee = ((hip.0 + foot.0) / 2.0 + side * (0.04 + 0.14 * lift) * tall, (hip.1 + foot.1) / 2.0 - lift * 0.05 * tall);
        g.line(hip.0, hip.1, knee.0, knee.1, limb, ink);
        g.line(knee.0, knee.1, foot.0, foot.1, limb, ink);
        g.ellipse(foot.0, foot.1, limb * 0.7, limb * (0.45 + 0.4 * lift), 0.0, ink);
        // The arm on the other side comes up with it; both go up in a jump.
        let up = (1.0 - forward) * (1.0 - tucked) * swing.abs() + tucked;
        let shoulder = (x + tip + side * 0.24 * tall, shoulders + 0.07 * tall);
        let elbow = (shoulder.0 + side * (0.1 + 0.08 * tucked) * tall, shoulder.1 + (0.2 - 0.14 * up) * tall);
        let hand = (elbow.0 + side * 0.03 * tall, elbow.1 + (0.14 - 0.4 * up) * tall);
        g.line(shoulder.0, shoulder.1, elbow.0, elbow.1, limb * 0.85, ink);
        g.line(elbow.0, elbow.1, hand.0, hand.1, limb * 0.85, ink);
        g.circle(hand.0, hand.1, limb * 0.55, ink);
    }
    // The back, with shorts, so it reads as someone running away from you.
    g.rrect(x + tip / 2.0 - 0.25 * tall, shoulders, 0.5 * tall, hips - shoulders + 0.06 * tall, 0.12 * tall, ink);
    g.rrect(x + tip / 4.0 - 0.25 * tall, hips - 0.1 * tall, 0.5 * tall, 0.16 * tall, 0.06 * tall, dark);
    let r = tall * 0.5;
    party::portrait(g, x + tip, shoulders - r * 0.8, r, color, face);
}

impl Hurdles {
    fn render_round(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());
        let t = tuning(self.level);

        // The players in the camera picture, tagged so each knows their lane.
        for seat in &self.players.seats {
            if let Some(head) = seat.data.head.filter(|_| seat.in_view()) {
                let color = if seat.data.jumper.airborne { GREEN } else { seat.color() };
                party::head_tag(g, head, &seat.tag(), color, 1.0);
            }
        }

        // The track, a lane for each player, the first player's on the left.
        let view = View::new(w, h, self.players.len());
        draw_track(g, &view, self.run);
        // The finish line, after the last hurdle.
        if let Some(&last) = self.places.last() {
            let ahead = last + self.speed(self.clock) * RUN_OUT * 0.8 - self.run;
            if ahead < SIGHT && ahead > -0.1 {
                let scale = view.scale(ahead);
                let squares = view.lanes * 8;
                let (left, y) = view.ground(-(view.lanes as f32) / 2.0, ahead);
                let size = view.lane_w * scale / 8.0;
                for square in 0..squares * 2 {
                    let (column, row) = (square % squares, square / squares);
                    let color = if (column + row) % 2 == 0 { rgb(PAPER, 0.95) } else { rgb(0x14171D, 0.95) };
                    g.rect(left + column as f32 * size, y - (2 - row) as f32 * size * 0.5, size + 0.5, size * 0.5 + 0.5, color);
                }
            }
        }
        // Each lane's hurdles: the ones ahead behind the runner, far ones first.
        let hurdle = |g: &mut Shapes, lane: usize, i: usize| {
            let ahead = self.places[i] - self.run;
            let knocked = self.players.seats.get(lane).is_some_and(|seat| seat.data.went.get(i) == Some(&Some(false)));
            let (x, ground) = view.ground(view.lane(lane), ahead);
            draw_hurdle(g, x, ground, 0.78 * view.lane_w * view.scale(ahead), knocked);
        };
        let seen = |i: &usize| self.places[*i] - self.run < SIGHT && self.places[*i] - self.run > -0.12;
        for lane in 0..view.lanes {
            for i in (0..self.places.len()).rev().filter(seen).filter(|&i| self.places[i] >= self.run) {
                hurdle(g, lane, i);
            }
        }
        let tall = 0.78 * view.lane_w * HURDLE_HEIGHT;
        let figure = 0.36 * view.lane_w;
        for (lane, seat) in self.players.seats.iter().enumerate() {
            let runner = &seat.data;
            let (x, ground) = view.ground(view.lane(lane), 0.0);
            // The runner is as high as the hurdle once the player has risen
            // enough to count as in the air.
            let lift = ((runner.jumper.lift - 0.04).max(0.0) / (t.take_off - 0.04).max(0.01)).min(1.3);
            let rise = lift * tall * 1.05;
            let stride = if self.countdown > 0.0 { 0.6 } else { self.run * 26.0 };
            let ink = if runner.stumble > 0.0 && (runner.stumble * 12.0) as i32 % 2 == 0 { RED } else { seat.color() };
            g.ellipse(x, ground + 4.0 * u, figure * 0.42 * (1.0 - 0.35 * lift.min(1.0)), 9.0 * u, 0.0, rgb(0x000000, 0.4));
            draw_runner(g, x, ground - rise, figure, ink, runner.head.filter(|_| seat.in_view()), stride, lift.min(1.0), runner.stumble.min(1.0));
            // What the last hurdle did, over the runner's head.
            let over = ground - rise - figure * 2.0 - 40.0 * u;
            if runner.cheer > 0.0 {
                g.text_centered(x, over, 4.0 * u, &format!("+{}", runner.last_points), rgb(GREEN, runner.cheer.min(0.5) * 2.0));
            } else if runner.stumble > 0.0 {
                g.text_centered(x, over, 4.0 * u, "HIT", rgb(RED, runner.stumble.min(0.5) * 2.0));
            }
        }
        // The hurdles the runners have passed, in front of them.
        for lane in 0..view.lanes {
            for i in (0..self.places.len()).filter(seen).filter(|&i| self.places[i] < self.run) {
                hurdle(g, lane, i);
            }
        }
        // Each player's tag and score, at the foot of their lane.
        for (lane, seat) in self.players.seats.iter().enumerate() {
            let (x, ground) = view.ground(view.lane(lane), 0.0);
            let (chip_w, chip_h) = (230.0 * u, 56.0 * u);
            let top = ground + 34.0 * u;
            g.rrect(x - chip_w / 2.0, top, chip_w, chip_h, 16.0 * u, rgb(PANEL, 0.88));
            g.rect(x - chip_w / 2.0 + 14.0 * u, top + 12.0 * u, 6.0 * u, chip_h - 24.0 * u, rgb(seat.color(), 1.0));
            g.text(x - chip_w / 2.0 + 32.0 * u, top + 19.0 * u, 2.6 * u, &seat.tag(), rgb(seat.color(), 1.0));
            g.text_right(x + chip_w / 2.0 - 18.0 * u, top + 10.0 * u, 5.0 * u, &seat.data.score.to_string(), rgb(PAPER, 1.0));
            if seat.unseen > AWAY {
                g.text_centered(x, top - 26.0 * u, 2.4 * u, "OUT OF VIEW", rgb(AMBER, 1.0));
            }
        }

        // How far through the run it is, top centre.
        let (bar_w, bar_h) = (500.0 * u, 14.0 * u);
        let bar_x = w / 2.0 - bar_w / 2.0;
        g.rrect(bar_x - 20.0 * u, 34.0 * u, bar_w + 40.0 * u, 78.0 * u, 20.0 * u, rgb(PANEL, 0.7));
        g.rrect(bar_x, 52.0 * u, bar_w, bar_h, bar_h / 2.0, rgb(0xFFFFFF, 0.1));
        let done = self.passed as f32 / self.times.len().max(1) as f32;
        g.rrect(bar_x, 52.0 * u, (bar_w * done).max(bar_h), bar_h, bar_h / 2.0, rgb(ui::CYAN, 1.0));
        let text = if self.passed >= self.times.len() { "TO THE FINISH".to_string() } else { format!("HURDLE {} OF {}", self.passed + 1, self.times.len()) };
        g.text_centered(w / 2.0, 80.0 * u, 3.0 * u, &text, rgb(PAPER, 1.0));
        if self.players.len() == 1 {
            let best = self.shell.scores.best().map_or("NO BEST YET".to_string(), |b| format!("BEST {b}"));
            g.text(48.0 * u, 60.0 * u, 2.4 * u, &best, rgb(MUTED, 1.0));
        }

        if self.countdown > 0.0 {
            g.circle(w / 2.0, 220.0 * u, 96.0 * u, rgb(PANEL, 0.88));
            g.text_centered(w / 2.0, 220.0 * u - 56.0 * u, 16.0 * u, &format!("{}", self.countdown.ceil() as u32), rgb(PAPER, 1.0));
        }
        let hint = if input.bodies.is_empty() {
            Some(("STAND BACK SO THE CAMERA SEES YOUR HEAD AND SHOULDERS", AMBER))
        } else if self.countdown > 0.0 || self.clock < 4.0 {
            Some(("JUMP ON THE SPOT AS EACH HURDLE REACHES YOUR RUNNER", MUTED))
        } else {
            None
        };
        if let Some((text, color)) = hint {
            let width = Shapes::text_width(2.8 * u, text) + 40.0 * u;
            g.rrect(w / 2.0 - width / 2.0, 128.0 * u, width, 44.0 * u, 14.0 * u, rgb(PANEL, 0.8));
            g.text_centered(w / 2.0, 140.0 * u, 2.8 * u, text, rgb(color, 1.0));
        }
        ui::tracking_chip(g, input);
        ui::chip(g, true, "ESC = PAUSE", None);
    }
}

/// The picture on this game's library card: the track running away to the
/// horizon, a hurdle coming, and a runner in the air over another.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    let (horizon, near) = (cy - 60.0 * u, cy + 50.0 * u);
    let half_at = |y: f32| 14.0 * u + (y - horizon) / (near - horizon) * 150.0 * u;
    let mut y = horizon;
    while y < near {
        let band = ((1.0 / ((y - horizon) / (near - horizon)).max(0.06)) * 1.6) as i32;
        g.rect(cx - half_at(y), y, 2.0 * half_at(y), 4.0 * u + 0.5, rgb(if band % 2 == 0 { TRACK } else { TRACK_DARK }, 1.0));
        y += 4.0 * u;
    }
    for side in [-1.0, 1.0] {
        g.line(cx + side * half_at(horizon), horizon, cx + side * half_at(near), near, 3.0 * u, rgb(PAPER, 0.85));
    }
    draw_hurdle(g, cx, horizon + 26.0 * u, 62.0 * u, false);
    draw_hurdle(g, cx, near - 6.0 * u, 150.0 * u, false);
    draw_runner(g, cx, near - 62.0 * u, 34.0 * u, party::COLORS[0], None, 0.9, 1.0, 0.0);
}

arcade_sdk::export_game!(hurdles, Hurdles, cover);

#[cfg(test)]
mod tests {
    use super::*;
    use arcade_sdk::jump::{arc, stand_in};

    const W: f32 = 1440.0;
    const H: f32 = 900.0;
    const DT: f32 = 1.0 / 120.0;
    const SIZE: f32 = 150.0;
    const AIR: f32 = 0.42;
    const PEAK: f32 = 0.5 * 0.8 * SIZE;

    /// A stand-in player: jumps so as to be at the top of the jump `early`
    /// seconds before each hurdle arrives, skipping every hurdle whose
    /// number divides by `skips` (0 for none), or never jumps at all.
    struct Hopper {
        x: f32,
        jumps: bool,
        early: f32,
        skips: usize,
        into: Option<f32>,
    }

    impl Hopper {
        fn new(x: f32, jumps: bool, early: f32, skips: usize) -> Self {
            Self { x, jumps, early, skips, into: None }
        }

        fn step(&mut self, id: u32, game: &Hurdles) -> arcade_sdk::Body {
            if let Some(into) = self.into.as_mut() {
                *into += DT;
                if *into >= AIR {
                    self.into = None;
                }
            }
            let skip = self.skips > 0 && (game.passed + 1) % self.skips == 0;
            let until = game.next_hurdle();
            if self.into.is_none() && self.jumps && !skip && until.is_some_and(|until| until <= AIR / 2.0 + self.early && until > AIR / 2.0 + self.early - 0.1) {
                self.into = Some(0.0);
            }
            stand_in(id, self.x, 330.0, SIZE, self.into.map_or(0.0, |into| arc(into, AIR, PEAK)))
        }
    }

    /// Plays a round with stand-in players until it ends.
    fn play(level: Level, hoppers: &mut [Hopper], seed: u64) -> Hurdles {
        let mut game = Hurdles::new(false, seed);
        let bodies = |game: &Hurdles, hoppers: &mut [Hopper]| hoppers.iter_mut().enumerate().map(|(i, hopper)| hopper.step(i as u32 + 1, game)).collect::<Vec<_>>();
        let first = bodies(&game, hoppers);
        game.update(&Input { dt: DT, level, bodies: first, confirm: true, ..Default::default() }, W, H, &mut Out::default());
        for _ in 0..(120.0 / DT) as usize {
            if !game.playing() {
                break;
            }
            let now = bodies(&game, hoppers);
            game.update(&Input { dt: DT, level, bodies: now, ..Default::default() }, W, H, &mut Out::default());
        }
        assert!(matches!(game.shell.phase, Phase::Over { .. }), "the run never ended");
        game
    }

    #[test]
    fn a_round_is_twenty_hurdles_that_come_closer_together_but_never_too_close() {
        let game = Hurdles::new(false, 7);
        assert_eq!(game.hurdles(), HURDLES);
        let gaps: Vec<f32> = game.times.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert!(gaps.iter().all(|&gap| gap >= LEAST_GAP), "{gaps:?}");
        let (early, late) = (gaps[..6].iter().sum::<f32>() / 6.0, gaps[gaps.len() - 6..].iter().sum::<f32>() / 6.0);
        assert!(early > late * 1.3, "{early} then {late}");
        // Not evenly spaced: this is not a rope.
        assert!(gaps.iter().cloned().fold(f32::MIN, f32::max) > gaps.iter().cloned().fold(f32::MAX, f32::min) * 1.5);
        // And each stands where the runners will be when its time comes.
        assert!(game.places.windows(2).all(|pair| pair[1] > pair[0]));
        assert!((game.times[0] - LEAD_IN).abs() < 1e-6);
    }

    #[test]
    fn jumping_each_hurdle_clears_them_all_and_earns_the_bonus() {
        let game = play(Level::Normal, &mut [Hopper::new(700.0, true, 0.0, 0)], 7);
        let (score, cleared, hits, best) = game.standings()[0];
        assert_eq!((cleared, hits, best), (HURDLES as u32, 0, HURDLES as u32));
        // 10, 12, ... up to 20 a hurdle, and 50 for the clean run.
        let run: u32 = (0..HURDLES as u32).map(|n| (POINTS + STREAK_POINTS * n).min(MOST_POINTS)).sum();
        assert_eq!(score, run + CLEAN_BONUS);
        assert!(game.players.seats[0].data.clean);
    }

    #[test]
    fn never_jumping_hits_every_hurdle_and_scores_nothing() {
        let game = play(Level::Normal, &mut [Hopper::new(700.0, false, 0.0, 0)], 7);
        assert_eq!(game.standings(), [(0, 0, HURDLES as u32, 0)]);
        assert!(game.players.seats[0].data.went.iter().all(|&went| went == Some(false)));
    }

    #[test]
    fn a_hurdle_hit_ends_the_run_of_points_and_loses_the_bonus() {
        // Skips every fifth hurdle.
        let game = play(Level::Normal, &mut [Hopper::new(700.0, true, 0.0, 5)], 7);
        let (score, cleared, hits, best) = game.standings()[0];
        assert_eq!((cleared, hits, best), (16, 4, 4));
        // Four runs of four: 10 + 12 + 14 + 16 each.
        assert_eq!(score, 4 * 52);
        assert!(!game.players.seats[0].data.clean);
    }

    #[test]
    fn a_jump_that_is_over_before_the_hurdle_comes_is_a_hit() {
        let early = play(Level::Normal, &mut [Hopper::new(700.0, true, 0.5, 0)], 7);
        assert_eq!(early.standings()[0].1, 0, "{:?}", early.standings());
        // A tenth of a second early is within the grace.
        let close = play(Level::Normal, &mut [Hopper::new(700.0, true, 0.1, 0)], 7);
        assert_eq!(close.standings()[0].2, 0, "{:?}", close.standings());
    }

    #[test]
    fn everyone_runs_the_same_hurdles_in_their_own_lane_and_the_cleaner_run_wins() {
        // Listed out of order: lanes are numbered from the left.
        let mut pair = [Hopper::new(1050.0, true, 0.0, 3), Hopper::new(380.0, true, 0.0, 0)];
        let game = play(Level::Normal, &mut pair, 7);
        let s = game.standings();
        assert_eq!(s.len(), 2);
        assert!(game.players.seats[0].x < game.players.seats[1].x);
        assert_eq!((s[0].1, s[0].2), (HURDLES as u32, 0));
        assert_eq!(s[1].1 + s[1].2, HURDLES as u32);
        assert!(s[1].2 >= 6 && s[0].0 > s[1].0, "{s:?}");
    }

    #[test]
    fn kids_run_fewer_slower_hurdles_and_advanced_more_and_quicker() {
        let (k, n, a) = (tuning(Level::Kids), tuning(Level::Normal), tuning(Level::Advanced));
        assert!(k.hurdles < n.hurdles && n.hurdles < a.hurdles);
        assert!(k.approach.1 > n.approach.1 && n.approach.1 > a.approach.1 && k.gap.1 > n.gap.1 && n.gap.1 > a.gap.1);
        assert!(k.take_off < n.take_off && n.take_off < a.take_off && k.grace > n.grace && n.grace > a.grace);
        for (level, hurdles) in [(Level::Kids, 12), (Level::Advanced, 28)] {
            let game = play(level, &mut [Hopper::new(700.0, true, 0.0, 0)], 7);
            assert_eq!(game.hurdles(), hurdles);
            assert_eq!(game.standings()[0].1, hurdles as u32, "{level:?}: {:?}", game.standings());
        }
    }

    #[test]
    fn someone_out_of_view_as_a_hurdle_passes_is_not_judged() {
        let mut game = Hurdles::new(false, 7);
        let body = || vec![stand_in(1, 700.0, 330.0, SIZE, 0.0)];
        game.update(&Input { dt: DT, bodies: body(), confirm: true, ..Default::default() }, W, H, &mut Out::default());
        while game.countdown > 0.0 {
            game.update(&Input { dt: DT, bodies: body(), ..Default::default() }, W, H, &mut Out::default());
        }
        // They walk off before the first hurdle and stay away for three.
        while game.judged < 3 {
            game.update(&Input { dt: DT, ..Default::default() }, W, H, &mut Out::default());
        }
        assert_eq!(game.standings(), [(0, 0, 0, 0)]);
        assert_eq!(game.players.seats[0].data.went, [None, None, None]);
    }
}

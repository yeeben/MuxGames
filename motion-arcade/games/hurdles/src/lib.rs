//! Hurdles: everyone in view runs a lane of hurdles and jumps each one.
//!
//! The host tracks every body the camera can see, and everyone in view
//! plays, up to four. Each player has a lane with a runner in it, whose head
//! is the player's own face. The runner runs by itself; the hurdles come
//! down the lane, the same in every lane, and the player jumps on the spot
//! to send the runner over each one. A hurdle cleared scores, more for each
//! one in a row; a hurdle hit is knocked over and scores nothing. A round is
//! 20 hurdles, which come quicker and closer together as it goes, and
//! clearing every one earns a bonus.
//!
//! A jump is read from the shoulders (see `arcade_sdk::jump`), so the camera
//! need not see anyone's feet.

use arcade_sdk::jump::Jumper;
use arcade_sdk::party::{self, Roster, Seat, Spot};
use arcade_sdk::ui::{self, AMBER, DIM, Front, GREEN, MUTED, PANEL, PAPER, Phase, Shell, Standing};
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

/// A hurdle standing on the ground at (`x`, `ground`), `tall` high. One that
/// was hit lies knocked over.
fn draw_hurdle(g: &mut Shapes, x: f32, ground: f32, tall: f32, knocked: bool) {
    let thick = tall * 0.12;
    if knocked {
        g.rrect(x - tall * 0.1, ground - thick * 1.6, tall * 1.1, thick * 1.2, thick * 0.5, rgb(0xE9E4D8, 1.0));
        g.rect(x + tall * 0.25, ground - thick * 1.6, tall * 0.16, thick * 1.2, rgb(RED, 1.0));
        g.rect(x + tall * 0.62, ground - thick * 1.6, tall * 0.16, thick * 1.2, rgb(RED, 1.0));
        return;
    }
    let wide = tall * 0.5;
    for side in [-1.0, 1.0] {
        g.rect(x + side * wide / 2.0 - thick / 2.0, ground - tall, thick, tall, rgb(0x2B2F38, 1.0));
        g.rect(x + side * wide / 2.0 - thick * 1.2, ground - thick * 0.6, thick * 2.4, thick * 0.6, rgb(0x2B2F38, 1.0));
    }
    let bar = tall * 0.26;
    g.rrect(x - wide / 2.0 - thick, ground - tall, wide + 2.0 * thick, bar, bar * 0.2, rgb(0xF5F2EA, 1.0));
    for stripe in [-0.3, 0.0, 0.3] {
        g.rect(x + stripe * wide - wide * 0.07, ground - tall, wide * 0.14, bar, rgb(RED, 1.0));
    }
}

/// A runner: a figure in `color` with its feet at (`x`, `feet`), `tall` from
/// feet to neck, and a big head that is the player's own face. `stride`
/// turns the legs and arms, `tucked` (0 to 1) takes it from a running stride
/// to a hurdler's split, and `lean` tips it forward for a stumble. It runs
/// to the right.
#[allow(clippy::too_many_arguments)]
fn draw_runner(g: &mut Shapes, x: f32, feet: f32, tall: f32, color: u32, face: Option<Spot>, stride: f32, tucked: f32, lean: f32) {
    let ink = rgb(color, 1.0);
    let limb = tall * 0.12;
    let hip = (x, feet - tall * 0.52);
    let neck = (x + tall * (0.1 + 0.3 * lean), feet - tall + tall * 0.12 * lean);
    // A point `length` from `from`, `angle` round from straight down
    // towards the way it is running.
    let out = |from: (f32, f32), angle: f32, length: f32| (from.0 + angle.sin() * length * tall, from.1 + angle.cos() * length * tall);
    let blend = |running: f32, jumping: f32| running + (jumping - running) * tucked;
    let swing = stride.sin();
    // Each limb: the thigh's and shin's angles, then the upper arm's and
    // forearm's. In a jump the leading leg reaches out and the other trails.
    let limbs = [
        (blend(0.7 * swing, 1.35), blend(0.7 * swing - 0.35 - 0.45 * (1.0 - swing) / 2.0, 0.75), blend(-0.8 * swing, -1.0), blend(-0.8 * swing + 1.2, 0.4)),
        (blend(-0.7 * swing, -0.75), blend(-0.7 * swing - 0.35 - 0.45 * (1.0 + swing) / 2.0, -1.9), blend(0.8 * swing, 1.5), blend(0.8 * swing + 1.2, 2.0)),
    ];
    let shoulder = (neck.0, neck.1 + tall * 0.07);
    for (thigh, shin, upper, fore) in limbs {
        let knee = out(hip, thigh, 0.27);
        let foot = out(knee, shin, 0.27);
        g.line(hip.0, hip.1, knee.0, knee.1, limb, ink);
        g.line(knee.0, knee.1, foot.0, foot.1, limb, ink);
        g.circle(foot.0 + limb * 0.3, foot.1, limb * 0.6, ink);
        let elbow = out(shoulder, upper, 0.2);
        let hand = out(elbow, fore, 0.19);
        g.line(shoulder.0, shoulder.1, elbow.0, elbow.1, limb * 0.8, ink);
        g.line(elbow.0, elbow.1, hand.0, hand.1, limb * 0.8, ink);
    }
    g.line(hip.0, hip.1, neck.0, neck.1, limb * 1.5, ink);
    let r = tall * 0.5;
    party::portrait(g, neck.0 + tall * 0.05, neck.1 - r * 0.9, r, color, face);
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

        // The lanes, one under another, the first player's on top.
        let lanes = self.players.len().max(1);
        let (top, room) = (130.0 * u, 690.0 * u);
        let lane_h = (room / lanes as f32).min(250.0 * u);
        // At the bottom, so one or two players can see themselves above.
        let top = top + room - lane_h * lanes as f32;
        let (left, right) = (40.0 * u, w - 40.0 * u);
        let runner_x = left + (right - left) * 0.2;
        let length = right - runner_x;
        for lane in 0..lanes {
            let seat = self.players.seats.get(lane);
            let y = top + lane as f32 * lane_h;
            let ground = y + lane_h - 26.0 * u;
            let color = seat.map_or(DIM, |seat| seat.color());
            g.rrect(left, y + 4.0 * u, right - left, lane_h - 8.0 * u, 18.0 * u, rgb(PANEL, 0.72));
            g.rect(left, ground, right - left, lane_h - 8.0 * u - (ground - y - 4.0 * u) - 6.0 * u, rgb(TRACK, 0.9));
            g.rect(left, ground - 2.0 * u, right - left, 3.0 * u, rgb(PAPER, 0.8));
            // Marks on the track, sliding by as the runner runs.
            let spacing = 0.25;
            let mut mark = spacing - self.run.rem_euclid(spacing);
            while mark < 1.3 {
                let x = runner_x + (mark - 0.25) * length;
                if x > left + 10.0 * u && x < right - 30.0 * u {
                    g.rect(x, ground + 5.0 * u, 22.0 * u, 3.0 * u, rgb(PAPER, 0.35));
                }
                mark += spacing;
            }
            g.rect(left, y + 14.0 * u, 7.0 * u, lane_h - 28.0 * u, rgb(color, 1.0));

            // The hurdles still to come, and the ones just passed.
            let tall = lane_h * 0.2;
            for (i, &place) in self.places.iter().enumerate() {
                let x = runner_x + (place - self.run) * length;
                if x < left + 20.0 * u || x > right - 20.0 * u {
                    continue;
                }
                let knocked = seat.is_some_and(|seat| seat.data.went.get(i) == Some(&Some(false)));
                draw_hurdle(g, x, ground, tall, knocked);
            }
            // The finish line, after the last hurdle.
            if let Some(&last) = self.places.last() {
                let x = runner_x + (last + self.speed(self.clock) * RUN_OUT * 0.8 - self.run) * length;
                if x > left + 20.0 * u && x < right - 20.0 * u {
                    for row in 0..6 {
                        let cy = y + 12.0 * u + row as f32 * (ground - y - 12.0 * u) / 6.0;
                        g.rect(x + if row % 2 == 0 { 0.0 } else { 8.0 * u }, cy, 8.0 * u, (ground - y - 12.0 * u) / 6.0, rgb(PAPER, 0.9));
                    }
                }
            }

            let Some(seat) = seat else { continue };
            let runner = &seat.data;
            // The runner is over a hurdle exactly when the player is in the air.
            // It is as high as the hurdle when they have risen enough to
            // count, and never out of the top of its lane.
            let lift = ((runner.jumper.lift - 0.04).max(0.0) / (t.take_off - 0.04).max(0.01)).min(1.3);
            let rise = lift * tall;
            let figure = lane_h * 0.26;
            let tucked = lift.min(1.0);
            let stride = if self.countdown > 0.0 { 0.6 } else { self.run * 26.0 };
            let ink = if runner.stumble > 0.0 && (runner.stumble * 12.0) as i32 % 2 == 0 { RED } else { seat.color() };
            g.ellipse(runner_x, ground + 5.0 * u, figure * 0.45 * (1.0 - 0.3 * tucked), 5.0 * u, 0.0, rgb(0x000000, 0.4));
            draw_runner(g, runner_x, ground - rise, figure, ink, runner.head.filter(|_| seat.in_view()), stride, tucked, runner.stumble.min(1.0));

            // Their tag and score, at the left of the lane, and what the
            // last hurdle did.
            g.text(left + 22.0 * u, y + 18.0 * u, 2.6 * u, &seat.tag(), rgb(seat.color(), 1.0));
            g.text(left + 22.0 * u, y + 44.0 * u, 5.0 * u, &runner.score.to_string(), rgb(PAPER, 1.0));
            let note_x = runner_x + figure * 1.1;
            if runner.cheer > 0.0 {
                g.text(note_x, y + 20.0 * u, 3.4 * u, &format!("+{}", runner.last_points), rgb(GREEN, runner.cheer.min(0.5) * 2.0));
            } else if runner.stumble > 0.0 {
                g.text(note_x, y + 20.0 * u, 3.4 * u, "HIT", rgb(RED, runner.stumble.min(0.5) * 2.0));
            }
            if seat.unseen > AWAY {
                g.text_right(right - 20.0 * u, y + 18.0 * u, 2.4 * u, "OUT OF VIEW", rgb(AMBER, 1.0));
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
            g.circle(w / 2.0, h * 0.42, 120.0 * u, rgb(PANEL, 0.88));
            g.text_centered(w / 2.0, h * 0.42 - 70.0 * u, 20.0 * u, &format!("{}", self.countdown.ceil() as u32), rgb(PAPER, 1.0));
        }
        let hint = if input.bodies.is_empty() {
            Some(("STAND BACK SO THE CAMERA SEES YOUR HEAD AND SHOULDERS", AMBER))
        } else if self.countdown > 0.0 || self.clock < 4.0 {
            Some(("JUMP ON THE SPOT AS EACH HURDLE REACHES YOUR RUNNER", MUTED))
        } else {
            None
        };
        if let Some((text, color)) = hint {
            g.text_centered(w / 2.0, h - 58.0 * u, 2.8 * u, text, rgb(color, 1.0));
        }
        ui::tracking_chip(g, input);
        ui::chip(g, true, "ESC = PAUSE", None);
    }
}

/// The picture on this game's library card: a runner in the air over a
/// hurdle, with another hurdle ahead.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    let ground = cy + 44.0 * u;
    g.rect(cx - 170.0 * u, ground, 340.0 * u, 12.0 * u, rgb(TRACK, 1.0));
    g.rect(cx - 170.0 * u, ground - 2.0 * u, 340.0 * u, 3.0 * u, rgb(PAPER, 0.8));
    draw_hurdle(g, cx - 14.0 * u, ground, 34.0 * u, false);
    draw_hurdle(g, cx + 110.0 * u, ground, 34.0 * u, false);
    draw_runner(g, cx - 28.0 * u, ground - 38.0 * u, 38.0 * u, party::COLORS[0], None, 0.9, 1.0, 0.0);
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

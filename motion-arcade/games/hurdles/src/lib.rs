//! Hurdles: everyone in view runs a lane of hurdles and jumps each one.
//!
//! The host tracks every body the camera can see, and everyone in view
//! plays, up to four. A farm track runs away from you to the horizon, with a
//! lane for each player side by side and a runner in each, seen from behind,
//! in an animal suit with the player's own face in its hood. The runners run
//! by themselves; the hurdles, which are barn gates, come towards them out of
//! the distance, the same in every lane, and each player jumps on the spot to
//! send their runner over each one. A hurdle cleared scores, more for each
//! one in a row; a hurdle hit is knocked over and scores nothing. A round is
//! 20 hurdles, which come quicker and closer together as it goes, and
//! clearing every one earns a bonus.
//!
//! A jump is read from the shoulders (see `arcade_sdk::jump`), so the camera
//! need not see anyone's feet. How it all looks is in `farm`.

mod farm;

pub use farm::cover;

use arcade_sdk::jump::Jumper;
use arcade_sdk::party::{self, Roster, Seat, Spot};
use arcade_sdk::ui::{self, AMBER, Front, GREEN, MUTED, PAPER, Phase, Shell, Standing};
use arcade_sdk::{Game, Input, Level, Out, Pointer, Rng, Sfx, Shapes, Wave, note, rgb};
use farm::{HURDLE_HEIGHT, SIGHT, View};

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

    fn update_round(&mut self, input: &Input, w: f32, out: &mut Out) {
        let dt = input.dt.min(0.05);
        let t = tuning(self.level);
        // Newcomers join before the run starts, not in the middle of it.
        let seated = self.players.seat_bodies(&input.bodies, self.countdown > 0.0, dt, w, || Runner { air_at: -10.0, ..Default::default() });
        for (seat, body) in self.players.seats.iter_mut().zip(seated) {
            let runner = &mut seat.data;
            runner.jumper.update(body, dt, t.take_off);
            runner.head = body.and_then(party::head_of);
            runner.stumble = (runner.stumble - dt * 1.6).max(0.0);
            runner.cheer = (runner.cheer - dt * 1.4).max(0.0);
        }
        if self.countdown > 0.0 {
            if ui::count_down(&mut self.countdown, dt, out) {
                self.players.number_from_left();
                out.play(ui::sfx_go());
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
            self.update_round(input, w, out);
        } else {
            // On the menus the players' pictures follow their heads.
            let seated = self.players.seat_bodies(&input.bodies, false, input.dt, w, Runner::default);
            for (seat, body) in self.players.seats.iter_mut().zip(seated) {
                seat.data.head = body.and_then(party::head_of);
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
                party::people_line(g, input.bodies.len(), "GETS A LANE", "STAND BACK SO THE CAMERA SEES YOUR HEAD AND SHOULDERS.");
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
                    self.shell.draw_standings(g, "HURDLES   RACE OVER", &standings);
                    return;
                }
                let player = self.players.seats.first().map(|seat| &seat.data);
                let stats = [
                    ("CLEARED", format!("{} OF {}", player.map_or(0, |p| p.cleared), self.times.len()), PAPER),
                    ("BEST RUN", player.map_or(0, |p| p.best_streak).to_string(), AMBER),
                    ("CLEAN RUN", if player.is_some_and(|p| p.clean) { format!("+{CLEAN_BONUS}") } else { "NO".to_string() }, if player.is_some_and(|p| p.clean) { GREEN } else { PAPER }),
                ];
                self.shell.draw_over(g, "HURDLES   RACE OVER", player.map_or(0, |p| p.score), stats);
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

    fn wants_bodies(&self) -> bool {
        true
    }
}

impl Hurdles {
    fn render_round(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());
        let t = tuning(self.level);

        // The track, a lane for each player, the first player's on the left.
        let view = View::new(w, h, self.players.len());
        farm::draw_farm(g, &view, self.run, input.now as f32);
        // The finish line, after the last hurdle.
        if let Some(&last) = self.places.last() {
            let ahead = last + self.speed(self.clock) * RUN_OUT * 0.8 - self.run;
            if ahead < SIGHT && ahead > -0.1 {
                farm::draw_finish(g, &view, ahead);
            }
        }
        // Each lane's hurdles: the ones ahead behind the runner, far ones first.
        let hurdle = |g: &mut Shapes, lane: usize, i: usize| {
            let ahead = self.places[i] - self.run;
            let knocked = self.players.seats.get(lane).is_some_and(|seat| seat.data.went.get(i) == Some(&Some(false)));
            let (x, ground) = view.ground(view.lane(lane), ahead);
            farm::draw_hurdle(g, x, ground, 0.78 * view.lane_w * view.scale(ahead), knocked);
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
            let light = if runner.stumble > 0.0 && (runner.stumble * 12.0) as i32 % 2 == 0 { [1.25, 0.6, 0.5, 0.35] } else { farm::EVENING };
            g.glow(x, ground + 2.0 * u, figure * 0.62 * (1.0 - 0.3 * lift.min(1.0)), 15.0 * u, rgb(0x2A1405, 0.8 - 0.35 * lift.min(1.0)));
            farm::draw_runner(g, x, ground - rise, figure, seat.number - 1, seat.color(), runner.head.filter(|_| seat.in_view()), stride, lift.min(1.0), runner.stumble.min(1.0), light);
            if runner.stumble > 0.0 {
                farm::draw_crash(g, x, ground, figure, runner.stumble);
            }
            // What the last hurdle did, over the runner's head.
            let over = ground - rise - figure * 2.0 - 40.0 * u;
            if runner.cheer > 0.0 {
                farm::shout(g, x, over, &format!("+{}", runner.last_points), GREEN, runner.cheer);
            } else if runner.stumble > 0.0 {
                farm::shout(g, x, over, "HIT", RED, runner.stumble);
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
            ui::panel(g, x - chip_w / 2.0, top, chip_w, chip_h, 16.0 * u, 1.0);
            g.rrect(x - chip_w / 2.0 + 12.0 * u, top + 12.0 * u, 7.0 * u, chip_h - 24.0 * u, 3.5 * u, rgb(seat.color(), 1.0));
            g.text(x - chip_w / 2.0 + 32.0 * u, top + 19.0 * u, 2.6 * u, &seat.tag(), rgb(seat.color(), 1.0));
            let score = seat.data.score.to_string();
            ui::figures(g, x + chip_w / 2.0 - 20.0 * u - Shapes::title_width(4.8 * u, &score), top + 10.0 * u, 4.8 * u, &score, rgb(0xFFE9B8, 1.0));
            if seat.unseen > AWAY {
                g.text_centered(x, top - 26.0 * u, 2.4 * u, "OUT OF VIEW", rgb(AMBER, 1.0));
            }
        }

        // How far through the run it is, top centre.
        let (bar_w, bar_h) = (500.0 * u, 14.0 * u);
        let bar_x = w / 2.0 - bar_w / 2.0;
        ui::panel(g, bar_x - 20.0 * u, 34.0 * u, bar_w + 40.0 * u, 78.0 * u, 20.0 * u, 0.95);
        ui::meter(g, bar_x, 52.0 * u, bar_w, bar_h, self.passed as f32 / self.times.len().max(1) as f32, AMBER);
        let text = if self.passed >= self.times.len() { "TO THE FINISH".to_string() } else { format!("HURDLE {} OF {}", self.passed + 1, self.times.len()) };
        g.text_centered(w / 2.0, 80.0 * u, 3.0 * u, &text, rgb(PAPER, 1.0));
        if self.players.len() == 1 {
            let best = self.shell.scores.best().map_or("NO BEST YET".to_string(), |b| format!("BEST {b}"));
            ui::panel(g, 28.0 * u, 42.0 * u, Shapes::text_width(2.4 * u, &best) + 40.0 * u, 52.0 * u, 16.0 * u, 0.95);
            g.text(48.0 * u, 60.0 * u, 2.4 * u, &best, rgb(MUTED, 1.0));
        }
        // The players as the camera sees them, tagged so each knows their lane.
        let heads: Vec<(Spot, String, u32)> = self
            .players
            .seats
            .iter()
            .filter(|seat| seat.in_view())
            .filter_map(|seat| Some((seat.data.head?, seat.tag(), if seat.data.jumper.airborne { GREEN } else { seat.color() })))
            .collect();
        farm::draw_mirror(g, &heads);

        if self.countdown > 0.0 {
            let px = 17.0 * u;
            g.glow(w / 2.0, 262.0 * u, 170.0 * u, 130.0 * u, rgb(0x2A1405, 0.6));
            g.title(w / 2.0, 262.0 * u - 3.5 * px, px, &format!("{}", self.countdown.ceil() as u32), rgb(ui::TITLE[0], 1.0), rgb(ui::TITLE[1], 1.0), rgb(0x5A2A12, 1.0));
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
            ui::panel(g, w / 2.0 - width / 2.0, 128.0 * u, width, 44.0 * u, 14.0 * u, 0.95);
            g.text_centered(w / 2.0, 140.0 * u, 2.8 * u, text, rgb(color, 1.0));
        }
        ui::tracking_chip(g, input);
        ui::chip(g, true, "ESC = PAUSE", None);
    }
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
            if !game.shell.playing() {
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

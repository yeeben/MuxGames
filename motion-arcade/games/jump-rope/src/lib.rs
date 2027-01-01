//! Jump Rope: a rope swings round, and everyone in view jumps it. It is a
//! vine, and two giraffes turn it.
//!
//! The host tracks every body the camera can see, and everyone in view
//! plays, up to four. The rope turns over the players and sweeps along the
//! floor once a turn: be in the air as it passes and that is a jump; be on
//! the floor and you trip, which costs one of 3 lives. Every turn is a
//! little quicker than the last. A round ends when everyone is out, or after
//! 90 seconds, and the score is the number of jumps.
//!
//! A jump is read from the shoulders (see `arcade_sdk::jump`), so the camera
//! need not see anyone's feet.

mod look;

use arcade_sdk::jump::Jumper;
use arcade_sdk::party::{self, Roster, Seat, Spot};
use arcade_sdk::ui::{self, AMBER, DIM, Front, GREEN, PAPER, Phase, Popups, Shell, Standing};
use arcade_sdk::{Game, Input, Level, Out, Pointer, Sfx, Shapes, Wave, note, rgb};

pub const ROUND_SECONDS: f32 = 90.0;
pub const LIVES: u32 = 3;
/// How long one turn of the rope takes: the first turn, what each turn
/// after it is multiplied by, and the quickest it gets.
pub const TURN: (f32, f32, f32) = (1.5, 0.985, 0.6);
/// How far the shoulders must rise to count as in the air, in shoulder widths.
pub const TAKE_OFF: f32 = 0.22;
/// Being in the air this long before or after the rope passes still counts.
pub const GRACE: f32 = 0.15;
/// The count before the rope starts to turn.
const COUNTDOWN: f32 = 3.0;
/// The camera shows a jump a little after it happens, so a pass is judged
/// that much later. No more than this is allowed for.
const MOST_DELAY: f32 = 0.2;
/// Someone out of view for this long is not judged.
const AWAY: f32 = 1.0;
const RED: u32 = 0xFF4D5E;

/// The numbers that differ between the difficulty levels.
pub struct Tuning {
    pub seconds: f32,
    pub lives: u32,
    pub turn: (f32, f32, f32),
    pub take_off: f32,
    pub grace: f32,
}

pub fn tuning(level: Level) -> Tuning {
    level.pick(
        Tuning { seconds: 60.0, lives: 5, turn: (2.0, 0.992, 1.1), take_off: 0.15, grace: 0.25 },
        Tuning { seconds: ROUND_SECONDS, lives: LIVES, turn: TURN, take_off: TAKE_OFF, grace: GRACE },
        Tuning { seconds: ROUND_SECONDS, lives: LIVES, turn: (1.2, 0.975, 0.45), take_off: 0.3, grace: 0.1 },
    )
}

/// How long turn number `turn` (from 0) takes.
pub fn turn_seconds(t: &Tuning, turn: u32) -> f32 {
    (t.turn.0 * t.turn.1.powi(turn as i32)).max(t.turn.2)
}

/// What the game keeps for each player.
#[derive(Default)]
pub struct Skipper {
    jumper: Jumper,
    head: Option<Spot>,
    pub jumps: u32,
    pub trips: u32,
    pub lives: u32,
    streak: u32,
    pub best_streak: u32,
    /// When they were last in the air, in seconds into the round.
    air_at: f32,
    /// After a trip, the next pass does not count, to give them time to
    /// find the rhythm again.
    safe: bool,
    /// 1 just after a trip, fading to 0.
    flash: f32,
    /// Seconds into the round when they lost their last life.
    out_at: Option<f32>,
}

impl Skipper {
    fn playing(&self) -> bool {
        self.lives > 0
    }
}

pub struct JumpRope {
    level: Level,
    shell: Shell,
    /// Seconds left of the count, then seconds into the round.
    countdown: f32,
    clock: f32,
    players: Roster<Skipper>,
    /// How many times the rope has passed the floor, and how far through
    /// the turn it is, 0 to 1: at 0 it is on the floor, at a half overhead.
    turns: u32,
    phase: f32,
    /// When the rope passed the floor, for the passes not yet judged.
    passes: Vec<f32>,
    popups: Popups,
}

impl JumpRope {
    /// With `saved` false, scores are not read from or written to disk.
    /// The rope is the same every round, so the seed is not used.
    pub fn new(saved: bool, _seed: u64) -> Self {
        Self {
            level: Level::Normal,
            shell: Shell::new("jump-rope", saved),
            countdown: COUNTDOWN,
            clock: 0.0,
            players: Roster::new(),
            turns: 0,
            phase: 0.0,
            passes: Vec::new(),
            popups: Popups::default(),
        }
    }

    fn begin(&mut self) {
        (self.countdown, self.clock, self.turns, self.phase) = (COUNTDOWN, 0.0, 0, 0.0);
        self.players.clear();
        self.passes.clear();
        self.popups.clear();
    }

    /// For the test bot: seconds into the round, once the count is over.
    pub fn clock(&self) -> f32 {
        self.clock
    }

    /// For the test bot: how long until the rope next passes the floor, and
    /// how long the turn it is on takes. `None` during the count.
    pub fn rope(&self) -> Option<(f32, f32)> {
        let turn = turn_seconds(&tuning(self.level), self.turns);
        (self.countdown <= 0.0).then_some(((1.0 - self.phase) * turn, turn))
    }

    /// For the test bot: each player's (jumps, trips, lives left, best run), by number.
    pub fn standings(&self) -> Vec<(u32, u32, u32, u32)> {
        self.players.seats.iter().map(|s| (s.data.jumps, s.data.trips, s.data.lives, s.data.best_streak)).collect()
    }

    fn update_round(&mut self, input: &Input, w: f32, out: &mut Out) {
        let dt = input.dt.min(0.05);
        let t = tuning(self.level);
        // Newcomers join before the rope starts, not in the middle of a round.
        let seated = self.players.seat_bodies(&input.bodies, self.countdown > 0.0, dt, w, || Skipper { lives: t.lives, air_at: -10.0, ..Default::default() });
        for (seat, body) in self.players.seats.iter_mut().zip(seated) {
            let skipper = &mut seat.data;
            skipper.jumper.update(body, dt, t.take_off);
            skipper.head = body.and_then(party::head_of);
            skipper.flash = (skipper.flash - dt * 2.0).max(0.0);
        }
        if self.countdown > 0.0 {
            if ui::count_down(&mut self.countdown, dt, out) {
                self.players.number_from_left();
            }
            return;
        }
        self.clock += dt;
        for seat in &mut self.players.seats {
            if seat.data.jumper.airborne {
                seat.data.air_at = self.clock;
            }
        }

        // Turn the rope. It passes the floor each time a turn is done.
        let before = self.phase;
        self.phase += dt / turn_seconds(&t, self.turns);
        if before < 0.5 && self.phase >= 0.5 {
            out.play(Sfx::new(Wave::Sine, 660.0, 660.0, 0.05, 0.12));
        }
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.turns += 1;
            self.passes.push(self.clock);
            out.play(Sfx::new(Wave::Noise, 2400.0, 700.0, 0.12, 0.22));
        }

        // Judge each pass once the camera has had time to show the jump.
        let wait = t.grace + (input.latency_ms / 1000.0).clamp(0.0, MOST_DELAY);
        while self.passes.first().is_some_and(|&at| self.clock >= at + wait) {
            let at = self.passes.remove(0);
            for seat in &mut self.players.seats {
                let (x, y) = seat.data.head.map_or((seat.x, seat.y), |head| (head.0, head.1 - head.2));
                let skipper = &mut seat.data;
                if !skipper.playing() || seat.unseen > AWAY {
                    continue;
                }
                if std::mem::take(&mut skipper.safe) {
                    continue;
                }
                if skipper.air_at >= at - t.grace {
                    (skipper.jumps, skipper.streak) = (skipper.jumps + 1, skipper.streak + 1);
                    skipper.best_streak = skipper.best_streak.max(skipper.streak);
                    self.popups.add(x, y - 70.0 * w / 1440.0, format!("{}", skipper.jumps), GREEN);
                    let step = (skipper.streak.min(24) / 2) as f32;
                    out.play_at(Sfx::new(Wave::Triangle, note(3.0 + step), note(3.0 + step), 0.1, 0.2), x, w);
                } else {
                    (skipper.lives, skipper.trips, skipper.streak) = (skipper.lives - 1, skipper.trips + 1, 0);
                    (skipper.safe, skipper.flash) = (true, 1.0);
                    let text = if skipper.lives == 0 { "OUT" } else { "TRIPPED" };
                    self.popups.add(x, y - 70.0 * w / 1440.0, text, RED);
                    out.play_at(Sfx::new(Wave::Square, 220.0, 70.0, 0.3, 0.3), x, w);
                    if skipper.lives == 0 {
                        skipper.out_at = Some(self.clock);
                    }
                }
            }
        }

        let anyone_in = self.players.seats.iter().any(|seat| seat.data.playing());
        if self.clock >= t.seconds || (!self.players.is_empty() && !anyone_in) {
            self.passes.clear();
            if self.players.len() >= 2 {
                self.shell.finish_versus(out);
            } else {
                let score = self.players.seats.first().map_or(0, |seat| seat.data.jumps);
                self.shell.finish(score, out);
            }
        }
    }
}

/// One line about a player's round, for the results.
fn summary(seat: &Seat<Skipper>) -> String {
    let p = &seat.data;
    let end = match p.out_at {
        Some(t) => format!("OUT AFTER {} S", t as u32),
        None if p.lives == 1 => "1 LIFE LEFT".to_string(),
        None => format!("{} LIVES LEFT", p.lives),
    };
    format!("BEST RUN {}   {} TRIPS   {end}", p.best_streak, p.trips)
}

impl Game for JumpRope {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        self.level = input.level;
        if self.shell.menus(input, w, h, out) {
            self.begin();
        }
        self.popups.update(input.dt, h);
        if self.shell.playing() {
            self.update_round(input, w, out);
        } else {
            // On the menus the players' pictures follow their heads.
            let seated = self.players.seat_bodies(&input.bodies, false, input.dt, w, Skipper::default);
            for (seat, body) in self.players.seats.iter_mut().zip(seated) {
                seat.data.head = body.and_then(party::head_of);
            }
        }
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, u) = (g.w, g.unit());
        match self.shell.phase {
            Phase::Ready => {
                look::draw_light(g);
                look::draw_savanna(g);
                let t = tuning(input.level);
                let rules = format!("{} LIVES   EVERY TURN IS QUICKER   UP TO {} SECONDS", t.lives, t.seconds);
                let front = Front { title: "JUMP ROPE", tagline: "JUMP EVERY TIME THE VINE SWEEPS THE FLOOR.", rules: &rules };
                self.shell.draw_ready(g, input, &front);
                look::draw_emblem(g, w / 2.0, 128.0 * u, u, (input.now % 3600.0) as f32);
                party::people_line(g, input.bodies.len(), "PLAYS", "STAND BACK SO THE CAMERA SEES YOUR HEAD AND SHOULDERS.");
            }
            Phase::Playing => self.render_round(g, input),
            Phase::Over { .. } => {
                look::draw_light(g);
                look::draw_savanna(g);
                if self.players.len() >= 2 {
                    let standings: Vec<Standing> = self
                        .players
                        .seats
                        .iter()
                        .map(|seat| Standing { label: seat.label(), color: seat.color(), score: seat.data.jumps, detail: summary(seat), portrait: Some(seat.data.head) })
                        .collect();
                    self.shell.draw_standings(g, "JUMP ROPE   ROUND OVER", &standings);
                    return;
                }
                let player = self.players.seats.first().map(|seat| &seat.data);
                let stats = [
                    ("JUMPS", player.map_or(0, |p| p.jumps).to_string(), PAPER),
                    ("BEST RUN", player.map_or(0, |p| p.best_streak).to_string(), AMBER),
                    ("TRIPS", player.map_or(0, |p| p.trips).to_string(), PAPER),
                ];
                self.shell.draw_over(g, "JUMP ROPE   ROUND OVER", player.map_or(0, |p| p.jumps), stats);
            }
        }
    }

    fn camera_brightness(&self) -> f32 {
        if self.shell.playing() { 0.9 } else { 0.3 }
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

/// How far the rope hangs from the line between its ends, `k` of the way
/// along it: 0 at each end and 1 in the middle. It is nearly flat across
/// the middle three fifths, as a long rope with a turner at each end is, so
/// that it sweeps the floor under everyone at once.
fn sag(k: f32) -> f32 {
    (3.4 * (k.clamp(0.0, 1.0) * std::f32::consts::PI).sin()).tanh() / 3.4f32.tanh()
}

/// Where the rope's ends are held: its left end, its right end and how far
/// down, in pixels.
fn rope_ends(w: f32, h: f32) -> (f32, f32, f32) {
    (look::BITE.0 * w, (1.0 - look::BITE.0) * w, look::BITE.1 * h)
}

/// How far below its ends the rope swings, and how far above them, as
/// shares of the screen's height.
const SWING: (f32, f32) = (0.53, 0.29);

/// How low the rope gets at `x`: the floor there. Near the ends, where the
/// rope never reaches the ground, it is the height of someone a little way in.
fn floor_at(x: f32, w: f32, h: f32) -> f32 {
    let (left, right, hands) = rope_ends(w, h);
    hands + SWING.0 * h * sag(((x - left) / (right - left)).clamp(0.14, 0.86))
}

/// The rope at `phase` of a turn, as points from its left end to its right.
fn rope_points(phase: f32, w: f32, h: f32) -> Vec<(f32, f32)> {
    // -1 on the floor, +1 overhead.
    let up = -(phase * std::f32::consts::TAU).cos();
    let (left, right, hands) = rope_ends(w, h);
    let reach = if up < 0.0 { SWING.0 } else { SWING.1 } * h;
    (0..=40)
        .map(|i| {
            let k = i as f32 / 40.0;
            (left + (right - left) * k, hands - up * reach * sag(k))
        })
        .collect()
}

fn draw_rope(g: &mut Shapes, phase: f32) {
    let (w, h, u) = (g.w, g.h, g.unit());
    let near = phase >= 0.5;
    let (width, alpha) = if near { (10.0 * u, 1.0) } else { (6.5 * u, 0.6) };
    // Where it has just been, so that its way round can be seen.
    for (back, fade) in [(0.05, 0.12), (0.025, 0.25)] {
        let before = rope_points((phase - back).rem_euclid(1.0), w, h);
        for pair in before.windows(2) {
            g.line(pair[0].0, pair[0].1, pair[1].0, pair[1].1, 1.6 * width, rgb(0xB9DC7A, fade * alpha));
        }
    }
    look::draw_vine(g, &rope_points(phase, w, h), width, alpha);
}

impl JumpRope {
    fn render_round(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());
        let t = tuning(self.level);
        look::draw_light(g);
        // The rope, behind the players' marks while it is on the far side,
        // and coming down in front of them on the near side.
        let near = self.phase >= 0.5;
        if !near {
            draw_rope(g, self.phase);
        }
        if self.turns > 0 && self.phase < 0.2 {
            look::draw_dust(g, &rope_points(0.0, w, h)[6..=34], 1.0 - self.phase / 0.2);
        }

        // Everyone's head, and a ball at their feet that rises as they do:
        // get it over the rope.
        for body in &input.bodies {
            if !self.players.seats.iter().any(|seat| seat.id == Some(body.id)) {
                if let Some(head) = party::head_of(body) {
                    g.arc(head.0, head.1, head.2, 4.0 * u, 1.0, rgb(DIM, 0.6));
                }
            }
        }
        for seat in &self.players.seats {
            let skipper = &seat.data;
            let Some(head) = skipper.head.filter(|_| seat.in_view()) else { continue };
            let up = skipper.jumper.airborne;
            let blink = skipper.safe && (self.clock * 10.0) as i32 % 2 == 0;
            let (color, alpha) = match () {
                _ if !skipper.playing() => (DIM, 0.5),
                _ if blink => (RED, 0.6),
                _ if up => (GREEN, 1.0),
                _ => (seat.color(), 1.0),
            };
            let tag = if skipper.playing() { format!("{}  {}", seat.tag(), skipper.jumps) } else { format!("{} OUT", seat.tag()) };
            party::head_tag(g, head, &tag, color, alpha);
            if skipper.flash > 0.0 {
                g.circle(head.0, head.1, head.2 * (1.0 + skipper.flash), rgb(RED, 0.4 * skipper.flash));
            }
            if skipper.playing() {
                // On the floor under them, and up by as much as they are:
                // clear of the rope once they are counted as in the air.
                let (left, right, _) = rope_ends(w, h);
                let x = head.0.clamp(left + 0.09 * w, right - 0.09 * w);
                let rise = (skipper.jumper.lift.clamp(0.0, 1.0) / t.take_off.max(0.01)).min(2.5) * 46.0 * u;
                look::draw_ball(g, x, floor_at(x, w, h), rise, rgb(color, alpha));
            }
        }
        if near {
            draw_rope(g, self.phase);
        }
        look::draw_savanna(g);

        ui::timer_bar(g, if self.countdown > 0.0 { t.seconds } else { t.seconds - self.clock }, t.seconds);
        for (row, seat) in self.players.seats.iter().enumerate() {
            let alpha = if seat.data.playing() && seat.unseen < AWAY { 1.0 } else { 0.45 };
            party::score_row(g, row, self.players.len(), &seat.tag(), seat.color(), seat.data.jumps, seat.data.head, Some((seat.data.lives, t.lives)), alpha);
        }
        if self.players.len() == 1 {
            let best = self.shell.scores.best().map_or("NO BEST YET".to_string(), |b| format!("BEST {b}"));
            g.text(ui::edge(g, 28.0) + 24.0 * u, 104.0 * u, 2.2 * u, &best, rgb(PAPER, 1.0));
        }
        // How quick the rope is now, under the clock.
        if self.countdown <= 0.0 {
            let turn = turn_seconds(&t, self.turns);
            let words = format!("{:.0} TURNS A MINUTE", 60.0 / turn);
            // Clear of the second row of hearts, if there are that many players.
            let room = if self.players.len() > 2 { w - 2.0 * (ui::edge(g, 28.0) + 410.0 * u) } else { w };
            ui::callout(g, w / 2.0, 124.0 * u, (4.2 * u).min(room / Shapes::title_width(1.0, &words)), &words, AMBER, 1.0);
        }
        self.popups.draw(g);

        if self.countdown > 0.0 {
            ui::callout(g, w / 2.0, h * 0.5 - 100.0 * u, 20.0 * u, &format!("{}", self.countdown.ceil() as u32), PAPER, 1.0);
            ui::words(g, h * 0.5 + 60.0 * u, 3.0 * u, "JUMP AS THE VINE REACHES THE FLOOR.", rgb(PAPER, 1.0));
        }
        let hint = if input.bodies.is_empty() {
            Some(("STAND BACK SO THE CAMERA SEES YOUR HEAD AND SHOULDERS", AMBER))
        } else if self.countdown <= 0.0 && self.clock < 5.0 {
            Some(("GET YOUR BALL OVER THE VINE: IT RISES WHEN YOU JUMP", PAPER))
        } else {
            None
        };
        if let Some((text, color)) = hint {
            ui::words(g, 184.0 * u, 3.0 * u, text, rgb(color, 1.0));
        }
        ui::tracking_chip(g, input);
        ui::pause_chip(g);
    }
}

pub use look::cover;
arcade_sdk::export_game!(jump_rope, JumpRope, cover);

/// A stand-in player for tests and the scripted checks: someone who jumps
/// so as to be at the top of their jump `early` seconds before the rope
/// passes (so 0 is perfect timing), or who never jumps at all.
pub struct Hopper {
    pub x: f32,
    pub jumps: bool,
    pub early: f32,
    /// Seconds since they took off, if they are in the air.
    into: Option<f32>,
}

impl Hopper {
    /// How long a stand-in's jump lasts, and how high it goes, in the
    /// stand-in's own sizes (`SIZE` from neck to hips).
    pub const AIR: f32 = 0.42;
    pub const SIZE: f32 = 150.0;
    pub const PEAK: f32 = 0.5 * 0.8 * Self::SIZE;

    pub fn new(x: f32, jumps: bool, early: f32) -> Self {
        Self { x, jumps, early, into: None }
    }

    /// Their body this frame, given how long until whatever they are
    /// jumping next passes under them.
    pub fn step(&mut self, id: u32, until: Option<f32>, dt: f32) -> arcade_sdk::Body {
        if let Some(into) = self.into.as_mut() {
            *into += dt;
            if *into >= Self::AIR {
                self.into = None;
            }
        }
        if self.into.is_none() && self.jumps && until.is_some_and(|until| until <= Self::AIR / 2.0 + self.early && until > Self::AIR / 2.0 + self.early - 0.1) {
            self.into = Some(0.0);
        }
        let rise = self.into.map_or(0.0, |into| arcade_sdk::jump::arc(into, Self::AIR, Self::PEAK));
        arcade_sdk::jump::stand_in(id, self.x, 330.0, Self::SIZE, rise)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 1440.0;
    const H: f32 = 900.0;
    const DT: f32 = 1.0 / 120.0;

    /// Plays a round with stand-in players until it ends or `seconds` pass.
    fn play(level: Level, hoppers: &mut [Hopper], seconds: f32) -> JumpRope {
        let mut game = JumpRope::new(false, 7);
        let bodies = |game: &JumpRope, hoppers: &mut [Hopper]| {
            let until = game.rope().map(|rope| rope.0);
            hoppers.iter_mut().enumerate().map(|(i, hopper)| hopper.step(i as u32 + 1, until, DT)).collect::<Vec<_>>()
        };
        let first = bodies(&game, hoppers);
        game.update(&Input { dt: DT, level, bodies: first, confirm: true, ..Default::default() }, W, H, &mut Out::default());
        for _ in 0..((seconds + COUNTDOWN) / DT) as usize {
            if !game.in_play() {
                break;
            }
            let now = bodies(&game, hoppers);
            game.update(&Input { dt: DT, level, bodies: now, ..Default::default() }, W, H, &mut Out::default());
        }
        game
    }

    #[test]
    fn standing_still_trips_three_times_and_ends_the_round() {
        let game = play(Level::Normal, &mut [Hopper::new(700.0, false, 0.0)], 30.0);
        assert_eq!(game.standings(), [(0, LIVES, 0, 0)]);
        assert!(matches!(game.shell.phase, Phase::Over { .. }));
        // Each trip is followed by a pass that does not count: out on the fifth pass.
        assert_eq!(game.turns, 5);
        assert!(game.clock < 10.0);
    }

    #[test]
    fn jumping_in_time_counts_every_pass_until_the_rope_is_too_quick() {
        let game = play(Level::Normal, &mut [Hopper::new(700.0, true, 0.0)], ROUND_SECONDS + 1.0);
        let (jumps, trips, lives, best) = game.standings()[0];
        assert!(matches!(game.shell.phase, Phase::Over { .. }));
        assert!(game.clock >= ROUND_SECONDS, "a good jumper lasts the round: {:?} after {} s", game.standings(), game.clock);
        assert_eq!((trips, lives), (0, LIVES));
        // Every pass of the rope was a jump.
        assert!(jumps >= 90 && jumps + 1 >= game.turns && best == jumps, "{jumps} jumps in {} turns", game.turns);
    }

    #[test]
    fn a_jump_that_is_over_before_the_rope_comes_is_a_trip() {
        // At the top of the jump half a second early: down again in time to trip.
        let early = play(Level::Normal, &mut [Hopper::new(700.0, true, 0.5)], 30.0);
        assert_eq!(early.standings()[0].0, 0, "{:?}", early.standings());
        assert_eq!(early.standings()[0].2, 0);
        // A tenth of a second early is within the grace.
        let close = play(Level::Normal, &mut [Hopper::new(700.0, true, 0.1)], 20.0);
        assert_eq!(close.standings()[0].1, 0, "{:?}", close.standings());
    }

    #[test]
    fn every_turn_is_quicker_down_to_the_quickest() {
        let t = tuning(Level::Normal);
        assert_eq!(turn_seconds(&t, 0), TURN.0);
        assert!(turn_seconds(&t, 10) < turn_seconds(&t, 9));
        assert_eq!(turn_seconds(&t, 500), TURN.2);
        // The rope's own clock agrees: the first pass comes one turn in.
        let mut game = play(Level::Normal, &mut [Hopper::new(700.0, true, 0.0)], 0.5);
        let (until, turn) = game.rope().unwrap();
        assert!((turn - TURN.0).abs() < 1e-6 && (until - (TURN.0 - game.clock)).abs() < 0.02, "{until} {turn}");
        game.turns = 3;
        assert!((game.rope().unwrap().1 - TURN.0 * TURN.1.powi(3)).abs() < 1e-6);
    }

    #[test]
    fn after_a_trip_the_next_pass_does_not_count() {
        let mut hoppers = [Hopper::new(700.0, false, 0.0)];
        let game = play(Level::Normal, &mut hoppers, TURN.0 * 2.0 + 0.7);
        // Two passes: one trip, and the second let go.
        assert_eq!(game.turns, 2);
        assert_eq!(game.standings(), [(0, 1, LIVES - 1, 0)]);
    }

    #[test]
    fn everyone_has_their_own_count_and_the_last_one_jumping_wins() {
        // Listed out of order: players are numbered from the left.
        let mut pair = [Hopper::new(1050.0, false, 0.0), Hopper::new(380.0, true, 0.0)];
        let game = play(Level::Normal, &mut pair, 25.0);
        let s = game.standings();
        assert_eq!(s.len(), 2);
        assert!(s[0].0 >= 15 && s[0].1 == 0, "the jumper on the left: {s:?}");
        assert_eq!((s[1].0, s[1].2), (0, 0), "the one who stood still is out: {s:?}");
        assert!(game.in_play(), "the round goes on while anyone is still in");
        assert!(game.players.seats[1].data.out_at.is_some());
    }

    #[test]
    fn kids_get_a_slower_rope_more_lives_and_a_smaller_jump() {
        let (k, n, a) = (tuning(Level::Kids), tuning(Level::Normal), tuning(Level::Advanced));
        assert!(k.lives > n.lives && k.take_off < n.take_off && k.grace > n.grace && k.seconds < n.seconds);
        assert!(k.turn.0 > n.turn.0 && k.turn.2 > n.turn.2 && n.turn.2 > a.turn.2 && a.turn.0 < n.turn.0);
        assert!(a.take_off > n.take_off && a.grace < n.grace);
        // Standing still lasts longer on Kids.
        let kids = play(Level::Kids, &mut [Hopper::new(700.0, false, 0.0)], 60.0);
        let normal = play(Level::Normal, &mut [Hopper::new(700.0, false, 0.0)], 60.0);
        assert_eq!(kids.standings()[0].1, 5);
        assert!(kids.clock > normal.clock * 2.0);
    }

    #[test]
    fn the_rope_is_on_the_floor_as_a_turn_ends_and_overhead_half_way() {
        let floor = rope_points(0.0, W, H)[20].1;
        let top = rope_points(0.5, W, H)[20].1;
        assert!((floor - 0.896 * H).abs() < 1.0 && (top - 0.076 * H).abs() < 1.0, "{floor} {top}");
        // It lies nearly flat under everyone but those at the very ends, and
        // the floor a ball stands on is where the rope passes.
        for x in [0.3 * W, 0.5 * W, 0.7 * W] {
            assert!((floor_at(x, W, H) - 0.896 * H).abs() < 0.04 * H, "{x}");
        }
        assert_eq!(floor_at(0.0, W, H), floor_at((look::BITE.0 + 0.14 * (1.0 - 2.0 * look::BITE.0)) * W, W, H));
    }
}

//! Red Light Green Light: shake on green, freeze on red.
//!
//! The host tracks every body the camera can see, and everyone in view
//! plays, up to four. While the traffic light is green a player scores by
//! moving, and the harder they shake the faster their points climb. When it
//! turns red they must freeze, and whoever is seen moving loses a heart, one
//! for each red light at the most.
//!
//! - `movement` reads how much someone moves from the camera's joints, which
//!   tremble, drop out and leap about even when nobody moves.
//! - `look` has everything that is drawn during a round.
//! - `stand_in` is a scripted player for the tests and `arcade-check`.

mod look;
pub mod movement;
mod stand_in;

use arcade_sdk::party::{self, Roster, Spot};
use arcade_sdk::ui::{self, AMBER, CYAN, Front, GREEN, PAPER, Phase, Popups, Shell, Standing};
use arcade_sdk::{Game, Input, Joint, Level, Out, Pointer, Rng, Sfx, Shapes, Wave, note, rgb};

pub use look::cover;
use movement::{Mover, Watch};
pub use stand_in::Dancer;

pub const ROUND_SECONDS: f32 = 60.0;
pub const HEARTS: u32 = 3;
/// How hard someone must shake to fill the meter, in shoulder widths a
/// second (see `movement`), and the points a second a full meter pays. Half
/// a meter pays half that.
pub const FULL: f32 = 4.0;
pub const PAY: f32 = 40.0;
/// Under this, in shoulder widths a second, someone is only standing there,
/// and scores nothing.
const IDLE: f32 = 0.3;
/// How long each light lasts, at the start of the round and at the end. A
/// green one is anywhere in its range, and so is how long a freeze is
/// watched for.
pub const GREEN_FOR: [(f32, f32); 2] = [(3.5, 7.0), (1.8, 6.0)];
pub const AMBER_FOR: (f32, f32) = (0.9, 0.5);
pub const HELD_FOR: [(f32, f32); 2] = [(1.5, 2.5), (2.0, 4.0)];
/// Seconds a player has to stop once the light is red.
pub const GRACE: f32 = 0.9;
/// Moving faster than this, in shoulder widths a second, is not frozen, and
/// this many seconds of it cost a heart. That is longer than a misread joint
/// can look like movement (`movement::SPAN`). See `movement::Watch`.
pub const STILL: f32 = 1.0;
pub const PROOF: f32 = 0.25;
/// What a slip costs, in points, once the hearts have gone on a level that
/// puts nobody out.
pub const SLIP: f32 = 50.0;
/// What each heart still left pays when the round ends. Without it, someone
/// who takes no notice of the lights would do best where nobody goes out.
pub const KEPT: u32 = 50;
/// An amber light shorter than this is left out.
const SHORTEST_AMBER: f32 = 0.2;
/// The round always ends on green: a red light is only begun with time for
/// it and this many seconds of green after it.
const LAST_DASH: f32 = 1.5;
/// The count before the round, and how long the last slip is shown before
/// the results when everyone is out.
const COUNTDOWN: f32 = 3.0;
const FLOURISH: f32 = 1.8;
/// Someone out of view for less than this, in seconds, was only lost by the
/// camera, and carries on as if nothing had happened.
const BLINK: f32 = 0.3;
/// Out of view for this much of a freeze, and the next green light pays
/// nothing until they have been back for as long as they were away.
const EXCUSED: f32 = 0.5;
/// The narrowest shoulders are taken to be, as a share of the screen's
/// height. On someone smaller than that the camera's tremble looks large.
const NARROWEST: f32 = 0.05;

/// The numbers that differ between the difficulty levels.
pub struct Tuning {
    pub seconds: f32,
    pub hearts: u32,
    /// Losing the last heart puts a player out. If not, each slip after it
    /// costs `SLIP` points.
    pub knock_out: bool,
    pub full: f32,
    pub green: [(f32, f32); 2],
    pub amber: (f32, f32),
    pub held: [(f32, f32); 2],
    pub grace: f32,
    pub still: f32,
    pub proof: f32,
}

pub fn tuning(level: Level) -> Tuning {
    level.pick(
        Tuning { seconds: 60.0, hearts: 5, knock_out: false, full: 3.0, green: [(3.5, 7.0), (2.5, 6.0)], amber: (1.5, 1.2), held: [(1.5, 2.0), (1.5, 3.0)], grace: 1.4, still: 1.3, proof: 0.3 },
        Tuning { seconds: ROUND_SECONDS, hearts: HEARTS, knock_out: true, full: FULL, green: GREEN_FOR, amber: AMBER_FOR, held: HELD_FOR, grace: GRACE, still: STILL, proof: PROOF },
        Tuning { seconds: 60.0, hearts: 3, knock_out: true, full: 5.0, green: [(2.5, 6.0), (1.2, 5.0)], amber: (0.5, 0.0), held: [(2.0, 3.5), (2.5, 5.0)], grace: 0.65, still: 0.7, proof: 0.22 },
    )
}

/// How far between two numbers, `k` of the way through the round.
fn between(range: (f32, f32), k: f32) -> f32 {
    range.0 + (range.1 - range.0) * k.clamp(0.0, 1.0)
}

/// How long after something happens in front of the camera it can be told
/// from the joints: the camera's own delay, then the span that movement is
/// measured over.
fn lag(input: &Input) -> f32 {
    (input.latency_ms / 1000.0).clamp(0.11, 0.2) + movement::SPAN + 1.0 / 30.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Green,
    Amber,
    Red,
}

/// What the game keeps for each player.
#[derive(Default)]
pub struct Shaker {
    mover: Mover,
    head: Option<Spot>,
    points: f32,
    pub hearts: u32,
    /// How often they were caught moving, and when they went out if they did.
    pub caught: u32,
    pub out_at: Option<f32>,
    /// The hardest they shook, as a share of a full meter.
    pub hardest: f32,
    /// During a red light: the case against them so far, whether moving has
    /// cost them already, and seconds they could not be watched.
    watch: Watch,
    slipped: bool,
    missed: f32,
    /// Seconds until someone who came back into view is watched again.
    settling: f32,
    /// Seconds of green that pay nothing, for a freeze they were not there for.
    owing: f32,
    /// Points since the last "+12" over their head, and when the next is due.
    fresh: f32,
    next_popup: f32,
    /// 1 just after being caught, fading to 0.
    shame: f32,
}

impl Shaker {
    pub fn score(&self) -> u32 {
        self.points as u32
    }

    /// What the hearts they have left pay at the end.
    fn kept_pay(&self) -> u32 {
        self.hearts * KEPT
    }

    /// How full their shake meter is, 0 to 1.
    fn meter(&self, t: &Tuning) -> f32 {
        if self.mover.effort < IDLE { 0.0 } else { (self.mover.effort / t.full).min(1.0) }
    }

    /// The points a second they are earning, with the light at `light`.
    fn rate(&self, light: Light, t: &Tuning) -> f32 {
        if light == Light::Red || self.owing > 0.0 || self.out_at.is_some() { 0.0 } else { PAY * self.meter(t) }
    }
}

pub struct RedLight {
    level: Level,
    shell: Shell,
    rng: Rng,
    /// The host's clock at the last frame. It runs on while a round is paused.
    now: f64,
    /// Seconds left of the count, then seconds into the round.
    countdown: f32,
    clock: f32,
    players: Roster<Shaker>,
    /// The light, how long it has shown, and how long it will.
    light: Light,
    shown: f32,
    lasts: f32,
    /// How long after the light turns red anyone is watched, and how long
    /// the red light after this green or amber one will last.
    watch_from: f32,
    next_red: f32,
    /// Red lights so far.
    reds: u32,
    /// Seconds since the last player still in went out.
    all_out: Option<f32>,
    /// Who was just caught, in whose colour, and seconds left of saying so.
    called_out: Option<(String, u32, f32)>,
    popups: Popups,
    /// The music: seconds until its next step, and which step that is.
    next_step: f32,
    step: usize,
}

impl RedLight {
    /// With `saved` false, scores are not read from or written to disk.
    pub fn new(saved: bool, seed: u64) -> Self {
        Self {
            level: Level::Normal,
            shell: Shell::new("red-light", saved),
            rng: Rng::new(seed),
            now: 0.0,
            countdown: COUNTDOWN,
            clock: 0.0,
            players: Roster::new(),
            light: Light::Red,
            shown: 0.0,
            lasts: 0.0,
            watch_from: 0.0,
            next_red: 0.0,
            reds: 0,
            all_out: None,
            called_out: None,
            popups: Popups::default(),
            next_step: 0.0,
            step: 0,
        }
    }

    fn begin(&mut self) {
        (self.countdown, self.clock, self.reds) = (COUNTDOWN, 0.0, 0);
        (self.light, self.shown, self.lasts) = (Light::Red, 0.0, 0.0);
        (self.all_out, self.called_out) = (None, None);
        self.players.clear();
        self.popups.clear();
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

    /// For the test bot: the light, which is red during the count, and how
    /// long it has shown.
    pub fn light(&self) -> (Light, f32) {
        (self.light, self.shown)
    }

    /// For the test bot: anyone who moves now is caught.
    pub fn watching(&self) -> bool {
        self.countdown <= 0.0 && self.light == Light::Red && self.shown >= self.watch_from
    }

    /// For the test bot: red lights so far.
    pub fn reds(&self) -> u32 {
        self.reds
    }

    /// For the test bot: the players, by number.
    pub fn standings(&self) -> Vec<&Shaker> {
        self.players.seats.iter().map(|seat| &seat.data).collect()
    }

    /// Changes the light, with its sound.
    fn show(&mut self, light: Light, lasts: f32, out: &mut Out) {
        (self.light, self.shown, self.lasts) = (light, 0.0, lasts);
        match light {
            Light::Green => {
                (self.next_step, self.step) = (0.0, 0);
                for (i, step) in [3.0, 10.0, 15.0].into_iter().enumerate() {
                    out.play(Sfx::new(Wave::Triangle, note(step), note(step), 0.16, 0.3).after(i as f32 * 0.06));
                }
                for seat in &mut self.players.seats {
                    let player = &mut seat.data;
                    player.owing = if player.missed > EXCUSED { player.missed } else { 0.0 };
                    (player.missed, player.fresh, player.next_popup) = (0.0, 0.0, 1.0);
                }
            }
            Light::Amber => {
                for i in 0..2 {
                    out.play(Sfx::new(Wave::Square, note(10.0), note(10.0), 0.09, 0.2).after(i as f32 * 0.16));
                }
            }
            Light::Red => {
                self.reds += 1;
                (self.next_step, self.step) = (0.5, 0);
                // Brakes, and a thump to land on.
                out.play(Sfx::new(Wave::Noise, 3400.0, 700.0, 0.3, 0.32));
                out.play(Sfx::new(Wave::Square, note(-5.0), note(-17.0), 0.3, 0.26));
                out.play(Sfx::new(Wave::Sine, 110.0, 42.0, 0.45, 0.5));
                for seat in &mut self.players.seats {
                    (seat.data.watch, seat.data.slipped, seat.data.missed) = (Watch::default(), false, 0.0);
                }
            }
        }
    }

    /// A length for the next green light.
    fn green_for(&mut self, t: &Tuning) -> f32 {
        let k = self.clock / t.seconds;
        self.rng.range(between((t.green[0].0, t.green[1].0), k), between((t.green[0].1, t.green[1].1), k))
    }

    /// Moves the light on when its time is up.
    fn run_light(&mut self, t: &Tuning, lag: f32, dt: f32, out: &mut Out) {
        self.shown += dt;
        if self.shown < self.lasts {
            return;
        }
        match self.light {
            Light::Green => {
                let k = self.clock / t.seconds;
                let amber = between(t.amber, k);
                self.watch_from = t.grace + lag;
                self.next_red = self.watch_from + self.rng.range(between((t.held[0].0, t.held[1].0), k), between((t.held[0].1, t.held[1].1), k));
                if t.seconds - self.clock < amber + self.next_red + LAST_DASH {
                    self.lasts = f32::MAX;
                } else if amber < SHORTEST_AMBER {
                    self.show(Light::Red, self.next_red, out);
                } else {
                    self.show(Light::Amber, amber, out);
                }
            }
            Light::Amber => self.show(Light::Red, self.next_red, out),
            Light::Red => {
                let lasts = self.green_for(t);
                self.show(Light::Green, lasts, out);
            }
        }
    }

    /// The tune while the light is green or amber: a drum, a bass and a
    /// little melody that comes in when somebody shakes and gets louder the
    /// harder they do. It quickens as the round goes on. On red it stops,
    /// and there is only a heartbeat.
    fn play_music(&mut self, t: &Tuning, dt: f32, out: &mut Out) {
        self.next_step -= dt;
        if self.next_step > 0.0 {
            return;
        }
        let step = self.step % 16;
        self.step += 1;
        if self.light == Light::Red {
            self.next_step = 0.25;
            if self.watching() && step % 4 < 2 {
                out.play(Sfx::new(Wave::Sine, 66.0, 46.0, 0.14, if step % 4 == 0 { 0.34 } else { 0.22 }));
            }
            return;
        }
        self.next_step += 0.125 - 0.022 * (self.clock / t.seconds).min(1.0);
        if step % 4 == 0 {
            out.play(Sfx::new(Wave::Sine, 135.0, 45.0, 0.13, 0.42));
        }
        if step % 8 == 4 {
            out.play(Sfx::new(Wave::Noise, 1900.0, 1100.0, 0.09, 0.2));
        }
        if step % 4 == 2 {
            out.play(Sfx::new(Wave::Noise, 6800.0, 6200.0, 0.035, 0.12));
        }
        const REST: f32 = f32::MAX;
        // Semitones from the A below middle C.
        const BASS: [f32; 16] = [0.0, REST, REST, 0.0, REST, REST, 3.0, REST, 5.0, REST, REST, 5.0, REST, 7.0, REST, 3.0];
        const TUNE: [f32; 16] = [12.0, REST, 15.0, 17.0, REST, 15.0, REST, 12.0, 17.0, REST, 19.0, REST, 22.0, 19.0, 17.0, 15.0];
        if BASS[step] != REST {
            out.play(Sfx::new(Wave::Triangle, note(BASS[step] - 24.0), note(BASS[step] - 24.0), 0.16, 0.3));
        }
        let shaking = self.players.seats.iter().filter(|seat| seat.data.out_at.is_none()).map(|seat| seat.data.meter(t)).fold(0.0, f32::max);
        if TUNE[step] != REST && shaking > 0.1 {
            out.play(Sfx::new(Wave::Square, note(TUNE[step]), note(TUNE[step]), 0.1, 0.06 + 0.12 * shaking));
        }
    }

    /// Watches one player during a red light. True when they are caught.
    ///
    /// Someone out of view cannot be watched. That costs no heart, but the
    /// time adds up in `missed` and is held back from the next green light,
    /// so there is nothing to gain by stepping out. Once back they have as
    /// long to settle as anyone has when the light turns red.
    fn watch(player: &mut Shaker, in_view: bool, t: &Tuning, dt: f32) -> bool {
        if player.out_at.is_some() {
            return false;
        }
        if !in_view || player.settling > 0.0 {
            player.missed += dt;
            player.watch = Watch::default();
            return false;
        }
        player.watch.update(&player.mover, t.still, t.proof, dt) >= 1.0 && !player.slipped
    }

    /// Takes a heart, or points, from everyone in `caught` (their seats).
    fn catch_out(&mut self, caught: &[usize], t: &Tuning, w: f32, h: f32, out: &mut Out) {
        for &i in caught {
            let seat = &mut self.players.seats[i];
            let x = seat.x;
            let player = &mut seat.data;
            (player.slipped, player.shame) = (true, 1.0);
            player.caught += 1;
            let (hx, hy, r) = player.head.unwrap_or((x, 0.4 * h, 0.08 * h));
            if player.hearts > 0 {
                player.hearts -= 1;
                if player.hearts == 0 && t.knock_out {
                    player.out_at = Some(self.clock);
                }
            } else {
                let cost = SLIP.min(player.points);
                player.points -= cost;
                self.popups.add(hx + 1.7 * r, hy - 0.4 * r, format!("-{cost:.0}"), 0xFF6B81);
            }
            // A buzzer, twice, from where they stand.
            for i in 0..2 {
                out.play_at(Sfx::new(Wave::Square, 150.0, 132.0, 0.17, 0.42).after(i as f32 * 0.19), x, w);
                out.play_at(Sfx::new(Wave::Square, 157.0, 139.0, 0.17, 0.3).after(i as f32 * 0.19), x, w);
            }
            if player.out_at.is_some() {
                for (i, step) in [-2.0, -5.0, -9.0].into_iter().enumerate() {
                    out.play_at(Sfx::new(Wave::Triangle, note(step), note(step - 1.0), 0.2, 0.3).after(0.45 + i as f32 * 0.15), x, w);
                }
            }
        }
        let slipped: Vec<_> = self.players.seats.iter().filter(|seat| seat.data.slipped).collect();
        if let Some(last) = caught.last() {
            let color = if slipped.len() == 1 { self.players.seats[*last].color() } else { PAPER };
            let names: Vec<String> = slipped.iter().map(|seat| seat.tag()).collect();
            let who = if self.players.len() == 1 { "YOU".to_string() } else { names.join(" + ") };
            self.called_out = Some((format!("{who} MOVED!"), color, 1.8));
        }
    }

    /// Finds each player among the bodies in view: seat by seat, which of
    /// them it is.
    fn seat(&mut self, input: &Input, joining: bool, w: f32) -> Vec<Option<usize>> {
        let (seen, people): (Vec<usize>, Vec<(u32, f32, f32)>) =
            input.bodies.iter().enumerate().filter_map(|(i, body)| body.center().map(|at| (i, (body.id, at.0, at.1)))).unzip();
        let hearts = tuning(self.level).hearts;
        let sitting = self.players.seat(&people, joining, input.dt.min(0.05), w, || Shaker { hearts, ..Default::default() });
        sitting.into_iter().map(|person| person.map(|i| seen[i])).collect()
    }

    fn update_round(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        let dt = input.dt.min(0.05);
        let t = tuning(self.level);
        if input.now - self.now > 0.5 && self.countdown <= 0.0 && self.light == Light::Red {
            // Back from a pause. Whoever pressed the button has been to the
            // Mac and back, so everyone has their time to stop over again.
            self.watch_from = self.shown + t.grace + lag(input);
            self.lasts = self.lasts.max(self.watch_from + t.held[0].0);
            self.players.seats.iter_mut().for_each(|seat| seat.data.watch = Watch::default());
        }
        // Newcomers join before the round starts, not in the middle of it.
        let sitting = self.seat(input, self.countdown > 0.0, w);
        let red = self.countdown <= 0.0 && self.light == Light::Red;
        for (seat, person) in self.players.seats.iter_mut().zip(&sitting) {
            let body = person.map(|i| &input.bodies[i]);
            let (in_view, away) = (seat.in_view(), seat.unseen);
            let player = &mut seat.data;
            player.mover.update(body, dt, NARROWEST * h, red);
            // Someone whose shoulders cannot be made out for a moment still has
            // a head, the size it was.
            player.head = match (body, body.and_then(party::head_of), player.head) {
                (Some(_), Some(head), _) => Some(head),
                (Some(body), None, Some((x, y, r))) => body.joint(Joint::Nose).map(|nose| (nose.0, nose.1, r)).or(Some((x, y, r))),
                _ => None,
            };
            player.shame = (player.shame - dt / 1.6).max(0.0);
            player.settling = if in_view { (player.settling - dt).max(0.0) } else if away > BLINK { t.grace + lag(input) } else { player.settling };
        }
        self.popups.update(dt, h);
        if let Some(called) = &mut self.called_out {
            called.2 -= dt;
        }
        self.called_out.take_if(|called| called.2 <= 0.0);
        if self.countdown > 0.0 {
            let before = self.countdown;
            self.countdown -= dt;
            if self.countdown.ceil() < before.ceil() && self.countdown > 0.0 {
                out.play(ui::sfx_tick());
            }
            if self.countdown <= 0.0 {
                self.players.number_from_left();
                let lasts = self.green_for(&t);
                self.show(Light::Green, lasts, out);
            }
            return;
        }
        if let Some(all_out) = &mut self.all_out {
            *all_out += dt;
        } else {
            self.clock += dt;
            self.run_light(&t, lag(input), dt, out);
            self.play_music(&t, dt, out);
            if self.light == Light::Red {
                self.red_light(&t, w, h, dt, out);
            } else {
                self.pay(&t, w, dt, out);
            }
            if !self.players.is_empty() && self.players.seats.iter().all(|seat| seat.data.out_at.is_some()) {
                self.all_out = Some(0.0);
            }
        }
        if self.clock >= t.seconds || self.all_out.is_some_and(|since| since >= FLOURISH) {
            for seat in &mut self.players.seats {
                seat.data.points += seat.data.kept_pay() as f32;
            }
            if self.players.len() >= 2 {
                self.shell.finish_versus(out);
            } else {
                let score = self.players.seats.first().map_or(0, |seat| seat.data.score());
                self.shell.finish(score, out);
            }
        }
    }

    /// Pays everyone who shakes, while the light is green or amber.
    fn pay(&mut self, t: &Tuning, w: f32, dt: f32, out: &mut Out) {
        for seat in &mut self.players.seats {
            let in_view = seat.in_view();
            let x = seat.x;
            let player = &mut seat.data;
            if !in_view || player.out_at.is_some() {
                continue;
            }
            player.owing = (player.owing - dt).max(0.0);
            let earned = player.rate(self.light, t) * dt;
            player.hardest = player.hardest.max(player.meter(t));
            let before = player.points;
            player.points += earned;
            player.fresh += earned;
            // A tick every 25 points, higher the harder they shake.
            if (player.points / 25.0).floor() > (before / 25.0).floor() {
                let pitch = note(12.0 + 12.0 * player.meter(t));
                out.play_at(Sfx::new(Wave::Sine, pitch, pitch * 1.5, 0.06, 0.16), x, w);
            }
            player.next_popup -= dt;
            if player.next_popup <= 0.0 {
                if let Some((hx, hy, r)) = player.head.filter(|_| player.fresh >= 1.0) {
                    self.popups.add(hx + 2.5 * r, hy - 0.3 * r, format!("+{:.0}", player.fresh.floor()), look::heat(player.meter(t)));
                }
                (player.fresh, player.next_popup) = (0.0, 1.0);
            }
        }
    }

    /// Watches everyone, while the light is red.
    fn red_light(&mut self, t: &Tuning, w: f32, h: f32, dt: f32, out: &mut Out) {
        if !self.watching() {
            return;
        }
        let mut caught = Vec::new();
        for (i, seat) in self.players.seats.iter_mut().enumerate() {
            let in_view = seat.in_view();
            if Self::watch(&mut seat.data, in_view, t, dt) {
                caught.push(i);
            }
        }
        if !caught.is_empty() {
            self.catch_out(&caught, t, w, h, out);
        }
    }
}

impl Game for RedLight {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        self.level = input.level;
        if self.shell.menus(input, w, h, out) {
            self.begin();
        }
        if self.shell.playing() {
            self.update_round(input, w, h, out);
        } else {
            // On the results the players' pictures follow their heads.
            let sitting = self.seat(input, false, w);
            for (seat, person) in self.players.seats.iter_mut().zip(&sitting) {
                seat.data.head = person.and_then(|i| party::head_of(&input.bodies[i]));
            }
        }
        self.now = input.now;
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, u) = (g.w, g.unit());
        let t = tuning(input.level);
        match self.shell.phase {
            Phase::Ready => {
                let last = if t.knock_out { "LOSE THEM ALL AND YOU ARE OUT".to_string() } else { format!("HEARTS YOU KEEP PAY {KEPT} EACH") };
                let rules = format!("{:.0} SECONDS   MOVE ON RED AND LOSE 1 OF {} HEARTS   {last}", t.seconds, t.hearts);
                let front = Front { title: "RED LIGHT GREEN LIGHT", tagline: "SHAKE ON GREEN TO SCORE. FREEZE ON RED.", rules: &rules };
                self.shell.draw_ready(g, input, &front);
                cover(g, w / 2.0, 150.0 * u, u * 1.25);
                let people = match input.bodies.len() {
                    0 => ("NOBODY IN VIEW YET. STAND BACK SO THE CAMERA SEES YOU.".to_string(), AMBER),
                    1 => ("1 PERSON IN VIEW. EVERYONE IN VIEW PLAYS, UP TO 4.".to_string(), GREEN),
                    n => (format!("{n} PEOPLE IN VIEW. EVERYONE IN VIEW PLAYS, UP TO 4."), GREEN),
                };
                g.text_centered(w / 2.0, 552.0 * u, 2.4 * u, &people.0, rgb(people.1, 1.0));
            }
            Phase::Playing => look::round(g, self, input),
            Phase::Over { .. } => {
                let percent = |player: &Shaker| format!("{:.0}%", player.hardest * 100.0);
                if self.players.len() >= 2 {
                    let standings: Vec<Standing> = self
                        .players
                        .seats
                        .iter()
                        .map(|seat| {
                            let player = &seat.data;
                            let hearts = match player.out_at {
                                Some(at) => format!("OUT AFTER {at:.0} SECONDS"),
                                None => format!("{} OF {} HEARTS LEFT +{}", player.hearts, t.hearts, player.kept_pay()),
                            };
                            Standing {
                                label: seat.label(),
                                color: seat.color(),
                                score: player.score(),
                                detail: format!("{hearts}   CAUGHT {}   HARDEST SHAKE {}", player.caught, percent(player)),
                                portrait: Some(player.head),
                            }
                        })
                        .collect();
                    self.shell.draw_standings(g, "RED LIGHT GREEN LIGHT   POINTS", &standings);
                    return;
                }
                let player = self.players.seats.first().map(|seat| &seat.data);
                let hearts = format!("HEARTS LEFT +{}", player.map_or(0, |p| p.kept_pay()));
                let stats = [
                    (hearts.as_str(), format!("{}/{}", player.map_or(0, |p| p.hearts), t.hearts), 0xFF6B81),
                    ("TIMES CAUGHT", player.map_or(0, |p| p.caught).to_string(), PAPER),
                    ("HARDEST SHAKE", player.map_or("0%".to_string(), percent), CYAN),
                ];
                self.shell.draw_over(g, "RED LIGHT GREEN LIGHT   ROUND OVER", player.map_or(0, |p| p.score()), stats);
            }
        }
    }

    fn camera_brightness(&self) -> f32 {
        if self.shell.playing() { 0.65 } else { 0.3 }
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

arcade_sdk::export_game!(red_light, RedLight, cover);

#[cfg(test)]
mod tests {
    use super::*;
    use arcade_sdk::Body;

    const W: f32 = 1440.0;
    const H: f32 = 900.0;
    const DT: f32 = 1.0 / 60.0;

    /// How quickly a stand-in reacts to red and stops, for each level: about
    /// as slow as someone playing at that level could be expected to be.
    fn fair(level: Level) -> Option<(f32, f32)> {
        Some(level.pick((0.85, 0.4), (0.5, 0.3), (0.3, 0.25)))
    }

    fn dancer(x: f32, energy: f32, stops: Option<(f32, f32)>) -> Dancer {
        Dancer::new(x, 380.0, 140.0, energy, stops)
    }

    /// One frame with the dancers in `away` out of view.
    fn frame(game: &mut RedLight, dancers: &mut [Dancer], away: &[usize], confirm: bool, level: Level) -> Vec<Sfx> {
        dancers.iter_mut().for_each(|d| d.step(game.light, DT));
        let bodies: Vec<Body> = dancers.iter().enumerate().filter(|(i, _)| !away.contains(i)).map(|(i, d)| d.body(i as u32 + 1)).collect();
        let mut out = Out::default();
        game.update(&Input { dt: DT, level, bodies, confirm, ..Default::default() }, W, H, &mut out);
        out.sounds
    }

    fn run(game: &mut RedLight, dancers: &mut [Dancer], away: &[usize], seconds: f32) {
        for _ in 0..(seconds / DT).round() as usize {
            let level = game.level;
            frame(game, dancers, away, false, level);
        }
    }

    /// Starts a round and runs the count down. The light is then green, and
    /// stays so until a test changes it.
    fn started(level: Level, dancers: &mut [Dancer]) -> RedLight {
        let mut game = RedLight::new(false, 5);
        frame(&mut game, dancers, &[], true, level);
        while game.countdown > 0.0 {
            frame(&mut game, dancers, &[], false, level);
        }
        assert_eq!(game.light, Light::Green);
        game.lasts = 1000.0;
        game
    }

    /// Turns the light red now, for `seconds` after anyone is watched.
    fn turn_red(game: &mut RedLight, seconds: f32) -> f32 {
        game.watch_from = tuning(game.level).grace + lag(&Input::default());
        let lasts = game.watch_from + seconds;
        game.show(Light::Red, lasts, &mut Out::default());
        lasts
    }

    /// Plays a whole round and returns the game.
    fn play(level: Level, seed: u64, dancers: &mut [Dancer]) -> RedLight {
        let mut game = RedLight::new(false, seed);
        frame(&mut game, dancers, &[], true, level);
        for _ in 0..(120.0 / DT) as usize {
            if !game.playing() {
                break;
            }
            frame(&mut game, dancers, &[], false, level);
        }
        assert!(matches!(game.shell.phase, Phase::Over { .. }), "the round never ended");
        game
    }

    #[test]
    fn nobody_scores_during_the_count_and_the_harder_someone_shakes_the_more_they_score() {
        let mut scores = Vec::new();
        for energy in [0.0, 0.5, 0.8, 1.1] {
            let mut dancers = [dancer(700.0, energy, None)];
            let mut game = started(Level::Normal, &mut dancers);
            assert_eq!(game.standings()[0].score(), 0);
            run(&mut game, &mut dancers, &[], 10.0);
            scores.push(game.standings()[0].score());
        }
        assert_eq!(scores[0], 0, "standing still pays nothing");
        assert!(scores[1] > 20 && scores[2] > 2 * scores[1] && scores[3] * 2 > scores[2] * 3, "{scores:?}");
        assert!(scores[3] < 10 * PAY as u32);
    }

    #[test]
    fn red_pays_nothing_and_amber_still_pays() {
        let mut dancers = [dancer(700.0, 1.0, None)];
        let mut game = started(Level::Normal, &mut dancers);
        run(&mut game, &mut dancers, &[], 2.0);
        game.show(Light::Amber, 1000.0, &mut Out::default());
        let before = game.standings()[0].score();
        run(&mut game, &mut dancers, &[], 1.0);
        let amber = game.standings()[0].score();
        assert!(amber > before + 10);
        turn_red(&mut game, 1.0);
        run(&mut game, &mut dancers, &[], 1.5);
        assert_eq!(game.standings()[0].score(), amber);
    }

    #[test]
    fn someone_who_never_stops_loses_one_heart_a_red_light_and_is_out_after_the_last() {
        let mut dancers = [dancer(400.0, 1.0, None), dancer(1000.0, 1.0, Some((0.3, 0.2)))];
        let mut game = started(Level::Normal, &mut dancers);
        for red in 1..=3 {
            game.lasts = 1000.0;
            run(&mut game, &mut dancers, &[], 1.5);
            let lasts = turn_red(&mut game, 4.0);
            run(&mut game, &mut dancers, &[], lasts - 0.1);
            let s = game.standings();
            assert_eq!((s[0].hearts, s[0].caught), (3 - red, red));
            assert_eq!((s[1].hearts, s[1].caught), (3, 0));
            run(&mut game, &mut dancers, &[], 0.2);
        }
        game.lasts = 1000.0;
        let score = game.standings()[0].score();
        assert!(game.standings()[0].out_at.is_some() && score > 0);
        // Out: no more points, but the one they have stay.
        run(&mut game, &mut dancers, &[], 3.0);
        assert_eq!(game.standings()[0].score(), score);
        assert!(game.playing(), "the other player is still in");
    }

    #[test]
    fn the_round_ends_early_once_everyone_is_out() {
        let game = play(Level::Normal, 3, &mut [dancer(700.0, 1.0, None)]);
        assert_eq!((game.standings()[0].hearts, game.standings()[0].caught, game.reds()), (0, 3, 3));
        assert!(game.clock() < 50.0, "{}", game.clock());
    }

    #[test]
    fn on_kids_nobody_goes_out_and_a_slip_with_no_hearts_left_costs_points() {
        let mut dancers = [dancer(700.0, 1.0, None)];
        let mut game = started(Level::Kids, &mut dancers);
        run(&mut game, &mut dancers, &[], 6.0);
        for red in 1..=6 {
            let before = game.standings()[0].score();
            let lasts = turn_red(&mut game, 2.0);
            run(&mut game, &mut dancers, &[], lasts - 0.1);
            let s = game.standings();
            assert_eq!((s[0].caught, s[0].hearts), (red, 5u32.saturating_sub(red)));
            assert_eq!(before - s[0].score(), if red == 6 { SLIP as u32 } else { 0 });
            game.show(Light::Green, 1000.0, &mut Out::default());
            run(&mut game, &mut dancers, &[], 0.1);
        }
        assert!(game.playing() && game.standings()[0].out_at.is_none());
        // Points never go below nothing.
        game.players.seats[0].data.points = 20.0;
        let lasts = turn_red(&mut game, 2.0);
        run(&mut game, &mut dancers, &[], lasts - 0.1);
        assert_eq!(game.standings()[0].score(), 0);
        // A whole round of it lasts its time.
        let game = play(Level::Kids, 4, &mut [dancer(700.0, 1.0, None)]);
        assert!(game.clock() >= 60.0 && game.standings()[0].score() > 0);
    }

    #[test]
    fn someone_who_dances_and_freezes_keeps_every_heart_whatever_the_camera_does() {
        for level in Level::ALL {
            let mut reds = 0;
            for seed in 1..=25 {
                let mut dancers = [dancer(400.0, 1.1, fair(level)).seeded(seed), dancer(1000.0, 0.7, fair(level)).seeded(seed + 100)];
                dancers[1].noise = 2.0;
                let game = play(level, seed, &mut dancers);
                for (i, player) in game.standings().into_iter().enumerate() {
                    assert_eq!(player.caught, 0, "{level:?}, seed {seed}, player {}", i + 1);
                    assert!(player.score() > 100);
                }
                assert!(game.clock() >= 60.0);
                reds += game.reds();
            }
            // Lights enough for that to mean something.
            assert!(reds >= 25 * 4, "{level:?}: {reds} red lights in 25 rounds");
        }
    }

    #[test]
    fn moving_while_there_is_still_time_to_stop_costs_nothing() {
        for level in Level::ALL {
            let grace = tuning(level).grace;
            for (stops_after, caught) in [(grace - 0.05, 0), (grace + 1.0, 1)] {
                let mut dancers = [dancer(700.0, 1.0, Some((stops_after, 0.0)))];
                let mut game = started(level, &mut dancers);
                run(&mut game, &mut dancers, &[], 2.0);
                let lasts = turn_red(&mut game, 3.0);
                run(&mut game, &mut dancers, &[], lasts - 0.05);
                assert_eq!(game.standings()[0].caught, caught, "{level:?}, stopping dead after {stops_after} s");
            }
        }
    }

    #[test]
    fn stepping_out_of_view_on_red_costs_no_heart_and_that_much_of_the_next_green() {
        let mut dancers = [dancer(400.0, 1.0, None), dancer(1000.0, 1.0, Some((0.3, 0.2)))];
        let mut game = started(Level::Normal, &mut dancers);
        run(&mut game, &mut dancers, &[], 2.0);
        turn_red(&mut game, 2.0);
        run(&mut game, &mut dancers, &[], 0.2);
        let lasts = game.lasts;
        run(&mut game, &mut dancers, &[0], lasts - 0.2 + 0.1);
        assert_eq!(game.light, Light::Green);
        game.lasts = 1000.0;
        let s = game.standings();
        assert_eq!((s[0].caught, s[1].caught), (0, 0));
        assert!((s[0].owing - 2.0).abs() < 0.1 && s[1].owing == 0.0, "owing {}", s[0].owing);
        // Staying away does not pay it off. Two seconds back in view does.
        let score = s[0].score();
        run(&mut game, &mut dancers, &[0], 3.0);
        run(&mut game, &mut dancers, &[], 1.8);
        assert_eq!(game.standings()[0].score(), score);
        run(&mut game, &mut dancers, &[], 2.0);
        assert!(game.standings()[0].score() > score + 20);
    }

    #[test]
    fn walking_back_in_on_red_gets_time_to_settle_first() {
        let mut dancers = [dancer(700.0, 1.0, None)];
        let mut game = started(Level::Normal, &mut dancers);
        run(&mut game, &mut dancers, &[], 1.0);
        turn_red(&mut game, 10.0);
        run(&mut game, &mut dancers, &[0], 2.0);
        // Back, and still moving: nothing yet, and then it counts.
        run(&mut game, &mut dancers, &[], GRACE);
        assert_eq!(game.standings()[0].caught, 0);
        run(&mut game, &mut dancers, &[], 1.0);
        assert_eq!(game.standings()[0].caught, 1);
    }

    #[test]
    fn coming_back_from_a_pause_on_red_gives_everyone_time_to_stop_again() {
        for paused in [false, true] {
            let mut dancers = [dancer(700.0, 1.0, Some((0.3, 0.2)))];
            let mut game = started(Level::Normal, &mut dancers);
            run(&mut game, &mut dancers, &[], 1.0);
            let lasts = turn_red(&mut game, 2.0);
            run(&mut game, &mut dancers, &[], lasts - 0.5);
            // They walk back to their place, for a second.
            for i in 0..60 {
                dancers[0].step(Light::Green, DT);
                let now = if paused { 30.0 } else { 0.0 } + i as f64 * DT as f64;
                game.update(&Input { now, dt: DT, bodies: vec![dancers[0].body(1)], ..Default::default() }, W, H, &mut Out::default());
                if !paused {
                    game.lasts = 1000.0;
                }
            }
            assert_eq!(game.light, Light::Red);
            assert_eq!(game.standings()[0].caught, if paused { 0 } else { 1 });
        }
    }

    #[test]
    fn hearts_kept_pay_at_the_end_so_minding_the_lights_beats_ignoring_them() {
        for level in Level::ALL {
            for seed in [11, 12, 13] {
                let careful = play(level, seed, &mut [dancer(700.0, 1.0, fair(level))]);
                let careless = play(level, seed, &mut [dancer(700.0, 1.0, None)]);
                let (a, b) = (careful.standings()[0].score(), careless.standings()[0].score());
                assert!(a > b, "{level:?}, seed {seed}: {a} against {b}");
            }
        }
    }

    #[test]
    fn a_player_the_camera_loses_for_a_moment_on_red_owes_nothing() {
        let mut dancers = [dancer(700.0, 1.0, Some((0.3, 0.2)))];
        let mut game = started(Level::Normal, &mut dancers);
        run(&mut game, &mut dancers, &[], 1.0);
        turn_red(&mut game, 3.0);
        run(&mut game, &mut dancers, &[], 2.0);
        run(&mut game, &mut dancers, &[0], 0.25);
        while game.light == Light::Red {
            run(&mut game, &mut dancers, &[], DT);
        }
        let player = game.standings()[0];
        assert!(player.caught == 0 && player.owing == 0.0 && player.settling == 0.0);
    }

    #[test]
    fn the_lights_keep_to_their_ranges_get_quicker_and_end_on_green() {
        for level in Level::ALL {
            let t = tuning(level);
            let (mut early, mut late) = (Vec::new(), Vec::new());
            let mut skipped = 0;
            for seed in 1..=40u64 {
                let mut dancers = [dancer(700.0, 0.0, Some((0.0, 0.0)))];
                let mut game = RedLight::new(false, seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                frame(&mut game, &mut dancers, &[], true, level);
                let (mut last, mut changes) = (Light::Red, Vec::new());
                while game.playing() {
                    frame(&mut game, &mut dancers, &[], false, level);
                    if game.countdown <= 0.0 && game.light != last {
                        changes.push((game.clock, game.light));
                        last = game.light;
                    }
                }
                assert_eq!(last, Light::Green, "{level:?}: the round ended on {last:?}");
                assert!(t.seconds - changes.last().unwrap().0 >= LAST_DASH - 0.1);
                for pair in changes.windows(2) {
                    let ((from, light), (to, next)) = (pair[0], pair[1]);
                    let (lasted, k) = (to - from, from / t.seconds);
                    match light {
                        Light::Green => {
                            assert!(lasted > t.green[1].0 - 0.1 && lasted < t.green[0].1 + 0.1, "green for {lasted}");
                            if k < 0.3 { early.push(lasted) } else if k > 0.6 { late.push(lasted) }
                            skipped += (next == Light::Red) as u32;
                        }
                        Light::Amber => assert!(next == Light::Red && lasted > SHORTEST_AMBER - 0.05 && lasted < t.amber.0 + 0.1),
                        Light::Red => assert!(next == Light::Green && lasted > t.grace + t.held[0].0),
                    }
                }
            }
            let average = |list: &[f32]| list.iter().sum::<f32>() / list.len() as f32;
            assert!(average(&late) < average(&early) - 0.4, "{level:?}: {} then {}", average(&early), average(&late));
            let spread = early.iter().copied().fold(0.0, f32::max) - early.iter().copied().fold(f32::MAX, f32::min);
            assert!(spread > 1.5, "{level:?}: greens are all about the same length");
            // Red comes without warning only on Advanced.
            assert_eq!(skipped > 0, level == Level::Advanced);
        }
    }

    #[test]
    fn a_caught_player_is_called_out_with_a_buzz_from_their_side() {
        let mut dancers = [dancer(200.0, 1.0, Some((0.3, 0.2))), dancer(1200.0, 1.0, None)];
        let mut game = started(Level::Normal, &mut dancers);
        run(&mut game, &mut dancers, &[], 1.0);
        turn_red(&mut game, 3.0);
        while game.standings()[1].caught == 0 {
            assert!(game.light == Light::Red, "never caught");
            let sounds = frame(&mut game, &mut dancers, &[], false, Level::Normal);
            let buzzes = sounds.iter().filter(|sfx| sfx.wave == Wave::Square && sfx.pan > 0.3).count();
            assert_eq!(buzzes > 0, game.standings()[1].caught == 1);
        }
        assert_eq!(game.called_out.as_ref().unwrap().0, "P2 MOVED!");
    }

    #[test]
    fn music_plays_on_green_and_stops_on_red() {
        let mut dancers = [dancer(700.0, 1.0, Some((0.2, 0.1)))];
        let mut game = started(Level::Normal, &mut dancers);
        let count = |game: &mut RedLight, dancers: &mut [Dancer]| (0..120).map(|_| frame(game, dancers, &[], false, Level::Normal).len()).sum::<usize>();
        let green = count(&mut game, &mut dancers);
        turn_red(&mut game, 5.0);
        let red = count(&mut game, &mut dancers);
        assert!(green > 25 && red < green / 5, "{green} sounds in 2 seconds of green, {red} of red");
    }

    #[test]
    fn four_play_at_once_numbered_from_the_left() {
        let mut dancers = [dancer(1200.0, 1.2, fair(Level::Normal)), dancer(200.0, 0.4, fair(Level::Normal)), dancer(850.0, 0.7, fair(Level::Normal)), dancer(530.0, 1.0, None)];
        let game = play(Level::Normal, 9, &mut dancers);
        let s = game.standings();
        assert_eq!(s.len(), 4);
        // From the left: the lazy one, the one who never stops, then two
        // who do as they should, the second livelier.
        assert!(s[1].out_at.is_some() && s.iter().filter(|p| p.caught > 0).count() == 1);
        assert!(s[3].score() > s[2].score() && s[2].score() > s[0].score());
    }

    #[test]
    fn kids_is_more_forgiving_and_advanced_less() {
        let (k, n, a) = (tuning(Level::Kids), tuning(Level::Normal), tuning(Level::Advanced));
        assert!(k.hearts > n.hearts && !k.knock_out && n.knock_out && a.knock_out);
        assert!(k.full < n.full && n.full < a.full);
        assert!(k.grace > n.grace && n.grace > a.grace && k.still > n.still && n.still > a.still && k.proof > n.proof && n.proof > a.proof);
        assert!(k.amber.1 > n.amber.0 && n.amber.1 >= a.amber.0);
        for t in [k, n, a] {
            // Longer than one misread joint can seem to move.
            assert!(t.proof > movement::SPAN + 1.0 / 30.0 && t.grace > 0.5);
        }
    }
}

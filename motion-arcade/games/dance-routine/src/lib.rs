//! Dance Routine: toy dancers ride a record round to a ring of light, each in
//! a pose, and land on it on a downbeat of the song. Be in the pose when it
//! lands.
//!
//! The song is any that the player has added with a YouTube link, or the
//! tune the app makes itself. The host fetches it, finds its beats and plays
//! it; see `arcade_sdk::music`. `routine.rs` makes a dance for it: a few easy
//! poses, the same again, a few more, then all of them together. `setup.rs`
//! is the screen a grown-up adds and checks a song on, and `stage.rs` draws
//! the round.
//!
//! Everyone in view dances, up to four. Each pose is judged by
//! `arcade_sdk::poses`, over a stretch of time round its beat, and on what
//! the camera saw then: the picture is a tenth of a second old when it gets
//! here, and so is everyone in it. A pose that is missed costs nothing.

mod dancer;
mod routine;
mod setup;
mod stage;

use std::sync::Arc;

use arcade_sdk::music::{Ask, Job, Song};
use arcade_sdk::party::{self, Roster, Spot};
use arcade_sdk::poses::{Leniency, Limbs, Pose, Steadiness, judge, legs_in_view};
use arcade_sdk::ui::{self, AMBER, CYAN, GREEN, PAPER, Phase, Popups, Shell, Standing};
use arcade_sdk::{Body, Button, Game, Input, Level, Out, Pointer, Sfx, Shapes, Wave, device};

pub use dancer::Dancer;
pub use routine::{Call, Routine, Slot};
use setup::{Choice, Setup};

/// Every pose in time and copied exactly is worth this, whatever the song.
pub const FULL_SCORE: u32 = 5000;
/// What any pose that counts is worth, as a share of a flawless one. How
/// closely it was copied and how near the beat it was add the rest.
const FOR_THE_POSE: f32 = 0.35;
const FOR_THE_SHAPE: f32 = 0.35;
const FOR_THE_TIME: f32 = 0.3;
/// Each pose in a row makes the next one worth this much more, up to this
/// many of them.
const STREAK_BONUS: f32 = 0.05;
const STREAK_MOST: u32 = 10;
/// A pose counts only while the limbs are, on average, within this many
/// degrees of where they have been pointing lately. Somebody waving their
/// arms about goes through the pose, but does not stop in it.
const STEADY: f32 = 12.0;
/// A pose may slip for this long and still be the same try at it.
const SLIP: f32 = 0.08;
/// Once they have it, this much longer shows how closely they copy it.
const SETTLE: f32 = 0.05;
/// The camera's delay is allowed for, up to this many seconds.
const MOST_DELAY: f64 = 0.25;
/// Each picture is used until the next one comes, so on average it is this
/// much older than when it got here: half of a thirtieth of a second.
const BETWEEN_PICTURES: f64 = 0.017;
/// Sounds on the beat are asked for this far ahead, in seconds.
const AHEAD: f64 = 0.25;
/// How many beats ahead of its own a pose appears on the record.
const IN_SIGHT: usize = 8;

/// The numbers that differ between the difficulty levels.
pub struct Tuning {
    /// At least this many seconds from one pose to the next.
    pub gap: f64,
    /// How much of a song a round uses, in seconds.
    pub seconds: f32,
    /// How many poses are new at a time.
    pub new_poses: usize,
    /// A pose counts for somebody who gets to it no more than `late` seconds
    /// after its beat, or was in it until no more than `early` before. It is
    /// in time within `spot_on` seconds of the beat.
    pub early: f64,
    pub late: f64,
    pub spot_on: f64,
    /// How long it must be held within that.
    pub hold: f32,
    pub leniency: Leniency,
}

pub fn tuning(level: Level) -> Tuning {
    let leniency = Leniency::at(level);
    level.pick(
        Tuning { gap: 3.0, seconds: 90.0, new_poses: 2, early: 0.35, late: 0.85, spot_on: 0.22, hold: 0.22, leniency },
        Tuning { gap: 1.8, seconds: 105.0, new_poses: 4, early: 0.28, late: 0.6, spot_on: 0.14, hold: 0.2, leniency },
        Tuning { gap: 1.2, seconds: 120.0, new_poses: 4, early: 0.2, late: 0.4, spot_on: 0.08, hold: 0.15, leniency },
    )
}

impl Tuning {
    /// How well timed a pose is at `off` seconds from its beat: 1 on it, down
    /// to 0 at the ends of the time in which it counts.
    fn timing(&self, off: f64) -> f32 {
        let room = if off < 0.0 { self.early } else { self.late };
        ((room - off.abs()) / (room - self.spot_on)).clamp(0.0, 1.0) as f32
    }

    /// When a pose is over, in seconds after its beat: someone who got to it
    /// at the last moment still has to show that they are holding it.
    fn over(&self) -> f64 {
        self.late + self.hold as f64 + 0.1
    }
}

/// How good a pose was, as a share of a flawless one.
fn quality(closeness: f32, timing: f32) -> f32 {
    // Half way is the least that matches, and nobody is ever exact.
    let shape = ((closeness - 0.5) / 0.4).clamp(0.0, 1.0);
    FOR_THE_POSE + FOR_THE_SHAPE * shape + FOR_THE_TIME * timing
}

/// What a pose is worth with this many in a row before it.
fn worth(streak: u32) -> f32 {
    1.0 + STREAK_BONUS * streak.min(STREAK_MOST) as f32
}

/// The points for a pose of this quality, in a dance of `poses`.
fn points(quality: f32, streak: u32, poses: usize) -> f32 {
    let all: f32 = (0..poses as u32).map(worth).sum();
    FULL_SCORE as f32 * quality * worth(streak) / all.max(1.0)
}

/// How good a pose was, in a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Praise {
    Nice,
    Groovy,
    Dazzling,
}

impl Praise {
    /// The best word is for a pose that is close and in time both.
    fn of(done: &Try) -> Praise {
        match done.quality() {
            q if q >= 0.88 && done.timing >= 0.9 => Praise::Dazzling,
            q if q >= 0.7 => Praise::Groovy,
            _ => Praise::Nice,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Praise::Nice => "NICE",
            Praise::Groovy => "GROOVY",
            Praise::Dazzling => "DAZZLING",
        }
    }

    fn color(self) -> u32 {
        match self {
            Praise::Nice => GREEN,
            Praise::Groovy => CYAN,
            Praise::Dazzling => AMBER,
        }
    }
}

/// One go at a pose: a stretch of time spent in it.
#[derive(Clone, Copy, Default)]
struct Try {
    /// How long it has been held, and how long it has slipped for since.
    held: f32,
    slipped: f32,
    closeness: f32,
    /// The best it has been timed, from when they got near enough to it, and
    /// when that was, in seconds from the beat.
    timing: f32,
    began: Option<f64>,
}

impl Try {
    fn quality(&self) -> f32 {
        quality(self.closeness, self.timing)
    }
}

/// What the game keeps for each player.
#[derive(Default)]
pub struct Player {
    points: f32,
    pub hits: u32,
    pub dazzling: u32,
    pub streak: u32,
    pub best_streak: u32,
    /// The go at the coming pose they are in the middle of, and the best one
    /// that was held for long enough.
    now: Try,
    best: Option<Try>,
    /// They have been given the coming pose.
    landed: bool,
    /// Poses that landed while they were in view.
    present: u32,
    /// When they got to each pose, in seconds from its beat.
    arrivals: Vec<f64>,
    steadiness: Steadiness,
    head: Option<Spot>,
    /// They are in the coming pose now, eased from 0 to 1.
    in_pose: f32,
    /// 1 when a pose is given, fading to 0.
    glow: f32,
}

impl Player {
    pub fn score(&self) -> u32 {
        self.points.round() as u32
    }

    /// Takes in how they are in one frame, `off` seconds from the beat.
    fn try_pose(&mut self, body: &Body, pose: &Pose, t: &Tuning, off: f64, dt: f32) {
        // With the feet out of sight, the arms are enough.
        let arms_only = Pose { name: pose.name, arms: pose.arms, legs: None };
        let pose = if legs_in_view(body) { pose } else { &arms_only };
        let judged = judge(body, pose, &t.leniency);
        let still = self.steadiness.turned(body, pose, dt) <= STEADY;
        self.in_pose += ((judged.matches && still) as u8 as f32 - self.in_pose) * (dt * 12.0).min(1.0);
        if self.landed || off < -t.early || off > t.over() {
            return;
        }
        if judged.matches && (self.now.began.is_some() || off <= t.late) {
            self.now.began = self.now.began.or(Some(off));
            self.now.slipped = 0.0;
            self.now.timing = self.now.timing.max(t.timing(off));
            if still {
                self.now.held += dt;
                self.now.closeness = self.now.closeness.max(judged.closeness);
            }
            if self.now.held >= t.hold && self.best.is_none_or(|best| self.now.quality() >= best.quality()) {
                self.best = Some(self.now);
            }
        } else if judged.seen {
            self.now.slipped += dt;
            if self.now.slipped > SLIP {
                self.now = Try::default();
            }
        }
    }

    /// The go they are to be given the pose for, once that is settled.
    fn settled(&self, t: &Tuning, off: f64) -> Option<Try> {
        self.best.filter(|_| !self.landed && off >= 0.0 && (off > t.over() || self.now.held >= t.hold + SETTLE))
    }

    fn on_to_the_next(&mut self) {
        if !self.landed {
            self.streak = 0;
        }
        (self.now, self.best, self.landed) = (Try::default(), None, false);
    }
}

/// A dance being danced.
struct Round {
    song: Arc<Song>,
    plan: Routine,
    /// The song has been heard to start.
    begun: bool,
    /// The place in the song being heard, in seconds.
    at: f64,
    /// The pose that lands next, or landed a moment ago.
    next: usize,
    /// The pose shown for each place in the dance, as far as they have
    /// appeared.
    shown: Vec<&'static Pose>,
    /// Whether each step is danced with its legs, once it has been shown.
    with_legs: Vec<Option<bool>>,
    /// How much of the last second or so everyone's feet were in view.
    feet: f32,
    /// The next beat to ask for a sound on.
    cued: usize,
    /// 1 when a pose lands on the mark, fading to 0.
    flash: f32,
    /// 1 when someone is given a pose, fading to 0.
    cheer: f32,
}

impl Round {
    fn new(song: Arc<Song>, plan: Routine) -> Self {
        let cued = song.beats.beats.partition_point(|&beat| beat < plan.from + 0.05);
        let (at, with_legs) = (plan.from, vec![None; plan.steps.len()]);
        Self { song, plan, begun: false, at, next: 0, shown: Vec::new(), with_legs, feet: 0.0, cued, flash: 0.0, cheer: 0.0 }
    }

    /// When a place in the dance lands, in seconds into the song.
    fn time(&self, slot: usize) -> Option<f64> {
        self.plan.slots.get(slot).map(|slot| self.song.beats.beats[slot.beat])
    }

    /// Settles which pose each place shows, as it comes into sight: one that
    /// uses the legs only while everyone's feet can be seen. A step shown
    /// without them once stays that way, so that it is the same each time.
    fn show_more(&mut self) {
        let beat = self.song.beats.beat_at(self.at);
        while let Some(slot) = self.plan.slots.get(self.shown.len()) {
            if self.shown.len() > self.next && slot.beat as f64 > beat + IN_SIGHT as f64 + 0.5 {
                break;
            }
            let legs = self.with_legs[slot.step].unwrap_or(true) && self.feet > 0.7;
            self.with_legs[slot.step] = Some(legs);
            let step = self.plan.steps[slot.step];
            self.shown.push(if legs { step.pose } else { step.without_legs });
        }
    }

    /// Asks for the sounds on the beats just ahead: a count to each pose, and
    /// a clap as it lands.
    fn cue(&mut self, out: &mut Out) {
        while let Some(&time) = self.song.beats.beats.get(self.cued).filter(|&&time| time < self.at + AHEAD) {
            let beat = self.cued;
            self.cued += 1;
            match self.beats_to_landing(beat) {
                Some(0) => out.cue(time, Sfx::new(Wave::Noise, 2600.0, 1500.0, 0.09, 0.3)),
                Some(left @ 1..=3) => {
                    let pitch = [880.0, 740.0, 660.0][left - 1];
                    out.cue(time, Sfx::new(Wave::Sine, pitch, pitch, 0.06, 0.2));
                }
                _ => {}
            }
        }
    }

    /// How many beats this one is from the next pose to land, if one is to.
    fn beats_to_landing(&self, beat: usize) -> Option<usize> {
        let slot = self.plan.slots.partition_point(|slot| slot.beat < beat);
        self.plan.slots.get(slot).map(|slot| slot.beat - beat)
    }
}

pub struct DanceRoutine {
    level: Level,
    shell: Shell,
    setup: Setup,
    /// On the results screen, back to the songs.
    change: Button,
    round: Option<Round>,
    players: Roster<Player>,
    popups: Popups,
    sparks: stage::Sparks,
}

impl DanceRoutine {
    /// With `saved` false, scores are not read from or written to disk.
    pub fn new(saved: bool, seed: u64) -> Self {
        Self {
            level: Level::Normal,
            shell: Shell::new("dance-routine", saved),
            setup: Setup::default(),
            change: Button::new(),
            round: None,
            players: Roster::new(),
            popups: Popups::default(),
            sparks: stage::Sparks::new(seed),
        }
    }

    fn begin(&mut self) {
        self.round = None;
        self.players.clear();
        self.popups.clear();
        self.sparks.clear();
    }

    /// For the test bot: the poses to come and the last ones to land, and
    /// when each lands, in seconds into the song.
    pub fn poses(&self) -> Vec<(f64, Limbs)> {
        let Some(round) = &self.round else { return Vec::new() };
        round.shown.iter().enumerate().filter_map(|(i, pose)| Some((round.time(i)?, pose.limbs()))).collect()
    }

    /// For the test bot: which pose is on the mark, and whether it landed
    /// there in this very frame.
    pub fn on_the_mark(&self) -> Option<(usize, bool)> {
        self.round.as_ref().map(|round| (round.next, round.flash == 1.0))
    }

    /// For the test bot: the dance, once the round has begun.
    pub fn plan(&self) -> Option<&Routine> {
        self.round.as_ref().map(|round| &round.plan)
    }

    /// For the test bot: what is called out now.
    pub fn call(&self) -> Option<Call> {
        let round = self.round.as_ref()?;
        round.plan.slots.get(round.next).map(|slot| round.plan.calls[slot.phrase])
    }

    /// For the test bot: each player's (score, poses hit, best streak), by number.
    pub fn standings(&self) -> Vec<(u32, u32, u32)> {
        self.players.seats.iter().map(|seat| (seat.data.score(), seat.data.hits, seat.data.best_streak)).collect()
    }

    /// For the test bot: a button on the set-up screen, by its label.
    pub fn setup_button(&self, label: &str) -> Option<(f32, f32)> {
        self.setup.button(label)
    }

    /// For the test bot: how long the camera took, on average, to show each
    /// player get to a pose, in seconds after its beat.
    pub fn arrivals(&self) -> Vec<Option<f64>> {
        self.players.seats.iter().map(|seat| mean(&seat.data.arrivals)).collect()
    }

    fn update_round(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        let dt = input.dt.min(0.05);
        let t = tuning(self.level);
        let Some(round) = &mut self.round else {
            // The song may still be loading.
            match (&input.music.song, &input.music.job) {
                (_, Job::Failed(_)) => self.shell.phase = Phase::Ready,
                (Some(song), Job::None) => match Routine::new(song, self.level, &t) {
                    Some(plan) => {
                        out.ask(Ask::Play { from: plan.from, until: plan.until, fade: plan.fade });
                        self.round = Some(Round::new(song.clone(), plan));
                    }
                    None => {
                        self.setup.cannot_dance_to_it();
                        self.shell.phase = Phase::Ready;
                    }
                },
                _ => {}
            }
            return;
        };
        if input.music.playing {
            (round.begun, round.at) = (true, input.music.at);
        } else if round.begun {
            return self.finish(out);
        }

        // Whoever comes into view while the first poses are shown joins in.
        let joining = round.next < routine::PHRASE;
        let seen = self.players.seat_bodies(&input.bodies, joining, dt, w, Player::default);
        let feet = seen.iter().any(Option::is_some) && seen.iter().flatten().all(|body| legs_in_view(body));
        round.feet += (feet as u8 as f32 - round.feet) * dt.min(1.0);
        round.show_more();
        round.cue(out);

        // What the camera shows now happened a moment ago.
        let delay = (input.latency_ms as f64 / 1000.0 + BETWEEN_PICTURES).clamp(0.0, MOST_DELAY);
        let landing = round.time(round.next);
        let off = landing.map_or(f64::NEG_INFINITY, |time| round.at - delay - time);
        let before = round.flash;
        round.flash = (round.flash - dt * 1.6).max(0.0);
        round.cheer = (round.cheer - dt * 2.0).max(0.0);
        let poses = round.plan.slots.len();
        let (big, small) = (stage::screen(w, h), word_size(self.players.len()));
        for (seat, body) in self.players.seats.iter_mut().zip(&seen) {
            let player = &mut seat.data;
            player.glow = (player.glow - dt * 1.8).max(0.0);
            player.head = body.and_then(party::head_of);
            let Some(&pose) = round.shown.get(round.next).filter(|_| landing.is_some()) else { continue };
            match body {
                Some(body) => player.try_pose(body, pose, &t, off, dt),
                None => player.in_pose = 0.0,
            }
            let Some(done) = player.settled(&t, off) else { continue };
            let quality = done.quality();
            let (praise, gained) = (Praise::of(&done), points(quality, player.streak, poses));
            player.points += gained;
            player.landed = true;
            player.hits += 1;
            player.dazzling += (praise == Praise::Dazzling) as u32;
            player.streak += 1;
            player.best_streak = player.best_streak.max(player.streak);
            player.arrivals.extend(done.began);
            (player.glow, round.cheer) = (1.0, 1.0);
            // On the big screen, below their face and their run of poses.
            let (step, below) = (small * h / 900.0, 46.0 * h / 900.0);
            let (x, y) = player.head.map_or((seat.x, seat.y), |head| (head.0, head.1 + head.2));
            let (left, top) = big.at((x, y));
            let top = top + below;
            self.popups.add(left, top + 70.0 * step, praise.word(), praise.color());
            self.popups.add(left, top + 112.0 * step, format!("+{gained:.0}"), PAPER);
            if done.timing < 0.4 {
                let late = done.began.is_some_and(|began| began > 0.0);
                self.popups.add(left, top + 162.0 * step, if late { "A BIT LATE" } else { "A BIT EARLY" }, PAPER);
            }
            let top = big.at((x, player.head.map_or(y, |head| head.1 - head.2))).1;
            self.sparks.burst(left, top, [6, 12, 24][praise as usize], praise.color(), h);
            // Not a note: whatever key the song is in, it would clash.
            out.play_at(Sfx::new(Wave::Noise, 5000.0, 9000.0, 0.07, 0.16), x, w);
            if praise == Praise::Dazzling {
                out.play_at(Sfx::new(Wave::Sine, 1200.0, 2600.0, 0.16, 0.12), x, w);
            }
        }
        if landing.is_some_and(|time| round.at >= time && round.at - time < 0.2) && before == 0.0 {
            round.flash = 1.0;
            if round.next == 0 {
                self.players.number_from_left();
            }
        }
        // On to the next one, once everybody has had their chance at this.
        let everyone = !self.players.is_empty() && self.players.seats.iter().all(|seat| seat.data.landed);
        if off > t.over() || everyone && off > 0.35 {
            round.next += 1;
            for seat in &mut self.players.seats {
                seat.data.present += seat.in_view() as u32;
                seat.data.on_to_the_next();
            }
        }
    }

    fn finish(&mut self, out: &mut Out) {
        // Somebody who only walked past is not a player.
        let poses = self.round.as_ref().map_or(0, |round| round.plan.slots.len()) as u32;
        let a_player = |player: &Player| player.hits > 0 || player.present * 3 > poses;
        if self.players.seats.iter().any(|seat| a_player(&seat.data)) {
            self.players.seats.retain(|seat| a_player(&seat.data));
        }
        if self.players.len() >= 2 {
            self.shell.finish_versus(out);
        } else {
            let score = self.players.seats.first().map_or(0, |seat| seat.data.score());
            self.shell.finish(score, out);
        }
    }

    fn draw_results(&self, g: &mut Shapes) {
        let poses = self.round.as_ref().map_or(0, |round| round.plan.slots.len());
        let u = g.unit();
        if self.players.len() >= 2 {
            let standings: Vec<Standing> = self
                .players
                .seats
                .iter()
                .map(|seat| Standing {
                    label: seat.label(),
                    color: seat.color(),
                    score: seat.data.score(),
                    detail: format!("{} OF {poses} POSES   {} DAZZLING   BEST STREAK {}", seat.data.hits, seat.data.dazzling, seat.data.best_streak),
                    portrait: Some(seat.data.head),
                })
                .collect();
            self.shell.draw_standings(g, "DANCE ROUTINE   FINAL SCORES", &standings);
        } else {
            let nobody = Player::default();
            let player = self.players.seats.first().map_or(&nobody, |seat| &seat.data);
            let stats = [
                ("POSES HIT", format!("{}/{poses}", player.hits), PAPER),
                ("DAZZLING", player.dazzling.to_string(), AMBER),
                ("BEST STREAK", player.best_streak.to_string(), PAPER),
            ];
            self.shell.draw_over(g, "DANCE ROUTINE   ROUND OVER", player.score(), stats);
            if let Some(mean) = mean(&player.arrivals) {
                let side = if mean < 0.0 { "BEFORE" } else { "AFTER" };
                let text = format!("ON AVERAGE YOU GOT TO THE POSE {:.1} SECONDS {side} THE BEAT", mean.abs());
                g.text(ui::left_edge(g.w, g.h), 552.0 * u, 2.2 * u, &text, arcade_sdk::rgb(ui::MUTED, 1.0));
            }
        }
        if !device::touch() {
            self.change.draw_quiet(g, "SONGS");
        }
    }
}

/// How large the words on the big screen are with this many dancers side by
/// side on it.
fn word_size(players: usize) -> f32 {
    if players > 2 { 0.6 } else { 0.85 }
}

fn mean(of: &[f64]) -> Option<f64> {
    (!of.is_empty()).then(|| of.iter().sum::<f64>() / of.len() as f64)
}

impl Game for DanceRoutine {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        self.level = input.level;
        let u = h / 900.0;
        self.popups.update(input.dt, h);
        self.sparks.update(input.dt, h);
        match self.shell.phase {
            Phase::Ready => {
                self.shell.scores.at(input.level);
                match self.setup.update(input, w, h, out) {
                    Choice::None => {}
                    Choice::Start => {
                        self.shell.phase = Phase::Playing;
                        out.sounds.extend(ui::sfx_select());
                        self.begin();
                    }
                    Choice::Leave => {
                        out.leave = true;
                        out.sounds.extend(ui::sfx_select());
                    }
                }
            }
            Phase::Over { .. } => {
                // There are no songs to choose from where none can be added.
                if !device::touch() {
                    self.change.place(ui::left_edge(w, h) + 728.0 * u, 620.0 * u, 260.0 * u, 110.0 * u);
                }
                if self.shell.menus(input, w, h, out) {
                    self.begin();
                } else if self.change.update(input) || input.typed == Some('s') {
                    out.sounds.extend(ui::sfx_select());
                    self.shell.phase = Phase::Ready;
                }
            }
            Phase::Playing => {}
        }
        if self.shell.playing() {
            self.update_round(input, w, h, out);
        }
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        match self.shell.phase {
            Phase::Ready => self.setup.draw(g, input, self.shell.scores.best()),
            Phase::Playing => match &self.round {
                Some(round) => {
                    stage::draw(g, input, round, &self.players);
                    self.sparks.draw(g);
                    self.popups.draw_sized(g, word_size(self.players.len()));
                }
                None => stage::draw_waiting(g, input),
            },
            Phase::Over { .. } => {
                stage::draw_empty(g, 0.0, input.now);
                self.draw_results(g);
            }
        }
    }

    fn camera_brightness(&self) -> f32 {
        0.25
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

pub use stage::cover;

arcade_sdk::export_game!(dance_routine, DanceRoutine, cover);

#[cfg(test)]
mod tests;

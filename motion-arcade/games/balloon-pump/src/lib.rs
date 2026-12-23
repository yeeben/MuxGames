//! Balloon Pump: run on the spot, and every step pumps up your balloon.
//!
//! The host tracks every body the camera can see, and everyone in view
//! plays, up to four. Each player has a foot pump and a balloon with their
//! own face on it. Every step they run on the spot is one push of the pump,
//! and the balloon grows a little. The first to fill their balloon wins. If
//! nobody has by the time the clock runs out, the fullest balloon wins.
//!
//! Steps are read from the knees when the camera sees them, and from the
//! bounce of the shoulders when it does not (see `arcade_sdk::steps`).

use arcade_sdk::party::{self, Roster, Seat, Spot};
use arcade_sdk::steps::Stepper;
use arcade_sdk::ui::{self, AMBER, DIM, Front, GREEN, MUTED, PANEL, PAPER, Phase, Shell, Standing};
use arcade_sdk::{Game, Input, Level, Out, Pointer, Sfx, Shapes, Wave, note, rgb};

/// How many steps fill a balloon, and how long a round may last.
pub const PUMPS: u32 = 50;
pub const ROUND_SECONDS: f32 = 60.0;
/// How far the shoulders must bounce for a step read from them, in shoulder
/// widths.
pub const BOUNCE: f32 = 0.05;
/// The count before the race, and how long the winner's balloon is shown
/// off before the results.
const COUNTDOWN: f32 = 3.0;
const FLOURISH: f32 = 1.6;

/// The numbers that differ between the difficulty levels.
pub struct Tuning {
    pub pumps: u32,
    pub seconds: f32,
    pub bounce: f32,
}

pub fn tuning(level: Level) -> Tuning {
    level.pick(
        Tuning { pumps: 30, seconds: 45.0, bounce: 0.04 },
        Tuning { pumps: PUMPS, seconds: ROUND_SECONDS, bounce: BOUNCE },
        Tuning { pumps: 80, seconds: 75.0, bounce: 0.07 },
    )
}

/// A one-player round's score: steps a minute, over the time it took to fill
/// the balloon, or over the whole round if it was never filled.
pub fn pace(pumps: u32, seconds: f32) -> u32 {
    (pumps as f32 * 60.0 / seconds.max(1.0)).round() as u32
}

/// What the game keeps for each player.
#[derive(Default)]
pub struct Pumper {
    stepper: Stepper,
    head: Option<Spot>,
    pub pumps: u32,
    /// Seconds into the race when their balloon was full.
    pub full_at: Option<f32>,
    /// 1 just after a step, fading to 0: the pump's handle is down and the
    /// balloon wobbles.
    push: f32,
}

pub struct BalloonPump {
    level: Level,
    shell: Shell,
    /// Seconds left of the count, then seconds into the race.
    countdown: f32,
    clock: f32,
    players: Roster<Pumper>,
    /// Seconds since the first balloon was full, once one is.
    done_for: Option<f32>,
}

impl BalloonPump {
    /// With `saved` false, scores are not read from or written to disk.
    /// Nothing in a race is left to chance, so the seed is not used.
    pub fn new(saved: bool, _seed: u64) -> Self {
        Self { level: Level::Normal, shell: Shell::new("balloon-pump", saved), countdown: COUNTDOWN, clock: 0.0, players: Roster::new(), done_for: None }
    }

    fn begin(&mut self) {
        (self.countdown, self.clock, self.done_for) = (COUNTDOWN, 0.0, None);
        self.players.clear();
    }

    /// For the test bot: the centre of the button that starts a round, if one is showing.
    pub fn button(&self) -> Option<(f32, f32)> {
        self.shell.button()
    }

    pub fn playing(&self) -> bool {
        self.shell.playing()
    }

    /// For the test bot: seconds into the race, once the count is over.
    pub fn clock(&self) -> f32 {
        self.clock
    }

    /// For the test bot: each player's pumps, and when their balloon was
    /// full if it was, by number.
    pub fn standings(&self) -> Vec<(u32, Option<f32>)> {
        self.players.seats.iter().map(|s| (s.data.pumps, s.data.full_at)).collect()
    }

    /// A one-player round's score.
    pub fn score(&self) -> u32 {
        let seconds = tuning(self.level).seconds;
        self.players.seats.first().map_or(0, |seat| pace(seat.data.pumps, seat.data.full_at.unwrap_or(seconds)))
    }

    fn update_round(&mut self, input: &Input, w: f32, out: &mut Out) {
        let dt = input.dt.min(0.05);
        let t = tuning(self.level);
        let people: Vec<(u32, f32, f32)> = input.bodies.iter().filter_map(|b| b.center().map(|c| (b.id, c.0, c.1))).collect();
        let seen: Vec<usize> = (0..input.bodies.len()).filter(|&i| input.bodies[i].center().is_some()).collect();
        // Newcomers join before the race starts, not in the middle of it.
        let sitting = self.players.seat(&people, self.countdown > 0.0, dt, w, || Pumper { stepper: Stepper::new(), ..Default::default() });
        let racing = self.countdown <= 0.0 && self.done_for.is_none();
        let lanes = self.players.len();
        for (lane, (seat, person)) in self.players.seats.iter_mut().zip(&sitting).enumerate() {
            let body = person.map(|i| &input.bodies[seen[i]]);
            let pumper = &mut seat.data;
            pumper.stepper.update(body, dt, t.bounce);
            pumper.head = body.and_then(party::head_of);
            pumper.push = (pumper.push - dt * 5.0).max(0.0);
            if racing && pumper.stepper.stepped && pumper.full_at.is_none() {
                pumper.pumps += 1;
                pumper.push = 1.0;
                let x = (lane as f32 + 0.5) / lanes as f32 * w;
                // A puff of air, and a note that climbs as the balloon fills.
                let full = pumper.pumps as f32 / t.pumps as f32;
                out.play_at(Sfx::new(Wave::Noise, 1200.0, 400.0, 0.06, 0.2), x, w);
                out.play_at(Sfx::new(Wave::Sine, note(-5.0 + 17.0 * full), note(-3.0 + 17.0 * full), 0.07, 0.16), x, w);
                if pumper.pumps >= t.pumps {
                    pumper.full_at = Some(self.clock);
                }
            }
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
        match self.done_for.as_mut() {
            Some(done_for) => *done_for += dt,
            None => {
                self.clock += dt;
                if self.players.seats.iter().any(|seat| seat.data.full_at.is_some()) {
                    self.done_for = Some(0.0);
                    for (i, step) in [0.0, 4.0, 7.0, 12.0].into_iter().enumerate() {
                        out.play(Sfx::new(Wave::Triangle, note(step), note(step), 0.22, 0.24).after(i as f32 * 0.09));
                    }
                }
            }
        }
        if self.done_for.is_some_and(|done_for| done_for >= FLOURISH) || self.clock >= t.seconds {
            if self.players.len() >= 2 {
                self.shell.finish_versus(out);
            } else {
                let score = self.score();
                self.shell.finish(score, out);
            }
        }
    }

    /// The players in the order they finished: a full balloon first, the
    /// soonest first, then by how many pumps.
    fn ranked(&self) -> Vec<&Seat<Pumper>> {
        let mut seats: Vec<&Seat<Pumper>> = self.players.seats.iter().collect();
        seats.sort_by(|a, b| {
            let key = |seat: &Seat<Pumper>| (seat.data.full_at.unwrap_or(f32::MAX), u32::MAX - seat.data.pumps);
            let (a, b) = (key(a), key(b));
            a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
        });
        seats
    }
}

impl Game for BalloonPump {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        self.level = input.level;
        if self.shell.menus(input, w, h, out) {
            self.begin();
        }
        if self.shell.playing() {
            self.update_round(input, w, out);
        } else {
            // On the menus the players' pictures follow their heads.
            let people: Vec<(u32, f32, f32)> = input.bodies.iter().filter_map(|b| b.center().map(|c| (b.id, c.0, c.1))).collect();
            let seen: Vec<usize> = (0..input.bodies.len()).filter(|&i| input.bodies[i].center().is_some()).collect();
            let sitting = self.players.seat(&people, false, input.dt, w, Pumper::default);
            for (seat, person) in self.players.seats.iter_mut().zip(&sitting) {
                seat.data.head = person.and_then(|i| party::head_of(&input.bodies[seen[i]]));
            }
        }
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, u) = (g.w, g.unit());
        let t = tuning(input.level);
        match self.shell.phase {
            Phase::Ready => {
                let rules = format!("{} STEPS FILL A BALLOON   THE FIRST ONE FULL WINS   UP TO {} SECONDS", t.pumps, t.seconds);
                let front = Front { title: "BALLOON PUMP", tagline: "RUN ON THE SPOT. EVERY STEP PUMPS UP YOUR BALLOON.", rules: &rules };
                self.shell.draw_ready(g, input, &front);
                cover(g, w / 2.0, 150.0 * u, u * 1.25);
                let people = match input.bodies.len() {
                    0 => ("NOBODY IN VIEW YET. STAND BACK SO THE CAMERA SEES YOUR HEAD AND SHOULDERS.".to_string(), AMBER),
                    1 => ("1 PERSON IN VIEW. EVERYONE IN VIEW GETS A BALLOON, UP TO 4.".to_string(), GREEN),
                    n => (format!("{n} PEOPLE IN VIEW. EVERYONE IN VIEW GETS A BALLOON, UP TO 4."), GREEN),
                };
                g.text_centered(w / 2.0, 552.0 * u, 2.4 * u, &people.0, rgb(people.1, 1.0));
            }
            Phase::Playing => self.render_round(g, input),
            Phase::Over { .. } => {
                let needed = tuning(self.level).pumps;
                if self.players.len() >= 2 {
                    // Ranked by who filled theirs first; the number shown is the steps.
                    let standings: Vec<Standing> = self
                        .ranked()
                        .into_iter()
                        .map(|seat| Standing {
                            label: seat.label(),
                            color: seat.color(),
                            score: seat.data.pumps,
                            detail: match seat.data.full_at {
                                Some(at) => format!("BALLOON FULL IN {at:.1} SECONDS"),
                                None => format!("{} OF {needed} STEPS", seat.data.pumps),
                            },
                            portrait: Some(seat.data.head),
                        })
                        .collect();
                    self.shell.draw_standings(g, input, "BALLOON PUMP   RACE OVER", &standings);
                    return;
                }
                let player = self.players.seats.first().map(|seat| &seat.data);
                let full = player.and_then(|p| p.full_at);
                let stats = [
                    ("STEPS", player.map_or(0, |p| p.pumps).to_string(), PAPER),
                    ("BALLOON", if full.is_some() { "FULL".to_string() } else { "NOT FULL".to_string() }, if full.is_some() { GREEN } else { AMBER }),
                    ("TIME", format!("{:.1} S", full.unwrap_or(tuning(self.level).seconds)), PAPER),
                ];
                self.shell.draw_over(g, input, "BALLOON PUMP   STEPS A MINUTE", self.score(), stats);
            }
        }
    }

    fn camera_brightness(&self) -> f32 {
        if self.shell.playing() { 0.6 } else { 0.3 }
    }

    fn pointer(&self) -> Pointer {
        Pointer::Palm
    }

    fn in_play(&self) -> bool {
        self.shell.playing()
    }

    fn open_palm_pauses(&self) -> bool {
        // Arms pump too when you run.
        false
    }

    fn wants_bodies(&self) -> bool {
        true
    }
}

/// A balloon centred on (`x`, `y`), `r` across its middle, with its knot
/// underneath, and the player's face on it.
fn draw_balloon(g: &mut Shapes, x: f32, y: f32, r: f32, color: u32, face: Option<Option<Spot>>) {
    g.ellipse(x, y, r, r * 1.14, 0.0, rgb(color, 1.0));
    g.ellipse(x, y + r * 1.16, r * 0.14, r * 0.1, 0.0, rgb(color, 1.0));
    // A shine, top left.
    g.ellipse(x - r * 0.42, y - r * 0.55, r * 0.16, r * 0.28, 0.6, rgb(0xFFFFFF, 0.45));
    if let Some(face) = face {
        party::portrait(g, x, y + r * 0.08, r * 0.52, color, face);
    }
}

/// A foot pump standing on the ground at (`x`, `ground`), `size` tall, with
/// its handle pushed `down` (0 to 1).
fn draw_pump(g: &mut Shapes, x: f32, ground: f32, size: f32, down: f32, color: u32) {
    let barrel = (size * 0.3, size * 0.62);
    let rod = ground - barrel.1 - size * 0.34 * (1.0 - 0.75 * down);
    g.rect(x - size * 0.03, rod, size * 0.06, ground - barrel.1 - rod + 4.0, rgb(0xC9D1DC, 1.0));
    g.rrect(x - size * 0.3, rod - size * 0.07, size * 0.6, size * 0.1, size * 0.05, rgb(0x2B2F38, 1.0));
    g.rrect(x - barrel.0 / 2.0, ground - barrel.1, barrel.0, barrel.1, size * 0.05, rgb(color, 1.0));
    g.rect(x - barrel.0 / 2.0, ground - barrel.1 * 0.62, barrel.0, size * 0.05, rgb(0xFFFFFF, 0.3));
    g.rrect(x - size * 0.36, ground - size * 0.07, size * 0.72, size * 0.07, size * 0.03, rgb(0x2B2F38, 1.0));
}

impl BalloonPump {
    fn render_round(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());
        let t = tuning(self.level);

        // The players in the camera picture, tagged so each knows their balloon.
        for body in &input.bodies {
            if !self.players.seats.iter().any(|seat| seat.id == Some(body.id)) {
                if let Some(head) = party::head_of(body) {
                    g.arc(head.0, head.1, head.2, 4.0 * u, 1.0, rgb(DIM, 0.6));
                }
            }
        }
        for seat in &self.players.seats {
            if let Some(head) = seat.data.head.filter(|_| seat.in_view()) {
                let color = if seat.data.push > 0.0 { GREEN } else { seat.color() };
                party::head_tag(g, head, &seat.tag(), color, 1.0);
            }
        }

        // A column for each player, the first on the left: their pump at the
        // bottom, and their balloon above it on the end of the hose.
        let lanes = self.players.len().max(1);
        let lane_w = (0.94 * w / lanes as f32).min(380.0 * u);
        let ground = h - 176.0 * u;
        let most = (lane_w * 0.36).min(128.0 * u);
        for lane in 0..lanes {
            let x = w / 2.0 + (lane as f32 - (lanes as f32 - 1.0) / 2.0) * lane_w;
            let seat = self.players.seats.get(lane);
            let color = seat.map_or(DIM, |seat| seat.color());
            let (pumps, push) = seat.map_or((0, 0.0), |seat| (seat.data.pumps, seat.data.push));
            let full = (pumps as f32 / t.pumps as f32).min(1.0);
            let done = seat.is_some_and(|seat| seat.data.full_at.is_some());
            g.rrect(x - lane_w * 0.46, ground - 470.0 * u, lane_w * 0.92, 546.0 * u, 22.0 * u, rgb(PANEL, 0.5));

            let pump_x = x - lane_w * 0.24;
            let pump = 150.0 * u;
            // A balloon grows from a little thing to its full size, and puffs
            // out for a moment with each step. A full one lifts off.
            let r = most * (0.3 + 0.7 * full.sqrt()) * (1.0 + 0.05 * push);
            let rise = if done { self.done_for.unwrap_or(0.0).min(1.0) * 40.0 * u } else { 0.0 };
            let balloon = (x + lane_w * 0.08, ground - 200.0 * u - r * 1.16 - rise);
            // The hose, from the foot of the pump to the balloon's knot.
            let knot = (balloon.0, balloon.1 + r * 1.22);
            let foot = (pump_x + pump * 0.15, ground - 14.0 * u);
            let bend = (balloon.0, ground - 14.0 * u);
            if !done {
                g.line(foot.0, foot.1, bend.0, bend.1, 6.0 * u, rgb(0x2B2F38, 1.0));
                g.line(bend.0, bend.1, knot.0, knot.1, 6.0 * u, rgb(0x2B2F38, 1.0));
            } else {
                g.line(knot.0, knot.1, knot.0 - 8.0 * u, knot.1 + 70.0 * u, 2.0 * u, rgb(PAPER, 0.8));
            }
            draw_pump(g, pump_x, ground, pump, push, color);
            draw_balloon(g, balloon.0, balloon.1, r, color, seat.map(|seat| seat.data.head.filter(|_| seat.in_view())));

            // Their tag, their steps, and how full the balloon is.
            let Some(seat) = seat else { continue };
            let (bar_w, bar_h) = (lane_w * 0.76, 16.0 * u);
            let top = ground + 18.0 * u;
            g.rrect(x - bar_w / 2.0, top, bar_w, bar_h, bar_h / 2.0, rgb(0xFFFFFF, 0.14));
            g.rrect(x - bar_w / 2.0, top, (bar_w * full).max(bar_h), bar_h, bar_h / 2.0, rgb(color, 1.0));
            g.text(x - bar_w / 2.0, top + 26.0 * u, 2.6 * u, &seat.tag(), rgb(color, 1.0));
            g.text_right(x + bar_w / 2.0, top + 26.0 * u, 2.6 * u, &format!("{} OF {}", pumps, t.pumps), rgb(PAPER, 1.0));
            if done {
                g.text_centered(balloon.0, balloon.1 - r * 1.14 - 44.0 * u, 4.4 * u, "FULL!", rgb(GREEN, 1.0));
            } else if seat.unseen > 1.0 {
                g.text_centered(x, ground - 440.0 * u, 2.4 * u, "OUT OF VIEW", rgb(AMBER, 1.0));
            }
        }

        ui::timer_bar(g, if self.countdown > 0.0 { t.seconds } else { t.seconds - self.clock }, t.seconds);
        if self.players.len() == 1 {
            let best = self.shell.scores.best().map_or("NO BEST YET".to_string(), |b| format!("BEST {b} STEPS A MINUTE"));
            g.text(48.0 * u, 60.0 * u, 2.4 * u, &best, rgb(MUTED, 1.0));
        }
        if self.countdown > 0.0 {
            g.circle(w / 2.0, 250.0 * u, 96.0 * u, rgb(PANEL, 0.88));
            g.text_centered(w / 2.0, 250.0 * u - 56.0 * u, 16.0 * u, &format!("{}", self.countdown.ceil() as u32), rgb(PAPER, 1.0));
        }
        let hint = if input.bodies.is_empty() {
            Some(("STAND BACK SO THE CAMERA SEES YOUR HEAD AND SHOULDERS", AMBER))
        } else if self.countdown > 0.0 {
            Some(("GET READY TO RUN ON THE SPOT", MUTED))
        } else if self.clock < 4.0 {
            Some(("RUN ON THE SPOT! LIFT YOUR KNEES!", PAPER))
        } else {
            None
        };
        if let Some((text, color)) = hint {
            let width = Shapes::text_width(2.8 * u, text) + 40.0 * u;
            g.rrect(w / 2.0 - width / 2.0, 124.0 * u, width, 44.0 * u, 14.0 * u, rgb(PANEL, 0.8));
            g.text_centered(w / 2.0, 136.0 * u, 2.8 * u, text, rgb(color, 1.0));
        }
        ui::tracking_chip(g, input);
        ui::chip(g, true, "ESC = PAUSE", None);
    }
}

/// The picture on this game's library card: a pump, and three balloons of
/// different sizes.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    let ground = cy + 52.0 * u;
    draw_pump(g, cx - 120.0 * u, ground, 84.0 * u, 0.3, party::COLORS[0]);
    g.line(cx - 104.0 * u, ground - 6.0 * u, cx - 30.0 * u, ground - 6.0 * u, 4.0 * u, rgb(0x2B2F38, 1.0));
    g.line(cx - 30.0 * u, ground - 6.0 * u, cx - 30.0 * u, cy + 6.0 * u, 4.0 * u, rgb(0x2B2F38, 1.0));
    draw_balloon(g, cx - 30.0 * u, cy - 34.0 * u, 34.0 * u, party::COLORS[0], None);
    draw_balloon(g, cx + 52.0 * u, cy - 12.0 * u, 24.0 * u, party::COLORS[1], None);
    draw_balloon(g, cx + 122.0 * u, cy + 8.0 * u, 16.0 * u, party::COLORS[3], None);
}

arcade_sdk::export_game!(balloon_pump, BalloonPump, cover);

#[cfg(test)]
mod tests {
    use super::*;
    use arcade_sdk::steps::runner;

    const W: f32 = 1440.0;
    const H: f32 = 900.0;
    const DT: f32 = 1.0 / 60.0;

    /// Plays a round with stand-in runners, each at their own steps a
    /// second, until it ends. They start running when the count is over.
    fn play(level: Level, rates: &[(f32, f32)]) -> BalloonPump {
        let mut game = BalloonPump::new(false, 1);
        let bodies = |game: &BalloonPump| rates.iter().enumerate().map(|(i, &(x, rate))| runner(i as u32 + 1, x, 330.0, 150.0, game.clock(), rate)).collect::<Vec<_>>();
        game.update(&Input { dt: DT, level, bodies: bodies(&game), confirm: true, ..Default::default() }, W, H, &mut Out::default());
        for _ in 0..(120.0 / DT) as usize {
            if !game.playing() {
                break;
            }
            game.update(&Input { dt: DT, level, bodies: bodies(&game), ..Default::default() }, W, H, &mut Out::default());
        }
        assert!(matches!(game.shell.phase, Phase::Over { .. }), "the race never ended");
        game
    }

    #[test]
    fn every_step_is_a_pump_and_fifty_fill_the_balloon() {
        let game = play(Level::Normal, &[(700.0, 3.0)]);
        let (pumps, full_at) = game.standings()[0];
        assert_eq!(pumps, PUMPS);
        // Fifty steps at three a second.
        let at = full_at.expect("the balloon was filled");
        assert!((at - 50.0 / 3.0).abs() < 1.0, "full after {at} s");
        // The score is steps a minute: about 180.
        assert!(game.score().abs_diff(180) <= 10, "{}", game.score());
    }

    #[test]
    fn someone_too_slow_runs_out_of_time_and_scores_their_pace() {
        let game = play(Level::Normal, &[(700.0, 0.5)]);
        let (pumps, full_at) = game.standings()[0];
        assert!(full_at.is_none() && pumps.abs_diff(30) <= 1, "{pumps} pumps");
        assert!(game.clock() >= ROUND_SECONDS);
        assert_eq!(game.score(), pumps);
    }

    #[test]
    fn standing_still_pumps_nothing() {
        let game = play(Level::Normal, &[(700.0, 0.0)]);
        assert_eq!(game.standings(), [(0, None)]);
        assert_eq!(game.score(), 0);
    }

    #[test]
    fn the_first_to_fill_their_balloon_wins_and_the_race_ends_there() {
        // Listed out of order: players are numbered from the left.
        let game = play(Level::Normal, &[(1100.0, 2.0), (350.0, 4.0), (720.0, 3.0)]);
        let s = game.standings();
        assert_eq!(s.len(), 3);
        assert!(s[0].1.is_some() && s[0].0 == PUMPS, "the quickest, on the left, filled theirs: {s:?}");
        assert!(s[1].1.is_none() && s[2].1.is_none(), "{s:?}");
        assert!(s[1].0 > s[2].0 && s[1].0 < PUMPS, "{s:?}");
        // It ended a moment after the winner's balloon was full, not at the time limit.
        assert!(game.clock() < 20.0, "{}", game.clock());
        let order: Vec<usize> = game.ranked().iter().map(|seat| seat.number).collect();
        assert_eq!(order, [1, 2, 3]);
    }

    #[test]
    fn nobody_pumps_before_the_count_is_over() {
        let mut game = BalloonPump::new(false, 1);
        let mut seconds = 0.0;
        let body = |seconds: f32| vec![runner(1, 700.0, 330.0, 150.0, seconds, 4.0)];
        game.update(&Input { dt: DT, bodies: body(seconds), confirm: true, ..Default::default() }, W, H, &mut Out::default());
        while game.countdown > 0.05 {
            seconds += DT;
            game.update(&Input { dt: DT, bodies: body(seconds), ..Default::default() }, W, H, &mut Out::default());
        }
        assert_eq!(game.standings(), [(0, None)]);
    }

    #[test]
    fn kids_need_fewer_steps_and_advanced_more() {
        let (k, n, a) = (tuning(Level::Kids), tuning(Level::Normal), tuning(Level::Advanced));
        assert!(k.pumps < n.pumps && n.pumps < a.pumps && k.bounce < n.bounce && n.bounce < a.bounce);
        let kids = play(Level::Kids, &[(700.0, 3.0)]);
        let advanced = play(Level::Advanced, &[(700.0, 3.0)]);
        assert_eq!((kids.standings()[0].0, advanced.standings()[0].0), (30, 80));
        assert!(kids.standings()[0].1.unwrap() < advanced.standings()[0].1.unwrap());
    }

    #[test]
    fn steps_a_minute_is_the_score() {
        assert_eq!(pace(50, 20.0), 150);
        assert_eq!(pace(30, 60.0), 30);
        assert_eq!(pace(0, 60.0), 0);
    }
}

//! Pose Match: a pose appears, and everyone in view races to copy it.
//!
//! The host tracks every body the camera can see. A round is 8 poses, each
//! shown as a stick figure for up to 15 seconds. Copy it like a mirror and
//! hold it for a moment: the sooner you get it, the more it is worth, from
//! 100 points at once down to 10 as the clock runs out. It need not be
//! exact, but a closer copy earns a better word and a few points more. With
//! several players the first to get each pose earns a bonus.
//!
//! The poses, and how a body is judged against one, are in
//! `arcade_sdk::poses`. Poses with legs are only used when the camera can see
//! everyone's feet.

use arcade_sdk::party::{self, Roster, Seat};
use arcade_sdk::poses::{Grade, Leniency, Limbs, POSES, Pose, draw_figure, judge, legs_in_view, limbs_of, named};
use arcade_sdk::ui::{self, AMBER, DIM, Front, GREEN, MUTED, PANEL, PAPER, Phase, Popups, Shell, Standing};
use arcade_sdk::{Body, Game, Input, Joint, Level, Out, Pointer, Rng, Sfx, Shapes, Wave, note, rgb};

/// How long each pose waits to be copied.
pub const POSE_SECONDS: f32 = 15.0;
pub const ROUND_POSES: usize = 8;
/// The count before the first pose, and the pause after each one.
const COUNTDOWN: f32 = 3.0;
const REVEAL: f32 = 1.6;
/// How long a pose must be held to count, once the player has stopped moving.
pub const HOLD: f32 = 0.25;
/// How fast a hold drains while the pose has slipped, against how fast it fills.
const SLIP: f32 = 0.5;
/// A hold only fills while the limbs are, on average, within this many
/// degrees of where they have been pointing over the last `LATELY` seconds
/// or so. That lets a limb turn by about 100 degrees a second.
const STEADY: f32 = 15.0;
const LATELY: f32 = 0.15;
/// Points for a pose matched at once, and when the clock is about to run out.
pub const MOST_POINTS: u32 = 100;
pub const LEAST_POINTS: u32 = 10;
/// Added for a pose copied closely, by how closely.
pub const GREAT_BONUS: u32 = 5;
pub const PERFECT_BONUS: u32 = 10;
/// For the first to match a pose, when more than one is playing.
pub const FIRST_BONUS: u32 = 20;
/// A player whose limbs cannot be made out for this long is told so.
const UNSURE: f32 = 0.5;
/// A player not seen for this long is not waited for.
const AWAY: f32 = 1.0;
/// Someone lost from view gets their place back if they appear again within
/// this share of the screen's width of where they were.
const SAME_PLACE: f32 = 0.12;
/// How many of a round's poses use the legs, when everyone's feet are in view.
pub const LEG_POSES_PER_ROUND: usize = 3;

/// Points for matching a pose `elapsed` seconds into the `seconds` it is up for.
fn points_in(elapsed: f32, seconds: f32) -> u32 {
    let left = (1.0 - elapsed / seconds).clamp(0.0, 1.0);
    (LEAST_POINTS as f32 + (MOST_POINTS - LEAST_POINTS) as f32 * left).round() as u32
}

/// What a match this good adds to the points.
fn bonus(grade: Grade) -> u32 {
    match grade {
        Grade::Good => 0,
        Grade::Great => GREAT_BONUS,
        Grade::Perfect => PERFECT_BONUS,
    }
}

/// The numbers that differ between the difficulty levels.
pub struct Tuning {
    /// How long each pose is up for.
    pub seconds: f32,
    /// How exactly the pose has to be copied.
    pub leniency: Leniency,
    /// How long the pose has to be held.
    pub hold: f32,
    /// How many of a round's poses use the legs, when the legs are in view.
    pub leg_poses: usize,
}

pub fn tuning(level: Level) -> Tuning {
    let leniency = Leniency::at(level);
    level.pick(
        Tuning { seconds: 20.0, leniency, hold: 0.2, leg_poses: 1 },
        Tuning { seconds: POSE_SECONDS, leniency, hold: HOLD, leg_poses: LEG_POSES_PER_ROUND },
        Tuning { seconds: 10.0, leniency, hold: 0.4, leg_poses: 5 },
    )
}

/// What the game keeps for each player.
#[derive(Default)]
struct Player {
    score: u32,
    /// Seconds into the current pose at which they matched it.
    matched: Option<f32>,
    /// How long they have held the current pose so far, and the closest they
    /// have been to it in that time.
    hold: f32,
    best: f32,
    /// How near they are to having the pose, 0 to 1, for the meter.
    close: f32,
    /// How long too little of them has been seen to judge the pose.
    unsure: f32,
    /// How long each matched pose took them.
    times: Vec<f32>,
    firsts: u32,
    /// Where each limb has been pointing lately.
    lately: [Option<f32>; 8],
}

impl Player {
    /// Whether they are holding still, near enough: swaying and wobbling is
    /// fine, sweeping through the pose on the way to another is not.
    fn steady(&mut self, body: &Body, pose: &Pose, dt: f32) -> bool {
        let used = if pose.legs.is_some() { 8 } else { 4 };
        let (mut turned, mut seen) = (0.0, 0.0);
        for (lately, now) in self.lately.iter_mut().zip(limbs_of(body)).take(used) {
            let Some(now) = now else { continue };
            let from = lately.unwrap_or(now);
            let turn = (now - from + 180.0).rem_euclid(360.0) - 180.0;
            *lately = Some(from + turn * (1.0 - (-dt / LATELY).exp()));
            turned += turn.abs();
            seen += 1.0;
        }
        turned <= STEADY * seen
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    /// Seconds left before the first pose.
    Countdown(f32),
    /// Seconds since the pose appeared.
    Posing(f32),
    /// Seconds left before the next pose, and whether everyone got this one.
    Reveal(f32, bool),
}

pub struct PoseMatch {
    level: Level,
    shell: Shell,
    rng: Rng,
    stage: Stage,
    /// The round's poses, as indexes into `POSES`, and which one is up. They
    /// are picked when the countdown ends.
    order: Vec<usize>,
    index: usize,
    /// During the countdown: frames looked at, and frames in which every
    /// player's feet could be seen.
    frames: u32,
    feet_frames: u32,
    /// Whether this round has poses that use the legs.
    legs: bool,
    players: Roster<Player>,
    popups: Popups,
    /// 1 just after a pose appears, fading to 0.
    flash: f32,
}

impl PoseMatch {
    /// With `saved` false, scores are not read from or written to disk.
    pub fn new(saved: bool, seed: u64) -> Self {
        Self {
            level: Level::Normal,
            shell: Shell::new("pose-match", saved),
            rng: Rng::new(seed),
            stage: Stage::Countdown(COUNTDOWN),
            order: Vec::new(),
            index: 0,
            frames: 0,
            feet_frames: 0,
            legs: false,
            players: Roster::reseating_within(SAME_PLACE),
            popups: Popups::default(),
            flash: 0.0,
        }
    }

    fn begin(&mut self) {
        self.order.clear();
        (self.frames, self.feet_frames, self.legs) = (0, 0, false);
        self.index = 0;
        self.stage = Stage::Countdown(COUNTDOWN);
        self.players.clear();
        self.popups.clear();
    }

    /// Picks the round's poses, each at most once: with the legs in view,
    /// `LEG_POSES_PER_ROUND` that use them and the rest arms only.
    fn pick_poses(&mut self) {
        let (mut legs, mut arms): (Vec<usize>, Vec<usize>) = (0..POSES.len()).partition(|&i| POSES[i].legs.is_some());
        let leg_count = if self.legs { tuning(self.level).leg_poses.min(legs.len()) } else { 0 };
        let mut chosen = Vec::new();
        for (from, count) in [(&mut legs, leg_count), (&mut arms, ROUND_POSES - leg_count)] {
            for _ in 0..count.min(from.len()) {
                let pick = self.rng.below(from.len());
                chosen.push(from.swap_remove(pick));
            }
        }
        // Shuffled, so the leg poses come anywhere in the round.
        self.order.clear();
        while !chosen.is_empty() {
            let pick = self.rng.below(chosen.len());
            self.order.push(chosen.swap_remove(pick));
        }
    }

    /// The pose that is up, once the countdown is over.
    pub fn pose(&self) -> Option<&'static Pose> {
        self.order.get(self.index).map(|&i| &POSES[i])
    }

    /// For the test bot: the pose to copy, while one is up.
    pub fn target(&self) -> Option<Limbs> {
        match self.stage {
            Stage::Posing(_) if self.shell.playing() => self.pose().map(Pose::limbs),
            _ => None,
        }
    }

    /// For the test bot: whether this round has poses that use the legs.
    pub fn uses_legs(&self) -> bool {
        self.legs
    }

    /// For the test bot: each player's (score, poses matched, firsts), by number.
    pub fn standings(&self) -> Vec<(u32, u32, u32)> {
        self.players.seats.iter().map(|s| (s.data.score, s.data.times.len() as u32, s.data.firsts)).collect()
    }

    /// For the test bot: which pose of the round is up, from 0.
    pub fn pose_number(&self) -> usize {
        self.index
    }

    fn next_pose(&mut self, out: &mut Out) {
        self.stage = Stage::Posing(0.0);
        self.flash = 1.0;
        for seat in &mut self.players.seats {
            let player = &mut seat.data;
            (player.matched, player.hold, player.best, player.close, player.unsure) = (None, 0.0, 0.0, 0.0, 0.0);
        }
        for (i, step) in [0.0, 4.0, 7.0].into_iter().enumerate() {
            out.play(Sfx::new(Wave::Triangle, note(step), note(step), 0.18, 0.2).after(0.07 * i as f32));
        }
    }

    fn finish(&mut self, out: &mut Out) {
        if self.players.len() >= 2 {
            self.shell.finish_versus(out);
        } else {
            let score = self.players.seats.first().map_or(0, |seat| seat.data.score);
            self.shell.finish(score, out);
        }
    }
}

impl Game for PoseMatch {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        self.level = input.level;
        if self.shell.menus(input, w, h, out) {
            self.begin();
        }
        self.popups.update(input.dt, h);
        self.flash = (self.flash - input.dt * 2.0).max(0.0);
        if !self.shell.playing() {
            return;
        }
        let dt = input.dt.min(0.05);
        // Anyone who comes into view joins, even in the middle of a round.
        let seen = self.players.seat_bodies(&input.bodies, true, dt, w, Player::default);

        match self.stage {
            Stage::Countdown(mut left) => {
                let in_view: Vec<&Body> = seen.iter().flatten().copied().collect();
                self.frames += 1;
                self.feet_frames += (!in_view.is_empty() && in_view.iter().all(|b| legs_in_view(b))) as u32;
                if !ui::count_down(&mut left, dt, out) {
                    self.stage = Stage::Countdown(left);
                    return;
                }
                self.players.number_from_left();
                // Leg poses if everyone's feet were in view for most of the count.
                self.legs = self.feet_frames * 2 > self.frames;
                self.pick_poses();
                self.next_pose(out);
            }
            Stage::Posing(elapsed) => {
                let elapsed = elapsed + dt;
                let pose = self.pose().expect("a pose is up");
                let several = self.players.len() >= 2;
                let t = tuning(self.level);
                let mut anyone_matched = self.players.seats.iter().any(|seat| seat.data.matched.is_some());
                for (Seat { x, data: player, .. }, body) in self.players.seats.iter_mut().zip(seen) {
                    if player.matched.is_some() {
                        continue;
                    }
                    let judged = body.map(|body| judge(body, pose, &t.leniency)).unwrap_or_default();
                    // Half way there is a match, and so a full meter.
                    player.close = (judged.closeness * 2.0).min(1.0);
                    player.unsure = if body.is_some() && !judged.seen { player.unsure + dt } else { 0.0 };
                    let steady = body.is_some_and(|body| player.steady(body, pose, dt));
                    // A pose that slips for a moment loses only some of its
                    // hold, and one that cannot be made out loses none.
                    if judged.matches && steady {
                        player.hold += dt;
                        player.best = player.best.max(judged.closeness);
                    } else if !judged.matches && (judged.seen || body.is_none()) {
                        player.hold = (player.hold - dt * SLIP).max(0.0);
                        if player.hold == 0.0 {
                            player.best = 0.0;
                        }
                    }
                    if player.hold < t.hold {
                        continue;
                    }
                    let first = several && !anyone_matched;
                    let grade = Grade::of(player.best);
                    let points = points_in(elapsed, t.seconds) + bonus(grade) + if first { FIRST_BONUS } else { 0 };
                    player.matched = Some(elapsed);
                    player.times.push(elapsed);
                    player.score += points;
                    player.firsts += first as u32;
                    anyone_matched = true;
                    let head = body.and_then(|b| b.joint(Joint::Nose).or(b.center())).unwrap_or((*x, h * 0.3));
                    let text = if first { format!("FIRST! +{points}") } else { format!("+{points}") };
                    self.popups.add(head.0, head.1 + 40.0 * h / 900.0, grade.word(), GREEN);
                    self.popups.add(head.0, head.1 + 90.0 * h / 900.0, text, if first { AMBER } else { GREEN });
                    for (i, step) in [7.0, 12.0, 16.0, 19.0].into_iter().enumerate() {
                        out.play_at(Sfx::new(Wave::Sine, note(step), note(step), 0.16, 0.25).after(0.05 * i as f32), head.0, w);
                    }
                }
                let waiting = self.players.seats.iter().any(|seat| seat.data.matched.is_none() && seat.unseen < AWAY);
                let everyone = anyone_matched && !waiting;
                if elapsed >= t.seconds || everyone {
                    self.stage = Stage::Reveal(REVEAL, everyone);
                    if !everyone {
                        out.play(Sfx::new(Wave::Triangle, 300.0, 150.0, 0.4, 0.25));
                    }
                } else {
                    if (t.seconds - elapsed).ceil() < (t.seconds - elapsed + dt).ceil() && t.seconds - elapsed < 3.0 {
                        out.play(ui::sfx_tick());
                    }
                    self.stage = Stage::Posing(elapsed);
                }
            }
            Stage::Reveal(left, everyone) => {
                let left = left - dt;
                if left > 0.0 {
                    self.stage = Stage::Reveal(left, everyone);
                } else if self.index + 1 >= self.order.len() {
                    self.finish(out);
                } else {
                    self.index += 1;
                    self.next_pose(out);
                }
            }
        }
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, u) = (g.w, g.unit());
        match self.shell.phase {
            Phase::Ready => {
                let rules = format!("8 POSES   {} SECONDS EACH   THE SOONER YOU MATCH, THE MORE POINTS", tuning(input.level).seconds);
                let front = Front { title: "POSE MATCH", tagline: "COPY THE POSE BEFORE ANYONE ELSE.", rules: &rules };
                self.shell.draw_ready(g, input, &front);
                cover(g, w / 2.0, 150.0 * u, u * 1.25);
                party::people_line(g, input.bodies.len(), "PLAYS", "STAND BACK SO THE CAMERA SEES YOUR HEAD, ARMS AND HANDS.");
                if !input.bodies.is_empty() {
                    let (text, color) = feet_line(&input.bodies);
                    g.text_centered(w / 2.0, 584.0 * u, 2.0 * u, text, rgb(color, 1.0));
                }
            }
            Phase::Playing => self.render_round(g, input),
            Phase::Over { .. } => {
                if self.players.len() >= 2 {
                    let standings: Vec<Standing> = self
                        .players
                        .seats
                        .iter()
                        .map(|seat| Standing { label: seat.label(), color: seat.color(), score: seat.data.score, detail: summary(&seat.data), portrait: None })
                        .collect();
                    self.shell.draw_standings(g, "POSE MATCH   ROUND OVER", &standings);
                    return;
                }
                let empty = Vec::new();
                let times = self.players.seats.first().map_or(&empty, |seat| &seat.data.times);
                let fastest = times.iter().copied().reduce(f32::min).map_or("-".to_string(), |t| format!("{t:.1} S"));
                let average = if times.is_empty() { "-".to_string() } else { format!("{:.1} S", times.iter().sum::<f32>() / times.len() as f32) };
                let score = self.players.seats.first().map_or(0, |seat| seat.data.score);
                let stats = [
                    ("POSES MATCHED", format!("{} OF {ROUND_POSES}", times.len()), PAPER),
                    ("FASTEST", fastest, AMBER),
                    ("AVERAGE", average, PAPER),
                ];
                self.shell.draw_over(g, "POSE MATCH   ROUND OVER", score, stats);
            }
        }
    }

    fn camera_brightness(&self) -> f32 {
        // You need to see yourself to copy a pose.
        if self.shell.playing() { 0.75 } else { 0.3 }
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

impl PoseMatch {
    fn render_round(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());
        let pose = self.pose();
        let posing = matches!(self.stage, Stage::Posing(_));

        // Everyone's skeleton, over the camera picture: green once they have
        // matched this pose. People beyond the fourth are grey.
        for body in &input.bodies {
            let seat = self.players.seats.iter().find(|seat| seat.id == Some(body.id));
            let color = match seat {
                Some(seat) if seat.data.matched.is_some() => GREEN,
                Some(seat) => seat.color(),
                None => DIM,
            };
            ui::draw_body(g, body, color, 1.0);
            let Some(seat) = seat else { continue };
            let player = &seat.data;
            // Their number just above their head, with a tick once they
            // have the pose, or a ring filling round their head while they hold it.
            let head = body.joint(Joint::Nose).or(body.center()).unwrap();
            let ring = ui::shoulder_width(body).map_or(40.0 * u, |w| w * 0.3);
            let label_y = head.1 - ring - 44.0 * u;
            let label = seat.tag();
            g.text_centered(head.0, label_y, 2.8 * u, &label, rgb(seat.color(), 1.0));
            if player.matched.is_some() {
                let x = head.0 + Shapes::text_width(2.8 * u, &label) / 2.0 + 30.0 * u;
                draw_tick(g, x, label_y + 9.0 * u, 20.0 * u);
            } else if posing && player.hold > 0.0 {
                g.arc(head.0, head.1, ring + 12.0 * u, 7.0 * u, (player.hold / tuning(self.level).hold).min(1.0), rgb(GREEN, 1.0));
            }
        }

        // The pose to copy, top right.
        let (card_w, card_h) = (330.0 * u, 440.0 * u);
        let (card_x, card_y) = (w - card_w - 28.0 * u, 24.0 * u);
        g.rrect(card_x, card_y, card_w, card_h, 24.0 * u, rgb(PANEL, 0.85));
        let cx = card_x + card_w / 2.0;
        match self.stage {
            Stage::Countdown(left) => {
                g.text_centered(cx, card_y + 40.0 * u, 3.0 * u, "GET READY", rgb(MUTED, 1.0));
                g.text_centered(cx, card_y + 120.0 * u, 20.0 * u, &format!("{}", left.ceil() as u32), rgb(PAPER, 1.0));
                g.text_centered(cx, card_y + 290.0 * u, 2.0 * u, "COPY EACH POSE", rgb(MUTED, 1.0));
                g.text_centered(cx, card_y + 320.0 * u, 2.0 * u, "LIKE A MIRROR", rgb(MUTED, 1.0));
                let (text, color) = feet_line(&input.bodies);
                let short = if color == GREEN { "LEG POSES ON" } else { "FEET NOT IN VIEW:" };
                g.text_centered(cx, card_y + 366.0 * u, 2.0 * u, short, rgb(color, 1.0));
                if color != GREEN {
                    g.text_centered(cx, card_y + 392.0 * u, 2.0 * u, "ARMS ONLY", rgb(color, 1.0));
                }
                let _ = text;
            }
            Stage::Posing(_) | Stage::Reveal(..) => {
                let pose = pose.expect("a pose is up");
                let size = (3.0 * u).min(300.0 * u / Shapes::text_width(1.0, pose.name).max(1.0));
                g.text_centered(cx, card_y + 22.0 * u, size, pose.name, rgb(PAPER, 1.0));
                if pose.legs.is_some() {
                    g.text_centered(cx, card_y + 58.0 * u, 2.0 * u, "LEGS TOO", rgb(AMBER, 1.0));
                }
                let pop = 1.0 + 0.15 * self.flash;
                draw_figure(g, cx, card_y + 172.0 * u, 80.0 * u * pop, pose, rgb(PAPER, 1.0), 10.0 * u);
                let line = match self.stage {
                    Stage::Posing(_) => (format!("WORTH {}", points_in(elapsed_of(self.stage), tuning(self.level).seconds)), AMBER),
                    Stage::Reveal(_, true) => ("EVERYONE GOT IT".to_string(), GREEN),
                    _ => ("TIME".to_string(), 0xFF6B81),
                };
                g.text_centered(cx, card_y + card_h - 52.0 * u, 3.5 * u, &line.0, rgb(line.1, 1.0));
            }
        }

        // The pose's clock, and which pose of the round it is.
        let seconds = tuning(self.level).seconds;
        let left = match self.stage {
            Stage::Posing(elapsed) => seconds - elapsed,
            Stage::Countdown(_) => seconds,
            Stage::Reveal(..) => 0.0,
        };
        ui::timer_bar(g, left, seconds);
        if !self.order.is_empty() {
            g.text_centered(w / 2.0, 126.0 * u, 2.4 * u, &format!("POSE {} OF {}", self.index + 1, self.order.len()), rgb(MUTED, 1.0));
        }

        // Scores, top left.
        if self.players.len() <= 1 {
            self.shell.draw_score(g, self.players.seats.first().map_or(0, |seat| seat.data.score));
        } else {
            for (i, seat) in self.players.seats.iter().enumerate() {
                let player = &seat.data;
                let y = 24.0 * u + i as f32 * 74.0 * u;
                let alpha = if seat.unseen >= AWAY { 0.45 } else { 1.0 };
                g.rrect(28.0 * u, y, 300.0 * u, 64.0 * u, 16.0 * u, rgb(PANEL, 0.78));
                g.rect(28.0 * u, y + 12.0 * u, 7.0 * u, 40.0 * u, rgb(seat.color(), alpha));
                g.text(52.0 * u, y + 22.0 * u, 2.4 * u, &seat.tag(), rgb(seat.color(), alpha));
                g.text_right(250.0 * u, y + 14.0 * u, 5.0 * u, &player.score.to_string(), rgb(PAPER, alpha));
                if player.matched.is_some() {
                    draw_tick(g, 290.0 * u, y + 32.0 * u, 16.0 * u);
                } else if posing {
                    // How close they are.
                    g.rrect(268.0 * u, y + 46.0 * u, 44.0 * u, 6.0 * u, 3.0 * u, rgb(0xFFFFFF, 0.12));
                    g.rrect(268.0 * u, y + 46.0 * u, 44.0 * u * player.close, 6.0 * u, 3.0 * u, rgb(seat.color(), alpha));
                }
            }
        }
        self.popups.draw(g);

        // Anyone still trying for the pose who cannot be made out.
        let unsure = |body: &&Body| self.players.seats.iter().any(|seat| seat.id == Some(body.id) && seat.data.matched.is_none() && seat.data.unsure >= UNSURE);
        let hidden = input.bodies.iter().filter(|_| posing).find(unsure);
        let hint = if input.bodies.is_empty() {
            Some(("STAND BACK SO THE CAMERA SEES YOUR HEAD, ARMS AND HANDS", AMBER))
        } else if let Some(body) = hidden {
            let feet = pose.is_some_and(|p| p.legs.is_some()) && !legs_in_view(body);
            let text = if feet { "THIS POSE USES YOUR LEGS: STAND BACK SO YOUR FEET ARE IN VIEW" } else { "STAND BACK SO THE CAMERA SEES BOTH YOUR HANDS" };
            Some((text, AMBER))
        } else if self.index == 0 && posing && self.players.seats.iter().all(|seat| seat.data.matched.is_none()) {
            Some(("COPY THE FIGURE LIKE A MIRROR, AND HOLD IT", MUTED))
        } else {
            None
        };
        if let Some((text, color)) = hint {
            g.text_centered(w / 2.0, h - 120.0 * u, 3.0 * u, text, rgb(color, 1.0));
        }
        if self.flash > 0.0 {
            g.rect(0.0, 0.0, w, h, rgb(0xFFFFFF, 0.08 * self.flash));
        }
        ui::tracking_chip(g, input);
        ui::chip(g, true, "ESC = PAUSE", None);
    }
}

fn elapsed_of(stage: Stage) -> f32 {
    match stage {
        Stage::Posing(elapsed) => elapsed,
        _ => POSE_SECONDS,
    }
}

/// One line about a player's round, for the results.
fn summary(player: &Player) -> String {
    let matched = player.times.len();
    let fastest = player.times.iter().copied().reduce(f32::min).map_or(String::new(), |t| format!("   FASTEST {t:.1} S"));
    let firsts = match player.firsts {
        0 => String::new(),
        1 => "   1 TIME FIRST".to_string(),
        n => format!("   {n} TIMES FIRST"),
    };
    format!("{matched} OF {ROUND_POSES} POSES{fastest}{firsts}")
}

/// Whether the camera can see the feet of everyone in view, which decides
/// whether a round has leg poses.
fn feet_line(bodies: &[Body]) -> (&'static str, u32) {
    if !bodies.is_empty() && bodies.iter().all(legs_in_view) {
        ("FEET IN VIEW: THERE WILL BE LEG POSES TOO.", GREEN)
    } else {
        ("FEET NOT IN VIEW: ARM POSES ONLY. STAND FURTHER BACK FOR LEG POSES.", AMBER)
    }
}

/// A tick mark centred on (`x`, `y`).
fn draw_tick(g: &mut Shapes, x: f32, y: f32, size: f32) {
    g.circle(x, y, size, rgb(GREEN, 1.0));
    let width = size * 0.22;
    g.line(x - size * 0.5, y, x - size * 0.12, y + size * 0.38, width, rgb(0x0B2A14, 1.0));
    g.line(x - size * 0.12, y + size * 0.38, x + size * 0.52, y - size * 0.4, width, rgb(0x0B2A14, 1.0));
}

/// The picture on this game's library card: three figures in three poses.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    let figures = [(-105.0, "ARMS UP", party::COLORS[0]), (0.0, "STAR", party::COLORS[1]), (105.0, "TREE", party::COLORS[2])];
    for (dx, name, color) in figures {
        draw_figure(g, cx + dx * u, cy - 22.0 * u, 26.0 * u, named(name), rgb(color, 1.0), 5.0 * u);
    }
}

arcade_sdk::export_game!(pose_match, PoseMatch, cover);

#[cfg(test)]
mod child;
#[cfg(test)]
mod tests {
    use super::*;
    use arcade_sdk::poses::{AT_REST, body_in_pose};

    const W: f32 = 1440.0;
    const H: f32 = 900.0;
    const DT: f32 = 1.0 / 120.0;

    fn frame(bodies: Vec<Body>, confirm: bool) -> Input {
        Input { dt: DT, bodies, confirm, ..Default::default() }
    }

    /// A round that has got past its countdown, with these people in view.
    fn round_with(people: &[f32]) -> PoseMatch {
        let mut game = PoseMatch::new(false, 3);
        let bodies = || people.iter().enumerate().map(|(i, &x)| body_in_pose(i as u32 + 1, x, 400.0, 160.0, AT_REST)).collect::<Vec<_>>();
        game.update(&frame(bodies(), true), W, H, &mut Out::default());
        while game.target().is_none() {
            game.update(&frame(bodies(), false), W, H, &mut Out::default());
        }
        game
    }

    /// Plays `seconds` with each person holding the pose up when their
    /// `ready` time into it has passed, and resting before.
    fn play(game: &mut PoseMatch, seconds: f32, people: &[(f32, Option<f32>)]) {
        let mut into = 0.0;
        let mut pose = game.pose_number();
        for _ in 0..(seconds / DT).round() as usize {
            if game.pose_number() != pose {
                (pose, into) = (game.pose_number(), 0.0);
            }
            into += DT;
            let target = game.target();
            let bodies = people
                .iter()
                .enumerate()
                .map(|(i, &(x, ready))| {
                    let arms = match (target, ready) {
                        (Some(target), Some(ready)) if into >= ready => target,
                        _ => AT_REST,
                    };
                    body_in_pose(i as u32 + 1, x, 400.0, 160.0, arms)
                })
                .collect();
            game.update(&frame(bodies, false), W, H, &mut Out::default());
        }
    }

    /// A body with no hips, knees or ankles: the camera sees only the top half.
    fn top_half(mut body: Body) -> Body {
        for joint in [Joint::LeftHip, Joint::RightHip, Joint::LeftKnee, Joint::RightKnee, Joint::LeftAnkle, Joint::RightAnkle] {
            body.joints[joint as usize] = None;
        }
        body
    }

    /// Points for matching a pose `elapsed` seconds after it appeared, on Normal.
    fn points_at(elapsed: f32) -> u32 {
        points_in(elapsed, POSE_SECONDS)
    }

    #[test]
    fn points_fall_from_most_to_least_as_the_clock_runs() {
        assert_eq!(points_at(0.0), MOST_POINTS);
        assert_eq!(points_at(POSE_SECONDS), LEAST_POINTS);
        assert!(points_at(3.0) > points_at(6.0) && points_at(6.0) > points_at(12.0));
        assert_eq!(points_at(POSE_SECONDS / 2.0), 55);
    }

    #[test]
    fn a_pose_counts_once_it_is_held_and_sooner_is_worth_more() {
        let mut game = round_with(&[400.0, 1000.0]);
        // Player 1 copies it after 1 second, player 2 after 5.
        play(&mut game, 6.0, &[(400.0, Some(1.0)), (1000.0, Some(5.0))]);
        let standings = game.standings();
        // Both strike it at once and exactly, and have it once they have
        // been still for a moment.
        let settled = 0.35;
        let first = points_at(1.0 + settled + HOLD)..=points_at(1.0 + HOLD);
        let second = points_at(5.0 + settled + HOLD)..=points_at(5.0 + HOLD);
        assert!(first.contains(&(standings[0].0 - PERFECT_BONUS - FIRST_BONUS)), "{standings:?}, expected about {first:?}");
        assert!(second.contains(&(standings[1].0 - PERFECT_BONUS)), "{standings:?}, expected about {second:?}");
        assert_eq!((standings[0].2, standings[1].2), (1, 0));
        // Both got it, so the next pose comes after the reveal.
        play(&mut game, REVEAL, &[(400.0, None), (1000.0, None)]);
        assert_eq!(game.pose_number(), 1);
    }

    #[test]
    fn a_pose_only_flicked_through_does_not_count() {
        let mut game = round_with(&[700.0]);
        let pose = game.target().unwrap();
        for i in 0..1200 {
            // In the pose for a moment in every half second: never long enough.
            let arms = if i % 60 < (HOLD / DT) as usize / 2 { pose } else { AT_REST };
            game.update(&frame(vec![body_in_pose(1, 700.0, 400.0, 160.0, arms)], false), W, H, &mut Out::default());
        }
        assert_eq!(game.standings()[0], (0, 0, 0));
    }

    /// One person's round with the letter T up, and them standing at rest.
    fn letter_t() -> PoseMatch {
        let mut game = round_with(&[700.0]);
        game.order[0] = POSES.iter().position(|pose| pose.name == "LETTER T").unwrap();
        game
    }

    /// Plays one frame with that person standing like this.
    fn stand(game: &mut PoseMatch, limbs: Limbs) {
        game.update(&frame(vec![body_in_pose(1, 700.0, 400.0, 160.0, limbs)], false), W, H, &mut Out::default());
    }

    #[test]
    fn arms_swept_through_a_pose_without_stopping_do_not_have_it() {
        // From the sides to over the head and back, a second each way.
        let (mut game, up) = (letter_t(), named("ARMS UP").limbs());
        for i in 0..(10.0 / DT) as usize {
            let into = (i as f32 * DT) % 2.0;
            let share = if into < 1.0 { into } else { 2.0 - into };
            stand(&mut game, std::array::from_fn(|limb| AT_REST[limb] + ((up[limb] - AT_REST[limb] + 180.0).rem_euclid(360.0) - 180.0) * share));
        }
        assert_eq!(game.standings()[0], (0, 0, 0));
    }

    #[test]
    fn a_bad_camera_frame_takes_back_only_a_little_of_the_hold() {
        // Until it counts, one camera frame in five is nonsense.
        let frames_to_match = |bad: Option<Limbs>| {
            let mut game = letter_t();
            let t = named("LETTER T").limbs();
            (0..600).find(|i| {
                stand(&mut game, bad.filter(|_| i / 4 % 5 == 4).unwrap_or(t));
                game.standings()[0].1 == 1
            })
        };
        let clean = frames_to_match(None).unwrap();
        let mut sloppy = named("LETTER T").limbs();
        (sloppy[1], sloppy[3]) = (270.0, 60.0);
        let bad = frames_to_match(Some(sloppy)).expect("bad frames must not start the hold again");
        assert!(bad > clean && bad < clean * 2 + 12, "{clean} frames without, {bad} with");
    }

    #[test]
    fn a_closer_copy_gets_a_better_word_and_more_points() {
        let score_with = |off: f32| {
            let mut game = letter_t();
            let limbs = named("LETTER T").limbs();
            while game.standings()[0].1 == 0 {
                // Both arms drooping.
                stand(&mut game, [limbs[0] + off, limbs[1] + off, limbs[2] - off, limbs[3] - off, limbs[4], limbs[5], limbs[6], limbs[7]]);
            }
            game.standings()[0].0
        };
        let (perfect, great, good) = (score_with(3.0), score_with(18.0), score_with(29.0));
        assert_eq!((perfect - good, great - good), (PERFECT_BONUS, GREAT_BONUS));
    }

    #[test]
    fn a_pose_nobody_gets_moves_on_after_fifteen_seconds() {
        let mut game = round_with(&[700.0]);
        play(&mut game, POSE_SECONDS - 0.1, &[(700.0, None)]);
        assert_eq!(game.pose_number(), 0);
        play(&mut game, 0.2 + REVEAL, &[(700.0, None)]);
        assert_eq!(game.pose_number(), 1);
        assert_eq!(game.standings()[0].0, 0);
    }

    #[test]
    fn a_whole_round_is_eight_different_poses_and_then_the_results() {
        let mut game = round_with(&[500.0, 900.0]);
        let mut seen = vec![game.target().unwrap()];
        let (mut into, mut pose) = (0.0, 0);
        while game.shell.playing() {
            if game.pose_number() != pose {
                (pose, into) = (game.pose_number(), 0.0);
            }
            into += DT;
            let target = game.target();
            if let Some(target) = target.filter(|t| !seen.contains(t)) {
                seen.push(target);
            }
            let arms = |ready: f32| target.filter(|_| into >= ready).unwrap_or(AT_REST);
            let bodies = vec![body_in_pose(1, 500.0, 400.0, 160.0, arms(0.5)), body_in_pose(2, 900.0, 400.0, 160.0, arms(2.0))];
            game.update(&frame(bodies, false), W, H, &mut Out::default());
        }
        assert_eq!(seen.len(), ROUND_POSES);
        let standings = game.standings();
        assert_eq!(standings.iter().map(|s| s.1).collect::<Vec<_>>(), [8, 8]);
        assert_eq!(standings[0].2, 8);
        assert!(standings[0].0 > standings[1].0);
        assert!(matches!(game.shell.phase, Phase::Over { .. }));
    }

    #[test]
    fn players_are_numbered_from_the_left_and_keep_their_score_through_a_lost_id() {
        let mut game = round_with(&[1100.0, 300.0]);
        assert_eq!(game.players.seats.iter().map(|seat| (seat.number, seat.x.round())).collect::<Vec<_>>(), [(1, 300.0), (2, 1100.0)]);
        play(&mut game, 2.0, &[(1100.0, Some(0.5)), (300.0, None)]);
        let score = game.players.seats[1].data.score;
        assert!(score > 0);
        // The host loses the right-hand person and finds them again under a new id.
        let pose = game.target().unwrap_or(AT_REST);
        let bodies = vec![body_in_pose(2, 300.0, 400.0, 160.0, AT_REST), body_in_pose(77, 1110.0, 400.0, 160.0, pose)];
        game.update(&frame(bodies, false), W, H, &mut Out::default());
        assert_eq!(game.players.len(), 2);
        assert_eq!((game.players.seats[1].id, game.players.seats[1].data.score), (Some(77), score));
    }

    #[test]
    fn leg_poses_come_only_when_everyone_s_feet_are_in_view() {
        let game = round_with(&[700.0]);
        assert!(game.uses_legs());
        let legs = game.order.iter().filter(|&&i| POSES[i].legs.is_some()).count();
        assert_eq!((game.order.len(), legs), (ROUND_POSES, LEG_POSES_PER_ROUND));

        // Two people, one of whom shows only their top half.
        let mut game = PoseMatch::new(false, 3);
        let bodies = || vec![body_in_pose(1, 400.0, 400.0, 160.0, AT_REST), top_half(body_in_pose(2, 1000.0, 400.0, 160.0, AT_REST))];
        game.update(&frame(bodies(), true), W, H, &mut Out::default());
        while game.target().is_none() {
            game.update(&frame(bodies(), false), W, H, &mut Out::default());
        }
        assert!(!game.uses_legs());
        assert_eq!(game.order.len(), ROUND_POSES);
        assert!(game.order.iter().all(|&i| POSES[i].legs.is_none()));
    }

    #[test]
    fn everyone_in_view_plays_up_to_four() {
        let game = round_with(&[200.0, 500.0, 800.0, 1100.0, 1300.0]);
        assert_eq!(game.players.len(), party::MOST);
    }

    #[test]
    fn someone_who_steps_away_is_not_waited_for() {
        let mut game = round_with(&[400.0, 1000.0]);
        // Player 2 leaves; player 1 gets the pose.
        play(&mut game, 1.0 + HOLD + 0.2, &[(400.0, Some(1.0))]);
        assert_eq!(game.pose_number(), 0, "it waits a moment for player 2");
        play(&mut game, AWAY + REVEAL + 0.2, &[(400.0, Some(0.0))]);
        assert_eq!(game.pose_number(), 1);
    }

    #[test]
    fn kids_gives_more_time_and_a_shorter_hold_and_advanced_less_and_longer() {
        let (kids, advanced) = (tuning(Level::Kids), tuning(Level::Advanced));
        assert!(kids.seconds > POSE_SECONDS && advanced.seconds < POSE_SECONDS);
        assert!(kids.hold < HOLD && advanced.hold > HOLD);
    }

    #[test]
    fn a_round_has_fewer_leg_poses_on_kids_and_more_on_advanced() {
        for (level, wanted) in [(Level::Kids, 1), (Level::Normal, LEG_POSES_PER_ROUND), (Level::Advanced, 5)] {
            let mut game = PoseMatch::new(false, 3);
            let at = |confirm| Input { level, confirm, dt: DT, bodies: vec![body_in_pose(1, 700.0, 400.0, 160.0, AT_REST)], ..Default::default() };
            game.update(&at(true), W, H, &mut Out::default());
            while game.target().is_none() {
                game.update(&at(false), W, H, &mut Out::default());
            }
            let legs = game.order.iter().filter(|&&i| POSES[i].legs.is_some()).count();
            assert_eq!((game.order.len(), legs), (ROUND_POSES, wanted), "{level:?}");
        }
    }
}

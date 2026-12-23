//! Pose Match: a pose appears, and everyone in view races to copy it.
//!
//! The host tracks every body the camera can see. A round is 8 poses, each
//! shown as a stick figure for up to 15 seconds. Copy it like a mirror and
//! hold it for a moment: the sooner you get it, the more it is worth, from
//! 100 points at once down to 10 as the clock runs out. With several players
//! the first to get each pose earns a bonus.
//!
//! A pose is a direction for each upper arm and forearm, and for some poses
//! each thigh and shin too. A body matches when every one of them points
//! within `TOLERANCE` degrees of the pose's. Poses with legs are only used
//! when the camera can see everyone's feet.

use arcade_sdk::ui::{self, AMBER, DIM, Front, GREEN, MUTED, PANEL, PAPER, Phase, Popups, Shell, Standing};
use arcade_sdk::{Body, Game, Input, Joint, Level, Out, Pointer, Rng, Sfx, Shapes, Wave, note, rgb};

/// How long each pose waits to be copied.
pub const POSE_SECONDS: f32 = 15.0;
pub const ROUND_POSES: usize = 8;
/// The count before the first pose, and the pause after each one.
const COUNTDOWN: f32 = 3.0;
const REVEAL: f32 = 1.6;
/// How far, in degrees, each arm segment may point from the pose's.
pub const TOLERANCE: f32 = 30.0;
/// How long a pose must be held to count, so a pose swept through on the way
/// to another does not.
pub const HOLD: f32 = 0.4;
/// Points for a pose matched at once, and when the clock is about to run out.
pub const MOST_POINTS: u32 = 100;
pub const LEAST_POINTS: u32 = 10;
/// For the first to match a pose, when more than one is playing.
pub const FIRST_BONUS: u32 = 20;
pub const MOST_PLAYERS: usize = 4;
const COLORS: [u32; MOST_PLAYERS] = [0x4D8DFF, 0xFF6FB5, 0xB18CFF, 0xFFB020];
/// A player not seen for this long is not waited for.
const AWAY: f32 = 1.0;
/// A whole pose as eight directions in degrees on screen, 0 pointing right
/// and 90 up: the upper arm and forearm on the screen's left, the upper arm
/// and forearm on the screen's right, then the thigh and shin on the
/// screen's left and on the screen's right. In the mirrored picture the
/// limbs on the screen's left are the player's own left arm and leg.
pub type Limbs = [f32; 8];

/// Legs straight down, a little apart.
pub const LEGS_AT_REST: [f32; 4] = [268.0, 268.0, 272.0, 272.0];
/// Standing with arms and legs straight down: how people stand between poses.
pub const AT_REST: Limbs = [265.0, 270.0, 275.0, 270.0, 268.0, 268.0, 272.0, 272.0];
/// How many of a round's poses use the legs, when everyone's feet are in view.
pub const LEG_POSES_PER_ROUND: usize = 3;

/// A pose to copy: four arm directions, and four leg directions for a pose
/// that uses the legs. In a pose without them the legs do not matter.
pub struct Pose {
    pub name: &'static str,
    pub arms: [f32; 4],
    pub legs: Option<[f32; 4]>,
}

impl Pose {
    /// All eight directions, with the legs at rest if the pose leaves them be.
    pub fn limbs(&self) -> Limbs {
        let legs = self.legs.unwrap_or(LEGS_AT_REST);
        [self.arms[0], self.arms[1], self.arms[2], self.arms[3], legs[0], legs[1], legs[2], legs[3]]
    }
}

const fn arms(name: &'static str, arms: [f32; 4]) -> Pose {
    Pose { name, arms, legs: None }
}

const fn body(name: &'static str, arms: [f32; 4], legs: [f32; 4]) -> Pose {
    Pose { name, arms, legs: Some(legs) }
}

pub const POSES: [Pose; 24] = [
    arms("ARMS UP", [95.0, 95.0, 85.0, 85.0]),
    arms("LETTER Y", [135.0, 135.0, 45.0, 45.0]),
    arms("LETTER T", [180.0, 180.0, 0.0, 0.0]),
    arms("LETTER L", [90.0, 90.0, 0.0, 0.0]),
    // Hands meeting over the head.
    arms("LETTER O", [110.0, 20.0, 70.0, 160.0]),
    arms("MUSCLES", [180.0, 90.0, 0.0, 90.0]),
    arms("ROBOT", [180.0, 270.0, 0.0, 270.0]),
    arms("DISCO", [225.0, 225.0, 45.0, 45.0]),
    arms("DISCO, OTHER WAY", [135.0, 135.0, 315.0, 315.0]),
    arms("ONE OUT, ONE UP", [180.0, 180.0, 90.0, 90.0]),
    arms("HANDS ON HEAD", [150.0, 24.0, 30.0, 156.0]),
    arms("HANDS ON HIPS", [225.0, 300.0, 315.0, 240.0]),
    arms("PENGUIN", [225.0, 225.0, 315.0, 315.0]),
    // Elbows out and up, fingertips on the shoulders.
    arms("LETTER M", [150.0, 330.0, 30.0, 210.0]),
    // One arm curled over the head, the other held out low on the same side.
    arms("LETTER C", [100.0, 20.0, 335.0, 335.0]),
    // Arms up like a Y, feet wide apart.
    body("LETTER X", [135.0, 135.0, 45.0, 45.0], [235.0, 235.0, 305.0, 305.0]),
    body("STAR", [180.0, 180.0, 0.0, 0.0], [235.0, 235.0, 305.0, 305.0]),
    // Hands together over the head, one foot against the other knee.
    body("TREE", [105.0, 60.0, 75.0, 120.0], [268.0, 268.0, 330.0, 200.0]),
    // Arms up, one knee lifted out to the side.
    body("ON ONE LEG", [95.0, 95.0, 85.0, 85.0], [268.0, 268.0, 340.0, 270.0]),
    // Arms out, a deep step to one side.
    body("SIDE LUNGE", [180.0, 180.0, 0.0, 0.0], [210.0, 270.0, 300.0, 300.0]),
    // Fists up, one leg kicked straight out.
    body("SIDE KICK", [225.0, 100.0, 315.0, 80.0], [268.0, 268.0, 350.0, 350.0]),
    // One arm straight up, the other up and out, and the leg below it out to the side.
    body("LETTER K", [90.0, 90.0, 45.0, 45.0], [268.0, 268.0, 315.0, 315.0]),
    // Straight arms meeting in a point over the head, feet wide apart.
    body("LETTER A", [68.0, 68.0, 112.0, 112.0], [232.0, 232.0, 308.0, 308.0]),
    // Arms out for balance, one knee lifted out to the side.
    body("FLAMINGO", [180.0, 180.0, 0.0, 0.0], [268.0, 268.0, 345.0, 270.0]),
];

/// The direction from one point on screen to another, in degrees: 0 is
/// right and 90 is up.
fn direction(from: (f32, f32), to: (f32, f32)) -> f32 {
    (from.1 - to.1).atan2(to.0 - from.0).to_degrees().rem_euclid(360.0)
}

/// The angle between two directions, 0 to 180.
fn gap(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

/// A body's four arm directions, the arm on the screen's left first, if
/// both shoulders, elbows and wrists can be seen. Which arm is which is
/// decided by where the shoulders are on screen, not by Vision's names.
pub fn arms_of(body: &Body) -> Option<[f32; 4]> {
    let arm = |s: Joint, e: Joint, w: Joint| Some((body.joint(s)?, body.joint(e)?, body.joint(w)?));
    let a = arm(Joint::LeftShoulder, Joint::LeftElbow, Joint::LeftWrist)?;
    let b = arm(Joint::RightShoulder, Joint::RightElbow, Joint::RightWrist)?;
    let (l, r) = if a.0.0 <= b.0.0 { (a, b) } else { (b, a) };
    Some([direction(l.0, l.1), direction(l.1, l.2), direction(r.0, r.1), direction(r.1, r.2)])
}

/// A body's four leg directions, the leg on the screen's left first, if
/// both hips, knees and ankles can be seen.
pub fn legs_of(body: &Body) -> Option<[f32; 4]> {
    let leg = |h: Joint, k: Joint, a: Joint| Some((body.joint(h)?, body.joint(k)?, body.joint(a)?));
    let a = leg(Joint::LeftHip, Joint::LeftKnee, Joint::LeftAnkle)?;
    let b = leg(Joint::RightHip, Joint::RightKnee, Joint::RightAnkle)?;
    let (l, r) = if a.0.0 <= b.0.0 { (a, b) } else { (b, a) };
    Some([direction(l.0, l.1), direction(l.1, l.2), direction(r.0, r.1), direction(r.1, r.2)])
}

/// How far directions are from a pose's: the worst of them, in degrees.
pub fn miss(limbs: &[f32], pose: &[f32]) -> f32 {
    limbs.iter().zip(pose).map(|(&a, &b)| gap(a, b)).fold(0.0, f32::max)
}

/// How far a body is from a pose, if the camera can see the limbs it uses.
pub fn body_miss(body: &Body, pose: &Pose) -> Option<f32> {
    let off = miss(&arms_of(body)?, &pose.arms);
    match pose.legs {
        Some(legs) => Some(off.max(miss(&legs_of(body)?, &legs))),
        None => Some(off),
    }
}

/// Points for matching a pose `elapsed` seconds after it appeared, on Normal.
pub fn points_at(elapsed: f32) -> u32 {
    points_in(elapsed, POSE_SECONDS)
}

/// Points for matching a pose `elapsed` seconds into the `seconds` it is up for.
fn points_in(elapsed: f32, seconds: f32) -> u32 {
    let left = (1.0 - elapsed / seconds).clamp(0.0, 1.0);
    (LEAST_POINTS as f32 + (MOST_POINTS - LEAST_POINTS) as f32 * left).round() as u32
}

/// The numbers that differ between the difficulty levels.
pub struct Tuning {
    /// How long each pose is up for.
    pub seconds: f32,
    /// How far off, in degrees, a limb may be and still match.
    pub tolerance: f32,
    /// How long the pose has to be held.
    pub hold: f32,
    /// How many of a round's poses use the legs, when the legs are in view.
    pub leg_poses: usize,
}

pub fn tuning(level: Level) -> Tuning {
    level.pick(
        // No looser than 35: standing at rest is 40 degrees from the nearest pose.
        Tuning { seconds: 20.0, tolerance: 35.0, hold: 0.3, leg_poses: 1 },
        Tuning { seconds: POSE_SECONDS, tolerance: TOLERANCE, hold: HOLD, leg_poses: LEG_POSES_PER_ROUND },
        Tuning { seconds: 10.0, tolerance: 22.0, hold: 0.6, leg_poses: 5 },
    )
}

/// A body standing in `limbs`, its neck at (`x`, `y`) and `size` pixels from
/// neck to hips: for tests and the scripted checks.
pub fn body_in_pose(id: u32, x: f32, y: f32, size: f32, limbs: Limbs) -> Body {
    let arms = &limbs[..4];
    let mut body = Body { id, joints: [None; Joint::COUNT] };
    let toward = |from: (f32, f32), degrees: f32, length: f32| {
        let a = degrees.to_radians();
        (from.0 + a.cos() * length, from.1 - a.sin() * length)
    };
    let mut set = |joint: Joint, at: (f32, f32)| body.joints[joint as usize] = Some(at);
    let (left_shoulder, right_shoulder) = ((x - size * 0.4, y), (x + size * 0.4, y));
    let left_elbow = toward(left_shoulder, arms[0], size * 0.55);
    let right_elbow = toward(right_shoulder, arms[2], size * 0.55);
    set(Joint::Nose, (x, y - size * 0.4));
    set(Joint::Neck, (x, y));
    set(Joint::LeftShoulder, left_shoulder);
    set(Joint::RightShoulder, right_shoulder);
    set(Joint::LeftElbow, left_elbow);
    set(Joint::RightElbow, right_elbow);
    set(Joint::LeftWrist, toward(left_elbow, arms[1], size * 0.5));
    set(Joint::RightWrist, toward(right_elbow, arms[3], size * 0.5));
    let (left_hip, right_hip) = ((x - size * 0.28, y + size), (x + size * 0.28, y + size));
    let left_knee = toward(left_hip, limbs[4], size * 0.55);
    let right_knee = toward(right_hip, limbs[6], size * 0.55);
    set(Joint::LeftHip, left_hip);
    set(Joint::RightHip, right_hip);
    set(Joint::LeftKnee, left_knee);
    set(Joint::RightKnee, right_knee);
    set(Joint::LeftAnkle, toward(left_knee, limbs[5], size * 0.55));
    set(Joint::RightAnkle, toward(right_knee, limbs[7], size * 0.55));
    body
}

struct Player {
    /// The host's id for this player's body, while it is in view.
    body: Option<u32>,
    /// Where they were last seen, across the screen.
    x: f32,
    /// Their number, from 1, and colour.
    number: usize,
    score: u32,
    /// Seconds into the current pose at which they matched it.
    matched: Option<f32>,
    /// How long they have held the current pose so far.
    hold: f32,
    /// Seconds since they were last seen.
    unseen: f32,
    /// How close they are to the pose, 0 to 1, for the meter.
    close: f32,
    /// How long each matched pose took them.
    times: Vec<f32>,
    firsts: u32,
}

impl Player {
    fn color(&self) -> u32 {
        COLORS[(self.number - 1) % COLORS.len()]
    }

    fn label(&self) -> String {
        format!("PLAYER {}", self.number)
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
    players: Vec<Player>,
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
            players: Vec::new(),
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

    /// For the test bot: the centre of the button that starts a round, if one is showing.
    pub fn button(&self) -> Option<(f32, f32)> {
        self.shell.button()
    }

    /// For the test bot: each player's (score, poses matched, firsts), by number.
    pub fn standings(&self) -> Vec<(u32, u32, u32)> {
        self.players.iter().map(|p| (p.score, p.times.len() as u32, p.firsts)).collect()
    }

    /// For the test bot: which pose of the round is up, from 0.
    pub fn pose_number(&self) -> usize {
        self.index
    }

    /// Matches the bodies in view to the players: by the host's id first,
    /// then a lost player to the nearest new body where they were. Anyone
    /// else in view joins, up to `MOST_PLAYERS`.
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
        for body in free {
            if self.players.len() >= MOST_PLAYERS {
                break;
            }
            self.players.push(Player {
                body: Some(body.id),
                x: body.center().unwrap().0,
                number: self.players.len() + 1,
                score: 0,
                matched: None,
                hold: 0.0,
                unseen: 0.0,
                close: 0.0,
                times: Vec::new(),
                firsts: 0,
            });
            seen.push(Some(body));
        }
        for (player, body) in self.players.iter_mut().zip(&seen) {
            match body {
                Some(body) => {
                    player.body = Some(body.id);
                    player.x = body.center().unwrap().0;
                    player.unseen = 0.0;
                }
                None => {
                    player.unseen += dt;
                    player.body = None;
                }
            }
        }
        seen
    }

    fn next_pose(&mut self, out: &mut Out) {
        self.stage = Stage::Posing(0.0);
        self.flash = 1.0;
        for player in &mut self.players {
            (player.matched, player.hold, player.close) = (None, 0.0, 0.0);
        }
        for (i, step) in [0.0, 4.0, 7.0].into_iter().enumerate() {
            out.play(Sfx::new(Wave::Triangle, note(step), note(step), 0.18, 0.2).after(0.07 * i as f32));
        }
    }

    fn finish(&mut self, out: &mut Out) {
        if self.players.len() >= 2 {
            self.shell.finish_versus(out);
        } else {
            let score = self.players.first().map_or(0, |p| p.score);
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
        let seen = self.find_players(&input.bodies, dt, w);

        match self.stage {
            Stage::Countdown(left) => {
                let in_view: Vec<&Body> = seen.iter().flatten().copied().collect();
                self.frames += 1;
                self.feet_frames += (!in_view.is_empty() && in_view.iter().all(|b| legs_of(b).is_some())) as u32;
                let left_now = left - dt;
                if left_now.ceil() < left.ceil() && left_now > 0.0 {
                    out.play(ui::sfx_tick());
                }
                if left_now > 0.0 {
                    self.stage = Stage::Countdown(left_now);
                    return;
                }
                // Number the players from the left, as they stand now.
                self.players.sort_by(|a, b| a.x.total_cmp(&b.x));
                self.players.iter_mut().enumerate().for_each(|(i, p)| p.number = i + 1);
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
                let mut anyone_matched = self.players.iter().any(|p| p.matched.is_some());
                for (player, body) in self.players.iter_mut().zip(&seen) {
                    if player.matched.is_some() {
                        continue;
                    }
                    let off = body.and_then(|body| body_miss(body, pose));
                    player.close = off.map_or(0.0, |off| (1.0 - off / 120.0).clamp(0.0, 1.0));
                    // A frame where the pose slips only takes back some of the hold.
                    if off.is_some_and(|off| off <= t.tolerance) {
                        player.hold += dt;
                    } else {
                        player.hold = (player.hold - dt * 2.0).max(0.0);
                    }
                    if player.hold < t.hold {
                        continue;
                    }
                    let first = several && !anyone_matched;
                    let points = points_in(elapsed, t.seconds) + if first { FIRST_BONUS } else { 0 };
                    player.matched = Some(elapsed);
                    player.times.push(elapsed);
                    player.score += points;
                    player.firsts += first as u32;
                    anyone_matched = true;
                    let head = body.and_then(|b| b.joint(Joint::Nose).or(b.center())).unwrap_or((player.x, h * 0.3));
                    let text = if first { format!("FIRST! +{points}") } else { format!("+{points}") };
                    self.popups.add(head.0, head.1 + 40.0 * h / 900.0, text, if first { AMBER } else { GREEN });
                    for (i, step) in [7.0, 12.0, 16.0, 19.0].into_iter().enumerate() {
                        out.play_at(Sfx::new(Wave::Sine, note(step), note(step), 0.16, 0.25).after(0.05 * i as f32), head.0, w);
                    }
                }
                let waiting = self.players.iter().any(|p| p.matched.is_none() && p.unseen < AWAY);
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
                let people = match input.bodies.len() {
                    0 => ("NOBODY IN VIEW YET. STAND BACK SO THE CAMERA SEES YOUR HEAD, ARMS AND HANDS.".to_string(), AMBER),
                    1 => ("1 PERSON IN VIEW. EVERYONE IN VIEW PLAYS, UP TO 4.".to_string(), GREEN),
                    n => (format!("{n} PEOPLE IN VIEW. EVERYONE IN VIEW PLAYS, UP TO 4."), GREEN),
                };
                g.text_centered(w / 2.0, 506.0 * u + 46.0 * u, 2.4 * u, &people.0, rgb(people.1, 1.0));
                if !input.bodies.is_empty() {
                    let (text, color) = feet_line(&input.bodies);
                    g.text_centered(w / 2.0, 506.0 * u + 78.0 * u, 2.0 * u, text, rgb(color, 1.0));
                }
            }
            Phase::Playing => self.render_round(g, input),
            Phase::Over { .. } => {
                if self.players.len() >= 2 {
                    let standings: Vec<Standing> = self
                        .players
                        .iter()
                        .map(|p| Standing { label: p.label(), color: p.color(), score: p.score, detail: summary(p), portrait: None })
                        .collect();
                    self.shell.draw_standings(g, input, "POSE MATCH   ROUND OVER", &standings);
                    return;
                }
                let empty = Vec::new();
                let times = self.players.first().map_or(&empty, |p| &p.times);
                let fastest = times.iter().copied().reduce(f32::min).map_or("-".to_string(), |t| format!("{t:.1} S"));
                let average = if times.is_empty() { "-".to_string() } else { format!("{:.1} S", times.iter().sum::<f32>() / times.len() as f32) };
                let score = self.players.first().map_or(0, |p| p.score);
                let stats = [
                    ("POSES MATCHED", format!("{} OF {ROUND_POSES}", times.len()), PAPER),
                    ("FASTEST", fastest, AMBER),
                    ("AVERAGE", average, PAPER),
                ];
                self.shell.draw_over(g, input, "POSE MATCH   ROUND OVER", score, stats);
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

    fn open_palm_pauses(&self) -> bool {
        // Poses are struck with open hands, so they cannot also mean "pause".
        false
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
            let player = self.players.iter().find(|p| p.body == Some(body.id));
            let color = match player {
                Some(p) if p.matched.is_some() => GREEN,
                Some(p) => p.color(),
                None => DIM,
            };
            ui::draw_body(g, body, color, 1.0);
            let Some(player) = player else { continue };
            // Their number just above their head, with a tick once they
            // have the pose, or a ring filling round their head while they hold it.
            let head = body.joint(Joint::Nose).or(body.center()).unwrap();
            let ring = ui::shoulder_width(body).map_or(40.0 * u, |w| w * 0.3);
            let label_y = head.1 - ring - 44.0 * u;
            let label = format!("P{}", player.number);
            g.text_centered(head.0, label_y, 2.8 * u, &label, rgb(player.color(), 1.0));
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
            self.shell.draw_score(g, self.players.first().map_or(0, |p| p.score));
        } else {
            for (i, player) in self.players.iter().enumerate() {
                let y = 24.0 * u + i as f32 * 74.0 * u;
                let alpha = if player.unseen >= AWAY { 0.45 } else { 1.0 };
                g.rrect(28.0 * u, y, 300.0 * u, 64.0 * u, 16.0 * u, rgb(PANEL, 0.78));
                g.rect(28.0 * u, y + 12.0 * u, 7.0 * u, 40.0 * u, rgb(player.color(), alpha));
                g.text(52.0 * u, y + 22.0 * u, 2.4 * u, &format!("P{}", player.number), rgb(player.color(), alpha));
                g.text_right(250.0 * u, y + 14.0 * u, 5.0 * u, &player.score.to_string(), rgb(PAPER, alpha));
                if player.matched.is_some() {
                    draw_tick(g, 290.0 * u, y + 32.0 * u, 16.0 * u);
                } else if posing {
                    // How close they are.
                    g.rrect(268.0 * u, y + 46.0 * u, 44.0 * u, 6.0 * u, 3.0 * u, rgb(0xFFFFFF, 0.12));
                    g.rrect(268.0 * u, y + 46.0 * u, 44.0 * u * player.close, 6.0 * u, 3.0 * u, rgb(player.color(), alpha));
                }
            }
        }
        self.popups.draw(g);

        let feet_hidden = pose.is_some_and(|p| p.legs.is_some()) && input.bodies.iter().any(|b| legs_of(b).is_none());
        let hint = if input.bodies.is_empty() {
            Some(("STAND BACK SO THE CAMERA SEES YOUR HEAD, ARMS AND HANDS", AMBER))
        } else if posing && feet_hidden {
            Some(("THIS POSE USES YOUR LEGS: STAND BACK SO YOUR FEET ARE IN VIEW", AMBER))
        } else if self.index == 0 && posing && self.players.iter().all(|p| p.matched.is_none()) {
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
    if !bodies.is_empty() && bodies.iter().all(|b| legs_of(b).is_some()) {
        ("FEET IN VIEW: THERE WILL BE LEG POSES TOO.", GREEN)
    } else {
        ("FEET NOT IN VIEW: ARM POSES ONLY. STAND FURTHER BACK FOR LEG POSES.", AMBER)
    }
}

/// A stick figure in `pose`, its neck at (`x`, `y`), `size` from neck to
/// hips. In a pose that leaves the legs be, they stand a little apart.
fn draw_figure(g: &mut Shapes, x: f32, y: f32, size: f32, pose: &Pose, color: [f32; 4], width: f32) {
    let toward = |from: (f32, f32), degrees: f32, length: f32| {
        let a = degrees.to_radians();
        (from.0 + a.cos() * length, from.1 - a.sin() * length)
    };
    let (left, right) = ((x - size * 0.4, y), (x + size * 0.4, y));
    let hips = ((x - size * 0.16, y + size), (x + size * 0.16, y + size));
    // Head, shoulders, body and hips.
    g.circle(x, y - size * 0.42, size * 0.27, color);
    g.line(left.0, left.1, right.0, right.1, width, color);
    g.line(x, y, x, y + size, width, color);
    g.line(hips.0.0, hips.0.1, hips.1.0, hips.1.1, width, color);
    let legs = pose.legs.unwrap_or([258.0, 262.0, 282.0, 278.0]);
    let limbs = [
        (left, pose.arms[0], pose.arms[1], 0.55, 0.5),
        (right, pose.arms[2], pose.arms[3], 0.55, 0.5),
        (hips.0, legs[0], legs[1], 0.5, 0.5),
        (hips.1, legs[2], legs[3], 0.5, 0.5),
    ];
    for (i, (start, first, second, a, b)) in limbs.into_iter().enumerate() {
        let joint = toward(start, first, size * a);
        let end = toward(joint, second, size * b);
        g.line(start.0, start.1, joint.0, joint.1, width, color);
        g.line(joint.0, joint.1, end.0, end.1, width, color);
        g.circle(joint.0, joint.1, width * 0.5, color);
        // Hands are round; feet flat.
        if i < 2 {
            g.circle(end.0, end.1, width * 0.9, color);
        } else {
            g.circle(end.0, end.1, width * 0.6, color);
        }
    }
}

/// The pose with this name.
fn pose_named(name: &str) -> &'static Pose {
    POSES.iter().find(|p| p.name == name).expect("a pose by that name")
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
    let figures = [(-105.0, "ARMS UP", COLORS[0]), (0.0, "STAR", COLORS[1]), (105.0, "TREE", COLORS[2])];
    for (dx, name, color) in figures {
        draw_figure(g, cx + dx * u, cy - 22.0 * u, 26.0 * u, pose_named(name), rgb(color, 1.0), 5.0 * u);
    }
}

arcade_sdk::export_game!(pose_match, PoseMatch, cover);

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_body_built_in_a_pose_reads_back_as_that_pose() {
        for pose in &POSES {
            let body = body_in_pose(1, 700.0, 400.0, 160.0, pose.limbs());
            assert!(body_miss(&body, pose).unwrap() < 0.5, "{}", pose.name);
        }
    }

    /// A body with no hips, knees or ankles: the camera sees only the top half.
    fn top_half(mut body: Body) -> Body {
        for joint in [Joint::LeftHip, Joint::RightHip, Joint::LeftKnee, Joint::RightKnee, Joint::LeftAnkle, Joint::RightAnkle] {
            body.joints[joint as usize] = None;
        }
        body
    }

    #[test]
    fn a_leg_pose_needs_the_legs_and_an_arm_pose_does_not() {
        let star = pose_named("STAR");
        let body = body_in_pose(1, 700.0, 400.0, 160.0, star.limbs());
        assert_eq!(body_miss(&top_half(body.clone()), star), None);
        // Arms right but legs together: not a star.
        let mut limbs = star.limbs();
        limbs[4..].copy_from_slice(&LEGS_AT_REST);
        assert!(body_miss(&body_in_pose(1, 700.0, 400.0, 160.0, limbs), star).unwrap() > TOLERANCE);
        // The letter T, whatever the legs are doing or whether they can be seen.
        let t = pose_named("LETTER T");
        assert!(body_miss(&body, t).unwrap() < 0.5);
        assert!(body_miss(&top_half(body_in_pose(1, 700.0, 400.0, 160.0, t.limbs())), t).unwrap() < 0.5);
    }

    #[test]
    fn no_pose_is_matched_by_standing_with_arms_down_or_by_another_pose() {
        for pose in &POSES {
            assert!(miss(&AT_REST, &pose.limbs()) > TOLERANCE, "{} is matched by standing at rest", pose.name);
            for other in POSES.iter().filter(|other| other.name != pose.name) {
                assert!(miss(&other.limbs(), &pose.limbs()) > TOLERANCE, "{} matches {}", other.name, pose.name);
            }
        }
    }

    #[test]
    fn which_arm_is_which_goes_by_the_screen_not_by_name() {
        let pose = pose_named("TREE");
        let mut body = body_in_pose(1, 700.0, 400.0, 160.0, pose.limbs());
        // Swap Vision's left and right names: the arms are still where they are.
        body.joints.swap(Joint::LeftShoulder as usize, Joint::RightShoulder as usize);
        body.joints.swap(Joint::LeftElbow as usize, Joint::RightElbow as usize);
        body.joints.swap(Joint::LeftWrist as usize, Joint::RightWrist as usize);
        body.joints.swap(Joint::LeftHip as usize, Joint::RightHip as usize);
        body.joints.swap(Joint::LeftKnee as usize, Joint::RightKnee as usize);
        body.joints.swap(Joint::LeftAnkle as usize, Joint::RightAnkle as usize);
        assert!(body_miss(&body, pose).unwrap() < 0.5);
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
        let first = points_at(1.0 + HOLD) + FIRST_BONUS;
        let second = points_at(5.0 + HOLD);
        assert!(standings[0].0.abs_diff(first) <= 1, "{standings:?}, expected about {first}");
        assert!(standings[1].0.abs_diff(second) <= 1, "{standings:?}, expected about {second}");
        assert_eq!((standings[0].2, standings[1].2), (1, 0));
        // Both got it, so the next pose comes after the reveal.
        play(&mut game, REVEAL, &[(400.0, None), (1000.0, None)]);
        assert_eq!(game.pose_number(), 1);
    }

    #[test]
    fn a_pose_only_flicked_through_does_not_count() {
        let mut game = round_with(&[700.0]);
        let pose = game.target().unwrap();
        for i in 0..200 {
            // In the pose for a moment in every half second: never long enough.
            let arms = if i % 60 < (HOLD / DT) as usize / 2 { pose } else { AT_REST };
            game.update(&frame(vec![body_in_pose(1, 700.0, 400.0, 160.0, arms)], false), W, H, &mut Out::default());
        }
        assert_eq!(game.standings()[0], (0, 0, 0));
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
        assert_eq!(game.players.iter().map(|p| (p.number, p.x.round())).collect::<Vec<_>>(), [(1, 300.0), (2, 1100.0)]);
        play(&mut game, 2.0, &[(1100.0, Some(0.5)), (300.0, None)]);
        let score = game.players[1].score;
        assert!(score > 0);
        // The host loses the right-hand person and finds them again under a new id.
        let pose = game.target().unwrap_or(AT_REST);
        let bodies = vec![body_in_pose(2, 300.0, 400.0, 160.0, AT_REST), body_in_pose(77, 1110.0, 400.0, 160.0, pose)];
        game.update(&frame(bodies, false), W, H, &mut Out::default());
        assert_eq!(game.players.len(), 2);
        assert_eq!((game.players[1].body, game.players[1].score), (Some(77), score));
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
        assert_eq!(game.players.len(), MOST_PLAYERS);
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
    fn kids_allows_a_looser_match_but_not_one_made_by_standing_at_rest() {
        let (kids, advanced) = (tuning(Level::Kids), tuning(Level::Advanced));
        assert!(kids.tolerance > TOLERANCE && advanced.tolerance < TOLERANCE);
        assert!(kids.seconds > POSE_SECONDS && advanced.seconds < POSE_SECONDS);
        // With a few degrees to spare, for a camera that is a little out.
        // (Two pairs of poses that differ only in how far apart the feet
        // are, such as the letters X and Y, do match each other on Kids.)
        for pose in &POSES {
            assert!(miss(&AT_REST, &pose.limbs()) >= kids.tolerance + 5.0, "{} is matched on Kids by standing at rest", pose.name);
        }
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

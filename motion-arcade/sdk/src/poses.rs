//! Whole-body poses, for games in which players copy one: the poses, how a
//! body is judged against one, and the figure that shows it.
//!
//! ```ignore
//! let judged = poses::judge(body, poses::named("STAR"), &Leniency::at(input.level));
//! if judged.matches { /* they have it, in this frame */ }
//! ```
//!
//! A pose is a direction for each upper arm and forearm, and for some poses
//! each thigh and shin too. A body is judged as a whole: by how far its limbs
//! are from the pose's on average, the upper arms and thighs counting for
//! more than the forearms and shins, so that one sloppy limb does not spoil a
//! pose anyone would recognise. It must also be clearly nearer the pose than
//! it is to just standing there, and a limb the camera has lost for a moment
//! counts neither way.
//!
//! `judge` looks at one body in one frame and keeps nothing: how long a pose
//! has to be held is up to the game.

use crate::{Body, Joint, Level, Shapes};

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

/// How many of the poses use only the arms. They come first.
pub const ARM_POSES: usize = 19;

pub const POSES: [Pose; 36] = [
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
    // One elbow out and the hand up, the other arm hanging.
    arms("WAVE HELLO", [180.0, 100.0, 275.0, 270.0]),
    // Fingertips to the forehead, the other arm hanging.
    arms("SALUTE", [265.0, 270.0, 20.0, 150.0]),
    // A hand on the hip for a handle, the other arm up for a spout.
    arms("TEAPOT", [225.0, 300.0, 20.0, 65.0]),
    // Elbows out low, hands up and out.
    arms("JAZZ HANDS", [225.0, 130.0, 315.0, 50.0]),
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
    // Hands on hips, feet wide apart.
    body("SUPERHERO", [225.0, 300.0, 315.0, 240.0], [240.0, 240.0, 300.0, 300.0]),
    // One hand pointing up, the other arm out low, feet wide apart.
    body("SUPERSTAR", [175.0, 90.0, 315.0, 310.0], [238.0, 238.0, 302.0, 302.0]),
    // Hands on top of the head, elbows out, feet wide apart.
    body("CROWN", [150.0, 24.0, 30.0, 156.0], [240.0, 240.0, 300.0, 300.0]),
    // One arm out, one hand on the hip, one foot against the other knee.
    body("STORK", [182.0, 180.0, 315.0, 240.0], [268.0, 268.0, 330.0, 200.0]),
    // Arms straight and tipped to one side, the leg on the high side out.
    body("AIRPLANE", [205.0, 205.0, 25.0, 25.0], [268.0, 268.0, 320.0, 320.0]),
    // Arms in a ring over the head, one toe pointed out to the side.
    body("BALLERINA", [110.0, 20.0, 70.0, 160.0], [268.0, 268.0, 305.0, 305.0]),
    // One hand up high, the other up low, feet apart.
    body("CHARLESTON", [190.0, 95.0, 305.0, 50.0], [245.0, 245.0, 295.0, 295.0]),
    // One arm hanging, the other showing the way, and a step towards it.
    body("THIS WAY", [258.0, 265.0, 315.0, 20.0], [268.0, 268.0, 303.0, 303.0]),
];

/// The pose with this name. There must be one.
pub fn named(name: &str) -> &'static Pose {
    POSES.iter().find(|p| p.name == name).expect("a pose by that name")
}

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

/// A body's eight limb directions, in the order of `Limbs`, each `None` if
/// the camera cannot see both its ends, or sees it so nearly end on that it
/// could point anywhere. Which arm and which leg is which is decided by where
/// the shoulders and the hips are on screen, and by Vision's names only when
/// one of the pair is hidden.
pub fn limbs_of(body: &Body) -> [Option<f32>; 8] {
    use Joint::*;
    let pair = |left: [Joint; 3], right: [Joint; 3]| {
        let crossed = body.joint(left[0]).zip(body.joint(right[0])).is_some_and(|(l, r)| l.0 > r.0);
        let (l, r) = if crossed { (right, left) } else { (left, right) };
        let line = |from: Joint, to: Joint| Some((body.joint(from)?, body.joint(to)?));
        let length = |line: Option<((f32, f32), (f32, f32))>| line.map_or(0.0, |(a, b)| (a.0 - b.0).hypot(a.1 - b.1));
        let limb = |[a, b, c]: [Joint; 3]| {
            let (first, second) = (line(a, b), line(b, c));
            let (first_length, second_length) = (length(first), length(second));
            // The longer one shows how long the other should be.
            [
                first.filter(|_| first_length > END_ON * second_length).map(|(a, b)| direction(a, b)),
                second.filter(|_| second_length > END_ON * first_length).map(|(b, c)| direction(b, c)),
            ]
        };
        let ([a, b], [c, d]) = (limb(l), limb(r));
        [a, b, c, d]
    };
    let arms = pair([LeftShoulder, LeftElbow, LeftWrist], [RightShoulder, RightElbow, RightWrist]);
    let legs = pair([LeftHip, LeftKnee, LeftAnkle], [RightHip, RightKnee, RightAnkle]);
    [arms[0], arms[1], arms[2], arms[3], legs[0], legs[1], legs[2], legs[3]]
}

/// A forearm that looks shorter than this share of the upper arm, or the
/// other way round, points almost straight at the camera or away from it.
const END_ON: f32 = 0.25;

/// Whether the camera can see both of a body's legs, down to the ankles.
pub fn legs_in_view(body: &Body) -> bool {
    use Joint::*;
    [LeftHip, RightHip, LeftKnee, RightKnee, LeftAnkle, RightAnkle].iter().all(|&joint| body.joint(joint).is_some())
}

/// How exactly a pose has to be copied. Start from `Leniency::at` and change
/// a field only if a game must: the fields may change, `at` will not.
#[derive(Clone, Copy, Debug)]
pub struct Leniency {
    pub arms: Limits,
    /// For the poses that use the legs.
    pub legs: Limits,
    /// How much of the arms, and of the legs, must be seen to be sure,
    /// from 0 to 1.
    pub seen: f32,
    /// In a pose on one leg, a foot this far off the ground is enough,
    /// whatever its knee is doing: a share of the length of the leg.
    pub lift: f32,
}

/// How far a pair of arms or legs may be from a pose's.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// In degrees, on average.
    pub average: f32,
    /// In degrees, for any one limb.
    pub worst: f32,
    /// How far it may be from the pose for each degree it is from standing
    /// at rest. At 1 it must be nearer the pose, and under 1 clearly so.
    /// This and not a tight limit is what tells a pose near standing at
    /// rest, such as PENGUIN, from somebody just standing there.
    pub from_rest: f32,
}

impl Leniency {
    /// What each difficulty level asks for. The legs are allowed more than
    /// the arms: a wide step or a lifted knee is hard for a small child.
    pub fn at(level: Level) -> Leniency {
        let limits = |average, worst, from_rest| Limits { average, worst, from_rest };
        level.pick(
            Leniency { arms: limits(36.0, 60.0, 1.0), legs: limits(45.0, 90.0, 1.6), seen: 0.6, lift: 0.15 },
            Leniency { arms: limits(32.0, 55.0, 1.0), legs: limits(38.0, 75.0, 1.3), seen: 0.65, lift: 0.2 },
            Leniency { arms: limits(23.0, 38.0, 0.8), legs: limits(28.0, 55.0, 0.9), seen: 0.65, lift: 0.3 },
        )
    }
}

/// How well a body copies a pose, in one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Judged {
    /// From 0, nothing like it, to 1, exactly it. A body that matches is
    /// always at 0.5 or more, and one that does not is always below. It is
    /// measured against what the level allows, so the same body is closer
    /// on Kids than on Advanced.
    pub closeness: f32,
    /// Whether it is near enough to count.
    pub matches: bool,
    /// Whether enough of the body could be seen to tell. If not, it does not
    /// match and its closeness is 0, but it may well be right.
    pub seen: bool,
}

impl Judged {
    /// How good a match it is, if it is one.
    pub fn grade(&self) -> Option<Grade> {
        self.matches.then(|| Grade::of(self.closeness))
    }
}

/// How good a match is, in a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade {
    Good,
    Great,
    Perfect,
}

impl Grade {
    /// The grade of a match this close.
    pub fn of(closeness: f32) -> Grade {
        match closeness {
            c if c >= 0.8 => Grade::Perfect,
            c if c >= 0.65 => Grade::Great,
            _ => Grade::Good,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Grade::Good => "GOOD",
            Grade::Great => "GREAT",
            Grade::Perfect => "PERFECT",
        }
    }
}

/// How much an upper arm or thigh counts, and a forearm or shin. The first is
/// held on purpose and read well; the second droops, and is lost more often.
const WEIGHTS: [f32; 2] = [1.0, 0.6];

/// How far some limbs are from a pose's, on average and in degrees, leaving
/// out those that cannot be seen.
#[derive(Default)]
struct Off {
    average: f32,
    /// The one furthest out.
    worst: f32,
    /// How far they are from standing at rest.
    from_rest: f32,
    /// How far the pose is from standing at rest.
    asked: f32,
    /// How much of them could be seen, 0 to 1.
    seen: f32,
}

impl Off {
    /// Limbs come in pairs, an upper arm and a forearm or a thigh and a shin.
    fn measure(limbs: &[Option<f32>], wanted: &[f32], rest: &[f32]) -> Off {
        let (mut off, mut all) = (Off::default(), 0.0);
        for (i, (&wanted, &rest)) in wanted.iter().zip(rest).enumerate() {
            let weight = WEIGHTS[i % 2];
            all += weight;
            let Some(limb) = limbs[i] else { continue };
            off.average += weight * gap(limb, wanted);
            off.worst = off.worst.max(gap(limb, wanted));
            off.from_rest += weight * gap(limb, rest);
            off.asked += weight * gap(wanted, rest);
            off.seen += weight;
        }
        for sum in [&mut off.average, &mut off.from_rest, &mut off.asked] {
            *sum /= off.seen.max(0.01);
        }
        off.seen /= all;
        off
    }

    /// How much of what is allowed has been used up. Up to 1 is a match.
    fn used(&self, limits: &Limits) -> f32 {
        (self.average / limits.average).max(self.worst / limits.worst).max(self.unmoved(limits.from_rest))
    }

    /// How far they are from the pose for each degree they are from standing
    /// at rest, as a share of what is allowed. A pose that leaves them at
    /// rest asks for no moving.
    fn unmoved(&self, allowed: f32) -> f32 {
        if self.asked < 10.0 { 0.0 } else { self.average / (allowed * self.from_rest).max(0.01) }
    }
}

/// How far the foot on the screen's right is above the other one in a pose,
/// or below if it is negative, as a share of the leg's length.
fn lift_in(legs: &[f32; 4]) -> f32 {
    let drop = |thigh: f32, shin: f32| -(thigh.to_radians().sin() + shin.to_radians().sin()) / 2.0;
    drop(legs[0], legs[1]) - drop(legs[2], legs[3])
}

/// The same in a body, if both its legs can be seen.
fn lift_of(body: &Body) -> Option<f32> {
    use Joint::*;
    let leg = |hip, knee, ankle| Some((body.joint(hip)?, body.joint(knee)?, body.joint(ankle)?));
    let (a, b) = (leg(LeftHip, LeftKnee, LeftAnkle)?, leg(RightHip, RightKnee, RightAnkle)?);
    let (l, r) = if a.0.0 <= b.0.0 { (a, b) } else { (b, a) };
    let length = |leg: ((f32, f32), (f32, f32), (f32, f32))| (leg.0.0 - leg.1.0).hypot(leg.0.1 - leg.1.1) + (leg.1.0 - leg.2.0).hypot(leg.1.1 - leg.2.1);
    Some((l.2.1 - r.2.1) / length(l).max(length(r)).max(1.0))
}

/// Judges a body, as it is in this frame, against a pose.
pub fn judge(body: &Body, pose: &Pose, leniency: &Leniency) -> Judged {
    let limbs = limbs_of(body);
    let both = Off::measure(&limbs[..4], &pose.arms, &AT_REST[..4]);
    if both.seen < leniency.seen {
        return Judged::default();
    }
    let mut used = both.used(&leniency.arms);
    for arm in [0..2, 2..4] {
        let one = Off::measure(&limbs[arm.clone()], &pose.arms[arm.clone()], &AT_REST[arm]);
        used = used.max(one.unmoved(ONE_ARM_FROM_REST));
    }
    if let Some(wanted) = &pose.legs {
        let legs = Off::measure(&limbs[4..], wanted, &LEGS_AT_REST);
        // Small children lift a knee forwards, not out to the side as in the
        // picture, and seen from the front that is no direction at all. That
        // the foot is up is plain to see.
        let wanted_lift = lift_in(wanted);
        let lifted = wanted_lift.abs() > ON_ONE_LEG && lift_of(body).is_some_and(|lift| lift * wanted_lift.signum() >= leniency.lift);
        if legs.seen < leniency.seen && !lifted {
            return Judged::default();
        }
        let used_legs = if lifted { legs.used(&leniency.legs).min(1.0) } else { legs.used(&leniency.legs) };
        // Both have to match. How well is mostly a matter of the arms.
        used = if used.max(used_legs) > 1.0 { used.max(used_legs) } else { 0.7 * used + 0.3 * used_legs };
    }
    Judged { closeness: (1.0 - 0.5 * used).max(0.0), matches: used <= 1.0, seen: true }
}

/// How still somebody is holding, so that sweeping through a pose on the way
/// to another can be told from holding it.
#[derive(Clone, Debug, Default)]
pub struct Steadiness {
    /// Where each limb has been pointing over the last `LATELY` seconds or so.
    lately: [Option<f32>; 8],
}

/// In seconds.
const LATELY: f32 = 0.15;

impl Steadiness {
    /// Call it with every frame. Returns how far the limbs that the pose uses
    /// are from where they have been pointing lately: in degrees, on average.
    /// A limb turning steadily is out by a seventh of what it turns in a second.
    pub fn turned(&mut self, body: &Body, pose: &Pose, dt: f32) -> f32 {
        let used = if pose.legs.is_some() { 8 } else { 4 };
        let (mut turned, mut seen) = (0.0, 0.0f32);
        for (lately, now) in self.lately.iter_mut().zip(limbs_of(body)).take(used) {
            let Some(now) = now else { continue };
            let from = lately.unwrap_or(now);
            let turn = (now - from + 180.0).rem_euclid(360.0) - 180.0;
            *lately = Some(from + turn * (1.0 - (-dt / LATELY).exp()));
            turned += turn.abs();
            seen += 1.0;
        }
        turned / seen.max(1.0)
    }
}

/// Each arm by itself may be this many times as far from the pose as from
/// standing at rest: it must have gone a quarter of the way. Without this,
/// one arm in place can make up for the other never having moved: a hand
/// scratching a head is half a DISCO.
const ONE_ARM_FROM_REST: f32 = 3.0;
/// A pose with one foot this much higher than the other, as a share of the
/// leg's length, is balanced on one leg.
const ON_ONE_LEG: f32 = 0.25;

/// The point `length` away from another in a direction.
fn toward(from: (f32, f32), degrees: f32, length: f32) -> (f32, f32) {
    let a = degrees.to_radians();
    (from.0 + a.cos() * length, from.1 - a.sin() * length)
}

/// A body standing in `limbs`, its neck at (`x`, `y`) and `size` pixels from
/// neck to hips: for tests and the scripted checks.
pub fn body_in_pose(id: u32, x: f32, y: f32, size: f32, limbs: Limbs) -> Body {
    let mut body = Body { id, joints: [None; Joint::COUNT] };
    let mut set = |joint: Joint, at: (f32, f32)| body.joints[joint as usize] = Some(at);
    let (left_shoulder, right_shoulder) = ((x - size * 0.4, y), (x + size * 0.4, y));
    let left_elbow = toward(left_shoulder, limbs[0], size * 0.55);
    let right_elbow = toward(right_shoulder, limbs[2], size * 0.55);
    set(Joint::Nose, (x, y - size * 0.4));
    set(Joint::Neck, (x, y));
    set(Joint::LeftShoulder, left_shoulder);
    set(Joint::RightShoulder, right_shoulder);
    set(Joint::LeftElbow, left_elbow);
    set(Joint::RightElbow, right_elbow);
    set(Joint::LeftWrist, toward(left_elbow, limbs[1], size * 0.5));
    set(Joint::RightWrist, toward(right_elbow, limbs[3], size * 0.5));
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

/// A stick figure in `pose`, its neck at (`x`, `y`), `size` from neck to
/// hips. In a pose that leaves the legs be, they stand a little apart.
pub fn draw_figure(g: &mut Shapes, x: f32, y: f32, size: f32, pose: &Pose, color: [f32; 4], width: f32) {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn standing(limbs: Limbs) -> Body {
        body_in_pose(1, 700.0, 400.0, 160.0, limbs)
    }

    /// The body with some joints out of the camera's sight.
    fn without(mut body: Body, joints: impl IntoIterator<Item = Joint>) -> Body {
        for joint in joints {
            body.joints[joint as usize] = None;
        }
        body
    }

    /// A body with no hips, knees or ankles: the camera sees only the top half.
    fn top_half(body: Body) -> Body {
        use Joint::*;
        without(body, [LeftHip, RightHip, LeftKnee, RightKnee, LeftAnkle, RightAnkle])
    }

    #[test]
    fn a_body_built_in_a_pose_reads_back_as_that_pose() {
        for pose in &POSES {
            let body = standing(pose.limbs());
            for level in Level::ALL {
                let judged = judge(&body, pose, &Leniency::at(level));
                assert!(judged.matches && judged.closeness > 0.98, "{} on {level:?}: {judged:?}", pose.name);
                assert_eq!(judged.grade(), Some(Grade::Perfect));
            }
        }
    }

    #[test]
    fn the_arm_poses_come_first_and_no_two_poses_share_a_name() {
        assert!(POSES[..ARM_POSES].iter().all(|pose| pose.legs.is_none()));
        assert!(POSES[ARM_POSES..].iter().all(|pose| pose.legs.is_some()));
        for (i, pose) in POSES.iter().enumerate() {
            assert!(POSES[..i].iter().all(|other| other.name != pose.name), "{}", pose.name);
        }
    }

    #[test]
    fn a_leg_pose_needs_the_legs_and_an_arm_pose_does_not() {
        let (star, t) = (named("STAR"), named("LETTER T"));
        let body = standing(star.limbs());
        let normal = Leniency::at(Level::Normal);
        assert_eq!(judge(&top_half(body.clone()), star, &normal), Judged::default());
        // Arms right but legs together: not a star, nor any other leg pose.
        for pose in POSES.iter().filter(|pose| pose.legs.is_some()) {
            let mut limbs = pose.limbs();
            limbs[4..].copy_from_slice(&LEGS_AT_REST);
            for level in Level::ALL {
                assert!(!judge(&standing(limbs), pose, &Leniency::at(level)).matches, "{} on {level:?}", pose.name);
            }
        }
        // The letter T, whatever the legs are doing or whether they can be seen.
        assert!(judge(&body, t, &normal).matches);
        assert!(judge(&top_half(standing(t.limbs())), t, &normal).matches);
        assert!(legs_in_view(&body) && !legs_in_view(&top_half(body)));
    }

    #[test]
    fn standing_still_matches_nothing_whatever_the_camera_loses() {
        use Joint::*;
        let joints = [LeftElbow, RightElbow, LeftWrist, RightWrist, LeftKnee, RightKnee, LeftAnkle, RightAnkle];
        // Arms straight down, and both hanging out from the sides, bent a
        // little one way or the other.
        for (upper, fore) in [(0.0, 0.0), (5.0, 0.0), (10.0, 10.0), (15.0, 10.0), (15.0, -10.0)] {
            let [a, b, c, d, legs @ ..] = AT_REST;
            let [e, f, g, h] = legs;
            let body = standing([a - upper, b - fore, c + upper, d + fore, e, f, g, h]);
            for lost in 0..1 << joints.len() {
                let body = without(body.clone(), joints.into_iter().enumerate().filter(|(i, _)| lost >> i & 1 == 1).map(|(_, joint)| joint));
                for (pose, level) in POSES.iter().flat_map(|pose| Level::ALL.map(|level| (pose, level))) {
                    let judged = judge(&body, pose, &Leniency::at(level));
                    assert!(!judged.matches, "{} on {level:?}, arms out by {upper} and {fore}, lost {lost:b}: {judged:?}", pose.name);
                }
            }
        }
    }

    #[test]
    fn only_poses_that_look_alike_accept_each_other() {
        for level in Level::ALL {
            let accepts = |pose: &Pose, other: &Pose| judge(&standing(other.limbs()), pose, &Leniency::at(level)).matches;
            let (arms, legs): (Vec<&Pose>, Vec<&Pose>) = POSES.iter().partition(|pose| pose.legs.is_none());
            // Among the arm poses, only elbows out with the hands at the
            // head, on it, over it or by it.
            let alike: Vec<[&str; 2]> = arms
                .iter()
                .flat_map(|a| arms.iter().map(move |b| (a, b)))
                .filter(|(a, b)| a.name != b.name && accepts(a, b))
                .map(|(a, b)| [a.name, b.name])
                .collect();
            let (o, m, head) = ("LETTER O", "LETTER M", "HANDS ON HEAD");
            assert_eq!(alike, if level == Level::Advanced { vec![] } else { vec![[o, head], [head, o], [head, m], [m, head]] }, "{level:?}");
            // A pose with legs is never had without them.
            for pose in &legs {
                assert!(arms.iter().all(|other| !accepts(pose, other)), "{} on {level:?}", pose.name);
            }
        }
    }

    #[test]
    fn one_sloppy_limb_does_not_spoil_a_pose_on_kids_or_normal() {
        // Both upper arms, both forearms, both shins: 45 degrees either way.
        for pose in &POSES {
            let limbs = if pose.legs.is_some() { vec![0, 1, 2, 3, 5, 7] } else { vec![0, 1, 2, 3] };
            for (limb, off) in limbs.into_iter().flat_map(|limb| [(limb, 45.0), (limb, -45.0)]) {
                let mut limbs = pose.limbs();
                limbs[limb] += off;
                for level in [Level::Kids, Level::Normal] {
                    let judged = judge(&standing(limbs), pose, &Leniency::at(level));
                    assert!(judged.matches, "{} with limb {limb} out by {off} on {level:?}: {judged:?}", pose.name);
                }
                // An arm that far out is still not as good as doing it properly.
                let grade = judge(&standing(limbs), pose, &Leniency::at(Level::Normal)).grade();
                assert!(limb >= 4 || grade < Some(Grade::Perfect), "{} with limb {limb} out by {off}: {grade:?}", pose.name);
            }
        }
    }

    #[test]
    fn each_level_asks_for_more_than_the_one_before() {
        // Every limb the same amount out, and one limb alone.
        for limbs in [vec![0, 1, 2, 3], vec![0], vec![3]] {
            let most = Level::ALL.map(|level| {
                (0..90)
                    .take_while(|&off| {
                        let mut out = named("LETTER T").limbs();
                        limbs.iter().for_each(|&i| out[i] += off as f32);
                        judge(&standing(out), named("LETTER T"), &Leniency::at(level)).matches
                    })
                    .count()
            });
            // And even Advanced for less than the 22 degrees it once did.
            assert!(most[0] > most[1] && most[1] > most[2] && most[2] > 22, "{limbs:?}: {most:?}");
        }
    }

    #[test]
    fn a_wrist_out_of_sight_counts_neither_way() {
        use Joint::*;
        for (pose, level) in POSES.iter().flat_map(|pose| Level::ALL.map(|level| (pose, level))) {
            let (body, leniency) = (standing(pose.limbs()), Leniency::at(level));
            for wrist in [LeftWrist, RightWrist] {
                assert!(judge(&without(body.clone(), [wrist]), pose, &leniency).matches, "{} without {wrist:?} on {level:?}", pose.name);
            }
            // With both gone, only Kids goes by the upper arms alone.
            let judged = judge(&without(body.clone(), [LeftWrist, RightWrist]), pose, &leniency);
            assert_eq!((judged.matches, judged.seen), (level == Level::Kids, level == Level::Kids), "{} on {level:?}", pose.name);
            // One arm is never enough.
            assert!(!judge(&without(body, [LeftElbow, LeftWrist]), pose, &leniency).seen);
        }
    }

    #[test]
    fn a_forearm_seen_end_on_counts_neither_way() {
        // Reaching for the camera, the wrist shows just beside the elbow.
        let mut body = standing(named("LETTER T").limbs());
        let elbow = body.joint(Joint::LeftElbow).unwrap();
        body.joints[Joint::LeftWrist as usize] = Some((elbow.0 + 8.0, elbow.1));
        assert_eq!(limbs_of(&body)[..2], [Some(180.0), None]);
        assert!(judge(&body, named("LETTER T"), &Leniency::at(Level::Advanced)).matches);
    }

    #[test]
    fn a_knee_lifted_forwards_is_on_one_leg_too() {
        for name in ["ON ONE LEG", "FLAMINGO", "TREE", "STORK", "AIRPLANE"] {
            let pose = named(name);
            let mut limbs = pose.limbs();
            limbs[4..].copy_from_slice(&LEGS_AT_REST);
            let mut body = standing(limbs);
            // The knee comes up in front of the hip, the shin hanging from it.
            let hip = body.joint(Joint::RightHip).unwrap();
            body.joints[Joint::RightKnee as usize] = Some((hip.0 + 4.0, hip.1 + 20.0));
            body.joints[Joint::RightAnkle as usize] = Some((hip.0 + 4.0, hip.1 + 100.0));
            for level in Level::ALL {
                assert!(judge(&body, pose, &Leniency::at(level)).matches, "{name} on {level:?}");
                assert!(!judge(&body, named("STAR"), &Leniency::at(level)).matches);
            }
            // The other foot up is the wrong way round.
            body.joints.swap(Joint::RightKnee as usize, Joint::LeftKnee as usize);
            body.joints.swap(Joint::RightAnkle as usize, Joint::LeftAnkle as usize);
            body.joints[Joint::RightKnee as usize] = Some((hip.0 + 3.0, hip.1 + 88.0));
            body.joints[Joint::RightAnkle as usize] = Some((hip.0 + 6.0, hip.1 + 176.0));
            assert!(!judge(&body, pose, &Leniency::at(Level::Normal)).matches, "{name} on the other leg");
        }
    }

    #[test]
    fn which_arm_is_which_goes_by_the_screen_not_by_name() {
        let pose = named("TREE");
        let mut body = standing(pose.limbs());
        // Swap Vision's left and right names: the arms are still where they are.
        body.joints.swap(Joint::LeftShoulder as usize, Joint::RightShoulder as usize);
        body.joints.swap(Joint::LeftElbow as usize, Joint::RightElbow as usize);
        body.joints.swap(Joint::LeftWrist as usize, Joint::RightWrist as usize);
        body.joints.swap(Joint::LeftHip as usize, Joint::RightHip as usize);
        body.joints.swap(Joint::LeftKnee as usize, Joint::RightKnee as usize);
        body.joints.swap(Joint::LeftAnkle as usize, Joint::RightAnkle as usize);
        assert!(judge(&body, pose, &Leniency::at(Level::Normal)).closeness > 0.98);
    }

    #[test]
    fn a_match_is_always_at_least_half_way_and_a_miss_always_less() {
        for (pose, level) in POSES.iter().flat_map(|pose| Level::ALL.map(|level| (pose, level))) {
            for off in 0..120 {
                let judged = judge(&standing(pose.limbs().map(|a| a + off as f32)), pose, &Leniency::at(level));
                assert_eq!(judged.matches, judged.closeness >= 0.5, "{} by {off} degrees on {level:?}: {judged:?}", pose.name);
                assert_eq!(judged.grade().is_some(), judged.matches);
            }
        }
        // Standing at rest is no way towards a pose, however near it is.
        assert!(judge(&standing(AT_REST), named("PENGUIN"), &Leniency::at(Level::Kids)).closeness < 0.1);
        assert_eq!([0.5, 0.7, 1.0].map(Grade::of), [Grade::Good, Grade::Great, Grade::Perfect]);
    }
}

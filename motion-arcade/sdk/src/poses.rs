//! Whole-body poses, for games in which players copy one: the poses, how a
//! body is judged against one, and the figure that shows it.
//!
//! ```ignore
//! let judged = poses::judge(body, poses::named("STAR"), &Leniency::at(input.level));
//! if judged.matches { /* they have it, in this frame */ }
//! ```
//!
//! A pose is a direction for each upper arm and forearm, and for some poses
//! each thigh and shin too. `judge` looks at one body in one frame and keeps
//! nothing: how long a pose has to be held is up to the game.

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
/// the camera cannot see both its ends. Which arm and which leg is which is
/// decided by where the shoulders and the hips are on screen, and by
/// Vision's names only when one of the pair is hidden.
pub fn limbs_of(body: &Body) -> [Option<f32>; 8] {
    use Joint::*;
    let pair = |left: [Joint; 3], right: [Joint; 3]| {
        let crossed = body.joint(left[0]).zip(body.joint(right[0])).is_some_and(|(l, r)| l.0 > r.0);
        let (l, r) = if crossed { (right, left) } else { (left, right) };
        let limb = |from: Joint, to: Joint| Some(direction(body.joint(from)?, body.joint(to)?));
        [limb(l[0], l[1]), limb(l[1], l[2]), limb(r[0], r[1]), limb(r[1], r[2])]
    };
    let arms = pair([LeftShoulder, LeftElbow, LeftWrist], [RightShoulder, RightElbow, RightWrist]);
    let legs = pair([LeftHip, LeftKnee, LeftAnkle], [RightHip, RightKnee, RightAnkle]);
    [arms[0], arms[1], arms[2], arms[3], legs[0], legs[1], legs[2], legs[3]]
}

/// Whether the camera can see both of a body's legs, down to the ankles.
pub fn legs_in_view(body: &Body) -> bool {
    limbs_of(body)[4..].iter().all(Option::is_some)
}

/// How exactly a pose has to be copied. Start from `Leniency::at` and change
/// a field only if a game must: the fields may change, `at` will not.
#[derive(Clone, Copy, Debug)]
pub struct Leniency {
    /// How far off, in degrees, a limb may be and still match.
    pub tolerance: f32,
}

impl Leniency {
    /// What each difficulty level asks for.
    pub fn at(level: Level) -> Leniency {
        // No looser than 35: standing at rest is 40 degrees from the nearest pose.
        Leniency { tolerance: level.pick(35.0, 30.0, 22.0) }
    }
}

/// How well a body copies a pose, in one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Judged {
    /// From 0, nothing like it, to 1, exactly it. A body that matches is
    /// always at 0.5 or more, and one that does not is always below.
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

/// How far a body is from a pose: its worst limb, in degrees, if the camera
/// can see every limb the pose uses.
pub fn body_miss(body: &Body, pose: &Pose) -> Option<f32> {
    let used = if pose.legs.is_some() { 8 } else { 4 };
    limbs_of(body).iter().zip(pose.limbs()).take(used).try_fold(0.0f32, |worst, (limb, wanted)| Some(worst.max(gap((*limb)?, wanted))))
}

/// Judges a body, as it is in this frame, against a pose.
pub fn judge(body: &Body, pose: &Pose, leniency: &Leniency) -> Judged {
    let Some(off) = body_miss(body, pose) else { return Judged::default() };
    let matches = off <= leniency.tolerance;
    let closeness = (1.0 - 0.5 * off / leniency.tolerance).clamp(0.0, 1.0);
    Judged { closeness: if matches { closeness.max(0.5) } else { closeness.min(0.499) }, matches, seen: true }
}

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

    /// A body with no hips, knees or ankles: the camera sees only the top half.
    fn top_half(mut body: Body) -> Body {
        for joint in [Joint::LeftHip, Joint::RightHip, Joint::LeftKnee, Joint::RightKnee, Joint::LeftAnkle, Joint::RightAnkle] {
            body.joints[joint as usize] = None;
        }
        body
    }

    #[test]
    fn a_body_built_in_a_pose_reads_back_as_that_pose() {
        for pose in &POSES {
            let body = standing(pose.limbs());
            assert!(body_miss(&body, pose).unwrap() < 0.5, "{}", pose.name);
            for level in Level::ALL {
                let judged = judge(&body, pose, &Leniency::at(level));
                assert!(judged.matches && judged.closeness > 0.98, "{} on {level:?}: {judged:?}", pose.name);
                assert_eq!(judged.grade(), Some(Grade::Perfect));
            }
        }
    }

    #[test]
    fn a_leg_pose_needs_the_legs_and_an_arm_pose_does_not() {
        let (star, t) = (named("STAR"), named("LETTER T"));
        let body = standing(star.limbs());
        let normal = Leniency::at(Level::Normal);
        assert_eq!(judge(&top_half(body.clone()), star, &normal), Judged::default());
        // Arms right but legs together: not a star.
        let mut limbs = star.limbs();
        limbs[4..].copy_from_slice(&LEGS_AT_REST);
        assert!(!judge(&standing(limbs), star, &normal).matches);
        // The letter T, whatever the legs are doing or whether they can be seen.
        assert!(judge(&body, t, &normal).matches);
        assert!(judge(&top_half(standing(t.limbs())), t, &normal).matches);
        assert!(legs_in_view(&body) && !legs_in_view(&top_half(body)));
    }

    #[test]
    fn no_pose_is_matched_by_standing_with_arms_down_or_by_another_pose() {
        for pose in &POSES {
            for level in Level::ALL {
                assert!(!judge(&standing(AT_REST), pose, &Leniency::at(level)).matches, "{} is matched by standing at rest on {level:?}", pose.name);
            }
            // An arm pose is matched by the same arms over any legs, as it
            // should be: a STAR is a LETTER T too.
            for other in POSES.iter().filter(|other| other.name != pose.name && (pose.legs.is_some() || other.legs.is_none())) {
                assert!(!judge(&standing(other.limbs()), pose, &Leniency::at(Level::Normal)).matches, "{} matches {}", other.name, pose.name);
            }
        }
    }

    #[test]
    fn kids_allows_a_looser_match_but_with_room_to_spare_before_standing_at_rest() {
        let [kids, normal, advanced] = Level::ALL.map(|level| Leniency::at(level).tolerance);
        assert!(kids > normal && normal > advanced);
        // A few degrees to spare, for a camera that is a little out. (Two
        // pairs of poses that differ only in how far apart the feet are, such
        // as the letters X and Y, do match each other on Kids.)
        for pose in &POSES {
            assert!(body_miss(&standing(AT_REST), pose).unwrap() >= kids + 4.9, "{} is matched on Kids by standing at rest", pose.name);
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
        let pose = named("LETTER T");
        for level in Level::ALL {
            for off in 0..120 {
                let judged = judge(&standing(pose.limbs().map(|a| a + off as f32)), pose, &Leniency::at(level));
                assert_eq!(judged.matches, judged.closeness >= 0.5, "{off} degrees off on {level:?}: {judged:?}");
                assert_eq!(judged.grade().is_some(), judged.matches);
            }
        }
        assert_eq!([0.5, 0.7, 1.0].map(Grade::of), [Grade::Good, Grade::Great, Grade::Perfect]);
    }
}

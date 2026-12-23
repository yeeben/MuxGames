//! Counting steps when someone runs on the spot in front of the camera.
//!
//! There are two signs of a step, and a `Stepper` reads both. With the legs
//! in view, the knees take turns to be the higher one, and each change is a
//! step. Without them, each step still bounces the shoulders up and down
//! once. Knees are believed when they are giving steps, and the bounce when
//! they are not, so the same step is never counted twice. Distances are in
//! shoulder widths, so it is the same near the camera and far from it.

use crate::{Body, Joint};

/// Readings are smoothed over about this long, to steady the camera's jitter.
const SMOOTH: f32 = 0.05;
/// How far one knee must be above the other to be the one that is lifted.
const KNEES: f32 = 0.12;
/// Steps closer together than this are not counted: nobody runs that fast.
const QUICKEST: f32 = 0.1;
/// The bounce is ignored for this long after the knees gave a step. Long
/// enough that a slow walk on the spot is not counted twice, once from each.
const KNEES_LEAD: f32 = 3.0;
/// Someone not seen for this long starts afresh when they are seen again.
const LOST: f32 = 0.4;

/// Watches one person for steps. Call `update` every frame.
#[derive(Default)]
pub struct Stepper {
    /// The shoulders' height on screen, smoothed, and their width.
    y: Option<f32>,
    width: f32,
    /// Whether the shoulders are on their way up, and the highest (or
    /// lowest) they have been since they last turned.
    rising: bool,
    turn: f32,
    /// How far the left knee is above the right, smoothed, and which knee
    /// was last the lifted one: -1 the left, 1 the right.
    knees: Option<f32>,
    lifted: i8,
    since_step: f32,
    since_knees: f32,
    unseen: f32,
    /// Steps counted so far.
    pub steps: u32,
    /// True on the frame a step is counted.
    pub stepped: bool,
}

impl Stepper {
    pub fn new() -> Self {
        Self { since_knees: f32::MAX, ..Default::default() }
    }

    /// Takes in this frame's body, if the person is in view. `bounce` is how
    /// far the shoulders must rise and fall for a step read from them, in
    /// shoulder widths.
    pub fn update(&mut self, body: Option<&Body>, dt: f32, bounce: f32) {
        self.stepped = false;
        self.since_step += dt;
        self.since_knees = (self.since_knees + dt).min(1e6);
        let shoulders = body.and_then(|b| Some((b.joint(Joint::LeftShoulder)?, b.joint(Joint::RightShoulder)?)));
        let (Some(body), Some((a, b))) = (body, shoulders) else {
            self.unseen += dt;
            if self.unseen > LOST {
                (self.y, self.knees, self.lifted) = (None, None, 0);
            }
            return;
        };
        self.unseen = 0.0;
        let (raw, width) = ((a.1 + b.1) / 2.0, (a.0 - b.0).hypot(a.1 - b.1).max(1.0));
        let blend = (dt / SMOOTH).min(1.0);
        self.width = if self.width > 0.0 { self.width + (width - self.width) * (dt * 2.0).min(1.0) } else { width };

        // The bounce: up by enough, then down by enough, is one step.
        let mut bounced = false;
        match self.y {
            None => (self.y, self.turn, self.rising) = (Some(raw), raw, false),
            Some(before) => {
                let y = before + (raw - before) * blend;
                self.y = Some(y);
                // Up the screen is a smaller y.
                if self.rising {
                    self.turn = self.turn.min(y);
                    if (y - self.turn) / self.width >= bounce {
                        (self.rising, self.turn, bounced) = (false, y, true);
                    }
                } else {
                    self.turn = self.turn.max(y);
                    if (self.turn - y) / self.width >= bounce {
                        (self.rising, self.turn) = (true, y);
                    }
                }
            }
        }

        // The knees: each time the other one becomes the higher is one step.
        let mut kneed = false;
        match (body.joint(Joint::LeftKnee), body.joint(Joint::RightKnee)) {
            (Some(left), Some(right)) => {
                let raw = (right.1 - left.1) / self.width;
                let gap = self.knees.map_or(raw, |gap| gap + (raw - gap) * blend);
                self.knees = Some(gap);
                let lifted = if gap > KNEES { -1 } else if gap < -KNEES { 1 } else { self.lifted };
                kneed = lifted != self.lifted;
                self.lifted = lifted;
            }
            _ => (self.knees, self.lifted) = (None, 0),
        }
        if kneed {
            self.since_knees = 0.0;
        }

        if (kneed || (bounced && self.since_knees > KNEES_LEAD)) && self.since_step >= QUICKEST {
            (self.stepped, self.since_step) = (true, 0.0);
            self.steps += 1;
        }
    }
}

/// A person running on the spot, `seconds` into a run of `rate` steps a
/// second: their neck near (`x`, `y`), `size` pixels from neck to hips. Each
/// step lifts a knee in turn and bounces the whole body once. For tests and
/// the scripted checks.
pub fn runner(id: u32, x: f32, y: f32, size: f32, seconds: f32, rate: f32) -> Body {
    let steps = (seconds * rate).max(0.0);
    let (step, into) = (steps.floor() as u32, steps.fract());
    let moving = rate > 0.0 && seconds > 0.0;
    // Up and down once a step, by an eighth of a shoulder width.
    let bounce = if moving { 0.1 * size * (into * std::f32::consts::PI).sin() } else { 0.0 };
    let mut body = crate::jump::stand_in(id, x, y, size, bounce);
    if moving {
        let (knee, ankle) = if step % 2 == 0 { (Joint::LeftKnee, Joint::LeftAnkle) } else { (Joint::RightKnee, Joint::RightAnkle) };
        let lift = 0.35 * size * (into * std::f32::consts::PI).sin();
        for joint in [knee, ankle] {
            if let Some(at) = body.joints[joint as usize].as_mut() {
                at.1 -= lift;
            }
        }
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    /// A body with no hips, knees or ankles: the camera sees only the top half.
    fn top_half(mut body: Body) -> Body {
        for joint in [Joint::LeftHip, Joint::RightHip, Joint::LeftKnee, Joint::RightKnee, Joint::LeftAnkle, Joint::RightAnkle] {
            body.joints[joint as usize] = None;
        }
        body
    }

    /// Steps counted in `seconds` of running at `rate` steps a second.
    fn count(seconds: f32, rate: f32, bounce: f32, shape: impl Fn(Body) -> Body) -> u32 {
        let mut stepper = Stepper::new();
        for frame in 0..(seconds / DT) as usize {
            let body = shape(runner(1, 700.0, 330.0, 150.0, frame as f32 * DT, rate));
            stepper.update(Some(&body), DT, bounce);
        }
        stepper.steps
    }

    #[test]
    fn every_step_is_counted_once_with_the_legs_in_view() {
        for rate in [0.5, 1.5, 3.0, 5.0] {
            let steps = count(10.0, rate, 0.05, |body| body);
            let run = (10.0 * rate) as u32;
            assert!(steps.abs_diff(run) <= 2, "{steps} steps counted of {run} at {rate} a second");
        }
    }

    #[test]
    fn steps_are_counted_from_the_shoulders_when_the_legs_are_out_of_view() {
        for rate in [1.5, 3.0, 4.0] {
            let steps = count(10.0, rate, 0.05, top_half);
            let run = (10.0 * rate) as u32;
            assert!(steps.abs_diff(run) <= 2, "{steps} steps counted of {run} at {rate} a second");
        }
    }

    #[test]
    fn standing_still_is_no_steps_even_with_a_shaky_camera() {
        let mut stepper = Stepper::new();
        for frame in 0..300 {
            // A pixel or two of jitter in every joint.
            let shake = ((frame * 7919) % 5) as f32 - 2.0;
            let mut body = runner(1, 700.0, 330.0, 150.0, 0.0, 0.0);
            body.joints.iter_mut().flatten().for_each(|at| at.1 += shake);
            stepper.update(Some(&body), DT, 0.05);
        }
        assert_eq!(stepper.steps, 0);
    }

    #[test]
    fn a_bigger_bounce_can_be_asked_for() {
        // The stand-in bounces an eighth of a shoulder width.
        assert!(count(10.0, 3.0, 0.05, top_half) >= 28);
        assert_eq!(count(10.0, 3.0, 0.2, top_half), 0);
    }

    #[test]
    fn someone_who_walks_out_and_back_carries_on_counting() {
        let mut stepper = Stepper::new();
        let run = |stepper: &mut Stepper, from: f32, seconds: f32, seen: bool| {
            for frame in 0..(seconds / DT) as usize {
                let body = runner(1, 700.0, 330.0, 150.0, from + frame as f32 * DT, 3.0);
                stepper.update(seen.then_some(&body), DT, 0.05);
            }
        };
        run(&mut stepper, 0.0, 4.0, true);
        let before = stepper.steps;
        run(&mut stepper, 4.0, 2.0, false);
        assert_eq!(stepper.steps, before, "no steps while out of view");
        run(&mut stepper, 6.0, 4.0, true);
        assert!(stepper.steps.abs_diff(before + 12) <= 2, "{} then {}", before, stepper.steps);
    }
}

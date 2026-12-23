//! Telling when someone jumps, from their body in the camera picture.
//!
//! It goes by the shoulders, which the camera sees even when it cannot see
//! the feet. A `Jumper` keeps the height the shoulders are usually at over
//! the last couple of seconds, and calls it a jump when they rise above
//! that by a share of the person's shoulder width. Measuring in shoulder
//! widths makes it the same for someone near the camera and someone far
//! from it, and much the same for a child and an adult.

use std::collections::VecDeque;

use crate::{Body, Joint};

/// How far back the usual height is worked out over, in seconds.
const WINDOW: f32 = 2.5;
/// The usual height is the one the shoulders are above this share of the
/// time. More than half, so that someone jumping over and over, who is in
/// the air nearly half the time, still has their standing height found.
const USUAL: f32 = 0.6;
/// Readings are smoothed over about this long, to steady the camera's jitter.
const SMOOTH: f32 = 0.04;
/// No jump is called until someone has been watched for this long.
const SETTLE: f32 = 0.5;
/// Up for longer than this is not a jump: they stood up, or stepped nearer.
const LONGEST: f32 = 1.2;
/// Someone not seen for this long is taken to have landed.
const LOST: f32 = 0.4;

/// Watches one person for jumps. Call `update` every frame.
#[derive(Default)]
pub struct Jumper {
    clock: f32,
    /// When each reading was taken, and the shoulders' height on screen.
    heights: VecDeque<(f32, f32)>,
    y: Option<f32>,
    width: f32,
    unseen: f32,
    air_for: f32,
    /// How far the shoulders are above their usual height, in shoulder
    /// widths. Below 0 when crouching.
    pub lift: f32,
    /// In the air right now.
    pub airborne: bool,
    /// True on the frame they leave the ground, and on the frame they land.
    pub took_off: bool,
    pub landed: bool,
}

impl Jumper {
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes in this frame's body, if the person is in view. `take_off` is
    /// how far the shoulders must rise to count as a jump, in shoulder
    /// widths; they have landed once they are back within half of that.
    pub fn update(&mut self, body: Option<&Body>, dt: f32, take_off: f32) {
        (self.took_off, self.landed) = (false, false);
        self.clock += dt;
        let shoulders = body.and_then(|b| Some((b.joint(Joint::LeftShoulder)?, b.joint(Joint::RightShoulder)?)));
        let Some((a, b)) = shoulders else {
            self.unseen += dt;
            if self.unseen > LOST {
                self.land();
                self.lift = 0.0;
            }
            return;
        };
        self.unseen = 0.0;
        let (raw, width) = ((a.1 + b.1) / 2.0, (a.0 - b.0).hypot(a.1 - b.1).max(1.0));
        let blend = (dt / SMOOTH).min(1.0);
        let y = self.y.map_or(raw, |y| y + (raw - y) * blend);
        self.y = Some(y);
        // The width changes only as they step nearer or further, so slowly.
        self.width = if self.width > 0.0 { self.width + (width - self.width) * (dt * 2.0).min(1.0) } else { width };
        self.heights.push_back((self.clock, y));
        while self.heights.front().is_some_and(|&(t, _)| self.clock - t > WINDOW) {
            self.heights.pop_front();
        }

        // Further down the screen is a bigger y, so the usual height is the
        // one that this share of the readings are above.
        let mut sorted: Vec<f32> = self.heights.iter().map(|&(_, y)| y).collect();
        sorted.sort_by(f32::total_cmp);
        let usual = sorted[((sorted.len() - 1) as f32 * USUAL).round() as usize];
        self.lift = (usual - y) / self.width;

        let watched = self.heights.front().map_or(0.0, |&(t, _)| self.clock - t);
        if !self.airborne && self.lift > take_off && watched >= SETTLE {
            (self.airborne, self.took_off, self.air_for) = (true, true, 0.0);
        } else if self.airborne {
            self.air_for += dt;
            if self.lift < take_off * 0.5 {
                self.land();
            } else if self.air_for > LONGEST {
                // Not a jump. Where they are now is where they stand.
                self.land();
                self.heights.clear();
                self.heights.push_back((self.clock, y));
                self.lift = 0.0;
            }
        }
    }

    fn land(&mut self) {
        if self.airborne {
            (self.airborne, self.landed) = (false, true);
        }
    }
}

/// A person standing up straight with their arms at their sides, their neck
/// at (`x`, `y`), `size` pixels from neck to hips, and jumped `rise` pixels
/// off the floor. For tests and the scripted checks.
pub fn stand_in(id: u32, x: f32, y: f32, size: f32, rise: f32) -> Body {
    let mut body = Body { id, joints: [None; Joint::COUNT] };
    let points = [
        (Joint::Nose, (0.0, -0.4)),
        (Joint::Neck, (0.0, 0.0)),
        (Joint::LeftShoulder, (-0.4, 0.0)),
        (Joint::RightShoulder, (0.4, 0.0)),
        (Joint::LeftElbow, (-0.45, 0.55)),
        (Joint::RightElbow, (0.45, 0.55)),
        (Joint::LeftWrist, (-0.47, 1.05)),
        (Joint::RightWrist, (0.47, 1.05)),
        (Joint::LeftHip, (-0.28, 1.0)),
        (Joint::RightHip, (0.28, 1.0)),
        (Joint::LeftKnee, (-0.3, 1.55)),
        (Joint::RightKnee, (0.3, 1.55)),
        (Joint::LeftAnkle, (-0.32, 2.1)),
        (Joint::RightAnkle, (0.32, 2.1)),
    ];
    for (joint, (dx, dy)) in points {
        body.joints[joint as usize] = Some((x + dx * size, y - rise + dy * size));
    }
    body
}

/// How high off the floor someone is `into` seconds into a jump that lasts
/// `air` seconds and peaks at `peak`: 0 before it and after it. For the
/// stand-in people in tests and the scripted checks.
pub fn arc(into: f32, air: f32, peak: f32) -> f32 {
    if into <= 0.0 || into >= air {
        return 0.0;
    }
    let k = into / air;
    peak * 4.0 * k * (1.0 - k)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 120.0;
    const SIZE: f32 = 150.0;
    /// The stand-in's shoulder width, in pixels.
    const SHOULDERS: f32 = 0.8 * SIZE;
    const TAKE_OFF: f32 = 0.22;

    /// Runs `seconds` of someone whose height off the floor at each moment
    /// is given by `rise`, and returns how many jumps were called and the
    /// longest time in the air.
    fn watch(jumper: &mut Jumper, seconds: f32, rise: impl Fn(f32) -> f32) -> (u32, f32) {
        let (mut jumps, mut air, mut longest) = (0, 0.0f32, 0.0f32);
        for i in 0..(seconds / DT) as usize {
            let t = i as f32 * DT;
            jumper.update(Some(&stand_in(1, 700.0, 400.0, SIZE, rise(t))), DT, TAKE_OFF);
            jumps += jumper.took_off as u32;
            air = if jumper.airborne { air + DT } else { 0.0 };
            longest = longest.max(air);
        }
        (jumps, longest)
    }

    #[test]
    fn standing_still_is_not_a_jump_and_nor_is_a_little_sway() {
        let mut jumper = Jumper::new();
        assert_eq!(watch(&mut jumper, 4.0, |_| 0.0).0, 0);
        // Bobbing 5 pixels: a twentieth of the take-off height or so.
        assert_eq!(watch(&mut jumper, 4.0, |t| 5.0 * (t * 9.0).sin()).0, 0);
        assert!(jumper.lift.abs() < 0.1);
    }

    #[test]
    fn a_jump_is_called_once_and_ends_when_they_land() {
        let mut jumper = Jumper::new();
        watch(&mut jumper, 1.5, |_| 0.0);
        // Half a shoulder width up and down again over 0.45 seconds.
        let (jumps, air) = watch(&mut jumper, 1.5, |t| arc(t - 0.3, 0.45, 0.5 * SHOULDERS));
        assert_eq!(jumps, 1);
        assert!(air > 0.2 && air < 0.45, "in the air for {air} s");
        assert!(!jumper.airborne);
    }

    #[test]
    fn a_hop_too_small_does_not_count() {
        let mut jumper = Jumper::new();
        watch(&mut jumper, 1.5, |_| 0.0);
        assert_eq!(watch(&mut jumper, 1.5, |t| arc(t - 0.3, 0.3, 0.15 * SHOULDERS)).0, 0);
    }

    #[test]
    fn jumping_over_and_over_counts_every_jump() {
        let mut jumper = Jumper::new();
        watch(&mut jumper, 1.0, |_| 0.0);
        // A jump every 0.8 seconds, in the air for 0.4 of them, for 12 seconds.
        let (jumps, air) = watch(&mut jumper, 12.0, |t| arc(t % 0.8, 0.4, 0.45 * SHOULDERS));
        assert_eq!(jumps, 15);
        assert!(air < 0.45, "in the air for {air} s");
    }

    #[test]
    fn stepping_nearer_is_not_a_jump_for_long() {
        let mut jumper = Jumper::new();
        watch(&mut jumper, 1.5, |_| 0.0);
        // The shoulders go up the screen and stay there.
        let (jumps, air) = watch(&mut jumper, 4.0, |t| if t > 0.5 { 0.6 * SHOULDERS } else { 0.0 });
        assert!(jumps <= 1 && air <= LONGEST + 2.0 * DT, "{jumps} jumps, {air} s");
        assert!(!jumper.airborne && jumper.lift.abs() < 0.05);
        // And a jump from there is still a jump.
        assert_eq!(watch(&mut jumper, 1.5, |t| 0.6 * SHOULDERS + arc(t - 0.3, 0.45, 0.5 * SHOULDERS)).0, 1);
    }

    #[test]
    fn someone_the_camera_loses_in_the_air_lands() {
        let mut jumper = Jumper::new();
        watch(&mut jumper, 1.5, |_| 0.0);
        watch(&mut jumper, 0.2, |_| 0.5 * SHOULDERS);
        assert!(jumper.airborne);
        for _ in 0..60 {
            jumper.update(None, DT, TAKE_OFF);
        }
        assert!(!jumper.airborne);
    }
}

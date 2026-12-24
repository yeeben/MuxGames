//! Stand-in dancers, for the tests and the scripted checks: somebody who
//! knows the dance, and copies it as well or as badly as they are told to.

use arcade_sdk::poses::{AT_REST, Limbs, body_in_pose};
use arcade_sdk::{Body, Rng};

pub struct Dancer {
    /// Where their neck is, and how far it is to their hips, in pixels.
    pub x: f32,
    pub y: f32,
    pub size: f32,
    /// How long after the beat they get to a pose, in seconds: before it, if
    /// it is negative.
    pub late: f64,
    /// That changes from pose to pose by up to this much either way.
    pub uneven: f64,
    /// How far out each limb is, in degrees: on average, more or less.
    pub sloppy: f32,
    /// They never move.
    pub still: bool,
    /// How many degrees out they are in the pose they are in, and which.
    out: Limbs,
    pose: Option<usize>,
    rng: Rng,
}

/// How long it takes to get from one pose to the next, in seconds.
const MOVING: f64 = 0.4;

impl Dancer {
    pub fn new(x: f32, y: f32, size: f32, seed: u64) -> Self {
        Self { x, y, size, late: -0.1, uneven: 0.0, sloppy: 4.0, still: false, out: [0.0; 8], pose: None, rng: Rng::new(seed) }
    }

    pub fn late(self, late: f64) -> Self {
        Self { late, ..self }
    }

    pub fn uneven(self, uneven: f64) -> Self {
        Self { uneven, ..self }
    }

    pub fn sloppy(self, sloppy: f32) -> Self {
        Self { sloppy, ..self }
    }

    pub fn still(self) -> Self {
        Self { still: true, ..self }
    }

    /// Them at `at` seconds into the song, dancing `poses`: when each lands,
    /// and what it is.
    pub fn body(&mut self, id: u32, poses: &[(f64, Limbs)], at: f64) -> Body {
        // Someone gets to a pose `late` after its beat, having set off a
        // moment before.
        let uneven = |i: usize| self.uneven * (2.0 * Rng::new(i as u64 * 7919 + self.x as u64 + 1).unit() as f64 - 1.0);
        let set_off = |i: usize| poses[i].0 + self.late + uneven(i) - MOVING;
        let to = if self.still { None } else { (0..poses.len()).rev().find(|&i| at >= set_off(i)) };
        let sway = 3.0 * (at * 2.4 + self.x as f64).sin() as f32;
        let Some(to) = to else {
            return body_in_pose(id, self.x, self.y, self.size, AT_REST.map(|limb| limb + sway));
        };
        let through = ((at - set_off(to)) / MOVING).clamp(0.0, 1.0) as f32;
        let through = through * through * (3.0 - 2.0 * through);
        if self.pose != Some(to) {
            self.pose = Some(to);
            for out in &mut self.out {
                // Out one way or the other, and seldom by much more than usual.
                let much = self.rng.range(0.4, 1.6) * self.sloppy;
                *out = if self.rng.below(2) == 0 { much } else { -much };
            }
        }
        let from = if to == 0 { AT_REST } else { poses[to - 1].1 };
        let limbs = std::array::from_fn(|i| {
            // The short way round.
            let turn = (poses[to].1[i] - from[i] + 180.0).rem_euclid(360.0) - 180.0;
            from[i] + turn * through + self.out[i] * through + sway
        });
        body_in_pose(id, self.x, self.y, self.size, limbs)
    }
}

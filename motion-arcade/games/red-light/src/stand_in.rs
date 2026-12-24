//! A stand-in player, for the tests and the scripted checks: someone who
//! dances on green and freezes on red, seen by a camera with a real one's
//! faults.

use std::collections::VecDeque;

use arcade_sdk::jump;
use arcade_sdk::{Body, Joint, Rng};

use crate::Light;

/// The camera takes a picture this often, and it reaches the game this much
/// later, in seconds.
const FRAME: f32 = 1.0 / 30.0;
const DELAY: f32 = 0.11;

type Joints = [Option<(f32, f32)>; Joint::COUNT];

/// Someone standing with their neck at (`x`, `y`), `size` pixels from neck
/// to hips.
pub struct Dancer {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    /// How hard they dance on green: 1 is all out, 0 is standing there.
    pub energy: f32,
    /// Seconds after the light turns red before they start to stop, and how
    /// long stopping takes. `None` for someone who never stops.
    pub stops: Option<(f32, f32)>,
    /// How bad the camera is: 0 is perfect, 1 is about what a real one does.
    pub noise: f32,
    /// How far through the dance they are, and how much they are moving now,
    /// 0 to 1.
    dance: f32,
    going: f32,
    light: Light,
    since: f32,
    clock: f32,
    rng: Rng,
    next_frame: f32,
    /// Camera frames on their way, each with when it arrives, and the last
    /// one that did.
    film: VecDeque<(f32, Joints)>,
    seen: Joints,
    /// Camera frames each joint is still out of view for.
    hidden: [u32; Joint::COUNT],
}

impl Dancer {
    pub fn new(x: f32, y: f32, size: f32, energy: f32, stops: Option<(f32, f32)>) -> Self {
        let mut dancer = Self {
            x,
            y,
            size,
            energy,
            stops,
            noise: 1.0,
            dance: x * 0.01,
            going: 0.0,
            light: Light::Red,
            since: 0.0,
            clock: 0.0,
            rng: Rng::new(x as u64 * 7919 + 1),
            next_frame: 0.0,
            film: VecDeque::new(),
            seen: [None; Joint::COUNT],
            hidden: [0; Joint::COUNT],
        };
        dancer.seen = dancer.joints();
        dancer
    }

    /// The same dancer with another run of the camera's faults.
    pub fn seeded(mut self, seed: u64) -> Self {
        self.rng = Rng::new(seed);
        self
    }

    /// Moves them on by `dt` seconds, with the light showing `light`.
    pub fn step(&mut self, light: Light, dt: f32) {
        self.clock += dt;
        self.since = if light == self.light { self.since + dt } else { 0.0 };
        self.light = light;
        let (goal, over) = match (light, self.stops) {
            (Light::Red, Some((reacts, takes))) => (if self.since < reacts { self.going } else { 0.0 }, takes),
            _ => (1.0, 0.3),
        };
        let change = dt / over.max(0.01);
        self.going += (goal - self.going).clamp(-change, change);
        self.dance += self.going * (0.6 + 1.6 * self.energy) * std::f32::consts::TAU * dt;
        if self.clock >= self.next_frame {
            self.next_frame = self.clock + FRAME;
            let frame = self.photograph();
            self.film.push_back((self.clock + DELAY, frame));
        }
        while self.film.front().is_some_and(|(at, _)| *at <= self.clock) {
            self.seen = self.film.pop_front().map(|(_, joints)| joints).unwrap_or(self.seen);
        }
    }

    /// Where their joints really are. They freeze in whatever pose the dance
    /// had reached, not standing to attention.
    fn joints(&self) -> Joints {
        let mut joints = jump::stand_in(0, self.x, self.y, self.size, 0.0).joints;
        let (size, k) = (self.size, self.energy);
        // Hands up to dance, elbows out.
        for (joint, x, y) in [(Joint::LeftElbow, -0.68, 0.3), (Joint::RightElbow, 0.68, 0.3), (Joint::LeftWrist, -0.8, -0.18), (Joint::RightWrist, 0.8, -0.18)] {
            joints[joint as usize] = Some((self.x + x * size, self.y + y * size));
        }
        let (sway, bob) = ((self.dance * 0.5).sin(), self.dance.sin().abs());
        for joint in Joint::ALL {
            use Joint::*;
            let side = if matches!(joint, LeftElbow | LeftWrist | LeftKnee) { 0.0 } else { std::f32::consts::PI };
            let (dx, dy) = ((self.dance + side).sin(), (self.dance + side).cos());
            let (x, y) = match joint {
                LeftWrist | RightWrist => (0.3 * dx + 0.12 * sway, 0.42 * dy),
                LeftElbow | RightElbow => (0.12 * dx + 0.12 * sway, 0.22 * dy),
                LeftHip | RightHip => (-0.1 * sway, 0.0),
                LeftKnee | RightKnee => (0.06 * dx, 0.05 * dy),
                LeftAnkle | RightAnkle => (0.0, 0.0),
                Nose | Neck | LeftShoulder | RightShoulder => (0.12 * sway, -0.08 * bob),
            };
            if let Some(at) = joints[joint as usize].as_mut() {
                *at = (at.0 + k * x * size, at.1 + k * y * size);
            }
        }
        joints
    }

    /// Their joints as one camera frame shows them: each trembling by a
    /// fiftieth of a shoulder width or so and wandering slowly by as much
    /// again, some out of view for a few frames, and now and then one
    /// somewhere else altogether. People do not stand like statues either,
    /// so the whole body sways a little.
    fn photograph(&mut self) -> Joints {
        let shoulders = 0.8 * self.size;
        let noise = self.noise;
        let mut joints = self.joints();
        let drift = (self.clock * 1.9).sin() * 0.03 * noise * shoulders;
        for (i, (joint, hidden)) in joints.iter_mut().zip(self.hidden.iter_mut()).enumerate() {
            let wander = 0.02 * noise * shoulders * (self.clock * (5.0 + 0.7 * i as f32) + i as f32 * 2.4).sin();
            let rng = &mut self.rng;
            // Near enough a bell curve, from four throws of a flat one.
            let mut tremble = || (0..4).map(|_| rng.range(-1.0, 1.0)).sum::<f32>() * 0.87 * 0.02 * noise * shoulders;
            let (dx, dy) = (tremble(), tremble());
            let mut at = joint.unwrap_or_default();
            at = (at.0 + dx + drift, at.1 + dy + wander);
            if rng.unit() < 0.004 * noise {
                at = (at.0 + rng.range(-1.0, 1.0) * shoulders, at.1 + rng.range(-1.0, 1.0) * shoulders);
            }
            if *hidden == 0 && rng.unit() < 0.006 * noise {
                *hidden = 1 + rng.below(8) as u32;
            }
            *joint = (*hidden == 0).then_some(at);
            *hidden = hidden.saturating_sub(1);
        }
        joints
    }

    /// Their body in the last camera frame to arrive.
    pub fn body(&self, id: u32) -> Body {
        Body { id, joints: self.seen }
    }
}

//! How much someone is moving, read from the joints of their body.
//!
//! The camera's joints cannot be taken as they come. They tremble while a
//! person stands perfectly still, they drop out and come back, now and then
//! one is misread and leaps across the screen, and a new set arrives only
//! about 30 times a second while the game runs at up to 120. So a `Mover`
//! reads them like this:
//!
//! - Only a new camera frame counts as a reading, stamped with when it came.
//! - Each place is the middle one of three readings in a row, across and
//!   down, so a single misread frame is never seen at all.
//! - A joint's speed is how far it is from where it was a moment before,
//!   less the distance a still joint trembles by, over that time. The moment
//!   is `SPAN` to judge whether someone is still, and the shorter `SHAKE` to
//!   judge how hard they shake.
//! - A joint out of view for more than a moment, or that leaps further than
//!   a body can move, starts afresh where it is next seen.
//!
//! Distances are in the person's own shoulder widths, so it is the same near
//! the camera and far from it.

use arcade_sdk::ui;
use arcade_sdk::{Body, Joint};

/// To judge stillness, a joint is measured from where it was this long ago.
/// The longer that is, the less a tremble looks like. A single leap of any
/// size reads as movement for this long at the most.
pub const SPAN: f32 = 0.15;
/// To judge shaking, this long ago. A hand shaken fast is back where it
/// began `SPAN` seconds ago, and would seem not to have moved.
const SHAKE: f32 = 0.1;
/// With camera frames missing the reading nearest either may be a little
/// later, but never later than this much of it.
const LEAST: f32 = 0.6;
/// A joint of someone perfectly still wanders by up to about this much, in
/// shoulder widths. It is taken off every distance.
const TREMBLE: f32 = 0.05;
/// No part of a body moves faster than this, in shoulder widths a second. A
/// joint that seems to was misread.
const TOP_SPEED: f32 = 20.0;
/// A joint, or a whole body, not read for this long starts afresh.
const GAP: f32 = 0.12;
/// Readings are kept this long: `SPAN`, and a camera frame or two each side.
const KEEP: f32 = 0.35;
/// While someone shakes, a joint the camera loses is taken to carry on as it
/// was for this long. Fast hands blur, and that should not cost points.
const CARRY: f32 = 0.25;
/// How hard someone shakes is the average of this many of their joints, the
/// ones moving fastest. So legs out of view cost nothing, and shaking all
/// over beats waving one hand.
const BUSIEST: usize = 6;
/// This many joints moving at once are taken to be the person moving, not
/// the camera misreading them.
const SEVERAL: usize = 4;
/// How quickly `Mover::effort` follows, in seconds.
const EASE: f32 = 0.12;
/// Shoulders are at least this share of the length of the back, from the neck
/// to the hips, which looks as long on someone who turns side on.
const BACK: f32 = 0.7;

#[derive(Clone, Copy)]
struct Reading {
    at: f32,
    x: f32,
    y: f32,
}

/// One joint's recent readings, oldest first.
#[derive(Default)]
struct Track {
    past: Vec<Reading>,
    /// How fast it was shaking when that could last be measured, and when
    /// that was.
    speed: f32,
    measured: Option<f32>,
}

impl Track {
    /// Takes in where the joint is in a new camera frame. Returns its speed
    /// over `SPAN`, if enough has been seen of it lately to say.
    fn read(&mut self, now: f32, (x, y): (f32, f32), size: f32) -> Option<f32> {
        if let Some(last) = self.past.last() {
            let gap = now - last.at;
            let leap = (x - last.x).hypot(y - last.y) / size;
            if gap > GAP || leap > TOP_SPEED * gap.max(1.0 / 30.0) {
                self.past.clear();
            }
        }
        self.past.push(Reading { at: now, x, y });
        self.past.retain(|reading| now - reading.at <= KEEP);
        if let Some(speed) = self.measure(SHAKE, size) {
            (self.speed, self.measured) = (speed, Some(now));
        }
        self.measure(SPAN, size)
    }

    /// The middle one of the readings either side of number `i` and itself.
    fn steady(&self, i: usize) -> (f32, f32) {
        let middle = |a: f32, b: f32, c: f32| a.max(b).min(a.min(b).max(c));
        let [a, b, c] = [self.past[i - 1], self.past[i], self.past[i + 1]];
        (middle(a.x, b.x, c.x), middle(a.y, b.y, c.y))
    }

    /// Its speed over the last `span` seconds.
    fn measure(&self, span: f32, size: f32) -> Option<f32> {
        let newest = self.past.len().checked_sub(2)?;
        let since = |i: usize| self.past[newest].at - self.past[i].at;
        let before = (1..newest).min_by(|&a, &b| (since(a) - span).abs().total_cmp(&(since(b) - span).abs()))?;
        if since(before) < LEAST * span {
            return None;
        }
        let (a, b) = (self.steady(before), self.steady(newest));
        let moved = (a.0 - b.0).hypot(a.1 - b.1) / size;
        Some((moved - TREMBLE).max(0.0) / since(before))
    }
}

/// Decides whether someone who should be still is moving, from a `Mover`
/// that is watching them. A joint that was misread leaps away and may leap
/// back, and each leap looks like movement for `SPAN`, so what it sees has
/// to go on for longer than that. When it is only a joint or two, it has to
/// go on for longer than both leaps together.
#[derive(Default)]
pub struct Watch {
    /// Seconds seen moving several joints, and seconds seen moving any.
    moving: f32,
    waving: f32,
}

impl Watch {
    /// A joint by itself has to go this much faster to count, and keep it up
    /// for this many times as long.
    const ALONE: (f32, f32) = (1.5, 2.0);
    /// A second of stillness takes this much off either. Not all of it: a
    /// hand that waves stops at each end, and a jump stops at the top.
    const WEAR: f32 = 0.3;

    /// Call once a frame. Faster than `still`, in shoulder widths a second,
    /// is moving, and `proof` seconds of it is enough. Returns how sure it
    /// is, where 1 is caught.
    pub fn update(&mut self, mover: &Mover, still: f32, proof: f32, dt: f32) -> f32 {
        let step = |so_far: f32, moving: bool| if moving { so_far + dt } else { (so_far - Self::WEAR * dt).max(0.0) };
        self.moving = step(self.moving, mover.stir > still);
        self.waving = step(self.waving, mover.fastest > Self::ALONE.0 * still);
        self.sure(proof)
    }

    pub fn sure(&self, proof: f32) -> f32 {
        (self.moving / proof).max(self.waving / (Self::ALONE.1 * proof))
    }

    /// How near `mover` is right now to moving: 1 and up is too fast.
    pub fn strain(mover: &Mover, still: f32) -> f32 {
        (mover.stir / still).max(mover.fastest / (Self::ALONE.0 * still))
    }
}

/// Watches how much one person moves. Call `update` every frame.
#[derive(Default)]
pub struct Mover {
    clock: f32,
    /// The host's id for them, and the camera frame last taken in.
    id: Option<u32>,
    joints: [Option<(f32, f32)>; Joint::COUNT],
    read_at: f32,
    tracks: [Track; Joint::COUNT],
    /// Their last few widths, and the width everything is measured in: their
    /// shoulders', in pixels.
    widths: Vec<f32>,
    size: f32,
    /// How hard they are shaking, in shoulder widths a second.
    pub effort: f32,
    /// The speed at least `SEVERAL` of their joints are moving at, in
    /// shoulder widths a second. A step, a jump or a dance moves that many.
    /// A joint or two that the camera cannot make up its mind about do not
    /// show in it.
    pub stir: f32,
    /// The speed of their fastest joint. A wave of one arm moves only the
    /// wrist and the elbow, so this counts too, but takes longer to believe.
    pub fastest: f32,
}

impl Mover {
    /// Call once a frame with the person's body, or `None` while they are out
    /// of view. `least` is the narrowest their shoulders are taken to be, in
    /// pixels. With `keep_size` the width they are measured in stays as it
    /// is: during a freeze, a change in how wide they look is not movement.
    pub fn update(&mut self, body: Option<&Body>, dt: f32, least: f32, keep_size: bool) {
        self.clock += dt;
        if let Some(body) = body {
            if self.id != Some(body.id) {
                self.id = Some(body.id);
                self.forget();
            }
            // Between two camera frames the same joints are handed over again.
            if body.joints != self.joints {
                self.measure(body, least, keep_size);
            }
        }
        if body.is_none() || self.clock - self.read_at > GAP {
            (self.stir, self.fastest) = (0.0, 0.0);
        }
        let mut speeds: Vec<f32> = self
            .tracks
            .iter()
            .filter(|track| body.is_some() && track.measured.is_some_and(|at| self.clock - at < CARRY))
            .map(|track| track.speed)
            .collect();
        speeds.sort_by(|a, b| b.total_cmp(a));
        let effort = speeds.iter().take(BUSIEST).sum::<f32>() / BUSIEST as f32;
        self.effort += (effort - self.effort) * (dt / EASE).min(1.0);
    }

    /// Drops every reading, when the host says this is someone else, or
    /// someone it had lost. How wide they are is kept: it is seldom anyone
    /// new, and `measure` corrects it if it is.
    fn forget(&mut self) {
        self.tracks = Default::default();
        self.widths.clear();
        self.joints = [None; Joint::COUNT];
        (self.stir, self.fastest) = (0.0, 0.0);
    }

    /// Takes in a new camera frame.
    fn measure(&mut self, body: &Body, least: f32, keep_size: bool) {
        let since = (self.clock - self.read_at).min(0.1);
        (self.joints, self.read_at) = (body.joints, self.clock);
        self.measure_size(body, since, keep_size);
        (self.stir, self.fastest) = (0.0, 0.0);
        if self.size <= 0.0 {
            return;
        }
        let size = self.size.max(least);
        let mut speeds: Vec<f32> = Vec::with_capacity(Joint::COUNT);
        for (track, joint) in self.tracks.iter_mut().zip(body.joints) {
            speeds.extend(joint.and_then(|at| track.read(self.clock, at, size)));
        }
        speeds.sort_by(|a, b| b.total_cmp(a));
        let speed = |i: usize| speeds.get(i).copied().unwrap_or(0.0);
        (self.stir, self.fastest) = (speed(SEVERAL - 1), speed(0));
    }

    /// How wide they are. Shoulders look narrow on someone who turns, which
    /// would make every tremble look large, so the width goes by the length
    /// of the back as well, grows quickly, shrinks slowly, and takes the
    /// middle one of the last five readings.
    fn measure_size(&mut self, body: &Body, since: f32, keep_size: bool) {
        let back = || {
            let (neck, a, b) = (body.joint(Joint::Neck)?, body.joint(Joint::LeftHip)?, body.joint(Joint::RightHip)?);
            Some(((a.0 + b.0) / 2.0 - neck.0).hypot((a.1 + b.1) / 2.0 - neck.1) * BACK)
        };
        let Some(width) = ui::shoulder_width(body).into_iter().chain(back()).reduce(f32::max) else { return };
        self.widths.push(width);
        if self.widths.len() > 5 {
            self.widths.remove(0);
        }
        let mut sorted = self.widths.clone();
        sorted.sort_by(f32::total_cmp);
        let width = sorted[sorted.len() / 2];
        if self.size <= 0.0 {
            self.size = width;
        } else if !keep_size {
            let over = if width > self.size { 0.5 } else { 8.0 };
            self.size += (width - self.size) * (since / over).min(1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Dancer, Light, tuning};
    use arcade_sdk::Level;
    use arcade_sdk::jump::stand_in;

    /// The game's frames, and the camera's: it takes a picture every third.
    const DT: f32 = 1.0 / 90.0;
    const LEAST: f32 = 45.0;
    /// The strictest level.
    const STRICT: Level = Level::Advanced;

    /// Shows `mover` what `body` gives for each camera frame of `seconds`,
    /// and returns the surest `Watch` was that they moved: 1 is caught.
    fn watch(mover: &mut Mover, seconds: f32, level: Level, mut body: impl FnMut(usize) -> Body) -> f32 {
        let t = tuning(level);
        let (mut watch, mut surest) = (Watch::default(), 0.0f32);
        for frame in 0..(seconds * 30.0).round() as usize {
            let body = body(frame);
            for _ in 0..3 {
                mover.update(Some(&body), DT, LEAST, true);
                surest = surest.max(watch.update(mover, t.still, t.proof, DT));
            }
        }
        surest
    }

    /// Someone standing still, whose joints tremble by a pixel or two.
    fn still(frame: usize) -> Body {
        let mut body = stand_in(1, 700.0, 380.0, 150.0, 0.0);
        for (i, at) in body.joints.iter_mut().flatten().enumerate() {
            *at = (at.0 + ((frame * 7 + i * 13) % 5) as f32 - 2.0, at.1 + ((frame * 11 + i * 3) % 5) as f32 - 2.0);
        }
        body
    }

    #[test]
    fn an_hour_of_standing_still_never_reads_as_moving() {
        // Sixty people for a minute each, at the frame rates a Mac shows,
        // through a camera twice as bad as a real one is thought to be.
        let t = tuning(STRICT);
        for (rate, noise) in [(60.0, 1.0), (120.0, 1.0), (60.0, 2.0)] {
            let dt = 1.0 / rate;
            for seed in 1..=60 {
                let mut person = Dancer::new(700.0, 380.0, 150.0, 0.0, Some((0.0, 0.0))).seeded(seed * 97);
                person.noise = noise;
                let (mut mover, mut watch) = (Mover::default(), Watch::default());
                for _ in 0..(60.0 * rate) as usize {
                    person.step(Light::Red, dt);
                    mover.update(Some(&person.body(1)), dt, LEAST, false);
                    let sure = watch.update(&mover, t.still, t.proof, dt);
                    assert!(sure < 0.9, "seed {seed} at {rate} frames a second, noise {noise}: {sure}");
                }
                assert!(noise > 1.0 || mover.effort < 0.2, "standing still read as shaking by {}", mover.effort);
            }
        }
    }

    #[test]
    fn a_joint_dropping_out_and_coming_back_is_not_movement() {
        for gap in [1, 2, 3, 5, 12] {
            let mut mover = Mover::default();
            let surest = watch(&mut mover, 10.0, STRICT, |frame| {
                let mut body = still(frame);
                // An arm out of view for `gap` frames in every 20, and a
                // little off when it comes back.
                for joint in [Joint::LeftElbow, Joint::LeftWrist] {
                    let slot = &mut body.joints[joint as usize];
                    match frame % 20 {
                        into if into < gap => *slot = None,
                        into if into < gap + 2 => *slot = slot.map(|at| (at.0 + 8.0, at.1 - 6.0)),
                        _ => {}
                    }
                }
                body
            });
            assert_eq!(surest, 0.0, "out of view for {gap} frames");
        }
    }

    #[test]
    fn a_misread_frame_is_not_seen_and_a_leap_is_over_too_soon_to_count() {
        for reach in [30.0, 60.0, 120.0, 400.0] {
            // One frame in every 15 has a wrist somewhere else.
            let mut mover = Mover::default();
            let once = watch(&mut mover, 10.0, STRICT, |frame| {
                let mut body = still(frame);
                if frame % 15 == 9 {
                    body.joints[Joint::RightWrist as usize] = Some((820.0 + reach, 500.0 - reach));
                }
                body
            });
            assert_eq!(once, 0.0, "misread by {reach} pixels");
            // The whole body misread at once, and staying where it leapt to.
            let mut mover = Mover::default();
            let leapt = watch(&mut mover, 3.0, STRICT, |frame| {
                let mut body = still(frame);
                if frame >= 45 {
                    body.joints.iter_mut().flatten().for_each(|at| at.0 += reach);
                }
                body
            });
            assert!(leapt < 0.9, "a leap of {reach} pixels: {leapt}");
            // An arm misread for a while, then right again.
            for frames in [2, 3, 4, 5, 6, 9, 15] {
                let mut mover = Mover::default();
                let twice = watch(&mut mover, 4.0, STRICT, |frame| {
                    let mut body = still(frame);
                    if (45..45 + frames).contains(&frame) {
                        body.joints[Joint::RightWrist as usize] = Some((770.0 + reach, 537.0));
                        body.joints[Joint::RightElbow as usize] = Some((767.0 + reach, 462.0));
                    }
                    body
                });
                assert!(twice < 0.9, "an arm {reach} pixels off for {frames} frames: {twice}");
            }
        }
    }

    #[test]
    fn shoulders_that_look_narrow_on_someone_turning_do_not_make_them_move() {
        let mut mover = Mover::default();
        watch(&mut mover, 2.0, STRICT, still);
        // Side on: the shoulders are nearly on top of each other, and shake.
        let mut turned = |seconds: f32| {
            watch(&mut mover, seconds, STRICT, |frame| {
                let mut body = still(frame);
                let wide = 6.0 + (frame % 4) as f32 * 3.0;
                body.joints[Joint::LeftShoulder as usize] = Some((700.0 - wide, 380.0));
                body.joints[Joint::RightShoulder as usize] = Some((700.0 + wide, 380.0));
                body
            })
        };
        // Turning like that in a single frame is a leap. Then nothing.
        assert!(turned(1.0) < 0.9);
        assert_eq!(turned(20.0), 0.0);
        // Nor when the camera has had time to think they are that narrow.
        for _ in 0..(20.0 / DT) as usize {
            mover.update(Some(&still(0)), DT, LEAST, false);
        }
        assert!((mover.size - 120.0).abs() < 6.0, "{}", mover.size);
    }

    #[test]
    fn a_wave_a_step_aside_and_a_hop_all_count() {
        type Move = fn(&mut Body, f32);
        let wave: Move = |body, t| {
            // From the elbow, so that only the wrist moves.
            if let Some(at) = body.joints[Joint::LeftWrist as usize].as_mut() {
                at.0 += 60.0 * (t * 13.0).sin();
            }
        };
        let step: Move = |body, t| body.joints.iter_mut().flatten().for_each(|at| at.0 += 260.0 * t.min(0.7));
        // Knees bent, half a shoulder width off the floor, and knees bent.
        fn hop(body: &mut Body, t: f32) {
            let rise = arcade_sdk::jump::arc(t - 0.2, 0.45, 70.0) - 30.0 * ((t / 0.2).min((0.85 - t) / 0.2)).clamp(0.0, 1.0);
            body.joints[..Joint::LeftKnee as usize].iter_mut().flatten().for_each(|at| at.1 -= rise);
        }
        let moves: [(&str, Move); 4] = [("a wave", wave), ("a step", step), ("a hop", hop), ("hopping", |body, t| hop(body, t % 0.85))];
        for (name, go, level) in moves.into_iter().flat_map(|(name, go)| Level::ALL.map(|level| (name, go, level))) {
            let mut mover = Mover::default();
            watch(&mut mover, 1.0, level, still);
            let surest = watch(&mut mover, 2.0, level, |frame| {
                let mut body = still(frame + 30);
                go(&mut body, frame as f32 / 30.0);
                body
            });
            // Kids lets one small hop go, but not hopping.
            let excused = (name, level) == ("a hop", Level::Kids);
            assert_eq!(surest >= 1.0, !excused, "{name} on {level:?}: {surest}");
        }
    }

    #[test]
    fn shaking_reads_the_same_near_and_far_and_at_any_frame_rate_and_more_when_harder() {
        let effort = |size: f32, energy: f32, rate: f32| {
            let mut person = Dancer::new(700.0, 380.0, size, energy, None);
            let mut mover = Mover::default();
            let frames = (20.0 * rate) as usize;
            let mut sum = 0.0;
            for _ in 0..frames {
                person.step(Light::Green, 1.0 / rate);
                mover.update(Some(&person.body(1)), 1.0 / rate, LEAST, false);
                sum += mover.effort;
            }
            sum / frames as f32
        };
        let usual = effort(150.0, 1.0, 60.0);
        for (size, rate) in [(75.0, 60.0), (230.0, 60.0), (150.0, 120.0), (150.0, 30.0)] {
            let other = effort(size, 1.0, rate);
            assert!((other / usual - 1.0).abs() < 0.12, "{size} pixels tall at {rate} frames a second: {other}, not {usual}");
        }
        let by_energy: Vec<f32> = [0.0, 0.3, 0.6, 0.9, 1.2, 1.5].iter().map(|&energy| effort(150.0, energy, 60.0)).collect();
        assert!(by_energy.windows(2).all(|pair| pair[1] > pair[0] + 0.1), "{by_energy:?}");
    }

    #[test]
    fn someone_new_under_the_same_seat_does_not_read_as_a_leap() {
        let mut mover = Mover::default();
        watch(&mut mover, 1.0, STRICT, still);
        let surest = watch(&mut mover, 1.0, STRICT, |frame| {
            let mut body = still(frame);
            body.id = 2;
            body.joints.iter_mut().flatten().for_each(|at| at.0 += 40.0);
            body
        });
        assert_eq!(surest, 0.0);
    }
}

//! Turns Vision's raw fingertips into steady, predicted cursors.
//!
//! The M0 spike measured about 110 ms from a hand moving to pixels changing, and
//! the camera only delivers 30 frames a second. Vision's fingertips are also
//! noisy, most of all on a fast hand: they wobble, the index fingertip drops out,
//! and now and then one lands somewhere else for a single frame.
//!
//! So each fingertip goes through four steps:
//!   1. A reading that jumps too far is held back until the next frame agrees.
//!   2. A One Euro filter smooths it: heavily at rest, lightly in a swipe.
//!   3. It is pushed forward along its (smoothed) speed to where it should be
//!      when the frame reaches the display.
//!   4. The cursor on screen glides towards that point every display frame,
//!      instead of snapping to it each time a camera frame arrives.

use crate::capture::{INDEX_TIP, Snapshot};
use arcade_sdk::{Cursor, Gesture, HandPose, Pointer};

/// How much of the measured delay to predict across. 1.0 hides it all but
/// overshoots when a hand stops; 0 is raw tracking.
pub const DEFAULT_LEAD: f32 = 0.5;

/// How long the on-screen cursor takes to close most of the gap to where the
/// tracker says the fingertip is, in seconds. More is smoother and later.
pub const DEFAULT_SMOOTHING: f32 = 0.045;

/// Never predict further ahead than this, in seconds.
const MAX_LEAD_SECONDS: f64 = 0.16;

/// A track that has not been seen for this long is forgotten.
const FORGET_SECONDS: f64 = 0.3;

type Point = (f32, f32);

/// A hand's trackable parts are its five fingertips, numbered as the camera
/// gives them, and then its palm.
const PALM: usize = 5;

fn distance(a: Point, b: Point) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Reads a gesture from one camera frame's hand. Distances are compared with
/// the hand's own size (wrist to the base of the middle finger), so it works
/// near or far from the camera. `current` is the gesture the hand is already
/// making: it takes a clearer change to leave a gesture than to keep it.
pub fn read_gesture(tips: &[Option<Point>; 5], wrist: Option<Point>, middle_base: Option<Point>, current: Gesture) -> Gesture {
    let (Some(wrist), Some(base)) = (wrist, middle_base) else { return Gesture::None };
    let size = distance(wrist, base);
    if size < 0.01 {
        return Gesture::None;
    }
    let gap = match (tips[0], tips[INDEX_TIP]) {
        (Some(thumb), Some(index)) => Some(distance(thumb, index) / size),
        _ => None,
    };
    // A pinch: thumb and index fingertips together, out in front of the palm.
    // In a fist they are together too, but folded back against it.
    let held = current == Gesture::Pinch;
    let (pinch_limit, out_front) = if held { (0.55, 1.18) } else { (0.38, 1.28) };
    let index_out = tips[INDEX_TIP].is_some_and(|index| distance(index, wrist) / size > out_front);
    if index_out && gap.is_some_and(|gap| gap < pinch_limit) {
        return Gesture::Pinch;
    }
    // An open palm: four fingers stretched well away from the wrist, and the
    // thumb not closing on the index finger.
    let ease = if current == Gesture::OpenPalm { 0.88 } else { 1.0 };
    let reach = [1.5, 1.5, 1.5, 1.25];
    let stretched = (1..5).all(|i| tips[i].is_some_and(|tip| distance(tip, wrist) / size > reach[i - 1] * ease));
    if stretched && gap.is_none_or(|gap| gap > 0.7) {
        return Gesture::OpenPalm;
    }
    Gesture::None
}

/// One Euro filter (Casiez et al.): heavy smoothing when slow, little lag when fast.
struct OneEuro {
    value: Option<f32>,
    rate: f32,
}

impl OneEuro {
    fn new() -> Self {
        Self { value: None, rate: 0.0 }
    }

    fn alpha(cutoff: f32, dt: f32) -> f32 {
        let tau = 1.0 / (std::f32::consts::TAU * cutoff);
        1.0 / (1.0 + tau / dt)
    }

    fn filter(&mut self, x: f32, dt: f32, min_cutoff: f32, beta: f32) -> f32 {
        let Some(previous) = self.value else {
            self.value = Some(x);
            return x;
        };
        let rate = (x - previous) / dt;
        self.rate += Self::alpha(1.0, dt) * (rate - self.rate);
        let cutoff = min_cutoff + beta * self.rate.abs();
        let filtered = previous + Self::alpha(cutoff, dt) * (x - previous);
        self.value = Some(filtered);
        filtered
    }
}

struct Track {
    id: u32,
    fx: OneEuro,
    fy: OneEuro,
    /// Smoothed position at `t_capture`, in screen heights.
    pos: (f32, f32),
    /// The last reading that was accepted, unsmoothed.
    raw: (f32, f32),
    /// Screen heights per second.
    vel: (f32, f32),
    t_capture: f64,
    /// Where the followed part sits relative to each other part of the hand, so
    /// a neighbour can stand in for it when Vision loses it in motion blur.
    offsets: [Option<(f32, f32)>; 6],
    /// A reading that jumped too far, waiting for the next frame to confirm it.
    doubted: Option<(f32, f32)>,
    /// Where the cursor was last drawn.
    shown: Option<(f32, f32)>,
    /// 1.0 while the hand holds or gains speed, less while it slows. Prediction
    /// is scaled by this, so the cursor does not run on when a hand stops.
    trust: f32,
    /// The whole hand as the camera last saw it, in screen heights.
    tips: [Option<Point>; 5],
    center: Point,
    /// Wrist to the base of the middle finger, in screen heights; 0 if unseen.
    size: f32,
    gesture: Gesture,
    /// A different gesture seen on the last frame. It takes two frames in a
    /// row to switch, so one odd frame does not flicker the gesture.
    gesture_seen: Gesture,
}

pub struct Tracker {
    tracks: Vec<Track>,
    next_id: u32,
    last_seq: u64,
    pointer: Pointer,
    pub lead: f32,
    pub smoothing: f32,
    /// One Euro settings, for positions in screen heights.
    pub min_cutoff: f32,
    pub beta: f32,
    /// How quickly the speed estimate follows new readings, 0 to 1.
    pub speed_gain: f32,
    /// The furthest a reading may land from where the fingertip was heading, in
    /// screen heights, before it is doubted for a frame. A real hand does not
    /// move this abruptly between two camera frames; a misread fingertip does.
    pub jump_limit: f32,
    /// Readings held back as doubtful so far.
    pub held_back: u64,
    /// Smoothed age of the newest camera frame when it is first used, in ms.
    pub latency_ms: f32,
}

impl Tracker {
    pub fn new() -> Self {
        Self {
            tracks: Vec::new(),
            next_id: 1,
            last_seq: 0,
            pointer: Pointer::Fingertip,
            lead: DEFAULT_LEAD,
            smoothing: DEFAULT_SMOOTHING,
            min_cutoff: 1.0,
            beta: 5.0,
            speed_gain: 0.4,
            jump_limit: 0.13,
            held_back: 0,
            latency_ms: 0.0,
        }
    }

    pub fn hands(&self) -> usize {
        self.tracks.len()
    }

    pub fn pointer(&self) -> Pointer {
        self.pointer
    }

    /// Chooses the part of each hand that cursors follow. Changing it starts
    /// every hand's track afresh, so a cursor does not slide from one part of
    /// the hand to the other.
    pub fn set_pointer(&mut self, pointer: Pointer) {
        if pointer != self.pointer {
            self.pointer = pointer;
            self.tracks.clear();
        }
    }

    /// Takes in a camera frame's hands, if it is one not seen before. `to_screen`
    /// maps a Vision point to screen pixels; `height` is the screen height.
    pub fn ingest(&mut self, snapshot: &Snapshot, now: f64, height: f32, to_screen: impl Fn(f32, f32) -> (f32, f32)) {
        if snapshot.seq == self.last_seq {
            return;
        }
        self.last_seq = snapshot.seq;
        let age_ms = ((now - snapshot.t_capture) * 1000.0) as f32;
        if (0.0..500.0).contains(&age_ms) {
            self.latency_ms = if self.latency_ms == 0.0 { age_ms } else { self.latency_ms * 0.9 + age_ms * 0.1 };
        }

        // The followed part first, then the parts that can stand in for it,
        // nearest relatives first.
        let order: [usize; 6] = match self.pointer {
            Pointer::Fingertip => [INDEX_TIP, 2, 3, 0, 4, PALM],
            Pointer::Palm => [PALM, 2, INDEX_TIP, 3, 4, 0],
        };
        // Each hand in screen heights. Its anchor, used to tell hands apart, is
        // the followed part or the next best one.
        struct Seen {
            tips: [Option<Point>; 5],
            wrist: Option<Point>,
            middle_base: Option<Point>,
            /// The five fingertips, then the palm.
            parts: [Option<Point>; 6],
            anchor: Point,
            center: Point,
            size: f32,
        }
        let place = |tip: crate::capture::Tip| {
            let (x, y) = to_screen(tip.x, tip.y);
            (x / height, y / height)
        };
        let hands: Vec<Seen> = snapshot
            .hands
            .iter()
            .filter_map(|hand| {
                let tips = hand.tips.map(|tip| tip.map(place));
                let (wrist, middle_base) = (hand.wrist.map(place), hand.middle_base.map(place));
                // The palm is halfway from the wrist to the base of the middle finger.
                let palm = wrist.zip(middle_base).map(|(w, b)| ((w.0 + b.0) / 2.0, (w.1 + b.1) / 2.0));
                let parts = [tips[0], tips[1], tips[2], tips[3], tips[4], palm];
                let anchor = order.iter().find_map(|&i| parts[i])?;
                let center = palm.unwrap_or_else(|| {
                    let seen: Vec<Point> = tips.iter().flatten().copied().collect();
                    (seen.iter().map(|p| p.0).sum::<f32>() / seen.len() as f32, seen.iter().map(|p| p.1).sum::<f32>() / seen.len() as f32)
                });
                let size = wrist.zip(middle_base).map_or(0.0, |(w, b)| distance(w, b));
                Some(Seen { tips, wrist, middle_base, parts, anchor, center, size })
            })
            .collect();

        // Match each hand to the nearest existing track, closest pairs first.
        let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
        for (h, Seen { anchor, .. }) in hands.iter().enumerate() {
            for (t, track) in self.tracks.iter().enumerate() {
                let distance = (anchor.0 - track.pos.0).hypot(anchor.1 - track.pos.1);
                if distance < 0.5 {
                    pairs.push((distance, h, t));
                }
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut hand_used = vec![false; hands.len()];
        let mut track_used = vec![false; self.tracks.len()];
        let (min_cutoff, beta, speed_gain, jump_limit) = (self.min_cutoff, self.beta, self.speed_gain, self.jump_limit);
        let mut held_back = 0;
        for (_, h, t) in pairs {
            if hand_used[h] || track_used[t] {
                continue;
            }
            hand_used[h] = true;
            track_used[t] = true;
            let track = &mut self.tracks[t];
            let tips = &hands[h].tips;

            // The whole hand and its gesture are taken as seen, every frame.
            track.tips = *tips;
            track.center = hands[h].center;
            if hands[h].size > 0.0 {
                // Smoothed a little: it is used to judge distance, not to aim.
                track.size = if track.size > 0.0 { track.size + (hands[h].size - track.size) * 0.3 } else { hands[h].size };
            }
            let gesture = read_gesture(tips, hands[h].wrist, hands[h].middle_base, track.gesture);
            if gesture == track.gesture_seen {
                track.gesture = gesture;
            }
            track.gesture_seen = gesture;

            let dt = ((snapshot.t_capture - track.t_capture) as f32).clamp(0.005, 0.2);

            // The followed part, or a neighbour shifted to where the followed
            // part usually sits relative to it.
            let parts = &hands[h].parts;
            let point = match parts[order[0]] {
                Some(followed) => {
                    for i in order.into_iter().skip(1) {
                        if let Some(part) = parts[i] {
                            let fresh = (followed.0 - part.0, followed.1 - part.1);
                            let kept = track.offsets[i].unwrap_or(fresh);
                            track.offsets[i] = Some((kept.0 + (fresh.0 - kept.0) * 0.2, kept.1 + (fresh.1 - kept.1) * 0.2));
                        }
                    }
                    followed
                }
                None => order
                    .into_iter()
                    .skip(1)
                    .find_map(|i| {
                        let (part, offset) = (parts[i]?, track.offsets[i].unwrap_or((0.0, 0.0)));
                        Some((part.0 + offset.0, part.1 + offset.1))
                    })
                    .unwrap_or(hands[h].anchor),
            };

            // Doubt a reading that is far from where the fingertip was heading,
            // unless the previous frame's doubted reading already pointed that way.
            // Measured from the last raw reading: the smoothed position trails
            // behind a fast hand and would make every reading look off course.
            let heading = (track.raw.0 + track.vel.0 * dt, track.raw.1 + track.vel.1 * dt);
            let off_course = (point.0 - heading.0).hypot(point.1 - heading.1);
            let limit = jump_limit + 0.5 * track.vel.0.hypot(track.vel.1) * dt;
            let confirmed = track
                .doubted
                .is_some_and(|d| (point.0 - d.0).hypot(point.1 - d.1) < off_course);
            if off_course > limit && !confirmed {
                // Coast on the old speed, slowing, and wait for the next frame.
                track.doubted = Some(point);
                held_back += 1;
                track.vel = (track.vel.0 * 0.7, track.vel.1 * 0.7);
                track.trust = 0.5;
                track.pos = (track.pos.0 + track.vel.0 * dt, track.pos.1 + track.vel.1 * dt);
                track.raw = (track.raw.0 + track.vel.0 * dt, track.raw.1 + track.vel.1 * dt);
                track.fx.value = Some(track.pos.0);
                track.fy.value = Some(track.pos.1);
                track.t_capture = snapshot.t_capture;
                continue;
            }
            track.doubted = None;

            let (x, y) = (track.fx.filter(point.0, dt, min_cutoff, beta), track.fy.filter(point.1, dt, min_cutoff, beta));
            let raw_vel = ((x - track.pos.0) / dt, (y - track.pos.1) / dt);
            let (speed_now, speed_before) = (raw_vel.0.hypot(raw_vel.1), track.vel.0.hypot(track.vel.1));
            track.trust = if speed_before > 0.3 { (speed_now / speed_before).clamp(0.0, 1.0) } else { 1.0 };
            track.vel = (
                track.vel.0 + (raw_vel.0 - track.vel.0) * speed_gain,
                track.vel.1 + (raw_vel.1 - track.vel.1) * speed_gain,
            );
            track.pos = (x, y);
            track.raw = point;
            track.t_capture = snapshot.t_capture;
        }
        for (h, Seen { anchor, tips, center, size, .. }) in hands.iter().enumerate() {
            if !hand_used[h] {
                let mut track = Track {
                    id: self.next_id,
                    fx: OneEuro::new(),
                    fy: OneEuro::new(),
                    pos: *anchor,
                    raw: *anchor,
                    vel: (0.0, 0.0),
                    t_capture: snapshot.t_capture,
                    offsets: [None; 6],
                    doubted: None,
                    shown: None,
                    trust: 1.0,
                    tips: *tips,
                    center: *center,
                    size: *size,
                    gesture: Gesture::None,
                    gesture_seen: Gesture::None,
                };
                track.fx.filter(anchor.0, 0.033, min_cutoff, beta);
                track.fy.filter(anchor.1, 0.033, min_cutoff, beta);
                self.next_id += 1;
                self.tracks.push(track);
            }
        }
        self.held_back += held_back;
        self.tracks.retain(|track| snapshot.t_capture - track.t_capture < FORGET_SECONDS);
    }

    /// Every tracked hand as the camera last saw it, in screen pixels.
    pub fn poses(&self, height: f32) -> Vec<HandPose> {
        self.tracks
            .iter()
            .map(|track| HandPose {
                id: track.id,
                tips: track.tips.iter().flatten().map(|tip| (tip.0 * height, tip.1 * height)).collect(),
                center: (track.center.0 * height, track.center.1 * height),
                gesture: track.gesture,
                size: track.size * height,
                player: 0,
            })
            .collect()
    }

    /// Where each hand's cursor should be drawn for a frame shown at `t_display`.
    /// Call once per display frame; `dt` is the time since the previous one.
    pub fn cursors(&mut self, t_display: f64, dt: f32, height: f32) -> Vec<Cursor> {
        let glide = if self.smoothing > 0.0 { 1.0 - (-dt / self.smoothing).exp() } else { 1.0 };
        // The part of the delay that is left showing: the cursor is drawn where
        // the fingertip was this long ago, as near as the tracker can tell.
        let delay = self.latency_ms as f64 / 1000.0 + 0.017;
        let behind = (1.0 - self.lead as f64) * delay;
        self.tracks
            .iter_mut()
            .map(|track| {
                let ahead = (t_display - track.t_capture - behind).clamp(0.0, MAX_LEAD_SECONDS) as f32;
                let ahead = ahead * track.trust;
                let target = (track.pos.0 + track.vel.0 * ahead, track.pos.1 + track.vel.1 * ahead);
                // Carry the cursor along at the hand's speed, then close part of
                // the gap to the target. A steady swipe is not held back at all;
                // only the correction each camera frame brings is spread out.
                let shown = match track.shown {
                    Some(last) => {
                        let carried = (last.0 + track.vel.0 * dt, last.1 + track.vel.1 * dt);
                        (carried.0 + (target.0 - carried.0) * glide, carried.1 + (target.1 - carried.1) * glide)
                    }
                    None => target,
                };
                track.shown = Some(shown);
                Cursor { player: 0, id: track.id, x: shown.0 * height, y: shown.1 * height }
            })
            .collect()
    }
}

/// A simulated hand, to put numbers on how steady and how late the cursor is.
/// The noise is a guess at what Vision does to a fingertip in motion blur; it
/// is there to compare tunings, not to stand in for a real hand.
///
///   cargo test --release -- --nocapture
#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::capture::{Hand, Tip};
    use arcade_sdk::Rng;

    const H: f32 = 900.0;
    const CAMERA_FPS: f64 = 30.0;
    const DISPLAY_HZ: f64 = 120.0;
    /// Camera timestamp to the tracker seeing the frame, as the M0 spike measured.
    const DELAY: f64 = 0.075;

    struct Measured {
        /// How far behind the real fingertip the cursor runs, in ms.
        lag_ms: f64,
        /// How much the cursor's step changes from one display frame to the
        /// next, in pixels (RMS). This is what reads as jumpiness.
        jerk_px: f64,
        /// The biggest single-frame change of step, in pixels.
        worst_jerk_px: f64,
        /// How far the cursor strays from the real path once lag is taken out, in pixels (RMS).
        wander_px: f64,
    }

    fn gauss(rng: &mut Rng) -> f32 {
        (0..6).map(|_| rng.unit()).sum::<f32>() * 1.41421 - 4.24264
    }

    /// The cursor's path on a 120 Hz display, as (display time, x, y) in pixels,
    /// for a fingertip following `truth` (screen heights at a time) in front of
    /// a noisy 30 fps camera.
    fn run(truth: &impl Fn(f64) -> (f32, f32), seconds: f64) -> Vec<(f64, f32, f32)> {
        let mut rng = Rng::new(7);
        let mut tracker = Tracker::new();
        let speed_at = |t: f64| {
            let (a, b) = (truth(t - 0.005), truth(t + 0.005));
            (b.0 - a.0).hypot(b.1 - a.1) / 0.01
        };

        let mut frames: Vec<Arc<Snapshot>> = Vec::new();
        for k in 0..(seconds * CAMERA_FPS) as u64 {
            let t = k as f64 / CAMERA_FPS;
            let speed = speed_at(t);
            // Wobble grows with speed, as motion blur does.
            let sigma = 0.004 + 0.010 * speed;
            let (x, y) = truth(t);
            let mut index = (x + gauss(&mut rng) * sigma, y + gauss(&mut rng) * sigma);
            if rng.unit() < 0.03 {
                // Now and then Vision puts the fingertip somewhere else entirely.
                let angle = rng.range(0.0, std::f32::consts::TAU);
                index = (index.0 + 0.15 * angle.cos(), index.1 + 0.15 * angle.sin());
            }
            let middle = (x + 0.03 + gauss(&mut rng) * sigma, y + 0.04 + gauss(&mut rng) * sigma);
            // A fast fingertip sometimes drops out, leaving its neighbour.
            let index_lost = speed > 1.5 && rng.unit() < 0.1;
            let mut tips = [None; 5];
            if !index_lost {
                tips[INDEX_TIP] = Some(Tip { x: index.0, y: index.1 });
            }
            tips[2] = Some(Tip { x: middle.0, y: middle.1 });
            frames.push(Arc::new(Snapshot {
                seq: k + 1,
                t_capture: t,
                t_callback: t + DELAY - 0.03,
                t_vision_done: t + DELAY,
                hands: vec![Hand { tips, wrist: None, middle_base: None }],
                bodies: Vec::new(),
                faces: Vec::new(),
            }));
        }

        let mut shown = Vec::new();
        for n in 0..(seconds * DISPLAY_HZ) as u64 {
            let now = n as f64 / DISPLAY_HZ;
            let ready = ((now - DELAY) * CAMERA_FPS).floor();
            if ready >= 0.0 {
                tracker.ingest(&frames[(ready as usize).min(frames.len() - 1)], now, H, |x, y| (x * H, y * H));
            }
            let t_display = now + 2.0 / DISPLAY_HZ;
            let cursors = tracker.cursors(t_display, (1.0 / DISPLAY_HZ) as f32, H);
            if let (Some(c), true) = (cursors.first(), now > 1.0) {
                shown.push((t_display, c.x, c.y));
            }
        }
        shown
    }

    fn measure(truth: impl Fn(f64) -> (f32, f32), seconds: f64) -> Measured {
        let shown = run(&truth, seconds);
        let error_at = |lag: f64| {
            let sum: f64 = shown
                .iter()
                .map(|&(t, x, y)| {
                    let (tx, ty) = truth(t - lag);
                    ((x - tx * H) as f64).powi(2) + ((y - ty * H) as f64).powi(2)
                })
                .sum();
            (sum / shown.len() as f64).sqrt()
        };
        // The lag is the delay at which the real path fits the cursor's best.
        let (lag, wander) = (0..150)
            .map(|i| i as f64 * 0.002)
            .map(|lag| (lag, error_at(lag)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        let jerks: Vec<f64> = shown
            .windows(3)
            .map(|w| ((w[2].1 - 2.0 * w[1].1 + w[0].1) as f64).hypot((w[2].2 - 2.0 * w[1].2 + w[0].2) as f64))
            .collect();
        Measured {
            lag_ms: lag * 1000.0,
            jerk_px: (jerks.iter().map(|j| j * j).sum::<f64>() / jerks.len() as f64).sqrt(),
            worst_jerk_px: jerks.iter().cloned().fold(0.0, f64::max),
            wander_px: wander,
        }
    }

    /// Sweeping back and forth across the screen, peaking near 2.5 screen heights a second.
    fn swiping(t: f64) -> (f32, f32) {
        let tau = std::f64::consts::TAU;
        ((0.8 + 0.45 * (tau * 0.9 * t).sin()) as f32, (0.5 + 0.25 * (tau * 1.3 * t + 1.0).sin()) as f32)
    }

    fn still(_t: f64) -> (f32, f32) {
        (0.8, 0.5)
    }

    /// Moves right at 2.5 screen heights a second, then stops dead at 2.5 s.
    fn stopping(t: f64) -> (f32, f32) {
        ((0.2 + 2.5 * (t.clamp(2.0, 2.5) - 2.0)) as f32, 0.5)
    }

    /// A made-up hand: wrist at the origin, fingers pointing up, one unit from
    /// the wrist to the base of the middle finger. `curl` 0 is a stretched
    /// finger and 1 is one folded into the palm.
    fn hand(thumb: Point, index: Point, curl: f32) -> ([Option<Point>; 5], Option<Point>, Option<Point>) {
        let finger = |x: f32, reach: f32| Some((x * (1.0 - 0.5 * curl), reach - (reach - 1.05) * curl));
        let tips = [Some(thumb), Some(index), finger(0.0, 2.0), finger(0.22, 1.85), finger(0.45, 1.55)];
        (tips, Some((0.0, 0.0)), Some((0.0, 1.0)))
    }

    #[test]
    fn gestures_are_read_from_hand_shape() {
        let read = |(tips, wrist, base): ([Option<Point>; 5], Option<Point>, Option<Point>), current| {
            read_gesture(&tips, wrist, base, current)
        };
        let open = hand((-0.75, 1.0), (-0.25, 1.9), 0.0);
        let pinch = hand((-0.3, 1.5), (-0.25, 1.6), 0.0);
        let pinch_curled = hand((-0.3, 1.5), (-0.25, 1.6), 1.0);
        let fist = hand((-0.3, 0.9), (-0.2, 1.1), 1.0);
        let pointing = hand((-0.3, 0.9), (-0.25, 1.9), 1.0);
        assert_eq!(read(open, Gesture::None), Gesture::OpenPalm);
        assert_eq!(read(pinch, Gesture::None), Gesture::Pinch);
        assert_eq!(read(pinch_curled, Gesture::None), Gesture::Pinch);
        assert_eq!(read(fist, Gesture::None), Gesture::None);
        assert_eq!(read(pointing, Gesture::None), Gesture::None);

        // The same shapes read the same at any size and anywhere on screen.
        let moved = |(tips, wrist, base): ([Option<Point>; 5], Option<Point>, Option<Point>)| {
            let f = |p: Point| (0.4 + p.0 * 0.07, 0.6 - p.1 * 0.07);
            (tips.map(|t| t.map(f)), wrist.map(f), base.map(f))
        };
        assert_eq!(read(moved(open), Gesture::None), Gesture::OpenPalm);
        assert_eq!(read(moved(pinch), Gesture::None), Gesture::Pinch);

        // A pinch that has opened a little is still a pinch, but is not a new one.
        let loose = hand((-0.3, 1.5), (-0.25, 1.95), 0.0);
        assert_eq!(read(loose, Gesture::Pinch), Gesture::Pinch);
        assert_ne!(read(loose, Gesture::None), Gesture::Pinch);

        // With no wrist in view there is nothing to measure against.
        assert_eq!(read_gesture(&open.0, None, open.2, Gesture::None), Gesture::None);
    }

    /// A camera frame holding one upright hand whose palm is at `palm`, with
    /// the wrist and each fingertip in view or not.
    fn frame_with_hand(seq: u64, palm: Point, wrist_seen: bool, tips_seen: bool) -> Snapshot {
        let tip = |dx: f32, dy: f32| tips_seen.then_some(Tip { x: palm.0 + dx, y: palm.1 + dy });
        let t = seq as f64 / CAMERA_FPS;
        Snapshot {
            seq,
            t_capture: t,
            t_callback: t,
            t_vision_done: t,
            hands: vec![Hand {
                tips: [tip(-0.07, -0.05), tip(-0.03, -0.15), tip(0.0, -0.16), tip(0.03, -0.15), tip(0.06, -0.11)],
                wrist: wrist_seen.then_some(Tip { x: palm.0, y: palm.1 + 0.04 }),
                middle_base: Some(Tip { x: palm.0, y: palm.1 - 0.04 }),
            }],
            bodies: Vec::new(),
            faces: Vec::new(),
        }
    }

    /// Feeds frames to a tracker and returns where the cursor ends up, in screen heights.
    fn cursor_after(tracker: &mut Tracker, frames: &[Snapshot]) -> Point {
        let mut cursor = (0.0, 0.0);
        for frame in frames {
            tracker.ingest(frame, frame.t_capture + DELAY, H, |x, y| (x * H, y * H));
            // Several display frames per camera frame, so the glide settles.
            for _ in 0..4 {
                let c = tracker.cursors(frame.t_capture + DELAY, (1.0 / DISPLAY_HZ) as f32, H);
                cursor = (c[0].x / H, c[0].y / H);
            }
        }
        cursor
    }

    #[test]
    fn the_cursor_follows_the_part_of_the_hand_asked_for() {
        let palm = (0.8, 0.5);
        let frames: Vec<Snapshot> = (1..=20).map(|seq| frame_with_hand(seq, palm, true, true)).collect();

        let mut tracker = Tracker::new();
        let at = cursor_after(&mut tracker, &frames);
        assert!(distance(at, (palm.0 - 0.03, palm.1 - 0.15)) < 0.005, "fingertip cursor at {at:?}");

        let mut tracker = Tracker::new();
        tracker.set_pointer(Pointer::Palm);
        let at = cursor_after(&mut tracker, &frames);
        assert!(distance(at, palm) < 0.005, "palm cursor at {at:?}");
    }

    #[test]
    fn a_palm_cursor_stays_put_when_the_wrist_or_the_fingers_drop_out() {
        let palm = (0.8, 0.5);
        let mut tracker = Tracker::new();
        tracker.set_pointer(Pointer::Palm);
        let mut frames: Vec<Snapshot> = (1..=20).map(|seq| frame_with_hand(seq, palm, true, true)).collect();
        // Without the wrist there is no palm to read: the fingertips stand in.
        frames.extend((21..=24).map(|seq| frame_with_hand(seq, palm, false, true)));
        let at = cursor_after(&mut tracker, &frames);
        assert!(distance(at, palm) < 0.01, "with the wrist lost the cursor went to {at:?}");
        // With every fingertip blurred away, the palm alone still tracks.
        let frames: Vec<Snapshot> = (25..=30).map(|seq| frame_with_hand(seq, palm, true, false)).collect();
        let at = cursor_after(&mut tracker, &frames);
        assert!(distance(at, palm) < 0.01, "with the fingers lost the cursor went to {at:?}");
        assert_eq!(tracker.hands(), 1);
    }

    #[test]
    fn changing_what_the_cursor_follows_starts_tracking_afresh() {
        let mut tracker = Tracker::new();
        cursor_after(&mut tracker, &[frame_with_hand(1, (0.8, 0.5), true, true)]);
        assert_eq!(tracker.hands(), 1);
        tracker.set_pointer(Pointer::Fingertip);
        assert_eq!(tracker.hands(), 1, "asking for the same part should change nothing");
        tracker.set_pointer(Pointer::Palm);
        assert_eq!(tracker.hands(), 0);
    }

    // The limits below sit a little above what the current tuning measures. The
    // tracker before smoothing was added measured, on the same simulated hand:
    // swiping jerk 86 px (worst 481), lag 66 ms; still jerk 26 px, wander 32 px.

    #[test]
    fn a_swiping_hand_is_smooth_and_not_too_late() {
        let m = measure(swiping, 20.0);
        println!(
            "swiping: jerk {:.1} px (worst {:.0}), lag {:.0} ms, wander {:.0} px",
            m.jerk_px, m.worst_jerk_px, m.lag_ms, m.wander_px
        );
        assert!(m.jerk_px < 13.0, "jerk {:.1} px", m.jerk_px);
        assert!(m.worst_jerk_px < 100.0, "worst jerk {:.0} px", m.worst_jerk_px);
        assert!(m.lag_ms < 125.0, "lag {:.0} ms", m.lag_ms);
    }

    #[test]
    fn a_still_hand_is_steady_despite_misread_fingertips() {
        let m = measure(still, 10.0);
        println!("still: jerk {:.2} px (worst {:.1}), wander {:.1} px", m.jerk_px, m.worst_jerk_px, m.wander_px);
        assert!(m.jerk_px < 0.5, "jerk {:.2} px", m.jerk_px);
        assert!(m.wander_px < 4.0, "wander {:.1} px", m.wander_px);
    }

    #[test]
    fn the_cursor_does_not_run_far_past_a_hand_that_stops() {
        let shown = run(&stopping, 4.0);
        let overshoot = shown.iter().map(|s| s.1 - 1.45 * H).fold(0.0, f32::max);
        let settled = shown.last().unwrap().1 - 1.45 * H;
        println!("stopping: runs {overshoot:.0} px past, settles {settled:.1} px off");
        assert!(overshoot < 140.0, "overshoot {overshoot:.0} px");
        assert!(settled.abs() < 8.0, "settles {settled:.1} px off");
    }
}

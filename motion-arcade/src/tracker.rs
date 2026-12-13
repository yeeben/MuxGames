//! Turns Vision's raw fingertips into steady, predicted cursors.
//!
//! The M0 spike measured about 110 ms from a hand moving to pixels changing, and
//! the camera only delivers 30 frames a second. So each fingertip is smoothed
//! (One Euro filter), given a velocity, and pushed forward along that velocity
//! to where it should be when the frame reaches the display. That also gives
//! smooth motion at the display's rate between camera frames.

use crate::capture::{INDEX_TIP, Snapshot};
use crate::sdk::Cursor;

/// How much of the measured delay to predict across. 1.0 hides it all but
/// overshoots when a hand stops; 0 is raw tracking.
pub const DEFAULT_LEAD: f32 = 0.6;

/// Never predict further ahead than this, in seconds.
const MAX_LEAD_SECONDS: f64 = 0.16;

/// A track that has not been seen for this long is forgotten.
const FORGET_SECONDS: f64 = 0.3;

/// One Euro filter (Casiez et al.): heavy smoothing when slow, little lag when fast.
struct OneEuro {
    min_cutoff: f32,
    beta: f32,
    value: Option<f32>,
    rate: f32,
}

impl OneEuro {
    fn new() -> Self {
        // Tuned for positions in screen heights: steady at rest, loose in a swipe.
        Self { min_cutoff: 1.5, beta: 10.0, value: None, rate: 0.0 }
    }

    fn alpha(cutoff: f32, dt: f32) -> f32 {
        let tau = 1.0 / (std::f32::consts::TAU * cutoff);
        1.0 / (1.0 + tau / dt)
    }

    fn filter(&mut self, x: f32, dt: f32) -> f32 {
        let Some(previous) = self.value else {
            self.value = Some(x);
            return x;
        };
        let rate = (x - previous) / dt;
        self.rate += Self::alpha(1.0, dt) * (rate - self.rate);
        let cutoff = self.min_cutoff + self.beta * self.rate.abs();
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
    /// Screen heights per second.
    vel: (f32, f32),
    t_capture: f64,
}

pub struct Tracker {
    tracks: Vec<Track>,
    next_id: u32,
    last_seq: u64,
    pub lead: f32,
    /// Smoothed age of the newest camera frame when it is first used, in ms.
    pub latency_ms: f32,
}

impl Tracker {
    pub fn new() -> Self {
        Self { tracks: Vec::new(), next_id: 1, last_seq: 0, lead: DEFAULT_LEAD, latency_ms: 0.0 }
    }

    pub fn hands(&self) -> usize {
        self.tracks.len()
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

        // One point per hand: the index fingertip, or the next best fingertip when
        // Vision loses the index in motion blur.
        let points: Vec<(f32, f32)> = snapshot
            .hands
            .iter()
            .filter_map(|hand| {
                let order = [INDEX_TIP, 2, 3, 0, 4];
                order.iter().find_map(|&i| hand.tips[i])
            })
            .map(|tip| {
                let (x, y) = to_screen(tip.x, tip.y);
                (x / height, y / height)
            })
            .collect();

        // Match each point to the nearest existing track, closest pairs first.
        let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
        for (p, point) in points.iter().enumerate() {
            for (t, track) in self.tracks.iter().enumerate() {
                let distance = (point.0 - track.pos.0).hypot(point.1 - track.pos.1);
                if distance < 0.5 {
                    pairs.push((distance, p, t));
                }
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut point_used = vec![false; points.len()];
        let mut track_used = vec![false; self.tracks.len()];
        for (_, p, t) in pairs {
            if point_used[p] || track_used[t] {
                continue;
            }
            point_used[p] = true;
            track_used[t] = true;
            let track = &mut self.tracks[t];
            let dt = ((snapshot.t_capture - track.t_capture) as f32).clamp(0.005, 0.2);
            let (x, y) = (track.fx.filter(points[p].0, dt), track.fy.filter(points[p].1, dt));
            let raw_vel = ((x - track.pos.0) / dt, (y - track.pos.1) / dt);
            track.vel = (track.vel.0 * 0.35 + raw_vel.0 * 0.65, track.vel.1 * 0.35 + raw_vel.1 * 0.65);
            track.pos = (x, y);
            track.t_capture = snapshot.t_capture;
        }
        for (p, point) in points.iter().enumerate() {
            if !point_used[p] {
                let mut track = Track {
                    id: self.next_id,
                    fx: OneEuro::new(),
                    fy: OneEuro::new(),
                    pos: *point,
                    vel: (0.0, 0.0),
                    t_capture: snapshot.t_capture,
                };
                track.fx.filter(point.0, 0.033);
                track.fy.filter(point.1, 0.033);
                self.next_id += 1;
                self.tracks.push(track);
            }
        }
        self.tracks.retain(|track| snapshot.t_capture - track.t_capture < FORGET_SECONDS);
    }

    /// Where each hand's cursor should be drawn for a frame shown at `t_display`.
    pub fn cursors(&self, t_display: f64, height: f32) -> Vec<Cursor> {
        self.tracks
            .iter()
            .map(|track| {
                let lead = (t_display - track.t_capture).clamp(0.0, MAX_LEAD_SECONDS) as f32 * self.lead;
                Cursor {
                    id: track.id,
                    x: (track.pos.0 + track.vel.0 * lead) * height,
                    y: (track.pos.1 + track.vel.1 * lead) * height,
                }
            })
            .collect()
    }
}

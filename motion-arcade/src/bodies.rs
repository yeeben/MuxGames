//! Everyone's body in view, for games played with the whole body.
//!
//! Vision reports the bodies in each camera frame with no names. This gives
//! each person an id that stays the same while they stay in view, by matching
//! each frame's bodies to the last frame's by where they are. Someone missing
//! from a frame or two keeps their id.

use arcade_sdk::{Body, Joint};

use crate::capture::Snapshot;

/// A body may move this share of the screen height between camera frames
/// and still be taken for the same person.
const SAME_PERSON: f32 = 0.25;
/// Someone missing from the latest frames is kept, where they were last
/// seen, for this many seconds.
const KEEP_FOR: f64 = 0.25;

#[derive(Default)]
pub struct Bodies {
    /// Each body, with when it was last seen.
    known: Vec<(Body, f64)>,
    next_id: u32,
    last_seq: u64,
    /// For the log: camera frames looked at for bodies, and how many had one.
    pub frames: u64,
    pub frames_with_bodies: u64,
    /// The most bodies seen in one frame.
    pub most: usize,
}

impl Bodies {
    pub fn new() -> Self {
        Self { next_id: 1, ..Default::default() }
    }

    /// Forgets everyone, when no game is asking for bodies.
    pub fn reset(&mut self) {
        self.known.clear();
    }

    /// Takes in a camera frame's bodies, if it is one not seen before.
    /// `to_screen` turns a Vision point into mirrored screen pixels.
    pub fn ingest(&mut self, snapshot: &Snapshot, now: f64, height: f32, to_screen: impl Fn(f32, f32) -> (f32, f32)) {
        if snapshot.seq == self.last_seq {
            return;
        }
        self.last_seq = snapshot.seq;
        let fresh: Vec<Body> = snapshot
            .bodies
            .iter()
            .map(|joints| {
                let mut body = Body { id: 0, joints: [None; Joint::COUNT] };
                for (slot, tip) in body.joints.iter_mut().zip(joints) {
                    *slot = tip.map(|tip| to_screen(tip.x, tip.y));
                }
                body
            })
            .filter(|body| body.center().is_some())
            .collect();
        self.frames += 1;
        self.frames_with_bodies += !fresh.is_empty() as u64;
        self.most = self.most.max(fresh.len());

        // Nearest pairs first, each old and new body used once.
        let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
        for (i, body) in fresh.iter().enumerate() {
            for (j, (old, _)) in self.known.iter().enumerate() {
                if let (Some(a), Some(b)) = (body.center(), old.center()) {
                    let gap = (a.0 - b.0).hypot(a.1 - b.1);
                    if gap < SAME_PERSON * height {
                        pairs.push((gap, i, j));
                    }
                }
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut id_of: Vec<Option<u32>> = vec![None; fresh.len()];
        let mut matched = vec![false; self.known.len()];
        for (_, i, j) in pairs {
            if id_of[i].is_none() && !matched[j] {
                id_of[i] = Some(self.known[j].0.id);
                matched[j] = true;
            }
        }

        let mut next: Vec<(Body, f64)> = Vec::new();
        for (mut body, id) in fresh.into_iter().zip(id_of) {
            body.id = id.unwrap_or_else(|| {
                self.next_id += 1;
                self.next_id - 1
            });
            next.push((body, now));
        }
        // Someone not seen this frame is kept a moment, in case Vision
        // missed them once.
        for (old, was_matched) in self.known.drain(..).zip(matched) {
            if !was_matched && now - old.1 < KEEP_FOR {
                next.push(old);
            }
        }
        next.sort_by_key(|(body, _)| body.id);
        self.known = next;
    }

    /// Everyone in view, oldest id first.
    pub fn current(&self) -> Vec<Body> {
        self.known.iter().map(|(body, _)| body.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::{BodyJoints, Tip};
    use std::sync::Arc;

    const H: f32 = 900.0;

    /// A camera frame with a body whose neck is at each x (camera 0..1).
    fn frame(seq: u64, necks: &[f32]) -> Arc<Snapshot> {
        let bodies = necks
            .iter()
            .map(|&x| {
                let mut joints: BodyJoints = [None; 14];
                joints[Joint::Neck as usize] = Some(Tip { x, y: 0.6 });
                joints[Joint::LeftShoulder as usize] = Some(Tip { x: x + 0.05, y: 0.6 });
                joints[Joint::RightShoulder as usize] = Some(Tip { x: x - 0.05, y: 0.6 });
                joints
            })
            .collect();
        Arc::new(Snapshot { seq, t_capture: 0.0, t_callback: 0.0, t_vision_done: 0.0, hands: Vec::new(), bodies, faces: Vec::new() })
    }

    fn to_screen(x: f32, y: f32) -> (f32, f32) {
        ((1.0 - x) * 1600.0, (1.0 - y) * H)
    }

    fn ids(bodies: &Bodies) -> Vec<(u32, f32)> {
        bodies.current().iter().map(|b| (b.id, b.joint(Joint::Neck).unwrap().0.round())).collect()
    }

    #[test]
    fn each_person_keeps_their_id_as_they_move() {
        let mut bodies = Bodies::new();
        bodies.ingest(&frame(1, &[0.3, 0.7]), 0.0, H, to_screen);
        let first = ids(&bodies);
        assert_eq!(first.len(), 2);
        // Both step a little, and Vision lists them the other way round.
        bodies.ingest(&frame(2, &[0.68, 0.32]), 0.033, H, to_screen);
        let second = ids(&bodies);
        for (id, x) in &first {
            let now = second.iter().find(|b| b.0 == *id).unwrap();
            assert!((now.1 - x).abs() < 40.0, "{id} jumped from {x} to {}", now.1);
        }
        // The mirrored picture: someone on the camera's left is on the screen's right.
        assert!(second.iter().any(|b| b.1 > 1000.0));
    }

    #[test]
    fn someone_new_gets_a_new_id_and_someone_missing_once_keeps_theirs() {
        let mut bodies = Bodies::new();
        bodies.ingest(&frame(1, &[0.5]), 0.0, H, to_screen);
        let id = bodies.current()[0].id;
        // Missed for one frame: still there.
        bodies.ingest(&frame(2, &[]), 0.033, H, to_screen);
        assert_eq!(bodies.current().len(), 1);
        bodies.ingest(&frame(3, &[0.5, 0.1]), 0.066, H, to_screen);
        let now = ids(&bodies);
        assert_eq!(now.len(), 2);
        assert_eq!(now[0].0, id);
        assert!(now[1].0 > id);
        // Gone for longer than a moment: forgotten.
        bodies.ingest(&frame(4, &[0.1]), 0.1, H, to_screen);
        bodies.ingest(&frame(5, &[0.1]), 0.5, H, to_screen);
        assert_eq!(bodies.current().len(), 1);
        // The same frame twice changes nothing.
        bodies.ingest(&frame(5, &[]), 0.9, H, to_screen);
        assert_eq!(bodies.current().len(), 1);
    }
}

//! Everyone's face in view, for games played with the face.
//!
//! Vision reports the faces in each camera frame with no names, and the
//! points along each one's lips. This gives each face an id that stays the
//! same while it stays in view, as `bodies` does for bodies, and works out
//! where each mouth is and how far open.

use arcade_sdk::Face;

use crate::capture::{FaceMarks, Snapshot, Tip};

/// A face may move this share of the screen height between camera frames
/// and still be taken for the same person.
const SAME_PERSON: f32 = 0.2;
/// A face missing from the latest frames is kept, where it was last seen,
/// for this many seconds.
const KEEP_FOR: f64 = 0.25;
/// How much of each new reading of a mouth's opening is taken: the rest is
/// the reading before, to steady it.
const BLEND: f32 = 0.6;

#[derive(Default)]
pub struct Faces {
    /// Each face, with when it was last seen.
    known: Vec<(Face, f64)>,
    next_id: u32,
    last_seq: u64,
    /// For the log: camera frames looked at for faces, how many had one, and
    /// how many had a mouth more than a little open.
    pub frames: u64,
    pub frames_with_faces: u64,
    pub frames_with_open_mouths: u64,
    /// The most faces seen in one frame, and the widest any mouth opened.
    pub most: usize,
    pub widest: f32,
}

/// Where a mouth is, how wide, and how far open, from the points along the
/// lips in screen pixels. The opening is measured across the mouth, whichever
/// way the head is tilted, as a share of the mouth's width.
pub fn mouth_of(outer: &[(f32, f32)], inner: &[(f32, f32)]) -> Option<((f32, f32), f32, f32)> {
    // The mouth's corners: the two outer points furthest apart.
    let mut corners = (*outer.first()?, *outer.first()?);
    let mut width = 0.0f32;
    for (i, &a) in outer.iter().enumerate() {
        for &b in &outer[i + 1..] {
            let gap = (a.0 - b.0).hypot(a.1 - b.1);
            if gap > width {
                (corners, width) = ((a, b), gap);
            }
        }
    }
    if width < 1.0 {
        return None;
    }
    let n = outer.len() as f32;
    let center = (outer.iter().map(|p| p.0).sum::<f32>() / n, outer.iter().map(|p| p.1).sum::<f32>() / n);
    // How far the inner edge of the lips spreads across the line between the corners.
    let (ax, ay) = ((corners.1.0 - corners.0.0) / width, (corners.1.1 - corners.0.1) / width);
    let across = |p: &(f32, f32)| (p.1 - corners.0.1) * ax - (p.0 - corners.0.0) * ay;
    let (low, high) = inner.iter().map(across).fold((f32::MAX, f32::MIN), |(low, high), d| (low.min(d), high.max(d)));
    let open = if inner.len() >= 2 { (high - low) / width } else { 0.0 };
    Some((center, width, open))
}

impl Faces {
    pub fn new() -> Self {
        Self { next_id: 1, ..Default::default() }
    }

    /// Forgets everyone, when no game is asking for faces.
    pub fn reset(&mut self) {
        self.known.clear();
    }

    /// Takes in a camera frame's faces, if it is one not seen before.
    /// `to_screen` turns a Vision point into mirrored screen pixels.
    pub fn ingest(&mut self, snapshot: &Snapshot, now: f64, height: f32, to_screen: impl Fn(f32, f32) -> (f32, f32)) {
        if snapshot.seq == self.last_seq {
            return;
        }
        self.last_seq = snapshot.seq;
        let on_screen = |points: &[Tip]| -> Vec<(f32, f32)> { points.iter().map(|p| to_screen(p.x, p.y)).collect() };
        let fresh: Vec<Face> = snapshot
            .faces
            .iter()
            .filter_map(|marks: &FaceMarks| {
                let (mouth, mouth_width, open) = mouth_of(&on_screen(&marks.outer_lips), &on_screen(&marks.inner_lips))?;
                let top = to_screen(marks.center.x, marks.center.y + marks.size.1 / 2.0);
                let bottom = to_screen(marks.center.x, marks.center.y - marks.size.1 / 2.0);
                let radius = (top.1 - bottom.1).abs() / 2.0;
                Some(Face { id: 0, center: to_screen(marks.center.x, marks.center.y), radius, mouth, mouth_width, open })
            })
            .collect();
        self.frames += 1;
        self.frames_with_faces += !fresh.is_empty() as u64;
        self.frames_with_open_mouths += fresh.iter().any(|face| face.open > 0.2) as u64;
        self.most = self.most.max(fresh.len());
        self.widest = fresh.iter().map(|face| face.open).fold(self.widest, f32::max);

        // Nearest pairs first, each old and new face used once.
        let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
        for (i, face) in fresh.iter().enumerate() {
            for (j, (old, _)) in self.known.iter().enumerate() {
                let gap = (face.center.0 - old.center.0).hypot(face.center.1 - old.center.1);
                if gap < SAME_PERSON * height {
                    pairs.push((gap, i, j));
                }
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut was: Vec<Option<usize>> = vec![None; fresh.len()];
        let mut matched = vec![false; self.known.len()];
        for (_, i, j) in pairs {
            if was[i].is_none() && !matched[j] {
                was[i] = Some(j);
                matched[j] = true;
            }
        }

        let mut next: Vec<(Face, f64)> = Vec::new();
        for (mut face, was) in fresh.into_iter().zip(was) {
            match was {
                Some(j) => {
                    let old = &self.known[j].0;
                    face.id = old.id;
                    face.open = old.open + (face.open - old.open) * BLEND;
                }
                None => {
                    face.id = self.next_id;
                    self.next_id += 1;
                }
            }
            next.push((face, now));
        }
        // A face not seen this frame is kept a moment, in case Vision
        // missed it once.
        for (old, was_matched) in self.known.drain(..).zip(matched) {
            if !was_matched && now - old.1 < KEEP_FOR {
                next.push(old);
            }
        }
        next.sort_by_key(|(face, _)| face.id);
        self.known = next;
    }

    /// Every face in view, oldest id first.
    pub fn current(&self) -> Vec<Face> {
        self.known.iter().map(|(face, _)| *face).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    const H: f32 = 900.0;

    /// A face's marks at camera (x, 0.6), 0.2 high, its lips `gap` apart
    /// (as a share of the mouth's width) and turned by `tilt` radians.
    fn marks(x: f32, gap: f32, tilt: f32) -> FaceMarks {
        let (cx, cy) = (x, 0.55);
        // Camera coordinates are not square: 16 wide to 9 high.
        let at = |dx: f32, dy: f32| {
            let (sin, cos) = tilt.sin_cos();
            Tip { x: cx + (dx * cos - dy * sin) / 16.0, y: cy + (dx * sin + dy * cos) / 9.0 }
        };
        let half = 0.4;
        FaceMarks {
            center: Tip { x, y: 0.6 },
            size: (0.2 * 9.0 / 16.0, 0.2),
            outer_lips: vec![at(-half, 0.0), at(0.0, 0.2 + gap * half), at(half, 0.0), at(0.0, -0.2 - gap * half)],
            inner_lips: vec![at(-half * 0.8, 0.0), at(0.0, gap * half), at(half * 0.8, 0.0), at(0.0, -gap * half)],
        }
    }

    fn frame(seq: u64, faces: Vec<FaceMarks>) -> Arc<Snapshot> {
        Arc::new(Snapshot { seq, t_capture: 0.0, t_callback: 0.0, t_vision_done: 0.0, hands: Vec::new(), bodies: Vec::new(), faces })
    }

    fn to_screen(x: f32, y: f32) -> (f32, f32) {
        ((1.0 - x) * 1600.0, (1.0 - y) * H)
    }

    #[test]
    fn a_mouth_is_found_in_the_middle_of_the_lips_with_its_width_and_opening() {
        let mut faces = Faces::new();
        faces.ingest(&frame(1, vec![marks(0.3, 0.5, 0.0)]), 0.0, H, to_screen);
        let face = faces.current()[0];
        // Mirrored: a face on the camera's left is on the screen's right.
        assert!((face.center.0 - 1120.0).abs() < 1.0 && (face.center.1 - 360.0).abs() < 1.0, "{face:?}");
        assert!((face.radius - 90.0).abs() < 1.0);
        assert!((face.mouth.0 - 1120.0).abs() < 1.0 && (face.mouth.1 - 405.0).abs() < 1.0, "{face:?}");
        assert!((face.mouth_width - 80.0).abs() < 1.0);
        assert!((face.open - 0.5).abs() < 0.02, "{}", face.open);
    }

    #[test]
    fn a_shut_mouth_reads_as_shut_and_a_tilted_head_reads_the_same() {
        let shut = mouth_of(&[(0.0, 0.0), (50.0, -8.0), (100.0, 0.0), (50.0, 8.0)], &[(10.0, 0.0), (50.0, -1.0), (90.0, 0.0), (50.0, 1.0)]).unwrap();
        assert!(shut.2 < 0.05 && (shut.1 - 100.0).abs() < 0.1);
        let mut faces = Faces::new();
        faces.ingest(&frame(1, vec![marks(0.3, 0.4, 0.0), marks(0.7, 0.4, 0.5)]), 0.0, H, to_screen);
        let seen = faces.current();
        assert!((seen[0].open - seen[1].open).abs() < 0.03, "{seen:?}");
        // Lips with nothing between them to measure.
        assert_eq!(mouth_of(&[(0.0, 0.0), (100.0, 0.0)], &[]).unwrap().2, 0.0);
        assert!(mouth_of(&[], &[]).is_none());
    }

    #[test]
    fn each_face_keeps_its_id_and_one_missed_for_a_frame_is_kept() {
        let mut faces = Faces::new();
        faces.ingest(&frame(1, vec![marks(0.3, 0.1, 0.0), marks(0.7, 0.1, 0.0)]), 0.0, H, to_screen);
        let first: Vec<(u32, f32)> = faces.current().iter().map(|f| (f.id, f.center.0)).collect();
        // Vision lists them the other way round, each a little moved.
        faces.ingest(&frame(2, vec![marks(0.68, 0.1, 0.0), marks(0.32, 0.1, 0.0)]), 0.033, H, to_screen);
        for (id, x) in &first {
            let now = faces.current().into_iter().find(|f| f.id == *id).unwrap();
            assert!((now.center.0 - x).abs() < 40.0);
        }
        // One is missed for a frame, then for good.
        faces.ingest(&frame(3, vec![marks(0.32, 0.1, 0.0)]), 0.066, H, to_screen);
        assert_eq!(faces.current().len(), 2);
        faces.ingest(&frame(4, vec![marks(0.32, 0.1, 0.0)]), 0.5, H, to_screen);
        assert_eq!(faces.current().len(), 1);
        assert_eq!((faces.frames, faces.frames_with_faces, faces.most), (4, 4, 2));
    }

    #[test]
    fn a_mouth_s_opening_is_steadied_from_frame_to_frame() {
        let mut faces = Faces::new();
        faces.ingest(&frame(1, vec![marks(0.3, 0.0, 0.0)]), 0.0, H, to_screen);
        faces.ingest(&frame(2, vec![marks(0.3, 0.5, 0.0)]), 0.033, H, to_screen);
        let after_one = faces.current()[0].open;
        assert!(after_one > 0.2 && after_one < 0.4, "{after_one}");
        faces.ingest(&frame(3, vec![marks(0.3, 0.5, 0.0)]), 0.066, H, to_screen);
        assert!(faces.current()[0].open > after_one);
    }
}

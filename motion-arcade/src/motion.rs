//! The motion grid: how much the camera picture is changing in each part of
//! the screen. It lets a game react to any movement, such as a wave of an
//! arm, and not only to hands Vision has found.
//!
//! The design doc plans this as a GPU compute pass. It is done on the CPU
//! here: the grid is 64 by 36 cells and each takes nine samples, so one camera
//! frame costs about 20,000 pixel reads, which is too little to be worth a
//! compute pipeline.

use crate::capture::CamFrame;
use crate::render::CamRect;
use crate::sdk::Motion;

pub const COLUMNS: usize = 64;
pub const ROWS: usize = 36;
/// A change in brightness this small is camera noise. Brightness runs 0 to 1.
const NOISE: f32 = 0.025;
/// A change this far above the noise counts as full movement.
const FULL: f32 = 0.12;
/// How much of a cell's movement is left one camera frame later.
const FADE: f32 = 0.6;

#[derive(Default)]
pub struct MotionGrid {
    /// Each cell's brightness on the previous camera frame.
    last: Vec<f32>,
    cells: Vec<f32>,
    /// The whole picture's average brightness, 0 to 1, for the lighting check.
    pub brightness: f32,
}

impl MotionGrid {
    /// Forgets the previous frame, so the next one is not compared with it.
    pub fn reset(&mut self) {
        self.last.clear();
        self.cells.clear();
    }

    /// Takes in a camera frame: BGRA, top row first, not mirrored. `cam` says
    /// where the mirrored picture sits on a screen `w` by `h` pixels.
    pub fn ingest(&mut self, frame: &CamFrame, cam: CamRect, w: f32, h: f32) {
        let (fw, fh, stride) = (frame.width as usize, frame.height as usize, frame.stride as usize);
        if fw == 0 || fh == 0 || frame.data.len() < stride * fh {
            return;
        }
        let brightness_at = |px: usize, py: usize| {
            let i = py.min(fh - 1) * stride + px.min(fw - 1) * 4;
            (0.114 * frame.data[i] as f32 + 0.587 * frame.data[i + 1] as f32 + 0.299 * frame.data[i + 2] as f32) / 255.0
        };
        let (cell_w, cell_h) = (w / COLUMNS as f32, h / ROWS as f32);
        let mut now = Vec::with_capacity(COLUMNS * ROWS);
        for row in 0..ROWS {
            for column in 0..COLUMNS {
                // Nine samples spread over the cell.
                let mut sum = 0.0;
                for (dx, dy) in [(0.2, 0.2), (0.5, 0.2), (0.8, 0.2), (0.2, 0.5), (0.5, 0.5), (0.8, 0.5), (0.2, 0.8), (0.5, 0.8), (0.8, 0.8)] {
                    let (sx, sy) = ((column as f32 + dx) * cell_w, (row as f32 + dy) * cell_h);
                    // The picture is mirrored on screen.
                    let u = 1.0 - (sx - cam.x) / cam.w;
                    let v = (sy - cam.y) / cam.h;
                    sum += brightness_at((u.clamp(0.0, 1.0) * (fw - 1) as f32) as usize, (v.clamp(0.0, 1.0) * (fh - 1) as f32) as usize);
                }
                now.push(sum / 9.0);
            }
        }
        self.brightness = now.iter().sum::<f32>() / now.len() as f32;

        if self.last.len() == now.len() {
            let changes: Vec<f32> = now.iter().zip(&self.last).map(|(a, b)| (a - b).abs()).collect();
            // When the camera adjusts its exposure the whole picture changes
            // at once. The typical change is taken off, so only places that
            // changed more than the rest count as movement.
            let mut sorted = changes.clone();
            sorted.sort_by(f32::total_cmp);
            let typical = sorted[sorted.len() / 2];
            self.cells.resize(now.len(), 0.0);
            for (cell, change) in self.cells.iter_mut().zip(changes) {
                let energy = ((change - typical - NOISE) / FULL).clamp(0.0, 1.0);
                *cell = energy.max(*cell * FADE);
            }
        }
        self.last = now;
    }

    /// The grid as a game sees it, for a screen `w` by `h` pixels.
    pub fn snapshot(&self, w: f32, h: f32) -> Motion {
        Motion { columns: COLUMNS, rows: ROWS, cells: self.cells.clone(), w, h }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 1280.0;
    const H: f32 = 720.0;

    /// A grey camera frame with a brighter square whose left edge is `left`
    /// pixels from the left of the picture.
    fn frame(grey: u8, square_left: Option<usize>) -> CamFrame {
        let (width, height) = (1280usize, 720usize);
        let mut data = vec![grey; width * height * 4];
        if let Some(left) = square_left {
            for y in 300..420 {
                for x in left..left + 120 {
                    let i = (y * width + x) * 4;
                    data[i..i + 3].fill(230);
                }
            }
        }
        CamFrame { width: width as u32, height: height as u32, stride: (width * 4) as u32, data }
    }

    fn cam() -> CamRect {
        CamRect::fill(W, H, 1280.0 / 720.0)
    }

    #[test]
    fn a_still_picture_has_no_movement() {
        let mut grid = MotionGrid::default();
        for _ in 0..3 {
            grid.ingest(&frame(90, Some(200)), cam(), W, H);
        }
        let motion = grid.snapshot(W, H);
        assert!(motion.is_on());
        assert!(motion.cells.iter().all(|&cell| cell == 0.0));
        assert!((grid.brightness - 90.0 / 255.0).abs() < 0.03);
    }

    #[test]
    fn something_moving_shows_up_where_it_is_on_the_mirrored_screen() {
        let mut grid = MotionGrid::default();
        grid.ingest(&frame(90, Some(200)), cam(), W, H);
        grid.ingest(&frame(90, Some(260)), cam(), W, H);
        let motion = grid.snapshot(W, H);
        // The square is near the left of the camera picture, so near the right of the screen.
        assert!(motion.energy_near(W - 230.0, 360.0, 60.0) > 0.9);
        assert_eq!(motion.energy_near(230.0, 360.0, 60.0), 0.0);
        assert_eq!(motion.energy_near(W - 230.0, 100.0, 60.0), 0.0);
    }

    #[test]
    fn the_whole_picture_brightening_is_not_movement() {
        let mut grid = MotionGrid::default();
        grid.ingest(&frame(90, None), cam(), W, H);
        grid.ingest(&frame(130, None), cam(), W, H);
        assert!(grid.snapshot(W, H).cells.iter().all(|&cell| cell == 0.0));
    }

    #[test]
    fn movement_fades_over_a_few_frames() {
        let mut grid = MotionGrid::default();
        grid.ingest(&frame(90, Some(200)), cam(), W, H);
        grid.ingest(&frame(90, Some(260)), cam(), W, H);
        let energy = |grid: &MotionGrid| grid.snapshot(W, H).energy_near(W - 230.0, 360.0, 60.0);
        let first = energy(&grid);
        grid.ingest(&frame(90, Some(260)), cam(), W, H);
        let second = energy(&grid);
        assert!(second < first && second > 0.3, "faded from {first} to {second}");
        for _ in 0..12 {
            grid.ingest(&frame(90, Some(260)), cam(), W, H);
        }
        assert!(energy(&grid) < 0.01);
    }
}

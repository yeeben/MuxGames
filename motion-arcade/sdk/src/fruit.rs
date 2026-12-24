//! The fruit that several games share, and the heart that stands for a life.
//!
//! Each is a solid shape described in `fruit.wgsl`: how it curves, what its
//! skin and its flesh are like. The host turns them into pictures once (see
//! `art`) and lights them as they are drawn, so a fruit keeps its shine at
//! the top left however it tumbles.

use crate::Shapes;
use crate::art::{Art, Cell};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Apple,
    Orange,
    Pear,
    Lemon,
    Watermelon,
    Banana,
    Strawberry,
    Peach,
    Kiwi,
    Plum,
    Pineapple,
    /// The spiky ball. Slicing it costs a life.
    Hazard,
}

impl Kind {
    pub const FRUIT: [Kind; 11] = [
        Kind::Apple,
        Kind::Orange,
        Kind::Pear,
        Kind::Lemon,
        Kind::Watermelon,
        Kind::Banana,
        Kind::Strawberry,
        Kind::Peach,
        Kind::Kiwi,
        Kind::Plum,
        Kind::Pineapple,
    ];

    /// Radius as a fraction of the screen height.
    pub fn radius(self) -> f32 {
        match self {
            Kind::Apple => 0.064,
            Kind::Orange => 0.060,
            Kind::Pear => 0.066,
            Kind::Lemon => 0.058,
            Kind::Watermelon => 0.074,
            Kind::Banana => 0.07,
            Kind::Strawberry => 0.05,
            Kind::Peach => 0.062,
            Kind::Kiwi => 0.052,
            Kind::Plum => 0.054,
            Kind::Pineapple => 0.08,
            Kind::Hazard => 0.062,
        }
    }

    /// The pitch of its slice sound, in semitones from the A above middle C.
    /// Bigger fruit sounds lower.
    pub fn pitch(self) -> f32 {
        match self {
            Kind::Strawberry => 9.0,
            Kind::Kiwi => 8.0,
            Kind::Lemon => 7.0,
            Kind::Plum => 6.0,
            Kind::Orange => 5.0,
            Kind::Peach => 4.0,
            Kind::Apple => 3.0,
            Kind::Banana => 2.0,
            Kind::Pear => 0.0,
            Kind::Watermelon => -4.0,
            Kind::Pineapple => -5.0,
            Kind::Hazard => -12.0,
        }
    }

    /// The colours of the drops that fly out when it is cut.
    pub fn juice(self) -> [u32; 2] {
        match self {
            Kind::Apple => [0xFFF1D6, 0xE5383B],
            Kind::Orange => [0xFFB347, 0xFF8C1A],
            Kind::Pear => [0xE6F0A3, 0xA7C93A],
            Kind::Lemon => [0xFFF3A6, 0xFFD43B],
            Kind::Watermelon => [0xFF4D6D, 0xFF8FA3],
            Kind::Banana => [0xFFF6C8, 0xFFE066],
            Kind::Strawberry => [0xFF3355, 0xFF8FA3],
            Kind::Peach => [0xFFC873, 0xFF9E6B],
            Kind::Kiwi => [0x8DC63F, 0xD9EFA8],
            Kind::Plum => [0xE8D44D, 0x8E3B9E],
            Kind::Pineapple => [0xFFE066, 0xFFF2A8],
            Kind::Hazard => [0xFF3B3B, 0x2B2B33],
        }
    }
}

/// The fruit whole and cut, the spike ball and the heart, as solid shapes that
/// the host turns into pictures. Six cells to a row.
pub static ART: Art = Art::new("fruit", include_str!("fruit.wgsl"), (6 * SIDE, 4 * SIDE), &CELLS);
/// A cell's side in texels, and how much of the fruit's space it shows: a
/// fruit's radius is 1, and stems and leaves reach past it.
const SIDE: u32 = 384;
const REACH: f32 = 1.4;
const CELLS: [Cell; 24] = {
    let mut cells = [Cell::model(0, 0, SIDE, SIDE); 24];
    let mut i = 0;
    while i < 24 {
        cells[i] = Cell::model(i as u32 % 6 * SIDE, i as u32 / 6 * SIDE, SIDE, SIDE);
        i += 1;
    }
    cells
};
const HEART: usize = 23;

/// Draws one fruit. `cut` draws its inside, as seen once it has been sliced;
/// the caller clips that to one half.
pub fn draw(g: &mut Shapes, kind: Kind, cx: f32, cy: f32, r: f32, rot: f32, cut: bool) {
    let cut = cut && kind != Kind::Hazard;
    let half = r * REACH;
    g.sprite(&ART, kind as usize * 2 + cut as usize, cx, cy, half, half, rot, [1.0; 4]);
}

/// A heart for the lives display, centred on (`cx`, `cy`).
pub fn heart(g: &mut Shapes, cx: f32, cy: f32, size: f32, color: [f32; 4]) {
    let half = size * 1.32;
    g.sprite(&ART, HEART, cx, cy, half, half, 0.0, color);
}

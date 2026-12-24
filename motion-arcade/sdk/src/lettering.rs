//! The sizes of the letters. The host draws text from a texture of letters
//! it makes from the system's rounded font when it starts (`src/lettering.rs`
//! in the app); a game only needs to know how wide each letter is and where
//! it lies in that texture, which is what is here.
//!
//! The widths are written down, not measured, so that a screen is laid out
//! the same way in every package and on every Mac. If a Mac's font differs,
//! the host stretches its letters to fit these widths.

/// The two weights of the font: one for reading and one for big titles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// Bold: everything from a button down to the small print.
    Text = 0,
    /// Black: `Shapes::title`.
    Title = 1,
}

/// The letters drawn are ASCII's printable ones. Anything else is a gap.
pub const FIRST: u32 = 32;
pub const LETTERS: usize = 95;

/// The texture of letters: a grid of square cells, the title face under the
/// text face. A letter's origin (the left end of its baseline) is `ORIGIN`
/// into its cell, and an em, the font's own size, is `EM` texels.
pub const COLUMNS: usize = 16;
pub const ROWS: usize = 12;
pub const CELL: usize = 128;
pub const EM: f32 = 92.0;
pub const ORIGIN: (f32, f32) = (18.0, 90.0);
/// How far, in ems, the texture knows the distance to a letter's edge, which
/// is as wide as an outline or a soft edge can be.
pub const REACH: f32 = 0.17;

/// The height of a capital letter, in ems.
pub const CAPITAL: f32 = 0.7046;

/// How far the pen moves on after each letter, in thousandths of an em.
/// Figures are all one width, so a score does not shake as it changes.
pub const ADVANCE: [[u16; LETTERS]; 2] = [
    [
        300, 316, 453, 638, 647, 884, 702, 228, 382, 382, 449, 647, 278, 442, 278, 382, 640, 640, 640, 640, 640, 640, 640, 640, 640, 640, 278, 278, 647, 647, 647, 534, 884, 690, 640, 712, 700, 573, 548, 727, 729, 265, 558, 660, 543, 863, 714, 752,
        617, 752, 640, 631, 602, 708, 678, 965, 685, 665, 631, 382, 382, 382, 449, 418, 493, 547, 597, 545, 595, 555, 356, 593, 584, 240, 240, 538, 242, 863, 576, 573, 593, 593, 364, 515, 355, 576, 528, 790, 528, 543, 505, 382, 382, 382, 647,
    ],
    [
        300, 366, 513, 672, 689, 987, 734, 245, 441, 441, 498, 689, 302, 455, 302, 441, 685, 685, 685, 685, 685, 685, 685, 685, 685, 685, 302, 302, 689, 689, 689, 578, 893, 749, 675, 739, 721, 594, 568, 747, 760, 305, 621, 706, 562, 895, 729, 773,
        657, 773, 681, 669, 622, 719, 726, 1007, 736, 718, 645, 441, 441, 441, 498, 433, 496, 592, 640, 588, 637, 598, 408, 637, 629, 275, 275, 590, 280, 923, 625, 615, 637, 637, 419, 564, 409, 625, 572, 865, 586, 600, 542, 441, 441, 441, 689,
    ],
];

/// A letter's place in `ADVANCE` and in the texture, if it is one that is drawn.
pub fn index(letter: char) -> Option<usize> {
    (letter as u32).checked_sub(FIRST).map(|i| i as usize).filter(|&i| i < LETTERS)
}

/// How far the pen moves on after a letter, in ems.
pub fn advance(face: Face, letter: char) -> f32 {
    ADVANCE[face as usize][index(letter).unwrap_or(0)] as f32 / 1000.0
}

/// The top left texel of a letter's cell.
pub fn cell(face: Face, index: usize) -> (f32, f32) {
    let row = index / COLUMNS + face as usize * (ROWS / 2);
    ((index % COLUMNS * CELL) as f32, (row * CELL) as f32)
}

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

/// The letters that are always there are ASCII's printable ones. `other`
/// says which more can be drawn. Anything else is a gap.
pub const FIRST: u32 = 32;
pub const LETTERS: usize = 95;

/// The texture of letters: a grid of square cells, the title face under the
/// text face. A letter's origin (the left end of its baseline) is `ORIGIN`
/// into its cell, and an em, the font's own size, is `EM` texels.
pub const COLUMNS: usize = 16;
pub const ROWS: usize = 2 * FACE_ROWS + OTHERS / COLUMNS;
const FACE_ROWS: usize = 6;
/// The cells below those, for letters that are not ASCII's. The host draws
/// each one there when it is first wanted, and so many fit at a time.
pub const OTHERS: usize = 256;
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
    match index(letter) {
        Some(index) => ADVANCE[face as usize][index] as f32 / 1000.0,
        None => other(letter).unwrap_or(ADVANCE[face as usize][0] as f32 / 1000.0),
    }
}

/// The top left texel of a letter's cell.
pub fn cell(face: Face, index: usize) -> (f32, f32) {
    let row = index / COLUMNS + face as usize * FACE_ROWS;
    ((index % COLUMNS * CELL) as f32, (row * CELL) as f32)
}

/// The top left texel of one of the cells for letters that are not ASCII's.
pub fn other_cell(at: usize) -> (f32, f32) {
    ((at % COLUMNS * CELL) as f32, ((2 * FACE_ROWS + at / COLUMNS) * CELL) as f32)
}

/// How far above the line such a letter reaches at most, with its accent, and
/// how far below it, in ems.
pub const TALLEST: f32 = 0.93;
pub const LOWEST: f32 = 0.2;
/// The size of a letter that fills a square, beside the others, and the room
/// it is given.
pub const SQUARE: f32 = 0.88;

/// Whether a letter fills a square: Japanese, Chinese and Korean ones do.
pub fn is_square(letter: char) -> bool {
    matches!(letter as u32, 0x3001..=0x3029 | 0x3041..=0x30FF | 0x3105..=0x318E | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFF01..=0xFF5E | 0x20000..=0x3134F)
}

/// How far the pen moves on after a letter that is not one of ASCII's, in
/// ems, or `None` if it is not one the host draws: scripts whose letters
/// join up, stack or run from right to left, and pictures.
pub fn other(letter: char) -> Option<f32> {
    if is_square(letter) {
        return Some(SQUARE);
    }
    let code = letter as usize;
    let (from, widths) = WIDTHS.iter().find(|(from, widths)| (*from..from + widths.len()).contains(&code))?;
    Some(widths[code - from] as f32 / 1000.0).filter(|&wide| wide > 0.0)
}

/// As `ADVANCE`, for letters with accents, Greek and Cyrillic, each stretch
/// after the letter it starts at.
const WIDTHS: [(usize, &[u16]); 3] = [
    (
        0xA1,
        &[
            316, 647, 647, 0, 647, 0, 646, 0, 829, 328, 662, 0, 0, 575, 0, 449, 647, 343, 357, 0, 627, 0, 309, 0, 280, 341, 662, 758, 769, 822, 534, 690, 690, 690, 690, 690, 690, 995, 712, 573, 573,
            573, 573, 265, 265, 265, 265, 712, 714, 752, 752, 752, 752, 752, 647, 752, 708, 708, 708, 708, 665, 649, 649, 547, 547, 547, 547, 547, 547, 878, 545, 555, 555, 555, 555, 240, 240, 240, 240,
            587, 576, 573, 573, 573, 573, 573, 647, 573, 576, 576, 576, 576, 543, 598, 543, 690, 547, 690, 547, 690, 547, 712, 545, 712, 545, 712, 545, 712, 545, 700, 698, 709, 607, 573, 555, 573, 555,
            573, 555, 573, 555, 573, 555, 727, 593, 727, 593, 727, 593, 727, 593, 730, 584, 742, 590, 265, 240, 265, 240, 265, 240, 265, 240, 265, 240, 823, 485, 558, 240, 660, 538, 552, 543, 242, 543,
            242, 543, 348, 552, 402, 549, 261, 714, 576, 714, 576, 714, 576, 0, 0, 576, 752, 573, 752, 573, 752, 573, 1082, 924, 640, 364, 640, 364, 640, 364, 631, 515, 631, 515, 631, 515, 631, 515,
            602, 355, 602, 421, 619, 381, 708, 576, 708, 576, 708, 576, 708, 576, 708, 576, 708, 576, 965, 790, 665, 543, 665, 631, 505, 631, 505, 631, 505, 0,
        ],
    ),
    (
        0x370,
        &[
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 733, 0, 782, 938, 474, 0, 876, 0, 884, 893, 307, 690, 640, 538, 681, 573, 631, 730, 774, 265, 660, 675, 863, 714, 626, 752,
            720, 617, 0, 618, 602, 665, 873, 685, 822, 765, 265, 665, 636, 558, 638, 307, 552, 636, 593, 563, 564, 558, 467, 634, 598, 307, 582, 568, 627, 559, 483, 571, 704, 587, 538, 646, 532, 552,
            747, 594, 744, 771, 307, 552, 571, 552, 771, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 548, 548,
        ],
    ),
    (
        0x400,
        &[
            583, 583, 846, 548, 721, 641, 274, 274, 568, 1074, 1082, 854, 674, 742, 652, 732, 700, 638, 649, 548, 762, 583, 1008, 628, 742, 742, 674, 717, 873, 739, 762, 732, 632, 721, 611, 652, 862,
            695, 776, 701, 970, 1014, 760, 887, 632, 721, 1020, 668, 557, 591, 545, 447, 634, 564, 815, 528, 593, 593, 552, 579, 746, 588, 582, 583, 604, 550, 497, 552, 770, 537, 621, 566, 820, 857,
            632, 742, 526, 550, 812, 544, 564, 564, 594, 449, 550, 524, 250, 250, 250, 862, 863, 594, 552, 593, 552, 585,
        ],
    ),
];

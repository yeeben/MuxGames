//! Makes the texture of letters that text is drawn from. The app ships no
//! font: when it starts it asks macOS for the system's rounded one, draws
//! each letter once, large, and keeps how far every point is from the
//! letter's edge. From distances the GPU can draw sharp letters at any size,
//! with outlines and soft shadows. Where each letter goes, and how wide it
//! is, is set by `arcade_sdk::lettering`, which the games lay text out by.

use std::ffi::c_void;

use arcade_sdk::lettering::{ADVANCE, CAPITAL, CELL, COLUMNS, EM, FIRST, Face, LETTERS, ORIGIN, LOWEST, OTHERS, REACH, ROWS, SQUARE, TALLEST, cell, is_square, other, other_cell};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{class, msg_send};

pub const WIDTH: usize = COLUMNS * CELL;
pub const HEIGHT: usize = ROWS * CELL;

#[repr(C)]
#[derive(Clone, Copy)]
struct Pair(f64, f64);

/// A letter's outline: its left and bottom, and how wide and tall it is.
#[repr(C)]
struct Bounds(f64, f64, f64, f64);

/// A stretch of a string: where it starts, and how long it is.
#[repr(C)]
struct Range(isize, isize);

type Ref = *const c_void;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(what: Ref);
}

#[cfg_attr(target_os = "macos", link(name = "AppKit", kind = "framework"))]
#[cfg_attr(target_os = "ios", link(name = "UIKit", kind = "framework"))]
unsafe extern "C" {
    /// The name the system gives the rounded design of its font.
    #[cfg_attr(target_os = "macos", link_name = "NSFontDescriptorSystemDesignRounded")]
    #[cfg_attr(target_os = "ios", link_name = "UIFontDescriptorSystemDesignRounded")]
    static ROUNDED_DESIGN: Ref;
}

/// The system's class for fonts. AppKit's and UIKit's take the same messages.
fn font_class() -> &'static AnyClass {
    if cfg!(target_os = "ios") { class!(UIFont) } else { class!(NSFont) }
}

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    fn CTFontGetGlyphsForCharacters(font: Ref, letters: *const u16, glyphs: *mut u16, count: isize) -> bool;
    fn CTFontGetAdvancesForGlyphs(font: Ref, orientation: u32, glyphs: *const u16, advances: *mut Pair, count: isize) -> f64;
    fn CTFontGetBoundingRectsForGlyphs(font: Ref, orientation: u32, glyphs: *const u16, boxes: *mut Bounds, count: isize) -> Bounds;
    fn CTFontGetCapHeight(font: Ref) -> f64;
    fn CTFontCreateForString(font: Ref, text: Ref, range: Range) -> Ref;
    fn CTFontDrawGlyphs(font: Ref, glyphs: *const u16, at: *const Pair, count: usize, context: Ref);
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGBitmapContextCreate(data: *mut c_void, width: usize, height: usize, bits: usize, stride: usize, space: Ref, info: u32) -> Ref;
    fn CGContextSetGrayFillColor(context: Ref, gray: f64, alpha: f64);
    fn CGContextSaveGState(context: Ref);
    fn CGContextRestoreGState(context: Ref);
    fn CGContextTranslateCTM(context: Ref, x: f64, y: f64);
    fn CGContextScaleCTM(context: Ref, x: f64, y: f64);
    fn CGContextRelease(context: Ref);
    fn CGColorSpaceCreateDeviceGray() -> Ref;
    fn CGColorSpaceRelease(space: Ref);
}

/// The system font at `size`: rounded if this Mac has it that way.
fn font(face: Face, size: f64) -> Option<Retained<AnyObject>> {
    // AppKit's own numbers for its bold and black weights.
    let weight: f64 = match face {
        Face::Text => 0.4,
        Face::Title => 0.62,
    };
    // Safe: plain AppKit and UIKit calls with the argument types they are declared with.
    unsafe {
        let plain: Option<Retained<AnyObject>> = msg_send![font_class(), systemFontOfSize: size, weight: weight];
        let plain = plain?;
        let descriptor: Retained<AnyObject> = msg_send![&plain, fontDescriptor];
        let design = ROUNDED_DESIGN as *const AnyObject;
        let rounded: Option<Retained<AnyObject>> = msg_send![&descriptor, fontDescriptorWithDesign: design];
        let font: Option<Retained<AnyObject>> = rounded.and_then(|rounded| msg_send![font_class(), fontWithDescriptor: &*rounded, size: size]);
        Some(font.unwrap_or(plain))
    }
}

/// Every letter's shape, white on black, a byte a texel, laid out in cells.
fn draw_letters() -> Vec<u8> {
    let mut pixels = vec![0u8; WIDTH * HEIGHT];
    autoreleasepool(|_| {
        for face in [Face::Text, Face::Title] {
            let Some(font) = font(face, EM as f64) else {
                eprintln!("The system font could not be loaded; text will be missing.");
                return;
            };
            // Safe: an NSFont is a CTFont, the context draws into `pixels`,
            // which outlives it, and every pointer is to a live value.
            unsafe {
                let font: Ref = Retained::as_ptr(&font).cast();
                let space = CGColorSpaceCreateDeviceGray();
                let context = CGBitmapContextCreate(pixels.as_mut_ptr().cast(), WIDTH, HEIGHT, 8, WIDTH, space, 0);
                CGColorSpaceRelease(space);
                if context.is_null() {
                    return;
                }
                CGContextSetGrayFillColor(context, 1.0, 1.0);
                // Fit the capitals to the height the games lay text out by.
                let tall = CAPITAL as f64 * EM as f64 / CTFontGetCapHeight(font).max(1.0);
                for index in 1..LETTERS {
                    let letter = (FIRST as usize + index) as u16;
                    let (mut glyph, mut size) = (0u16, Pair(0.0, 0.0));
                    if !CTFontGetGlyphsForCharacters(font, &letter, &mut glyph, 1) {
                        continue;
                    }
                    CTFontGetAdvancesForGlyphs(font, 0, &glyph, &mut size, 1);
                    // The room the games give the letter. A figure sits in
                    // the middle of its room; other letters are stretched to
                    // fill it, which on the Mac the widths came from is not
                    // at all.
                    let room = ADVANCE[face as usize][index] as f64 / 1000.0 * EM as f64;
                    let natural = size.0 * tall;
                    let digit = (letter as u8).is_ascii_digit();
                    let wide = if digit && natural <= room * 1.05 { tall } else { tall * room / natural.max(0.01) };
                    let shift = (room - size.0 * wide) / 2.0;
                    let (x, y) = cell(face, index);
                    CGContextSaveGState(context);
                    // Core Graphics counts rows from the bottom.
                    CGContextTranslateCTM(context, (x + ORIGIN.0) as f64 + shift, HEIGHT as f64 - (y + ORIGIN.1) as f64);
                    CGContextScaleCTM(context, wide, tall);
                    CTFontDrawGlyphs(font, &glyph, &Pair(0.0, 0.0), 1, context);
                    CGContextRestoreGState(context);
                }
                CGContextRelease(context);
            }
        }
    });
    pixels
}

/// A letter that is not one of ASCII's, white on black in a cell of its own,
/// from whichever of the Mac's fonts has it. `None` if none has.
fn draw_other(face: Face, letter: char) -> Option<Vec<u8>> {
    let room = other(letter)? as f64 * EM as f64;
    let mut pixels = vec![0u8; CELL * CELL];
    autoreleasepool(|_| {
        let ours = font(face, EM as f64)?;
        let mut units = [0u16; 2];
        let count = letter.encode_utf16(&mut units).len();
        let text = objc2_foundation::NSString::from_str(letter.encode_utf8(&mut [0; 4]));
        // Safe: an NSFont is a CTFont and an NSString a CFString, the context
        // draws into `pixels`, which outlives it, and what is made here is
        // let go of here.
        unsafe {
            let ours: Ref = Retained::as_ptr(&ours).cast();
            let font = CTFontCreateForString(ours, Retained::as_ptr(&text).cast(), Range(0, count as isize));
            if font.is_null() {
                return None;
            }
            let (mut glyphs, mut size, mut bounds) = ([0u16; 2], Pair(0.0, 0.0), Bounds(0.0, 0.0, 0.0, 0.0));
            let found = CTFontGetGlyphsForCharacters(font, units.as_ptr(), glyphs.as_mut_ptr(), count as isize) && glyphs[0] != 0;
            let space = CGColorSpaceCreateDeviceGray();
            let context = CGBitmapContextCreate(pixels.as_mut_ptr().cast(), CELL, CELL, 8, CELL, space, 0);
            CGColorSpaceRelease(space);
            if found && !context.is_null() {
                CTFontGetAdvancesForGlyphs(font, 0, glyphs.as_ptr(), &mut size, 1);
                CTFontGetBoundingRectsForGlyphs(font, 0, glyphs.as_ptr(), &mut bounds, 1);
                // As big as the capitals beside it, or a letter that fills a
                // square a little smaller, and lower if its accent would not
                // fit in the cell.
                let big = CAPITAL as f64 * EM as f64 / CTFontGetCapHeight(ours).max(1.0) * if is_square(letter) { SQUARE as f64 } else { 1.0 };
                let (above, below) = (bounds.1 + bounds.3, -bounds.1);
                let tall = big.min(TALLEST as f64 * EM as f64 / above.max(1.0)).min(LOWEST as f64 * EM as f64 / below.max(1.0));
                let wide = big.min(room / size.0.max(0.01));
                CGContextSetGrayFillColor(context, 1.0, 1.0);
                CGContextTranslateCTM(context, ORIGIN.0 as f64 + (room - size.0 * wide) / 2.0, CELL as f64 - ORIGIN.1 as f64);
                CGContextScaleCTM(context, wide, tall);
                CTFontDrawGlyphs(font, glyphs.as_ptr(), &Pair(0.0, 0.0), 1, context);
            }
            if !context.is_null() {
                CGContextRelease(context);
            }
            CFRelease(font);
            found.then_some(())
        }
    })?;
    distances(&mut pixels);
    Some(pixels)
}

/// The letters that are not ASCII's: which cell each is in, and which cells
/// can be used again.
#[derive(Default)]
pub struct Others {
    /// Each letter, and the frame that last had it in. One that no font here
    /// has is kept as `None`, so as not to look for it again.
    cells: Vec<Option<(Face, char, u64)>>,
    missing: Vec<char>,
    frame: u64,
}

impl Others {
    pub fn next_frame(&mut self) {
        self.frame += 1;
    }

    /// The top left texel of the cell this letter is in. If it has only now
    /// been put there, `fill` is handed the cell and its texels first.
    pub fn place(&mut self, face: Face, letter: char, mut fill: impl FnMut((f32, f32), &[u8])) -> Option<(f32, f32)> {
        let frame = self.frame;
        if let Some(at) = self.cells.iter().position(|cell| cell.is_some_and(|cell| (cell.0, cell.1) == (face, letter))) {
            self.cells[at] = Some((face, letter, frame));
            return Some(other_cell(at));
        }
        if self.missing.contains(&letter) {
            return None;
        }
        // A cell nobody has had yet, or the one not drawn for the longest.
        let at = if self.cells.len() < OTHERS {
            self.cells.len()
        } else {
            let last = |at: &usize| self.cells[*at].map_or(0, |cell| cell.2);
            (0..OTHERS).min_by_key(last).filter(|at| last(at) < frame)?
        };
        let Some(pixels) = draw_other(face, letter) else {
            self.missing.push(letter);
            return None;
        };
        fill(other_cell(at), &pixels);
        self.cells.resize(self.cells.len().max(at + 1), None);
        self.cells[at] = Some((face, letter, frame));
        Some(other_cell(at))
    }
}

/// The squared distance along one line from each place to the nearest one
/// with a small `f`, added to it (Felzenszwalb and Huttenlocher's method).
fn spread(f: &mut [f32], from: &mut [f32], v: &mut [usize], z: &mut [f32]) {
    let n = f.len();
    from[..n].copy_from_slice(f);
    let mut k = 0;
    (v[0], z[0], z[1]) = (0, f32::NEG_INFINITY, f32::INFINITY);
    for q in 1..n {
        let meet = |r: usize| (from[q] - from[r] + (q * q) as f32 - (r * r) as f32) / (2 * (q - r)) as f32;
        while k > 0 && meet(v[k]) <= z[k] {
            k -= 1;
        }
        let s = meet(v[k]);
        k += 1;
        (v[k], z[k], z[k + 1]) = (q, s, f32::INFINITY);
    }
    k = 0;
    for (q, out) in f.iter_mut().enumerate() {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let gap = q as f32 - v[k] as f32;
        *out = gap * gap + from[v[k]];
    }
}

/// Turns a cell from how much of each texel a letter covers into how far it
/// is from the letter's edge: 128 on the edge, more inside it and less
/// outside, reaching 0 and 255 at `REACH` ems away.
fn distances(cell: &mut [u8]) {
    const FAR: f32 = 1.0e9;
    if cell.iter().all(|&ink| ink == 0) {
        return;
    }
    let (mut outside, mut inside) = (vec![0.0f32; CELL * CELL], vec![0.0f32; CELL * CELL]);
    let (mut line, mut from, mut v, mut z) = (vec![0.0f32; CELL], vec![0.0f32; CELL], vec![0usize; CELL + 1], vec![0.0f32; CELL + 2]);
    for (i, &ink) in cell.iter().enumerate() {
        // A half-covered texel is half a texel from the edge.
        (outside[i], inside[i]) = match ink as f32 / 255.0 {
            ink if ink <= 0.0 => (FAR, 0.0),
            ink if ink >= 1.0 => (0.0, FAR),
            ink => ((0.5 - ink).max(0.0).powi(2), (ink - 0.5).max(0.0).powi(2)),
        };
    }
    for field in [&mut outside, &mut inside] {
        for x in 0..CELL {
            (0..CELL).for_each(|y| line[y] = field[y * CELL + x]);
            spread(&mut line, &mut from, &mut v, &mut z);
            (0..CELL).for_each(|y| field[y * CELL + x] = line[y]);
        }
        for y in 0..CELL {
            spread(&mut field[y * CELL..(y + 1) * CELL], &mut from, &mut v, &mut z);
        }
    }
    for (i, out) in cell.iter_mut().enumerate() {
        let away = (outside[i].sqrt() - inside[i].sqrt()) / (REACH * EM);
        *out = ((0.5 - away / 2.0).clamp(0.0, 1.0) * 255.0).round() as u8;
    }
}

/// The texture of letters, with the cells for others still empty.
pub fn texture() -> Vec<u8> {
    let mut pixels = draw_letters();
    let mut one = vec![0u8; CELL * CELL];
    for face in [Face::Text, Face::Title] {
        for index in 1..LETTERS {
            let (x, y) = cell(face, index);
            let row = |dy: usize| ((y as usize + dy) * WIDTH + x as usize)..((y as usize + dy) * WIDTH + x as usize + CELL);
            (0..CELL).for_each(|dy| one[dy * CELL..(dy + 1) * CELL].copy_from_slice(&pixels[row(dy)]));
            distances(&mut one);
            (0..CELL).for_each(|dy| pixels[row(dy)].copy_from_slice(&one[dy * CELL..(dy + 1) * CELL]));
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_is_drawn_inside_its_own_cell() {
        let texture = texture();
        for face in [Face::Text, Face::Title] {
            for index in 1..LETTERS {
                let (x, y) = cell(face, index);
                let letter = (FIRST as u8 + index as u8) as char;
                let at = |dx: usize, dy: usize| texture[(y as usize + dy) * WIDTH + x as usize + dx];
                let inside = (0..CELL * CELL).filter(|i| at(i % CELL, i / CELL) > 128).count();
                assert!(inside > 60, "{letter:?} of {face:?} is missing: {inside} texels");
                let border = (0..CELL).flat_map(|i| [at(i, 0), at(i, CELL - 1), at(0, i), at(CELL - 1, i)]).max().unwrap();
                assert!(border < 110, "{letter:?} of {face:?} runs out of its cell");
            }
        }
    }

    #[test]
    fn letters_from_other_scripts_are_found_and_fit_their_cells() {
        for letter in ['\u{c9}', '\u{15a}', '\u{416}', '\u{419}', '\u{3a9}', '\u{6b4c}', '\u{3042}', '\u{30a2}', '\u{d55c}', '\u{4e2d}'] {
            let pixels = draw_other(Face::Text, letter).unwrap_or_else(|| panic!("no font has {letter:?}"));
            assert!(pixels.iter().filter(|&&at| at > 128).count() > 60, "{letter:?} is missing");
            let border = (0..CELL).flat_map(|i| [i, (CELL - 1) * CELL + i, i * CELL, i * CELL + CELL - 1]).map(|at| pixels[at]).max().unwrap();
            assert!(border < 128, "{letter:?} runs out of its cell");
        }
        // One with no letters of its own, and one that runs from right to left.
        assert!(draw_other(Face::Text, '\u{1f3b5}').is_none() && draw_other(Face::Text, '\u{627}').is_none());
    }

    #[test]
    fn a_cell_is_kept_while_it_is_in_use_and_used_again_after() {
        let mut others = Others::default();
        let letters: Vec<char> = (0..OTHERS as u32 + 1).filter_map(|i| char::from_u32(0x4E00 + i)).collect();
        let mut drawn = 0;
        others.next_frame();
        let places: Vec<_> = letters.iter().map(|&letter| others.place(Face::Text, letter, |_, _| drawn += 1)).collect();
        assert!(places[..OTHERS].iter().all(Option::is_some) && places[OTHERS].is_none(), "there is room for {OTHERS} at once");
        others.next_frame();
        assert_eq!(others.place(Face::Text, letters[1], |_, _| drawn += 1), places[1]);
        let taken = others.place(Face::Text, letters[OTHERS], |_, _| drawn += 1);
        assert!(taken.is_some() && taken != places[1]);
        assert_eq!(drawn, OTHERS + 1);
    }
}

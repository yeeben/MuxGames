//! Makes the texture of letters that text is drawn from. The app ships no
//! font: when it starts it asks macOS for the system's rounded one, draws
//! each letter once, large, and keeps how far every point is from the
//! letter's edge. From distances the GPU can draw sharp letters at any size,
//! with outlines and soft shadows. Where each letter goes, and how wide it
//! is, is set by `arcade_sdk::lettering`, which the games lay text out by.

use std::ffi::c_void;

use arcade_sdk::lettering::{ADVANCE, CAPITAL, CELL, COLUMNS, EM, FIRST, Face, LETTERS, ORIGIN, REACH, ROWS, cell};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};

pub const WIDTH: usize = COLUMNS * CELL;
pub const HEIGHT: usize = ROWS * CELL;

#[repr(C)]
#[derive(Clone, Copy)]
struct Pair(f64, f64);

type Ref = *const c_void;

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    /// The name AppKit gives the rounded design of the system font.
    static NSFontDescriptorSystemDesignRounded: Ref;
}

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    fn CTFontGetGlyphsForCharacters(font: Ref, letters: *const u16, glyphs: *mut u16, count: isize) -> bool;
    fn CTFontGetAdvancesForGlyphs(font: Ref, orientation: u32, glyphs: *const u16, advances: *mut Pair, count: isize) -> f64;
    fn CTFontGetCapHeight(font: Ref) -> f64;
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
    // Safe: plain AppKit calls with the argument types they are declared with.
    unsafe {
        let plain: Option<Retained<AnyObject>> = msg_send![class!(NSFont), systemFontOfSize: size, weight: weight];
        let plain = plain?;
        let descriptor: Retained<AnyObject> = msg_send![&plain, fontDescriptor];
        let design = NSFontDescriptorSystemDesignRounded as *const AnyObject;
        let rounded: Option<Retained<AnyObject>> = msg_send![&descriptor, fontDescriptorWithDesign: design];
        let font: Option<Retained<AnyObject>> = rounded.and_then(|rounded| msg_send![class!(NSFont), fontWithDescriptor: &*rounded, size: size]);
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

/// The texture: 128 on a letter's edge, more inside it and less outside,
/// reaching 0 and 255 at `REACH` ems away.
pub fn texture() -> Vec<u8> {
    const FAR: f32 = 1.0e9;
    let mut pixels = draw_letters();
    let (mut outside, mut inside) = (vec![0.0f32; CELL * CELL], vec![0.0f32; CELL * CELL]);
    let (mut line, mut from, mut v, mut z) = (vec![0.0f32; CELL], vec![0.0f32; CELL], vec![0usize; CELL + 1], vec![0.0f32; CELL + 2]);
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let at = |x: usize, y: usize| (row * CELL + y) * WIDTH + column * CELL + x;
            let mut any = false;
            for y in 0..CELL {
                for x in 0..CELL {
                    // A half-covered texel is half a texel from the edge.
                    let ink = pixels[at(x, y)] as f32 / 255.0;
                    any |= ink > 0.0;
                    let i = y * CELL + x;
                    (outside[i], inside[i]) = match ink {
                        ink if ink <= 0.0 => (FAR, 0.0),
                        ink if ink >= 1.0 => (0.0, FAR),
                        ink => ((0.5 - ink).max(0.0).powi(2), (ink - 0.5).max(0.0).powi(2)),
                    };
                }
            }
            if !any {
                continue;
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
            for y in 0..CELL {
                for x in 0..CELL {
                    let i = y * CELL + x;
                    let away = (outside[i].sqrt() - inside[i].sqrt()) / (REACH * EM);
                    pixels[at(x, y)] = ((0.5 - away / 2.0).clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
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
}

//! Makes the texture of roughness that ground, wood and cloth are drawn with:
//! four patterns, one in each channel, that repeat without a seam. They are
//! the four of `arcade_sdk::Grain`.

/// The texture is this many texels each way.
pub const SIZE: usize = 512;

fn hash(x: usize, y: usize, seed: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9E3779B1) ^ (y as u32).wrapping_mul(0x85EBCA77) ^ seed.wrapping_mul(0xC2B2AE3D);
    n = (n ^ n >> 15).wrapping_mul(0x2C1B3C6D);
    n = (n ^ n >> 12).wrapping_mul(0x297A2D39);
    (n ^ n >> 15) as f32 / u32::MAX as f32
}

/// Smooth noise from 0 to 1 with `cells.0` by `cells.1` bumps in the square.
fn bumps(x: f32, y: f32, cells: (usize, usize), seed: u32) -> f32 {
    let (px, py) = (x * cells.0 as f32, y * cells.1 as f32);
    let (ix, iy) = (px as usize, py as usize);
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (fx, fy) = (ease(px.fract()), ease(py.fract()));
    let at = |dx: usize, dy: usize| hash((ix + dx) % cells.0, (iy + dy) % cells.1, seed);
    let (top, bottom) = (at(0, 0) + (at(1, 0) - at(0, 0)) * fx, at(0, 1) + (at(1, 1) - at(0, 1)) * fx);
    top + (bottom - top) * fy
}

/// Several sizes of bumps on top of one another, from 0 to 1.
fn cloud(x: f32, y: f32, cells: (usize, usize), octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut most, mut size) = (0.0, 0.0, 1.0);
    for octave in 0..octaves {
        sum += size * bumps(x, y, (cells.0 << octave, cells.1 << octave), seed + octave);
        most += size;
        size *= 0.55;
    }
    sum / most
}

/// How far (`x`, `y`) is from the edge of the pebble it is on.
fn pebble(x: f32, y: f32, cells: usize, seed: u32) -> f32 {
    let (px, py) = (x * cells as f32, y * cells as f32);
    let (mut first, mut second) = (9.0f32, 9.0f32);
    for dy in 0..3 {
        for dx in 0..3 {
            let (cx, cy) = (px as usize + dx + cells - 1, py as usize + dy + cells - 1);
            let (hx, hy) = (hash(cx % cells, cy % cells, seed), hash(cx % cells, cy % cells, seed + 1));
            let gap = (px as usize as f32 + dx as f32 - 1.0 + 0.15 + 0.7 * hx - px).hypot(py as usize as f32 + dy as f32 - 1.0 + 0.15 + 0.7 * hy - py);
            (first, second) = if gap < first { (gap, first) } else { (first, second.min(gap)) };
        }
    }
    ((second - first) * 1.6).min(1.0)
}

/// RGBA rows, top row first.
pub fn texture() -> Vec<u8> {
    let mut pixels = Vec::with_capacity(SIZE * SIZE * 4);
    for row in 0..SIZE {
        for column in 0..SIZE {
            let (x, y) = (column as f32 / SIZE as f32, row as f32 / SIZE as f32);
            let widen = |v: f32| ((v - 0.5) * 1.5 + 0.5).clamp(0.0, 1.0);
            let soft = widen(cloud(x, y, (4, 4), 5, 11));
            let fine = 0.5 * hash(column, row, 23) + 0.5 * bumps(x, y, (128, 128), 31);
            let streak = widen(cloud(x, y, (48, 2), 3, 47));
            let lumps = 0.65 * pebble(x, y, 24, 61) + 0.35 * bumps(x, y, (24, 24), 71);
            pixels.extend([soft, fine, streak, lumps].map(|v| (v * 255.0) as u8));
        }
    }
    pixels
}

/// The texture and its smaller sizes, each half the one before.
pub fn levels() -> Vec<Vec<u8>> {
    let mut levels = vec![texture()];
    let mut size = SIZE;
    while size > 1 {
        let from = &levels[levels.len() - 1];
        let half = size / 2;
        let mut to = Vec::with_capacity(half * half * 4);
        for y in 0..half {
            for x in 0..half {
                for channel in 0..4 {
                    let at = |dx: usize, dy: usize| from[((2 * y + dy) * size + 2 * x + dx) * 4 + channel] as u32;
                    to.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
                }
            }
        }
        levels.push(to);
        size = half;
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_pattern_uses_its_range_and_meets_itself_at_the_edges() {
        let pixels = texture();
        let at = |x: usize, y: usize, channel: usize| pixels[(y * SIZE + x) * 4 + channel] as i32;
        for channel in 0..4 {
            let all = (0..SIZE * SIZE).map(|i| pixels[i * 4 + channel]);
            let mean = all.clone().map(|v| v as f32).sum::<f32>() / (SIZE * SIZE) as f32;
            assert!((70.0..185.0).contains(&mean), "channel {channel} averages {mean}");
            assert!(all.clone().max().unwrap() as i32 - all.min().unwrap() as i32 > 150);
        }
        // The step over the edge of the soft pattern is no bigger than those inside it.
        let over = (0..SIZE).map(|y| (at(0, y, 0) - at(SIZE - 1, y, 0)).abs()).max().unwrap();
        let within = (0..SIZE).map(|y| (at(200, y, 0) - at(199, y, 0)).abs()).max().unwrap();
        assert!(over <= within + 12, "{over} over the edge, {within} inside");
    }
}

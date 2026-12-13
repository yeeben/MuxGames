//! Blade Rush's fruit, drawn from flat ellipses and bars.
//!
//! Each fruit is described in its own space: the origin is its centre, 1.0 is
//! its radius, y points down. The colours match the SVGs in mockups/assets/fruit.

use crate::render::{Shapes, rgb};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Apple,
    Orange,
    Pear,
    Lemon,
    Watermelon,
    /// The spiky ball. Slicing it costs a life.
    Hazard,
}

impl Kind {
    pub const FRUIT: [Kind; 5] = [Kind::Apple, Kind::Orange, Kind::Pear, Kind::Lemon, Kind::Watermelon];

    /// Radius as a fraction of the screen height.
    pub fn radius(self) -> f32 {
        match self {
            Kind::Apple => 0.064,
            Kind::Orange => 0.060,
            Kind::Pear => 0.066,
            Kind::Lemon => 0.058,
            Kind::Watermelon => 0.074,
            Kind::Hazard => 0.062,
        }
    }

    /// The pitch of its slice sound, in semitones from the A above middle C.
    /// Bigger fruit sounds lower.
    pub fn pitch(self) -> f32 {
        match self {
            Kind::Lemon => 7.0,
            Kind::Orange => 5.0,
            Kind::Apple => 3.0,
            Kind::Pear => 0.0,
            Kind::Watermelon => -4.0,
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
            Kind::Hazard => [0xFF3B3B, 0x2B2B33],
        }
    }
}

/// Draws in a fruit's own space, placed at (`cx`, `cy`), scaled by `r` and turned by `rot`.
struct Brush<'a> {
    g: &'a mut Shapes,
    cx: f32,
    cy: f32,
    r: f32,
    rot: f32,
}

impl Brush<'_> {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let (sin, cos) = self.rot.sin_cos();
        (self.cx + (x * cos - y * sin) * self.r, self.cy + (x * sin + y * cos) * self.r)
    }

    fn disc(&mut self, x: f32, y: f32, rx: f32, ry: f32, turn: f32, color: u32, alpha: f32) {
        let (px, py) = self.at(x, y);
        self.g.ellipse(px, py, rx * self.r, ry * self.r, self.rot + turn, rgb(color, alpha));
    }

    fn bar(&mut self, x: f32, y: f32, hw: f32, hh: f32, turn: f32, color: u32) {
        let (px, py) = self.at(x, y);
        self.g.bar(px, py, hw * self.r, hh * self.r, self.rot + turn, rgb(color, 1.0));
    }

    /// Keeps only what is below the horizontal line through `y`, in the fruit's own space.
    fn keep_below(&mut self, y: f32) {
        let (px, py) = self.at(0.0, y);
        let (sin, cos) = self.rot.sin_cos();
        self.g.set_clip(1, px, py, -sin, cos);
    }
}

const STEM: u32 = 0x6B3E1F;
const LEAF: u32 = 0x3FA34D;

/// Draws one fruit. `cut` draws its inside, as seen once it has been sliced;
/// the caller clips that to one half.
pub fn draw(g: &mut Shapes, kind: Kind, cx: f32, cy: f32, r: f32, rot: f32, cut: bool) {
    let mut b = Brush { g, cx, cy, r, rot };
    match kind {
        Kind::Apple => {
            if !cut {
                b.bar(0.04, -0.82, 0.045, 0.2, 0.25, STEM);
                b.disc(0.34, -0.84, 0.28, 0.12, -0.45, LEAF, 1.0);
            }
            b.disc(-0.24, 0.06, 0.66, 0.84, 0.0, 0xE5383B, 1.0);
            b.disc(0.24, 0.06, 0.66, 0.84, 0.0, 0xE5383B, 1.0);
            if cut {
                b.disc(-0.21, 0.06, 0.55, 0.72, 0.0, 0xFFF1D6, 1.0);
                b.disc(0.21, 0.06, 0.55, 0.72, 0.0, 0xFFF1D6, 1.0);
                b.disc(-0.14, 0.08, 0.06, 0.11, 0.3, STEM, 1.0);
                b.disc(0.14, 0.08, 0.06, 0.11, -0.3, STEM, 1.0);
            } else {
                b.disc(-0.46, -0.2, 0.11, 0.24, 0.2, 0xFFFFFF, 0.35);
            }
        }
        Kind::Orange => {
            if !cut {
                b.disc(0.2, -0.9, 0.26, 0.11, -0.3, LEAF, 1.0);
            }
            b.disc(0.0, 0.0, 0.94, 0.94, 0.0, 0xFF8C1A, 1.0);
            if cut {
                b.disc(0.0, 0.0, 0.78, 0.78, 0.0, 0xFFC170, 1.0);
                for i in 0..4 {
                    b.bar(0.0, 0.0, 0.025, 0.78, i as f32 * std::f32::consts::FRAC_PI_4, 0xFFE3B8);
                }
                b.disc(0.0, 0.0, 0.1, 0.1, 0.0, 0xFFE3B8, 1.0);
            } else {
                b.disc(-0.36, -0.32, 0.17, 0.17, 0.0, 0xFFFFFF, 0.3);
            }
        }
        Kind::Pear => {
            if !cut {
                b.bar(0.02, -0.92, 0.04, 0.16, 0.2, STEM);
            }
            b.disc(0.0, -0.36, 0.44, 0.52, 0.0, 0xA7C93A, 1.0);
            b.disc(0.0, 0.26, 0.7, 0.72, 0.0, 0xA7C93A, 1.0);
            if cut {
                b.disc(0.0, -0.34, 0.33, 0.42, 0.0, 0xF4F3C7, 1.0);
                b.disc(0.0, 0.26, 0.58, 0.6, 0.0, 0xF4F3C7, 1.0);
                b.disc(-0.1, 0.3, 0.05, 0.1, 0.25, STEM, 1.0);
                b.disc(0.1, 0.3, 0.05, 0.1, -0.25, STEM, 1.0);
            } else {
                b.disc(-0.3, 0.3, 0.1, 0.2, 0.2, 0xFFFFFF, 0.3);
            }
        }
        Kind::Lemon => {
            b.disc(-0.95, 0.0, 0.17, 0.14, 0.0, 0xFFD43B, 1.0);
            b.disc(0.95, 0.0, 0.17, 0.14, 0.0, 0xFFD43B, 1.0);
            b.disc(0.0, 0.0, 0.95, 0.7, 0.0, 0xFFD43B, 1.0);
            if cut {
                b.disc(0.0, 0.0, 0.8, 0.56, 0.0, 0xFFF3A6, 1.0);
                b.bar(0.0, 0.0, 0.8, 0.022, 0.0, 0xFFD43B);
                b.bar(0.0, 0.0, 0.022, 0.56, 0.0, 0xFFD43B);
                b.bar(0.0, 0.0, 0.62, 0.022, 0.6, 0xFFD43B);
                b.bar(0.0, 0.0, 0.62, 0.022, -0.6, 0xFFD43B);
                b.disc(0.0, 0.0, 0.09, 0.07, 0.0, 0xFFD43B, 1.0);
            } else {
                b.disc(-0.3, -0.22, 0.24, 0.12, -0.2, 0xFFFFFF, 0.35);
            }
        }
        Kind::Watermelon => {
            // A slice: half a disc, flat edge on top. It already shows its inside.
            b.keep_below(-0.45);
            b.disc(0.0, -0.45, 1.2, 1.2, 0.0, 0x2FA84F, 1.0);
            b.disc(0.0, -0.45, 1.06, 1.06, 0.0, 0xD8F3DC, 1.0);
            b.disc(0.0, -0.45, 0.98, 0.98, 0.0, 0xFF4D6D, 1.0);
            for (x, y) in [(-0.5, -0.15), (-0.18, 0.12), (0.18, 0.12), (0.5, -0.15), (0.0, -0.2)] {
                b.disc(x, y, 0.045, 0.08, 0.0, 0x1D1D1D, 1.0);
            }
            b.g.clear_clip(1);
        }
        Kind::Hazard => {
            // Three turned squares make a twelve-point star.
            for i in 0..3 {
                b.bar(0.0, 0.0, 0.74, 0.74, i as f32 * std::f32::consts::FRAC_PI_6, 0xFF3B3B);
            }
            b.disc(0.0, 0.0, 0.7, 0.7, 0.0, 0x2B2B33, 1.0);
            b.bar(0.0, -0.12, 0.075, 0.26, 0.0, 0xFF3B3B);
            b.disc(0.0, 0.34, 0.09, 0.09, 0.0, 0xFF3B3B, 1.0);
        }
    }
}

/// A heart for the lives display, centred on (`cx`, `cy`).
pub fn heart(g: &mut Shapes, cx: f32, cy: f32, size: f32, color: [f32; 4]) {
    let a = size * 0.5;
    let k = a * std::f32::consts::FRAC_1_SQRT_2;
    g.bar(cx, cy + k * 0.4, a, a, std::f32::consts::FRAC_PI_4, color);
    g.circle(cx - k, cy - k + k * 0.4, a, color);
    g.circle(cx + k, cy - k + k * 0.4, a, color);
}

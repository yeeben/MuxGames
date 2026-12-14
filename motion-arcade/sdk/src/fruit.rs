//! Blade Rush's fruit, drawn from flat ellipses and bars.
//!
//! Each fruit is described in its own space: the origin is its centre, 1.0 is
//! its radius, y points down. The colours of the first five match the SVGs in
//! mockups/assets/fruit; the rest were drawn here.

use crate::{Shapes, rgb};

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
        Kind::Banana => {
            // Discs along a curve, thinner towards the tips, bending upwards.
            let n = 9;
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32;
                let a = (0.2 + 0.6 * t) * std::f32::consts::PI;
                let (x, y) = (-a.cos() * 1.05, a.sin() * 0.62 - 0.32);
                let thick = 0.3 * (1.0 - (2.0 * t - 1.0).powi(2) * 0.55);
                let turn = a - std::f32::consts::FRAC_PI_2;
                if cut {
                    b.disc(x, y, thick * 1.15, thick, turn, 0xFFD84A, 1.0);
                    b.disc(x, y, thick * 0.9, thick * 0.75, turn, 0xFFF6C8, 1.0);
                } else {
                    b.disc(x, y, thick * 1.15, thick, turn, 0xFFD84A, 1.0);
                }
            }
            if !cut {
                // A ridge of light along the back, and dark tips.
                for i in 1..8 {
                    let a = (0.2 + 0.6 * i as f32 / 8.0) * std::f32::consts::PI;
                    b.disc(-a.cos() * 1.05, a.sin() * 0.62 - 0.44, 0.1, 0.05, a - std::f32::consts::FRAC_PI_2, 0xFFF1A8, 0.8);
                }
                let a0 = 0.2 * std::f32::consts::PI;
                b.bar(-a0.cos() * 1.12, a0.sin() * 0.62 - 0.36, 0.06, 0.12, 0.9, STEM);
                b.disc(a0.cos() * 1.07, a0.sin() * 0.62 - 0.32, 0.07, 0.07, 0.0, 0x4A3423, 1.0);
            } else {
                for i in 0..4 {
                    let a = (0.35 + 0.1 * i as f32) * std::f32::consts::PI;
                    b.disc(-a.cos() * 1.05, a.sin() * 0.62 - 0.32, 0.035, 0.035, 0.0, 0x8A6A2F, 1.0);
                }
            }
        }
        Kind::Strawberry => {
            let (skin, inside) = (0xE5233F, 0xFF8A99);
            b.disc(0.0, 0.0, 0.86, 0.7, 0.0, skin, 1.0);
            b.disc(0.0, 0.32, 0.62, 0.62, 0.0, skin, 1.0);
            b.disc(0.0, 0.62, 0.34, 0.34, 0.0, skin, 1.0);
            if cut {
                b.disc(0.0, 0.05, 0.7, 0.56, 0.0, inside, 1.0);
                b.disc(0.0, 0.34, 0.48, 0.5, 0.0, inside, 1.0);
                b.disc(0.0, 0.2, 0.22, 0.42, 0.0, 0xFFE3E8, 1.0);
            } else {
                for (x, y) in [(-0.45, -0.05), (0.0, -0.15), (0.45, -0.05), (-0.25, 0.3), (0.25, 0.3), (0.0, 0.62), (-0.55, 0.25), (0.55, 0.25)] {
                    b.disc(x, y, 0.045, 0.07, 0.0, 0xFFE27A, 1.0);
                }
                for i in 0..5 {
                    let turn = -1.2 + i as f32 * 0.6;
                    let (sin, cos) = (turn - std::f32::consts::FRAC_PI_2).sin_cos();
                    b.disc(cos * 0.32, -0.62 + sin * 0.16, 0.3, 0.1, turn, LEAF, 1.0);
                }
                b.bar(0.0, -0.82, 0.04, 0.14, 0.0, 0x2E7D32);
                b.disc(-0.32, -0.22, 0.1, 0.18, 0.4, 0xFFFFFF, 0.3);
            }
        }
        Kind::Peach => {
            if !cut {
                b.bar(0.02, -0.92, 0.04, 0.12, 0.2, STEM);
                b.disc(0.3, -0.88, 0.26, 0.1, -0.4, LEAF, 1.0);
            }
            b.disc(0.0, 0.0, 0.93, 0.9, 0.0, 0xFFA07A, 1.0);
            if cut {
                b.disc(0.0, 0.0, 0.78, 0.76, 0.0, 0xFFC873, 1.0);
                b.disc(0.0, 0.02, 0.3, 0.38, 0.0, 0x8B4A2B, 1.0);
                b.disc(-0.06, -0.06, 0.08, 0.14, 0.3, 0xA8623C, 1.0);
            } else {
                b.disc(0.3, 0.15, 0.55, 0.6, 0.0, 0xFF7F6A, 0.8);
                b.bar(0.08, -0.1, 0.03, 0.72, 0.15, 0xF08A68);
                b.disc(-0.4, -0.3, 0.14, 0.2, 0.3, 0xFFFFFF, 0.3);
            }
        }
        Kind::Kiwi => {
            b.disc(0.0, 0.0, 0.96, 0.82, 0.0, 0x8B6B3D, 1.0);
            if cut {
                b.disc(0.0, 0.0, 0.86, 0.72, 0.0, 0x8DC63F, 1.0);
                b.disc(0.0, 0.0, 0.38, 0.3, 0.0, 0xD9EFA8, 1.0);
                for i in 0..12 {
                    let a = i as f32 / 12.0 * std::f32::consts::TAU;
                    b.disc(a.cos() * 0.52, a.sin() * 0.43, 0.05, 0.03, a, 0x1D1D1D, 1.0);
                }
            } else {
                for (x, y) in [(-0.5, -0.3), (-0.1, -0.45), (0.35, -0.3), (-0.6, 0.15), (0.0, 0.1), (0.55, 0.15), (-0.25, 0.45), (0.3, 0.45)] {
                    b.disc(x, y, 0.07, 0.04, 0.6, 0xA88654, 1.0);
                }
                b.disc(-0.4, -0.3, 0.2, 0.1, -0.3, 0xFFFFFF, 0.15);
            }
        }
        Kind::Plum => {
            if !cut {
                b.bar(0.06, -0.94, 0.035, 0.14, 0.3, STEM);
            }
            b.disc(0.0, 0.0, 0.88, 0.94, 0.0, 0x6A1F7A, 1.0);
            if cut {
                b.disc(0.0, 0.0, 0.74, 0.8, 0.0, 0xE8D44D, 1.0);
                b.disc(0.0, 0.0, 0.26, 0.36, 0.0, 0xB8742A, 1.0);
            } else {
                b.disc(0.2, 0.05, 0.6, 0.8, 0.0, 0x8E3B9E, 0.8);
                b.bar(-0.08, 0.0, 0.025, 0.7, -0.12, 0x4E1259);
                b.disc(-0.38, -0.32, 0.13, 0.22, 0.3, 0xFFFFFF, 0.35);
            }
        }
        Kind::Pineapple => {
            if !cut {
                // The crown: long leaves fanning up.
                for i in 0..5 {
                    let turn = -0.6 + i as f32 * 0.3;
                    let (sin, cos) = (turn - std::f32::consts::FRAC_PI_2).sin_cos();
                    let long = if i == 2 { 0.42 } else { 0.32 };
                    b.disc(cos * long * 0.9, -0.72 + sin * long, 0.1, long, turn, if i % 2 == 0 { 0x2E8B3E } else { LEAF }, 1.0);
                }
            }
            b.disc(0.0, 0.12, 0.7, 0.86, 0.0, 0xE8A21F, 1.0);
            if cut {
                b.disc(0.0, 0.12, 0.6, 0.76, 0.0, 0xFFF2A8, 1.0);
                b.disc(0.0, 0.12, 0.2, 0.26, 0.0, 0xF8D86A, 1.0);
                for i in 0..8 {
                    b.bar(0.0, 0.12, 0.012, 0.6, i as f32 * std::f32::consts::FRAC_PI_4 / 2.0, 0xF8E08A);
                }
            } else {
                // Rows of diamond-shaped eyes, each row offset from the last.
                for row in 0..6 {
                    let y = -0.5 + row as f32 * 0.25;
                    let half = 0.7 * (1.0 - ((y - 0.12) / 0.86).powi(2)).max(0.0).sqrt() - 0.12;
                    let offset = if row % 2 == 0 { 0.0 } else { 0.14 };
                    let mut x: f32 = -0.56 + offset;
                    while x <= 0.56 {
                        if x.abs() <= half {
                            b.bar(x, y, 0.07, 0.07, std::f32::consts::FRAC_PI_4, 0xB86F12);
                            b.disc(x, y, 0.03, 0.03, 0.0, 0xFFD45C, 1.0);
                        }
                        x += 0.28;
                    }
                }
                b.disc(-0.32, -0.15, 0.1, 0.24, 0.2, 0xFFFFFF, 0.25);
            }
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

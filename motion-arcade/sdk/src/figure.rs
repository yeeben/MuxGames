//! A jointed figure that can strike any pose in `poses`: a marble statue, or
//! a glossy toy. Its parts are solid shapes described in `figure.wgsl`, which
//! the host turns into pictures once (see `art`) and lights as they are
//! drawn, so they can be put together in any pose and moved from one to
//! another.
//!
//! ```ignore
//! let limbs = poses::between(&before.limbs(), &pose.limbs(), k);
//! Figure::new(Cast::Marble, x, y, size, limbs).draw(g);
//! ```

use crate::art::{Art, Cell};
use crate::poses::Limbs;
use crate::{Shapes, rgb};

const PARTS: [Cell; 8] = [
    Cell::model(0, 0, 320, 320),
    Cell::model(0, 336, 384, 480),
    Cell::model(400, 336, 320, 128),
    Cell::model(400, 480, 320, 144),
    Cell::model(400, 640, 320, 160),
    Cell::model(736, 336, 320, 160),
    Cell::model(336, 0, 320, 320),
    Cell::model(672, 0, 320, 320),
];
static MARBLE: Art = Art::new("marble figure", concat!("const MARBLE = true;\n", include_str!("figure.wgsl")), (1056, 816), PARTS.split_at(7).0);
static VINYL: Art = Art::new("vinyl figure", concat!("const MARBLE = false;\n", include_str!("figure.wgsl")), (1056, 816), &PARTS);

const HEAD: usize = 0;
const TORSO: usize = 1;
const UPPER_ARM: usize = 2;
const FOREARM: usize = 3;
const THIGH: usize = 4;
const SHIN: usize = 5;
const HAIR: usize = 6;
const SHADED: usize = 7;

/// Sizes below are from the neck, which is 1 above the hips: across, up.
const SHOULDER: (f32, f32) = (0.36, -0.04);
const HIP: (f32, f32) = (0.17, -1.0);
const HEAD_AT: f32 = 0.45;
/// The head is this much larger than its part is made.
const BIG_HEAD: f32 = 1.12;
const UPPER_ARM_LONG: f32 = 0.6;
const THIGH_LONG: f32 = 0.56;
/// From the knee to the sole of the shoe.
const SHIN_LONG: f32 = 0.625;

/// How far the soles are below the neck of a figure of size 1 that stands
/// with its legs straight.
pub const TALL: f32 = -HIP.1 + THIGH_LONG + SHIN_LONG;

/// What a figure is made of.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cast {
    /// White marble, with a gilded wreath.
    Marble,
    /// Shiny vinyl in one colour with hair in another, and headphones.
    Vinyl { coat: u32, hair: u32, shades: bool },
}

/// A figure in a pose.
#[derive(Clone, Copy, Debug)]
pub struct Figure {
    pub cast: Cast,
    /// Where its neck is, and how far that is above its hips, in pixels.
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub limbs: Limbs,
    /// The colour of the light on it, and how brightly its edges catch it.
    pub light: [f32; 4],
    pub alpha: f32,
}

impl Figure {
    pub fn new(cast: Cast, x: f32, y: f32, size: f32, limbs: Limbs) -> Self {
        Self { cast, x, y, size, limbs, light: [1.0, 1.0, 1.0, 0.25], alpha: 1.0 }
    }

    /// One standing with the lower of its feet at (`x`, `floor`).
    pub fn standing(cast: Cast, x: f32, floor: f32, size: f32, limbs: Limbs) -> Self {
        Self::new(cast, x, floor - lowest(&limbs) * size, size, limbs)
    }

    pub fn draw(&self, g: &mut Shapes) {
        self.draw_in(g, None);
    }

    /// The same figure as a polished floor shows it: upside down, as far
    /// below `floor` as it is above it.
    pub fn draw_reflection(&self, g: &mut Shapes, floor: f32) {
        self.draw_in(g, Some(floor));
    }

    fn draw_in(&self, g: &mut Shapes, mirror: Option<f32>) {
        let (sheet, hair) = match self.cast {
            Cast::Marble => (&MARBLE, HAIR),
            Cast::Vinyl { shades, .. } => (&VINYL, if shades { SHADED } else { HAIR }),
        };
        let (coat, locks) = match self.cast {
            Cast::Marble => ([1.0, 1.0, 1.0, self.alpha], [1.0, 1.0, 1.0, self.alpha]),
            Cast::Vinyl { coat, hair, .. } => (rgb(coat, self.alpha), rgb(hair, self.alpha)),
        };
        let mut part = |cell: usize, from: (f32, f32), way: f32, along: f32, flipped: bool, tint: [f32; 4], light: [f32; 4]| {
            let half = PARTS[cell];
            // A texel is as large in every part but the head.
            let texel = self.size / 640.0 * if [HEAD, HAIR, SHADED].contains(&cell) { BIG_HEAD } else { 1.0 };
            let (hw, hh) = (half.w as f32 * texel, half.h as f32 * texel);
            let turn = way.to_radians();
            let x = self.x + (from.0 + turn.cos() * along) * self.size;
            let y = self.y - (from.1 + turn.sin() * along) * self.size;
            let (y, turn, flipped) = match mirror {
                Some(floor) => (2.0 * floor - y, -turn, !flipped),
                None => (y, turn, flipped),
            };
            // Upside down is left to right, half a turn round.
            let (hw, rot) = if flipped { (-hw, std::f32::consts::PI - turn) } else { (hw, -turn) };
            g.sprite_in(sheet, cell, x, y, hw, hh, rot, tint, light);
        };
        let limb = |side: usize| if side == 0 { -1.0 } else { 1.0 };
        // The foot that is off the ground goes in front of the other leg.
        let lifts = [0, 1].map(|side| foot(&self.limbs, side));
        let order = if lifts[0] > lifts[1] { [1, 0] } else { [0, 1] };
        part(TORSO, (0.0, -0.55), 0.0, 0.0, false, coat, self.light);
        for side in order {
            let (thigh, shin) = (self.limbs[4 + 2 * side], self.limbs[5 + 2 * side]);
            let hip = (HIP.0 * limb(side), HIP.1);
            let knee = toward(hip, thigh, THIGH_LONG);
            part(THIGH, hip, thigh, 0.25, side == 0, coat, self.light);
            part(SHIN, knee, shin, 0.3, side == 0, coat, self.light);
        }
        part(HEAD, (0.0, HEAD_AT), 0.0, 0.0, false, coat, self.light);
        part(hair, (0.0, HEAD_AT), 0.0, 0.0, false, locks, self.light);
        // Each arm, over the shade it throws on what is behind it.
        for side in [0, 1] {
            let (upper, fore) = (self.limbs[2 * side], self.limbs[1 + 2 * side]);
            let shade = [0.0, 0.0, 0.0, 0.2 * self.alpha];
            for (off, tint, light) in [((0.03, -0.05), shade, [0.0; 4]), ((0.0, 0.0), coat, self.light)] {
                let shoulder = (SHOULDER.0 * limb(side) + off.0, SHOULDER.1 + off.1);
                let elbow = toward(shoulder, upper, UPPER_ARM_LONG);
                part(UPPER_ARM, shoulder, upper, 0.3, side == 0, tint, light);
                part(FOREARM, elbow, fore, 0.35, side == 0, tint, light);
            }
        }
    }
}

/// The point `far` from another in a direction in degrees, with y going up.
fn toward(from: (f32, f32), way: f32, far: f32) -> (f32, f32) {
    let a = way.to_radians();
    (from.0 + a.cos() * far, from.1 + a.sin() * far)
}

/// How high a foot is, from the neck, for a figure of size 1.
fn foot(limbs: &Limbs, side: usize) -> f32 {
    let knee = toward(HIP, limbs[4 + 2 * side], THIGH_LONG);
    toward(knee, limbs[5 + 2 * side], SHIN_LONG).1
}

/// How far the lower foot is below the neck, for a figure of size 1.
fn lowest(limbs: &Limbs) -> f32 {
    -foot(limbs, 0).min(foot(limbs, 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::poses::{AT_REST, POSES, named};

    #[test]
    fn a_figure_stands_on_its_lower_foot() {
        assert!((lowest(&AT_REST) - TALL).abs() < 0.01);
        // On one leg it is no shorter, and with its feet wide apart it is.
        assert!((lowest(&named("TREE").limbs()) - TALL).abs() < 0.01);
        assert!(lowest(&named("STAR").limbs()) < TALL - 0.1);
        let star = Figure::standing(Cast::Marble, 100.0, 500.0, 50.0, named("STAR").limbs());
        assert!(star.y > 500.0 - TALL * 50.0);
    }

    #[test]
    fn every_pose_is_drawn_from_one_sheet() {
        for cast in [Cast::Marble, Cast::Vinyl { coat: 0xFFC21E, hair: 0xE8342E, shades: true }] {
            let mut g = Shapes::new(1440.0, 900.0);
            for pose in &POSES {
                let figure = Figure::standing(cast, 700.0, 700.0, 100.0, pose.limbs());
                figure.draw(&mut g);
                figure.draw_reflection(&mut g, 700.0);
            }
            assert_eq!(g.sheets().0.len(), 1);
            assert!(g.bytes().chunks(4).all(|number| f32::from_ne_bytes(number.try_into().unwrap()).is_finite()));
        }
    }
}

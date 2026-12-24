//! Pictures made by a program. The project ships no image files; instead, a
//! sheet of pictures is a shader that describes solid shapes, which the host
//! turns into a texture once, the first time something draws from it. From
//! then on a picture costs one rectangle to draw, however rich it is.
//!
//! A sheet is a `static Art`, with the text of a WGSL shader that is put
//! after `prelude.wgsl` (shapes, noise and light to build with) and has:
//!
//! ```wgsl
//! // The distance from `p` to the nearest surface of picture `cell`, and a
//! // number of your own saying what that surface is made of.
//! fn map(cell: i32, p: vec3f) -> vec2f
//! // What the surface is like at `p`, where it faces `n`.
//! fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint
//! // For a `Cell::picture`: the finished colour at `at`.
//! fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f
//! ```
//!
//! In a cell, x runs right and y runs up from -1 to 1 across its shorter
//! side, and z comes out of the screen. A `Cell::model` is lit each time it
//! is drawn, from the upper left, however it is turned: right for things
//! that spin. A `Cell::picture` does its own lighting: right for scenery.
//!
//! A sheet made with `Art::scene` can look at its shapes through a camera,
//! with lamps, shadows and reflections: see `scenery.wgsl`.

/// Where one picture lies in its sheet, in texels.
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    /// Lit when it is drawn, not when the sheet is made.
    pub model: bool,
}

impl Cell {
    pub const fn model(x: u32, y: u32, w: u32, h: u32) -> Self {
        Self { x, y, w, h, model: true }
    }

    pub const fn picture(x: u32, y: u32, w: u32, h: u32) -> Self {
        Self { x, y, w, h, model: false }
    }
}

/// A sheet of pictures.
#[derive(Debug)]
pub struct Art {
    pub name: &'static str,
    /// Shader text that goes between the prelude and the sheet's own.
    pub kit: &'static str,
    pub wgsl: &'static str,
    /// The size of the sheet, in texels.
    pub size: (u32, u32),
    pub cells: &'static [Cell],
    /// Tells one sheet from another, wherever the shader text is in memory:
    /// every game's library holds its own copy of the sheets in this SDK.
    pub key: u64,
}

impl Art {
    pub const fn new(name: &'static str, wgsl: &'static str, size: (u32, u32), cells: &'static [Cell]) -> Self {
        Self::with(name, "", wgsl, size, cells)
    }

    /// A sheet whose shader can also use what is in `scenery.wgsl`.
    pub const fn scene(name: &'static str, wgsl: &'static str, size: (u32, u32), cells: &'static [Cell]) -> Self {
        Self::with(name, SCENERY, wgsl, size, cells)
    }

    /// Whether each picture lies on the sheet and clear of the others. They
    /// are best kept a few texels apart: drawn small, a picture takes in a
    /// little of what is just outside it.
    const fn fits(size: (u32, u32), cells: &[Cell]) -> bool {
        let mut i = 0;
        while i < cells.len() {
            let a = cells[i];
            if a.x + a.w > size.0 || a.y + a.h > size.1 {
                return false;
            }
            let mut k = 0;
            while k < i {
                let b = cells[k];
                if a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h {
                    return false;
                }
                k += 1;
            }
            i += 1;
        }
        true
    }

    const fn with(name: &'static str, kit: &'static str, wgsl: &'static str, size: (u32, u32), cells: &'static [Cell]) -> Self {
        assert!(Self::fits(size, cells), "two pictures overlap, or one is off the sheet");
        // FNV-1a over the shader's text.
        let (bytes, mut hash, mut i) = (wgsl.as_bytes(), 0xcbf29ce484222325u64, 0);
        while i < bytes.len() {
            hash = (hash ^ bytes[i] as u64).wrapping_mul(0x100000001b3);
            i += 1;
        }
        Self { name, kit, wgsl, size, cells, key: hash ^ (size.0 as u64) << 32 ^ size.1 as u64 ^ (cells.len() as u64) << 16 }
    }
}

/// What the host puts before every sheet's shader.
pub const PRELUDE: &str = include_str!("prelude.wgsl");
const SCENERY: &str = include_str!("scenery.wgsl");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_must_lie_on_the_sheet_and_clear_of_each_other() {
        let fits = |cells: &[Cell]| Art::fits((100, 50), cells);
        assert!(fits(&[Cell::picture(0, 0, 50, 50), Cell::model(50, 0, 50, 50)]));
        assert!(!fits(&[Cell::picture(0, 0, 50, 50), Cell::model(49, 40, 10, 10)]));
        assert!(!fits(&[Cell::picture(0, 0, 50, 51)]));
    }
}

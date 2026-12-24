//! The draw list a game fills each frame. Everything in it is a rectangle of
//! some kind: a flat one, an ellipse, a round-cornered box, a lit ball or rod,
//! a letter, a stretch of textured ground, or a picture from a sheet (see
//! `art`). Any of them can be cut by up to two straight lines. The host's
//! shader (`src/shapes.wgsl` in the app) works out the shading.

use crate::art::Art;
use crate::lettering::{self, Face};

/// One corner of a triangle, as the host's GPU renderer reads it: 28 floats.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vertex {
    pos: [f32; 2],
    /// Where in the shape this is. What it means depends on `kind`. The third
    /// number divides the first two, for ground seen in perspective.
    uv: [f32; 3],
    color: [f32; 4],
    /// A second colour, for the kinds that use one.
    other: [f32; 4],
    /// Two clip lines, each (nx, ny, d): a pixel p is kept where n.p + d >= 0.
    clip_a: [f32; 3],
    clip_b: [f32; 3],
    kind: f32,
    /// The kind's own numbers.
    a: [f32; 4],
    b: [f32; 4],
}

/// The kinds of shape, as `src/shapes.wgsl` in the app numbers them.
mod kind {
    pub const FLAT: f32 = 0.0;
    pub const BOX: f32 = 1.0;
    pub const GLOW: f32 = 2.0;
    pub const BALL: f32 = 3.0;
    pub const ROD: f32 = 4.0;
    pub const ARC: f32 = 5.0;
    pub const LETTER: f32 = 6.0;
    pub const GRAIN: f32 = 7.0;
    pub const SPRITE: f32 = 8.0;
    pub const FADE: f32 = 9.0;
}

const NO_CLIP: [f32; 3] = [0.0, 0.0, 1.0e6];
const CLEAR: [f32; 4] = [0.0; 4];
/// Four corners, in the order every list of corners here uses: top left, top
/// right, bottom left, bottom right.
const UNIT: [(f32, f32); 4] = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];

/// An sRGB hex colour as linear RGBA.
pub fn rgb(hex: u32, alpha: f32) -> [f32; 4] {
    let channel = |shift: u32| {
        let c = ((hex >> shift) & 0xff) as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    [channel(16), channel(8), channel(0), alpha]
}

/// A colour part of the way from `a` (0) to `b` (1).
pub fn mix(a: [f32; 4], b: [f32; 4], k: f32) -> [f32; 4] {
    let k = k.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// A colour made lighter (`k` over 1) or darker, keeping how solid it is.
pub fn shade(c: [f32; 4], k: f32) -> [f32; 4] {
    [(c[0] * k).min(1.0), (c[1] * k).min(1.0), (c[2] * k).min(1.0), c[3]]
}

/// How rough a surface looks: how strongly each of four patterns moves its
/// colour from the first towards the second. At all zeros it is an even
/// mixture of the two.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grain {
    /// Large soft patches, like cloud.
    pub soft: f32,
    /// A fine grit.
    pub fine: f32,
    /// Long streaks down the surface, like planks or brushed metal.
    pub streak: f32,
    /// Rounded lumps with dark gaps, like pebbles.
    pub pebble: f32,
}

/// Collects one frame's shapes. Coordinates are screen pixels, origin top-left.
pub struct Shapes {
    verts: Vec<Vertex>,
    pub w: f32,
    pub h: f32,
    clip_a: [f32; 3],
    clip_b: [f32; 3],
    /// Where each piece of the camera picture starts in `verts`. Each is six
    /// vertices, which the host draws from the camera picture, not as a shape.
    patches: Vec<usize>,
    /// The sheets of pictures drawn from, and where in `verts` each stretch
    /// that uses one starts.
    sheets: Vec<&'static Art>,
    turns: Vec<(usize, usize)>,
    /// Letters that are not ASCII's: where the six vertices of each start.
    /// Which cell of the letters' texture it is in, only the host knows.
    others: Vec<(usize, Face, char)>,
}

impl Shapes {
    pub fn new(w: f32, h: f32) -> Self {
        Self { verts: Vec::with_capacity(8192), w, h, clip_a: NO_CLIP, clip_b: NO_CLIP, patches: Vec::new(), sheets: Vec::new(), turns: Vec::new(), others: Vec::new() }
    }

    /// For the host: how many vertices have been drawn.
    pub fn len(&self) -> usize {
        self.verts.len()
    }

    /// For the host: the vertices as bytes for the GPU.
    pub fn bytes(&self) -> &[u8] {
        // Safe to view as bytes: `Vertex` is 28 `f32`s with no padding.
        unsafe { std::slice::from_raw_parts(self.verts.as_ptr().cast::<u8>(), std::mem::size_of_val(self.verts.as_slice())) }
    }

    /// For the host: adds another list's shapes after this one's, stopping
    /// at `most` vertices in all.
    pub fn append(&mut self, other: &Shapes, most: usize) {
        let (start, room) = (self.verts.len(), most.saturating_sub(self.verts.len()));
        // Whole rectangles only, of six vertices each.
        let taken = other.verts.len().min(room) / 6 * 6;
        self.verts.extend_from_slice(&other.verts[..taken]);
        self.patches.extend(other.patches.iter().filter(|&&at| at + 6 <= taken).map(|&at| start + at));
        self.others.extend(other.others.iter().filter(|other| other.0 + 6 <= taken).map(|&(at, face, letter)| (start + at, face, letter)));
        let first = self.sheets.len();
        self.sheets.extend(&other.sheets);
        self.turns.extend(other.turns.iter().filter(|turn| turn.0 < taken).map(|turn| (start + turn.0, first + turn.1)));
    }

    /// For the host: the sheets of pictures in use, and each place in the
    /// vertices from which another one (an index into them) is.
    pub fn sheets(&self) -> (&[&'static Art], &[(usize, usize)]) {
        (&self.sheets, &self.turns)
    }

    /// A round piece of the camera picture, drawn somewhere else: a player's
    /// face beside their score, say. `from` is the piece as it lies on the
    /// full-screen camera picture: its centre and radius in screen pixels.
    /// It is drawn centred on (`cx`, `cy`) with radius `r`, mirrored as the
    /// camera picture is. Nothing is drawn when there is no camera picture,
    /// so draw something under it for then.
    pub fn camera_disc(&mut self, from: (f32, f32, f32), cx: f32, cy: f32, r: f32) {
        self.camera_piece((from.0, from.1, from.2, from.2), cx, cy, r, r, r);
    }

    /// The whole camera picture, as it fills the screen, drawn small in a box
    /// with round corners of radius `r`: a mirror to see yourself in when the
    /// game covers the rest. `h` is best kept to the screen's own proportions.
    pub fn camera_box(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let from = (self.w / 2.0, self.h / 2.0, self.w / 2.0, self.h / 2.0);
        self.camera_piece(from, x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0, r);
    }

    fn camera_piece(&mut self, from: (f32, f32, f32, f32), cx: f32, cy: f32, hw: f32, hh: f32, r: f32) {
        self.patches.push(self.verts.len());
        let (fx, fy, fw, fh) = from;
        // Screen pixels for now; the host turns them into places in the
        // camera picture with `place_patches`.
        let uv = UNIT.map(|(dx, dy)| [fx + dx * fw, fy + dy * fh, 1.0]);
        let at = UNIT.map(|(dx, dy)| (cx + dx * hw, cy + dy * hh));
        let saved = (self.clip_a, self.clip_b);
        (self.clip_a, self.clip_b) = ([cx, cy, 0.0], NO_CLIP);
        self.quad_of(at, uv, [[1.0; 4]; 4], [CLEAR; 4], kind::FLAT, [hw, hh, r, 0.0], CLEAR);
        (self.clip_a, self.clip_b) = saved;
    }

    /// For the host: where each piece of camera picture starts, in vertices.
    pub fn patches(&self) -> &[usize] {
        &self.patches
    }

    /// For the host: tells every piece of camera picture where the camera
    /// picture lies on screen, which is the rectangle given to `camera_quad`.
    pub fn place_patches(&mut self, x: f32, y: f32, w: f32, h: f32) {
        for &at in &self.patches {
            for vertex in &mut self.verts[at..at + 6] {
                vertex.uv = [1.0 - (vertex.uv[0] - x) / w.max(1.0), (vertex.uv[1] - y) / h.max(1.0), 1.0];
            }
        }
    }

    /// For the host: asks `place` which cell of the letters' texture each
    /// letter that is not one of ASCII's is in, by its top left texel. One
    /// that has none is left out.
    pub fn place_others(&mut self, mut place: impl FnMut(Face, char) -> Option<(f32, f32)>) {
        use lettering::{CELL, COLUMNS, ROWS};
        for &(at, face, letter) in &self.others {
            // Cell 0 is the space, and empty.
            let (x, y) = place(face, letter).unwrap_or((0.0, 0.0));
            for vertex in &mut self.verts[at..at + 6] {
                vertex.uv[0] += x / (COLUMNS * CELL) as f32;
                vertex.uv[1] += y / (ROWS * CELL) as f32;
            }
        }
    }

    /// For the host: the rectangle the camera picture is drawn on, mirrored
    /// left to right, with its brightness as the colour.
    pub fn camera_quad(&mut self, x: f32, y: f32, w: f32, h: f32, brightness: f32) {
        let uv = [[1.0, 0.0, 1.0], [0.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]];
        let at = UNIT.map(|(dx, dy)| (x + w * (dx + 1.0) / 2.0, y + h * (dy + 1.0) / 2.0));
        self.quad_of(at, uv, [[brightness, brightness, brightness, 1.0]; 4], [CLEAR; 4], kind::FLAT, CLEAR, CLEAR);
    }

    /// One design unit in pixels. The mockups are drawn 900 px tall.
    pub fn unit(&self) -> f32 {
        self.h / 900.0
    }

    /// Keeps only what lies on the `(nx, ny)` side of the line through `(x, y)`.
    /// `slot` 0 and 1 are independent; both apply until cleared.
    pub fn set_clip(&mut self, slot: usize, x: f32, y: f32, nx: f32, ny: f32) {
        let line = [nx, ny, -(nx * x + ny * y)];
        if slot == 0 { self.clip_a = line } else { self.clip_b = line }
    }

    pub fn clear_clip(&mut self, slot: usize) {
        if slot == 0 { self.clip_a = NO_CLIP } else { self.clip_b = NO_CLIP }
    }

    /// Any four corners, as two triangles. Everything drawn comes through here.
    #[allow(clippy::too_many_arguments)]
    fn quad_of(&mut self, at: [(f32, f32); 4], uv: [[f32; 3]; 4], color: [[f32; 4]; 4], other: [[f32; 4]; 4], kind: f32, a: [f32; 4], b: [f32; 4]) {
        let (w, h, clip_a, clip_b) = (self.w, self.h, self.clip_a, self.clip_b);
        self.verts.extend([0, 1, 2, 2, 1, 3].map(|i| Vertex {
            pos: [at[i].0 / w * 2.0 - 1.0, 1.0 - at[i].1 / h * 2.0],
            uv: uv[i],
            color: color[i],
            other: other[i],
            clip_a,
            clip_b,
            kind,
            a,
            b,
        }));
    }

    /// A box centred on `(cx, cy)` with half-sizes `(hw, hh)`, turned by `rot`
    /// radians. `reach` is what `uv` is at its right and bottom edges.
    #[allow(clippy::too_many_arguments)]
    fn oriented(&mut self, cx: f32, cy: f32, hw: f32, hh: f32, rot: f32, reach: (f32, f32), color: [f32; 4], other: [f32; 4], kind: f32, a: [f32; 4], b: [f32; 4]) {
        let (sin, cos) = if rot == 0.0 { (0.0, 1.0) } else { rot.sin_cos() };
        let at = UNIT.map(|(dx, dy)| (cx + dx * hw * cos - dy * hh * sin, cy + dx * hw * sin + dy * hh * cos));
        self.quad_of(at, UNIT.map(|(dx, dy)| [dx * reach.0, dy * reach.1, 1.0]), [color; 4], [other; 4], kind, a, b);
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        self.oriented(x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0, 0.0, (0.0, 0.0), color, CLEAR, kind::FLAT, CLEAR, CLEAR);
    }

    /// A rectangle that runs from one colour at the top to another at the bottom.
    pub fn fade_rect(&mut self, x: f32, y: f32, w: f32, h: f32, top: [f32; 4], bottom: [f32; 4]) {
        self.quad([(x, y), (x + w, y), (x, y + h), (x + w, y + h)], [top, top, bottom, bottom]);
    }

    /// Any four corners, each with its own colour, which run into each other:
    /// top left, top right, bottom left, bottom right.
    pub fn quad(&mut self, at: [(f32, f32); 4], colors: [[f32; 4]; 4]) {
        self.quad_of(at, [[0.0, 0.0, 1.0]; 4], colors, [CLEAR; 4], kind::FLAT, CLEAR, CLEAR);
    }

    /// A rectangle given by its centre and half-sizes, turned by `rot` radians.
    pub fn bar(&mut self, cx: f32, cy: f32, hw: f32, hh: f32, rot: f32, color: [f32; 4]) {
        if rot == 0.0 {
            self.oriented(cx, cy, hw, hh, 0.0, (0.0, 0.0), color, CLEAR, kind::FLAT, CLEAR, CLEAR);
        } else {
            // Slanted edges are smoothed, over half a pixel each side.
            let (w, h) = (hw.abs() + 0.5, hh.abs() + 0.5);
            self.oriented(cx, cy, w, h, rot, (w, h), color, CLEAR, kind::BOX, [hw.abs(), hh.abs(), 0.0, 0.0], CLEAR);
        }
    }

    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, rot: f32, color: [f32; 4]) {
        self.oriented(cx, cy, rx, ry, rot, (1.0, 1.0), color, CLEAR, kind::FLAT, CLEAR, CLEAR);
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, color: [f32; 4]) {
        self.ellipse(cx, cy, r, r, 0.0, color);
    }

    /// An ellipse that runs from one colour in the middle to another at the edge.
    #[allow(clippy::too_many_arguments)]
    pub fn fade_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, rot: f32, middle: [f32; 4], edge: [f32; 4]) {
        self.oriented(cx, cy, rx, ry, rot, (1.0, 1.0), middle, edge, kind::FADE, CLEAR, CLEAR);
    }

    /// A soft patch that fades to nothing at its edge: a shadow on the ground
    /// in a dark colour, or a pool of light in a bright one.
    pub fn glow(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: [f32; 4]) {
        self.oriented(cx, cy, rx, ry, 0.0, (1.0, 1.0), color, CLEAR, kind::GLOW, CLEAR, CLEAR);
    }

    /// Like `glow`, but adds its light to what is under it, as a lamp does.
    pub fn shine(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: [f32; 4]) {
        self.oriented(cx, cy, rx, ry, 0.0, (1.0, 1.0), color, CLEAR, kind::GLOW, [1.0, 0.0, 0.0, 0.0], CLEAR);
    }

    /// A ball (or an egg) lit from the upper left. `gloss` runs from 0, like
    /// felt, to 1, like wet glass.
    #[allow(clippy::too_many_arguments)]
    pub fn ball(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, rot: f32, color: [f32; 4], gloss: f32) {
        self.oriented(cx, cy, rx, ry, rot, (1.0, 1.0), color, CLEAR, kind::BALL, [rot, gloss, 0.0, 0.0], CLEAR);
    }

    /// A straight stroke with round ends.
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: [f32; 4]) {
        // Strokes that can be seen through are drawn end to end in curves,
        // so theirs start square: the overlap would show.
        let square = if color[3] < 0.995 { 1.0 } else { 0.0 };
        self.stroke((x0, y0), (x1, y1), width / 2.0, width / 2.0, color, [0.0, 0.0, square, 0.0], 0.0);
    }

    /// A rod with round ends, lit from the upper left: `r0` thick at its start
    /// and `r1` at its end, which are half its width there.
    #[allow(clippy::too_many_arguments)]
    pub fn rod(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r0: f32, r1: f32, color: [f32; 4], gloss: f32) {
        self.stroke((x0, y0), (x1, y1), r0, r1, color, [0.0, 1.0, 0.0, 0.0], gloss);
    }

    #[allow(clippy::too_many_arguments)]
    fn stroke(&mut self, from: (f32, f32), to: (f32, f32), r0: f32, r1: f32, color: [f32; 4], mut b: [f32; 4], gloss: f32) {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let half = dx.hypot(dy) / 2.0;
        let rot = if half > 0.005 { dy.atan2(dx) } else { 0.0 };
        b[0] = rot;
        let widest = r0.max(r1) + 0.5;
        let (hw, hh) = (half + widest, widest);
        let (cx, cy) = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        self.oriented(cx, cy, hw, hh, rot, (hw, hh), color, CLEAR, kind::ROD, [half, r0, r1, gloss], b);
    }

    /// Part of a ring, from the top clockwise. `fraction` 1.0 is the whole ring.
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, width: f32, fraction: f32, color: [f32; 4]) {
        let turn = fraction.clamp(0.0, 1.0) * std::f32::consts::TAU;
        if turn <= 0.0 {
            return;
        }
        let half = r + width / 2.0 + 0.5;
        self.oriented(cx, cy, half, half, 0.0, (half, half), color, CLEAR, kind::ARC, [r, width / 2.0, turn, 0.0], CLEAR);
    }

    /// A rectangle with round corners.
    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, color: [f32; 4]) {
        self.fade_rrect(x, y, w, h, r, color, color);
    }

    /// A rectangle with round corners that runs from one colour at the top to
    /// another at the bottom.
    #[allow(clippy::too_many_arguments)]
    pub fn fade_rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, top: [f32; 4], bottom: [f32; 4]) {
        self.round_box(x, y, w, h, r, top, bottom, 0.0, 0.0);
    }

    /// The outline of a rectangle with round corners, `width` thick, inside
    /// its edge.
    #[allow(clippy::too_many_arguments)]
    pub fn outline(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, color: [f32; 4]) {
        self.round_box(x, y, w, h, r, color, color, 0.0, width);
    }

    /// A rectangle with round corners whose edge is a blur `blur` wide: the
    /// shadow of a panel, or the glow round a button.
    #[allow(clippy::too_many_arguments)]
    pub fn soft_rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, blur: f32, color: [f32; 4]) {
        self.round_box(x, y, w, h, r, color, color, blur.max(1.0), 0.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn round_box(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, top: [f32; 4], bottom: [f32; 4], blur: f32, ring: f32) {
        let (hw, hh) = ((w / 2.0).max(0.0), (h / 2.0).max(0.0));
        let more = blur;
        let (ow, oh) = (hw + more, hh + more);
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        let at = UNIT.map(|(dx, dy)| (cx + dx * ow, cy + dy * oh));
        let uv = UNIT.map(|(dx, dy)| [dx * ow, dy * oh, 1.0]);
        self.quad_of(at, uv, [top, top, bottom, bottom], [CLEAR; 4], kind::BOX, [hw, hh, r.min(hw).min(hh), blur], [ring, 0.0, 0.0, 0.0]);
    }

    /// A stretch of rough surface: four corners, each with where it is on the
    /// surface, (u, v, w). A corner twice as far away as another has half its
    /// `w`, and `u` and `v` already multiplied by it, so ground can run away
    /// to the horizon. One unit of `u` or `v` over `size` is one repeat of
    /// the pattern. The colours run from `one` to `two` by the `grain`. With
    /// `edges`, the sides, where u is -1 and 1, are smoothed.
    #[allow(clippy::too_many_arguments)]
    pub fn surface(&mut self, at: [(f32, f32); 4], uvw: [[f32; 3]; 4], one: [[f32; 4]; 4], two: [[f32; 4]; 4], grain: Grain, size: (f32, f32), edges: bool) {
        let b = [1.0 / size.0, 1.0 / size.1, if edges { 1.0 } else { 0.0 }, 0.0];
        self.quad_of(at, uvw, one, two, kind::GRAIN, [grain.soft, grain.fine, grain.streak, grain.pebble], b);
    }

    /// A rectangle of rough surface facing you, turned by `rot` radians, with
    /// one repeat of the pattern every `size` pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn rough_rect(&mut self, cx: f32, cy: f32, hw: f32, hh: f32, rot: f32, one: [f32; 4], two: [f32; 4], grain: Grain, size: f32) {
        // Two boards in different places do not have the same knots in them.
        let (sin, cos) = rot.sin_cos();
        let at = UNIT.map(|(dx, dy)| (cx + dx * hw * cos - dy * hh * sin, cy + dx * hw * sin + dy * hh * cos));
        self.surface(at, UNIT.map(|(dx, dy)| [cx + dx * hw, cy + dy * hh, 1.0]), [one; 4], [two; 4], grain, (size, size), false);
    }

    /// Picture `cell` of a sheet, centred on (`cx`, `cy`) with half-sizes
    /// (`hw`, `hh`), turned by `rot` radians. A negative `hw` flips it left to
    /// right. `tint` colours the parts of it that take a colour, and its last
    /// number fades the whole of it.
    #[allow(clippy::too_many_arguments)]
    pub fn sprite(&mut self, art: &'static Art, cell: usize, cx: f32, cy: f32, hw: f32, hh: f32, rot: f32, tint: [f32; 4]) {
        self.sprite_in(art, cell, cx, cy, hw, hh, rot, tint, [1.0, 1.0, 1.0, 0.0]);
    }

    /// Like `sprite`, in light of the colour `light`. The last number of
    /// `light` is how brightly the edges catch it, from 0 to 1.
    #[allow(clippy::too_many_arguments)]
    pub fn sprite_in(&mut self, art: &'static Art, cell: usize, cx: f32, cy: f32, hw: f32, hh: f32, rot: f32, tint: [f32; 4], light: [f32; 4]) {
        let sheet = match self.sheets.iter().position(|sheet| sheet.key == art.key) {
            Some(sheet) => sheet,
            None => {
                self.sheets.push(art);
                self.sheets.len() - 1
            }
        };
        if self.turns.last().is_none_or(|turn| turn.1 != sheet) {
            self.turns.push((self.verts.len(), sheet));
        }
        let c = art.cells[cell];
        let (sw, sh) = (art.size.0 as f32, art.size.1 as f32);
        let uv = UNIT.map(|(dx, dy)| [(c.x as f32 + c.w as f32 * (dx + 1.0) / 2.0) / sw, (c.y as f32 + c.h as f32 * (dy + 1.0) / 2.0) / sh, 1.0]);
        let edges = [uv[0][0], uv[0][1], uv[3][0], uv[3][1]];
        let (sin, cos) = rot.sin_cos();
        let at = UNIT.map(|(dx, dy)| (cx + dx * hw * cos - dy * hh * sin, cy + dx * hw * sin + dy * hh * cos));
        let a = [rot, if c.model { 1.0 } else { 0.0 }, hw.signum(), 0.0];
        self.quad_of(at, uv, [tint; 4], [light; 4], kind::SPRITE, a, edges);
    }

    /// How wide `text` is, at `px`, the size `text` takes.
    pub fn text_width(px: f32, text: &str) -> f32 {
        let (natural, squeeze) = Self::measure(text);
        natural * squeeze * px
    }

    /// The width of `text` in sevenths of a capital's height, and how much it
    /// is narrowed when it is drawn: long words of wide letters are set a
    /// little tighter, so that nothing is ever wider than six of those units a
    /// letter, which is what the screens leave room for, or twelve for one
    /// that fills a square.
    fn measure(text: &str) -> (f32, f32) {
        let letters: usize = text.chars().map(|letter| if lettering::is_square(letter) { 2 } else { 1 }).sum();
        let natural = text.chars().map(|letter| lettering::advance(Face::Text, letter)).sum::<f32>() * 7.0 / lettering::CAPITAL;
        let most = letters as f32 * 6.0 - 1.0;
        (natural, if letters > 3 && natural > most { most / natural } else { 1.0 })
    }

    /// Draws text. `px` is a seventh of the height of its capitals, whose top
    /// is at `y`. (The app's first font was seven pixels tall.)
    pub fn text(&mut self, x: f32, y: f32, px: f32, text: &str, color: [f32; 4]) {
        let squeeze = Self::measure(text).1;
        // Light text gets a faint dark edge, to stand out from a bright
        // camera picture. On a dark panel it cannot be seen.
        let light = color[0].max(color[1]).max(color[2]) > 0.3;
        let edge = if light { 0.055 } else { 0.0 };
        self.letters(Face::Text, x, y, px, squeeze, text, [color; 2], [0.0, 0.0, 0.0, 0.5 * color[3]], edge, 0.1);
    }

    /// Text centred on `cx`; `y` is its top.
    pub fn text_centered(&mut self, cx: f32, y: f32, px: f32, text: &str, color: [f32; 4]) {
        self.text(cx - Self::text_width(px, text) / 2.0, y, px, text, color);
    }

    /// Text ending at `right`; `y` is its top.
    pub fn text_right(&mut self, right: f32, y: f32, px: f32, text: &str, color: [f32; 4]) {
        self.text(right - Self::text_width(px, text), y, px, text, color);
    }

    /// How wide `title` draws `text`.
    pub fn title_width(px: f32, text: &str) -> f32 {
        text.chars().map(|letter| lettering::advance(Face::Title, letter)).sum::<f32>() * 7.0 / lettering::CAPITAL * px
    }

    /// Big heavy letters for a title, centred on `cx`: running from the colour
    /// `top` to `bottom`, with a thick edge in `edge` that gives them depth,
    /// and a shadow. `px` and `y` are as for `text`.
    #[allow(clippy::too_many_arguments)]
    pub fn title(&mut self, cx: f32, y: f32, px: f32, text: &str, top: [f32; 4], bottom: [f32; 4], edge: [f32; 4]) {
        let x = cx - Self::title_width(px, text) / 2.0;
        let alpha = top[3];
        self.letters(Face::Title, x, y + 1.1 * px, px, 1.0, text, [[0.0, 0.0, 0.0, 0.5 * alpha]; 2], [0.0, 0.0, 0.0, 0.5 * alpha], 0.08, 0.16);
        for step in [0.7, 0.35] {
            let dark = shade(edge, 0.55);
            self.letters(Face::Title, x, y + step * px, px, 1.0, text, [dark; 2], dark, 0.062, 0.0);
        }
        self.letters(Face::Title, x, y, px, 1.0, text, [top, bottom], edge, 0.062, 0.0);
    }

    /// Letters one after another. `colors` are at the top and the foot of a
    /// capital; `edge` is drawn round them, `out` ems wide and `soft` ems
    /// blurred.
    #[allow(clippy::too_many_arguments)]
    fn letters(&mut self, face: Face, x: f32, y: f32, px: f32, squeeze: f32, text: &str, colors: [[f32; 4]; 2], edge: [f32; 4], out: f32, soft: f32) {
        use lettering::{CAPITAL, CELL, COLUMNS, EM, ORIGIN, REACH, ROWS};
        let em = px * 7.0 / CAPITAL;
        let (sheet_w, sheet_h) = ((COLUMNS * CELL) as f32, (ROWS * CELL) as f32);
        // What is drawn of each cell, in ems from the letter's origin, with
        // room for its edge.
        let pad = (out + soft / 2.0 + 1.0 / em).clamp(0.02, REACH);
        let below = 0.215 + pad;
        // The colours carry on past the capitals' top and foot.
        let color_at = |down: f32| mix(colors[0], colors[1], down / CAPITAL);
        let base = y + px * 7.0;
        let mut pen = x;
        for letter in text.chars() {
            let wide = lettering::advance(face, letter);
            let place = match lettering::index(letter) {
                Some(index) => Some((lettering::cell(face, index), CAPITAL + 0.075 + pad)).filter(|_| index > 0),
                // Its cell is filled in by `place_others`.
                None => lettering::other(letter).map(|_| {
                    self.others.push((self.verts.len(), face, letter));
                    ((0.0, 0.0), (lettering::TALLEST + pad).min((ORIGIN.1 - 0.5) / EM))
                }),
            };
            if let Some(((cell_x, cell_y), above)) = place {
                let (first, last) = (color_at(CAPITAL - above), color_at(CAPITAL + below));
                let (left, right) = (pen - pad * em * squeeze, pen + (wide + pad) * em * squeeze);
                let (u0, u1) = ((cell_x + ORIGIN.0 - pad * EM) / sheet_w, (cell_x + ORIGIN.0 + (wide + pad) * EM) / sheet_w);
                let (v0, v1) = ((cell_y + ORIGIN.1 - above * EM) / sheet_h, (cell_y + ORIGIN.1 + below * EM) / sheet_h);
                let at = [(left, base - above * em), (right, base - above * em), (left, base + below * em), (right, base + below * em)];
                let uv = [[u0, v0, 1.0], [u1, v0, 1.0], [u0, v1, 1.0], [u1, v1, 1.0]];
                self.quad_of(at, uv, [first, first, last, last], [edge; 4], kind::LETTER, [em, out, soft, 0.0], CLEAR);
            }
            pen += wide * em * squeeze;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_never_wider_than_the_room_screens_leave_for_it() {
        for text in ["WWWW", "SWEEP A HAND THROUGH THE FRUIT.", "MOMMOM", "1234567", "PLAYER 1 WINS", "+30 BONUS"] {
            let most = (text.chars().count() as f32 * 6.0 - 1.0) * 3.0;
            let width = Shapes::text_width(3.0, text);
            assert!(width <= most + 0.01, "{text}: {width} over {most}");
            assert!(width > most * 0.6, "{text}: {width} of {most}");
        }
        assert_eq!(Shapes::text_width(3.0, ""), 0.0);
        // Every figure takes the same room.
        assert_eq!(Shapes::text_width(3.0, "111"), Shapes::text_width(3.0, "888"));
        // The size is a plain multiple.
        assert!((Shapes::text_width(6.0, "HURDLES") - 2.0 * Shapes::text_width(3.0, "HURDLES")).abs() < 0.01);
    }

    #[test]
    fn a_letter_that_is_not_in_the_font_leaves_a_gap() {
        let mut g = Shapes::new(100.0, 100.0);
        g.text(0.0, 0.0, 1.0, "A \u{1f3b5}B", [1.0; 4]);
        assert_eq!(g.len(), 12);
    }

    #[test]
    fn a_letter_from_another_script_waits_for_the_host_to_place_it() {
        let mut g = Shapes::new(100.0, 100.0);
        g.text(0.0, 0.0, 1.0, "A\u{c9}\u{6b4c}", [1.0; 4]);
        let mut all = Shapes::new(100.0, 100.0);
        all.rect(0.0, 0.0, 1.0, 1.0, [1.0; 4]);
        all.append(&g, 1000);
        let (before, mut asked) = (all.verts.clone(), Vec::new());
        all.place_others(|_, letter| {
            asked.push(letter);
            (letter == '\u{6b4c}').then_some((256.0, 128.0))
        });
        assert_eq!(asked, ['\u{c9}', '\u{6b4c}']);
        let moved: Vec<bool> = before.iter().zip(&all.verts).map(|(a, b)| a.uv != b.uv).collect();
        assert_eq!(moved, [vec![false; 18], vec![true; 6]].concat());
    }

    #[test]
    fn a_list_keeps_its_pieces_of_camera_and_its_sheets_when_added_to_another() {
        static ONE: Art = Art::new("one", "one", (4, 4), &[crate::art::Cell::model(0, 0, 4, 4)]);
        static TWO: Art = Art::new("two", "two", (4, 4), &[crate::art::Cell::picture(0, 0, 4, 4)]);
        let mut g = Shapes::new(100.0, 100.0);
        g.sprite(&ONE, 0, 50.0, 50.0, 10.0, 10.0, 0.0, [1.0; 4]);
        g.sprite(&ONE, 0, 50.0, 50.0, 10.0, 10.0, 0.0, [1.0; 4]);
        g.camera_disc((50.0, 50.0, 10.0), 20.0, 20.0, 5.0);
        g.sprite(&TWO, 0, 50.0, 50.0, 10.0, 10.0, 0.0, [1.0; 4]);
        let mut all = Shapes::new(100.0, 100.0);
        all.rect(0.0, 0.0, 1.0, 1.0, [1.0; 4]);
        all.append(&g, 1000);
        assert_eq!(all.patches(), [18]);
        let (sheets, turns) = all.sheets();
        assert_eq!((sheets.len(), turns), (2, &[(6, 0), (24, 1)][..]));
        // Too long a list is cut between two shapes, never inside one.
        let mut short = Shapes::new(100.0, 100.0);
        short.append(&g, 20);
        assert_eq!((short.len(), short.patches().len()), (18, 1));
    }
}

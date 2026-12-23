//! The draw list a game fills each frame. Everything is a rectangle or an
//! ellipse, optionally rotated and optionally cut by up to two straight
//! lines, plus a built-in bitmap font. That is enough for flat fruit, sliced
//! halves, ribbons and the HUD, with no textures to load.

/// One corner of a triangle, as the host's GPU renderer reads it: 14 floats.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
    /// Two clip lines, each (nx, ny, d): a pixel p is kept where n.p + d >= 0.
    clip_a: [f32; 3],
    clip_b: [f32; 3],
}


const NO_CLIP: [f32; 3] = [0.0, 0.0, 1.0e6];

/// An sRGB hex colour as linear RGBA.
pub fn rgb(hex: u32, alpha: f32) -> [f32; 4] {
    let channel = |shift: u32| {
        let c = ((hex >> shift) & 0xff) as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    [channel(16), channel(8), channel(0), alpha]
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
}

impl Shapes {
    pub fn new(w: f32, h: f32) -> Self {
        Self { verts: Vec::with_capacity(16384), w, h, clip_a: NO_CLIP, clip_b: NO_CLIP, patches: Vec::new() }
    }

    /// For the host: how many vertices have been drawn.
    pub fn len(&self) -> usize {
        self.verts.len()
    }

    /// For the host: the vertices as bytes for the GPU.
    pub fn bytes(&self) -> &[u8] {
        // Safe to view as bytes: `Vertex` is 14 `f32`s with no padding.
        unsafe { std::slice::from_raw_parts(self.verts.as_ptr().cast::<u8>(), std::mem::size_of_val(self.verts.as_slice())) }
    }

    /// For the host: adds another list's shapes after this one's, stopping
    /// at `most` vertices in all.
    pub fn append(&mut self, other: &Shapes, most: usize) {
        let (start, room) = (self.verts.len(), most.saturating_sub(self.verts.len()));
        let taken = other.verts.len().min(room);
        self.verts.extend_from_slice(&other.verts[..taken]);
        self.patches.extend(other.patches.iter().filter(|&&at| at + 6 <= taken).map(|&at| start + at));
    }

    /// A round piece of the camera picture, drawn somewhere else: a player's
    /// face beside their score, say. `from` is the piece as it lies on the
    /// full-screen camera picture: its centre and radius in screen pixels.
    /// It is drawn centred on (`cx`, `cy`) with radius `r`, mirrored as the
    /// camera picture is. Nothing is drawn when there is no camera picture,
    /// so draw something under it for then.
    pub fn camera_disc(&mut self, from: (f32, f32, f32), cx: f32, cy: f32, r: f32) {
        let (fx, fy, fr) = from;
        self.patches.push(self.verts.len());
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            self.verts.push(Vertex {
                pos: self.ndc(cx + dx * r, cy + dy * r),
                // Screen pixels for now; the host turns them into places in
                // the camera picture with `place_patches`.
                uv: [fx + dx * fr, fy + dy * fr],
                color: [1.0; 4],
                clip_a: [cx, cy, r],
                clip_b: NO_CLIP,
            });
        }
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
                vertex.uv = [1.0 - (vertex.uv[0] - x) / w.max(1.0), (vertex.uv[1] - y) / h.max(1.0)];
            }
        }
    }

    /// For the host: the rectangle the camera picture is drawn on, mirrored
    /// left to right, with its brightness as the colour.
    pub fn camera_quad(&mut self, x: f32, y: f32, w: f32, h: f32, brightness: f32) {
        let uv = [[1.0, 0.0], [0.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        self.oriented(x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0, 0.0, uv, [brightness, brightness, brightness, 1.0]);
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

    fn ndc(&self, x: f32, y: f32) -> [f32; 2] {
        [x / self.w * 2.0 - 1.0, 1.0 - y / self.h * 2.0]
    }

    /// A box centred on `(cx, cy)` with half-sizes `(hw, hh)`, turned by `rot` radians.
    fn oriented(&mut self, cx: f32, cy: f32, hw: f32, hh: f32, rot: f32, uv: [[f32; 2]; 4], color: [f32; 4]) {
        let (sin, cos) = rot.sin_cos();
        let corner = |dx: f32, dy: f32| self.ndc(cx + dx * cos - dy * sin, cy + dx * sin + dy * cos);
        let corners = [corner(-hw, -hh), corner(hw, -hh), corner(-hw, hh), corner(hw, hh)];
        for i in [0, 1, 2, 2, 1, 3] {
            self.verts.push(Vertex {
                pos: corners[i],
                uv: uv[i],
                color,
                clip_a: self.clip_a,
                clip_b: self.clip_b,
            });
        }
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        self.oriented(x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0, 0.0, [[0.0; 2]; 4], color);
    }

    /// A rectangle given by its centre and half-sizes, turned by `rot` radians.
    pub fn bar(&mut self, cx: f32, cy: f32, hw: f32, hh: f32, rot: f32, color: [f32; 4]) {
        self.oriented(cx, cy, hw, hh, rot, [[0.0; 2]; 4], color);
    }

    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, rot: f32, color: [f32; 4]) {
        let uv = [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]];
        self.oriented(cx, cy, rx, ry, rot, uv, color);
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, color: [f32; 4]) {
        self.ellipse(cx, cy, r, r, 0.0, color);
    }

    /// A straight stroke with round ends.
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: [f32; 4]) {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len = dx.hypot(dy);
        if len > 0.01 {
            self.bar((x0 + x1) / 2.0, (y0 + y1) / 2.0, len / 2.0, width / 2.0, dy.atan2(dx), color);
        }
        self.circle(x1, y1, width / 2.0, color);
    }

    /// Part of a ring, from the top clockwise. `fraction` 1.0 is the whole ring.
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, width: f32, fraction: f32, color: [f32; 4]) {
        let steps = (48.0 * fraction.clamp(0.0, 1.0)).ceil() as usize;
        let point = |i: usize| {
            let a = (i as f32 / 48.0).min(fraction) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            (cx + r * a.cos(), cy + r * a.sin())
        };
        for i in 0..steps {
            let (a, b) = (point(i), point(i + 1));
            self.line(a.0, a.1, b.0, b.1, width, color);
        }
    }

    /// A rectangle with round corners. The pieces do not overlap, so it can be see-through.
    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, color: [f32; 4]) {
        let r = r.min(w / 2.0).min(h / 2.0);
        let saved = (self.clip_a, self.clip_b);
        self.rect(x + r, y, w - 2.0 * r, h, color);
        self.rect(x, y + r, r, h - 2.0 * r, color);
        self.rect(x + w - r, y + r, r, h - 2.0 * r, color);
        for (cx, nx) in [(x + r, -1.0), (x + w - r, 1.0)] {
            for (cy, ny) in [(y + r, -1.0), (y + h - r, 1.0)] {
                // Keep only the outer quarter of each corner circle.
                self.set_clip(0, cx, cy, nx, 0.0);
                self.set_clip(1, cx, cy, 0.0, ny);
                self.circle(cx, cy, r, color);
            }
        }
        (self.clip_a, self.clip_b) = saved;
    }

    pub fn text_width(px: f32, text: &str) -> f32 {
        (text.chars().count() as f32 * 6.0 - 1.0).max(0.0) * px
    }

    /// Draws text in the built-in 5x7 font. `px` is the size of one font pixel.
    pub fn text(&mut self, x: f32, y: f32, px: f32, text: &str, color: [f32; 4]) {
        let mut pen = x;
        for ch in text.chars() {
            let rows = glyph(ch.to_ascii_uppercase());
            for (row, bits) in rows.iter().enumerate() {
                // Merge each horizontal run of lit pixels into one rectangle.
                let mut col = 0;
                while col < 5 {
                    if bits & (0b10000 >> col) == 0 {
                        col += 1;
                        continue;
                    }
                    let start = col;
                    while col < 5 && bits & (0b10000 >> col) != 0 {
                        col += 1;
                    }
                    self.rect(pen + start as f32 * px, y + row as f32 * px, (col - start) as f32 * px, px, color);
                }
            }
            pen += 6.0 * px;
        }
    }

    /// Text centred on `cx`; `y` is its top.
    pub fn text_centered(&mut self, cx: f32, y: f32, px: f32, text: &str, color: [f32; 4]) {
        self.text(cx - Self::text_width(px, text) / 2.0, y, px, text, color);
    }

    /// Text ending at `right`; `y` is its top.
    pub fn text_right(&mut self, right: f32, y: f32, px: f32, text: &str, color: [f32; 4]) {
        self.text(right - Self::text_width(px, text), y, px, text, color);
    }
}

/// A 5x7 bitmap font: seven rows per glyph, five bits per row.
fn glyph(ch: char) -> [u8; 7] {
    match ch {
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111],
        '3' => [0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '.' => [0, 0, 0, 0, 0, 0b01100, 0b01100],
        ',' => [0, 0, 0, 0, 0b01100, 0b00100, 0b01000],
        ':' => [0, 0b01100, 0b01100, 0, 0b01100, 0b01100, 0],
        '-' => [0, 0, 0, 0b11111, 0, 0, 0],
        '+' => [0, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0],
        '=' => [0, 0, 0b11111, 0, 0b11111, 0, 0],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        '%' => [0b11000, 0b11001, 0b00010, 0b00100, 0b01000, 0b10011, 0b00011],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0, 0b00100],
        '[' => [0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110],
        ']' => [0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110],
        '(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        ')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        _ => [0; 7],
    }
}

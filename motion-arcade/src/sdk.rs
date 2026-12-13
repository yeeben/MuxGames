//! What a game sees of the host. A first cut of the design doc's `arcade-sdk`:
//! a game reads cursors and draws shapes, and knows nothing about the camera,
//! Vision or the GPU.

use crate::render::{Shapes, rgb};

/// One hand's pointer, in screen pixels: its index fingertip, smoothed and predicted.
#[derive(Clone, Copy, Debug)]
pub struct Cursor {
    /// Stays the same for as long as the host keeps track of this hand.
    pub id: u32,
    pub x: f32,
    pub y: f32,
}

/// One frame of input.
pub struct Input {
    /// Seconds on a clock that only moves forward.
    pub now: f64,
    /// Seconds since the previous frame.
    pub dt: f32,
    pub cursors: Vec<Cursor>,
    /// Return or Space was pressed this frame.
    pub confirm: bool,
    /// For the tracking chip: frames per second and camera-to-screen delay.
    pub fps: f32,
    pub latency_ms: f32,
}

pub trait Game {
    /// Called once per display frame. `w` and `h` are the screen size in pixels.
    fn update(&mut self, input: &Input, w: f32, h: f32);
    fn render(&self, g: &mut Shapes, input: &Input);
    /// How bright the camera layer is behind the game, 0 to 1.
    fn camera_brightness(&self) -> f32;
}

/// A small deterministic random number generator (xorshift), so a game needs no
/// dependency and a test run can be repeated exactly.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    /// 0.0 up to, not including, 1.0.
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    pub fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f32) as usize).min(n - 1)
    }
}

/// The design doc's menu rule: hold a fingertip on a target for 0.8 s to select it.
pub const DWELL_SECONDS: f32 = 0.8;

/// A large button selected by dwelling. Sizes are in pixels.
pub struct DwellButton {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    progress: f32,
    /// The cursor currently on the button, for drawing the ring.
    at: Option<(f32, f32)>,
}

impl DwellButton {
    pub fn new() -> Self {
        Self { x: 0.0, y: 0.0, w: 0.0, h: 0.0, progress: 0.0, at: None }
    }

    pub fn place(&mut self, x: f32, y: f32, w: f32, h: f32) {
        (self.x, self.y, self.w, self.h) = (x, y, w, h);
    }

    /// Returns true on the frame the dwell completes.
    pub fn update(&mut self, input: &Input) -> bool {
        self.at = input
            .cursors
            .iter()
            .find(|c| c.x >= self.x && c.x <= self.x + self.w && c.y >= self.y && c.y <= self.y + self.h)
            .map(|c| (c.x, c.y));
        if self.at.is_some() {
            self.progress += input.dt / DWELL_SECONDS;
        } else {
            self.progress = (self.progress - input.dt * 3.0).max(0.0);
        }
        if self.progress >= 1.0 {
            self.progress = 0.0;
            return true;
        }
        false
    }

    pub fn draw(&self, g: &mut Shapes, label: &str, fill: u32, ink: u32) {
        let u = g.unit();
        g.rrect(self.x, self.y, self.w, self.h, 22.0 * u, rgb(fill, 1.0));
        let px = 5.0 * u;
        g.text_centered(self.x + self.w / 2.0, self.y + self.h / 2.0 - 3.5 * px, px, label, rgb(ink, 1.0));
        if let Some((x, y)) = self.at {
            g.circle(x, y, 44.0 * u, rgb(0x080A0E, 0.55));
            g.arc(x, y, 38.0 * u, 7.0 * u, 1.0, rgb(0xFFFFFF, 0.35));
            g.arc(x, y, 38.0 * u, 7.0 * u, self.progress, rgb(0xFFFFFF, 1.0));
        }
    }
}

/// The menu pointer: a ring with a dot, as in the mockups.
pub fn draw_pointer(g: &mut Shapes, cursor: &Cursor) {
    let u = g.unit();
    g.arc(cursor.x, cursor.y, 20.0 * u, 4.0 * u, 1.0, rgb(0x3DD9FF, 1.0));
    g.circle(cursor.x, cursor.y, 7.0 * u, rgb(0xFFFFFF, 1.0));
}

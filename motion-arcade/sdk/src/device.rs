//! What the app is running on, as far as a screen's layout cares: whether it
//! is worked by touch, and how much of each side of the screen is covered.
//!
//! The host sets it once the screen is known. On a Mac nobody does, and it
//! stays as it starts: a mouse and a keyboard, and nothing covered. That also
//! goes for a game loaded from a package, which has a copy of its own.

use std::sync::RwLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Device {
    /// Worked by touch, with no keys to press and no mouse to point with.
    pub touch: bool,
    /// How far in from the left and the right edge things have to stay, in
    /// pixels, to be clear of a phone's camera and its rounded corners.
    pub side: f32,
    /// The smallest a button may be for a finger to hit it, in pixels.
    pub tap: f32,
    /// A screen so small that words are drawn larger on it where they fit.
    pub phone: bool,
}

const DESKTOP: Device = Device { touch: false, side: 0.0, tap: 0.0, phone: false };

static NOW: RwLock<Device> = RwLock::new(DESKTOP);

pub fn set(device: Device) {
    *NOW.write().unwrap() = device;
}

pub fn get() -> Device {
    *NOW.read().unwrap()
}

pub fn touch() -> bool {
    get().touch
}

pub fn side() -> f32 {
    get().side
}

/// How much larger to draw words that there is room to draw larger.
pub fn larger() -> f32 {
    if get().phone { 1.25 } else { 1.0 }
}

impl Device {
    /// A touch screen `h` pixels tall, at `scale` pixels to a point, with
    /// `side` points covered at its left and right.
    pub fn touch_screen(h: f32, scale: f32, side: f32) -> Self {
        Self { touch: true, side: side * scale, tap: 44.0 * scale, phone: h / scale < 500.0 }
    }
}

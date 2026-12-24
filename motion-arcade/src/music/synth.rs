//! A small band that plays into a buffer: the built-in tune is made with
//! it, and so are the songs with known beats that the beat finder is tested
//! on. Every instrument adds itself to what is there, starting at a time in
//! seconds.

use std::f32::consts::{FRAC_PI_4, TAU};

/// A stretch of stereo sound being put together.
pub struct Tape {
    pub rate: f32,
    pub frames: Vec<[f32; 2]>,
    noise: u32,
}

/// The pitch of a MIDI note number: 69 is the A above middle C.
pub fn pitch(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
}

impl Tape {
    pub fn new(rate: f32, seconds: f64) -> Self {
        Self { rate, frames: vec![[0.0; 2]; (seconds * rate as f64) as usize], noise: 0x2F6E_2B1D }
    }

    fn white(&mut self) -> f32 {
        self.noise ^= self.noise << 13;
        self.noise ^= self.noise >> 17;
        self.noise ^= self.noise << 5;
        self.noise as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    /// Adds `seconds` of `sample(t)`, where `t` counts from the start of the
    /// sound, from `at`. `pan` is -1 for the left and 1 for the right.
    fn add(&mut self, at: f64, seconds: f32, pan: f32, mut sample: impl FnMut(&mut Self, f32) -> f32) {
        let start = (at * self.rate as f64).round() as i64;
        let count = (seconds * self.rate) as i64;
        let angle = (pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
        let (left, right) = (angle.cos(), angle.sin());
        for i in 0..count {
            let s = sample(self, i as f32 / self.rate);
            if let Some(frame) = usize::try_from(start + i).ok().and_then(|at| self.frames.get_mut(at)) {
                frame[0] += s * left;
                frame[1] += s * right;
            }
        }
    }

    /// A bass drum: a thump that falls in pitch, with a click at the front.
    pub fn kick(&mut self, at: f64, volume: f32) {
        let mut phase = 0.0;
        self.add(at, 0.32, 0.0, |tape, t| {
            let freq = 46.0 + 120.0 * (-t * 32.0).exp();
            phase += freq / tape.rate;
            let body = (phase * TAU).sin() * (-t * 11.0).exp();
            let click = if t < 0.004 { tape.white() * 0.25 } else { 0.0 };
            (body + click) * volume
        });
    }

    /// A snare drum: a short tone and a burst of hiss.
    pub fn snare(&mut self, at: f64, volume: f32) {
        let mut low = 0.0;
        self.add(at, 0.22, 0.06, |tape, t| {
            let white = tape.white();
            low += (white - low) * 0.35;
            let hiss = (white - low) * (-t * 20.0).exp();
            let tone = (t * 190.0 * TAU).sin() * (-t * 28.0).exp();
            (hiss * 0.55 + tone * 0.6) * volume
        });
    }

    /// Hands clapping: three quick bursts and a tail.
    pub fn clap(&mut self, at: f64, volume: f32) {
        let (mut low, mut band) = (0.0f32, 0.0f32);
        self.add(at, 0.2, -0.08, |tape, t| {
            let white = tape.white();
            let f = 2.0 * (std::f32::consts::PI * 1400.0 / tape.rate).sin();
            low += f * band;
            let high = white - low - 0.7 * band;
            band += f * high;
            let bursts = if t < 0.024 { (-(t % 0.012) * 260.0).exp() } else { (-(t - 0.024) * 24.0).exp() };
            band * bursts * volume
        });
    }

    /// A hi-hat, shut or open.
    pub fn hat(&mut self, at: f64, volume: f32, open: bool) {
        let mut before = 0.0;
        let fall = if open { 13.0 } else { 60.0 };
        self.add(at, if open { 0.28 } else { 0.07 }, 0.25, |tape, t| {
            let white = tape.white();
            let bright = white - before;
            before = white;
            bright * 0.5 * (-t * fall).exp() * volume
        });
    }

    /// A round bass note.
    pub fn bass(&mut self, at: f64, seconds: f32, note: f32, volume: f32) {
        let freq = pitch(note);
        let mut low = 0.0;
        self.add(at, seconds + 0.04, 0.0, |tape, t| {
            let phase = (t * freq).fract();
            let saw = 1.0 - 2.0 * phase;
            let cut = (0.03 + 0.1 * (-t * 9.0).exp()) * 48000.0 / tape.rate;
            low += (saw - low) * cut.min(0.9);
            let sub = (phase * TAU).sin();
            (low * 0.7 + sub * 0.6) * envelope(t, 0.006, seconds, 0.04) * volume
        });
    }

    /// A chord or a single note on a bright keyboard. It dies away.
    pub fn keys(&mut self, at: f64, seconds: f32, note: f32, volume: f32, pan: f32) {
        let freq = pitch(note);
        self.add(at, seconds + 0.08, pan, |_, t| {
            let a = t * freq * TAU;
            let bell = (a + 1.4 * (-t * 7.0).exp() * (2.0 * a).sin()).sin();
            bell * (-t * 2.6).exp() * envelope(t, 0.004, seconds, 0.08) * volume
        });
    }

    /// A plucked string, for a tune.
    pub fn pluck(&mut self, at: f64, seconds: f32, note: f32, volume: f32, pan: f32) {
        let freq = pitch(note);
        let mut low = 0.0;
        self.add(at, seconds + 0.06, pan, |tape, t| {
            let phase = (t * freq * 1.003).fract();
            let other = (t * freq * 0.997).fract();
            let square = if phase < 0.5 { 0.5 } else { -0.5 } + if other < 0.35 { 0.5 } else { -0.5 };
            let cut = (0.08 + 0.35 * (-t * 14.0).exp()) * 48000.0 / tape.rate;
            low += (square - low) * cut.min(0.9);
            low * (-t * 4.0).exp() * envelope(t, 0.003, seconds, 0.06) * volume
        });
    }

    /// A soft held note that swells in.
    pub fn pad(&mut self, at: f64, seconds: f32, note: f32, volume: f32, pan: f32) {
        let freq = pitch(note);
        self.add(at, seconds + 0.25, pan, |_, t| {
            let (a, b) = ((t * freq * 1.002).fract(), (t * freq * 0.998).fract());
            let soft = |p: f32| 4.0 * (p - 0.5).abs() - 1.0;
            (soft(a) + soft(b)) * 0.5 * envelope(t, 0.12, seconds, 0.25) * volume
        });
    }

    /// The loudest sample.
    pub fn peak(&self) -> f32 {
        self.frames.iter().flatten().fold(0.0, |most, s| most.max(s.abs()))
    }

    /// Turns everything up or down so that the loudest sample is `peak`.
    pub fn level_to(&mut self, peak: f32) {
        let gain = peak / self.peak().max(1e-6);
        self.frames.iter_mut().flatten().for_each(|s| *s *= gain);
    }
}

/// Rises over `attack` seconds, holds, and falls over `release` from `seconds`.
fn envelope(t: f32, attack: f32, seconds: f32, release: f32) -> f32 {
    (t / attack).min(1.0) * (1.0 - (t - seconds).max(0.0) / release).max(0.0)
}

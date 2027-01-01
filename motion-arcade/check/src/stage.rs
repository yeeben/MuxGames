//! What every scripted round is played with: the size and speed of the stage,
//! the pictures and sound taken of it, and the difficulty it is played at.

use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use arcade_sdk::device::{self, Device};
use arcade_sdk::figure::{Cast, Figure};
use arcade_sdk::{Body, Cursor, Game, Gesture, HandPose, Input, Joint, Level, Out, Shapes, party, rgb};
use motion_arcade::audio::{Mixer, write_wav};
use motion_arcade::capture::CamFrame;
use motion_arcade::render::{CamRect, Renderer};

use crate::film::Film;

/// Every screen is laid out as if it were 900 units tall, so the stage always
/// is, and only its width tells one sort of screen from another.
pub const HEIGHT: u32 = 900;

static WIDE: AtomicU32 = AtomicU32::new(1440);

/// A Mac's, unless `--screen` said otherwise.
pub fn width() -> u32 {
    WIDE.load(Ordering::Relaxed)
}

/// Plays everything that follows on another sort of screen: its width and
/// height in points, and how many of those its camera or corners cover at
/// each side.
pub fn use_screen(wide: f32, tall: f32, side: f32) {
    let scale = HEIGHT as f32 / tall;
    WIDE.store((wide * scale).round() as u32, Ordering::Relaxed);
    device::set(Device::touch_screen(HEIGHT as f32, scale, side));
}

pub const DT: f32 = 1.0 / 120.0;
pub const SAMPLE_RATE: u32 = 48000;

/// Collects a run's pictures and sound.
pub struct Recorder<'a> {
    pub dir: &'a Path,
    pub renderer: Renderer,
    pub mixer: Mixer,
    pub samples: Vec<f32>,
    pub sounds: usize,
    pub pictures: usize,
    /// While set, no pictures or sound files are written: the rounds played
    /// again on other levels would only write over Normal's.
    pub quiet: bool,
    /// The clip being filmed, if this run is for one.
    pub film: Option<Film>,
}

impl Recorder<'_> {
    /// Takes in one frame's sounds and records that frame's worth of audio.
    pub fn hear(&mut self, out: Out) {
        self.sounds += out.sounds.len();
        out.sounds.into_iter().for_each(|sfx| self.mixer.play(sfx));
        let start = self.samples.len();
        self.samples.resize(start + (SAMPLE_RATE as f32 * DT) as usize * 2, 0.0);
        self.mixer.render(&mut self.samples[start..], 2);
    }

    /// Saves a picture. `backdrop` stands in for the camera picture.
    pub fn shoot(&mut self, name: &str, backdrop: u32, draw: impl FnOnce(&mut Shapes)) -> Result<(), String> {
        if self.quiet {
            return Ok(());
        }
        let (w, h) = (width() as f32, HEIGHT as f32);
        let mut g = Shapes::new(w, h);
        g.rect(0.0, 0.0, w, h, rgb(backdrop, 1.0));
        draw(&mut g);
        self.take(name, &g, None)
    }

    /// Saves a picture of a game that shows the camera picture in its scene.
    /// The camera sees a plain room, with a toy standing in for each body.
    pub fn shoot_with_camera(&mut self, name: &str, bodies: &[Body], draw: impl FnOnce(&mut Shapes)) -> Result<(), String> {
        if self.quiet {
            return Ok(());
        }
        let (w, h) = (width() as f32, HEIGHT as f32);
        let mut room = Shapes::new(w, h);
        draw_room(&mut room);
        draw_people(&mut room, bodies);
        self.show_camera(&room)?;
        let mut g = Shapes::new(w, h);
        draw(&mut g);
        self.take_over_camera(name, &g, 0.3)
    }

    /// Makes `scene` what the camera sees.
    pub fn show_camera(&mut self, scene: &Shapes) -> Result<(), String> {
        let seen = self.renderer.draw_offscreen(scene)?;
        // The app turns the camera picture round, like a mirror.
        let data = seen.chunks_exact(width() as usize * 4).flat_map(|row| row.chunks_exact(4).rev().flat_map(|p| [p[2], p[1], p[0], 255])).collect();
        self.renderer.upload_camera(&CamFrame { width: width(), height: HEIGHT, stride: width() * 4, data });
        Ok(())
    }

    /// Saves a picture of `g` over what the camera sees, that `bright`.
    pub fn take_over_camera(&mut self, name: &str, g: &Shapes, bright: f32) -> Result<(), String> {
        let (w, h) = (width() as f32, HEIGHT as f32);
        self.take(name, g, Some((CamRect::fill(w, h, w / h), Some(bright))))
    }

    fn take(&mut self, name: &str, g: &Shapes, camera: Option<(CamRect, Option<f32>)>) -> Result<(), String> {
        // Once, the first two pictures of a run came back as one flat colour
        // though the same shapes drew properly on the next run. So a flat
        // picture is drawn again, and fails the check if it stays flat.
        let flat = |pixels: &[u8]| pixels.chunks_exact(4).all(|p| p == &pixels[..4]);
        let mut pixels = self.renderer.draw_offscreen_over(camera, g)?;
        for _ in 0..2 {
            if !flat(&pixels) {
                break;
            }
            println!("  {name}: the picture came back blank; drawing it again");
            pixels = self.renderer.draw_offscreen_over(camera, g)?;
        }
        if flat(&pixels) {
            return Err(format!("{name}: the picture is one flat colour."));
        }
        if let Some(wrong) = self.renderer.wrong_sheet() {
            return Err(format!("{name}: {wrong}"));
        }
        save_bmp(&self.dir.join(format!("{name}.bmp")), width() as usize, HEIGHT as usize, &pixels)?;
        if self.film.is_none() {
            println!("  saved {name}.bmp");
        }
        self.pictures += 1;
        Ok(())
    }

    /// Writes the sound recorded so far to a WAV file and starts afresh.
    /// Fails if it was silent or clipped.
    pub fn save_sound(&mut self, name: &str) -> Result<(), String> {
        if self.quiet {
            self.samples.clear();
            self.sounds = 0;
            return Ok(());
        }
        let peak = self.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let seconds = self.samples.len() as f32 / 2.0 / SAMPLE_RATE as f32;
        write_wav(&self.dir.join(format!("{name}.wav")), SAMPLE_RATE, &self.samples)?;
        println!("  saved {name}.wav: {seconds:.0} s, {} sounds, peak level {peak:.2}", self.sounds);
        if self.sounds == 0 || peak < 0.05 {
            return Err(format!("{name}: the round was silent."));
        }
        if peak >= 1.0 {
            return Err(format!("{name}: the sound clipped."));
        }
        self.samples.clear();
        self.sounds = 0;
        Ok(())
    }
}

pub fn save_bmp(path: &Path, w: usize, h: usize, rgba: &[u8]) -> Result<(), String> {
    let row = (w * 3).div_ceil(4) * 4;
    let mut out = Vec::with_capacity(54 + row * h);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((54 + row * h) as u32).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&[0; 24]);
    // BMP rows run bottom to top, in blue-green-red order.
    for y in (0..h).rev() {
        let line = &rgba[y * w * 4..(y + 1) * w * 4];
        for pixel in line.chunks(4) {
            out.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
        }
        out.resize(out.len() + row - w * 3, 0);
    }
    std::fs::write(path, out).map_err(|e| format!("Could not write {}: {e}", path.display()))
}

thread_local! {
    /// The difficulty the scripted rounds are being played at.
    pub static LEVEL: std::cell::Cell<Level> = const { std::cell::Cell::new(Level::Normal) };
}

pub fn level() -> Level {
    LEVEL.with(|level| level.get())
}

/// True on Normal, which the stand-in hands were written for: there a round
/// is held to what they are known to manage. On the other levels they only
/// have to score and the round has to end.
pub fn strict() -> bool {
    level() == Level::Normal
}

pub fn frame(now: f64, cursors: Vec<Cursor>, hands: Vec<HandPose>) -> Input {
    Input { now, dt: DT, cursors, hands, confirm: false, typed: None, fps: 120.0, latency_ms: 85.0, level: level(), ..Default::default() }
}

/// Lets a start or results screen stand for a moment before its picture,
/// so that it has placed its buttons.
pub fn settle<G: Game + ?Sized>(game: &mut G, input: &mut Input, w: f32, h: f32) {
    for _ in 0..(0.2 / DT) as usize {
        input.now += DT as f64;
        game.update(input, w, h, &mut Out::default());
    }
}

/// A stand-in open hand at (`x`, `y`), `size` pixels from wrist to knuckle.
pub fn open_hand(id: u32, player: u8, x: f32, y: f32, size: f32) -> (Cursor, HandPose) {
    let tips = [(-0.9, -0.2), (-0.4, -1.2), (0.0, -1.35), (0.4, -1.2), (0.75, -0.9)];
    let pose = HandPose {
        id,
        tips: tips.iter().map(|t| (x + t.0 * size, y + t.1 * size)).collect(),
        center: (x, y),
        gesture: Gesture::OpenPalm,
        size,
        player,
    };
    (Cursor { player, id, x, y }, pose)
}

/// How a stand-in player presses a button: with a mouse click, two seconds
/// after the button appears, so the screen it is on can be pictured first.
/// Nothing a hand does presses a button.
#[derive(Default)]
pub struct Press {
    button: Option<(f32, f32)>,
    frames: u32,
}

impl Press {
    /// The click to make this frame, if it is time, on the button at `button`.
    pub fn click(&mut self, button: (f32, f32)) -> Option<(f32, f32)> {
        if self.button != Some(button) {
            (self.button, self.frames) = (Some(button), 0);
        }
        self.frames += 1;
        (self.frames as f32 * DT >= 2.0).then_some(button)
    }

    pub fn done(&mut self) {
        self.button = None;
    }
}

/// A stand-in face on the backdrop, where the camera picture would show a
/// real one, so the pictures can be read.
pub fn draw_face(g: &mut Shapes, face: &arcade_sdk::Face) {
    let (x, y, r) = (face.center.0, face.center.1, face.radius);
    g.ellipse(x, y, r * 0.8, r, 0.0, rgb(0xC9A27E, 1.0));
    for side in [-1.0, 1.0] {
        g.circle(x + side * r * 0.3, y - r * 0.2, r * 0.08, rgb(0x2B2B33, 1.0));
    }
    let gap = (face.open * face.mouth_width).max(r * 0.05);
    g.ellipse(face.mouth.0, face.mouth.1, face.mouth_width / 2.0, gap / 2.0 + r * 0.03, 0.0, rgb(0x5A1F26, 1.0));
}

/// A room with nothing in it.
pub fn draw_room(g: &mut Shapes) {
    let (w, h) = (g.w, g.h);
    g.fade_rect(0.0, 0.0, w, 0.72 * h, rgb(0x9FB6BE, 1.0), rgb(0xD9DFDA, 1.0));
    g.fade_rect(0.0, 0.72 * h, w, 0.28 * h, rgb(0xB58A5E, 1.0), rgb(0x8C6440, 1.0));
    g.rect(0.0, 0.71 * h, w, 0.014 * h, rgb(0xF4F1EA, 1.0));
}

/// The colours of the toys' hair.
pub const HAIR: [u32; 4] = [0x5A2E14, 0x22181A, 0xD9A03C, 0x8A3A1E];

/// The people playing, who are toys.
pub fn draw_people(g: &mut Shapes, bodies: &[Body]) {
    let u = g.unit();
    for (i, body) in bodies.iter().enumerate() {
        use Joint::*;
        let Some((x, y)) = body.joint(Neck) else { continue };
        let way = |from: Joint, to: Joint| match (body.joint(from), body.joint(to)) {
            (Some(a), Some(b)) => (a.1 - b.1).atan2(b.0 - a.0).to_degrees(),
            _ => 270.0,
        };
        let limbs = [
            way(LeftShoulder, LeftElbow),
            way(LeftElbow, LeftWrist),
            way(RightShoulder, RightElbow),
            way(RightElbow, RightWrist),
            way(LeftHip, LeftKnee),
            way(LeftKnee, LeftAnkle),
            way(RightHip, RightKnee),
            way(RightKnee, RightAnkle),
        ];
        let size = body.joint(LeftHip).map_or(150.0 * u, |hip| hip.1 - y);
        g.glow(x, y + 2.15 * size, 0.9 * size, 0.16 * size, rgb(0x2A1A10, 0.5));
        Figure::new(Cast::Vinyl { coat: party::COLORS[i % 4], hair: HAIR[i % 4], shades: false }, x, y, size, limbs).draw(g);
    }
}

/// A stand-in body on the backdrop, as a stick figure.
pub fn draw_body(g: &mut Shapes, body: &Body) {
    use arcade_sdk::Joint::*;
    let ink = rgb(0x8A93A3, 1.0);
    let limbs = [
        (LeftShoulder, RightShoulder),
        (LeftShoulder, LeftElbow),
        (LeftElbow, LeftWrist),
        (RightShoulder, RightElbow),
        (RightElbow, RightWrist),
        (LeftShoulder, LeftHip),
        (RightShoulder, RightHip),
        (LeftHip, RightHip),
        (LeftHip, LeftKnee),
        (LeftKnee, LeftAnkle),
        (RightHip, RightKnee),
        (RightKnee, RightAnkle),
    ];
    for (a, b) in limbs {
        if let (Some(a), Some(b)) = (body.joint(a), body.joint(b)) {
            g.line(a.0, a.1, b.0, b.1, 14.0, ink);
        }
    }
    if let Some(head) = arcade_sdk::party::head_of(body) {
        g.circle(head.0, head.1, head.2 * 0.8, ink);
    }
}

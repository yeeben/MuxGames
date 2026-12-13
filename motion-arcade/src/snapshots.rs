//! Plays scripted rounds of every game with stand-in hands and saves pictures
//! and sound, with no window, camera or sound card. This is how the games'
//! rules, drawing and sound are checked without a person in front of the Mac:
//!
//!   motion-arcade --snapshots DIR

use std::path::Path;

use crate::audio::{Mixer, write_wav};
use crate::blade_rush::{BladeRush, GRAVITY};
use crate::bubble_pop::{BubblePop, Mode};
use crate::library::{Choice, Library};
use crate::render::{Renderer, Shapes, rgb};
use crate::sdk::{Cursor, Game, Gesture, HandPose, Input, Out};

const WIDTH: u32 = 1440;
const HEIGHT: u32 = 900;
const DT: f32 = 1.0 / 120.0;
const SAMPLE_RATE: u32 = 48000;

/// How fast the stand-in hand swipes, in pixels per second.
const SWIPE_SPEED: f32 = 3000.0;

/// A stand-in player. It rests a fingertip on buttons to press them, swipes
/// through as many fruit as it can in one go, and steers clear of spike balls.
/// Between swipes its hand is out of view, as a real hand often is.
struct Bot {
    x: f32,
    y: f32,
    visible: bool,
    /// The swipe in progress: points still to pass through, in order.
    path: Vec<(f32, f32)>,
    rest_until: f64,
}

/// Distance from point `p` to the stretch from `a` to `b`.
fn distance_to_stretch(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length_squared = dx * dx + dy * dy;
    let k = if length_squared > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length_squared).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - dx * k).hypot(p.1 - a.1 - dy * k)
}

impl Bot {
    /// A swipe through the given fruit, left to right, or `None` if it would
    /// pass too close to a spike ball.
    fn plan(fruit: &[(f32, f32, f32, f32, bool)], hazards: &[(f32, f32, f32, f32, bool)]) -> Option<Vec<(f32, f32)>> {
        let gravity = GRAVITY * HEIGHT as f32;
        let ahead = |t: &(f32, f32, f32, f32, bool), s: f32| (t.0 + t.2 * s, t.1 + t.3 * s + 0.5 * gravity * s * s);
        // Aim at where each fruit will be when the hand gets there.
        let mut path = vec![(fruit[0].0 - 170.0, fruit[0].1 + 40.0)];
        let mut seconds = 0.0;
        for target in fruit {
            let last = *path.last().unwrap();
            let mut aim = ahead(target, seconds);
            for _ in 0..2 {
                aim = ahead(target, seconds + (aim.0 - last.0).hypot(aim.1 - last.1) / SWIPE_SPEED);
            }
            seconds += (aim.0 - last.0).hypot(aim.1 - last.1) / SWIPE_SPEED;
            path.push(aim);
        }
        let last = *path.last().unwrap();
        path.push((last.0 + 170.0, last.1 - 40.0));

        let clear = hazards.iter().all(|hazard| {
            [0.0, seconds / 2.0, seconds + 0.06].iter().all(|&s| {
                let at = ahead(hazard, s);
                path.windows(2).all(|pair| distance_to_stretch(at, pair[0], pair[1]) > 125.0)
            })
        });
        clear.then_some(path)
    }

    fn step(&mut self, game: &BladeRush, now: f64) {
        if let Some((x, y)) = game.button() {
            // Off-centre, so the ring does not cover the label in pictures.
            (self.x, self.y, self.visible) = (x + 140.0, y + 30.0, true);
            self.path.clear();
            return;
        }
        if !self.path.is_empty() {
            let mut travel = SWIPE_SPEED * DT;
            while travel > 0.0 && !self.path.is_empty() {
                let (tx, ty) = self.path[0];
                let gap = (tx - self.x).hypot(ty - self.y);
                if gap <= travel {
                    (self.x, self.y) = (tx, ty);
                    travel -= gap;
                    self.path.remove(0);
                } else {
                    self.x += (tx - self.x) / gap * travel;
                    self.y += (ty - self.y) / gap * travel;
                    travel = 0.0;
                }
            }
            if self.path.is_empty() {
                self.rest_until = now + 0.3;
            }
            return;
        }
        self.visible = false;
        if now < self.rest_until {
            return;
        }
        let (mut fruit, hazards): (Vec<_>, Vec<_>) = game.targets().into_iter().partition(|t| !t.4);
        fruit.retain(|t| t.1 > HEIGHT as f32 * 0.12 && t.1 < HEIGHT as f32 * 0.7);
        fruit.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Wait a moment for a third fruit of a wave to come into reach.
        if fruit.len() == 2 && fruit.iter().all(|t| t.3 < -350.0) {
            return;
        }
        // Try for all of them, then for fewer.
        let plan = (1..=fruit.len())
            .rev()
            .flat_map(|count| fruit.windows(count))
            .find_map(|group| Self::plan(group, &hazards));
        if let Some(mut path) = plan {
            (self.x, self.y) = path.remove(0);
            self.visible = true;
            self.path = path;
        }
    }
}

fn save_bmp(path: &Path, rgba: &[u8]) -> Result<(), String> {
    let (w, h) = (WIDTH as usize, HEIGHT as usize);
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

/// A stand-in player for Bubble Pop: a whole hand that drifts to the nearest
/// bubble, making the gesture that bubble's colour needs.
struct PopBot {
    x: f32,
    y: f32,
    gesture: Gesture,
}

impl PopBot {
    fn step(&mut self, game: &BubblePop, wanted: Mode) {
        if let Some((x, y)) = game.button(wanted) {
            // The index fingertip, 70 px above the palm, rests on the button.
            (self.x, self.y, self.gesture) = (x + 150.0, y + 104.0, Gesture::None);
            return;
        }
        let nearest = game
            .targets()
            .into_iter()
            // Like a person, it leaves bubbles alone until they are well in view.
            .filter(|t| t.1 < HEIGHT as f32 * 0.72)
            .min_by(|a, b| (a.0 - self.x).hypot(a.1 - self.y).total_cmp(&(b.0 - self.x).hypot(b.1 - self.y)));
        let Some((x, y, _, tint)) = nearest else { return };
        if game.mode() == Mode::ColorMatch {
            self.gesture = match tint {
                crate::bubble_pop::Tint::Blue => Gesture::Pinch,
                crate::bubble_pop::Tint::Pink => Gesture::OpenPalm,
            };
        }
        let (dx, dy) = (x - self.x, y + 40.0 - self.y);
        let gap = dx.hypot(dy);
        // An unhurried hand, so some bubbles get away.
        let travel = (380.0 * DT).min(gap);
        if gap > 0.0 {
            self.x += dx / gap * travel;
            self.y += dy / gap * travel;
        }
    }

    fn hand(&self) -> HandPose {
        let tips = [(-52.0, -12.0), (-22.0, -70.0), (0.0, -80.0), (22.0, -72.0), (42.0, -54.0)];
        HandPose {
            id: 1,
            tips: tips.iter().map(|t| (self.x + t.0, self.y + t.1)).collect(),
            center: (self.x, self.y),
            gesture: self.gesture,
        }
    }

    fn cursor(&self) -> Cursor {
        Cursor { id: 1, x: self.x - 22.0, y: self.y - 70.0 }
    }
}

/// Collects a run's pictures and sound.
struct Recorder<'a> {
    dir: &'a Path,
    renderer: Renderer,
    mixer: Mixer,
    samples: Vec<f32>,
    sounds: usize,
    pictures: usize,
}

impl Recorder<'_> {
    /// Takes in one frame's sounds and records that frame's worth of audio.
    fn hear(&mut self, out: Out) {
        self.sounds += out.sounds.len();
        out.sounds.into_iter().for_each(|sfx| self.mixer.play(sfx));
        let start = self.samples.len();
        self.samples.resize(start + (SAMPLE_RATE as f32 * DT) as usize * 2, 0.0);
        self.mixer.render(&mut self.samples[start..], 2);
    }

    /// Saves a picture. `backdrop` stands in for the camera picture.
    fn shoot(&mut self, name: &str, backdrop: u32, draw: impl FnOnce(&mut Shapes)) -> Result<(), String> {
        let (w, h) = (WIDTH as f32, HEIGHT as f32);
        let mut g = Shapes::new(w, h);
        g.rect(0.0, 0.0, w, h, rgb(backdrop, 1.0));
        draw(&mut g);
        let pixels = self.renderer.draw_offscreen(&g)?;
        save_bmp(&self.dir.join(format!("{name}.bmp")), &pixels)?;
        println!("  saved {name}.bmp");
        self.pictures += 1;
        Ok(())
    }

    /// Writes the sound recorded so far to a WAV file and starts afresh.
    /// Fails if it was silent or clipped.
    fn save_sound(&mut self, name: &str) -> Result<(), String> {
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

fn frame(now: f64, cursors: Vec<Cursor>, hands: Vec<HandPose>) -> Input {
    Input { now, dt: DT, cursors, hands, confirm: false, typed: None, fps: 120.0, latency_ms: 85.0 }
}

fn library(rec: &mut Recorder) -> Result<(), String> {
    println!("Library");
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let mut library = Library::new(false);
    library.update(&frame(0.0, Vec::new(), Vec::new()), w, h, &mut Out::default());
    // Rest a fingertip on the second game until it is chosen.
    let (x, y) = library.card(Choice::BubblePop);
    let cursor = Cursor { id: 1, x: x + 120.0, y: y + 150.0 };
    let mut now = 0.0;
    let mut chosen = None;
    while now < 3.0 && chosen.is_none() {
        let input = frame(now, vec![cursor], Vec::new());
        let mut out = Out::default();
        chosen = library.update(&input, w, h, &mut out);
        rec.hear(out);
        if (now - 0.4).abs() < DT as f64 / 2.0 {
            rec.shoot("0-library", 0x15181D, |g| library.render(g, &input, "ON"))?;
        }
        now += DT as f64;
    }
    if chosen != Some(Choice::BubblePop) {
        return Err(format!("Resting a fingertip on Bubble Pop chose {chosen:?}."));
    }
    Ok(())
}

fn blade_rush(rec: &mut Recorder) -> Result<(), String> {
    println!("Blade Rush");
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let mut game = BladeRush::new(false, 20261212);
    let mut bot = Bot { x: 0.0, y: 0.0, visible: false, path: Vec::new(), rest_until: 0.0 };

    let mut now = 0.0f64;
    let mut shots: Vec<(&str, f64)> = vec![("1-start", 0.5)];
    let (mut first_slice, mut first_combo, mut first_hurt, mut over) = (false, false, false, false);
    while now < 90.0 {
        bot.step(&game, now);
        let cursors = if bot.visible { vec![Cursor { id: 1, x: bot.x, y: bot.y }] } else { Vec::new() };
        let input = frame(now, cursors, Vec::new());
        let mut out = Out::default();
        game.update(&input, w, h, &mut out);
        rec.hear(out);

        // Queue a picture shortly after each kind of moment first happens.
        let (sliced, combos, lives, score) = game.progress();
        let playing = game.button().is_none();
        if playing && sliced > 0 && !first_slice {
            first_slice = true;
            shots.push(("2-first-slice", now + 0.1));
            shots.push(("3-mid-round", now + 24.0));
        }
        if playing && combos > 0 && !first_combo {
            first_combo = true;
            shots.push(("4-combo", now + 0.2));
        }
        if playing && lives < 3 && !first_hurt {
            first_hurt = true;
            shots.push(("5-hazard-hit", now + 0.05));
        }
        if first_slice && !playing && !over {
            over = true;
            shots.push(("6-results", now + 0.55));
            println!("  round over: score {score}, {sliced} fruit sliced, {combos} combos, {lives} lives left");
        }

        let due: Vec<&str> = shots.iter().filter(|s| s.1 <= now).map(|s| s.0).collect();
        shots.retain(|s| s.1 > now);
        for name in due {
            rec.shoot(name, 0x15181D, |g| game.render(g, &input))?;
        }
        if over && shots.is_empty() {
            break;
        }
        now += DT as f64;
    }
    if !first_slice {
        return Err("Blade Rush: the scripted hand never sliced a fruit.".into());
    }
    if !over {
        return Err("Blade Rush: the round never ended.".into());
    }
    rec.save_sound("blade-rush")
}

fn bubble_pop(rec: &mut Recorder) -> Result<(), String> {
    println!("Bubble Pop");
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let mut game = BubblePop::new(false, 20261213);
    let mut bot = PopBot { x: w / 2.0, y: h / 2.0, gesture: Gesture::None };
    // A grey like the mockup's, standing in for the bright camera picture.
    let backdrop = 0x4A5261;

    let mut now = 0.0f64;
    let mut wanted = Mode::Zen;
    let mut shots: Vec<(String, f64)> = vec![("7-bubble-pop-start".into(), 0.4)];
    let mut was_playing = false;
    let mut round_start = 0.0;
    let mut mid_shot = false;
    let mut popped_before = 0;
    let mut finished = 0;
    let mut most_on_screen = 0;
    while now < 200.0 && finished < 2 {
        bot.step(&game, wanted);
        let input = frame(now, vec![bot.cursor()], vec![bot.hand()]);
        let mut out = Out::default();
        game.update(&input, w, h, &mut out);
        rec.hear(out);

        let playing = game.button(wanted).is_none();
        let (popped, chain, score) = game.progress();
        if playing && !was_playing {
            (round_start, mid_shot, popped_before) = (now, false, 0);
        }
        // A picture of play: just after a pop, a third of the way in.
        if playing && !mid_shot && now - round_start > 20.0 && popped > popped_before {
            mid_shot = true;
            let name = if game.mode() == Mode::Zen { "8-bubble-pop-zen" } else { "9-bubble-pop-color-match" };
            shots.push((name.into(), now + 0.1));
        }
        popped_before = popped;
        most_on_screen = most_on_screen.max(game.targets().len());
        if was_playing && !playing {
            println!(
                "  {:?} round over: score {score}, {popped} bubbles popped, {} floated away, best chain {chain}",
                game.mode(),
                game.missed()
            );
            if popped < 20 {
                return Err(format!("Bubble Pop {:?}: the scripted hand popped only {popped} bubbles.", game.mode()));
            }
            println!("  most bubbles on screen at once: {most_on_screen}");
            most_on_screen = 0;
            finished += 1;
            if finished == 1 {
                shots.push(("10-bubble-pop-results".into(), now + 0.6));
                rec.save_sound("bubble-pop-zen")?;
            } else {
                rec.save_sound("bubble-pop-color-match")?;
            }
            wanted = Mode::ColorMatch;
        }
        was_playing = playing;

        let due: Vec<String> = shots.iter().filter(|s| s.1 <= now).map(|s| s.0.clone()).collect();
        shots.retain(|s| s.1 > now);
        for name in due {
            rec.shoot(&name, backdrop, |g| game.render(g, &input))?;
        }
        now += DT as f64;
    }
    if finished < 2 {
        return Err("Bubble Pop: the two rounds never finished.".into());
    }
    Ok(())
}

pub fn run(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let mut rec = Recorder {
        dir,
        renderer: Renderer::offscreen(WIDTH, HEIGHT)?,
        mixer: Mixer::new(SAMPLE_RATE as f32),
        samples: Vec::new(),
        sounds: 0,
        pictures: 0,
    };
    library(&mut rec)?;
    rec.samples.clear();
    rec.sounds = 0;
    blade_rush(&mut rec)?;
    bubble_pop(&mut rec)?;
    println!("{} pictures and 3 sound files in {}", rec.pictures, dir.display());
    Ok(())
}

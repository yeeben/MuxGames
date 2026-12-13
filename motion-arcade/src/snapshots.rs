//! Plays a whole round with a scripted hand and saves pictures of it, with no
//! window and no camera. This is how the game's rules and drawing are checked
//! without a person in front of the Mac:
//!
//!   motion-arcade --snapshots DIR

use std::path::Path;

use crate::blade_rush::{BladeRush, GRAVITY};
use crate::render::{Renderer, Shapes, rgb};
use crate::sdk::{Cursor, Game, Input};

const WIDTH: u32 = 1440;
const HEIGHT: u32 = 900;
const DT: f32 = 1.0 / 120.0;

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
            (self.x, self.y, self.visible) = (x + 140.0, y + 22.0, true);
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

pub fn run(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let mut renderer = Renderer::offscreen(WIDTH, HEIGHT)?;
    let mut game = BladeRush::new(None, 20261212);
    let mut bot = Bot { x: 0.0, y: 0.0, visible: false, path: Vec::new(), rest_until: 0.0 };
    let (w, h) = (WIDTH as f32, HEIGHT as f32);

    let mut now = 0.0f64;
    let mut shots: Vec<(String, f64)> = vec![("1-start".into(), 0.5)];
    let (mut first_slice, mut first_combo, mut first_hurt, mut over) = (false, false, false, false);
    let mut taken = 0;

    while now < 90.0 {
        bot.step(&game, now);
        let input = Input {
            now,
            dt: DT,
            cursors: if bot.visible { vec![Cursor { id: 1, x: bot.x, y: bot.y }] } else { Vec::new() },
            confirm: false,
            fps: 120.0,
            latency_ms: 85.0,
        };
        game.update(&input, w, h);

        // Queue a picture shortly after each kind of moment first happens.
        let (sliced, combos, lives, score) = game.progress();
        let playing = game.button().is_none();
        if playing && sliced > 0 && !first_slice {
            first_slice = true;
            shots.push(("2-first-slice".into(), now + 0.1));
            shots.push(("3-mid-round".into(), now + 24.0));
        }
        if playing && combos > 0 && !first_combo {
            first_combo = true;
            shots.push(("4-combo".into(), now + 0.2));
        }
        if playing && lives < 3 && !first_hurt {
            first_hurt = true;
            shots.push(("5-hazard-hit".into(), now + 0.05));
        }
        if first_slice && !playing && !over {
            over = true;
            shots.push(("6-results".into(), now + 0.55));
            println!("Round over: score {score}, {sliced} fruit sliced, {combos} combos, {lives} lives left");
        }

        let due: Vec<String> = shots.iter().filter(|s| s.1 <= now).map(|s| s.0.clone()).collect();
        shots.retain(|s| s.1 > now);
        for name in due {
            let mut g = Shapes::new(w, h);
            // Stand-in for the dimmed camera feed.
            g.rect(0.0, 0.0, w, h, rgb(0x15181D, 1.0));
            game.render(&mut g, &input);
            let pixels = renderer.draw_offscreen(&g)?;
            save_bmp(&dir.join(format!("{name}.bmp")), &pixels)?;
            println!("Saved {name}.bmp at {now:.2} s");
            taken += 1;
        }
        if over && shots.is_empty() {
            break;
        }
        now += DT as f64;
    }

    if !first_slice {
        return Err("The scripted hand never sliced a fruit.".into());
    }
    if !over {
        return Err("The round never ended.".into());
    }
    println!("{taken} pictures in {}", dir.display());
    Ok(())
}

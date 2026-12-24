//! Plays scripted rounds of every built-in game with stand-in hands and
//! saves pictures and sound, with no window, camera or sound card. This is
//! how the games' rules, drawing and sound are checked without a person in
//! front of the Mac:
//!
//!   arcade-check DIR
//!
//! The games are linked straight in here, so the stand-in hands can see where
//! the fruit is. To check the packages the app really loads, add the folder
//! they were packed into:
//!
//!   arcade-check DIR --packages target/games

use std::path::{Path, PathBuf};

use arcade_sdk::steps::runner;
use arcade_sdk::{Body, Cursor, Game, Gesture, HandPose, Input, Level, Out, Shapes, distance_to_stretch, rgb};
use blade_rush::BladeRush;
use bubble_pop::{BubblePop, Mode};
use catch::{Catch, What};
use goalie::Goalie;
use volleyball::Volleyball;
use whack_a_mole::WhackAMole;
use pose_match::{AT_REST, PoseMatch, body_in_pose};
use dodge::{Dodge, Kind, Obstacle, standing_body};
use hurdles::Hurdles;
use balloon_pump::BalloonPump;
use chop_chop::{ChopChop, Chopper};
use drum_roll::{DrumRoll, Drummer};
use hippo_chomp::{Chomper, HippoChomp};
use jump_rope::{Hopper, JumpRope};
use open_wide::{Muncher, OpenWide};
use red_light::{Dancer, Light, RedLight};
use motion_arcade::app::entries;
use motion_arcade::audio::{Mixer, write_wav};
use motion_arcade::library::{Entry, Library};
use motion_arcade::packages::{Packages, State};
use motion_arcade::pause::{Pauser, Step};
use motion_arcade::players::Headcount;
use motion_arcade::render::Renderer;

const WIDTH: u32 = 1440;
const HEIGHT: u32 = 900;
const DT: f32 = 1.0 / 120.0;
const SAMPLE_RATE: u32 = 48000;

/// How fast the stand-in hand swipes, in pixels per second.
const SWIPE_SPEED: f32 = 3000.0;

/// How a stand-in player presses a button: with a mouse click, two seconds
/// after the button appears, so the screen it is on can be pictured first.
/// Nothing a hand does presses a button.
#[derive(Default)]
struct Press {
    button: Option<(f32, f32)>,
    frames: u32,
}

impl Press {
    /// The click to make this frame, if it is time, on the button at `button`.
    fn click(&mut self, button: (f32, f32)) -> Option<(f32, f32)> {
        if self.button != Some(button) {
            (self.button, self.frames) = (Some(button), 0);
        }
        self.frames += 1;
        (self.frames as f32 * DT >= 2.0).then_some(button)
    }

    fn done(&mut self) {
        self.button = None;
    }
}

/// Lets a start or results screen stand for a moment before its picture,
/// so that it has placed its buttons.
fn settle<G: Game + ?Sized>(game: &mut G, input: &mut Input, w: f32, h: f32) {
    for _ in 0..(0.2 / DT) as usize {
        input.now += DT as f64;
        game.update(input, w, h, &mut Out::default());
    }
}

/// A stand-in player for Blade Rush. It clicks buttons to press them, swipes
/// through as many fruit as it can in one go, and steers clear of spike balls.
/// Between swipes its hand is out of view, as a real hand often is.
struct Bot {
    x: f32,
    y: f32,
    visible: bool,
    press: Press,
    /// A mouse click to make this frame.
    click: Option<(f32, f32)>,
    /// The swipe in progress: points still to pass through, in order.
    path: Vec<(f32, f32)>,
    rest_until: f64,
}

impl Bot {
    /// A swipe through the given fruit, left to right, or `None` if it would
    /// pass too close to a spike ball.
    fn plan(fruit: &[(f32, f32, f32, f32, bool)], hazards: &[(f32, f32, f32, f32, bool)]) -> Option<Vec<(f32, f32)>> {
        let gravity = BladeRush::gravity(level()) * HEIGHT as f32;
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
        if let Some(button) = game.button() {
            self.click = self.press.click(button);
            self.visible = false;
            self.path.clear();
            return;
        }
        self.press.done();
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
    press: Press,
    /// A mouse click to make this frame.
    click: Option<(f32, f32)>,
}

impl PopBot {
    fn step(&mut self, game: &BubblePop, wanted: Mode) {
        if let Some(button) = game.button(wanted) {
            self.click = self.press.click(button);
            self.gesture = Gesture::None;
            return;
        }
        self.press.done();
        let nearest = game
            .targets()
            .into_iter()
            // Like a person, it leaves bubbles alone until they are well in view.
            .filter(|t| t.1 < HEIGHT as f32 * 0.72)
            .min_by(|a, b| (a.0 - self.x).hypot(a.1 - self.y).total_cmp(&(b.0 - self.x).hypot(b.1 - self.y)));
        let Some((x, y, _, tint)) = nearest else { return };
        if game.mode() == Mode::ColorMatch {
            self.gesture = match tint {
                bubble_pop::Tint::Blue => Gesture::Pinch,
                bubble_pop::Tint::Pink => Gesture::OpenPalm,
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
            size: 60.0,
            player: 0,
        }
    }

    fn cursor(&self) -> Cursor {
        Cursor { player: 0, id: 1, x: self.x - 22.0, y: self.y - 70.0 }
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
    /// While set, no pictures or sound files are written: the rounds played
    /// again on other levels would only write over Normal's.
    quiet: bool,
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
        if self.quiet {
            return Ok(());
        }
        let (w, h) = (WIDTH as f32, HEIGHT as f32);
        let mut g = Shapes::new(w, h);
        g.rect(0.0, 0.0, w, h, rgb(backdrop, 1.0));
        draw(&mut g);
        // Once, the first two pictures of a run came back as one flat colour
        // though the same shapes drew properly on the next run. So a flat
        // picture is drawn again, and fails the check if it stays flat.
        let flat = |pixels: &[u8]| pixels.chunks_exact(4).all(|p| p == &pixels[..4]);
        let mut pixels = self.renderer.draw_offscreen(&g)?;
        for _ in 0..2 {
            if !flat(&pixels) {
                break;
            }
            println!("  {name}: the picture came back blank; drawing it again");
            pixels = self.renderer.draw_offscreen(&g)?;
        }
        if flat(&pixels) {
            return Err(format!("{name}: the picture is one flat colour."));
        }
        save_bmp(&self.dir.join(format!("{name}.bmp")), &pixels)?;
        println!("  saved {name}.bmp");
        self.pictures += 1;
        Ok(())
    }

    /// Writes the sound recorded so far to a WAV file and starts afresh.
    /// Fails if it was silent or clipped.
    fn save_sound(&mut self, name: &str) -> Result<(), String> {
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

thread_local! {
    /// The difficulty the scripted rounds are being played at.
    static LEVEL: std::cell::Cell<Level> = const { std::cell::Cell::new(Level::Normal) };
}

fn level() -> Level {
    LEVEL.with(|level| level.get())
}

/// True on Normal, which the stand-in hands were written for: there a round
/// is held to what they are known to manage. On the other levels they only
/// have to score and the round has to end.
fn strict() -> bool {
    level() == Level::Normal
}

fn frame(now: f64, cursors: Vec<Cursor>, hands: Vec<HandPose>) -> Input {
    Input { now, dt: DT, cursors, hands, confirm: false, typed: None, fps: 120.0, latency_ms: 85.0, level: level(), ..Default::default() }
}

/// The library's cards for the built-in games, linked in.
fn built_in_entries() -> Vec<Entry> {
    let entry = |title: &str, tagline: &str, cover: fn(&mut Shapes, f32, f32, f32)| Entry {
        title: title.into(),
        tagline: tagline.into(),
        scores: Vec::new(),
        players: (1, if ["Pose Match", "Dodge", "Open Wide", "Jump Rope", "Hurdles", "Balloon Pump", "Hippo Chomp", "Red Light Green Light"].contains(&title) { 4 } else { 2 }),
        cover: Some(Box::new(cover)),
        problem: None,
    };
    vec![
        entry("Blade Rush", "Sweep a hand through fruit", blade_rush::cover),
        entry("Bubble Pop", "Pop bubbles with your hands", bubble_pop::cover),
        entry("Volleyball", "Keep the balls up with your palms", volleyball::cover),
        entry("Catch", "Catch fruit in a basket", catch::cover),
        entry("Goalie", "Block shots with both hands", goalie::cover),
        entry("Whack-a-Mole", "Bop the moles as they pop up", whack_a_mole::cover),
        entry("Pose Match", "Copy the pose before anyone else", pose_match::cover),
        entry("Dodge", "Duck and dodge what comes at you", dodge::cover),
        entry("Open Wide", "Catch falling food in your mouth", open_wide::cover),
        entry("Jump Rope", "Jump every time the rope comes round", jump_rope::cover),
        entry("Hurdles", "Jump the hurdles in your lane", hurdles::cover),
        entry("Chop Chop", "Chop carrots as fast as you can", chop_chop::cover),
        entry("Balloon Pump", "Run on the spot to pump up your balloon", balloon_pump::cover),
        entry("Drum Roll", "Pound the drums as fast as you can", drum_roll::cover),
        entry("Hippo Chomp", "Chomp fruit with your arms as the jaws", hippo_chomp::cover),
        entry("Red Light Green Light", "Shake on green, freeze on red", red_light::cover),
    ]
}

fn library(rec: &mut Recorder) -> Result<(), String> {
    println!("Library");
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let mut library = Library::new(built_in_entries(), false);
    library.update(&frame(0.0, Vec::new(), Vec::new()), w, h, &mut Out::default());
    let input = frame(0.0, Vec::new(), Vec::new());
    rec.shoot("0-library", 0x15181D, |g| library.render(g, &input, "ON"))?;

    // Hands choose nothing here. One resting on a card, on NEXT and on a
    // difficulty for five seconds each must pick no game, turn no page and
    // leave the difficulty alone.
    let next = library.next_button().ok_or("The library has only one page for sixteen games.")?;
    let mut now = 0.0f64;
    for (x, y) in [library.card(1), next, library.level_button(Level::Advanced)] {
        for _ in 0..(5.0 / DT) as usize {
            now += DT as f64;
            let input = frame(now, vec![Cursor { player: 0, id: 1, x, y }], Vec::new());
            let mut out = Out::default();
            let chosen = library.update(&input, w, h, &mut out);
            if chosen.is_some() || library.page() != 0 || library.level() != Level::Kids || !out.sounds.is_empty() {
                return Err(format!("A hand resting on the library at ({x:.0}, {y:.0}) chose something."));
            }
        }
    }
    println!("  a hand resting on a card, on NEXT and on a difficulty chose nothing");

    // A click on the second card chooses it.
    let click = |now: f64, at: (f32, f32)| Input { click: Some(at), mouse: Some(at), ..frame(now, Vec::new(), Vec::new()) };
    let mut out = Out::default();
    let chosen = library.update(&click(now + DT as f64, library.card(1)), w, h, &mut out);
    rec.hear(out);
    if chosen != Some(1) {
        return Err(format!("A click on the second card, Bubble Pop, chose {chosen:?}."));
    }

    // Six games fit on a page. Click NEXT, then pick the first card on the
    // second page by its key.
    now += 1.0;
    let turn = click(now, next);
    library.update(&turn, w, h, &mut Out::default());
    if library.page() != 1 {
        return Err("A click on NEXT did not turn the library's page.".into());
    }
    library.update(&Input { mouse: Some(next), ..frame(now + DT as f64, Vec::new(), Vec::new()) }, w, h, &mut Out::default());
    rec.shoot("54-library-page-2", 0x15181D, |g| library.render(g, &turn, "ON"))?;
    let mut input = frame(now + 2.0 * DT as f64, Vec::new(), Vec::new());
    input.typed = Some('1');
    let chosen = library.update(&input, w, h, &mut Out::default());
    if chosen != Some(6) {
        return Err(format!("Key 1 on the second page chose {chosen:?}, not the seventh game."));
    }

    // The difficulty: the library opens on Kids. A click on NORMAL chooses
    // that, and the cards then show the best scores at that level.
    let mut library = Library::new(built_in_entries(), false);
    library.update(&frame(0.0, Vec::new(), Vec::new()), w, h, &mut Out::default());
    if library.level() != Level::Kids {
        return Err(format!("With no level saved the library opened on {:?}, not Kids.", library.level()));
    }
    let input = click(DT as f64, library.level_button(Level::Normal));
    if library.update(&input, w, h, &mut Out::default()).is_some() {
        return Err("A click on NORMAL chose a game.".into());
    }
    if library.level() != Level::Normal {
        return Err("A click on NORMAL did not choose it.".into());
    }
    println!("  the library opened on KIDS, and a click on NORMAL chose it");
    let now = DT as f64;
    rec.shoot("61-library-normal", 0x15181D, |g| library.render(g, &input, "ON"))?;
    // The D key goes on to the next level, and a click picks one outright.
    let mut key = frame(now + DT as f64, Vec::new(), Vec::new());
    key.typed = Some('d');
    library.update(&key, w, h, &mut Out::default());
    let mut click = frame(now + 2.0 * DT as f64, Vec::new(), Vec::new());
    click.click = Some(library.level_button(Level::Kids));
    let after_key = library.level();
    library.update(&click, w, h, &mut Out::default());
    if (after_key, library.level()) != (Level::Advanced, Level::Kids) {
        return Err(format!("The D key then a click on KIDS gave {after_key:?} then {:?}.", library.level()));
    }

    // A click works on a screen's very first frames, with no waiting.
    let mut library = Library::new(built_in_entries(), false);
    library.update(&frame(0.0, Vec::new(), Vec::new()), w, h, &mut Out::default());
    let mut click = frame(DT as f64, Vec::new(), Vec::new());
    click.click = library.next_button();
    library.update(&click, w, h, &mut Out::default());
    if library.page() != 1 {
        return Err("A mouse click on NEXT did not turn the library's page.".into());
    }
    library.update(&frame(2.0 * DT as f64, Vec::new(), Vec::new()), w, h, &mut Out::default());
    let mut click = frame(3.0 * DT as f64, Vec::new(), Vec::new());
    click.click = Some(library.card(7));
    let chosen = library.update(&click, w, h, &mut Out::default());
    if chosen != Some(7) {
        return Err(format!("A mouse click on the eighth game's card chose {chosen:?}."));
    }
    println!("  a mouse click turns the page and chooses a game");
    Ok(())
}

/// Every fruit, whole and cut, so new drawings can be looked at.
fn fruit_sheet(rec: &mut Recorder) -> Result<(), String> {
    use arcade_sdk::fruit::{self, Kind};
    let kinds: Vec<Kind> = Kind::FRUIT.iter().copied().chain([Kind::Hazard]).collect();
    rec.shoot("60-fruit", 0x1B222C, |g| {
        let (w, h) = (g.w, g.h);
        let per_row = 6;
        let step = w / (per_row as f32 + 0.5);
        for (i, &kind) in kinds.iter().enumerate() {
            let (col, row) = (i % per_row, i / per_row);
            let x = step * (col as f32 + 0.75);
            let y = h * 0.18 + row as f32 * h * 0.42;
            let r = kind.radius() * h * 1.3;
            fruit::draw(g, kind, x, y, r, 0.0, false);
            fruit::draw(g, kind, x, y + h * 0.2, r, 0.0, true);
        }
    })?;
    Ok(())
}

/// A stand-in person for Dodge: where they stand, and how long after an
/// obstacle first shows they move out of its way (`None` for someone who
/// never moves).
struct Dodger {
    home: f32,
    react: Option<f32>,
    /// How far they have stepped aside, and ducked.
    moved: (f32, f32),
}

impl Dodger {
    /// Moves for one frame: clear of every rock they have noticed that is
    /// still above their head, keeping within a long stride of their place,
    /// and down under any bar.
    fn step(&mut self, obstacles: &[Obstacle], size: f32, head: f32) {
        let Some(react) = self.react else { return };
        let warned = |o: &Obstacle| {
            let warning = if o.kind == Kind::Rock { dodge::ROCK_WARNING } else { dodge::BAR_WARNING };
            warning - o.warning + o.moving >= react
        };
        let rocks: Vec<f32> = obstacles.iter().filter(|o| o.kind == Kind::Rock && warned(o) && o.y < head).map(|o| o.x).collect();
        let (now, gap) = (self.home + self.moved.0, 1.6 * size);
        let mut spots = vec![self.home, now];
        rocks.iter().for_each(|&r| spots.extend([r - gap, r + gap]));
        let x = spots
            .into_iter()
            .filter(|&x| x > 80.0 && x < WIDTH as f32 - 80.0 && (x - self.home).abs() <= 3.0 * size)
            .filter(|&x| rocks.iter().all(|&r| (x - r).abs() >= gap - 1.0))
            .min_by(|a, b| (a - now).abs().total_cmp(&(b - now).abs()))
            .unwrap_or(now);
        let duck = if obstacles.iter().any(|o| o.kind == Kind::Bar && warned(o)) { 0.9 * size } else { 0.0 };
        let reach = 6.0 * size * DT;
        self.moved.0 += (x - self.home - self.moved.0).clamp(-reach, reach);
        self.moved.1 += (duck - self.moved.1).clamp(-reach, reach);
    }
}

/// Plays a round of Dodge with stand-in bodies, saving pictures named from
/// `names`: the start screen, play with a bar flying, and the results.
fn dodge_round(rec: &mut Recorder, seed: u64, people: &mut [Dodger], names: [&str; 3]) -> Result<Dodge, String> {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let size = if people.len() > 1 { h * 0.16 } else { h * 0.2 };
    let neck = h * 0.4;
    let bodies = |people: &[Dodger]| -> Vec<Body> {
        people.iter().enumerate().map(|(i, p)| standing_body(i as u32 + 1, p.home + p.moved.0, neck, size, p.moved.1)).collect()
    };
    let mut game = Dodge::new(false, seed);
    let mut input = frame(0.0, Vec::new(), Vec::new());
    input.bodies = bodies(people);
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    rec.shoot(names[0], 0x1B222C, |g| game.render(g, &input))?;
    input.confirm = true;
    game.update(&input, w, h, &mut Out::default());

    let (mut now, mut shot) = (0.0f64, false);
    while game.in_play() {
        now += DT as f64;
        if now > 120.0 {
            return Err("Dodge: the round never ended.".into());
        }
        for person in people.iter_mut() {
            person.step(game.obstacles(), size, neck - 0.4 * size);
        }
        let mut input = frame(now, Vec::new(), Vec::new());
        input.bodies = bodies(people);
        let mut out = Out::default();
        game.update(&input, w, h, &mut out);
        rec.hear(out);
        // A bar halfway across, with something else on the way.
        let bar = game.obstacles().iter().any(|o| o.kind == Kind::Bar && o.warning == 0.0 && o.moving > o.crossing * 0.35);
        if bar && game.obstacles().len() >= 2 && !shot && game.clock() > 15.0 {
            shot = true;
            rec.shoot(names[1], 0x1B222C, |g| game.render(g, &input))?;
        }
    }
    if !shot && strict() {
        return Err("Dodge: no bar flew while another obstacle was coming.".into());
    }
    let mut input = frame(now + DT as f64, Vec::new(), Vec::new());
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    rec.shoot(names[2], 0x1B222C, |g| game.render(g, &input))?;
    Ok(game)
}

/// Dodge: one person who dodges well, then a quick one, one who never moves
/// and a slow one.
fn dodge(rec: &mut Recorder) -> Result<(), String> {
    println!("dodge");
    let w = WIDTH as f32;
    let mut solo = [Dodger { home: w * 0.45, react: Some(0.25), moved: (0.0, 0.0) }];
    let game = dodge_round(rec, 20261227, &mut solo, ["55-dodge-start", "56-dodge", "57-dodge-results"])?;
    let (score, dodged, hits, lives) = game.standings().first().copied().ok_or("Dodge: the stand-in never became a player.")?;
    println!("  round over: score {score}, {dodged} dodged, {hits} hits, {lives} lives left");
    if if strict() { lives == 0 || dodged < 30 } else { dodged < 5 } {
        return Err(format!("Dodge: a quick dodger dodged {dodged} and has {lives} lives left."));
    }
    rec.save_sound("dodge")?;

    println!("dodge, three people");
    let mut group = [
        Dodger { home: w * 0.14, react: Some(0.15), moved: (0.0, 0.0) },
        Dodger { home: w * 0.5, react: None, moved: (0.0, 0.0) },
        Dodger { home: w * 0.86, react: Some(1.0), moved: (0.0, 0.0) },
    ];
    let game = dodge_round(rec, 20261228, &mut group, ["58-dodge-group-start", "58-dodge-group", "59-dodge-group-results"])?;
    let s = game.standings();
    let line: Vec<String> = s.iter().enumerate().map(|(i, p)| format!("player {} {} ({} dodged, {} hits)", i + 1, p.0, p.1, p.2)).collect();
    println!("  round over: {}", line.join(", "));
    if strict() && (s.len() != 3 || !(s[0].0 > s[2].0 && s[2].0 > s[1].0) || s[1].3 != 0) {
        return Err(format!("Dodge: the quickest should win and the one who never moves be out; got {s:?}."));
    }
    Ok(())
}

/// A stand-in face on the backdrop, where the camera picture would show a
/// real one, so the pictures can be read.
fn draw_face(g: &mut Shapes, face: &arcade_sdk::Face) {
    let (x, y, r) = (face.center.0, face.center.1, face.radius);
    g.ellipse(x, y, r * 0.8, r, 0.0, rgb(0xC9A27E, 1.0));
    for side in [-1.0, 1.0] {
        g.circle(x + side * r * 0.3, y - r * 0.2, r * 0.08, rgb(0x2B2B33, 1.0));
    }
    let gap = (face.open * face.mouth_width).max(r * 0.05);
    g.ellipse(face.mouth.0, face.mouth.1, face.mouth_width / 2.0, gap / 2.0 + r * 0.03, 0.0, rgb(0x5A1F26, 1.0));
}

/// A stand-in body on the backdrop, as a stick figure.
fn draw_body(g: &mut Shapes, body: &Body) {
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

/// Plays a round of Open Wide with stand-in faces, saving pictures named
/// from `names`: the start screen, play with something gross on the way
/// down, and the results.
fn open_wide_round(rec: &mut Recorder, seed: u64, people: &mut [Muncher], names: [&str; 3]) -> Result<OpenWide, String> {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let backdrop = 0x2A313C;
    let faces = |people: &[Muncher]| people.iter().enumerate().map(|(i, p)| p.face(i as u32 + 1)).collect::<Vec<_>>();
    let mut game = OpenWide::new(false, seed);
    let mut input = frame(0.0, Vec::new(), Vec::new());
    input.faces = faces(people);
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    rec.shoot(names[0], backdrop, |g| {
        input.faces.iter().for_each(|face| draw_face(g, face));
        game.render(g, &input)
    })?;
    input.confirm = true;
    game.update(&input, w, h, &mut Out::default());

    let (mut now, mut shot) = (0.0f64, false);
    while game.in_play() {
        now += DT as f64;
        if now > 120.0 {
            return Err("Open Wide: the round never ended.".into());
        }
        people.iter_mut().for_each(|p| p.step(game.things(), level(), DT));
        let mut input = frame(now, Vec::new(), Vec::new());
        input.faces = faces(people);
        let mut out = Out::default();
        game.update(&input, w, h, &mut out);
        rec.hear(out);
        // Food nearly in an open mouth, with something gross in the air too.
        let mouth = Muncher::Y + Muncher::RADIUS * 0.45;
        let things = game.things();
        let nearly = things.iter().any(|t| !t.kind.is_gross() && t.y > mouth - 150.0 && t.y < mouth - 60.0);
        let gross = things.iter().any(|t| t.kind.is_gross() && t.y > 60.0 && t.y < h * 0.85);
        if nearly && gross && things.len() > people.len() && people.iter().any(|p| p.open > 0.3) && !shot && game.clock() > 8.0 {
            shot = true;
            rec.shoot(names[1], backdrop, |g| {
                input.faces.iter().for_each(|face| draw_face(g, face));
                game.render(g, &input)
            })?;
        }
    }
    if !shot && strict() {
        return Err("Open Wide: there was never food by an open mouth with something gross in the air.".into());
    }
    let mut input = frame(now + DT as f64, Vec::new(), Vec::new());
    input.faces = faces(people);
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    rec.shoot(names[2], 0x1B222C, |g| game.render(g, &input))?;
    Ok(game)
}

/// Open Wide: one quick eater who leaves the gross things alone, then three
/// people: a quick fussy one, one who eats everything, and a slow one.
fn open_wide(rec: &mut Recorder) -> Result<(), String> {
    println!("open-wide");
    let w = WIDTH as f32;
    let mut solo = [Muncher::new(w * 0.5, 500.0, true)];
    let game = open_wide_round(rec, 20270101, &mut solo, ["65-open-wide-start", "66-open-wide", "67-open-wide-results"])?;
    let (score, eaten, gross, best) = game.standings().first().copied().ok_or("Open Wide: the stand-in never became a player.")?;
    println!("  round over: score {score}, {eaten} eaten, {gross} gross things eaten, best run {best}");
    if if strict() { eaten < 15 || gross > 0 } else { eaten == 0 } {
        return Err(format!("Open Wide: a quick fussy eater ate {eaten} and {gross} gross things."));
    }
    rec.save_sound("open-wide")?;

    println!("open-wide, three people");
    let mut group = [Muncher::new(w * 0.2, 500.0, true), Muncher::new(w * 0.5, 500.0, false), Muncher::new(w * 0.8, 90.0, true)];
    let game = open_wide_round(rec, 20270102, &mut group, ["68-open-wide-group-start", "69-open-wide-group", "70-open-wide-group-results"])?;
    let s = game.standings();
    let line: Vec<String> = s.iter().enumerate().map(|(i, p)| format!("player {} {} ({} eaten, {} gross)", i + 1, p.0, p.1, p.2)).collect();
    println!("  round over: {}", line.join(", "));
    if strict() && (s.len() != 3 || !(s[0].0 > s[1].0 && s[0].0 > s[2].0) || s[0].2 != 0 || s[1].2 < 3 || s[2].1 == 0) {
        return Err(format!("Open Wide: the quick fussy eater should win and the greedy one eat gross things; got {s:?}."));
    }
    Ok(())
}

/// Plays a round of Jump Rope with stand-in bodies, saving pictures named
/// from `names`: the start screen, play with the rope at the floor, and the
/// results. Anyone with a time in `tires` stops jumping then.
fn jump_rope_round(rec: &mut Recorder, people: &mut [Hopper], tires: &[Option<f32>], names: [&str; 3]) -> Result<JumpRope, String> {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let backdrop = 0x2A313C;
    let mut game = JumpRope::new(false, 1);
    let mut input = frame(0.0, Vec::new(), Vec::new());
    input.bodies = people.iter_mut().enumerate().map(|(i, p)| p.step(i as u32 + 1, None, DT)).collect();
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    rec.shoot(names[0], backdrop, |g| {
        input.bodies.iter().for_each(|body| draw_body(g, body));
        game.render(g, &input)
    })?;
    input.confirm = true;
    game.update(&input, w, h, &mut Out::default());

    let (mut now, mut shot) = (0.0f64, false);
    while game.in_play() {
        now += DT as f64;
        if now > 150.0 {
            return Err("Jump Rope: the round never ended.".into());
        }
        let until = game.rope().map(|rope| rope.0);
        for (person, tires) in people.iter_mut().zip(tires) {
            person.jumps &= tires.is_none_or(|at| game.clock() < at);
        }
        let mut input = frame(now, Vec::new(), Vec::new());
        input.bodies = people.iter_mut().enumerate().map(|(i, p)| p.step(i as u32 + 1, until, DT)).collect();
        let mut out = Out::default();
        game.update(&input, w, h, &mut out);
        rec.hear(out);
        if until.is_some_and(|until| until < 0.05) && !shot && game.clock() > 9.0 {
            shot = true;
            rec.shoot(names[1], backdrop, |g| {
                input.bodies.iter().for_each(|body| draw_body(g, body));
                game.render(g, &input)
            })?;
        }
    }
    if !shot && strict() {
        return Err("Jump Rope: the round was over before the picture.".into());
    }
    let mut input = frame(now + DT as f64, Vec::new(), Vec::new());
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    rec.shoot(names[2], 0x1B222C, |g| game.render(g, &input))?;
    Ok(game)
}

/// Jump Rope: one person who jumps every turn, then three: one who jumps
/// every turn, one who never jumps, and one who stops after 25 seconds.
fn jump_rope(rec: &mut Recorder) -> Result<(), String> {
    println!("jump-rope");
    let w = WIDTH as f32;
    let mut solo = [Hopper::new(w * 0.5, true, 0.0)];
    let game = jump_rope_round(rec, &mut solo, &[None], ["71-jump-rope-start", "72-jump-rope", "73-jump-rope-results"])?;
    let (jumps, trips, lives, best) = game.standings().first().copied().ok_or("Jump Rope: the stand-in never became a player.")?;
    println!("  round over after {:.0} s: {jumps} jumps, {trips} trips, {lives} lives left, best run {best}", game.clock());
    if if strict() { jumps < 90 || trips > 0 } else { jumps < 5 } {
        return Err(format!("Jump Rope: someone who jumps every turn made {jumps} jumps and tripped {trips} times."));
    }
    rec.save_sound("jump-rope")?;

    println!("jump-rope, three people");
    let mut group = [Hopper::new(w * 0.22, true, 0.0), Hopper::new(w * 0.5, false, 0.0), Hopper::new(w * 0.78, true, 0.0)];
    let game = jump_rope_round(rec, &mut group, &[None, None, Some(25.0)], ["74-jump-rope-group-start", "75-jump-rope-group", "76-jump-rope-group-results"])?;
    let s = game.standings();
    let line: Vec<String> = s.iter().enumerate().map(|(i, p)| format!("player {} {} jumps ({} trips, {} lives left)", i + 1, p.0, p.1, p.2)).collect();
    println!("  round over: {}", line.join(", "));
    if strict() && (s.len() != 3 || !(s[0].0 > s[2].0 && s[2].0 > s[1].0) || s[1].2 != 0 || s[2].2 != 0 || s[0].1 != 0) {
        return Err(format!("Jump Rope: the one who never stops should win and the other two be out; got {s:?}."));
    }
    Ok(())
}

/// Plays a round of Hurdles with stand-in bodies, saving pictures named
/// from `names`: the start screen, play with runners at a hurdle, and the
/// results. Each person skips every hurdle whose number divides by their
/// entry in `skips` (0 for none).
fn hurdles_round(rec: &mut Recorder, seed: u64, people: &mut [Hopper], skips: &[usize], names: [&str; 3]) -> Result<Hurdles, String> {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let backdrop = 0x2A313C;
    let mut game = Hurdles::new(false, seed);
    let mut input = frame(0.0, Vec::new(), Vec::new());
    input.bodies = people.iter_mut().enumerate().map(|(i, p)| p.step(i as u32 + 1, None, DT)).collect();
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    rec.shoot(names[0], backdrop, |g| {
        input.bodies.iter().for_each(|body| draw_body(g, body));
        game.render(g, &input)
    })?;
    input.confirm = true;
    game.update(&input, w, h, &mut Out::default());

    let (mut now, mut shot) = (0.0f64, false);
    while game.in_play() {
        now += DT as f64;
        if now > 150.0 {
            return Err("Hurdles: the run never ended.".into());
        }
        let until = game.next_hurdle();
        let number = game.passed() + 1;
        let mut input = frame(now, Vec::new(), Vec::new());
        input.bodies = people
            .iter_mut()
            .zip(skips)
            .enumerate()
            .map(|(i, (p, &skip))| p.step(i as u32 + 1, until.filter(|_| skip == 0 || number % skip != 0), DT))
            .collect();
        let mut out = Out::default();
        game.update(&input, w, h, &mut out);
        rec.hear(out);
        if until.is_some_and(|until| until < 0.04) && number >= 8 && number % 6 != 0 && !shot {
            shot = true;
            rec.shoot(names[1], backdrop, |g| {
                input.bodies.iter().for_each(|body| draw_body(g, body));
                game.render(g, &input)
            })?;
        }
    }
    if !shot {
        return Err("Hurdles: the run was over before the picture.".into());
    }
    let mut input = frame(now + DT as f64, Vec::new(), Vec::new());
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    rec.shoot(names[2], 0x1B222C, |g| game.render(g, &input))?;
    Ok(game)
}

/// Hurdles: one person who jumps every hurdle, then three: one who jumps
/// them all, one who never jumps, and one who misses every third.
fn hurdles(rec: &mut Recorder) -> Result<(), String> {
    println!("hurdles");
    let w = WIDTH as f32;
    let mut solo = [Hopper::new(w * 0.5, true, 0.0)];
    let game = hurdles_round(rec, 20270103, &mut solo, &[0], ["77-hurdles-start", "78-hurdles", "79-hurdles-results"])?;
    let (score, cleared, hits, best) = game.standings().first().copied().ok_or("Hurdles: the stand-in never became a player.")?;
    println!("  run over after {:.0} s: score {score}, {cleared} of {} cleared, {hits} hit, best run {best}", game.clock(), game.hurdles());
    if if strict() { cleared as usize != game.hurdles() } else { cleared < 3 } {
        return Err(format!("Hurdles: someone who jumps every hurdle cleared {cleared} of {}.", game.hurdles()));
    }
    rec.save_sound("hurdles")?;

    println!("hurdles, three people");
    let mut group = [Hopper::new(w * 0.22, true, 0.0), Hopper::new(w * 0.5, false, 0.0), Hopper::new(w * 0.78, true, 0.0)];
    let game = hurdles_round(rec, 20270104, &mut group, &[0, 0, 3], ["80-hurdles-group-start", "81-hurdles-group", "82-hurdles-group-results"])?;
    let s = game.standings();
    let line: Vec<String> = s.iter().enumerate().map(|(i, p)| format!("player {} {} ({} cleared, {} hit)", i + 1, p.0, p.1, p.2)).collect();
    println!("  run over: {}", line.join(", "));
    if strict() && (s.len() != 3 || !(s[0].0 > s[2].0 && s[2].0 > s[1].0) || s[1].0 != 0 || s[0].2 != 0) {
        return Err(format!("Hurdles: the clean run should win and the one who never jumps score nothing; got {s:?}."));
    }
    Ok(())
}

/// Chop Chop: two hands chopping, one three times a second and the other a
/// little over twice.
fn chop_chop(rec: &mut Recorder) -> Result<(), String> {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let mut game = ChopChop::new(false, 20270105);
    let choppers = [Chopper::new(w * 0.4, 3.0, 0.2), Chopper::new(w * 0.6, 2.2, 0.2)];
    shell_round(rec, 83, "chop-chop", &mut game, 120, |game, _| (0..2).map(|i| choppers[i].hand(i as u32 + 1, 0, game.clock(), h)).collect())
}

/// Drum Roll: a hand on each drum, the left one hitting four times a second
/// and the right one three.
fn drum_roll(rec: &mut Recorder) -> Result<(), String> {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let mut game = DrumRoll::new(false, 20270108);
    let drummers = [Drummer::new(w * 0.36, 4.0, 0.2), Drummer::new(w * 0.64, 3.0, 0.2)];
    shell_round(rec, 95, "drum-roll", &mut game, 160, |game, _| (0..2).map(|i| drummers[i].hand(i as u32 + 1, 0, game.clock(), h)).collect())
}

/// Plays one round of Balloon Pump with stand-in people, each running on the
/// spot at their own steps a second, and saves three pictures named from
/// `names`: the start screen, the race with the leader's balloon most of the
/// way full, and the results.
fn balloon_pump_round(rec: &mut Recorder, people: &[(f32, f32)], names: [&str; 3]) -> Result<BalloonPump, String> {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let backdrop = 0x2A313C;
    let mut game = BalloonPump::new(false, 1);
    let bodies = |game: &BalloonPump| people.iter().enumerate().map(|(i, &(x, rate))| runner(i as u32 + 1, x, h * 0.36, 140.0, game.clock(), rate)).collect::<Vec<Body>>();
    let mut input = frame(0.0, Vec::new(), Vec::new());
    input.bodies = bodies(&game);
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    rec.shoot(names[0], backdrop, |g| {
        input.bodies.iter().for_each(|body| draw_body(g, body));
        game.render(g, &input)
    })?;
    input.confirm = true;
    game.update(&input, w, h, &mut Out::default());

    let needed = balloon_pump::tuning(level()).pumps;
    let (mut now, mut shot) = (0.0f64, false);
    while game.in_play() {
        now += DT as f64;
        if now > 150.0 {
            return Err("Balloon Pump: the race never ended.".into());
        }
        let mut input = frame(now, Vec::new(), Vec::new());
        input.bodies = bodies(&game);
        let mut out = Out::default();
        game.update(&input, w, h, &mut out);
        rec.hear(out);
        let most = game.standings().iter().map(|s| s.0).max().unwrap_or(0);
        if most * 10 >= needed * 7 && !shot {
            shot = true;
            rec.shoot(names[1], backdrop, |g| {
                input.bodies.iter().for_each(|body| draw_body(g, body));
                game.render(g, &input)
            })?;
        }
    }
    if !shot {
        return Err("Balloon Pump: the race was over before anyone's balloon was most of the way full.".into());
    }
    let mut input = frame(now + DT as f64, Vec::new(), Vec::new());
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    rec.shoot(names[2], 0x1B222C, |g| game.render(g, &input))?;
    Ok(game)
}

/// Balloon Pump: one person running on the spot at three steps a second,
/// then three people at different paces, the quickest on the left.
fn balloon_pump(rec: &mut Recorder) -> Result<(), String> {
    println!("balloon-pump");
    let w = WIDTH as f32;
    let needed = balloon_pump::tuning(level()).pumps;
    let game = balloon_pump_round(rec, &[(w * 0.5, 3.0)], ["89-balloon-pump-start", "90-balloon-pump", "91-balloon-pump-results"])?;
    let (pumps, full_at) = game.standings().first().copied().ok_or("Balloon Pump: the stand-in never became a player.")?;
    println!("  race over after {:.0} s: {pumps} of {needed} steps, a score of {} steps a minute", game.clock(), game.score());
    let Some(full_at) = full_at else { return Err(format!("Balloon Pump: three steps a second filled only {pumps} of {needed}.")) };
    if strict() && ((full_at - needed as f32 / 3.0).abs() > 1.5 || game.score().abs_diff(180) > 12) {
        return Err(format!("Balloon Pump: three steps a second filled the balloon in {full_at:.1} s for a score of {}.", game.score()));
    }
    rec.save_sound("balloon-pump")?;

    println!("balloon-pump, three people");
    let game = balloon_pump_round(rec, &[(w * 0.22, 3.2), (w * 0.5, 2.0), (w * 0.78, 2.6)], ["92-balloon-pump-group-start", "93-balloon-pump-group", "94-balloon-pump-group-results"])?;
    let s = game.standings();
    let line: Vec<String> = s.iter().enumerate().map(|(i, p)| format!("player {} {} steps{}", i + 1, p.0, if p.1.is_some() { " (full)" } else { "" })).collect();
    println!("  race over after {:.0} s: {}", game.clock(), line.join(", "));
    if s.len() != 3 || s[0].1.is_none() || s[1].1.is_some() || s[2].1.is_some() || !(s[2].0 > s[1].0 && s[1].0 > 0) {
        return Err(format!("Balloon Pump: the quickest runner should fill their balloon first and the slowest have the least; got {s:?}."));
    }
    Ok(())
}

/// Plays a round of Hippo Chomp with stand-in people, saving pictures named
/// from `names`: the start screen, a bite, and the results.
fn hippo_chomp_round(rec: &mut Recorder, people: &mut [Chomper], names: [&str; 3]) -> Result<HippoChomp, String> {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let backdrop = 0x2A313C;
    let mut game = HippoChomp::new(false, 20261224);
    let bodies = |people: &[Chomper]| people.iter().enumerate().map(|(i, person)| person.body(i as u32 + 1)).collect::<Vec<Body>>();
    let mut input = frame(0.0, Vec::new(), Vec::new());
    input.bodies = bodies(people);
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    rec.shoot(names[0], backdrop, |g| {
        input.bodies.iter().for_each(|body| draw_body(g, body));
        game.render(g, &input)
    })?;
    input.confirm = true;
    game.update(&input, w, h, &mut Out::default());

    let (mut now, mut shot) = (0.0f64, false);
    while game.in_play() {
        now += DT as f64;
        if now > 150.0 {
            return Err("Hippo Chomp: the round never ended.".into());
        }
        if game.clock() > 0.0 {
            people.iter_mut().for_each(|person| person.step(game.fruit(), DT));
        }
        let mut input = frame(now, Vec::new(), Vec::new());
        input.bodies = bodies(people);
        let mut out = Out::default();
        game.update(&input, w, h, &mut out);
        rec.hear(out);
        // Someone's jaws part of the way shut on a fruit, with more afloat.
        if !shot && game.clock() > 12.0 && game.fruit().len() >= 3 && people.iter().any(Chomper::biting) {
            shot = true;
            rec.shoot(names[1], backdrop, |g| {
                input.bodies.iter().for_each(|body| draw_body(g, body));
                game.render(g, &input)
            })?;
        }
    }
    if !shot {
        return Err("Hippo Chomp: nobody bit at a fruit with three afloat after the first 12 seconds.".into());
    }
    let mut input = frame(now + DT as f64, Vec::new(), Vec::new());
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    rec.shoot(names[2], 0x1B222C, |g| game.render(g, &input))?;
    Ok(game)
}

/// Hippo Chomp: one person whose jaws go to the nearest fruit in reach,
/// then three people: a quick one, one who hardly moves and a middling one.
fn hippo_chomp(rec: &mut Recorder) -> Result<(), String> {
    println!("hippo-chomp");
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let mut solo = [Chomper::new(w * 0.5, h * 0.34, 150.0, 900.0)];
    let game = hippo_chomp_round(rec, &mut solo, ["101-hippo-chomp-start", "102-hippo-chomp", "103-hippo-chomp-results"])?;
    let (eaten, chomps, most) = game.standings().first().copied().ok_or("Hippo Chomp: the stand-in never became a player.")?;
    println!("  round over after {:.0} s: {eaten} fruit eaten in {chomps} chomps, at most {most} in one bite", game.clock());
    if eaten < if strict() { 20 } else { 5 } {
        return Err(format!("Hippo Chomp: the stand-in ate only {eaten} fruit."));
    }
    if chomps < eaten.div_ceil(most.max(1)) {
        return Err(format!("Hippo Chomp: {eaten} fruit eaten in only {chomps} chomps of at most {most}."));
    }
    rec.save_sound("hippo-chomp")?;

    println!("hippo-chomp, three people");
    let mut group = [Chomper::new(w * 0.2, h * 0.36, 120.0, 1100.0), Chomper::new(w * 0.5, h * 0.36, 120.0, 60.0), Chomper::new(w * 0.8, h * 0.36, 120.0, 400.0)];
    let game = hippo_chomp_round(rec, &mut group, ["104-hippo-chomp-group-start", "105-hippo-chomp-group", "106-hippo-chomp-group-results"])?;
    let s = game.standings();
    let line: Vec<String> = s.iter().enumerate().map(|(i, p)| format!("player {} {} fruit", i + 1, p.0)).collect();
    println!("  round over after {:.0} s: {}", game.clock(), line.join(", "));
    // Where fruit is slow, on Kids, even middling jaws get to all of it.
    let in_order = s.len() == 3 && s[0].0 >= s[2].0 && s[2].0 > s[1].0 && (s[0].0 > s[2].0 || !strict());
    if !in_order {
        return Err(format!("Hippo Chomp: the quickest jaws should eat the most and the slowest the least; got {s:?}."));
    }
    Ok(())
}

/// A moment of Red Light Green Light worth a picture.
#[derive(Clone, Copy, PartialEq)]
enum Moment {
    Start,
    /// Shaking on green, a while in.
    Green,
    Amber,
    /// Everyone frozen, and being watched.
    Red,
    /// Someone has just been caught.
    Caught,
    Results,
}

/// Plays a round of Red Light Green Light with stand-in dancers, saving a
/// picture of each moment in `pictures`.
fn red_light_round(rec: &mut Recorder, seed: u64, people: &mut [Dancer], pictures: &[(Moment, &str)]) -> Result<RedLight, String> {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let backdrop = 0x2A313C;
    let mut game = RedLight::new(false, seed);
    let bodies = |people: &[Dancer]| people.iter().enumerate().map(|(i, person)| person.body(i as u32 + 1)).collect::<Vec<Body>>();
    let mut left = pictures.to_vec();
    let mut shoot = |rec: &mut Recorder, moment: Moment, game: &RedLight, input: &Input| match left.iter().position(|(at, _)| *at == moment) {
        // Wait for a camera frame that has everyone's joints.
        Some(at) if input.bodies.iter().all(|body| body.joints.iter().all(Option::is_some)) => rec.shoot(left.remove(at).1, backdrop, |g| {
            input.bodies.iter().for_each(|body| draw_body(g, body));
            game.render(g, input)
        }),
        _ => Ok(()),
    };
    let mut input = frame(0.0, Vec::new(), Vec::new());
    input.bodies = bodies(people);
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    shoot(rec, Moment::Start, &game, &input)?;
    input.confirm = true;
    game.update(&input, w, h, &mut Out::default());

    let (mut now, mut slips, mut since_slip) = (0.0f64, 0, 10.0f32);
    while game.in_play() {
        now += DT as f64;
        if now > 150.0 {
            return Err("Red Light Green Light: the round never ended.".into());
        }
        let (light, shown) = game.light();
        people.iter_mut().for_each(|person| person.step(light, DT));
        let mut input = frame(now, Vec::new(), Vec::new());
        input.bodies = bodies(people);
        let mut out = Out::default();
        game.update(&input, w, h, &mut out);
        rec.hear(out);
        let caught = game.standings().iter().map(|player| player.caught).sum::<u32>();
        since_slip = if caught > slips { 0.0 } else { since_slip + DT };
        slips = caught;
        if since_slip > 0.2 && since_slip < 0.8 {
            shoot(rec, Moment::Caught, &game, &input)?;
        } else if light == Light::Green && shown > 1.6 && game.reds() >= 1 {
            shoot(rec, Moment::Green, &game, &input)?;
        } else if light == Light::Amber && shown > 0.42 && game.clock() > 1.0 {
            shoot(rec, Moment::Amber, &game, &input)?;
        } else if game.watching() && shown > 2.2 && caught == 0 {
            shoot(rec, Moment::Red, &game, &input)?;
        }
    }
    let mut input = frame(now + DT as f64, Vec::new(), Vec::new());
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    shoot(rec, Moment::Results, &game, &input)?;
    if !rec.quiet && !left.is_empty() {
        return Err(format!("Red Light Green Light: the moment for {} never came.", left[0].1));
    }
    Ok(game)
}

/// Red Light Green Light: one lively dancer who freezes on red, one who
/// never does, and then three people: a lively one and a lazy one who both
/// freeze, and one who dances on through every red light. The camera that
/// sees them is late, trembles, and loses joints, as a real one does.
fn red_light(rec: &mut Recorder) -> Result<(), String> {
    println!("red-light");
    rec.samples.clear();
    rec.sounds = 0;
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let t = red_light::tuning(level());
    // Seconds to react to red, and to stop: slower on the easier levels.
    let stops = Some(level().pick((0.85, 0.4), (0.5, 0.3), (0.3, 0.25)));
    let mut solo = [Dancer::new(w * 0.5, h * 0.48, 170.0, 1.1, stops)];
    let pictures = [(Moment::Start, "107-red-light-start"), (Moment::Green, "108-red-light-green"), (Moment::Amber, "109-red-light-amber"), (Moment::Red, "110-red-light-red"), (Moment::Results, "111-red-light-results")];
    let game = red_light_round(rec, 20261225, &mut solo, &pictures)?;
    let player = *game.standings().first().ok_or("Red Light Green Light: the stand-in never became a player.")?;
    println!("  round over after {:.0} s and {} red lights: {} points, caught {} times, {} of {} hearts left", game.clock(), game.reds(), player.score(), player.caught, player.hearts, t.hearts);
    if game.clock() < t.seconds || player.caught > 0 || player.score() < 200 || game.reds() < 4 {
        return Err("Red Light Green Light: someone who dances and freezes should play the whole round, score, and keep every heart.".into());
    }
    rec.save_sound("red-light")?;

    let careful = player.score();
    println!("red-light, someone who never freezes");
    let mut solo = [Dancer::new(w * 0.5, h * 0.48, 170.0, 1.1, None)];
    let game = red_light_round(rec, 20261225, &mut solo, &[(Moment::Caught, "112-red-light-caught")])?;
    let player = *game.standings().first().ok_or("Red Light Green Light: the stand-in never became a player.")?;
    println!("  round over after {:.0} s and {} red lights: {} points, caught {} times, {} of {} hearts left", game.clock(), game.reds(), player.score(), player.caught, player.hearts, t.hearts);
    if player.hearts > 0 || player.caught != game.reds() || (game.clock() < t.seconds) != t.knock_out {
        return Err("Red Light Green Light: someone who never freezes should lose a heart at every red light, and go out only where players do.".into());
    }
    if player.score() >= careful {
        return Err(format!("Red Light Green Light: ignoring the lights scored {} and minding them {careful}.", player.score()));
    }
    rec.samples.clear();
    rec.sounds = 0;

    println!("red-light, three people");
    let mut group = [Dancer::new(w * 0.2, h * 0.5, 130.0, 1.2, stops), Dancer::new(w * 0.5, h * 0.5, 130.0, 0.6, stops), Dancer::new(w * 0.8, h * 0.5, 130.0, 1.0, None)];
    let pictures = [(Moment::Start, "113-red-light-group-start"), (Moment::Green, "114-red-light-group"), (Moment::Caught, "115-red-light-group-caught"), (Moment::Results, "116-red-light-group-results")];
    let game = red_light_round(rec, 20261226, &mut group, &pictures)?;
    let s = game.standings();
    let line: Vec<String> = s.iter().enumerate().map(|(i, p)| format!("player {} {} points ({} caught, {} hearts left)", i + 1, p.score(), p.caught, p.hearts)).collect();
    println!("  round over after {:.0} s: {}", game.clock(), line.join(", "));
    let fair = s.len() == 3 && s[0].score() > s[1].score() && s[1].score() > 0 && s[0].caught == 0 && s[1].caught == 0;
    if !fair || s[2].hearts != 0 || s[2].out_at.is_some() != t.knock_out {
        return Err("Red Light Green Light: the lively dancer should outscore the lazy one, both should keep every heart, and the one who never stops should lose them all.".into());
    }
    Ok(())
}

/// One stand-in person for Pose Match: where they stand, and how long into
/// each pose they take to copy it (`None` for a pose they never get).
struct Poser {
    x: f32,
    ready: fn(usize) -> Option<f32>,
}

/// Plays a round of Pose Match with stand-in bodies. Saves pictures named
/// from `names` (start, mid-round, results) and returns the game when the
/// round is over.
fn pose_round(rec: &mut Recorder, seed: u64, people: &[Poser], names: [&str; 3]) -> Result<PoseMatch, String> {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    // Neck to hips: people further back, to fit more of them in.
    let size = if people.len() > 1 { h * 0.16 } else { h * 0.22 };
    let mut game = PoseMatch::new(false, seed);
    let bodies = |target: Option<pose_match::Limbs>, pose: usize, into: f32| -> Vec<Body> {
        people
            .iter()
            .enumerate()
            .map(|(i, person)| {
                let copying = target.filter(|_| (person.ready)(pose).is_some_and(|ready| into >= ready));
                // A little sway, so the arms are never exactly on the pose.
                let sway = 6.0 * (into * 2.0 + i as f32).sin();
                let limbs = copying.unwrap_or(AT_REST).map(|a| a + sway);
                body_in_pose(i as u32 + 1, person.x, h * 0.4, size, limbs)
            })
            .collect()
    };
    let mut input = frame(0.0, Vec::new(), Vec::new());
    input.bodies = bodies(None, 0, 0.0);
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    rec.shoot(names[0], 0x1B222C, |g| game.render(g, &input))?;
    input.confirm = true;
    game.update(&input, w, h, &mut Out::default());

    let (mut now, mut into, mut pose, mut shot) = (0.0f64, 0.0f32, 0usize, false);
    while game.in_play() {
        now += DT as f64;
        if now > 200.0 {
            return Err("Pose Match: the round never ended.".into());
        }
        if game.pose_number() != pose {
            (pose, into) = (game.pose_number(), 0.0);
        }
        let target = game.target();
        if target.is_some() {
            into += DT;
        }
        let mut input = frame(now, Vec::new(), Vec::new());
        input.bodies = bodies(target, pose, into);
        let mut out = Out::default();
        game.update(&input, w, h, &mut out);
        rec.hear(out);
        // A picture of the first pose that uses the legs.
        let legs = game.pose().is_some_and(|p| p.legs.is_some());
        if legs && !shot && into >= 3.0 && game.pose_number() == pose {
            shot = true;
            rec.shoot(names[1], 0x1B222C, |g| game.render(g, &input))?;
        }
    }
    // One more frame, so the results screen has placed its buttons.
    let mut input = frame(now + DT as f64, Vec::new(), Vec::new());
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    rec.shoot(names[2], 0x1B222C, |g| game.render(g, &input))?;
    Ok(game)
}

/// Pose Match: one person who copies most poses at varying speeds, then
/// three people of different speeds.
fn pose_match(rec: &mut Recorder) -> Result<(), String> {
    println!("pose-match");
    let solo = [Poser { x: WIDTH as f32 * 0.4, ready: |pose| (pose != 5).then_some(1.0 + (pose % 3) as f32 * 2.0) }];
    let game = pose_round(rec, 20261225, &solo, ["48-pose-match-start", "49-pose-match", "50-pose-match-results"])?;
    if !game.uses_legs() {
        return Err("Pose Match: a person whose feet are in view got no leg poses.".into());
    }
    let standings = game.standings();
    let Some(&(score, matched, _)) = standings.first() else {
        return Err("Pose Match: the stand-in person never became a player.".into());
    };
    println!("  round over: score {score}, {matched} of {} poses matched", pose_match::ROUND_POSES);
    if (strict() && matched != pose_match::ROUND_POSES as u32 - 1) || score == 0 {
        return Err(format!("Pose Match: {matched} poses matched for {score} points; expected all but one."));
    }
    rec.save_sound("pose-match")?;

    println!("pose-match, three people");
    let w = WIDTH as f32;
    let group = [
        Poser { x: w * 0.2, ready: |_| Some(0.8) },
        Poser { x: w * 0.42, ready: |_| Some(2.5) },
        Poser { x: w * 0.64, ready: |pose| (pose % 4 != 3).then_some(5.0) },
    ];
    let game = pose_round(rec, 20261226, &group, ["51-pose-match-group-start", "52-pose-match-group", "53-pose-match-group-results"])?;
    let standings = game.standings();
    let line: Vec<String> = standings.iter().enumerate().map(|(i, s)| format!("player {} {} ({} poses, {} first)", i + 1, s.0, s.1, s.2)).collect();
    println!("  round over: {}", line.join(", "));
    let fastest_won = standings.len() == 3 && standings[0].0 > standings[1].0 && standings[1].0 > standings[2].0;
    if strict() && (!fastest_won || standings[0].2 != pose_match::ROUND_POSES as u32) {
        return Err(format!("Pose Match: the quickest person should win every pose and the round; got {standings:?}."));
    }
    Ok(())
}

fn blade_rush(rec: &mut Recorder) -> Result<(), String> {
    println!("Blade Rush");
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let mut game = BladeRush::new(false, 20261212);
    let mut bot = Bot { x: 0.0, y: 0.0, visible: false, press: Press::default(), click: None, path: Vec::new(), rest_until: 0.0 };

    let mut now = 0.0f64;
    let mut shots: Vec<(&str, f64)> = vec![("1-start", 1.5)];
    let (mut first_slice, mut first_combo, mut first_hurt, mut over) = (false, false, false, false);
    while now < 90.0 {
        bot.step(&game, now);
        let cursors = if bot.visible { vec![Cursor { player: 0, id: 1, x: bot.x, y: bot.y }] } else { Vec::new() };
        let mut input = frame(now, cursors, Vec::new());
        input.click = bot.click.take();
        let mut out = Out::default();
        game.update(&input, w, h, &mut out);
        rec.hear(out);

        // Queue a picture shortly after each kind of moment first happens.
        let (sliced, combos, lives, score) = game.progress();
        let playing = game.button().is_none();
        if playing && sliced > 0 && !first_slice {
            first_slice = true;
            shots.push(("2-first-slice", now + 0.04));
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
            shots.push(("6-results", now + 1.5));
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
    let mut bot = PopBot { x: w / 2.0, y: h / 2.0, gesture: Gesture::None, press: Press::default(), click: None };
    // A grey like the mockup's, standing in for the bright camera picture.
    let backdrop = 0x4A5261;

    let mut now = 0.0f64;
    let mut wanted = Mode::Zen;
    let mut shots: Vec<(String, f64)> = vec![("7-bubble-pop-start".into(), 1.5)];
    let mut was_playing = false;
    let mut round_start = 0.0;
    let mut mid_shot = false;
    let mut popped_before = 0;
    let mut finished = 0;
    let mut most_on_screen = 0;
    while now < 200.0 && finished < 2 {
        bot.step(&game, wanted);
        let mut input = frame(now, vec![bot.cursor()], vec![bot.hand()]);
        input.click = bot.click.take();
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
            if popped < if strict() { 20 } else { 5 } {
                return Err(format!("Bubble Pop {:?}: the scripted hand popped only {popped} bubbles.", game.mode()));
            }
            println!("  most bubbles on screen at once: {most_on_screen}");
            most_on_screen = 0;
            finished += 1;
            if finished == 1 {
                shots.push(("10-bubble-pop-results".into(), now + 1.5));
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

/// What a scripted round needs from the games built on `ui::Shell`.
trait Scripted: Game {
    /// The centre of the button that starts a round, while a start or
    /// results screen is showing.
    fn start_button(&self) -> Option<(f32, f32)>;
    /// The number the round is judged by, and a line saying how it went.
    fn result(&self) -> (u32, String);
}

impl Scripted for Volleyball {
    fn start_button(&self) -> Option<(f32, f32)> {
        self.button()
    }

    fn result(&self) -> (u32, String) {
        let (touches, best_rally, most_balls, drops, score) = self.progress();
        (touches, format!("score {score}, {touches} touches, longest rally {best_rally}, {drops} drops, up to {most_balls} balls at once"))
    }
}

impl Scripted for Catch {
    fn start_button(&self) -> Option<(f32, f32)> {
        self.button()
    }

    fn result(&self) -> (u32, String) {
        let (caught, missed, spikes, best_streak, score) = self.progress();
        (caught, format!("score {score}, {caught} caught, {missed} missed, {spikes} spikes caught, best streak {best_streak}"))
    }
}

impl Scripted for WhackAMole {
    fn start_button(&self) -> Option<(f32, f32)> {
        self.button()
    }

    fn result(&self) -> (u32, String) {
        let (hits, moles, escaped, most, score) = self.progress();
        (hits, format!("score {score}, {hits} hits on {moles} moles, most on one mole {most}, {escaped} got away"))
    }
}

impl Scripted for Goalie {
    fn start_button(&self) -> Option<(f32, f32)> {
        self.button()
    }

    fn result(&self) -> (u32, String) {
        let (saves, best_streak, faced, _, score) = self.progress();
        (saves, format!("score {score}, {saves} saves from {faced} shots, best run {best_streak}"))
    }
}

impl Scripted for ChopChop {
    fn start_button(&self) -> Option<(f32, f32)> {
        self.button()
    }

    fn result(&self) -> (u32, String) {
        let (slices, carrots, fastest) = self.progress();
        (slices, format!("{slices} slices, {carrots} whole carrots, at most {fastest} in a second"))
    }
}

impl Scripted for DrumRoll {
    fn start_button(&self) -> Option<(f32, f32)> {
        self.button()
    }

    fn result(&self) -> (u32, String) {
        let (beats, left, right, fastest) = self.progress();
        (beats, format!("{beats} beats, {left} on the left drum and {right} on the right, at most {fastest} in a second"))
    }
}

/// Moves `from` towards `to` by at most `step` pixels.
fn towards(from: (f32, f32), to: (f32, f32), step: f32) -> (f32, f32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let gap = dx.hypot(dy);
    if gap <= step { to } else { (from.0 + dx / gap * step, from.1 + dy / gap * step) }
}

/// Plays one round of a game with stand-in hands. `hands` says where the
/// palms are, given the game and the seconds played so far. Saves pictures
/// numbered from `number` (start screen, play, results) and the round's sound.
/// Fails if the round's result is under `need` or the round never ends.
fn shell_round<G: Scripted>(
    rec: &mut Recorder,
    number: usize,
    slug: &str,
    game: &mut G,
    need: u32,
    mut hands: impl FnMut(&G, f64) -> Vec<Cursor>,
) -> Result<(), String> {
    println!("{slug}");
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let need = if strict() { need } else { need.min(5) };
    // Stands in for the camera picture at the brightness these games use.
    let backdrop = 0x3A4250;
    let mut now = 0.0f64;
    let mut shots: Vec<(String, f64)> = vec![(format!("{number}-{slug}-start"), 1.5)];
    let (mut was_playing, mut round_start, mut over) = (false, 0.0, false);
    let mut press = Press::default();
    while now < 240.0 {
        let mut click = None;
        let cursors = match game.start_button() {
            Some(button) => {
                click = press.click(button);
                Vec::new()
            }
            None => {
                press.done();
                hands(game, now - round_start)
            }
        };
        let mut input = frame(now, cursors, Vec::new());
        input.click = click;
        let mut out = Out::default();
        game.update(&input, w, h, &mut out);
        rec.hear(out);

        let playing = game.start_button().is_none();
        if playing && !was_playing {
            round_start = now;
            shots.push((format!("{}-{slug}", number + 1), now + 20.0));
        }
        if was_playing && !playing {
            let (result, line) = game.result();
            println!("  round over after {:.0} s: {line}", now - round_start);
            if result < need {
                return Err(format!("{slug}: the scripted hands managed only {result}; expected at least {need}."));
            }
            over = true;
            shots.retain(|shot| shot.1 <= now);
            shots.push((format!("{}-{slug}-results", number + 2), now + 1.5));
        }
        was_playing = playing;

        let due: Vec<String> = shots.iter().filter(|s| s.1 <= now).map(|s| s.0.clone()).collect();
        shots.retain(|s| s.1 > now);
        for name in due {
            rec.shoot(&name, backdrop, |g| game.render(g, &input))?;
        }
        if over && shots.is_empty() {
            break;
        }
        now += DT as f64;
    }
    if !over {
        return Err(format!("{slug}: the round never ended."));
    }
    rec.save_sound(slug)
}

/// Volleyball: one palm slides under whichever ball will come down soonest.
/// For two seconds in every fifteen it drops out of view, so a ball falls.
fn volleyball(rec: &mut Recorder) -> Result<(), String> {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let mut game = Volleyball::new(false, 20261214);
    let line = h * 0.72;
    let mut palm = (w / 2.0, line);
    shell_round(rec, 11, "volleyball", &mut game, 15, |game, seconds| {
        if seconds % 15.0 > 13.0 {
            return Vec::new();
        }
        let gravity = game.gravity(h);
        let soonest = game
            .targets()
            .into_iter()
            .filter(|ball| ball.1 < line)
            .map(|(x, y, vx, vy)| {
                let fall = (-vy + (vy * vy + 2.0 * gravity * (line - y)).sqrt()) / gravity;
                // Allow for one bounce off a side wall on the way down.
                let mut land = x + vx * fall;
                if land < 45.0 {
                    land = 90.0 - land;
                } else if land > w - 45.0 {
                    land = 2.0 * (w - 45.0) - land;
                }
                (fall, land)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, land)) = soonest {
            // A little off-centre, so the ball travels instead of going straight up.
            let aim = land + 30.0 * (seconds as f32 * 1.3).sin();
            palm = towards(palm, (aim, line), 1000.0 * DT);
        }
        vec![Cursor { player: 0, id: 1, x: palm.0, y: palm.1 }]
    })
}

/// Catch: one palm carries the basket under the lowest fruit, and steps aside
/// from a spike ball about to land in it.
fn catch(rec: &mut Recorder) -> Result<(), String> {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let mut game = Catch::new(false, 20261215);
    let line = h * 0.74;
    let mut palm = (w / 2.0, line);
    shell_round(rec, 14, "catch", &mut game, 25, |game, _| {
        let things = game.targets();
        let lowest = things.iter().filter(|t| t.2 != What::Spike && t.1 < line - 10.0).max_by(|a, b| a.1.total_cmp(&b.1));
        let mut aim = lowest.map_or(palm.0, |t| t.0);
        let spike = things
            .iter()
            .find(|t| t.2 == What::Spike && t.1 > line - 0.22 * h && t.1 < line + 0.08 * h && (t.0 - palm.0).abs() < 0.15 * h);
        if let Some(spike) = spike {
            aim = if palm.0 >= spike.0 { spike.0 + 0.2 * h } else { spike.0 - 0.2 * h };
        }
        palm = towards(palm, (aim, line), 700.0 * DT);
        vec![Cursor { player: 0, id: 1, x: palm.0, y: palm.1 }]
    })
}

/// Goalie: two palms; the nearer free one goes to each ball's ring. After 75
/// seconds they drop out of view, so three goals go in and the round ends.
/// On Kids there are no lives, and the round ends by itself after a minute.
fn goalie(rec: &mut Recorder) -> Result<(), String> {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let mut game = Goalie::new(false, 20261216);
    let home = [(w * 0.36, h * 0.6), (w * 0.64, h * 0.6)];
    let mut palms = home;
    shell_round(rec, 17, "goalie", &mut game, 15, |game, seconds| {
        if seconds > 75.0 {
            return Vec::new();
        }
        let mut coming = game.targets();
        coming.sort_by(|a, b| a.2.total_cmp(&b.2));
        let mut free = [true, true];
        for (x, y, _) in coming.into_iter().take(2) {
            let reach = |i: &usize| (palms[*i].0 - x).hypot(palms[*i].1 - y);
            let Some(nearest) = (0..2).filter(|i| free[*i]).min_by(|a, b| reach(a).total_cmp(&reach(b))) else { break };
            free[nearest] = false;
            palms[nearest] = towards(palms[nearest], (x, y), 1100.0 * DT);
        }
        for i in 0..2 {
            if free[i] {
                palms[i] = towards(palms[i], home[i], 400.0 * DT);
            }
        }
        vec![Cursor { player: 0, id: 1, x: palms[0].0, y: palms[0].1 }, Cursor { player: 0, id: 2, x: palms[1].0, y: palms[1].1 }]
    })
}

/// Plays one two-player round: Return starts it, `hands` gives every hand
/// for each frame, and pictures are taken 15 seconds in and of the results.
/// Player 1's hands are scripted to be the quicker, so player 1 should win.
fn versus_round<G: Game>(
    rec: &mut Recorder,
    number: usize,
    slug: &str,
    game: &mut G,
    scores: impl Fn(&G) -> [u32; 2],
    mut hands: impl FnMut(&G, f64) -> (Vec<Cursor>, Vec<HandPose>),
) -> Result<(), String> {
    println!("{slug}, two players");
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let mut now = 0.0f64;
    let mut input = Input { players: 2, ..frame(now, Vec::new(), Vec::new()) };
    game.update(&input, w, h, &mut Out::default());
    settle(game, &mut input, w, h);
    rec.shoot(&format!("{number}-{slug}-2p-start"), 0x3A4250, |g| game.render(g, &input))?;
    input.confirm = true;
    game.update(&input, w, h, &mut Out::default());
    if !game.in_play() {
        return Err(format!("{slug}: Return did not start a two-player round."));
    }
    let mut pictured = false;
    while game.in_play() {
        now += DT as f64;
        if now > 200.0 {
            return Err(format!("{slug}: the two-player round never ended."));
        }
        let (cursors, poses) = hands(game, now);
        input = Input { players: 2, ..frame(now, cursors, poses) };
        let mut out = Out::default();
        game.update(&input, w, h, &mut out);
        if now >= 15.0 && !pictured && game.in_play() {
            pictured = true;
            rec.shoot(&format!("{}-{slug}-2p", number + 1), 0x3A4250, |g| game.render(g, &input))?;
        }
    }
    let [one, two] = scores(game);
    println!("  round over after {now:.0} s: player 1 {one}, player 2 {two}");
    if one == 0 || two == 0 || one <= two {
        return Err(format!("{slug}: expected both players to score and the quicker player 1 to win, but it ended {one} to {two}."));
    }
    for _ in 0..150 {
        now += DT as f64;
        input = Input { players: 2, ..frame(now, Vec::new(), Vec::new()) };
        game.update(&input, w, h, &mut Out::default());
    }
    rec.shoot(&format!("{}-{slug}-2p-results", number + 2), 0x3A4250, |g| game.render(g, &input))
}

/// One palm for each of two players, each moving towards wherever `aim`
/// sends it at its own speed. Player 2's is slower.
struct TwoPalms {
    at: [(f32, f32); 2],
    speed: [f32; 2],
}

impl TwoPalms {
    fn new(y: f32, speed: [f32; 2]) -> Self {
        Self { at: [(WIDTH as f32 * 0.25, y), (WIDTH as f32 * 0.75, y)], speed }
    }

    fn step(&mut self, aim: impl Fn(usize, (f32, f32)) -> Option<(f32, f32)>) -> Vec<Cursor> {
        for player in 0..2 {
            if let Some(to) = aim(player, self.at[player]) {
                self.at[player] = towards(self.at[player], to, self.speed[player] * DT);
            }
        }
        (0..2).map(|p| Cursor { player: p as u8, id: p as u32 + 1, x: self.at[p].0, y: self.at[p].1 }).collect()
    }
}

/// Whether screen x is on `player`'s half.
fn on_side(player: usize, x: f32) -> bool {
    (x >= WIDTH as f32 / 2.0) == (player == 1)
}

fn two_players(rec: &mut Recorder) -> Result<(), String> {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);

    // Blade Rush: each palm sweeps side to side through the highest fruit on
    // its half. Player 2 rests three seconds in every four.
    let mut game = BladeRush::new(false, 20261217);
    versus_round(rec, 24, "blade-rush", &mut game, BladeRush::versus, |game, now| {
        let things = game.targets();
        let cursors = (0..2)
            .filter(|&player| player == 0 || now % 4.0 < 1.0)
            .filter_map(|player| {
                let fruit = things
                    .iter()
                    .filter(|t| !t.4 && on_side(player, t.0) && t.1 < h * 0.8)
                    // Not one with a spike ball beside it.
                    .filter(|t| !things.iter().any(|s| s.4 && (s.0 - t.0).hypot(s.1 - t.1) < 230.0))
                    .min_by(|a, b| a.1.total_cmp(&b.1))?;
                let x = fruit.0 + 130.0 * ((now * 16.0) as f32).sin();
                Some(Cursor { player: player as u8, id: player as u32 + 1, x, y: fruit.1 })
            })
            .collect();
        (cursors, Vec::new())
    })?;

    // Bubble Pop: each hand goes to the nearest bubble of its own colour.
    let mut game = BubblePop::new(false, 20261218);
    let mut palms = TwoPalms::new(h * 0.5, [520.0, 300.0]);
    versus_round(rec, 27, "bubble-pop", &mut game, BubblePop::versus, |game, _| {
        let bubbles = game.targets();
        let cursors = palms.step(|player, at| {
            bubbles
                .iter()
                .filter(|b| b.3 as usize == player && b.1 < h * 0.75)
                .min_by(|a, b| (a.0 - at.0).hypot(a.1 - at.1).total_cmp(&(b.0 - at.0).hypot(b.1 - at.1)))
                .map(|b| (b.0, b.1))
        });
        let poses = cursors.iter().map(|c| open_hand(c.id, c.player, c.x, c.y, 60.0).1).collect();
        (cursors, poses)
    })?;

    // Volleyball: each palm goes under its own side's lowest ball. Player
    // 2's is too slow to keep that up for long.
    let mut game = Volleyball::new(false, 20261219);
    let line = h * 0.72;
    let mut palms = TwoPalms::new(line, [1000.0, 150.0]);
    versus_round(rec, 30, "volleyball", &mut game, Volleyball::versus, |game, now| {
        let balls = game.targets();
        let cursors = palms.step(|player, _| {
            let lowest = balls.iter().filter(|b| on_side(player, b.0) && b.1 < line).max_by(|a, b| a.1.total_cmp(&b.1))?;
            Some((lowest.0 + 20.0 * (now as f32 * 1.3).sin(), line))
        });
        (cursors, Vec::new())
    })?;

    // Catch: each basket goes under the lowest fruit on its half.
    let mut game = Catch::new(false, 20261220);
    let line = h * 0.74;
    let mut palms = TwoPalms::new(line, [700.0, 240.0]);
    versus_round(rec, 33, "catch", &mut game, Catch::versus, |game, _| {
        let things = game.targets();
        let cursors = palms.step(|player, _| {
            let lowest = things
                .iter()
                .filter(|t| t.2 != What::Spike && on_side(player, t.0) && t.1 < line - 10.0)
                .max_by(|a, b| a.1.total_cmp(&b.1))?;
            Some((lowest.0, line))
        });
        (cursors, Vec::new())
    })?;

    // Goalie: each palm goes to the ring on its half of the goal.
    let mut game = Goalie::new(false, 20261221);
    let mut palms = TwoPalms::new(h * 0.55, [1100.0, 240.0]);
    versus_round(rec, 36, "goalie", &mut game, Goalie::versus, |game, now| {
        let coming = game.targets();
        let cursors = palms.step(|player, _| {
            let next = coming.iter().filter(|s| on_side(player, s.0)).min_by(|a, b| a.2.total_cmp(&b.2))?;
            Some((next.0, next.1))
        });
        // Both walk off after 45 seconds, so the round ends.
        (cursors.into_iter().filter(|_| now < 45.0).collect(), Vec::new())
    })?;

    // Chop Chop: a hand each, and player 1's chops faster.
    let mut game = ChopChop::new(false, 20270107);
    let choppers = [Chopper::new(w * 0.25, 3.0, 0.2), Chopper::new(w * 0.75, 2.0, 0.2)];
    versus_round(rec, 86, "chop-chop", &mut game, ChopChop::versus, |game, _| {
        ((0..2).map(|player| choppers[player].hand(player as u32 + 1, player as u8, game.clock(), h)).collect(), Vec::new())
    })?;

    // Drum Roll: a hand each, on different drums, and player 1's is faster.
    let mut game = DrumRoll::new(false, 20270109);
    let drummers = [Drummer::new(w * 0.17, 4.0, 0.2), Drummer::new(w * 0.83, 2.5, 0.2)];
    versus_round(rec, 98, "drum-roll", &mut game, DrumRoll::versus, |game, _| {
        ((0..2).map(|player| drummers[player].hand(player as u32 + 1, player as u8, game.clock(), h)).collect(), Vec::new())
    })?;

    // Whack-a-Mole: each mallet goes to the nearest mole on its half and
    // hits it as often as it can. Player 2's is slower.
    let mut game = WhackAMole::new(false, 20261224);
    let mut palms = TwoPalms::new(h * 0.3, [800.0, 330.0]);
    versus_round(rec, 45, "whack-a-mole", &mut game, WhackAMole::versus, |game, now| {
        let moles = game.targets(w, h);
        (palms.step(|player, at| mole_aim(&moles, player, at, now)), Vec::new())
    })
}

/// Where a stand-in hand playing Whack-a-Mole should head: onto the nearest
/// mole's face for 0.3 seconds, then lifted clear of it for 0.3, so the
/// mallet comes down on the same mole again and again.
fn mole_aim(moles: &[(f32, f32, usize, bool)], side: usize, at: (f32, f32), now: f64) -> Option<(f32, f32)> {
    let lift = if now % 0.6 < 0.3 { 0.0 } else { WhackAMole::lift(level()) * HEIGHT as f32 + 20.0 };
    moles
        .iter()
        .filter(|m| m.2 == side)
        .min_by(|a, b| (a.0 - at.0).hypot(a.1 - at.1).total_cmp(&(b.0 - at.0).hypot(b.1 - at.1)))
        .map(|m| (m.0, m.1 - lift))
}

/// Whack-a-Mole: one palm goes from mole to mole at an unhurried pace and
/// hits each as often as it can, so some get away late in the round when
/// they come three at a time.
fn whack_a_mole(rec: &mut Recorder) -> Result<(), String> {
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let mut game = WhackAMole::new(false, 20261222);
    let mut palm = (w / 2.0, h * 0.3);
    shell_round(rec, 42, "whack-a-mole", &mut game, 60, |game, now| {
        if let Some(to) = mole_aim(&game.targets(w, h), 0, palm, now) {
            palm = towards(palm, to, 700.0 * DT);
        }
        vec![Cursor { player: 0, id: 1, x: palm.0, y: palm.1 }]
    })?;
    let (hits, moles, _, most, _) = game.progress();
    if strict() && (hits <= moles || most < 3) {
        return Err(format!("Whack-a-Mole: {hits} hits on {moles} moles, {most} at most on one; a mole should take several hits."));
    }
    Ok(())
}

/// Blade Rush's Just fruit mode: key 2 starts it, the same stand-in hand
/// plays it, and no spike ball may ever appear.
fn just_fruit(rec: &mut Recorder) -> Result<(), String> {
    println!("Blade Rush, just fruit");
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let mut game = BladeRush::new(false, 20261223);
    let mut input = frame(0.0, Vec::new(), Vec::new());
    input.typed = Some('2');
    game.update(&input, w, h, &mut Out::default());
    if !game.in_play() || game.mode() != blade_rush::Mode::JustFruit {
        return Err("Blade Rush: key 2 on the start screen did not start a Just fruit round.".into());
    }
    let mut bot = Bot { x: 0.0, y: 0.0, visible: false, press: Press::default(), click: None, path: Vec::new(), rest_until: 0.0 };
    let mut now = 0.0f64;
    while game.in_play() {
        now += DT as f64;
        if now > 90.0 {
            return Err("Blade Rush, just fruit: the round never ended.".into());
        }
        bot.step(&game, now);
        let cursors = if bot.visible { vec![Cursor { player: 0, id: 1, x: bot.x, y: bot.y }] } else { Vec::new() };
        let input = frame(now, cursors, Vec::new());
        game.update(&input, w, h, &mut Out::default());
        if game.targets().iter().any(|t| t.4) {
            return Err("Blade Rush, just fruit: a spike ball appeared.".into());
        }
        if (now - 30.0).abs() < DT as f64 / 2.0 {
            rec.shoot("41-blade-rush-just-fruit", 0x15181D, |g| game.render(g, &input))?;
        }
    }
    let (sliced, combos, lives, score) = game.progress();
    println!("  round over after {now:.0} s: score {score}, {sliced} fruit sliced, {combos} combos");
    if if strict() { sliced < 30 || lives != 3 } else { sliced < 5 } {
        return Err(format!("Blade Rush, just fruit: {sliced} fruit sliced and {lives} lives left; expected at least 30 and all 3."));
    }
    Ok(())
}

/// A stand-in open hand at (`x`, `y`), `size` pixels from wrist to knuckle.
fn open_hand(id: u32, player: u8, x: f32, y: f32, size: f32) -> (Cursor, HandPose) {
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

/// Counting the players on a start screen, hands resting on buttons, and the
/// pause screens. The pause screens are the host's, so they need no game.
fn host_screens(rec: &mut Recorder) -> Result<(), String> {
    println!("Player count and pause");
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let backdrop = 0x4A5261;

    // Nobody chooses how many play. The app counts the faces in view while a
    // start screen is up: one makes it a one-player round, and a second face
    // that stays for half a second makes it two. Key T swaps it by hand.
    let mut game = Catch::new(false, 1);
    let mut count = Headcount::new();
    let (mut players, mut joined_at) = (1u8, None);
    for step in 0..(4.0 / DT) as usize {
        let now = step as f64 * DT as f64;
        // One face for the first second, then two.
        let faces = if step < 120 { 1 } else { 2 };
        players = count.update(faces, DT);
        let input = Input { players, ..frame(now, Vec::new(), Vec::new()) };
        let mut out = Out::default();
        game.update(&input, w, h, &mut out);
        if out.leave || game.in_play() {
            return Err("A second face coming into view left the start screen.".into());
        }
        rec.hear(out);
        if step == 119 {
            if players != 1 {
                return Err(format!("One face in view made {players} players."));
            }
            rec.shoot("20-players-one", backdrop, |g| game.render(g, &input))?;
        }
        if players == 2 && joined_at.is_none() {
            joined_at = Some(now);
        }
        if joined_at.is_some_and(|at| now >= at + 0.4) {
            rec.shoot("21-players-two", backdrop, |g| game.render(g, &input))?;
            break;
        }
    }
    let Some(joined_at) = joined_at else { return Err("A second face in view for 3 seconds never made it a two-player round.".into()) };
    println!("  a second face in view made it two players after {:.1} s", joined_at - 1.0);
    // A face the camera loses for a second does not end a pair's game.
    for _ in 0..(1.0 / DT) as usize {
        players = count.update(1, DT);
    }
    if players != 2 {
        return Err("One face lost for a second took a two-player game back to one player.".into());
    }
    count.swap();
    if count.update(2, DT) != 1 {
        return Err("Key T with two players in view did not make it one player.".into());
    }
    println!("  key T made it one player again");

    // Hands press no buttons. Two of them resting on the start screen's
    // START and LIBRARY must press neither, however long they stay.
    let mut probe = Catch::new(false, 1);
    probe.update(&frame(0.0, Vec::new(), Vec::new()), w, h, &mut Out::default());
    let start = probe.button().ok_or("Catch has no start button on its start screen.")?;
    let u = h / 900.0;
    // LIBRARY is 300 units wide, just left of START, which is 360 wide.
    let back = (start.0 - (180.0 + arcade_sdk::ui::BUTTON_GAP + 150.0) * u, start.1);
    let mut game = Catch::new(false, 1);
    for step in 0..(6.0 / DT) as usize {
        // They are on the buttons after a second away from them.
        let at = if step < 120 { [(w / 2.0, h * 0.3), (w / 2.0, h * 0.3)] } else { [start, back] };
        let cursors = vec![Cursor { player: 0, id: 1, x: at[0].0, y: at[0].1 }, Cursor { player: 0, id: 2, x: at[1].0, y: at[1].1 }];
        let mut out = Out::default();
        game.update(&frame(step as f64 * DT as f64, cursors, Vec::new()), w, h, &mut out);
        if game.in_play() {
            return Err("A hand resting on START started the round.".into());
        }
        if out.leave {
            return Err("A hand resting on the back button left the game.".into());
        }
    }
    println!("  hands resting on START and on the back button pressed neither");
    // The mouse presses a game's buttons, at once.
    let mut game = Catch::new(false, 1);
    game.update(&frame(0.0, Vec::new(), Vec::new()), w, h, &mut Out::default());
    let mut click = frame(DT as f64, Vec::new(), Vec::new());
    click.click = Some(start);
    game.update(&click, w, h, &mut Out::default());
    if !game.in_play() {
        return Err("A mouse click on START did not start the round.".into());
    }
    println!("  a mouse click on START started the round");

    // Pause: first with the players gone, then the pause screen itself.
    let mut game = Catch::new(false, 1);
    let mut start = frame(0.0, Vec::new(), Vec::new());
    start.confirm = true;
    game.update(&start, w, h, &mut Out::default());
    let mut pauser = Pauser::new();
    let nobody = frame(0.0, Vec::new(), Vec::new());
    let mut held = false;
    for _ in 0..(2.5 / DT) as usize {
        let mut out = Out::default();
        match pauser.update(&nobody, game.in_play(), false, w, h, &mut out) {
            Step::Run => game.update(&nobody, w, h, &mut out),
            Step::Hold => held = true,
            Step::Leave => return Err("The pause logic left the game by itself.".into()),
        }
        rec.hear(out);
    }
    if !held {
        return Err("A round with nobody in view never paused.".into());
    }
    rec.shoot("22-paused-away", backdrop, |g| {
        game.render(g, &nobody);
        pauser.render(g);
    })?;
    // An open hand held still in view, as one resting at the side of a game
    // is, pauses nothing, in a round or on the pause screen. Esc pauses.
    let (cursor, pose) = open_hand(1, 0, 980.0, 300.0, 84.0);
    let resting = frame(0.0, vec![cursor], vec![pose]);
    let mut pauser = Pauser::new();
    for _ in 0..(5.0 / DT) as usize {
        if pauser.update(&resting, true, false, w, h, &mut Out::default()) != Step::Run {
            return Err("An open hand held still paused the round.".into());
        }
    }
    if pauser.update(&resting, true, true, w, h, &mut Out::default()) != Step::Hold {
        return Err("Esc did not pause the round.".into());
    }
    for _ in 0..(5.0 / DT) as usize {
        if pauser.update(&resting, true, false, w, h, &mut Out::default()) != Step::Hold {
            return Err("An open hand held still on the pause screen resumed or left the game.".into());
        }
    }
    println!("  an open hand held still for 5 seconds did not pause the round, and Esc did");
    rec.shoot("23-paused-menu", backdrop, |g| {
        game.render(g, &resting);
        pauser.render(g);
    })?;
    rec.samples.clear();
    rec.sounds = 0;
    Ok(())
}

/// Copies a package folder's files.
fn copy_package(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("Could not create {}: {e}", to.display()))?;
    for name in ["manifest.toml", "game.dylib"] {
        std::fs::copy(from.join(name), to.join(name)).map_err(|e| format!("Could not copy {name} from {}: {e}", from.display()))?;
    }
    Ok(())
}

/// Loads every package in `folder` the way the app does and plays a little
/// of each through its library. Then checks that packages the app must not
/// run are caught: one for another SDK, one whose library is another game's,
/// and one whose library is not a library.
fn packages(rec: &mut Recorder, folder: &Path) -> Result<(), String> {
    println!("Packages in {}", folder.display());
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    let found = Packages::new(vec![folder.to_path_buf()]);
    if found.list.is_empty() {
        return Err(format!("No packages in {}. Pack the games first:  arcade pack blade-rush", folder.display()));
    }
    for package in &found.list {
        println!("  {}", package.describe());
        let Some(loaded) = package.loaded() else {
            return Err(format!("{} did not load.", package.dir.display()));
        };
        // The start screen, Return to begin, then two seconds of a round
        // with a hand sweeping about, drawing every frame.
        let mut game = loaded.create(false, 7);
        let mut drawn = 0;
        for step in 0..360 {
            let now = step as f64 * DT as f64;
            let (x, y) = (w * (0.5 + 0.4 * (now * 5.0).sin() as f32), h * (0.5 + 0.3 * (now * 7.0).cos() as f32));
            let (cursor, pose) = open_hand(1, 0, x, y, 60.0);
            let mut input = frame(now, vec![cursor], vec![pose]);
            input.confirm = step == 60;
            game.update(&input, w, h, &mut Out::default());
            let mut shapes = Shapes::new(w, h);
            game.render(&mut shapes, &input);
            drawn += shapes.len();
            if step == 61 && !game.in_play() {
                return Err(format!("{}: Return on the start screen did not start a round.", package.id()));
            }
        }
        if drawn == 0 {
            return Err(format!("{}: the game drew nothing.", package.id()));
        }
        // What a hot reload does: a new game takes over the old one's state.
        let mut fresh = loaded.create(false, 8);
        fresh.restore_state(&game.save_state());
        fresh.update(&frame(4.0, Vec::new(), Vec::new()), w, h, &mut Out::default());
    }

    let mut library = Library::new(entries(&found), false);
    // Long enough for the cards to be past their dimmed delay.
    let input = frame(0.0, Vec::new(), Vec::new());
    for _ in 0..(1.2 / DT) as usize {
        library.update(&input, w, h, &mut Out::default());
    }
    rec.shoot("39-library-from-packages", 0x15181D, |g| library.render(g, &input, "ON"))?;

    // Three packages that must be turned away, made from the first good one.
    let good = &found.list[0];
    let id = good.id().to_string();
    let other = found.list.iter().find(|package| package.id() != id);
    let bad = rec.dir.join("bad-packages");
    let _ = std::fs::remove_dir_all(&bad);
    let manifest = std::fs::read_to_string(good.dir.join("manifest.toml")).map_err(|e| format!("manifest.toml: {e}"))?;
    let sdk_line = format!("sdk = \"{}\"", arcade_sdk::abi::VERSION);

    let older = bad.join("a-older-sdk.mgame");
    copy_package(&good.dir, &older)?;
    std::fs::write(older.join("manifest.toml"), manifest.replace(&sdk_line, "sdk = \"0.0.1\"").replace(&format!("id = \"{id}\""), "id = \"older-sdk\"")).map_err(|e| e.to_string())?;

    let garbage = bad.join("b-not-a-library.mgame");
    copy_package(&good.dir, &garbage)?;
    std::fs::write(garbage.join("manifest.toml"), manifest.replace(&format!("id = \"{id}\""), "id = \"not-a-library\"")).map_err(|e| e.to_string())?;
    std::fs::write(garbage.join("game.dylib"), b"this is not a library").map_err(|e| e.to_string())?;

    let unreadable = bad.join("c-no-manifest.mgame");
    copy_package(&good.dir, &unreadable)?;
    std::fs::write(unreadable.join("manifest.toml"), "name = Missing Quotes").map_err(|e| e.to_string())?;

    if let Some(other) = other {
        let swapped = bad.join("d-wrong-game.mgame");
        copy_package(&good.dir, &swapped)?;
        std::fs::copy(other.dir.join("game.dylib"), swapped.join("game.dylib")).map_err(|e| e.to_string())?;
    }

    let turned_away = Packages::new(vec![bad.clone()]);
    for package in &turned_away.list {
        println!("  {}", package.describe());
    }
    let state = |folder: &str| turned_away.list.iter().find(|package| package.dir.ends_with(folder)).map(|package| &package.state);
    if !matches!(state("a-older-sdk.mgame"), Some(State::RebuildNeeded(_))) {
        return Err("A package made for another SDK was not marked as needing a rebuild.".into());
    }
    for folder in ["b-not-a-library.mgame", "c-no-manifest.mgame"] {
        if !matches!(state(folder), Some(State::Broken(_))) {
            return Err(format!("{folder} was not marked as broken."));
        }
    }
    if other.is_some() && !matches!(state("d-wrong-game.mgame"), Some(State::Broken(_))) {
        return Err("A package holding another game's library was not marked as broken.".into());
    }

    // The library with good and bad packages together; picking a bad one explains it.
    let both = Packages::new(vec![folder.to_path_buf(), bad.clone()]);
    let mut library = Library::new(entries(&both), false);
    let Some(needs_rebuild) = both.list.iter().position(|package| matches!(package.state, State::RebuildNeeded(_))) else {
        return Err("The package needing a rebuild is missing from the combined library.".into());
    };
    let mut input = frame(0.0, Vec::new(), Vec::new());
    input.typed = Some(library.turn_to(needs_rebuild));
    if library.update(&input, w, h, &mut Out::default()).is_some() {
        return Err("A package that needs rebuilding could be started.".into());
    }
    let input = frame(0.0, Vec::new(), Vec::new());
    for _ in 0..(1.2 / DT) as usize {
        library.update(&input, w, h, &mut Out::default());
    }
    rec.shoot("40-library-rebuild-needed", 0x15181D, |g| library.render(g, &input, "ON"))?;
    motion_arcade::packages::clean_up();
    Ok(())
}

/// Pictures of three games on Kids, each a few seconds into a round with
/// nobody playing: the clock in place of lives in Goalie, the five lives in
/// Dodge, and how little is in the air in Blade Rush next to picture 3.
fn kids_pictures(rec: &mut Recorder) -> Result<(), String> {
    println!("Pictures on KIDS");
    let (w, h) = (WIDTH as f32, HEIGHT as f32);
    LEVEL.with(|at| at.set(Level::Kids));
    let body = || vec![standing_body(1, w * 0.45, h * 0.4, 150.0, 0.0)];
    let mut games: [(&str, Box<dyn Game>, f64, bool, u32); 3] = [
        ("62-goalie-kids", Box::new(Goalie::new(false, 20261229)), 3.2, false, 0x3A4250),
        ("63-dodge-kids", Box::new(Dodge::new(false, 20261230)), 9.0, true, 0x1B222C),
        ("64-blade-rush-kids", Box::new(BladeRush::new(false, 20261231)), 30.0, false, 0x15181D),
    ];
    let mut result = Ok(());
    for (name, game, seconds, bodies, backdrop) in &mut games {
        let mut now = 0.0f64;
        let mut input = frame(now, Vec::new(), Vec::new());
        input.confirm = true;
        while now < *seconds {
            if *bodies {
                input.bodies = body();
            }
            game.update(&input, w, h, &mut Out::default());
            now += DT as f64;
            input = frame(now, Vec::new(), Vec::new());
        }
        if *bodies {
            input.bodies = body();
        }
        if !game.in_play() {
            result = Err(format!("{name}: on Kids, the round was over within {seconds} seconds with nobody playing."));
            break;
        }
        result = rec.shoot(name, *backdrop, |g| game.render(g, &input));
        if result.is_err() {
            break;
        }
    }
    LEVEL.with(|at| at.set(Level::Normal));
    result
}

/// Every one-player round again on Kids and on Advanced, with the same
/// stand-in hands and bodies. They were written for Normal, so here each
/// only has to score and its round has to end; the lines printed show how
/// the levels compare. No pictures or sound files are written.
fn levels(rec: &mut Recorder) -> Result<(), String> {
    rec.quiet = true;
    let played = [Level::Kids, Level::Advanced].into_iter().try_for_each(|level| {
        println!("== the same rounds on {} ==", level.name());
        LEVEL.with(|at| at.set(level));
        blade_rush(rec)?;
        just_fruit(rec)?;
        bubble_pop(rec)?;
        volleyball(rec)?;
        catch(rec)?;
        goalie(rec)?;
        whack_a_mole(rec)?;
        pose_match(rec)?;
        dodge(rec)?;
        open_wide(rec)?;
        jump_rope(rec)?;
        hurdles(rec)?;
        chop_chop(rec)?;
        drum_roll(rec)?;
        balloon_pump(rec)?;
        hippo_chomp(rec)?;
        red_light(rec)
    });
    LEVEL.with(|at| at.set(Level::Normal));
    rec.quiet = false;
    played
}

fn run(dir: &Path, packed: Option<&Path>) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let mut rec = Recorder {
        dir,
        renderer: Renderer::offscreen(WIDTH, HEIGHT)?,
        mixer: Mixer::new(SAMPLE_RATE as f32),
        samples: Vec::new(),
        sounds: 0,
        pictures: 0,
        quiet: false,
    };
    library(&mut rec)?;
    rec.samples.clear();
    rec.sounds = 0;
    blade_rush(&mut rec)?;
    bubble_pop(&mut rec)?;
    volleyball(&mut rec)?;
    catch(&mut rec)?;
    goalie(&mut rec)?;
    whack_a_mole(&mut rec)?;
    just_fruit(&mut rec)?;
    pose_match(&mut rec)?;
    dodge(&mut rec)?;
    open_wide(&mut rec)?;
    jump_rope(&mut rec)?;
    hurdles(&mut rec)?;
    chop_chop(&mut rec)?;
    drum_roll(&mut rec)?;
    balloon_pump(&mut rec)?;
    hippo_chomp(&mut rec)?;
    red_light(&mut rec)?;
    fruit_sheet(&mut rec)?;
    host_screens(&mut rec)?;
    two_players(&mut rec)?;
    kids_pictures(&mut rec)?;
    levels(&mut rec)?;
    if let Some(folder) = packed {
        packages(&mut rec, folder)?;
    }
    println!("{} pictures and 17 sound files in {}", rec.pictures, dir.display());
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (dir, packed) = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [dir] => (PathBuf::from(dir), None),
        [dir, "--packages", folder] => (PathBuf::from(dir), Some(PathBuf::from(folder))),
        _ => {
            eprintln!("arcade-check DIR [--packages FOLDER]\n  Plays scripted rounds of the built-in games and saves pictures and sound to DIR.\n  With --packages, also loads and tries every game package in FOLDER.");
            std::process::exit(2);
        }
    };
    if let Err(e) = run(&dir, packed.as_deref()) {
        eprintln!("Check failed: {e}");
        std::process::exit(1);
    }
}

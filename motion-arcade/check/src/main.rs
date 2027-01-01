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
//!
//! To film a stretch of one game's round, as a picture for each frame:
//!
//!   arcade-check DIR --film dodge
//!
//! Here are the lists of what is run, and the rounds of the games played with
//! the whole body or the face. `hands.rs` has the games played with the hands,
//! `dance.rs` Dance Routine and its music, `host.rs` the library, pausing and
//! packages, `film.rs` the filming, and `stage.rs` what every round uses.

mod dance;
mod film;
mod hands;
mod host;
mod stage;

use std::path::{Path, PathBuf};

use arcade_sdk::poses::{AT_REST, Limbs, body_in_pose};
use arcade_sdk::steps::runner;
use arcade_sdk::{Body, Game, Input, Level, Out, Shapes, effects, fruit, rgb};
use blade_rush::BladeRush;
use goalie::Goalie;
use pose_match::PoseMatch;
use dodge::{Dodge, Kind, Obstacle, standing_body};
use hurdles::Hurdles;
use balloon_pump::BalloonPump;
use hippo_chomp::{Chomper, HippoChomp};
use jump_rope::{Hopper, JumpRope};
use open_wide::{Muncher, OpenWide};
use red_light::{Dancer, Light, RedLight};
use motion_arcade::audio::Mixer;
use motion_arcade::library::Entry;
use motion_arcade::render::Renderer;

use dance::dance_routine;
use film::Film;
use hands::{blade_rush, bubble_pop, catch, chop_chop, drum_roll, goalie, just_fruit, two_players, volleyball, whack_a_mole};
use host::{host_screens, library, packages};
use stage::{DT, HEIGHT, LEVEL, Recorder, SAMPLE_RATE, width, draw_body, draw_face, frame, level, settle, strict};

/// The library's cards for the built-in games, linked in.
fn built_in_entries() -> Vec<Entry> {
    let entry = |title: &str, tagline: &str, cover: fn(&mut Shapes, f32, f32, f32)| Entry {
        title: title.into(),
        tagline: tagline.into(),
        scores: Vec::new(),
        players: (1, if ["Pose Match", "Dodge", "Open Wide", "Jump Rope", "Hurdles", "Balloon Pump", "Hippo Chomp", "Red Light Green Light", "Dance Routine"].contains(&title) { 4 } else { 2 }),
        cover: Some(Box::new(cover)),
        problem: None,
    };
    vec![
        entry("Blade Rush", "Sweep a hand through fruit", blade_rush::cover),
        entry("Bubble Pop", "Pop bubbles with your hands", bubble_pop::cover),
        entry("Volleyball", "Keep the balls up with your palms", volleyball::cover),
        entry("Catch", "Catch fruit in a pan of jam", catch::cover),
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
        entry("Dance Routine", "Hit each pose on the beat of a song", dance_routine::cover),
    ]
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
            .filter(|&x| x > 80.0 && x < width() as f32 - 80.0 && (x - self.home).abs() <= 3.0 * size)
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
    let (w, h) = (width() as f32, HEIGHT as f32);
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
    rec.shoot(names[0], 0x2A313C, |g| {
                input.bodies.iter().for_each(|body| draw_body(g, body));
                game.render(g, &input)
            })?;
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
        rec.roll(&game, &input)?;
        // A bar halfway across, with something else on the way.
        let bar = game.obstacles().iter().any(|o| o.kind == Kind::Bar && o.warning == 0.0 && o.moving > o.crossing * 0.35);
        if bar && game.obstacles().len() >= 2 && !shot && game.clock() > 15.0 {
            shot = true;
            rec.shoot(names[1], 0x2A313C, |g| {
                input.bodies.iter().for_each(|body| draw_body(g, body));
                game.render(g, &input)
            })?;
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
    let w = width() as f32;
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

/// Plays a round of Open Wide with stand-in faces, saving pictures named
/// from `names`: the start screen, play with something gross on the way
/// down, and the results.
fn open_wide_round(rec: &mut Recorder, seed: u64, people: &mut [Muncher], names: [&str; 3]) -> Result<OpenWide, String> {
    let (w, h) = (width() as f32, HEIGHT as f32);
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
        rec.roll(&game, &input)?;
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
    let w = width() as f32;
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
    let (w, h) = (width() as f32, HEIGHT as f32);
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
        rec.roll(&game, &input)?;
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
    let w = width() as f32;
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
    let (w, h) = (width() as f32, HEIGHT as f32);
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
        rec.roll(&game, &input)?;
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
    let w = width() as f32;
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

/// Plays one round of Balloon Pump with stand-in people, each running on the
/// spot at their own steps a second, and saves three pictures named from
/// `names`: the start screen, the race with the leader's balloon most of the
/// way full, and the results.
fn balloon_pump_round(rec: &mut Recorder, people: &[(f32, f32)], names: [&str; 3]) -> Result<BalloonPump, String> {
    let (w, h) = (width() as f32, HEIGHT as f32);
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
        rec.roll(&game, &input)?;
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
    let w = width() as f32;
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
    let (w, h) = (width() as f32, HEIGHT as f32);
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
        rec.roll(&game, &input)?;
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
    let (w, h) = (width() as f32, HEIGHT as f32);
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
    // Where fruit is slow, on Kids, even middling jaws get to all of it. So
    // they do on a screen so narrow that none of it is far from them.
    let strict = strict() && w > 1250.0;
    let in_order = s.len() == 3 && s[0].0 >= s[2].0 && s[2].0 > s[1].0 && (s[0].0 > s[2].0 || !strict);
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
    let (w, h) = (width() as f32, HEIGHT as f32);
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
        rec.roll(&game, &input)?;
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
    let (w, h) = (width() as f32, HEIGHT as f32);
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

/// One stand-in person for Pose Match: where they stand, how long into each
/// pose they take to copy it (`None` for a pose they never get), and how many
/// degrees each limb is out by when they do.
struct Poser {
    x: f32,
    ready: fn(usize) -> Option<f32>,
    out: Limbs,
}

/// Copying as a child might: nothing quite level or straight, the two sides
/// uneven, and one forearm well out.
const CLUMSY: Limbs = [14.0, 24.0, -10.0, 38.0, 4.0, -6.0, -12.0, 14.0];
const EXACT: Limbs = [0.0; 8];

/// Plays a round of Pose Match with stand-in bodies. Saves pictures named
/// from `names` (start, mid-round, results) and returns the game when the
/// round is over.
fn pose_round(rec: &mut Recorder, seed: u64, people: &[Poser], names: [&str; 3]) -> Result<PoseMatch, String> {
    let (w, h) = (width() as f32, HEIGHT as f32);
    // Neck to hips: people further back, to fit more of them in.
    let size = if people.len() > 1 { h * 0.16 } else { h * 0.22 };
    let mut game = PoseMatch::new(false, seed);
    let bodies = |target: Option<Limbs>, pose: usize, into: f32| -> Vec<Body> {
        people
            .iter()
            .enumerate()
            .map(|(i, person)| {
                let copying = target.filter(|_| (person.ready)(pose).is_some_and(|ready| into >= ready));
                // A little sway, so the arms are never exactly on the pose.
                let sway = 6.0 * (into * 2.0 + i as f32).sin();
                let pose = copying.map_or(AT_REST, |pose| std::array::from_fn(|i| pose[i] + person.out[i]));
                let limbs = pose.map(|a| a + sway);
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
        rec.roll(&game, &input)?;
        // A picture of the first pose that uses the legs.
        let legs = game.pose().is_some_and(|p| p.legs.is_some());
        if legs && !shot && into >= 3.0 && game.pose_number() == pose {
            shot = true;
            rec.shoot_with_camera(names[1], &input.bodies, |g| game.render(g, &input))?;
        }
    }
    // One more frame, so the results screen has placed its buttons.
    let mut input = frame(now + DT as f64, Vec::new(), Vec::new());
    game.update(&input, w, h, &mut Out::default());
    settle(&mut game, &mut input, w, h);
    rec.shoot(names[2], 0x1B222C, |g| game.render(g, &input))?;
    Ok(game)
}

/// Pose Match: one person who copies most poses, clumsily and at varying
/// speeds, then three people of different speeds.
fn pose_match(rec: &mut Recorder) -> Result<(), String> {
    println!("pose-match");
    let solo = [Poser { x: width() as f32 * 0.4, ready: |pose| (pose != 5).then_some(1.0 + (pose % 3) as f32 * 2.0), out: CLUMSY }];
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
    let w = width() as f32;
    let group = [
        Poser { x: w * 0.2, ready: |_| Some(0.8), out: EXACT },
        Poser { x: w * 0.42, ready: |_| Some(2.5), out: CLUMSY },
        Poser { x: w * 0.64, ready: |pose| (pose % 4 != 3).then_some(5.0), out: EXACT },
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

/// Pictures of three games on Kids, each a few seconds into a round with
/// nobody playing: the clock in place of lives in Goalie, the five lives in
/// Dodge, and how little is in the air in Blade Rush next to picture 3.
fn kids_pictures(rec: &mut Recorder) -> Result<(), String> {
    println!("Pictures on KIDS");
    let (w, h) = (width() as f32, HEIGHT as f32);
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
        red_light(rec)?;
        dance_routine(rec)
    });
    LEVEL.with(|at| at.set(Level::Normal));
    rec.quiet = false;
    played
}

type Round = fn(&mut Recorder) -> Result<(), String>;

/// Each game's scripted round, by the game's id.
const ROUNDS: [(&str, Round); 18] = [
    ("blade-rush", blade_rush),
    ("bubble-pop", bubble_pop),
    ("volleyball", volleyball),
    ("catch", catch),
    ("goalie", goalie),
    ("whack-a-mole", whack_a_mole),
    ("just-fruit", just_fruit),
    ("pose-match", pose_match),
    ("dodge", dodge),
    ("open-wide", open_wide),
    ("jump-rope", jump_rope),
    ("hurdles", hurdles),
    ("chop-chop", chop_chop),
    ("drum-roll", drum_roll),
    ("balloon-pump", balloon_pump),
    ("hippo-chomp", hippo_chomp),
    ("red-light", red_light),
    ("dance-routine", dance_routine),
];

/// What else `--only` can name.
const OTHERS: [(&str, Round); 3] = [("library", library), ("two-players", two_players), ("pause", host_screens)];

/// A run's pictures and sound, which go in `dir`.
fn recorder(dir: &Path) -> Result<Recorder<'_>, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    Ok(Recorder {
        dir,
        renderer: Renderer::offscreen(width(), HEIGHT)?,
        mixer: Mixer::new(SAMPLE_RATE as f32),
        samples: Vec::new(),
        sounds: 0,
        pictures: 0,
        quiet: false,
        film: None,
    })
}

/// Plays one game's rounds and saves nothing but the clip of it.
fn film(dir: &Path, id: &str) -> Result<(), String> {
    let (_, play) = ROUNDS.iter().find(|round| round.0 == id).ok_or(format!("There is no game called {id}."))?;
    let mut rec = recorder(dir)?;
    (rec.quiet, rec.film) = (true, Some(Film::of(id)?));
    play(&mut rec)?;
    let film = rec.film.take().ok_or("The film was lost.")?;
    film.finish()?;
    println!("{} pictures of {id} in {}. Nothing else was checked.", film.frames, dir.display());
    Ok(())
}

fn run(dir: &Path, packed: Option<&Path>, only: Option<&str>) -> Result<(), String> {
    let mut rec = recorder(dir)?;
    if let Some(only) = only {
        // Quick looks at a few games while working on them. This is no check.
        for id in only.split(',') {
            let (_, play) = ROUNDS.iter().chain(&OTHERS).find(|round| round.0 == id).ok_or(format!("There is no game called {id}."))?;
            play(&mut rec)?;
        }
        println!("{} pictures in {}. Nothing else was checked.", rec.pictures, dir.display());
        return Ok(());
    }
    library(&mut rec)?;
    rec.samples.clear();
    rec.sounds = 0;
    for (_, play) in ROUNDS {
        play(&mut rec)?;
    }
    fruit_sheet(&mut rec)?;
    host_screens(&mut rec)?;
    two_players(&mut rec)?;
    kids_pictures(&mut rec)?;
    levels(&mut rec)?;
    if let Some(folder) = packed {
        packages(&mut rec, folder)?;
        dance::packed(&mut rec, folder)?;
    }
    println!("{} pictures and 19 sound files in {}", rec.pictures, dir.display());
    Ok(())
}

/// Draws the iPhone and iPad app's icon, which `ios/draw-icon.sh` puts in
/// its place: a melon from Blade Rush, as it is cut.
fn icon(to: &Path) -> Result<(), String> {
    const SIZE: u32 = 1024;
    let s = SIZE as f32;
    let mut renderer = Renderer::offscreen(SIZE, SIZE)?;
    let mut g = Shapes::new(s, s);
    g.fade_rect(0.0, 0.0, s, s, rgb(0x6A3FD0, 1.0), rgb(0x1B1552, 1.0));
    g.shine(0.5 * s, 0.46 * s, 0.62 * s, 0.62 * s, rgb(0xFF8AD0, 0.55));
    for (x, y, r, color) in [(0.15, 0.2, 0.035, 0xFFD166), (0.84, 0.72, 0.045, 0x5CE1E6), (0.2, 0.8, 0.028, 0xFF8AD0), (0.72, 0.13, 0.022, 0xFFFFFF)] {
        g.shine(x * s, y * s, 3.0 * r * s, 3.0 * r * s, rgb(color, 0.35));
        g.ball(x * s, y * s, r * s, r * s, 0.0, rgb(color, 1.0), 0.8);
    }
    let (x, y, angle) = (0.5 * s, 0.52 * s, -0.66f32);
    g.glow(x + 0.01 * s, y + 0.05 * s, 0.4 * s, 0.38 * s, rgb(0x0A0628, 0.6));
    for side in [-1.0f32, 1.0] {
        let (nx, ny) = (-angle.sin() * side, angle.cos() * side);
        let (hx, hy) = (x + nx * 0.035 * s, y + ny * 0.035 * s);
        g.set_clip(0, hx, hy, nx, ny);
        fruit::draw(&mut g, fruit::Kind::Watermelon, hx, hy, 0.31 * s, 0.5, true);
        g.clear_clip(0);
    }
    let cut = [(0.07, 0.853, 0.0), (1.12, 0.039, 1.0)];
    effects::ribbon(&mut g, &cut.map(|(x, y, k)| (x * s, y * s, k)), 0.03 * s, 0x49D6FF);
    let pixels = renderer.draw_offscreen(&g)?;
    stage::save_bmp(to, SIZE as usize, SIZE as usize, &pixels)
}

/// The sorts of screen `--screen` can name: width, height and how much of each
/// side is covered, in points.
const SCREENS: [(&str, [f32; 3]); 3] = [("iphone", [874.0, 402.0, 62.0]), ("ipad", [1180.0, 820.0, 0.0]), ("ipad-large", [1376.0, 1032.0, 0.0])];

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(at) = args.iter().position(|arg| arg == "--screen") {
        let name = args.get(at + 1).cloned().unwrap_or_default();
        let Some((_, [wide, tall, side])) = SCREENS.iter().find(|screen| screen.0 == name) else {
            eprintln!("--screen needs iphone, ipad or ipad-large.");
            std::process::exit(2);
        };
        stage::use_screen(*wide, *tall, *side);
        args.drain(at..at + 2);
    }
    if let [dir, flag, id] = args.as_slice() {
        if flag == "--film" {
            if let Err(e) = film(Path::new(dir), id) {
                eprintln!("Filming failed: {e}");
                std::process::exit(1);
            }
            return;
        }
    }
    if let [flag, to] = args.as_slice() {
        if flag == "--icon" {
            if let Err(e) = icon(Path::new(to)) {
                eprintln!("The icon was not drawn: {e}");
                std::process::exit(1);
            }
            return;
        }
    }
    let (dir, packed, only) = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [dir] => (PathBuf::from(dir), None, None),
        [dir, "--packages", folder] => (PathBuf::from(dir), Some(PathBuf::from(folder)), None),
        [dir, "--only", ids] => (PathBuf::from(dir), None, Some(ids.to_string())),
        _ => {
            eprintln!("arcade-check DIR [--packages FOLDER | --only GAME,GAME | --film GAME]\n  Plays scripted rounds of the built-in games and saves pictures and sound to DIR.\n  With --packages, also loads and tries every game package in FOLDER.\n  With --only, plays only the rounds of those games, by their ids.\n  With --film, saves only a clip of one game, as a picture for each frame.\n  With --screen iphone, ipad or ipad-large as well, does it on a screen of that shape, worked by touch.\narcade-check --icon FILE\n  Draws the iPhone and iPad app's icon, as a BMP.");
            std::process::exit(2);
        }
    };
    if let Err(e) = run(&dir, packed.as_deref(), only.as_deref()) {
        eprintln!("Check failed: {e}");
        std::process::exit(1);
    }
}

//! Rounds of the games that are played with the hands, by stand-in hands:
//! one-player rounds, then two-player ones.

use arcade_sdk::{Cursor, Game, Gesture, HandPose, Input, Out, distance_to_stretch};
use blade_rush::BladeRush;
use bubble_pop::{BubblePop, Mode};
use catch::{Catch, What};
use chop_chop::{ChopChop, Chopper};
use drum_roll::{DrumRoll, Drummer};
use goalie::Goalie;
use volleyball::Volleyball;
use whack_a_mole::WhackAMole;

use crate::stage::{DT, HEIGHT, Press, Recorder, width, frame, level, open_hand, settle, strict};

/// How fast the stand-in hand swipes, in pixels per second.
const SWIPE_SPEED: f32 = 3000.0;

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

pub fn blade_rush(rec: &mut Recorder) -> Result<(), String> {
    println!("Blade Rush");
    let (w, h) = (width() as f32, HEIGHT as f32);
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
        rec.roll(&game, &input)?;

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

/// Blade Rush's Just fruit mode: key 2 starts it, the same stand-in hand
/// plays it, and no spike ball may ever appear.
pub fn just_fruit(rec: &mut Recorder) -> Result<(), String> {
    println!("Blade Rush, just fruit");
    let (w, h) = (width() as f32, HEIGHT as f32);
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

pub fn bubble_pop(rec: &mut Recorder) -> Result<(), String> {
    println!("Bubble Pop");
    let (w, h) = (width() as f32, HEIGHT as f32);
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
        rec.roll(&game, &input)?;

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
    let (w, h) = (width() as f32, HEIGHT as f32);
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
        rec.roll(&*game, &input)?;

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
pub fn volleyball(rec: &mut Recorder) -> Result<(), String> {
    let (w, h) = (width() as f32, HEIGHT as f32);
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

/// Catch: one palm carries the pan under the lowest fruit, and steps aside
/// from a spike ball about to land in it.
pub fn catch(rec: &mut Recorder) -> Result<(), String> {
    let (w, h) = (width() as f32, HEIGHT as f32);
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
pub fn goalie(rec: &mut Recorder) -> Result<(), String> {
    let (w, h) = (width() as f32, HEIGHT as f32);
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
pub fn whack_a_mole(rec: &mut Recorder) -> Result<(), String> {
    let (w, h) = (width() as f32, HEIGHT as f32);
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

/// Chop Chop: two hands chopping, one three times a second and the other a
/// little over twice.
pub fn chop_chop(rec: &mut Recorder) -> Result<(), String> {
    let (w, h) = (width() as f32, HEIGHT as f32);
    let mut game = ChopChop::new(false, 20270105);
    let choppers = [Chopper::new(w * 0.4, 3.0, 0.2), Chopper::new(w * 0.6, 2.2, 0.2)];
    shell_round(rec, 83, "chop-chop", &mut game, 120, |game, _| (0..2).map(|i| choppers[i].hand(i as u32 + 1, 0, game.clock(), h)).collect())
}

/// Drum Roll: a hand on each drum, the left one hitting four times a second
/// and the right one three.
pub fn drum_roll(rec: &mut Recorder) -> Result<(), String> {
    let (w, h) = (width() as f32, HEIGHT as f32);
    let mut game = DrumRoll::new(false, 20270108);
    let drummers = [Drummer::new(w * 0.36, 4.0, 0.2), Drummer::new(w * 0.64, 3.0, 0.2)];
    shell_round(rec, 95, "drum-roll", &mut game, 160, |game, _| (0..2).map(|i| drummers[i].hand(i as u32 + 1, 0, game.clock(), h)).collect())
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
    let (w, h) = (width() as f32, HEIGHT as f32);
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
        Self { at: [(width() as f32 * 0.25, y), (width() as f32 * 0.75, y)], speed }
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
    (x >= width() as f32 / 2.0) == (player == 1)
}

pub fn two_players(rec: &mut Recorder) -> Result<(), String> {
    let (w, h) = (width() as f32, HEIGHT as f32);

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

    // Catch: each pan goes under the lowest fruit on its half.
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

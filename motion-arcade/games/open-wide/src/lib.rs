//! Open Wide: food falls from the sky, and you catch it in your mouth.
//!
//! The host finds every face the camera can see and reads its mouth, and
//! everyone in view plays, up to four. Each face is a player, with their own
//! score beside a picture of their face. Food falls near each player in
//! turn: get your mouth under it, open wide, and it is eaten when it reaches
//! your mouth. Each thing eaten scores, more for each one in a row. Some of
//! what falls is gross: a smelly sock, a fish bone, a bug. Eat one and you
//! lose points, so shut your mouth or move away. A round lasts 45 seconds,
//! and things fall faster and more often as it goes.

use arcade_sdk::fruit;
use arcade_sdk::party::{self, Roster, Seat};
use arcade_sdk::ui::{self, AMBER, Front, GREEN, MUTED, PAPER, Phase, Popups, Shell, Standing};
use arcade_sdk::{Face, Game, Input, Level, Out, Rng, Sfx, Shapes, Wave, distance_to_stretch, note, rgb};

pub const ROUND_SECONDS: f32 = 45.0;
/// Food scores this, and this much more for each one eaten before it in a
/// row, up to `MOST_POINTS`.
pub const POINTS: u32 = 10;
pub const STREAK_POINTS: u32 = 2;
pub const MOST_POINTS: u32 = 20;
/// Eating something gross costs this many points and ends the run.
pub const GROSS_COST: u32 = 20;
/// The count before the first thing falls.
const COUNTDOWN: f32 = 3.0;
/// How far open a mouth must be to eat: the gap between the lips as a share
/// of the mouth's width. It counts as shut again under 0.7 of this.
pub const OPEN: f32 = 0.18;
/// How near the middle of the mouth a thing must come, in face radii (half
/// the height of the face).
pub const BITE: f32 = 0.45;
/// How long a thing takes to fall the height of the screen, and the time
/// between one thing and the next for each player, at the start and at the
/// end of the round.
pub const FALL: (f32, f32) = (3.4, 2.4);
pub const GAP: (f32, f32) = (1.4, 0.85);
/// The share of things that are gross, at the start and at the end.
pub const GROSS: (f32, f32) = (0.2, 0.3);
/// How far to either side of a player's mouth their things fall, in face radii.
pub const SPREAD: f32 = 3.0;
const RED: u32 = 0xFF4D5E;
const SICK: u32 = 0x8BC34A;

/// The numbers that differ between the difficulty levels. Pairs are the
/// value at the start and at the end of the round.
pub struct Tuning {
    /// Whether a mouth has to be open to eat. On Kids any mouth eats, so
    /// gross things have to be stepped away from.
    pub must_open: bool,
    pub open: f32,
    pub bite: f32,
    pub fall: (f32, f32),
    pub gap: (f32, f32),
    pub gross: (f32, f32),
    pub spread: f32,
}

pub fn tuning(level: Level) -> Tuning {
    level.pick(
        Tuning { must_open: false, open: 0.0, bite: 0.62, fall: (4.4, 3.6), gap: (1.9, 1.4), gross: (0.1, 0.15), spread: 1.6 },
        Tuning { must_open: true, open: OPEN, bite: BITE, fall: FALL, gap: GAP, gross: GROSS, spread: SPREAD },
        Tuning { must_open: true, open: 0.24, bite: 0.38, fall: (2.6, 1.8), gap: (1.05, 0.6), gross: (0.3, 0.4), spread: 4.5 },
    )
}

fn lerp(range: (f32, f32), k: f32) -> f32 {
    range.0 + (range.1 - range.0) * k.clamp(0.0, 1.0)
}

/// What can fall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Fruit(fruit::Kind),
    Donut,
    Cookie,
    Sock,
    FishBone,
    Bug,
}

impl Kind {
    pub const GROSS: [Kind; 3] = [Kind::Sock, Kind::FishBone, Kind::Bug];

    pub fn is_gross(self) -> bool {
        Kind::GROSS.contains(&self)
    }

    /// Something good to eat: one of the eleven fruit, a donut or a cookie.
    fn food(rng: &mut Rng) -> Kind {
        match rng.below(fruit::Kind::FRUIT.len() + 4) {
            i if i < fruit::Kind::FRUIT.len() => Kind::Fruit(fruit::Kind::FRUIT[i]),
            i if (i - fruit::Kind::FRUIT.len()) % 2 == 0 => Kind::Donut,
            _ => Kind::Cookie,
        }
    }
}

/// One thing falling.
#[derive(Clone, Debug)]
pub struct Thing {
    pub kind: Kind,
    pub x: f32,
    pub y: f32,
    /// Where it was a frame ago, so a mouth it passes between frames still eats it.
    before: f32,
    /// Pixels a second.
    pub speed: f32,
    pub r: f32,
    rot: f32,
    spin: f32,
}

/// What the game keeps for each player.
#[derive(Default)]
pub struct Eater {
    face: Option<Face>,
    /// Whether their mouth counts as open right now.
    open: bool,
    pub score: u32,
    pub eaten: u32,
    pub gross: u32,
    streak: u32,
    pub best_streak: u32,
    /// Seconds until their next thing falls.
    next: f32,
    /// 1 just after eating food, or something gross, fading to 0.
    chomp: f32,
    sick: f32,
}

impl Eater {
    /// How near the mouth a thing must come to be eaten, in pixels.
    fn reach(&self, t: &Tuning) -> f32 {
        self.face.map_or(0.0, |face| face.radius * t.bite)
    }
}

pub struct OpenWide {
    level: Level,
    shell: Shell,
    rng: Rng,
    /// Seconds left of the count, then seconds into the round.
    countdown: f32,
    clock: f32,
    players: Roster<Eater>,
    things: Vec<Thing>,
    /// Seconds until a thing falls with nobody in view, so the screen is not empty.
    idle: f32,
    popups: Popups,
}

impl OpenWide {
    /// With `saved` false, scores are not read from or written to disk.
    pub fn new(saved: bool, seed: u64) -> Self {
        Self {
            level: Level::Normal,
            shell: Shell::new("open-wide", saved),
            rng: Rng::new(seed),
            countdown: COUNTDOWN,
            clock: 0.0,
            players: Roster::new(),
            things: Vec::new(),
            idle: 1.0,
            popups: Popups::default(),
        }
    }

    fn begin(&mut self) {
        (self.countdown, self.clock, self.idle) = (COUNTDOWN, 0.0, 1.0);
        self.players.clear();
        self.things.clear();
        self.popups.clear();
    }

    /// For the test bot: the centre of the button that starts a round, if one is showing.
    pub fn button(&self) -> Option<(f32, f32)> {
        self.shell.button()
    }

    /// For the test bot: what is falling.
    pub fn things(&self) -> &[Thing] {
        &self.things
    }

    /// For the test bot: each player's (score, eaten, gross things eaten, best run), by number.
    pub fn standings(&self) -> Vec<(u32, u32, u32, u32)> {
        self.players.seats.iter().map(|s| (s.data.score, s.data.eaten, s.data.gross, s.data.best_streak)).collect()
    }

    /// For the test bot: seconds into the round, once the count is over.
    pub fn clock(&self) -> f32 {
        self.clock
    }

    pub fn playing(&self) -> bool {
        self.shell.playing()
    }

    fn drop_thing(&mut self, x: f32, r: f32, w: f32, h: f32) {
        let k = self.clock / ROUND_SECONDS;
        let t = tuning(self.level);
        let kind = if self.rng.unit() < lerp(t.gross, k) { Kind::GROSS[self.rng.below(Kind::GROSS.len())] } else { Kind::food(&mut self.rng) };
        self.things.push(Thing {
            kind,
            x: x.clamp(r, w - r),
            y: -r,
            before: -r,
            speed: (h + 2.0 * r) / lerp(t.fall, k),
            r,
            rot: self.rng.range(0.0, std::f32::consts::TAU),
            spin: self.rng.range(-1.6, 1.6),
        });
    }

    fn update_round(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        let dt = input.dt.min(0.05);
        let u = h / 900.0;
        let t = tuning(self.level);
        let people: Vec<(u32, f32, f32)> = input.faces.iter().map(|face| (face.id, face.center.0, face.center.1)).collect();
        // Newcomers join before the first thing falls, not in the middle of a round.
        let sitting = self.players.seat(&people, self.countdown > 0.0, dt, w, Eater::default);
        for (seat, person) in self.players.seats.iter_mut().zip(&sitting) {
            let eater = &mut seat.data;
            eater.face = person.map(|i| input.faces[i]);
            eater.open = match eater.face {
                None => false,
                Some(_) if !t.must_open => true,
                Some(face) => face.open >= if eater.open { t.open * 0.7 } else { t.open },
            };
            eater.chomp = (eater.chomp - dt * 3.0).max(0.0);
            eater.sick = (eater.sick - dt * 1.2).max(0.0);
        }
        if self.countdown > 0.0 {
            let before = self.countdown;
            self.countdown -= dt;
            if self.countdown.ceil() < before.ceil() && self.countdown > 0.0 {
                out.play(ui::sfx_tick());
            }
            if self.countdown <= 0.0 {
                self.players.number_from_left();
            }
            return;
        }
        self.clock += dt;
        let k = self.clock / ROUND_SECONDS;

        // Each player in view gets their own things, falling near their mouth.
        for i in 0..self.players.len() {
            let eater = &mut self.players.seats[i].data;
            let Some(face) = eater.face else { continue };
            eater.next -= dt;
            if eater.next <= 0.0 {
                eater.next = lerp(t.gap, k) * self.rng.range(0.8, 1.2);
                let x = face.mouth.0 + self.rng.range(-t.spread, t.spread) * face.radius;
                self.drop_thing(x, (face.radius * 0.5).clamp(24.0 * u, 46.0 * u), w, h);
            }
        }
        if self.players.is_empty() {
            self.idle -= dt;
            if self.idle <= 0.0 {
                self.idle = 1.2;
                let x = self.rng.range(0.15, 0.85) * w;
                self.drop_thing(x, 36.0 * u, w, h);
            }
        }

        for thing in &mut self.things {
            thing.before = thing.y;
            thing.y += thing.speed * dt;
            thing.rot += thing.spin * dt;
        }
        // A thing is eaten by the nearest open mouth it comes within reach of.
        let mut i = 0;
        while i < self.things.len() {
            let thing = &self.things[i];
            let eaten_by = self
                .players
                .seats
                .iter()
                .enumerate()
                .filter(|(_, seat)| seat.data.open)
                .filter_map(|(s, seat)| {
                    let face = seat.data.face?;
                    let gap = distance_to_stretch(face.mouth, (thing.x, thing.before), (thing.x, thing.y));
                    (gap < seat.data.reach(&t)).then_some((s, gap))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let Some((s, _)) = eaten_by else {
                i += 1;
                continue;
            };
            let thing = self.things.remove(i);
            let eater = &mut self.players.seats[s].data;
            let face = eater.face.unwrap_or_default();
            let above = face.center.1 - face.radius * 1.5;
            if thing.kind.is_gross() {
                eater.score = eater.score.saturating_sub(GROSS_COST);
                (eater.gross, eater.streak, eater.sick) = (eater.gross + 1, 0, 1.0);
                self.popups.add(face.center.0, above, format!("YUCK! -{GROSS_COST}"), RED);
                out.play_at(Sfx::new(Wave::Square, 180.0, 70.0, 0.35, 0.28), thing.x, w);
                out.play_at(Sfx::new(Wave::Sine, 300.0, 140.0, 0.4, 0.2).after(0.05), thing.x, w);
            } else {
                let points = (POINTS + STREAK_POINTS * eater.streak).min(MOST_POINTS);
                eater.score += points;
                (eater.eaten, eater.streak, eater.chomp) = (eater.eaten + 1, eater.streak + 1, 1.0);
                eater.best_streak = eater.best_streak.max(eater.streak);
                self.popups.add(face.center.0, above, format!("+{points}"), GREEN);
                let step = eater.streak.min(10) as f32;
                out.play_at(Sfx::new(Wave::Noise, 1800.0, 600.0, 0.07, 0.3), thing.x, w);
                out.play_at(Sfx::new(Wave::Triangle, note(3.0 + step), note(3.0 + step), 0.12, 0.25).after(0.04), thing.x, w);
            }
        }
        self.things.retain(|thing| thing.y - thing.r < h);

        if self.clock >= ROUND_SECONDS {
            self.things.clear();
            if self.players.len() >= 2 {
                self.shell.finish_versus(out);
            } else {
                let score = self.players.seats.first().map_or(0, |seat| seat.data.score);
                self.shell.finish(score, out);
            }
        }
    }
}

/// Where a player's face is in the camera picture, a little wider than the face.
fn spot(eater: &Eater) -> Option<party::Spot> {
    eater.face.map(|face| (face.center.0, face.center.1, face.radius * 1.15))
}

/// One line about a player's round, for the results.
fn summary(seat: &Seat<Eater>) -> String {
    let p = &seat.data;
    format!("{} EATEN   BEST RUN {}   {} GROSS", p.eaten, p.best_streak, p.gross)
}

impl Game for OpenWide {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        self.level = input.level;
        if self.shell.menus(input, w, h, out) {
            self.begin();
        }
        self.popups.update(input.dt, h);
        if self.shell.playing() {
            self.update_round(input, w, h, out);
        } else {
            // On the menus the players' pictures follow their faces.
            let people: Vec<(u32, f32, f32)> = input.faces.iter().map(|face| (face.id, face.center.0, face.center.1)).collect();
            let sitting = self.players.seat(&people, false, input.dt, w, Eater::default);
            for (seat, person) in self.players.seats.iter_mut().zip(&sitting) {
                seat.data.face = person.map(|i| input.faces[i]);
            }
        }
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, u) = (g.w, g.unit());
        match self.shell.phase {
            Phase::Ready => {
                let t = tuning(input.level);
                let tagline = if t.must_open {
                    "OPEN WIDE UNDER THE FOOD. SHUT YOUR MOUTH FOR ANYTHING GROSS."
                } else {
                    "GET YOUR MOUTH UNDER THE FOOD. KEEP AWAY FROM ANYTHING GROSS."
                };
                let rules = format!("45 SECONDS   EVERY BITE IN A ROW SCORES MORE   GROSS THINGS COST {GROSS_COST} POINTS");
                self.shell.draw_ready(g, input, &Front { title: "OPEN WIDE", tagline, rules: &rules });
                cover(g, w / 2.0, 150.0 * u, u * 1.25);
                let people = match input.faces.len() {
                    0 => ("NO FACE IN VIEW YET. COME NEAR ENOUGH FOR THE CAMERA TO SEE YOUR MOUTH.".to_string(), AMBER),
                    1 => ("1 FACE IN VIEW. EVERYONE IN VIEW PLAYS, UP TO 4.".to_string(), GREEN),
                    n => (format!("{n} FACES IN VIEW. EVERYONE IN VIEW PLAYS, UP TO 4."), GREEN),
                };
                g.text_centered(w / 2.0, 552.0 * u, 2.4 * u, &people.0, rgb(people.1, 1.0));
            }
            Phase::Playing => self.render_round(g, input),
            Phase::Over { .. } => {
                if self.players.len() >= 2 {
                    let standings: Vec<Standing> = self
                        .players
                        .seats
                        .iter()
                        .map(|seat| Standing {
                            label: seat.label(),
                            color: seat.color(),
                            score: seat.data.score,
                            detail: summary(seat),
                            portrait: Some(spot(&seat.data)),
                        })
                        .collect();
                    self.shell.draw_standings(g, input, "OPEN WIDE   ROUND OVER", &standings);
                    return;
                }
                let player = self.players.seats.first().map(|seat| &seat.data);
                let stats = [
                    ("EATEN", player.map_or(0, |p| p.eaten).to_string(), PAPER),
                    ("BEST RUN", player.map_or(0, |p| p.best_streak).to_string(), AMBER),
                    ("GROSS THINGS", player.map_or(0, |p| p.gross).to_string(), if player.is_some_and(|p| p.gross > 0) { SICK } else { PAPER }),
                ];
                self.shell.draw_over(g, input, "OPEN WIDE   ROUND OVER", player.map_or(0, |p| p.score), stats);
            }
        }
    }

    fn camera_brightness(&self) -> f32 {
        if self.shell.playing() { 0.85 } else { 0.3 }
    }

    fn in_play(&self) -> bool {
        self.shell.playing()
    }

    fn wants_faces(&self) -> bool {
        true
    }
}

impl OpenWide {
    fn render_round(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());
        let t = tuning(self.level);

        // A face that is not a player's, ringed in grey.
        for face in &input.faces {
            if !self.players.seats.iter().any(|seat| seat.id == Some(face.id)) {
                g.arc(face.center.0, face.center.1, face.radius * 1.15, 4.0 * u, 1.0, rgb(ui::DIM, 0.7));
            }
        }
        // Each player: their tag over their head, and a ring round their mouth
        // that is green while it will eat.
        for seat in &self.players.seats {
            let (eater, Some(face)) = (&seat.data, seat.data.face) else { continue };
            party::head_tag(g, (face.center.0, face.center.1, face.radius * 1.15), &seat.tag(), seat.color(), 1.0);
            if eater.sick > 0.0 {
                g.circle(face.center.0, face.center.1, face.radius * 1.15, rgb(SICK, 0.38 * eater.sick));
            }
            let reach = eater.reach(&t);
            let (color, alpha) = if eater.open { (GREEN, 1.0) } else { (PAPER, 0.55) };
            g.arc(face.mouth.0, face.mouth.1, reach * (1.0 + 0.25 * eater.chomp), (4.0 + 4.0 * eater.chomp) * u, 1.0, rgb(color, alpha));
            if t.must_open && !eater.open && self.countdown <= 0.0 && self.clock < 8.0 {
                g.text_centered(face.mouth.0, face.mouth.1 + reach + 10.0 * u, 2.2 * u, "OPEN WIDE", rgb(PAPER, 0.9));
            }
        }

        for thing in &self.things {
            draw_thing(g, thing.kind, thing.x, thing.y, thing.r, thing.rot);
        }

        ui::timer_bar(g, if self.countdown > 0.0 { ROUND_SECONDS } else { ROUND_SECONDS - self.clock }, ROUND_SECONDS);
        for (row, seat) in self.players.seats.iter().enumerate() {
            let alpha = if seat.in_view() { 1.0 } else { 0.45 };
            party::score_row(g, row, self.players.len(), &seat.tag(), seat.color(), seat.data.score, spot(&seat.data), None, alpha);
        }
        if self.players.len() == 1 {
            let best = self.shell.scores.best().map_or("NO BEST YET".to_string(), |b| format!("BEST {b}"));
            g.text(52.0 * u, 104.0 * u, 2.2 * u, &best, rgb(MUTED, 1.0));
        }
        self.popups.draw(g);

        if self.countdown > 0.0 {
            g.text_centered(w / 2.0, h * 0.5 - 100.0 * u, 20.0 * u, &format!("{}", self.countdown.ceil() as u32), rgb(PAPER, 1.0));
            let how = if t.must_open { "OPEN WIDE FOR FOOD.   SHUT YOUR MOUTH FOR ANYTHING GROSS." } else { "CATCH THE FOOD IN YOUR MOUTH.   KEEP AWAY FROM ANYTHING GROSS." };
            g.text_centered(w / 2.0, h * 0.5 + 60.0 * u, 3.0 * u, how, rgb(MUTED, 1.0));
        }
        if input.faces.is_empty() {
            g.text_centered(w / 2.0, h - 120.0 * u, 3.0 * u, "COME NEAR ENOUGH FOR THE CAMERA TO SEE YOUR FACE", rgb(AMBER, 1.0));
        }
        ui::tracking_chip(g, input);
        ui::chip(g, true, "ESC = PAUSE", None);
    }
}

/// Wavy green lines rising from something that smells.
fn stink(g: &mut Shapes, x: f32, y: f32, r: f32) {
    g.circle(x, y, r * 1.25, rgb(SICK, 0.22));
    for side in [-0.55, 0.0, 0.55] {
        let mut from = (x + side * r, y - r * 0.75);
        for step in 1..=4 {
            let k = step as f32;
            let to = (x + side * r + (k * 1.7).sin() * r * 0.16, y - r * (0.75 + 0.2 * k));
            g.line(from.0, from.1, to.0, to.1, r * 0.09, rgb(SICK, 0.85 - 0.15 * k));
            from = to;
        }
    }
}

/// Draws one falling thing, centred on (`x`, `y`) with radius `r`.
pub fn draw_thing(g: &mut Shapes, kind: Kind, x: f32, y: f32, r: f32, rot: f32) {
    // A point in the thing's own space, where 1.0 is its radius.
    let (sin, cos) = rot.sin_cos();
    let at = |dx: f32, dy: f32| (x + (dx * cos - dy * sin) * r, y + (dx * sin + dy * cos) * r);
    match kind {
        Kind::Fruit(kind) => fruit::draw(g, kind, x, y, r, rot, false),
        Kind::Donut => {
            g.arc(x, y, r * 0.62, r * 0.76, 1.0, rgb(0xC98B4B, 1.0));
            g.arc(x, y, r * 0.62, r * 0.5, 1.0, rgb(0xFF8FC7, 1.0));
            let sprinkles = [(0.0, -0.62, 0x4D8DFF), (0.55, -0.3, 0xFFF3A6), (0.5, 0.4, 0x7BD88F), (-0.1, 0.64, 0xFFFFFF), (-0.6, 0.2, 0x4D8DFF), (-0.45, -0.45, 0xFFF3A6)];
            for (i, (dx, dy, color)) in sprinkles.into_iter().enumerate() {
                let p = at(dx, dy);
                g.bar(p.0, p.1, r * 0.1, r * 0.04, rot + i as f32 * 1.1, rgb(color, 1.0));
            }
        }
        Kind::Cookie => {
            g.circle(x, y, r, rgb(0xB9783A, 1.0));
            g.circle(x, y, r * 0.9, rgb(0xD9A05B, 1.0));
            for (dx, dy, size) in [(-0.4, -0.3, 0.16), (0.3, -0.45, 0.13), (0.45, 0.2, 0.17), (-0.15, 0.4, 0.14), (-0.55, 0.25, 0.1), (0.05, -0.05, 0.12)] {
                let p = at(dx, dy);
                g.circle(p.0, p.1, r * size, rgb(0x5A3418, 1.0));
            }
        }
        Kind::Sock => {
            stink(g, x, y, r);
            // The leg, the heel and the foot, with a striped cuff.
            let (top, heel, toe) = (at(-0.25, -0.85), at(-0.25, 0.35), at(0.55, 0.55));
            g.line(top.0, top.1, heel.0, heel.1, r * 0.62, rgb(0xB8B59A, 1.0));
            g.circle(top.0, top.1, r * 0.31, rgb(0xB8B59A, 1.0));
            g.line(heel.0, heel.1, toe.0, toe.1, r * 0.62, rgb(0xB8B59A, 1.0));
            g.circle(heel.0, heel.1, r * 0.31, rgb(0x8E8B70, 1.0));
            for dy in [-0.8, -0.58] {
                let p = at(-0.25, dy);
                g.bar(p.0, p.1, r * 0.31, r * 0.06, rot, rgb(0xD9534F, 1.0));
            }
            let stain = at(0.2, 0.48);
            g.circle(stain.0, stain.1, r * 0.13, rgb(0x7A8450, 1.0));
        }
        Kind::FishBone => {
            stink(g, x, y, r);
            let bone = rgb(0xEDE8D8, 1.0);
            let (head, tail) = (at(-0.6, 0.0), at(0.6, 0.0));
            g.line(head.0, head.1, tail.0, tail.1, r * 0.1, bone);
            for (i, dx) in [-0.2, 0.05, 0.3].into_iter().enumerate() {
                let long = 0.42 - 0.08 * i as f32;
                let (a, b) = (at(dx, -long), at(dx + 0.1, long));
                g.line(a.0, a.1, b.0, b.1, r * 0.08, bone);
            }
            g.circle(head.0, head.1, r * 0.3, bone);
            let eye = at(-0.66, -0.06);
            g.circle(eye.0, eye.1, r * 0.08, rgb(0x2B2B33, 1.0));
            let (up, down) = (at(0.92, -0.36), at(0.92, 0.36));
            g.line(tail.0, tail.1, up.0, up.1, r * 0.1, bone);
            g.line(tail.0, tail.1, down.0, down.1, r * 0.1, bone);
        }
        Kind::Bug => {
            stink(g, x, y, r);
            let dark = rgb(0x2B2B33, 1.0);
            for dy in [-0.3, 0.05, 0.4] {
                let (a, b) = (at(-0.85, dy - 0.15), at(0.85, dy - 0.15));
                let (ka, kb) = (at(-0.55, dy), at(0.55, dy));
                g.line(a.0, a.1, ka.0, ka.1, r * 0.07, dark);
                g.line(ka.0, ka.1, kb.0, kb.1, r * 0.07, dark);
                g.line(kb.0, kb.1, b.0, b.1, r * 0.07, dark);
            }
            let (body, head) = (at(0.0, 0.12), at(0.0, -0.6));
            g.ellipse(body.0, body.1, r * 0.5, r * 0.64, rot, rgb(0x5B3A1E, 1.0));
            g.ellipse(body.0, body.1, r * 0.04, r * 0.6, rot, dark);
            g.circle(head.0, head.1, r * 0.26, dark);
            for side in [-1.0, 1.0] {
                let (a, b) = (at(side * 0.1, -0.8), at(side * 0.4, -1.05));
                g.line(a.0, a.1, b.0, b.1, r * 0.05, dark);
                let shine = at(side * 0.22, -0.05);
                g.ellipse(shine.0, shine.1, r * 0.1, r * 0.2, rot, rgb(0x8A5A30, 1.0));
            }
        }
    }
}

/// The picture on this game's library card: a face with its mouth open
/// under falling food, and a smelly sock to one side.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    let color = party::COLORS[0];
    let (x, y, r) = (cx - 10.0 * u, cy + 14.0 * u, 44.0 * u);
    g.circle(x, y, r, rgb(color, 1.0));
    for side in [-1.0, 1.0] {
        g.circle(x + side * r * 0.36, y - r * 0.28, r * 0.12, rgb(0x0E1116, 1.0));
    }
    g.ellipse(x, y + r * 0.34, r * 0.34, r * 0.4, 0.0, rgb(0x0E1116, 1.0));
    g.ellipse(x, y + r * 0.52, r * 0.2, r * 0.16, 0.0, rgb(0xFF6B81, 1.0));
    draw_thing(g, Kind::Fruit(fruit::Kind::Strawberry), x + 2.0 * u, cy - 44.0 * u, 16.0 * u, 0.2);
    draw_thing(g, Kind::Donut, cx - 110.0 * u, cy - 26.0 * u, 22.0 * u, 0.4);
    draw_thing(g, Kind::Cookie, cx + 78.0 * u, cy - 38.0 * u, 19.0 * u, 0.0);
    draw_thing(g, Kind::Sock, cx + 132.0 * u, cy + 22.0 * u, 24.0 * u, -0.2);
}

arcade_sdk::export_game!(open_wide, OpenWide, cover);

/// A face in the middle of the picture at (`x`, `y`), `radius` from its
/// middle to its chin, its mouth `open` wide. For tests and the scripted checks.
pub fn face_at(id: u32, x: f32, y: f32, radius: f32, open: f32) -> Face {
    Face { id, center: (x, y), radius, mouth: (x, y + radius * 0.45), mouth_width: radius * 0.7, open }
}

/// A stand-in player for tests and the scripted checks: where their face
/// is, how far it can move in a second, and whether they know to leave
/// gross things alone.
pub struct Muncher {
    pub home: f32,
    pub x: f32,
    pub speed: f32,
    pub fussy: bool,
    pub open: f32,
}

impl Muncher {
    pub const Y: f32 = 420.0;
    pub const RADIUS: f32 = 72.0;

    pub fn new(home: f32, speed: f32, fussy: bool) -> Self {
        Self { home, x: home, speed, fussy, open: 0.0 }
    }

    pub fn face(&self, id: u32) -> Face {
        face_at(id, self.x, Self::Y, Self::RADIUS, self.open)
    }

    /// Moves under the food that will reach mouth height next and opens
    /// wide for it. If fussy, shuts their mouth and steps away for anything
    /// gross; if not, goes for gross things like any other.
    pub fn step(&mut self, things: &[Thing], level: Level, dt: f32) {
        let mouth = Self::Y + Self::RADIUS * 0.45;
        let reach = Self::RADIUS * tuning(level).bite;
        let (near, wide) = (3.0 * Self::RADIUS, 3.2 * Self::RADIUS);
        let coming = |thing: &&Thing| thing.y < mouth + thing.r && (thing.x - self.home).abs() < wide;
        let time_left = |thing: &Thing| (mouth - thing.y) / thing.speed;
        let gross = things.iter().filter(coming).filter(|t| t.kind.is_gross() && mouth - t.y < near).min_by(|a, b| time_left(a).total_cmp(&time_left(b)));
        let food = things
            .iter()
            .filter(coming)
            // Someone who is not fussy goes for everything.
            .filter(|t| !(self.fussy && t.kind.is_gross()))
            // Food it can get under in time.
            .filter(|t| (t.x - self.x).abs() <= self.speed * time_left(t).max(0.0) + reach * 0.5)
            .min_by(|a, b| time_left(a).total_cmp(&time_left(b)));
        let mut want = food.map_or(self.x, |t| t.x);
        self.open = if food.is_some_and(|t| mouth - t.y < near) { 0.5 } else { 0.02 };
        if let Some(gross) = gross.filter(|_| self.fussy) {
            if (gross.x - self.x).abs() < reach * 2.2 {
                // Shut, and out from under it, towards home.
                self.open = 0.02;
                let away = if self.home >= gross.x { 1.0 } else { -1.0 };
                want = gross.x + away * reach * 2.6;
            }
        }
        self.x += (want - self.x).clamp(-self.speed * dt, self.speed * dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 1440.0;
    const H: f32 = 900.0;
    const DT: f32 = 1.0 / 120.0;

    fn frame(level: Level, faces: Vec<Face>, confirm: bool) -> Input {
        Input { dt: DT, level, faces, confirm, ..Default::default() }
    }

    /// A round past its count with these faces in view, and nothing falling.
    fn round_with(level: Level, faces: &[Face]) -> OpenWide {
        let mut game = OpenWide::new(false, 7);
        game.update(&frame(level, faces.to_vec(), true), W, H, &mut Out::default());
        while game.countdown > 0.0 {
            game.update(&frame(level, faces.to_vec(), false), W, H, &mut Out::default());
        }
        // Nothing of the game's own falls for a while.
        game.players.seats.iter_mut().for_each(|seat| seat.data.next = 30.0);
        game
    }

    /// Drops one thing from just above mouth height at `x` and plays on for
    /// half a second.
    fn feed(game: &mut OpenWide, level: Level, faces: &[Face], kind: Kind, x: f32) {
        game.things.push(Thing { kind, x, y: 300.0, before: 300.0, speed: 400.0, r: 34.0, rot: 0.0, spin: 0.0 });
        for _ in 0..60 {
            game.update(&frame(level, faces.to_vec(), false), W, H, &mut Out::default());
        }
    }

    const APPLE: Kind = Kind::Fruit(fruit::Kind::Apple);

    #[test]
    fn food_that_reaches_an_open_mouth_is_eaten_and_a_run_scores_more() {
        let faces = [face_at(1, 700.0, 420.0, 72.0, 0.4)];
        let mut game = round_with(Level::Normal, &faces);
        feed(&mut game, Level::Normal, &faces, APPLE, 700.0);
        assert_eq!(game.standings(), [(10, 1, 0, 1)]);
        assert!(game.things.is_empty(), "the apple is gone");
        feed(&mut game, Level::Normal, &faces, Kind::Donut, 710.0);
        feed(&mut game, Level::Normal, &faces, Kind::Cookie, 690.0);
        // 10, then 12, then 14.
        assert_eq!(game.standings(), [(36, 3, 0, 3)]);
    }

    #[test]
    fn a_shut_mouth_eats_nothing_and_food_beside_the_mouth_falls_past() {
        let shut = [face_at(1, 700.0, 420.0, 72.0, 0.05)];
        let mut game = round_with(Level::Normal, &shut);
        feed(&mut game, Level::Normal, &shut, APPLE, 700.0);
        assert_eq!(game.standings(), [(0, 0, 0, 0)]);
        // Open, but the food comes down by the ear.
        let open = [face_at(1, 700.0, 420.0, 72.0, 0.4)];
        let mut game = round_with(Level::Normal, &open);
        feed(&mut game, Level::Normal, &open, APPLE, 700.0 + 72.0);
        assert_eq!(game.standings(), [(0, 0, 0, 0)]);
        assert_eq!(game.things.len(), 1, "it is still falling");
    }

    #[test]
    fn a_mouth_only_just_shut_again_stays_open_until_it_is_well_shut() {
        let mut game = round_with(Level::Normal, &[face_at(1, 700.0, 420.0, 72.0, 0.3)]);
        let open_at = |game: &mut OpenWide, open: f32| {
            game.update(&frame(Level::Normal, vec![face_at(1, 700.0, 420.0, 72.0, open)], false), W, H, &mut Out::default());
            game.players.seats[0].data.open
        };
        assert!(open_at(&mut game, OPEN * 0.8), "still open at four fifths of the way");
        assert!(!open_at(&mut game, OPEN * 0.6));
        assert!(!open_at(&mut game, OPEN * 0.8), "and not open again until it passes the mark");
        assert!(open_at(&mut game, OPEN * 1.1));
    }

    #[test]
    fn eating_something_gross_costs_points_and_ends_the_run() {
        let faces = [face_at(1, 700.0, 420.0, 72.0, 0.4)];
        let mut game = round_with(Level::Normal, &faces);
        // Nothing to lose yet: the score stays at 0.
        feed(&mut game, Level::Normal, &faces, Kind::Sock, 700.0);
        assert_eq!(game.standings(), [(0, 0, 1, 0)]);
        for _ in 0..3 {
            feed(&mut game, Level::Normal, &faces, APPLE, 700.0);
        }
        assert_eq!(game.standings()[0].0, 36);
        feed(&mut game, Level::Normal, &faces, Kind::Bug, 700.0);
        assert_eq!(game.standings(), [(36 - GROSS_COST, 3, 2, 3)]);
        // The run starts again from 10.
        feed(&mut game, Level::Normal, &faces, APPLE, 700.0);
        assert_eq!(game.standings()[0].0, 36 - GROSS_COST + 10);
        // A shut mouth lets a gross thing go by.
        let shut = [face_at(1, 700.0, 420.0, 72.0, 0.02)];
        feed(&mut game, Level::Normal, &shut, Kind::FishBone, 700.0);
        assert_eq!(game.standings()[0].2, 2);
    }

    #[test]
    fn on_kids_any_mouth_eats_and_a_wider_miss_still_counts() {
        let shut = [face_at(1, 700.0, 420.0, 72.0, 0.0)];
        let mut game = round_with(Level::Kids, &shut);
        feed(&mut game, Level::Kids, &shut, APPLE, 700.0 + 40.0);
        assert_eq!(game.standings(), [(10, 1, 0, 1)]);
        // The same food is a miss on Normal, even with the mouth open.
        let open = [face_at(1, 700.0, 420.0, 72.0, 0.4)];
        let mut game = round_with(Level::Normal, &open);
        feed(&mut game, Level::Normal, &open, APPLE, 700.0 + 40.0);
        assert_eq!(game.standings()[0].1, 0);
        let (k, n, a) = (tuning(Level::Kids), tuning(Level::Normal), tuning(Level::Advanced));
        assert!(!k.must_open && n.must_open && a.must_open && a.open > n.open);
        assert!(k.bite > n.bite && n.bite > a.bite);
        assert!(k.fall.0 > n.fall.0 && n.fall.1 > a.fall.1 && k.gap.1 > n.gap.1 && n.gap.1 > a.gap.1);
        assert!(k.gross.1 < n.gross.1 && n.gross.1 < a.gross.1);
    }

    /// Plays a whole round with stand-in players and returns the game.
    fn play(level: Level, munchers: &mut [Muncher], seed: u64) -> OpenWide {
        let mut game = OpenWide::new(false, seed);
        let faces = |munchers: &[Muncher]| munchers.iter().enumerate().map(|(i, m)| m.face(i as u32 + 1)).collect::<Vec<_>>();
        game.update(&frame(level, faces(munchers), true), W, H, &mut Out::default());
        for _ in 0..((ROUND_SECONDS + COUNTDOWN + 2.0) / DT) as usize {
            if !game.playing() {
                break;
            }
            munchers.iter_mut().for_each(|m| m.step(game.things(), level, DT));
            game.update(&frame(level, faces(munchers), false), W, H, &mut Out::default());
        }
        game
    }

    #[test]
    fn a_round_lasts_45_seconds_and_a_quick_fussy_eater_scores_well() {
        let mut solo = [Muncher::new(700.0, 500.0, true)];
        let game = play(Level::Normal, &mut solo, 7);
        assert!(matches!(game.shell.phase, Phase::Over { .. }));
        assert!(game.clock >= ROUND_SECONDS);
        let (score, eaten, gross, best) = game.standings()[0];
        assert!(eaten >= 15 && gross == 0 && best >= 10, "{:?}", game.standings());
        assert!(score >= eaten * POINTS && score <= eaten * MOST_POINTS);
    }

    #[test]
    fn someone_who_eats_everything_loses_points_to_the_gross_things() {
        let fussy = play(Level::Normal, &mut [Muncher::new(700.0, 500.0, true)], 11);
        let greedy = play(Level::Normal, &mut [Muncher::new(700.0, 500.0, false)], 11);
        let (f, g) = (fussy.standings()[0], greedy.standings()[0]);
        assert!(g.2 >= 3 && f.2 == 0, "{f:?} {g:?}");
        assert!(g.0 < f.0, "{f:?} {g:?}");
    }

    #[test]
    fn things_fall_faster_and_more_often_as_the_round_goes_on() {
        let faces = [face_at(1, 700.0, 420.0, 72.0, 0.0)];
        let mut game = OpenWide::new(false, 7);
        game.update(&frame(Level::Normal, faces.to_vec(), true), W, H, &mut Out::default());
        let (mut early, mut late, mut seen) = (Vec::new(), Vec::new(), 0usize);
        while game.playing() {
            let before = game.things.len();
            game.update(&frame(Level::Normal, faces.to_vec(), false), W, H, &mut Out::default());
            if game.things.len() > before {
                seen += 1;
                let speed = game.things.last().unwrap().speed;
                if game.clock < 15.0 { early.push(speed) } else if game.clock > 30.0 { late.push(speed) }
            }
        }
        assert!(seen > 30, "{seen} things fell");
        assert!(late.len() > early.len(), "{} early, {} late", early.len(), late.len());
        assert!(late.iter().sum::<f32>() / late.len() as f32 > early.iter().sum::<f32>() / early.len() as f32);
    }

    #[test]
    fn each_face_has_its_own_score_and_the_better_eater_wins() {
        // Listed out of order: players are numbered from the left.
        let mut pair = [Muncher::new(1050.0, 120.0, false), Muncher::new(380.0, 500.0, true)];
        let game = play(Level::Normal, &mut pair, 7);
        let s = game.standings();
        assert_eq!(s.len(), 2);
        assert!(game.players.seats[0].x < game.players.seats[1].x);
        assert!(s[0].0 > s[1].0, "the quick fussy eater on the left wins: {s:?}");
        assert!(s[0].1 > 0 && s[1].1 > 0, "{s:?}");
    }

    #[test]
    fn nobody_joins_once_the_round_is_under_way_and_a_face_lost_for_a_moment_keeps_its_score() {
        let faces = [face_at(1, 700.0, 420.0, 72.0, 0.4)];
        let mut game = round_with(Level::Normal, &faces);
        feed(&mut game, Level::Normal, &faces, APPLE, 700.0);
        let both = [faces[0], face_at(2, 1200.0, 420.0, 72.0, 0.4)];
        game.update(&frame(Level::Normal, both.to_vec(), false), W, H, &mut Out::default());
        assert_eq!(game.players.len(), 1);
        // Gone for a moment, and back under a new number.
        for _ in 0..40 {
            game.update(&frame(Level::Normal, Vec::new(), false), W, H, &mut Out::default());
        }
        let back = [face_at(9, 720.0, 430.0, 72.0, 0.4)];
        feed(&mut game, Level::Normal, &back, APPLE, 720.0);
        assert_eq!(game.standings(), [(22, 2, 0, 2)]);
    }

    #[test]
    fn every_kind_of_thing_can_be_drawn_and_only_three_are_gross() {
        let mut g = Shapes::new(W, H);
        let mut kinds: Vec<Kind> = fruit::Kind::FRUIT.iter().map(|&f| Kind::Fruit(f)).collect();
        kinds.extend([Kind::Donut, Kind::Cookie, Kind::Sock, Kind::FishBone, Kind::Bug]);
        for kind in &kinds {
            let before = g.len();
            draw_thing(&mut g, *kind, 200.0, 200.0, 40.0, 0.3);
            assert!(g.len() > before, "{kind:?} draws nothing");
        }
        assert_eq!(kinds.iter().filter(|k| k.is_gross()).count(), 3);
        // Food is never gross, whatever the dice say.
        let mut rng = Rng::new(3);
        assert!((0..200).all(|_| !Kind::food(&mut rng).is_gross()));
    }
}

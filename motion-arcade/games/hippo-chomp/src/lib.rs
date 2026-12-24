//! Hippo Chomp: your arms are a hippo's jaws. Hold them apart, then snap them
//! shut on the fruit that floats past.
//!
//! The host tracks every body the camera can see, and everyone in view
//! plays, up to four. A player's two wrists carry their hippo's jaws: the
//! higher hand has the top jaw and the lower hand the bottom one, and the
//! mouth is the space between them. Bringing the hands together after
//! holding them apart is a chomp, and it eats every fruit in the mouth at
//! that moment. Fruit floats across the screen at the height of the
//! players' arms, so anyone it passes can take it. Whoever has eaten the
//! most when the clock runs out wins.
//!
//! Everything is measured in the player's own shoulder widths, so a small
//! child far from the camera and an adult close to it open just as wide.

use arcade_sdk::fruit::{self, Kind};
use arcade_sdk::party::{self, Roster, Spot};
use arcade_sdk::ui::{self, AMBER, DIM, Front, GREEN, MUTED, PANEL, PAPER, Phase, Popups, Shell, Standing};
use arcade_sdk::{Body, Game, Input, Joint, Level, Out, Pointer, Rng, Sfx, Shapes, Wave, note, rgb};

pub const ROUND_SECONDS: f32 = 60.0;
/// How far apart the hands must be held before a chomp counts, and how near
/// each other they must then come, in shoulder widths.
pub const WIDE: f32 = 1.5;
pub const SHUT: f32 = 0.7;
/// How far from the middle of the mouth a fruit can be and still be eaten,
/// in shoulder widths.
pub const BITE: f32 = 0.85;
/// Seconds from one fruit setting off to the next with one player, and how
/// fast fruit floats, in screen heights a second.
pub const EVERY: f32 = 0.8;
pub const DRIFT: f32 = 0.24;
/// The most fruit afloat at once.
const MOST_AFLOAT: usize = 14;
/// The count before the round.
const COUNTDOWN: f32 = 3.0;
/// Jaws stay where they were for this long after the camera loses a wrist.
const LOST: f32 = 0.4;
/// Hands that meet can hide each other from the camera. Wrists it loses
/// while they are this near each other, and closing this fast in shoulder
/// widths a second, have met: that is a chomp too.
const MET_WITHIN: f32 = 1.0;
const MET_CLOSING: f32 = 2.0;

/// The numbers that differ between the difficulty levels.
pub struct Tuning {
    pub seconds: f32,
    pub wide: f32,
    pub shut: f32,
    pub bite: f32,
    pub every: f32,
    pub drift: f32,
}

pub fn tuning(level: Level) -> Tuning {
    level.pick(
        Tuning { seconds: 45.0, wide: 1.2, shut: 0.9, bite: 1.1, every: 1.1, drift: 0.16 },
        Tuning { seconds: ROUND_SECONDS, wide: WIDE, shut: SHUT, bite: BITE, every: EVERY, drift: DRIFT },
        Tuning { seconds: 60.0, wide: 1.8, shut: 0.6, bite: 0.65, every: 0.6, drift: 0.34 },
    )
}

/// One player's jaws, read from their two wrists.
pub struct Jaws {
    /// Where the top jaw and the bottom jaw are, while both wrists are in
    /// view or were a moment ago.
    pub at: Option<[(f32, f32); 2]>,
    /// The player's shoulder width in pixels.
    pub size: f32,
    /// How far apart the wrists are, in shoulder widths.
    pub gap: f32,
    /// The hands have been held apart since the last chomp, so bringing them
    /// together is a chomp.
    pub ready: bool,
    /// True on the frame of a chomp.
    pub chomped: bool,
    /// The right wrist carries the top jaw, not the left.
    flipped: bool,
    /// The way from the bottom jaw to the top one, kept while the hands are
    /// together and have no direction of their own.
    axis: (f32, f32),
    /// Seconds since both wrists were last seen, and how fast they were
    /// closing on each other then, in shoulder widths a second.
    unseen: f32,
    closing: f32,
}

impl Default for Jaws {
    fn default() -> Self {
        Self { at: None, size: 0.0, gap: 0.0, ready: false, chomped: false, flipped: false, axis: (0.0, -1.0), unseen: LOST, closing: 0.0 }
    }
}

impl Jaws {
    /// Call once a frame with the player's body, or `None` while they are
    /// out of view. `wide` and `shut` are in shoulder widths.
    pub fn update(&mut self, body: Option<&Body>, dt: f32, wide: f32, shut: f32) {
        self.chomped = false;
        let seen = body.and_then(|body| {
            let size = ui::shoulder_width(body).filter(|size| *size > 1.0)?;
            Some((body.joint(Joint::LeftWrist)?, body.joint(Joint::RightWrist)?, size))
        });
        let Some((left, right, size)) = seen else {
            let before = self.unseen;
            self.unseen += dt;
            if self.ready && before < 0.1 && self.unseen >= 0.1 && self.gap < MET_WITHIN && self.closing > MET_CLOSING {
                (self.chomped, self.ready) = (true, false);
            }
            if self.unseen > LOST {
                (self.at, self.ready, self.closing) = (None, false, 0.0);
            }
            return;
        };
        let gap = (left.0 - right.0).hypot(left.1 - right.1) / size;
        if self.at.is_some() && self.unseen == 0.0 {
            // The camera's frames come slower than the screen's, so the gap
            // changes in steps: smooth the speed over a few of them.
            let now = (self.gap - gap) / dt.max(0.001);
            self.closing += (now - self.closing) * (dt * 15.0).min(1.0);
        } else {
            self.closing = 0.0;
        }
        // The higher hand has the top jaw. It changes hands only when the
        // other is clearly higher, so level hands do not flicker.
        let left_is_higher_by = (right.1 - left.1) / size;
        self.flipped = match self.at {
            None => left_is_higher_by < 0.0,
            Some(_) if self.flipped => left_is_higher_by <= 0.25,
            Some(_) => left_is_higher_by < -0.25,
        };
        let [top, bottom] = if self.flipped { [right, left] } else { [left, right] };
        if gap > 0.25 {
            let length = (gap * size).max(1.0);
            self.axis = ((top.0 - bottom.0) / length, (top.1 - bottom.1) / length);
        }
        (self.at, self.size, self.gap, self.unseen) = (Some([top, bottom]), size, gap, 0.0);
        if gap >= wide {
            self.ready = true;
        } else if self.ready && gap <= shut {
            (self.chomped, self.ready) = (true, false);
        }
    }

    /// The middle of the mouth.
    pub fn mouth(&self) -> Option<(f32, f32)> {
        self.at.map(|[top, bottom]| ((top.0 + bottom.0) / 2.0, (top.1 + bottom.1) / 2.0))
    }
}

/// What the game keeps for each player.
#[derive(Default)]
pub struct Hippo {
    pub jaws: Jaws,
    head: Option<Spot>,
    pub eaten: u32,
    pub chomps: u32,
    /// The most fruit in one bite.
    pub most: u32,
    /// 1 just after a chomp, fading to 0.
    bite: f32,
}

/// One fruit afloat. It crosses the screen level, bobbing a little.
pub struct Fruit {
    pub kind: Kind,
    pub x: f32,
    pub y: f32,
    /// Pixels a second: to the right if positive.
    pub vx: f32,
    pub r: f32,
    level: f32,
    age: f32,
    rot: f32,
    spin: f32,
}

pub struct HippoChomp {
    level: Level,
    shell: Shell,
    rng: Rng,
    /// Seconds left of the count, then seconds into the round.
    countdown: f32,
    clock: f32,
    players: Roster<Hippo>,
    fruit: Vec<Fruit>,
    /// Seconds until the next fruit sets off, and how many have.
    next: f32,
    sent: usize,
    popups: Popups,
}

impl HippoChomp {
    /// With `saved` false, scores are not read from or written to disk.
    pub fn new(saved: bool, seed: u64) -> Self {
        Self {
            level: Level::Normal,
            shell: Shell::new("hippo-chomp", saved),
            rng: Rng::new(seed),
            countdown: COUNTDOWN,
            clock: 0.0,
            players: Roster::new(),
            fruit: Vec::new(),
            next: 0.0,
            sent: 0,
            popups: Popups::default(),
        }
    }

    fn begin(&mut self) {
        (self.countdown, self.clock, self.next, self.sent) = (COUNTDOWN, 0.0, 0.0, 0);
        self.players.clear();
        self.fruit.clear();
        self.popups.clear();
    }

    /// For the test bot: the centre of the button that starts a round, if one is showing.
    pub fn button(&self) -> Option<(f32, f32)> {
        self.shell.button()
    }

    pub fn playing(&self) -> bool {
        self.shell.playing()
    }

    /// For the test bot: seconds into the round, once the count is over.
    pub fn clock(&self) -> f32 {
        self.clock
    }

    /// For the test bot: the fruit afloat.
    pub fn fruit(&self) -> &[Fruit] {
        &self.fruit
    }

    /// For the test bot: each player's (fruit eaten, chomps, most in one bite), by number.
    pub fn standings(&self) -> Vec<(u32, u32, u32)> {
        self.players.seats.iter().map(|seat| (seat.data.eaten, seat.data.chomps, seat.data.most)).collect()
    }

    /// Sets a fruit off from one side, level with the arms of the player
    /// whose turn it is. It passes everyone on its way across.
    fn send_fruit(&mut self, t: &Tuning, w: f32, h: f32) {
        let in_view: Vec<(f32, f32)> = self.players.seats.iter().filter(|seat| seat.in_view() && seat.data.jaws.size > 0.0).map(|seat| (seat.y, seat.data.jaws.size)).collect();
        let level = match in_view.get(self.sent % in_view.len().max(1)) {
            // From their neck: up to the top of their head, down to their waist.
            Some(&(neck, size)) => neck + self.rng.range(-0.7, 1.6) * size,
            None => self.rng.range(0.3, 0.65) * h,
        };
        let kind = Kind::FRUIT[self.rng.below(Kind::FRUIT.len())];
        let r = kind.radius() * 0.72 * h;
        let from_left = self.sent % 2 == 0;
        self.sent += 1;
        self.fruit.push(Fruit {
            kind,
            x: if from_left { -r } else { w + r },
            y: level,
            vx: if from_left { 1.0 } else { -1.0 } * t.drift * h * self.rng.range(0.85, 1.15),
            r,
            level: level.clamp(0.16 * h, 0.8 * h),
            age: self.rng.range(0.0, 6.0),
            rot: self.rng.range(-0.4, 0.4),
            spin: self.rng.range(-0.8, 0.8),
        });
    }

    fn update_round(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        let dt = input.dt.min(0.05);
        let t = tuning(self.level);
        let people: Vec<(u32, f32, f32)> = input.bodies.iter().filter_map(|b| b.center().map(|c| (b.id, c.0, c.1))).collect();
        let seen: Vec<usize> = (0..input.bodies.len()).filter(|&i| input.bodies[i].center().is_some()).collect();
        // Newcomers join before the round starts, not in the middle of it.
        let sitting = self.players.seat(&people, self.countdown > 0.0, dt, w, Hippo::default);
        for (seat, person) in self.players.seats.iter_mut().zip(&sitting) {
            let body = person.map(|i| &input.bodies[seen[i]]);
            let hippo = &mut seat.data;
            hippo.jaws.update(body, dt, t.wide, t.shut);
            hippo.head = body.and_then(party::head_of);
            hippo.bite = (hippo.bite - dt * 4.0).max(0.0);
        }
        self.popups.update(dt, h);
        if self.countdown > 0.0 {
            let before = self.countdown;
            self.countdown -= dt;
            if self.countdown.ceil() < before.ceil() && self.countdown > 0.0 {
                out.play(ui::sfx_tick());
            }
            if self.countdown <= 0.0 {
                self.players.number_from_left();
                out.play(Sfx::new(Wave::Square, 990.0, 990.0, 0.25, 0.2));
            }
            return;
        }
        self.clock += dt;

        // More players, more fruit, though not as much again for each.
        self.next -= dt;
        if self.next <= 0.0 && self.fruit.len() < MOST_AFLOAT {
            self.next = t.every / (0.5 + 0.5 * self.players.len().max(1) as f32) * self.rng.range(0.8, 1.2);
            self.send_fruit(&t, w, h);
        }
        for fruit in &mut self.fruit {
            fruit.age += dt;
            fruit.x += fruit.vx * dt;
            fruit.y = fruit.level + (fruit.age * 2.2).sin() * 0.018 * h;
            fruit.rot += fruit.spin * dt;
        }
        self.fruit.retain(|fruit| fruit.x > -2.0 * fruit.r && fruit.x < w + 2.0 * fruit.r);

        // A chomp eats every fruit in the mouth.
        for seat in &mut self.players.seats {
            let hippo = &mut seat.data;
            let Some(mouth) = hippo.jaws.mouth().filter(|_| hippo.jaws.chomped) else { continue };
            let reach = t.bite * hippo.jaws.size;
            let afloat = self.fruit.len();
            self.fruit.retain(|fruit| (fruit.x - mouth.0).hypot(fruit.y - mouth.1) > reach);
            let bitten = (afloat - self.fruit.len()) as u32;
            (hippo.chomps, hippo.bite) = (hippo.chomps + 1, 1.0);
            // The jaws clack shut whether or not anything was in them.
            out.play_at(Sfx::new(Wave::Noise, 700.0, 300.0, 0.05, 0.22), mouth.0, w);
            if bitten == 0 {
                continue;
            }
            hippo.eaten += bitten;
            hippo.most = hippo.most.max(bitten);
            let text = if bitten > 1 { format!("+{bitten}!") } else { "+1".to_string() };
            self.popups.add(mouth.0, mouth.1 - reach - 30.0 * h / 900.0, text, GREEN);
            out.play_at(Sfx::new(Wave::Square, 150.0, 70.0, 0.12, 0.3), mouth.0, w);
            for bite in 0..bitten.min(4) {
                let step = (hippo.eaten % 8 + bite) as f32;
                out.play_at(Sfx::new(Wave::Triangle, note(step), note(step + 4.0), 0.1, 0.24).after(0.05 + 0.06 * bite as f32), mouth.0, w);
            }
        }

        if self.clock >= t.seconds {
            self.fruit.clear();
            if self.players.len() >= 2 {
                self.shell.finish_versus(out);
            } else {
                let score = self.players.seats.first().map_or(0, |seat| seat.data.eaten);
                self.shell.finish(score, out);
            }
        }
    }
}

impl Game for HippoChomp {
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out) {
        self.level = input.level;
        if self.shell.menus(input, w, h, out) {
            self.begin();
        }
        if self.shell.playing() {
            self.update_round(input, w, h, out);
        }
    }

    fn render(&self, g: &mut Shapes, input: &Input) {
        let (w, u) = (g.w, g.unit());
        let t = tuning(input.level);
        match self.shell.phase {
            Phase::Ready => {
                let rules = format!("{:.0} SECONDS   HOLD YOUR HANDS APART, THEN CLAP THEM SHUT ON THE FRUIT", t.seconds);
                let front = Front { title: "HIPPO CHOMP", tagline: "YOUR ARMS ARE THE JAWS OF A HIPPO. CHOMP THE MOST FRUIT.", rules: &rules };
                self.shell.draw_ready(g, input, &front);
                cover(g, w / 2.0, 150.0 * u, u * 1.25);
                let people = match input.bodies.len() {
                    0 => ("NOBODY IN VIEW YET. STAND BACK SO THE CAMERA SEES YOUR ARMS.".to_string(), AMBER),
                    1 => ("1 PERSON IN VIEW. EVERYONE IN VIEW GETS A HIPPO, UP TO 4.".to_string(), GREEN),
                    n => (format!("{n} PEOPLE IN VIEW. EVERYONE IN VIEW GETS A HIPPO, UP TO 4."), GREEN),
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
                            score: seat.data.eaten,
                            detail: format!("{} CHOMPS   MOST IN ONE BITE {}", seat.data.chomps, seat.data.most),
                            portrait: Some(seat.data.head),
                        })
                        .collect();
                    self.shell.draw_standings(g, "HIPPO CHOMP   FRUIT EATEN", &standings);
                    return;
                }
                let player = self.players.seats.first().map(|seat| &seat.data);
                let stats = [
                    ("FRUIT EATEN", player.map_or(0, |p| p.eaten).to_string(), PAPER),
                    ("CHOMPS", player.map_or(0, |p| p.chomps).to_string(), PAPER),
                    ("MOST IN ONE BITE", player.map_or(0, |p| p.most).to_string(), AMBER),
                ];
                self.shell.draw_over(g, "HIPPO CHOMP   FRUIT EATEN", player.map_or(0, |p| p.eaten), stats);
            }
        }
    }

    fn camera_brightness(&self) -> f32 {
        if self.shell.playing() { 0.6 } else { 0.3 }
    }

    fn pointer(&self) -> Pointer {
        Pointer::Palm
    }

    fn in_play(&self) -> bool {
        self.shell.playing()
    }

    fn wants_bodies(&self) -> bool {
        true
    }
}

/// A colour mixed towards black: `keep` 1 leaves it as it is.
fn shade(color: u32, keep: f32) -> u32 {
    let part = |shift: u32| (((color >> shift) & 0xFF) as f32 * keep) as u32;
    (part(16) << 16) | (part(8) << 8) | part(0)
}

const MOUTH: u32 = 0xB5304F;
const TONGUE: u32 = 0xF08AA0;
const TOOTH: u32 = 0xFFF8E7;

/// A hippo's head as two jaws: the top one on `top` and the bottom one on
/// `bottom`, each `size` across the player's shoulders, with `axis` the way
/// from the bottom jaw to the top one. With the two together it is a whole
/// head; apart, the mouth is open between them. `inside` draws the mouth
/// itself, to go behind the fruit, and the rest goes in front of it.
fn draw_jaws(g: &mut Shapes, top: (f32, f32), bottom: (f32, f32), axis: (f32, f32), size: f32, color: u32, inside: bool) {
    let (rx, ry) = (0.62 * size, 0.5 * size);
    let across = (-axis.1, axis.0);
    let rot = across.1.atan2(across.0);
    // A point `a` head-widths across and `b` head-heights out from a jaw.
    let at = |from: (f32, f32), a: f32, b: f32| (from.0 + across.0 * a * rx + axis.0 * b * ry, from.1 + across.1 * a * rx + axis.1 * b * ry);
    if inside {
        let gap = (top.0 - bottom.0).hypot(top.1 - bottom.1);
        if gap > 0.1 * size {
            g.bar((top.0 + bottom.0) / 2.0, (top.1 + bottom.1) / 2.0, rx * 0.86, gap / 2.0, rot, rgb(MOUTH, 0.5));
        }
        return;
    }
    let dark = shade(color, 0.62);

    // The bottom jaw: tusks and a tongue, then the chin over them.
    for side in [-1.0, 1.0] {
        let tusk = at(bottom, side * 0.56, 0.24);
        g.bar(tusk.0, tusk.1, rx * 0.09, ry * 0.3, rot, rgb(TOOTH, 1.0));
    }
    let tongue = at(bottom, 0.0, 0.04);
    g.ellipse(tongue.0, tongue.1, rx * 0.5, ry * 0.2, rot, rgb(TONGUE, 1.0));
    g.set_clip(0, bottom.0, bottom.1, -axis.0, -axis.1);
    g.ellipse(bottom.0, bottom.1, rx * 0.94, ry * 0.72, rot, rgb(shade(color, 0.82), 1.0));
    g.clear_clip(0);

    // The top jaw: ears and eye bumps behind, two teeth, then the snout.
    for side in [-1.0, 1.0] {
        let ear = at(top, side * 0.8, 0.9);
        g.circle(ear.0, ear.1, rx * 0.19, rgb(dark, 1.0));
        g.circle(ear.0, ear.1, rx * 0.1, rgb(TONGUE, 1.0));
        let bump = at(top, side * 0.42, 0.9);
        g.circle(bump.0, bump.1, rx * 0.25, rgb(color, 1.0));
        let tooth = at(top, side * 0.46, -0.14);
        g.bar(tooth.0, tooth.1, rx * 0.1, ry * 0.18, rot, rgb(TOOTH, 1.0));
    }
    g.set_clip(0, top.0, top.1, axis.0, axis.1);
    g.ellipse(top.0, top.1, rx, ry, rot, rgb(color, 1.0));
    g.clear_clip(0);
    for side in [-1.0, 1.0] {
        let nostril = at(top, side * 0.3, 0.4);
        g.ellipse(nostril.0, nostril.1, rx * 0.11, ry * 0.09, rot, rgb(dark, 1.0));
        let eye = at(top, side * 0.42, 0.96);
        g.circle(eye.0, eye.1, rx * 0.14, rgb(0xFFFFFF, 1.0));
        g.circle(eye.0, eye.1, rx * 0.07, rgb(0x10131A, 1.0));
    }
}

impl HippoChomp {
    fn render_round(&self, g: &mut Shapes, input: &Input) {
        let (w, h, u) = (g.w, g.h, g.unit());
        let t = tuning(self.level);

        // Someone in view who is not a player, ringed in grey.
        for body in &input.bodies {
            if !self.players.seats.iter().any(|seat| seat.id == Some(body.id)) {
                if let Some(head) = party::head_of(body) {
                    g.arc(head.0, head.1, head.2, 4.0 * u, 1.0, rgb(DIM, 0.6));
                }
            }
        }
        // Each player's tag over their head, and the inside of their mouth,
        // which goes behind the fruit.
        for seat in &self.players.seats {
            let hippo = &seat.data;
            if let Some(head) = hippo.head.filter(|_| seat.in_view()) {
                party::head_tag(g, head, &seat.tag(), seat.color(), 1.0);
                if hippo.jaws.at.is_none() {
                    g.text_centered(head.0, head.1 + head.2 + 14.0 * u, 2.2 * u, "SHOW BOTH HANDS", rgb(AMBER, 1.0));
                }
            }
            if let Some([top, bottom]) = hippo.jaws.at {
                draw_jaws(g, top, bottom, hippo.jaws.axis, hippo.jaws.size, seat.color(), true);
            }
        }
        for fruit in &self.fruit {
            fruit::draw(g, fruit.kind, fruit.x, fruit.y, fruit.r, fruit.rot, false);
        }
        // The jaws, in front of the fruit, and a ring round what a chomp
        // would eat: green once the hands have been held far enough apart.
        for seat in &self.players.seats {
            let hippo = &seat.data;
            let (Some([top, bottom]), Some(mouth)) = (hippo.jaws.at, hippo.jaws.mouth()) else { continue };
            let reach = t.bite * hippo.jaws.size;
            let (ring, alpha) = if hippo.bite > 0.0 { (PAPER, hippo.bite) } else if hippo.jaws.ready { (GREEN, 0.9) } else { (PAPER, 0.35) };
            g.arc(mouth.0, mouth.1, reach * (1.0 - 0.2 * hippo.bite), (4.0 + 5.0 * hippo.bite) * u, 1.0, rgb(ring, alpha));
            draw_jaws(g, top, bottom, hippo.jaws.axis, hippo.jaws.size, seat.color(), false);
            if !hippo.jaws.ready && hippo.bite == 0.0 && self.clock < 12.0 {
                g.text_centered(mouth.0, mouth.1 + reach + 12.0 * u, 2.2 * u, "HANDS APART", rgb(PAPER, 0.9));
            }
        }

        ui::timer_bar(g, if self.countdown > 0.0 { t.seconds } else { t.seconds - self.clock }, t.seconds);
        for (row, seat) in self.players.seats.iter().enumerate() {
            let alpha = if seat.in_view() { 1.0 } else { 0.45 };
            party::score_row(g, row, self.players.len(), &seat.tag(), seat.color(), seat.data.eaten, seat.data.head.filter(|_| seat.in_view()), None, alpha);
        }
        if self.players.len() == 1 {
            let best = self.shell.scores.best().map_or("NO BEST YET".to_string(), |b| format!("BEST {b}"));
            g.text(52.0 * u, 104.0 * u, 2.2 * u, &best, rgb(MUTED, 1.0));
        }
        self.popups.draw(g);

        if self.countdown > 0.0 {
            g.circle(w / 2.0, 250.0 * u, 96.0 * u, rgb(PANEL, 0.88));
            g.text_centered(w / 2.0, 250.0 * u - 56.0 * u, 16.0 * u, &format!("{}", self.countdown.ceil() as u32), rgb(PAPER, 1.0));
        }
        let hint = if input.bodies.is_empty() {
            Some(("STAND BACK SO THE CAMERA SEES YOUR ARMS", AMBER))
        } else if self.countdown > 0.0 {
            Some(("HOLD YOUR HANDS APART, ONE HIGH AND ONE LOW", MUTED))
        } else if self.clock < 5.0 {
            Some(("CLAP YOUR HANDS SHUT ON THE FRUIT!", PAPER))
        } else {
            None
        };
        if let Some((text, color)) = hint {
            let width = Shapes::text_width(2.8 * u, text) + 40.0 * u;
            g.rrect(w / 2.0 - width / 2.0, h - 150.0 * u, width, 44.0 * u, 14.0 * u, rgb(PANEL, 0.8));
            g.text_centered(w / 2.0, h - 138.0 * u, 2.8 * u, text, rgb(color, 1.0));
        }
        ui::tracking_chip(g, input);
        ui::chip(g, true, "ESC = PAUSE", None);
    }
}

/// The picture on this game's library card: a hippo with its mouth open on
/// a watermelon, and more fruit floating its way.
pub fn cover(g: &mut Shapes, cx: f32, cy: f32, u: f32) {
    let (x, size) = (cx - 62.0 * u, 66.0 * u);
    let (top, bottom) = ((x, cy - 20.0 * u), (x, cy + 30.0 * u));
    draw_jaws(g, top, bottom, (0.0, -1.0), size, 0x9B8AC4, true);
    fruit::draw(g, Kind::Watermelon, x, cy + 5.0 * u, 17.0 * u, 0.3, false);
    draw_jaws(g, top, bottom, (0.0, -1.0), size, 0x9B8AC4, false);
    fruit::draw(g, Kind::Orange, cx + 36.0 * u, cy - 6.0 * u, 16.0 * u, 0.0, false);
    fruit::draw(g, Kind::Apple, cx + 88.0 * u, cy + 14.0 * u, 16.0 * u, -0.2, false);
    fruit::draw(g, Kind::Pear, cx + 138.0 * u, cy - 12.0 * u, 16.0 * u, 0.2, false);
}

/// A stand-in player, for tests and the scripted checks: someone standing
/// with their neck at (`x`, `y`), `size` pixels from neck to hips, who moves
/// their open jaws over the nearest fruit in reach and snaps them shut on it.
pub struct Chomper {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    /// How fast the mouth moves, in pixels a second.
    pub speed: f32,
    mouth: (f32, f32),
    /// How far apart the hands are, in shoulder widths, and which way they
    /// are going: -1 closing, 1 opening, 0 held open.
    gap: f32,
    going: f32,
}

impl Chomper {
    /// The stand-in's hands are held this far apart, in shoulder widths.
    const OPEN: f32 = 2.2;

    pub fn new(x: f32, y: f32, size: f32, speed: f32) -> Self {
        Self { x, y, size, speed, mouth: (x, y + 0.5 * size), gap: Self::OPEN, going: 0.0 }
    }

    /// The stand-in's shoulder width in pixels.
    fn shoulders(&self) -> f32 {
        0.8 * self.size
    }

    /// Moves the stand-in on by `dt` seconds, with `fruit` afloat.
    pub fn step(&mut self, fruit: &[Fruit], dt: f32) {
        let shoulders = self.shoulders();
        let chest = (self.x, self.y + 0.5 * self.size);
        // Arms reach about a shoulder width and a half from the chest.
        let near = |f: &&Fruit| (f.x - chest.0).hypot(f.y - chest.1) < 1.5 * shoulders;
        let from = self.mouth;
        let gap_to = |f: &Fruit| (f.x - from.0).hypot(f.y - from.1);
        let nearest = fruit.iter().filter(near).min_by(|a, b| gap_to(a).total_cmp(&gap_to(b)));
        if self.going == 0.0 {
            let aim = nearest.map_or(chest, |f| (f.x, f.y));
            let (dx, dy) = (aim.0 - from.0, aim.1 - from.1);
            let gap = dx.hypot(dy);
            let travel = (self.speed * dt).min(gap);
            if gap > 0.0 {
                self.mouth = (from.0 + dx / gap * travel, from.1 + dy / gap * travel);
            }
            if nearest.is_some() && gap - travel < 0.3 * shoulders {
                self.going = -1.0;
            }
            return;
        }
        self.gap += self.going * 9.0 * dt;
        if self.gap <= 0.3 {
            (self.gap, self.going) = (0.3, 1.0);
        } else if self.gap >= Self::OPEN {
            (self.gap, self.going) = (Self::OPEN, 0.0);
        }
    }

    /// Its jaws are part of the way shut on something: a moment worth a picture.
    pub fn biting(&self) -> bool {
        self.going < 0.0 && self.gap > 1.0 && self.gap < 1.6
    }

    /// The stand-in's body as the camera would see it.
    pub fn body(&self, id: u32) -> Body {
        let mut body = arcade_sdk::jump::stand_in(id, self.x, self.y, self.size, 0.0);
        let half = self.gap * self.shoulders() / 2.0;
        body.joints[Joint::LeftWrist as usize] = Some((self.mouth.0, self.mouth.1 - half));
        body.joints[Joint::RightWrist as usize] = Some((self.mouth.0, self.mouth.1 + half));
        body
    }
}

arcade_sdk::export_game!(hippo_chomp, HippoChomp, cover);

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 1440.0;
    const H: f32 = 900.0;
    const DT: f32 = 1.0 / 60.0;

    /// Someone with their neck at (`x`, 300) and their hands `gap` shoulder
    /// widths apart, one above the other, round `mouth`.
    fn person(id: u32, x: f32, mouth: (f32, f32), gap: f32) -> Body {
        let mut chomper = Chomper::new(x, 300.0, 150.0, 0.0);
        (chomper.mouth, chomper.gap) = (mouth, gap);
        chomper.body(id)
    }

    /// Starts a round and runs the count down, with `bodies` in view.
    fn started(level: Level, bodies: &dyn Fn() -> Vec<Body>) -> HippoChomp {
        let mut game = HippoChomp::new(false, 7);
        game.update(&Input { dt: DT, level, bodies: bodies(), confirm: true, ..Default::default() }, W, H, &mut Out::default());
        while game.countdown > 0.0 {
            game.update(&Input { dt: DT, level, bodies: bodies(), ..Default::default() }, W, H, &mut Out::default());
        }
        // Nothing afloat but what a test puts there.
        game.fruit.clear();
        game.next = 1000.0;
        game
    }

    fn still_fruit(x: f32, y: f32) -> Fruit {
        Fruit { kind: Kind::Apple, x, y, vx: 0.0, r: 40.0, level: y, age: 0.0, rot: 0.0, spin: 0.0 }
    }

    /// Feeds `seconds` of one body, hands `gap` shoulder widths apart round `mouth`.
    fn hold(game: &mut HippoChomp, mouth: (f32, f32), gap: f32, seconds: f32) {
        for _ in 0..(seconds / DT).round() as usize {
            game.update(&Input { dt: DT, level: game.level, bodies: vec![person(1, 700.0, mouth, gap)], ..Default::default() }, W, H, &mut Out::default());
        }
    }

    #[test]
    fn hands_held_apart_then_brought_together_eat_the_fruit_between_them() {
        let mouth = (700.0, 380.0);
        let mut game = started(Level::Normal, &|| vec![person(1, 700.0, mouth, 2.0)]);
        game.fruit.push(still_fruit(720.0, 390.0));
        game.fruit.push(still_fruit(1200.0, 390.0));
        hold(&mut game, mouth, 2.0, 0.3);
        assert_eq!(game.standings(), [(0, 0, 0)]);
        hold(&mut game, mouth, 0.3, 0.1);
        assert_eq!(game.standings(), [(1, 1, 1)]);
        assert_eq!(game.fruit().len(), 1, "the fruit out of reach is still afloat");
    }

    #[test]
    fn hands_must_open_wide_again_before_the_next_chomp() {
        let mouth = (700.0, 380.0);
        let mut game = started(Level::Normal, &|| vec![person(1, 700.0, mouth, 2.0)]);
        hold(&mut game, mouth, 2.0, 0.2);
        hold(&mut game, mouth, 0.3, 0.2);
        // Half open and shut again: not wide enough to count.
        hold(&mut game, mouth, 1.0, 0.2);
        hold(&mut game, mouth, 0.3, 0.2);
        assert_eq!(game.standings()[0].1, 1);
        hold(&mut game, mouth, 2.0, 0.2);
        hold(&mut game, mouth, 0.3, 0.2);
        assert_eq!(game.standings()[0].1, 2);
    }

    #[test]
    fn a_chomp_on_nothing_eats_nothing_and_two_fruit_can_go_in_one_bite() {
        let mouth = (700.0, 380.0);
        let mut game = started(Level::Normal, &|| vec![person(1, 700.0, mouth, 2.0)]);
        hold(&mut game, mouth, 2.0, 0.2);
        hold(&mut game, mouth, 0.3, 0.2);
        assert_eq!(game.standings(), [(0, 1, 0)]);
        game.fruit.push(still_fruit(680.0, 360.0));
        game.fruit.push(still_fruit(730.0, 400.0));
        hold(&mut game, mouth, 2.0, 0.2);
        hold(&mut game, mouth, 0.3, 0.2);
        assert_eq!(game.standings(), [(2, 2, 2)]);
    }

    #[test]
    fn hands_the_camera_loses_as_they_meet_still_chomp_and_hands_lost_while_apart_do_not() {
        let mouth = (700.0, 380.0);
        let unseen = |game: &mut HippoChomp, seconds: f32| {
            for _ in 0..(seconds / DT).round() as usize {
                let mut body = person(1, 700.0, mouth, 2.0);
                body.joints[Joint::RightWrist as usize] = None;
                game.update(&Input { dt: DT, level: game.level, bodies: vec![body], ..Default::default() }, W, H, &mut Out::default());
            }
        };
        // Closing fast, and lost at under a shoulder width apart.
        let mut game = started(Level::Normal, &|| vec![person(1, 700.0, mouth, 2.0)]);
        game.fruit.push(still_fruit(700.0, 380.0));
        hold(&mut game, mouth, 2.0, 0.2);
        for step in 0..8 {
            hold(&mut game, mouth, 2.0 - 0.15 * (step + 1) as f32, DT);
        }
        unseen(&mut game, 0.3);
        assert_eq!(game.standings(), [(1, 1, 1)]);
        // Held apart and lost: nothing.
        let mut game = started(Level::Normal, &|| vec![person(1, 700.0, mouth, 2.0)]);
        game.fruit.push(still_fruit(700.0, 380.0));
        hold(&mut game, mouth, 2.0, 0.5);
        unseen(&mut game, 1.0);
        assert_eq!(game.standings(), [(0, 0, 0)]);
        // Nor does it chomp when the hands come back together afterwards
        // without having been seen apart again.
        hold(&mut game, mouth, 0.3, 0.2);
        assert_eq!(game.standings(), [(0, 0, 0)]);
    }

    #[test]
    fn the_higher_hand_has_the_top_jaw_and_level_hands_do_not_swap_it() {
        let mut jaws = Jaws::default();
        let body = |left_y: f32, right_y: f32| {
            let mut body = person(1, 700.0, (700.0, 380.0), 2.0);
            body.joints[Joint::LeftWrist as usize] = Some((640.0, left_y));
            body.joints[Joint::RightWrist as usize] = Some((760.0, right_y));
            body
        };
        jaws.update(Some(&body(300.0, 460.0)), DT, WIDE, SHUT);
        assert_eq!(jaws.at.unwrap()[0], (640.0, 300.0));
        // Nearly level, a little the other way: the top jaw stays put.
        jaws.update(Some(&body(385.0, 375.0)), DT, WIDE, SHUT);
        assert_eq!(jaws.at.unwrap()[0], (640.0, 385.0));
        // Clearly the other way: it changes hands.
        jaws.update(Some(&body(460.0, 300.0)), DT, WIDE, SHUT);
        assert_eq!(jaws.at.unwrap()[0], (760.0, 300.0));
        assert_eq!(jaws.mouth(), Some((700.0, 380.0)));
    }

    /// Plays a whole round with stand-in players and returns the game.
    fn play(level: Level, chompers: &mut [Chomper]) -> HippoChomp {
        let mut game = HippoChomp::new(false, 11);
        let bodies = |chompers: &[Chomper]| chompers.iter().enumerate().map(|(i, c)| c.body(i as u32 + 1)).collect::<Vec<_>>();
        game.update(&Input { dt: DT, level, bodies: bodies(chompers), confirm: true, ..Default::default() }, W, H, &mut Out::default());
        for _ in 0..(120.0 / DT) as usize {
            if !game.playing() {
                break;
            }
            if game.countdown <= 0.0 {
                chompers.iter_mut().for_each(|c| c.step(game.fruit(), DT));
            }
            game.update(&Input { dt: DT, level, bodies: bodies(chompers), ..Default::default() }, W, H, &mut Out::default());
        }
        assert!(matches!(game.shell.phase, Phase::Over { .. }), "the round never ended");
        game
    }

    #[test]
    fn a_round_lasts_its_time_and_a_stand_in_eats_plenty() {
        let game = play(Level::Normal, &mut [Chomper::new(700.0, 300.0, 150.0, 900.0)]);
        let (eaten, chomps, most) = game.standings()[0];
        assert!(game.clock() >= ROUND_SECONDS && game.clock() < ROUND_SECONDS + 0.1);
        assert!(eaten >= 20 && chomps >= eaten / 2 && most >= 1, "{eaten} eaten in {chomps} chomps");
    }

    #[test]
    fn nobody_chomps_before_the_count_is_over() {
        let mouth = (700.0, 380.0);
        let mut game = HippoChomp::new(false, 3);
        let frame = |gap: f32, confirm: bool| Input { dt: DT, bodies: vec![person(1, 700.0, mouth, gap)], confirm, ..Default::default() };
        game.update(&frame(2.0, true), W, H, &mut Out::default());
        for step in 0..120 {
            game.update(&frame(if step % 20 < 10 { 2.0 } else { 0.3 }, false), W, H, &mut Out::default());
        }
        assert!(game.countdown > 0.0 && game.fruit().is_empty());
        assert_eq!(game.standings(), [(0, 0, 0)]);
    }

    #[test]
    fn with_several_players_the_quicker_one_eats_more_and_they_are_numbered_from_the_left() {
        // Listed out of order: the slow one stands on the left.
        let mut chompers = [Chomper::new(1050.0, 300.0, 130.0, 1100.0), Chomper::new(380.0, 300.0, 130.0, 150.0)];
        let game = play(Level::Normal, &mut chompers);
        let s = game.standings();
        assert_eq!(s.len(), 2);
        assert!(s[1].0 > s[0].0 && s[1].0 >= 10, "{s:?}");
    }

    #[test]
    fn kids_is_slower_and_more_forgiving_and_advanced_the_opposite() {
        let (k, n, a) = (tuning(Level::Kids), tuning(Level::Normal), tuning(Level::Advanced));
        assert!(k.wide < n.wide && n.wide < a.wide && k.shut > n.shut && n.shut > a.shut);
        assert!(k.bite > n.bite && n.bite > a.bite && k.drift < n.drift && n.drift < a.drift && k.every > n.every && n.every > a.every);
        for t in [&k, &n, &a] {
            assert!(t.wide > t.shut + 0.2, "open and shut must be well apart");
        }
        // Hands a shoulder width apart round a fruit: shut enough on no
        // level, and a little under one counts on Kids alone.
        for (level, gap, eats) in [(Level::Kids, 0.85, true), (Level::Normal, 0.85, false), (Level::Normal, 0.65, true), (Level::Advanced, 0.65, false)] {
            let mouth = (700.0, 380.0);
            let mut game = started(level, &|| vec![person(1, 700.0, mouth, 2.0)]);
            game.fruit.push(still_fruit(700.0, 380.0));
            hold(&mut game, mouth, 2.0, 0.2);
            hold(&mut game, mouth, gap, 0.2);
            assert_eq!(game.standings()[0].0 == 1, eats, "{level:?} with hands {gap} apart");
        }
        let kids = play(Level::Kids, &mut [Chomper::new(700.0, 300.0, 150.0, 900.0)]);
        assert!(kids.clock() >= 45.0 && kids.clock() < 45.1);
    }
}

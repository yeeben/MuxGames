//! Films the scripted rounds, for the clips in the README: a stretch of a
//! round of each game, saved as one picture a frame. `film.sh` runs this and
//! turns the pictures into clips.
//!
//! Each frame is drawn as the app draws it, with the camera picture behind
//! the game as bright as the game asks for. The camera sees a plain room with
//! a toy in it for each player, whose hands, body or mouth are where the
//! stand-in's are.

use arcade_sdk::figure::{Cast, Figure};
use arcade_sdk::poses::AT_REST;
use arcade_sdk::{Body, Cursor, Face, Game, Input, Shapes, party, rgb};

use crate::stage::{DT, HEIGHT, HAIR, Recorder, width, draw_people, draw_room};

/// Pictures a second. `film.sh` plays them back at the same speed.
const FPS: f32 = 20.0;

/// What to film of each game: which of its scripted rounds (the last is the
/// one for several people, where there is one), from how many seconds into
/// it, and for how long.
const CLIPS: [(&str, usize, f32, f32); 17] = [
    ("blade-rush", 1, 20.0, 6.0),
    ("bubble-pop", 1, 18.0, 6.0),
    ("volleyball", 1, 20.0, 6.0),
    ("catch", 1, 20.0, 6.0),
    ("goalie", 1, 30.0, 6.0),
    ("whack-a-mole", 1, 26.0, 6.0),
    ("pose-match", 2, 8.0, 7.0),
    ("dodge", 2, 5.0, 8.0),
    ("open-wide", 2, 10.0, 6.0),
    ("jump-rope", 2, 6.0, 6.0),
    ("hurdles", 2, 14.0, 6.0),
    ("chop-chop", 1, 10.0, 6.0),
    ("drum-roll", 1, 10.0, 6.0),
    ("balloon-pump", 2, 9.0, 6.0),
    ("hippo-chomp", 2, 12.0, 6.0),
    ("red-light", 3, 6.0, 8.0),
    ("dance-routine", 2, 20.0, 8.0),
];

/// A clip being filmed.
pub struct Film {
    round: usize,
    from: f32,
    seconds: f32,
    /// The round being played now, how far into it, and the time its last
    /// frame said it was.
    at: usize,
    into: f32,
    last: f64,
    player: HandPlayer,
    /// The people in the room, whom the games may lose sight of.
    people: Vec<Body>,
    pub frames: usize,
}

impl Film {
    pub fn of(id: &str) -> Result<Self, String> {
        let (_, round, from, seconds) = *CLIPS.iter().find(|clip| clip.0 == id).ok_or(format!("There is no clip of {id}."))?;
        Ok(Self { round, from, seconds, at: 0, into: 0.0, last: f64::MAX, player: HandPlayer::default(), people: Vec::new(), frames: 0 })
    }

    /// Moves the people in the room to where the game is told they are. What
    /// it is told may tremble or leave out a joint, as real tracking does,
    /// but the people themselves do not.
    fn see(&mut self, bodies: &[Body]) {
        let k = 1.0 - (-DT / 0.04).exp();
        for body in bodies {
            let Some(person) = self.people.iter_mut().find(|person| person.id == body.id) else {
                self.people.push(body.clone());
                continue;
            };
            for (joint, seen) in person.joints.iter_mut().zip(&body.joints) {
                *joint = match (*joint, *seen) {
                    (Some(at), Some(to)) => Some((at.0 + (to.0 - at.0) * k, at.1 + (to.1 - at.1) * k)),
                    (at, to) => at.or(to),
                };
            }
        }
    }

    /// Fails if the round was over before the clip was.
    pub fn finish(&self) -> Result<(), String> {
        let wanted = (self.seconds * FPS).round() as usize;
        if self.frames == wanted { Ok(()) } else { Err(format!("Only {} of the clip's {wanted} pictures were taken.", self.frames)) }
    }
}

impl Recorder<'_> {
    /// Shows the film one frame of a round. Every round calls this for every
    /// frame it plays; nothing happens unless a film is being made.
    pub fn roll(&mut self, game: &dyn Game, input: &Input) -> Result<(), String> {
        let Some(film) = &mut self.film else { return Ok(()) };
        if input.now < film.last {
            (film.at, film.into, film.player, film.people) = (film.at + 1, 0.0, HandPlayer::default(), Vec::new());
        }
        film.last = input.now;
        film.into += DT;
        if film.at != film.round {
            return Ok(());
        }
        film.player.step(&input.cursors);
        film.see(&input.bodies);
        let due = film.from + film.frames as f32 / FPS;
        if film.into < due || film.frames >= (film.seconds * FPS).round() as usize {
            return Ok(());
        }
        film.frames += 1;
        let name = format!("{:04}", film.frames);
        let (w, h) = (width() as f32, HEIGHT as f32);
        let mut room = Shapes::new(w, h);
        draw_room(&mut room);
        if !film.people.is_empty() {
            draw_people(&mut room, &film.people);
        } else if !input.faces.is_empty() {
            input.faces.iter().enumerate().for_each(|(i, face)| draw_eater(&mut room, i, face));
        } else {
            film.player.draw(&mut room);
        }
        self.show_camera(&room)?;
        let mut g = Shapes::new(w, h);
        game.render(&mut g, input);
        self.take_over_camera(&name, &g, game.camera_brightness())
    }
}

/// A toy whose head is where a stand-in's face is, with its mouth as far open.
fn draw_eater(g: &mut Shapes, i: usize, face: &Face) {
    let size = face.radius * 2.3;
    let coat = party::COLORS[i % 4];
    Figure::new(Cast::Vinyl { coat, hair: HAIR[i % 4], shades: false }, face.center.0, face.center.1 + 0.45 * size, size, AT_REST).draw(g);
    if face.open > 0.1 {
        let (x, y) = face.mouth;
        g.ellipse(x, y, face.mouth_width * 0.36, face.open * face.mouth_width * 0.5, 0.0, rgb(0x3A1016, 1.0));
    }
}

/// How big the toy is that plays the games played with the hands, from its
/// neck to its hips, and how high its neck is. It is near the camera.
const SIZE: f32 = 270.0;
const NECK: f32 = HEIGHT as f32 * 0.46;
/// From the toy's neck to its shoulder, across and down, from there to its
/// elbow, and from there to its palm, for one of size 1.
const SHOULDER: (f32, f32) = (0.36, 0.04);
const UPPER_ARM: f32 = 0.6;
const FOREARM: f32 = 0.66;

/// A toy whose hands are where the stand-in hands are. It steps sideways to
/// reach, and lowers a hand that is out of view.
struct HandPlayer {
    x: f32,
    /// Where its hands are: on the left of the screen, and on the right.
    palms: [(f32, f32); 2],
}

impl Default for HandPlayer {
    fn default() -> Self {
        let x = width() as f32 * 0.5;
        Self { x, palms: [Self::rest(x, 0), Self::rest(x, 1)] }
    }
}

impl HandPlayer {
    /// Where a hand hangs that has nothing to do.
    fn rest(x: f32, side: usize) -> (f32, f32) {
        (x + [-1.0, 1.0][side] * (SHOULDER.0 + 0.16) * SIZE, NECK + (SHOULDER.1 + 1.23) * SIZE)
    }

    fn step(&mut self, cursors: &[Cursor]) {
        let mut hands: Vec<(f32, f32)> = cursors.iter().map(|c| (c.x, c.y)).collect();
        hands.sort_by(|a, b| a.0.total_cmp(&b.0));
        // One hand alone is the one on the right.
        let wanted = match hands.as_slice() {
            [] => [None, None],
            [one] => [None, Some(*one)],
            [left, .., right] => [Some(*left), Some(*right)],
        };
        let ease = |seconds: f32| 1.0 - (-DT / seconds).exp();
        // It stands so that the hands in play are a comfortable way out.
        let stand: Vec<f32> = wanted.iter().zip([1.0, -1.0]).filter_map(|(palm, way)| palm.map(|palm| palm.0 + way * 0.75 * SIZE)).collect();
        if !stand.is_empty() {
            self.x += (stand.iter().sum::<f32>() / stand.len() as f32 - self.x) * ease(0.35);
        }
        for side in 0..2 {
            let (to, k) = wanted[side].map_or((Self::rest(self.x, side), ease(0.4)), |palm| (palm, ease(0.012)));
            self.palms[side].0 += (to.0 - self.palms[side].0) * k;
            self.palms[side].1 += (to.1 - self.palms[side].1) * k;
        }
    }

    /// The directions of an arm's two parts that put its palm at `palm`, or
    /// as near as it reaches.
    fn arm(&self, side: usize) -> (f32, f32) {
        let out = [-1.0, 1.0][side];
        let from = (self.x + out * SHOULDER.0 * SIZE, NECK + SHOULDER.1 * SIZE);
        let (dx, dy) = ((self.palms[side].0 - from.0) / SIZE, (from.1 - self.palms[side].1) / SIZE);
        let far = dx.hypot(dy).clamp(FOREARM - UPPER_ARM + 0.02, FOREARM + UPPER_ARM - 0.005);
        let way = dy.atan2(dx);
        let bend = ((UPPER_ARM * UPPER_ARM + far * far - FOREARM * FOREARM) / (2.0 * UPPER_ARM * far)).clamp(-1.0, 1.0).acos();
        // Always the same way, so that no elbow flips over: hanging below the
        // line from the shoulder to a hand held out to its own side.
        let elbow = way - out * bend;
        let fore = (way.sin() * far - elbow.sin() * UPPER_ARM).atan2(way.cos() * far - elbow.cos() * UPPER_ARM);
        (elbow.to_degrees(), fore.to_degrees())
    }

    fn draw(&self, g: &mut Shapes) {
        let mut limbs = AT_REST;
        (limbs[0], limbs[1]) = self.arm(0);
        (limbs[2], limbs[3]) = self.arm(1);
        Figure::new(Cast::Vinyl { coat: party::COLORS[0], hair: HAIR[0], shades: false }, self.x, NECK, SIZE, limbs).draw(g);
    }
}

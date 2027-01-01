//! What a game sees of the host: the design doc's `arcade-sdk`. A game reads
//! cursors, hands and movement, draws shapes and asks for sounds. It knows
//! nothing about the camera, Vision or the GPU.
//!
//! A game is a crate built as a dynamic library against this one, with one
//! `export_game!` line (see `abi`) and a `manifest.toml` beside it (see
//! `manifest`). `ui` has the screens and pieces the built-in games share,
//! `fruit` their fruit drawings, `effects` their splashes and trails, and
//! `poses` the poses players copy.

pub mod abi;
pub mod art;
pub mod device;
pub mod effects;
pub mod figure;
pub mod fruit;
pub mod jump;
pub mod lettering;
pub mod manifest;
pub mod music;
pub mod party;
pub mod poses;
pub mod steps;
pub mod strokes;
mod shapes;
pub mod ui;

pub use shapes::{Grain, Shapes, Vertex, mix, rgb, shade};

/// One hand's pointer, in screen pixels: its index fingertip or palm (the game
/// chooses with `Game::pointer`), smoothed and predicted.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cursor {
    /// Whose hand it is: 0 for player 1, 1 for player 2.
    pub player: u8,
    /// Stays the same for as long as the host keeps track of this hand.
    pub id: u32,
    pub x: f32,
    pub y: f32,
}

/// The part of a hand that a `Cursor` follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointer {
    /// The index fingertip: precise, good for pointing at small things, but
    /// the camera loses it more easily on a fast hand.
    Fingertip,
    /// The middle of the palm: steadier on a fast hand, for broad sweeps.
    Palm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    /// Anything else, including a hand too unclear to read.
    None,
    /// Thumb and index fingertips together.
    Pinch,
    /// Fingers stretched out and apart.
    OpenPalm,
}

/// A whole hand, for games that react to any part of it. Positions are in
/// screen pixels. Unlike a `Cursor` they are not smoothed or predicted: they
/// are where the camera last saw the hand.
///
/// The camera cannot always read a hand: a fist hides its fingertips, and a
/// hand seen edge-on in a chop may not be read at all. The host then places
/// the hand from its knuckles, its wrist or its forearm. Such a hand has a
/// `center` and a `Cursor` like any other, few or no `tips`, and no gesture.
/// A game that only needs to know where hands are should use `center` or
/// the cursors, and treat `tips` as extra.
#[derive(Clone, Debug)]
pub struct HandPose {
    /// The same id as this hand's `Cursor`.
    pub id: u32,
    /// The fingertips the camera can see: up to five.
    pub tips: Vec<(f32, f32)>,
    /// Roughly the middle of the palm.
    pub center: (f32, f32),
    pub gesture: Gesture,
    /// From the wrist to the base of the middle finger, in pixels: bigger
    /// means nearer the camera. A guess from the arm if the hand itself has
    /// never been read, and 0 if there is nothing to go by.
    pub size: f32,
    /// Whose hand it is: 0 for player 1, 1 for player 2.
    pub player: u8,
}

/// A point on a body that the host tracks, for games played with the whole
/// body. Left and right are the person's own, as Apple Vision names them; in
/// the mirrored picture a person's left side is on the left of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint {
    Nose,
    Neck,
    LeftShoulder,
    RightShoulder,
    LeftElbow,
    RightElbow,
    LeftWrist,
    RightWrist,
    LeftHip,
    RightHip,
    LeftKnee,
    RightKnee,
    LeftAnkle,
    RightAnkle,
}

impl Joint {
    pub const COUNT: usize = 14;
    pub const ALL: [Joint; Joint::COUNT] = [
        Joint::Nose,
        Joint::Neck,
        Joint::LeftShoulder,
        Joint::RightShoulder,
        Joint::LeftElbow,
        Joint::RightElbow,
        Joint::LeftWrist,
        Joint::RightWrist,
        Joint::LeftHip,
        Joint::RightHip,
        Joint::LeftKnee,
        Joint::RightKnee,
        Joint::LeftAnkle,
        Joint::RightAnkle,
    ];
}

/// One person's body, as the camera last saw it. Positions are in screen
/// pixels and are not smoothed. A game asks for bodies with
/// `Game::wants_bodies`; the host then looks for everyone in view.
#[derive(Clone, Debug)]
pub struct Body {
    /// Stays the same for as long as the host keeps track of this person.
    pub id: u32,
    /// Indexed by `Joint as usize`. `None` where the camera could not see it.
    pub joints: [Option<(f32, f32)>; Joint::COUNT],
}

impl Body {
    pub fn joint(&self, joint: Joint) -> Option<(f32, f32)> {
        self.joints[joint as usize]
    }

    /// Roughly the middle of the upper body: the neck if it can be seen,
    /// otherwise the average of the joints that can.
    pub fn center(&self) -> Option<(f32, f32)> {
        if let Some(neck) = self.joint(Joint::Neck) {
            return Some(neck);
        }
        let seen: Vec<(f32, f32)> = self.joints.iter().flatten().copied().collect();
        (!seen.is_empty()).then(|| {
            let n = seen.len() as f32;
            (seen.iter().map(|p| p.0).sum::<f32>() / n, seen.iter().map(|p| p.1).sum::<f32>() / n)
        })
    }
}

/// One person's face, as the camera last saw it. Positions are in screen
/// pixels. A game asks for faces with `Game::wants_faces`; the host then
/// looks for every face in view and reads its mouth.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Face {
    /// Stays the same for as long as the host keeps track of this face.
    pub id: u32,
    /// The middle of the face, and half its height.
    pub center: (f32, f32),
    pub radius: f32,
    /// The middle of the mouth, and how wide it is from corner to corner.
    pub mouth: (f32, f32),
    pub mouth_width: f32,
    /// How far open the mouth is: the gap between the lips as a share of the
    /// mouth's width. Near 0 with the lips together; about 0.3 and more
    /// with the mouth wide open.
    pub open: f32,
}

/// How much the camera picture is changing in each part of the screen: a
/// grid of cells laid over it. A game asks for it with `Game::wants_motion`
/// and can then react to any movement, not only to hands.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    pub columns: usize,
    pub rows: usize,
    /// One number per cell, row by row from the top left. 0 is still; 1 is as
    /// much movement as a hand waving right there.
    pub cells: Vec<f32>,
    /// The screen size the grid covers, in pixels.
    pub w: f32,
    pub h: f32,
}

impl Motion {
    /// False when the game did not ask for motion, or no camera picture has come yet.
    pub fn is_on(&self) -> bool {
        !self.cells.is_empty() && self.w > 0.0 && self.h > 0.0
    }

    /// The strongest movement within `radius` pixels of a point on screen.
    pub fn energy_near(&self, x: f32, y: f32, radius: f32) -> f32 {
        if !self.is_on() {
            return 0.0;
        }
        let (cell_w, cell_h) = (self.w / self.columns as f32, self.h / self.rows as f32);
        let column = |x: f32| ((x / cell_w).floor().max(0.0) as usize).min(self.columns - 1);
        let row = |y: f32| ((y / cell_h).floor().max(0.0) as usize).min(self.rows - 1);
        let mut most = 0.0f32;
        for r in row(y - radius)..=row(y + radius) {
            for c in column(x - radius)..=column(x + radius) {
                // Count a cell if its centre is within reach.
                let (cx, cy) = ((c as f32 + 0.5) * cell_w, (r as f32 + 0.5) * cell_h);
                if (cx - x).hypot(cy - y) <= radius + cell_w * 0.5 {
                    most = most.max(self.cells[r * self.columns + c]);
                }
            }
        }
        most
    }
}

/// How hard the games are, chosen in the library. Every game reads it from
/// `Input::level` and sets its own pace, sizes and lives by it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    /// For young children: slower, fewer things at once, bigger targets.
    Kids,
    #[default]
    Normal,
    /// For players who find Normal easy.
    Advanced,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Kids, Level::Normal, Level::Advanced];

    pub fn name(self) -> &'static str {
        self.pick("KIDS", "NORMAL", "ADVANCED")
    }

    /// One of three values, by level. Games use it for every number that
    /// differs between the levels.
    pub fn pick<T>(self, kids: T, normal: T, advanced: T) -> T {
        match self {
            Level::Kids => kids,
            Level::Normal => normal,
            Level::Advanced => advanced,
        }
    }

    /// The level after this one, going round.
    pub fn next(self) -> Level {
        self.pick(Level::Normal, Level::Advanced, Level::Kids)
    }

    /// The level with this name in any case, as written in a file or typed
    /// as an option.
    pub fn named(name: &str) -> Option<Level> {
        Level::ALL.into_iter().find(|level| level.name().eq_ignore_ascii_case(name.trim()))
    }
}

/// One frame of input.
pub struct Input {
    /// Seconds on a clock that only moves forward.
    pub now: f64,
    /// Seconds since the previous frame.
    pub dt: f32,
    pub cursors: Vec<Cursor>,
    pub hands: Vec<HandPose>,
    /// Return or Space was pressed this frame.
    pub confirm: bool,
    /// A letter or digit key pressed this frame, in lower case.
    pub typed: Option<char>,
    /// Where the mouse pointer is, in pixels, while it is showing.
    pub mouse: Option<(f32, f32)>,
    /// Where the mouse button was pressed this frame, in pixels, if it was.
    /// A click on a button presses it.
    pub click: Option<(f32, f32)>,
    /// For the tracking chip: frames per second and camera-to-screen delay.
    pub fps: f32,
    pub latency_ms: f32,
    /// How many players there are, 1 or 2, in a game whose manifest says two
    /// can play. Nobody chooses: on the game's start and results screens the
    /// host counts the faces in view, and two or more make it 2. It does not
    /// change during a round. With 2, player 1 has the left half of the
    /// screen and player 2 the right, and every cursor and hand says whose
    /// it is.
    pub players: u8,
    /// How hard the game should be. It does not change while a game is open.
    pub level: Level,
    /// Empty unless the game asked for it.
    pub motion: Motion,
    /// Everyone the camera can see, whether or not they are a player. Empty
    /// unless the game asked for bodies.
    pub bodies: Vec<Body>,
    /// Every face the camera can see. Empty unless the game asked for faces.
    pub faces: Vec<Face>,
    /// The songs the host can play, the one loaded, and where it has got to.
    pub music: music::Music,
    /// Text the player pasted this frame with Cmd+V, or that the game asked
    /// for with `Out::paste`.
    pub pasted: Option<String>,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            now: 0.0,
            dt: 1.0 / 120.0,
            cursors: Vec::new(),
            hands: Vec::new(),
            confirm: false,
            typed: None,
            mouse: None,
            click: None,
            fps: 120.0,
            latency_ms: 85.0,
            players: 1,
            level: Level::Normal,
            motion: Motion::default(),
            bodies: Vec::new(),
            faces: Vec::new(),
            music: music::Music::default(),
            pasted: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wave {
    Sine,
    Triangle,
    Square,
    /// Hiss, filtered to a band around the given pitch.
    Noise,
}

/// The recipe for one short sound. The host synthesises it; there are no
/// audio files. A richer effect is several of these played together.
#[derive(Clone, Copy, Debug)]
pub struct Sfx {
    pub wave: Wave,
    /// Pitch in Hz at the start and at the end; it glides between them.
    pub from: f32,
    pub to: f32,
    pub seconds: f32,
    /// 0 to 1.
    pub volume: f32,
    /// Seconds to reach full volume. Short is a click, long is a swell.
    pub attack: f32,
    /// -1 is hard left, 1 is hard right.
    pub pan: f32,
    /// Seconds to wait before it starts.
    pub delay: f32,
}

impl Sfx {
    pub fn new(wave: Wave, from: f32, to: f32, seconds: f32, volume: f32) -> Self {
        Self { wave, from, to, seconds, volume, attack: 0.004, pan: 0.0, delay: 0.0 }
    }

    pub fn pan(mut self, pan: f32) -> Self {
        self.pan = pan;
        self
    }

    pub fn after(mut self, delay: f32) -> Self {
        self.delay = delay;
        self
    }

    pub fn attack(mut self, attack: f32) -> Self {
        self.attack = attack;
        self
    }
}

/// The frequency of a note `semitones` above (or below) the A above middle C.
pub fn note(semitones: f32) -> f32 {
    440.0 * 2f32.powf(semitones / 12.0)
}

/// What a game asks of the host during a frame.
#[derive(Default)]
pub struct Out {
    pub sounds: Vec<Sfx>,
    /// Leave the game and go back to the library.
    pub leave: bool,
    /// What the game wants of the host's music, in order.
    pub asks: Vec<music::Ask>,
    /// Sounds that start when the song playing reaches a time, in seconds.
    pub cues: Vec<(f64, Sfx)>,
    /// Hand the game the text on the clipboard, in the next frame's
    /// `Input::pasted`. For a button that pastes: Cmd+V does it by itself.
    pub paste: bool,
}

impl Out {
    pub fn play(&mut self, sfx: Sfx) {
        self.sounds.push(sfx);
    }

    /// Plays a sound placed left to right by where it happened on screen.
    pub fn play_at(&mut self, sfx: Sfx, x: f32, screen_width: f32) {
        self.sounds.push(sfx.pan((x / screen_width.max(1.0) * 2.0 - 1.0) * 0.7));
    }

    /// Asks something of the host's music: to fetch, load or play a song.
    pub fn ask(&mut self, ask: music::Ask) {
        self.asks.push(ask);
    }

    /// Plays a sound at the very sample at which the song reaches `at`
    /// seconds, so that it is exactly in time. Ask a little ahead: a cue for
    /// a time that has gone by is dropped, as all are when the song stops.
    pub fn cue(&mut self, at: f64, sfx: Sfx) {
        self.cues.push((at, sfx));
    }
}

pub trait Game {
    /// Called once per display frame. `w` and `h` are the screen size in pixels.
    fn update(&mut self, input: &Input, w: f32, h: f32, out: &mut Out);
    fn render(&self, g: &mut Shapes, input: &Input);
    /// How bright the camera layer is behind the game, 0 to 1.
    fn camera_brightness(&self) -> f32;
    /// The part of each hand this game's cursors should follow.
    fn pointer(&self) -> Pointer {
        Pointer::Fingertip
    }
    /// True while a round is being played, false on the game's own menus.
    /// The host pauses a round when the players step away.
    fn in_play(&self) -> bool {
        false
    }
    /// Should the host work out the motion grid for this game?
    fn wants_motion(&self) -> bool {
        false
    }
    /// Should the host track whole bodies for this game? It costs the camera
    /// thread some time on every frame, so it is off unless asked for.
    fn wants_bodies(&self) -> bool {
        false
    }
    /// Should the host look for faces, and read their mouths, for this game?
    /// Like bodies, it costs the camera thread time on every frame.
    fn wants_faces(&self) -> bool {
        false
    }
    /// Everything needed to carry on from here, as bytes in a form of the
    /// game's own. When the game's library changes on disk while it is
    /// running, the host calls this, loads the new library, and hands the
    /// bytes to the new game's `restore_state`. Leave it empty to start again
    /// at the start screen instead.
    fn save_state(&self) -> Vec<u8> {
        Vec::new()
    }
    /// Picks up where `save_state` left off. The bytes may come from an
    /// older build of the game, so anything unexpected should be ignored.
    fn restore_state(&mut self, _state: &[u8]) {}
}

/// A small deterministic random number generator (xorshift), so a game needs no
/// dependency and a test run can be repeated exactly.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    /// 0.0 up to, not including, 1.0.
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    pub fn below(&mut self, n: usize) -> usize {
        ((self.unit() * n as f32) as usize).min(n - 1)
    }
}

/// The colour of a button that is not the screen's main one.
pub const QUIET: u32 = 0x3A465C;

/// A large button on a menu. Sizes are in pixels.
///
/// It is pressed with the mouse: a click on it presses it at once. The
/// screen that owns it usually gives it a key as well, such as Return.
/// Buttons are not pressed by hand. A hand held in the air to play kept
/// pressing whatever button turned up under it, so hands only play.
#[derive(Default)]
pub struct Button {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// The mouse pointer is over it.
    hot: bool,
}

impl Button {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn place(&mut self, x: f32, y: f32, w: f32, h: f32) {
        (self.x, self.y, self.w, self.h) = (x, y, w, h);
    }

    fn holds(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h
    }

    /// Returns true on the frame it is clicked.
    pub fn update(&mut self, input: &Input) -> bool {
        self.hot = input.mouse.is_some_and(|at| self.holds(at));
        input.click.is_some_and(|at| self.holds(at))
    }

    /// The mouse pointer is over it.
    pub fn is_hot(&self) -> bool {
        self.hot
    }

    /// Lightens a button the mouse pointer is over. `draw` includes it; a
    /// screen that draws its own button calls this after drawing it, with
    /// its corner radius.
    pub fn draw_glow(&self, g: &mut Shapes, radius: f32) {
        if self.hot {
            let u = g.unit();
            g.soft_rrect(self.x, self.y, self.w, self.h, radius, 16.0 * u, rgb(0xFFFFFF, 0.16));
            g.outline(self.x, self.y, self.w, self.h, radius, 3.0 * u, rgb(0xFFFFFF, 0.55));
        }
    }

    pub fn draw(&self, g: &mut Shapes, label: &str, fill: u32, ink: u32) {
        let u = g.unit();
        ui::candy(g, self.x, self.y, self.w, self.h, 22.0 * u, rgb(fill, 1.0));
        let px = (5.0 * u).min((self.w - 24.0 * u) / Shapes::text_width(1.0, label).max(1.0));
        g.text_centered(self.x + self.w / 2.0, self.y + self.h / 2.0 - 3.5 * px, px, label, rgb(ink, 1.0));
        self.draw_glow(g, 22.0 * u);
    }

    /// A less prominent button: dark with light text.
    pub fn draw_quiet(&self, g: &mut Shapes, label: &str) {
        self.draw(g, label, QUIET, 0xF5F7FA);
    }
}

/// A hand's pointer during a round: a ring with a dot.
pub fn draw_pointer(g: &mut Shapes, cursor: &Cursor) {
    let u = g.unit();
    g.shine(cursor.x, cursor.y, 40.0 * u, 40.0 * u, rgb(0x3DD9FF, 0.45));
    g.arc(cursor.x, cursor.y, 20.0 * u, 4.0 * u, 1.0, rgb(0x3DD9FF, 1.0));
    g.ball(cursor.x, cursor.y, 7.5 * u, 7.5 * u, 0.0, rgb(0xFFFFFF, 1.0), 0.9);
}

/// Distance from point `p` to the stretch from `a` to `b`. Games use it to
/// catch a fast hand that passes over something between two frames.
pub fn distance_to_stretch(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length_squared = dx * dx + dy * dy;
    let k = if length_squared > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length_squared).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - dx * k).hypot(p.1 - a.1 - dy * k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mouse_click_presses_a_button_at_once_and_a_hand_never_does() {
        let mut button = Button::new();
        button.place(0.0, 0.0, 100.0, 100.0);
        let mut input = Input::default();
        input.click = Some((300.0, 50.0));
        assert!(!button.update(&input), "a click beside it does nothing");
        input.click = Some((50.0, 50.0));
        assert!(button.update(&input));
        // A hand resting on it for ten seconds presses nothing.
        let hand = Input { cursors: vec![Cursor { player: 0, id: 1, x: 50.0, y: 50.0 }], ..Default::default() };
        assert!((0..1200).all(|_| !button.update(&hand)));
    }

    #[test]
    fn a_button_knows_when_the_mouse_is_over_it() {
        let mut button = Button::new();
        button.place(0.0, 0.0, 100.0, 100.0);
        button.update(&Input { mouse: Some((50.0, 50.0)), ..Default::default() });
        assert!(button.is_hot());
        button.update(&Input { mouse: Some((150.0, 50.0)), ..Default::default() });
        assert!(!button.is_hot());
        button.update(&Input::default());
        assert!(!button.is_hot());
    }

    #[test]
    fn a_level_is_found_by_its_name_and_the_next_one_goes_round() {
        assert_eq!(Level::default(), Level::Normal);
        assert_eq!(Level::named(" kids\n"), Some(Level::Kids));
        assert_eq!(Level::named("ADVANCED"), Some(Level::Advanced));
        assert_eq!(Level::named("hard"), None);
        assert_eq!(Level::ALL.map(Level::next), [Level::Normal, Level::Advanced, Level::Kids]);
        assert_eq!(Level::ALL.map(|level| level.pick(1, 2, 3)), [1, 2, 3]);
    }
}

//! What a game sees of the host: the design doc's `arcade-sdk`. A game reads
//! cursors, hands and movement, draws shapes and asks for sounds. It knows
//! nothing about the camera, Vision or the GPU.
//!
//! A game is a crate built as a dynamic library against this one, with one
//! `export_game!` line (see `abi`) and a `manifest.toml` beside it (see
//! `manifest`). `ui` has the screens and pieces the built-in games share,
//! and `fruit` their fruit drawings.

pub mod abi;
pub mod fruit;
pub mod jump;
pub mod manifest;
pub mod party;
mod shapes;
pub mod ui;

pub use shapes::{Shapes, Vertex, rgb};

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
    /// The index fingertip: precise, good for pointing at buttons, but the
    /// camera loses it more easily on a fast hand.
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
    /// means nearer the camera. 0 if the camera could not see both.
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
    /// Where the mouse button was pressed this frame, in pixels, if it was.
    /// A click on a button presses it at once.
    pub click: Option<(f32, f32)>,
    /// For the tracking chip: frames per second and camera-to-screen delay.
    pub fps: f32,
    pub latency_ms: f32,
    /// How many players there are: 1, or 2 once a game has asked for two
    /// with `Out::players`. With 2, player 1 has the left half of the screen
    /// and player 2 the right, and every cursor and hand says whose it is.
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
            click: None,
            fps: 120.0,
            latency_ms: 85.0,
            players: 1,
            level: Level::Normal,
            motion: Motion::default(),
            bodies: Vec::new(),
            faces: Vec::new(),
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
    /// Play with this many players from now on: 1 or 2. The host then sorts
    /// hands into that many players and says so in `Input::players`. A game
    /// asks on its start screen, where the players choose (see
    /// `ui::PlayerChoice`).
    pub players: Option<u8>,
}

impl Out {
    pub fn play(&mut self, sfx: Sfx) {
        self.sounds.push(sfx);
    }

    /// Plays a sound placed left to right by where it happened on screen.
    pub fn play_at(&mut self, sfx: Sfx, x: f32, screen_width: f32) {
        self.sounds.push(sfx.pan((x / screen_width.max(1.0) * 2.0 - 1.0) * 0.7));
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
    /// During a round, should an open palm held still pause it? A game played
    /// with open palms says no. On menus an open palm always means "back".
    fn open_palm_pauses(&self) -> bool {
        true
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

/// The design doc's menu rule: hold a fingertip on a target for 0.8 s to select it.
pub const DWELL_SECONDS: f32 = 0.8;

/// A button that has gone this long without an update was off screen, so
/// its next update is the moment it appears.
const UNSEEN_SECONDS: f64 = 0.25;

/// A button cannot be pressed for this long after it appears, so there is
/// time to see a new screen before anything on it reacts.
pub const ARM_SECONDS: f32 = 0.8;

/// Nor until no hand has been on it, or within `ARM_MARGIN` of it, for this
/// long since it appeared.
pub const CLEAR_SECONDS: f32 = 0.3;

/// How far round a button a hand keeps it from arming, as a share of the
/// button's shorter side.
pub const ARM_MARGIN: f32 = 0.3;

/// A large button selected by dwelling. Sizes are in pixels.
///
/// A button is not live the moment it appears. It arms once it has been on
/// screen for `ARM_SECONDS` and has, at some point since it appeared, gone
/// `CLEAR_SECONDS` with no hand on it or just beside it. Until then it is
/// drawn dimmed and no hand can press it. Hands raised for the framing
/// check, or busy in a round when the results come up, would otherwise
/// press whatever button turned up under them. It goes by where hands are,
/// not which hands they are, so a hand the camera loses for a moment gets
/// no second chance.
///
/// A mouse click on a button presses it at once, armed or not, as a key
/// would: nobody clicks by accident.
pub struct DwellButton {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    progress: f32,
    /// The cursor currently on the button, for drawing the ring.
    at: Option<(f32, f32)>,
    /// When the button was last updated, if it has been.
    seen: Option<f64>,
    /// Seconds since it appeared, and seconds it has just spent clear of hands.
    shown_for: f32,
    clear_for: f32,
    armed: bool,
    /// A hand is on it but it has not been clear of hands yet.
    blocked: bool,
    /// Seconds a hand must rest on it, and whether it must first have been
    /// clear of hands.
    hold: f32,
    needs_clear: bool,
}

impl DwellButton {
    pub fn new() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
            progress: 0.0,
            at: None,
            seen: None,
            shown_for: 0.0,
            clear_for: 0.0,
            armed: false,
            blocked: false,
            hold: DWELL_SECONDS,
            needs_clear: true,
        }
    }

    /// A button a hand must rest on for `seconds`, not `DWELL_SECONDS`.
    pub fn hold_for(mut self, seconds: f32) -> Self {
        self.hold = seconds;
        self
    }

    /// A button that arms on its delay alone: a hand resting on it as it
    /// appears need not move away and come back.
    pub fn armed_by_delay_alone(mut self) -> Self {
        self.needs_clear = false;
        self
    }

    fn holds(&self, c: &Cursor) -> bool {
        c.x >= self.x && c.x <= self.x + self.w && c.y >= self.y && c.y <= self.y + self.h
    }

    /// On the button or within the margin round it.
    fn near(&self, c: &Cursor) -> bool {
        let m = ARM_MARGIN * self.w.min(self.h);
        c.x >= self.x - m && c.x <= self.x + self.w + m && c.y >= self.y - m && c.y <= self.y + self.h + m
    }

    pub fn place(&mut self, x: f32, y: f32, w: f32, h: f32) {
        (self.x, self.y, self.w, self.h) = (x, y, w, h);
    }

    /// Returns true on the frame the dwell completes.
    pub fn update(&mut self, input: &Input) -> bool {
        let appeared = self.seen.is_none_or(|seen| (input.now - seen).abs() > UNSEEN_SECONDS);
        self.seen = Some(input.now);
        if appeared {
            (self.progress, self.shown_for, self.clear_for, self.armed) = (0.0, 0.0, 0.0, false);
        } else {
            self.shown_for += input.dt;
        }
        if !self.armed {
            let near = input.cursors.iter().any(|c| self.near(c));
            self.clear_for = if near { 0.0 } else { self.clear_for + input.dt };
            self.armed = self.shown_for >= ARM_SECONDS && (!self.needs_clear || self.clear_for >= CLEAR_SECONDS);
        }
        if input.click.is_some_and(|(x, y)| x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h) {
            self.progress = 0.0;
            return true;
        }
        let on = input.cursors.iter().find(|c| self.holds(c)).map(|c| (c.x, c.y));
        self.blocked = !self.armed && self.shown_for >= ARM_SECONDS && on.is_some();
        self.at = on.filter(|_| self.armed);
        if self.at.is_some() {
            self.progress += input.dt / self.hold;
        } else {
            self.progress = (self.progress - input.dt * 3.0).max(0.0);
        }
        if self.progress >= 1.0 {
            self.progress = 0.0;
            return true;
        }
        false
    }

    /// Hands can press it now.
    pub fn is_armed(&self) -> bool {
        self.armed
    }

    /// Dims a button that cannot be pressed yet, and says why if a hand is
    /// waiting on it. `draw` includes it; a screen that draws its own button
    /// calls this after drawing it, with its corner radius.
    pub fn draw_veil(&self, g: &mut Shapes, radius: f32) {
        if self.armed {
            return;
        }
        let u = g.unit();
        g.rrect(self.x, self.y, self.w, self.h, radius, rgb(0x080A0E, 0.5));
        if self.blocked {
            let px = (1.6 * u).min(self.w / Shapes::text_width(1.0, "MOVE AWAY AND BACK") * 0.9);
            g.text_centered(self.x + self.w / 2.0, self.y + self.h - 9.0 * px, px, "MOVE AWAY AND BACK", rgb(0xFFB020, 1.0));
        }
    }

    pub fn draw(&self, g: &mut Shapes, label: &str, fill: u32, ink: u32) {
        let u = g.unit();
        g.rrect(self.x, self.y, self.w, self.h, 22.0 * u, rgb(fill, 1.0));
        let px = 5.0 * u;
        g.text_centered(self.x + self.w / 2.0, self.y + self.h / 2.0 - 3.5 * px, px, label, rgb(ink, 1.0));
        self.draw_veil(g, 22.0 * u);
        self.draw_ring(g);
    }

    /// A fingertip is on the button right now.
    pub fn is_hot(&self) -> bool {
        self.at.is_some()
    }

    /// The ring that fills while a fingertip rests on the button. `draw`
    /// includes it; a screen that draws its own button calls this instead.
    pub fn draw_ring(&self, g: &mut Shapes) {
        let u = g.unit();
        if let Some((x, y)) = self.at {
            g.circle(x, y, 44.0 * u, rgb(0x080A0E, 0.55));
            g.arc(x, y, 38.0 * u, 7.0 * u, 1.0, rgb(0xFFFFFF, 0.35));
            g.arc(x, y, 38.0 * u, 7.0 * u, self.progress, rgb(0xFFFFFF, 1.0));
        }
    }
}

impl DwellButton {
    /// A less prominent button: dark with light text.
    pub fn draw_quiet(&self, g: &mut Shapes, label: &str) {
        self.draw(g, label, 0x232A35, 0xF5F7FA);
    }
}

/// The menu pointer: a ring with a dot, as in the mockups.
pub fn draw_pointer(g: &mut Shapes, cursor: &Cursor) {
    let u = g.unit();
    g.arc(cursor.x, cursor.y, 20.0 * u, 4.0 * u, 1.0, rgb(0x3DD9FF, 1.0));
    g.circle(cursor.x, cursor.y, 7.0 * u, rgb(0xFFFFFF, 1.0));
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

    fn at(now: f64, cursors: &[(u32, f32)]) -> Input {
        let cursors = cursors.iter().map(|&(id, x)| Cursor { player: 0, id, x, y: 50.0 }).collect();
        Input { now, dt: 0.02, cursors, ..Default::default() }
    }

    /// Frames until the button is pressed, if it is within 3 seconds.
    fn press(button: &mut DwellButton, start: f64, cursors: &[(u32, f32)]) -> Option<usize> {
        (0..150).find(|&i| button.update(&at(start + i as f64 * 0.02, cursors)))
    }

    /// A 100 by 100 button that has been on screen, clear of hands, for a second.
    fn armed_button() -> DwellButton {
        let mut button = DwellButton::new();
        button.place(0.0, 0.0, 100.0, 100.0);
        assert_eq!(press(&mut button, 0.0, &[]), None);
        assert!(button.is_armed());
        button
    }

    #[test]
    fn a_hand_resting_on_an_armed_button_presses_it() {
        let mut button = armed_button();
        assert!(press(&mut button, 3.0, &[(1, 50.0)]).is_some_and(|n| (38..=40).contains(&n)));
    }

    #[test]
    fn a_button_arms_a_moment_after_it_appears() {
        let mut button = DwellButton::new();
        button.place(0.0, 0.0, 100.0, 100.0);
        // A hand well away from it: the button still waits out its delay.
        let frames = (0..150).find(|&i| { button.update(&at(i as f64 * 0.02, &[(1, 300.0)])); button.is_armed() });
        let wait = (ARM_SECONDS / 0.02) as usize;
        assert!(frames.is_some_and(|n| (wait - 1..=wait + 1).contains(&n)), "{frames:?}");
    }

    #[test]
    fn a_hand_already_on_a_button_when_it_appears_must_leave_it_first() {
        let mut button = DwellButton::new();
        button.place(0.0, 0.0, 100.0, 100.0);
        assert_eq!(press(&mut button, 0.0, &[(1, 50.0)]), None);
        assert!(!button.is_armed() && button.blocked);
        // Leaving for a moment arms it, and coming back presses it.
        for i in 0..20 {
            button.update(&at(3.0 + i as f64 * 0.02, &[(1, 300.0)]));
        }
        assert!(button.is_armed());
        assert!(press(&mut button, 3.4, &[(1, 50.0)]).is_some());
    }

    #[test]
    fn a_hand_the_camera_loses_for_a_moment_gets_no_second_chance() {
        let mut button = DwellButton::new();
        button.place(0.0, 0.0, 100.0, 100.0);
        assert_eq!(press(&mut button, 0.0, &[(1, 50.0)]), None);
        // Gone for two frames, then back in the same place under a new number.
        button.update(&at(3.0, &[]));
        button.update(&at(3.02, &[]));
        assert_eq!(press(&mut button, 3.04, &[(2, 50.0)]), None);
        // A second hand coming onto it does not press it either.
        assert_eq!(press(&mut button, 6.04, &[(2, 50.0), (3, 60.0)]), None);
    }

    #[test]
    fn a_hand_just_beside_a_button_keeps_it_from_arming() {
        let mut button = DwellButton::new();
        button.place(0.0, 0.0, 100.0, 100.0);
        // 20 pixels off its edge, inside the margin, then drifting onto it.
        assert_eq!(press(&mut button, 0.0, &[(1, 120.0)]), None);
        assert!(!button.is_armed());
        assert_eq!(press(&mut button, 3.0, &[(1, 90.0)]), None);
        // Outside the margin it arms.
        assert_eq!(press(&mut button, 6.0, &[(1, 140.0)]), None);
        assert!(button.is_armed());
    }

    #[test]
    fn a_mouse_click_presses_a_button_at_once() {
        let mut button = DwellButton::new();
        button.place(0.0, 0.0, 100.0, 100.0);
        // On its first frame, dimmed, with a hand resting on it.
        let mut input = at(0.0, &[(1, 50.0)]);
        input.click = Some((300.0, 50.0));
        assert!(!button.update(&input), "a click beside it does nothing");
        input.click = Some((50.0, 50.0));
        assert!(button.update(&input));
    }

    #[test]
    fn a_button_can_ask_for_a_longer_hold_and_no_moving_away() {
        let mut button = DwellButton::new().hold_for(1.5).armed_by_delay_alone();
        button.place(0.0, 0.0, 100.0, 100.0);
        // A hand on it from the start: its delay, then the hold.
        let frames = press(&mut button, 0.0, &[(1, 50.0)]).unwrap();
        let expected = ((ARM_SECONDS + 1.5) / 0.02) as usize;
        assert!((expected - 2..=expected + 2).contains(&frames), "{frames}");
    }

    #[test]
    fn a_button_that_was_off_screen_appears_afresh() {
        let mut button = armed_button();
        // Not updated for a while (another screen was showing), then back
        // with the hand already on it.
        assert_eq!(press(&mut button, 10.0, &[(1, 50.0)]), None);
        assert!(!button.is_armed());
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

//! The app itself: the window, the frame loop and the keyboard. Each frame it
//! reads the freshest hand tracking, runs the screen that is showing (the
//! library, or a game from a package) and draws it over the camera picture.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, MouseButton, Touch, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

use arcade_sdk::manifest::Manifest;
#[cfg(target_os = "ios")]
use arcade_sdk::device::Device;
use arcade_sdk::{Game, Input, Level, Motion, Out, Pointer, Shapes, device, rgb};

use crate::audio::Audio;
use crate::capture::{self, Camera, CameraInfo, Shared};
use crate::clipboard;
use crate::clock::host_now;
use crate::library::{Entry, Library};
use crate::motion::MotionGrid;
use crate::music::jukebox::Jukebox;
use crate::music::songs;
use crate::bodies::Bodies;
use crate::faces::Faces;
use crate::packages::{self, Package, Packages, State};
use crate::pause::{Pauser, Step};
use crate::players::{Headcount, Players};
use crate::render::{CamRect, Renderer};
use crate::tracker::Tracker;

const USAGE: &str = "\
motion-arcade [options]
  --windowed        run in a window (fullscreen is the default)
  --game ID         start straight in a game. ID is the id in the game's
                    manifest, such as blade-rush
  --games DIR       also look for game packages in DIR (can be repeated)
  --list            say which game packages were found, then quit
  --no-sound        run silently
  --seconds N       quit after N seconds
  --level LEVEL     play at kids, normal or advanced for this run, whatever
                    was last chosen in the library

Games are packages: folders ending in .mgame. The app looks inside itself
(Contents/Resources/games), then in
~/Library/Application Support/MotionArcade/games, then in each --games DIR.

Keys
  1 to 6            pick a game on the library page showing
                    (1 and 2 pick a mode in Bubble Pop and Blade Rush)
  Left and Right    turn the library's pages
  D                 in the library, the next difficulty: kids, normal, advanced
  Return or Space   press the main button on screen
  The mouse         click any button, game card or difficulty
  Cmd+V             paste a link, on Dance Routine's set-up screen
  T                 on a start screen: swap one player and two (the app counts
                    the faces in view by itself)
  M                 sound on or off
  P                 swap what the pointer follows: palm or index fingertip
  - and =           less or more smoothing of hand movement
  [ and ]           less or more prediction of hand movement
  `                 show tracking numbers
  C                 camera picture on or off
  Esc               back: pause a round, leave a game, quit from the library

Hands play the games and do nothing else: they press no buttons and cannot
pause a round.";

struct Opts {
    windowed: bool,
    game: Option<String>,
    games: Vec<PathBuf>,
    list: bool,
    sound: bool,
    seconds: Option<f64>,
    level: Option<Level>,
}

impl Opts {
    fn parse() -> Result<Self, String> {
        let mut o = Opts { windowed: false, game: None, games: Vec::new(), list: false, sound: true, seconds: None, level: None };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
            match arg.as_str() {
                "--windowed" => o.windowed = true,
                "--no-sound" => o.sound = false,
                "--list" => o.list = true,
                "--game" => o.game = Some(value("--game")?),
                "--games" => o.games.push(PathBuf::from(value("--games")?)),
                "--seconds" => o.seconds = Some(value("--seconds")?.parse().map_err(|_| "--seconds needs a number")?),
                "--level" => o.level = Some(Level::named(&value("--level")?).ok_or("--level needs kids, normal or advanced")?),
                "--help" | "-h" => return Err(String::new()),
                other => return Err(format!("Unknown option {other}")),
            }
        }
        Ok(o)
    }
}

/// Makes a package's game, seeded from the clock so every round differs.
fn start_game(package: &Package) -> Option<Box<dyn Game>> {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64);
    package.loaded().map(|loaded| loaded.create(true, seed))
}

/// The library's cards, one per package.
pub fn entries(packages: &Packages) -> Vec<Entry> {
    packages
        .list
        .iter()
        .map(|package| {
            let manifest = package.manifest.as_ref();
            Entry {
                title: package.title.clone(),
                tagline: manifest.map_or(String::new(), |m| m.tagline.clone()),
                scores: manifest.map_or(Vec::new(), |m| m.scores.clone()),
                players: manifest.map_or((1, 1), |m| m.players),
                cover: package.loaded().map(|loaded| Box::new(move |g: &mut Shapes, cx, cy, unit| loaded.draw_cover(g, cx, cy, unit)) as crate::library::Cover),
                problem: match &package.state {
                    State::Ready(_) => None,
                    State::RebuildNeeded(why) => Some(("REBUILD NEEDED".to_string(), why.clone())),
                    State::Broken(why) => Some(("BROKEN PACKAGE".to_string(), why.clone())),
                },
            }
        })
        .collect()
}

/// The camera. A Mac opens it before the window. A phone may keep the app
/// waiting for neither the camera nor somebody to allow it, so there it opens
/// while the library is already showing.
enum Eye {
    Open(Camera),
    #[cfg(target_os = "ios")]
    Opening(std::sync::mpsc::Receiver<Result<Camera, String>>),
    /// It could not be opened, and the library says why.
    #[cfg(target_os = "ios")]
    Shut,
}

impl Eye {
    fn info(&self) -> Option<&CameraInfo> {
        match self {
            Eye::Open(camera) => Some(&camera.info),
            #[cfg(target_os = "ios")]
            _ => None,
        }
    }
}

/// A finger on the screen.
struct Finger {
    id: u64,
    from: (f32, f32),
}

struct App {
    opts: Opts,
    shared: Arc<Shared>,
    camera: Eye,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    refresh_hz: f32,
    tracker: Tracker,
    packages: Packages,
    /// When the package folders were last looked at.
    last_scan: f64,
    library: Library,
    /// The game being played, or `None` while the library is showing.
    game: Option<Box<dyn Game>>,
    /// The running game's manifest: what it wants tracked, how many can play
    /// it, and whether the camera picture goes behind it.
    manifest: Option<Manifest>,
    /// The id of the package the game came from, and which load of it.
    playing: Option<(String, u64)>,
    bodies: Bodies,
    faces: Faces,
    /// Who is playing: one player, or two if that many faces were counted.
    players: Players,
    headcount: Headcount,
    pauser: Pauser,
    motion: MotionGrid,
    /// Esc was pressed this frame.
    back: bool,
    audio: Audio,
    jukebox: Jukebox,
    typed: Option<char>,
    /// Text on its way to the game, from Cmd+V or a button that pastes.
    pasted: Option<String>,
    modifiers: ModifiersState,
    /// Follow the other part of the hand from the one the screen asks for.
    swap_pointer: bool,
    t_start: f64,
    t_last_frame: Option<f64>,
    frame_times: VecDeque<f64>,
    confirm: bool,
    /// Where the mouse is, in pixels; when it last moved; whether its
    /// pointer is showing; and where it was clicked this frame.
    mouse: (f32, f32),
    mouse_moved: f64,
    mouse_shown: bool,
    click: Option<(f32, f32)>,
    finger: Option<Finger>,
    /// Out of sight, on a phone or tablet: nothing may be drawn then.
    asleep: bool,
    #[cfg(target_os = "ios")]
    looked_after: std::time::Instant,
    #[cfg(all(target_os = "ios", target_abi = "sim"))]
    stand_in: crate::stand_in::StandIn,
    show_camera: bool,
    show_debug: bool,
    error: Option<String>,
}

/// On the whole screen, the mouse pointer hides this long after it last moved.
const MOUSE_SHOWS_SECONDS: f64 = 3.0;
/// A finger that moves further than this, in points, is no tap.
const TAP_MOVES: f32 = 16.0;
/// One that goes this far sideways turns the library's page.
const SWIPE_MOVES: f32 = 60.0;

impl App {
    /// Starts the game in the package `id`, if it can be played.
    fn start(&mut self, id: &str) {
        let Some(package) = self.packages.find(id) else { return };
        if let Some(game) = start_game(package) {
            self.manifest = package.manifest.clone();
            self.headcount = Headcount::new();
            self.playing = Some((id.to_string(), package.generation));
            self.game = Some(game);
            self.pauser.reset();
        }
    }

    /// Looks at the package folders again, about once a second. New and
    /// rebuilt games show up in the library without restarting the app, and
    /// a game that is running is swapped for its new build where it stands.
    fn rescan(&mut self, now: f64) {
        if now - self.last_scan < 1.0 {
            return;
        }
        self.last_scan = now;
        if !self.packages.refresh() {
            return;
        }
        self.library.set_entries(entries(&self.packages));
        let Some((id, generation)) = self.playing.clone() else { return };
        let Some(package) = self.packages.find(&id).filter(|package| package.generation != generation) else { return };
        // The old build keeps running if the new one cannot be loaded.
        let Some(mut fresh) = start_game(package) else {
            println!("Hot reload: {}", package.describe());
            return;
        };
        if let Some(old) = self.game.take() {
            fresh.restore_state(&old.save_state());
        }
        println!("Hot reload: {id} swapped for its new build.");
        self.playing = Some((id, package.generation));
        self.game = Some(fresh);
    }

    fn frame(&mut self) {
        if self.asleep {
            return;
        }
        self.rescan(host_now());
        #[cfg(target_os = "ios")]
        self.look_after_ios();
        let Some(renderer) = self.renderer.as_mut() else { return };

        // Blocks until the display can take another frame. Everything read after
        // this is as fresh as it can be for the frame about to be drawn.
        let Some(frame) = renderer.acquire() else { return };
        let now = host_now();
        let (w, h) = renderer.size();
        let (cam_w, cam_h, cam_fps) = self.camera.info().map_or((1280, 720, 0.0), |info| (info.width, info.height, info.fps));
        let cam_rect = CamRect::fill(w, h, cam_w as f32 / cam_h.max(1) as f32);
        #[cfg(all(target_os = "ios", target_abi = "sim"))]
        {
            let finger = self.finger.as_ref().map(|_| self.mouse);
            self.stand_in.pose(&self.shared, now, finger, self.tracker.pointer() == Pointer::Fingertip, cam_rect, (w, h));
        }
        let snapshot = self.shared.latest.lock().unwrap().clone();

        // A game asks for what it needs in its manifest or in its code. The
        // camera picture is needed for the camera layer and for a game that
        // asked for the motion grid.
        let game = self.game.as_ref();
        let asks = |of: fn(&Manifest) -> bool| self.manifest.as_ref().is_some_and(of);
        let wants_motion = asks(|m| m.motion_grid) || game.is_some_and(|game| game.wants_motion());
        let wants_pixels = self.show_camera || wants_motion;
        let wants_bodies = asks(|m| m.body) || game.is_some_and(|game| game.wants_bodies());
        let game_wants_faces = asks(|m| m.face) || game.is_some_and(|game| game.wants_faces());
        // On the start and results screens of a game that two can play, the
        // faces in view say how many are playing.
        let counting = asks(|m| m.players.1 == 2) && game.is_some_and(|game| !game.in_play());
        let wants_faces = game_wants_faces || counting;
        // A game played with hands has arms looked for too. A fist, or a
        // hand seen edge-on in a chop, is often more than hand tracking can
        // read, and the forearm still says where that hand is.
        let wants_arms = asks(|m| m.hands);
        self.tracker.arms = wants_arms;
        self.shared.want_bodies.store(wants_bodies || wants_arms, Ordering::Relaxed);
        self.shared.want_faces.store(wants_faces, Ordering::Relaxed);
        self.shared.want_pixels.store(wants_pixels, Ordering::Relaxed);
        let pixels = self.shared.frame.lock().unwrap().take();
        if let Some(pixels) = pixels {
            self.motion.ingest(&pixels, cam_rect, w, h);
            if self.show_camera {
                renderer.upload_camera(&pixels);
            }
            *self.shared.spare.lock().unwrap() = Some(pixels.data);
        }
        if !wants_pixels {
            self.motion.reset();
        }

        // Each game says which part of the hand its pointer follows. The
        // library has no pointer: it only says how many hands are in view.
        let asked = self.game.as_ref().map_or(Pointer::Fingertip, |game| game.pointer());
        self.tracker.set_pointer(match (asked, self.swap_pointer) {
            (Pointer::Palm, false) | (Pointer::Fingertip, true) => Pointer::Palm,
            _ => Pointer::Fingertip,
        });
        if let Some(snapshot) = &snapshot {
            self.tracker.ingest(snapshot, now, h, |x, y| cam_rect.to_screen(x, y));
            if wants_bodies {
                self.bodies.ingest(snapshot, now, h, |x, y| cam_rect.to_screen(x, y));
            }
            if wants_faces {
                self.faces.ingest(snapshot, now, h, |x, y| cam_rect.to_screen(x, y));
            }
        }
        if !wants_bodies {
            self.bodies.reset();
        }
        if !wants_faces {
            self.faces.reset();
        }

        // This frame reaches the screen about two refreshes from now.
        let t_display = now + 2.0 / self.refresh_hz as f64;
        let dt = self.t_last_frame.map_or(1.0 / self.refresh_hz, |last| (now - last) as f32).clamp(0.001, 0.05);
        self.t_last_frame = Some(now);
        self.frame_times.push_back(now);
        while self.frame_times.front().is_some_and(|&t| now - t > 1.0) {
            self.frame_times.pop_front();
        }

        // A tap on the chip at the bottom left does what the ` key does.
        if device::touch() && self.click.is_some_and(|(x, y)| x < device::side() + 0.4 * h && y > 0.9 * h) {
            (self.click, self.show_debug) = (None, !self.show_debug);
        }

        // A game sees only its players' hands. The library sees every hand
        // in view.
        let mut cursors = self.tracker.cursors(t_display, dt, h);
        let mut hands = self.tracker.poses(h);
        let in_game = self.game.is_some();
        if counting {
            if self.typed == Some('t') {
                self.headcount.swap();
            }
            self.players = Players { count: self.headcount.update(self.faces.current().len(), dt) };
        }
        let ignored = if in_game { self.players.assign(&mut cursors, &mut hands, w) } else { Vec::new() };
        let input = Input {
            now,
            dt,
            cursors,
            hands,
            confirm: std::mem::take(&mut self.confirm),
            typed: self.typed.take(),
            mouse: (self.mouse_shown && self.mouse_moved.is_finite()).then_some(self.mouse),
            click: self.click.take(),
            fps: self.frame_times.len() as f32,
            latency_ms: self.tracker.latency_ms,
            players: if in_game { self.players.count } else { 1 },
            level: self.library.level(),
            motion: if wants_motion { self.motion.snapshot(w, h) } else { Motion::default() },
            bodies: if wants_bodies { self.bodies.current() } else { Vec::new() },
            faces: if game_wants_faces { self.faces.current() } else { Vec::new() },
            music: self.jukebox.music(self.audio.heard(), now),
            pasted: self.pasted.take(),
        };
        let back = std::mem::take(&mut self.back);
        let mut out = Out::default();
        let mut shapes = Shapes::new(w, h);
        let brightness = if let Some(game) = self.game.as_mut() {
            self.pauser.hands_only = self.manifest.as_ref().is_some_and(|m| m.hands && !m.body && !m.face);
            let step = self.pauser.update(&input, game.in_play(), back, w, h, &mut out);
            // The music stops with the round and carries on with it.
            self.jukebox.hold(step == Step::Hold, |order| self.audio.send(order));
            match step {
                Step::Run => game.update(&input, w, h, &mut out),
                Step::Hold => {}
                Step::Leave => out.leave = true,
            }
            game.render(&mut shapes, &input);
            self.pauser.render(&mut shapes);
            game.camera_brightness()
        } else {
            let picked = self.library.update(&input, w, h, &mut out).and_then(|index| self.packages.list.get(index));
            if let Some(id) = picked.and_then(|package| package.manifest.as_ref()).map(|manifest| manifest.id.clone()) {
                // A game starts the moment it is picked. If two can play
                // it, the faces in view at its start screen say whether two do.
                self.players = Players::solo();
                self.start(&id);
            }
            if self.library.sound_pressed() {
                self.audio.toggle_mute();
            }
            self.library.render(&mut shapes, &input, if self.audio.is_on() { "ON" } else { "OFF" });
            0.12
        };
        self.jukebox.heed(&mut out, |order| self.audio.send(order));
        if out.paste {
            self.pasted = clipboard::text();
        }
        if out.leave {
            self.jukebox.leave(|order| self.audio.send(order));
            (self.game, self.manifest, self.playing) = (None, None, None);
            self.players = Players::solo();
            self.pauser.reset();
            self.library.refresh();
        }
        out.sounds.into_iter().for_each(|sfx| self.audio.play(sfx));

        if self.show_debug {
            let u = shapes.unit();
            // The motion grid, where the game asked for it.
            if input.motion.is_on() {
                let (cell_w, cell_h) = (w / input.motion.columns as f32, h / input.motion.rows as f32);
                for (i, &energy) in input.motion.cells.iter().enumerate() {
                    if energy > 0.05 {
                        let (column, row) = (i % input.motion.columns, i / input.motion.columns);
                        shapes.rect(column as f32 * cell_w, row as f32 * cell_h, cell_w - 1.0, cell_h - 1.0, rgb(0x4ADE80, 0.35 * energy));
                    }
                }
            }
            // Hands that are not a player's, greyed out.
            for hand in &ignored {
                shapes.arc(hand.center.0, hand.center.1, 40.0 * u, 4.0 * u, 1.0, rgb(0x9AA4B2, 0.9));
                shapes.text_centered(hand.center.0, hand.center.1 + 48.0 * u, 2.0 * u, "IGNORED", rgb(0x9AA4B2, 1.0));
            }
            let lines = [
                format!("CAMERA TO SCREEN  {:.0} MS", self.tracker.latency_ms + 2000.0 / self.refresh_hz),
                format!("SMOOTHING  {:.0} MS   ( - AND = CHANGE IT )", self.tracker.smoothing * 1000.0),
                format!("PREDICTION  {:.0}%   ( [ AND ] CHANGE IT )", self.tracker.lead * 100.0),
                format!("READINGS HELD BACK AS MISREAD  {}", self.tracker.held_back),
                format!(
                    "CAMERA FRAMES WITH A HAND READ  {}   WITH ONE PLACED FROM ITS ARM  {}",
                    self.tracker.frames_read, self.tracker.frames_assumed
                ),
                format!(
                    "POINTER FOLLOWS THE {}   ( P SWAPS IT )",
                    if self.tracker.pointer() == Pointer::Palm { "PALM" } else { "INDEX FINGERTIP" }
                ),
                format!(
                    "HANDS {} ({} IGNORED)   PLAYERS {}   {:.0} FPS   DISPLAY {:.0} HZ",
                    self.tracker.hands(),
                    ignored.len(),
                    input.players,
                    input.fps,
                    self.refresh_hz
                ),
                format!(
                    "CAMERA {cam_w}X{cam_h}  {cam_fps:.0} FPS   {} TRACKED  {} DROPPED",
                    self.shared.frames_delivered.load(Ordering::Relaxed),
                    self.shared.frames_dropped.load(Ordering::Relaxed)
                ),
                match input.faces.iter().map(|face| face.open).reduce(f32::max) {
                    Some(open) => format!("FACES {}   WIDEST MOUTH OPEN {:.2}", input.faces.len(), open),
                    None => format!("BODIES {}", input.bodies.len()),
                },
                format!("SOUND  {}", self.audio.status.to_uppercase()),
            ];
            let u = u * device::larger();
            let (x0, y0) = (arcade_sdk::ui::edge(&shapes, 36.0), h / 2.0 - 60.0 * u);
            shapes.rrect(x0, y0 - 14.0 * u, 840.0 * u, 262.0 * u, 12.0 * u, rgb(0x0E1116, 0.85));
            for (i, line) in lines.iter().enumerate() {
                // Which key changes it says nothing where there are none.
                let line = if device::touch() { line.split("   (").next().unwrap_or(line) } else { line };
                shapes.text(x0 + 16.0 * u, y0 + i as f32 * 24.0 * u, 2.0 * u, line, rgb(0xF5F7FA, 1.0));
            }
        }

        let no_camera = self.manifest.as_ref().is_some_and(|m| m.camera_layer == "off");
        // The camera picture as it lies on screen, for a game that draws
        // pieces of it, and how bright to draw the whole of it behind the game.
        let camera = self.show_camera.then_some((cam_rect, (!no_camera).then_some(brightness)));
        self.renderer.as_mut().unwrap().draw(frame, camera, &shapes);
    }

    fn key(&mut self, key: &Key, event_loop: &ActiveEventLoop) {
        if self.modifiers.super_key() {
            // Cmd with a letter is a command, and not the letter's own key.
            if matches!(key, Key::Character(c) if c.eq_ignore_ascii_case("v")) && self.game.is_some() {
                self.pasted = clipboard::text();
            }
            return;
        }
        match key {
            Key::Named(NamedKey::Escape) => {
                // Back one step: pause a round, leave a game; out of the
                // library to the desktop.
                if self.game.is_some() {
                    self.back = true;
                } else {
                    event_loop.exit();
                }
            }
            Key::Named(NamedKey::Enter | NamedKey::Space) => self.confirm = true,
            // Turn the library's pages.
            Key::Named(NamedKey::ArrowLeft) => self.typed = Some('<'),
            Key::Named(NamedKey::ArrowRight) => self.typed = Some('>'),
            Key::Character(c) => match c.as_str() {
                "[" => self.tracker.lead = (self.tracker.lead - 0.1).max(0.0),
                "]" => self.tracker.lead = (self.tracker.lead + 0.1).min(1.5),
                "-" => self.tracker.smoothing = (self.tracker.smoothing - 0.01).max(0.0),
                "=" | "+" => self.tracker.smoothing = (self.tracker.smoothing + 0.01).min(0.2),
                "`" => self.show_debug = !self.show_debug,
                "c" | "C" => self.show_camera = !self.show_camera,
                "m" | "M" => self.audio.toggle_mute(),
                "p" | "P" => self.swap_pointer = !self.swap_pointer,
                other => self.typed = other.chars().next().map(|c| c.to_ascii_lowercase()),
            },
            _ => {}
        }
    }
}

impl App {
    fn new(opts: Opts, packages: Packages, shared: Arc<Shared>, camera: Eye, audio: Audio, library: Library) -> Self {
        App {
            opts,
            shared,
            camera,
            window: None,
            renderer: None,
            refresh_hz: 60.0,
            tracker: Tracker::new(),
            packages,
            last_scan: host_now(),
            library,
            game: None,
            manifest: None,
            playing: None,
            bodies: Bodies::new(),
            faces: Faces::new(),
            players: Players::solo(),
            headcount: Headcount::new(),
            pauser: Pauser::new(),
            motion: MotionGrid::default(),
            back: false,
            audio,
            jukebox: Jukebox::new(songs::standard_folder()),
            typed: None,
            pasted: None,
            modifiers: ModifiersState::empty(),
            swap_pointer: false,
            t_start: host_now(),
            t_last_frame: None,
            frame_times: VecDeque::new(),
            confirm: false,
            mouse: (0.0, 0.0),
            mouse_moved: f64::NEG_INFINITY,
            mouse_shown: true,
            click: None,
            finger: None,
            asleep: false,
            #[cfg(target_os = "ios")]
            looked_after: std::time::Instant::now(),
            #[cfg(all(target_os = "ios", target_abi = "sim"))]
            stand_in: Default::default(),
            show_camera: true,
            show_debug: false,
            error: None,
        }
    }

    /// A tap does what a click does, when the finger is lifted. A swipe to the
    /// side turns the library's pages. Only the first finger down counts.
    fn touch(&mut self, touch: Touch) {
        let at = (touch.location.x as f32, touch.location.y as f32);
        if self.finger.is_none() && touch.phase == TouchPhase::Started {
            self.finger = Some(Finger { id: touch.id, from: at });
        }
        let Some(finger) = self.finger.as_ref().filter(|finger| finger.id == touch.id) else { return };
        (self.mouse, self.mouse_moved, self.mouse_shown) = (at, host_now(), true);
        if matches!(touch.phase, TouchPhase::Started | TouchPhase::Moved) {
            return;
        }
        let scale = self.window.as_ref().map_or(1.0, |window| window.scale_factor() as f32);
        let (dx, dy) = ((at.0 - finger.from.0) / scale, (at.1 - finger.from.1) / scale);
        (self.finger, self.mouse_shown) = (None, false);
        if touch.phase == TouchPhase::Cancelled {
            return;
        }
        if dx.hypot(dy) <= TAP_MOVES {
            self.click = Some(at);
        } else if self.game.is_none() && dx.abs() >= SWIPE_MOVES && dx.abs() > 2.0 * dy.abs() {
            self.typed = Some(if dx < 0.0 { '>' } else { '<' });
        }
    }

    /// Tells the screens how much of this one they can use.
    #[cfg(target_os = "ios")]
    fn measure_screen(&mut self) {
        let Some(window) = &self.window else { return };
        let (scale, tall) = (window.scale_factor() as f32, window.outer_size().height as f32);
        let device = Device::touch_screen(tall, scale, crate::ios::side_covered(window));
        if device != device::get() {
            device::set(device);
        }
    }

    /// What a Mac's app has no need of: takes the camera in once it is open,
    /// and keeps up with the device being turned round.
    #[cfg(target_os = "ios")]
    fn look_after_ios(&mut self) {
        if let Eye::Opening(answer) = &self.camera {
            match answer.try_recv() {
                Ok(Ok(camera)) => {
                    println!("Camera: {} at {}x{}, {:.0} fps", camera.info.name, camera.info.width, camera.info.height, camera.info.fps);
                    self.library.notice = None;
                    self.camera = Eye::Open(camera);
                }
                Ok(Err(why)) => {
                    println!("Camera: {why}");
                    self.library.notice = Some(why.to_uppercase());
                    self.camera = Eye::Shut;
                }
                Err(_) => {}
            }
        }
        // The same few times a second as anything else here would notice.
        if self.looked_after.elapsed().as_secs_f32() > 0.25 {
            self.looked_after = std::time::Instant::now();
            self.measure_screen();
            if let Eye::Open(camera) = &mut self.camera {
                camera.keep_level();
            }
        }
    }

    /// How the run has gone so far, for the log.
    fn report(&self) {
        println!("Sound: {:.1} s sent to the output ({}).", self.audio.seconds_played(), self.audio.status);
        if self.tracker.frames > 0 {
            let t = &self.tracker;
            println!(
                "Hands: read in {} of {} camera frames. One was placed from its arm in {}.",
                t.frames_read, t.frames, t.frames_assumed
            );
        }
        if self.bodies.frames > 0 {
            let b = &self.bodies;
            println!("Bodies: seen in {} of {} camera frames, at most {} at once.", b.frames_with_bodies, b.frames, b.most);
        }
        if self.faces.frames > 0 {
            let f = &self.faces;
            println!(
                "Faces: seen in {} of {} camera frames, at most {} at once. A mouth was open in {} of them; the widest reading was {:.2}.",
                f.frames_with_faces, f.frames, f.most, f.frames_with_open_mouths, f.widest
            );
        }
        let dropped = self.shared.frames_dropped.load(Ordering::Relaxed);
        let delivered = self.shared.frames_delivered.load(Ordering::Relaxed);
        println!(
            "Camera frames: {delivered} tracked, {dropped} dropped. Tracking delay: {:.0} ms. Smoothing {:.0} ms, prediction {:.0}%.",
            self.tracker.latency_ms,
            self.tracker.smoothing * 1000.0,
            self.tracker.lead * 100.0
        );
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let mut attributes = Window::default_attributes().with_title("Motion Arcade");
        #[cfg(target_os = "ios")]
        {
            use winit::platform::ios::{ScreenEdge, ValidOrientations, WindowAttributesExtIOS};
            attributes = attributes
                .with_valid_orientations(ValidOrientations::Landscape)
                .with_prefers_home_indicator_hidden(true)
                .with_prefers_status_bar_hidden(true)
                .with_preferred_screen_edges_deferring_system_gestures(ScreenEdge::ALL);
        }
        attributes = if self.opts.windowed {
            attributes.with_inner_size(LogicalSize::new(1280.0, 800.0))
        } else {
            attributes.with_fullscreen(Some(Fullscreen::Borderless(None)))
        };
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(e) => {
                self.error = Some(format!("Could not open a window: {e}"));
                return event_loop.exit();
            }
        };
        window.set_cursor_visible(self.opts.windowed);
        self.mouse_shown = self.opts.windowed;
        if let Some(mhz) = window.current_monitor().and_then(|m| m.refresh_rate_millihertz()) {
            self.refresh_hz = mhz as f32 / 1000.0;
        }
        #[cfg(all(target_os = "ios", target_abi = "sim"))]
        crate::stand_in::let_wgpu_ask();
        // Two queued frames: one caps a fullscreen 120 Hz display at 40 fps (M0 finding).
        match Renderer::new(window.clone(), 2) {
            Ok(renderer) => self.renderer = Some(renderer),
            Err(e) => {
                let why = format!("Could not start the GPU renderer: {e}");
                // On iOS nothing runs after the loop, and the app stays up.
                if cfg!(target_os = "ios") {
                    eprintln!("{why}");
                }
                self.error = Some(why);
                return event_loop.exit();
            }
        }
        self.t_start = host_now();
        #[cfg(target_os = "ios")]
        crate::ios::show(&window);
        window.request_redraw();
        self.window = Some(window);
        #[cfg(target_os = "ios")]
        self.measure_screen();
    }

    /// Something has come in front of the app, on a phone or tablet.
    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.pauser.hold();
        self.report();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(size.width, size.height);
                }
                #[cfg(target_os = "ios")]
                self.measure_screen();
            }
            // A Mac goes on drawing behind another window, as it always has.
            WindowEvent::Occluded(hidden) if cfg!(target_os = "ios") => {
                self.asleep = hidden;
                if let Some(window) = self.window.as_ref().filter(|_| !hidden) {
                    window.request_redraw();
                }
            }
            WindowEvent::Touch(touch) => self.touch(touch),
            WindowEvent::KeyboardInput {
                event: KeyEvent { logical_key, state: ElementState::Pressed, repeat: false, .. },
                ..
            } => self.key(&logical_key, event_loop),
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = (position.x as f32, position.y as f32);
                self.mouse_moved = host_now();
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                self.click = Some(self.mouse);
                self.mouse_moved = host_now();
            }
            WindowEvent::RedrawRequested => {
                // On the whole screen the mouse pointer shows only while the
                // mouse is in use, so it is not left lying over a game.
                // A finger points at something only while it is down.
                let show = if cfg!(target_os = "ios") { self.finger.is_some() } else { self.opts.windowed || host_now() - self.mouse_moved < MOUSE_SHOWS_SECONDS };
                if show != self.mouse_shown {
                    if let Some(window) = &self.window {
                        window.set_cursor_visible(show);
                    }
                    self.mouse_shown = show;
                }
                self.frame();
                if self.opts.seconds.is_some_and(|s| host_now() - self.t_start >= s) {
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }

    /// Every way of quitting comes through here, Cmd+Q too, after which the
    /// system ends the app without going back to `run`.
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.jukebox.shut_down();
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = self.window.as_ref().filter(|_| !self.asleep) {
            window.request_redraw();
        }
    }
}

pub fn run() {
    let opts = match Opts::parse() {
        Ok(opts) => opts,
        Err(message) => {
            if !message.is_empty() {
                eprintln!("{message}\n");
            }
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    };

    let packages = Packages::new(Packages::standard_folders(&opts.games));
    for package in &packages.list {
        println!("Game: {}", package.describe());
    }
    if packages.list.is_empty() {
        let folders: Vec<String> = packages.folders().iter().map(|folder| folder.display().to_string()).collect();
        println!("Games: none found. Looked in {}.", folders.join(", "));
    }
    if opts.list {
        packages::clean_up();
        return;
    }
    if let Some(id) = &opts.game {
        match packages.find(id) {
            Some(package) if package.loaded().is_some() => {}
            Some(package) => {
                eprintln!("--game {id}: {}", package.describe());
                std::process::exit(1);
            }
            None => {
                let ids: Vec<&str> = packages.list.iter().map(|package| package.id()).filter(|id| !id.is_empty()).collect();
                eprintln!("--game {id}: no such game. Found: {}.", if ids.is_empty() { "none".into() } else { ids.join(", ") });
                std::process::exit(1);
            }
        }
    }

    let shared = Arc::new(Shared::default());
    shared.want_pixels.store(true, Ordering::Relaxed);
    // Up to 6 hands, so bystanders cannot crowd out two players' four. 60 fps
    // if the camera has it.
    let camera = match capture::start(shared.clone(), 60.0, 6) {
        Ok(camera) => camera,
        Err(e) => {
            eprintln!("Camera: {e}");
            std::process::exit(1);
        }
    };
    println!(
        "Camera: {} at {}x{}, {:.0} fps",
        camera.info.name, camera.info.width, camera.info.height, camera.info.fps
    );

    let event_loop = EventLoop::new().expect("could not start the event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let audio = if opts.sound { Audio::start() } else { Audio::silent() };
    println!("Sound: {}", audio.status);
    let mut library = Library::new(entries(&packages), true);
    if let Some(level) = opts.level {
        library.set_level(level);
    }
    println!("Difficulty: {}", library.level().name().to_lowercase());
    let start_in = opts.game.clone();
    let mut app = App::new(opts, packages, shared, Eye::Open(camera), audio, library);
    if let Some(id) = start_in {
        app.start(&id);
    }
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("Event loop: {e}");
    }
    // The game's code must outlive the game, so the game goes first.
    app.game = None;
    packages::clean_up();
    if let Some(e) = &app.error {
        eprintln!("{e}");
        std::process::exit(1);
    }
    app.report();
}

/// The app on a phone or tablet, with the games that were linked into it.
/// This does not return: the system ends the app.
#[cfg(target_os = "ios")]
pub fn run_on_ios(games: &[packages::BuiltIn]) {
    crate::ios::prepare();
    // Until the window is there to be measured.
    device::set(Device { touch: true, ..device::get() });
    let packages = Packages::built_in(games);
    for package in &packages.list {
        println!("Game: {}", package.describe());
    }
    let shared = Arc::new(Shared::default());
    shared.want_pixels.store(true, Ordering::Relaxed);
    let camera = if cfg!(target_abi = "sim") {
        println!("Camera: the simulator has none. A finger on the screen moves a stand-in.");
        Eye::Shut
    } else {
        let (answer, opened) = std::sync::mpsc::channel();
        let shared = shared.clone();
        std::thread::spawn(move || answer.send(capture::start(shared, 60.0, 6)));
        Eye::Opening(opened)
    };
    let event_loop = EventLoop::new().expect("could not start the event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let audio = Audio::start();
    println!("Sound: {}", audio.status);
    let library = Library::new(entries(&packages), true);
    let opts = Opts { windowed: false, game: None, games: Vec::new(), list: false, sound: true, seconds: None, level: None };
    let mut app = App::new(opts, packages, shared, camera, audio, library);
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("Event loop: {e}");
    }
}

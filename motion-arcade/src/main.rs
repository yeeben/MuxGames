//! Motion Arcade: the host. It owns the camera, hand tracking and the GPU, and
//! runs one game on top: Blade Rush.
//!
//! This is the design doc's host in its simplest form. The game is linked in
//! directly; the game library, `.mgame` packages and hot reload come later.

mod audio;
mod blade_rush;
mod bubble_pop;
mod capture;
mod catch;
mod clock;
mod framing;
mod goalie;
mod keep_up;
mod library;
mod motion;
mod pause;
mod players;
mod render;
mod sdk;
mod snapshots;
mod tracker;
mod ui;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

use audio::Audio;
use blade_rush::BladeRush;
use bubble_pop::BubblePop;
use capture::{Camera, Shared};
use clock::host_now;
use library::{Choice, Library};
use render::{CamRect, Renderer, Shapes, rgb};
use framing::{Framing, Outcome};
use motion::MotionGrid;
use pause::{Pauser, Step};
use players::Players;
use sdk::{Game, Input, Motion, Out, Pointer};
use tracker::Tracker;

const USAGE: &str = "\
motion-arcade [options]
  --windowed        run in a window (fullscreen is the default)
  --game NAME       start straight in a game, skipping the framing check:
                    blade-rush, bubble-pop, keep-up, catch or goalie
  --no-sound        run silently
  --seconds N       quit after N seconds
  --snapshots DIR   play scripted rounds of every game with no camera or
                    window, save pictures and sound to DIR, then quit

Keys
  1 to 5            pick a game (1 and 2 pick a mode in Bubble Pop)
  Return or Space   press the main button on screen; skip the framing check
  M                 sound on or off
  P                 swap what the pointer follows: palm or index fingertip
  - and =           less or more smoothing of hand movement
  [ and ]           less or more prediction of hand movement
  `                 show tracking numbers
  C                 camera picture on or off
  Esc               back: pause a round, leave a game, quit from the library

By hand
  Hold a fingertip or palm on a button for 0.8 seconds to press it.
  Hold an open palm still for 1 second to go back or pause.";

struct Opts {
    windowed: bool,
    game: Option<Choice>,
    sound: bool,
    seconds: Option<f64>,
    snapshots: Option<PathBuf>,
}

impl Opts {
    fn parse() -> Result<Self, String> {
        let mut o = Opts { windowed: false, game: None, sound: true, seconds: None, snapshots: None };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
            match arg.as_str() {
                "--windowed" => o.windowed = true,
                "--no-sound" => o.sound = false,
                "--game" => {
                    o.game = Some(match value("--game")?.as_str() {
                        "blade-rush" => Choice::BladeRush,
                        "bubble-pop" => Choice::BubblePop,
                        "keep-up" => Choice::KeepUp,
                        "catch" => Choice::Catch,
                        "goalie" => Choice::Goalie,
                        other => {
                            return Err(format!(
                                "Unknown game {other}. Use blade-rush, bubble-pop, keep-up, catch or goalie."
                            ));
                        }
                    })
                }
                "--seconds" => o.seconds = Some(value("--seconds")?.parse().map_err(|_| "--seconds needs a number")?),
                "--snapshots" => o.snapshots = Some(PathBuf::from(value("--snapshots")?)),
                "--help" | "-h" => return Err(String::new()),
                other => return Err(format!("Unknown option {other}")),
            }
        }
        Ok(o)
    }
}

/// Builds a game, seeded from the clock so every round differs.
fn start_game(choice: Choice) -> Box<dyn Game> {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64);
    match choice {
        Choice::BladeRush => Box::new(BladeRush::new(true, seed)),
        Choice::BubblePop => Box::new(BubblePop::new(true, seed)),
        Choice::KeepUp => Box::new(keep_up::KeepUp::new(true, seed)),
        Choice::Catch => Box::new(catch::Catch::new(true, seed)),
        Choice::Goalie => Box::new(goalie::Goalie::new(true, seed)),
    }
}

struct App {
    opts: Opts,
    shared: Arc<Shared>,
    camera: Camera,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    refresh_hz: f32,
    tracker: Tracker,
    library: Library,
    /// The game being played, or `None` while the library is showing.
    game: Option<Box<dyn Game>>,
    /// The framing check for the game about to start, when that is showing.
    framing: Option<(Framing, Choice)>,
    /// Who is playing, from the last framing check.
    players: Players,
    pauser: Pauser,
    motion: MotionGrid,
    /// Esc was pressed this frame.
    back: bool,
    audio: Audio,
    typed: Option<char>,
    /// Follow the other part of the hand from the one the screen asks for.
    swap_pointer: bool,
    t_start: f64,
    t_last_frame: Option<f64>,
    frame_times: VecDeque<f64>,
    confirm: bool,
    show_camera: bool,
    show_debug: bool,
    error: Option<String>,
}

impl App {
    fn frame(&mut self) {
        let Some(renderer) = self.renderer.as_mut() else { return };

        // Blocks until the display can take another frame. Everything read after
        // this is as fresh as it can be for the frame about to be drawn.
        let Some(frame) = renderer.acquire() else { return };
        let now = host_now();
        let snapshot = self.shared.latest.lock().unwrap().clone();

        let (w, h) = renderer.size();
        let cam = &self.camera.info;
        let cam_rect = CamRect::fill(w, h, cam.width as f32 / cam.height.max(1) as f32);

        // The camera picture is needed for the camera layer, for the framing
        // check's lighting test and for a game that asked for the motion grid.
        let wants_motion = self.game.as_ref().is_some_and(|game| game.wants_motion());
        let wants_pixels = self.show_camera || wants_motion || self.framing.is_some();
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

        // Each screen says which part of the hand its pointer follows.
        let asked = self.game.as_ref().map_or(Pointer::Fingertip, |game| game.pointer());
        self.tracker.set_pointer(match (asked, self.swap_pointer) {
            (Pointer::Palm, false) | (Pointer::Fingertip, true) => Pointer::Palm,
            _ => Pointer::Fingertip,
        });
        if let Some(snapshot) = &snapshot {
            self.tracker.ingest(snapshot, now, h, |x, y| cam_rect.to_screen(x, y));
        }

        // This frame reaches the screen about two refreshes from now.
        let t_display = now + 2.0 / self.refresh_hz as f64;
        let dt = self.t_last_frame.map_or(1.0 / self.refresh_hz, |last| (now - last) as f32).clamp(0.001, 0.05);
        self.t_last_frame = Some(now);
        self.frame_times.push_back(now);
        while self.frame_times.front().is_some_and(|&t| now - t > 1.0) {
            self.frame_times.pop_front();
        }

        // A game sees only its players' hands. The library and the framing
        // check see every hand in view.
        let mut cursors = self.tracker.cursors(t_display, dt, h);
        let mut hands = self.tracker.poses(h);
        let in_game = self.game.is_some();
        let ignored = if in_game { self.players.assign(&mut cursors, &mut hands, w, h) } else { Vec::new() };
        let input = Input {
            now,
            dt,
            cursors,
            hands,
            confirm: std::mem::take(&mut self.confirm),
            typed: self.typed.take(),
            fps: self.frame_times.len() as f32,
            latency_ms: self.tracker.latency_ms,
            players: if in_game { self.players.count } else { 1 },
            motion: if wants_motion { self.motion.snapshot(w, h) } else { Motion::default() },
        };
        let back = std::mem::take(&mut self.back);
        let mut out = Out::default();
        let mut shapes = Shapes::new(w, h);
        let brightness = if let Some(game) = self.game.as_mut() {
            match self.pauser.update(&input, game.in_play(), game.open_palm_pauses(), back, w, h, &mut out) {
                Step::Run => game.update(&input, w, h, &mut out),
                Step::Hold => {}
                Step::Leave => out.leave = true,
            }
            game.render(&mut shapes, &input);
            self.pauser.render(&mut shapes, &input);
            game.camera_brightness()
        } else if let Some((framing, choice)) = self.framing.as_mut() {
            // No lighting verdict until a camera picture has come.
            let light = (self.motion.brightness > 0.0).then_some(self.motion.brightness);
            let (outcome, choice) = (framing.update(&input, light, back, w, h, &mut out), *choice);
            framing.render(&mut shapes, &input);
            match outcome {
                Outcome::Stay => {}
                Outcome::Back => self.framing = None,
                Outcome::Start(players) => {
                    self.players = players;
                    self.framing = None;
                    self.pauser.reset();
                    self.game = Some(start_game(choice));
                }
            }
            // Bright, so you can see where you are standing.
            0.7
        } else {
            if let Some(choice) = self.library.update(&input, w, h, &mut out) {
                self.framing = Some((Framing::new(choice.title(), choice.most_players()), choice));
            }
            self.library.render(&mut shapes, &input, if self.audio.is_on() { "ON" } else { "OFF" });
            0.12
        };
        if out.leave {
            self.game = None;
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
                format!("CAMERA {}X{}  {:.0} FPS", cam.width, cam.height, cam.fps),
                format!("SOUND  {}", self.audio.status.to_uppercase()),
            ];
            let y0 = h / 2.0 - 60.0 * u;
            shapes.rrect(36.0 * u, y0 - 14.0 * u, 560.0 * u, 214.0 * u, 12.0 * u, rgb(0x0E1116, 0.85));
            for (i, line) in lines.iter().enumerate() {
                shapes.text(52.0 * u, y0 + i as f32 * 24.0 * u, 2.0 * u, line, rgb(0xF5F7FA, 1.0));
            }
        }

        let camera_layer = self.show_camera.then_some((cam_rect, brightness));
        self.renderer.as_mut().unwrap().draw(frame, camera_layer, &shapes);
    }

    fn key(&mut self, key: &Key, event_loop: &ActiveEventLoop) {
        match key {
            Key::Named(NamedKey::Escape) => {
                // Back one step: pause a round, leave a game or the framing
                // check; out of the library to the desktop.
                if self.game.is_some() || self.framing.is_some() {
                    self.back = true;
                } else {
                    event_loop.exit();
                }
            }
            Key::Named(NamedKey::Enter | NamedKey::Space) => self.confirm = true,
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

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let mut attributes = Window::default_attributes().with_title("Motion Arcade");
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
        if let Some(mhz) = window.current_monitor().and_then(|m| m.refresh_rate_millihertz()) {
            self.refresh_hz = mhz as f32 / 1000.0;
        }
        // Two queued frames: one caps a fullscreen 120 Hz display at 40 fps (M0 finding).
        match Renderer::new(window.clone(), 2) {
            Ok(renderer) => self.renderer = Some(renderer),
            Err(e) => {
                self.error = Some(format!("Could not start the GPU renderer: {e}"));
                return event_loop.exit();
            }
        }
        self.t_start = host_now();
        window.request_redraw();
        self.window = Some(window);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::KeyboardInput {
                event: KeyEvent { logical_key, state: ElementState::Pressed, repeat: false, .. },
                ..
            } => self.key(&logical_key, event_loop),
            WindowEvent::RedrawRequested => {
                self.frame();
                if self.opts.seconds.is_some_and(|s| host_now() - self.t_start >= s) {
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

fn main() {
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

    if let Some(dir) = &opts.snapshots {
        if let Err(e) = snapshots::run(dir) {
            eprintln!("Snapshots: {e}");
            std::process::exit(1);
        }
        return;
    }

    let shared = Arc::new(Shared::default());
    shared.want_pixels.store(true, Ordering::Relaxed);
    // Up to 6 hands, so bystanders cannot crowd out two players' four. 60 fps
    // if the camera has it, BGRA for the camera layer.
    let camera = match capture::start(shared.clone(), 60.0, 6, true, None) {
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
    let game = opts.game.map(start_game);
    let mut app = App {
        opts,
        shared,
        camera,
        window: None,
        renderer: None,
        refresh_hz: 60.0,
        tracker: Tracker::new(),
        library: Library::new(true),
        game,
        framing: None,
        players: Players::solo(),
        pauser: Pauser::new(),
        motion: MotionGrid::default(),
        back: false,
        audio,
        typed: None,
        swap_pointer: false,
        t_start: host_now(),
        t_last_frame: None,
        frame_times: VecDeque::new(),
        confirm: false,
        show_camera: true,
        show_debug: false,
        error: None,
    };
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("Event loop: {e}");
    }
    if let Some(e) = &app.error {
        eprintln!("{e}");
        std::process::exit(1);
    }
    println!("Sound: {:.1} s sent to the output ({}).", app.audio.seconds_played(), app.audio.status);
    let dropped = app.shared.frames_dropped.load(Ordering::Relaxed);
    let delivered = app.shared.frames_delivered.load(Ordering::Relaxed);
    println!(
        "Camera frames: {delivered} tracked, {dropped} dropped. Tracking delay: {:.0} ms. Smoothing {:.0} ms, prediction {:.0}%.",
        app.tracker.latency_ms,
        app.tracker.smoothing * 1000.0,
        app.tracker.lead * 100.0
    );
}

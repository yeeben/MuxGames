//! Motion Arcade M0: a throwaway spike that answers one question, end-to-end latency.
//!
//! Camera -> Apple Vision hand pose -> fingertip dots drawn with wgpu. The screen
//! flashes when an index fingertip crosses the trip line, so a phone filming at
//! 240 fps can count the real motion-to-photon latency. See README.md.

mod capture;
mod clock;
mod render;
mod stats;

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

use capture::{Camera, INDEX_TIP, Shared, Snapshot};
use clock::host_now;
use render::{CamRect, Renderer, Shapes, rgb};
use stats::{Flash, RunInfo, Sample, Stats, WARMUP_SECONDS, dist};

const USAGE: &str = "\
m0-latency-spike [options]
  --windowed        run in a window (adds compositor delay; fullscreen is the default)
  --seconds N       quit after N seconds
  --hands N         most hands Vision looks for (default 2; the design doc's host uses 6)
  --fps N           camera frame rate to ask for (default 60)
  --frame-latency N frames the display queue may hold: 2 (default) or 1 (the
                    design doc's setting, which cut fullscreen 120 Hz to 40 fps)
  --vision-device D run Vision's model on cpu, gpu or ane (the Neural Engine);
                    by default Vision chooses
  --no-camera       start with the camera layer off
  --native-pixels   leave frames in the camera's own pixel format (no BGRA
                    conversion); the camera layer is unavailable
  --out DIR         where to write the report (default: current directory)";

struct Opts {
    windowed: bool,
    seconds: Option<f64>,
    hands: usize,
    fps: f64,
    camera_layer: bool,
    native_pixels: bool,
    frame_latency: u32,
    vision_device: Option<String>,
    out: PathBuf,
}

impl Opts {
    fn parse() -> Result<Self, String> {
        let mut o = Opts {
            windowed: false,
            seconds: None,
            hands: 2,
            fps: 60.0,
            camera_layer: true,
            native_pixels: false,
            frame_latency: 2,
            vision_device: None,
            out: PathBuf::from("."),
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
            match arg.as_str() {
                "--windowed" => o.windowed = true,
                "--no-camera" => o.camera_layer = false,
                "--native-pixels" => o.native_pixels = true,
                "--seconds" => o.seconds = Some(value("--seconds")?.parse().map_err(|_| "--seconds needs a number")?),
                "--hands" => o.hands = value("--hands")?.parse().map_err(|_| "--hands needs a whole number")?,
                "--frame-latency" => o.frame_latency = value("--frame-latency")?.parse().map_err(|_| "--frame-latency needs 1 or 2")?,
                "--vision-device" => o.vision_device = Some(value("--vision-device")?.to_lowercase()),
                "--fps" => o.fps = value("--fps")?.parse().map_err(|_| "--fps needs a number")?,
                "--out" => o.out = PathBuf::from(value("--out")?),
                "--help" | "-h" => return Err(String::new()),
                other => return Err(format!("Unknown option {other}")),
            }
        }
        o.camera_layer &= !o.native_pixels;
        if !(1..=2).contains(&o.frame_latency) {
            return Err("--frame-latency needs 1 or 2".into());
        }
        if o.hands == 0 || o.fps <= 0.0 {
            return Err("--hands and --fps must be above zero".into());
        }
        Ok(o)
    }
}

/// How long the screen stays white after a crossing. Three frames at 240 fps per
/// 12.5 ms, so the flash is unmissable in slow motion.
const FLASH_SECONDS: f64 = 0.066;

struct App {
    opts: Opts,
    shared: Arc<Shared>,
    camera: Camera,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    refresh_hz: f32,
    fullscreen: bool,

    stats: Stats,
    t_start: f64,
    /// Camera frames delivered by the end of warm-up.
    warmup_frames: Option<u64>,
    t_last_present: Option<f64>,
    last_seq: u64,
    /// Index fingertips of the previous camera frame, in screen pixels.
    prev_index: Vec<(f32, f32)>,
    /// The trip line's position as a fraction of the screen width.
    line: f32,
    flash_until: f64,
    show_camera: bool,
    show_hud: bool,

    /// (time, total ms, vision ms) of recent camera frames, for the on-screen numbers.
    recent: VecDeque<(f64, f32, f32)>,
    recent_frames: VecDeque<f64>,
    hud: Hud,
    hud_updated: f64,
    hud_cam_frames: u64,
    error: Option<String>,
}

#[derive(Default)]
struct Hud {
    total_ms: Option<f32>,
    vision_ms: Option<f32>,
    render_fps: f32,
    camera_fps: f32,
    hands: usize,
}

impl App {
    fn new(opts: Opts, shared: Arc<Shared>, camera: Camera) -> Self {
        let show_camera = opts.camera_layer;
        Self {
            opts,
            shared,
            camera,
            window: None,
            renderer: None,
            refresh_hz: 60.0,
            fullscreen: false,
            stats: Stats::default(),
            t_start: host_now(),
            warmup_frames: None,
            t_last_present: None,
            last_seq: 0,
            prev_index: Vec::new(),
            line: 0.5,
            flash_until: 0.0,
            show_camera,
            show_hud: true,
            recent: VecDeque::new(),
            recent_frames: VecDeque::new(),
            hud: Hud::default(),
            hud_updated: 0.0,
            hud_cam_frames: 0,
            error: None,
        }
    }

    fn frame(&mut self) {
        let Some(renderer) = self.renderer.as_mut() else { return };

        // Blocks until the display can take another frame. Everything read after
        // this is as fresh as it can be for the frame about to be drawn.
        let Some(frame) = renderer.acquire() else { return };
        let now = host_now();
        let snapshot: Option<Arc<Snapshot>> = self.shared.latest.lock().unwrap().clone();

        if self.show_camera {
            let pixels = self.shared.frame.lock().unwrap().take();
            if let Some(pixels) = pixels {
                renderer.upload_camera(&pixels);
                *self.shared.spare.lock().unwrap() = Some(pixels.data);
            }
        }

        let (w, h) = renderer.size();
        let cam = &self.camera.info;
        let cam_rect = CamRect::fill(w, h, cam.width as f32 / cam.height.max(1) as f32);
        let line_x = self.line * w;
        let unit = (h / 900.0).max(1.0); // the mockups are drawn 900 px tall

        // A camera frame not seen before: check for a trip-line crossing.
        let mut new_snapshot = None;
        let mut flashed_from = None;
        if let Some(s) = snapshot.as_ref().filter(|s| s.seq != self.last_seq) {
            self.last_seq = s.seq;
            new_snapshot = Some(s.clone());
            let index: Vec<(f32, f32)> = s
                .hands
                .iter()
                .filter_map(|hand| hand.tips[INDEX_TIP])
                .map(|tip| cam_rect.to_screen(tip.x, tip.y))
                .collect();
            for &(x, y) in &index {
                // The same fingertip in the previous frame is the nearest one, if it is close.
                let nearest = self
                    .prev_index
                    .iter()
                    .map(|&(px, py)| (px, (px - x).hypot(py - y)))
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((prev_x, distance)) = nearest {
                    if distance < w * 0.35 && (prev_x - line_x) * (x - line_x) < 0.0 {
                        flashed_from = Some(s.t_capture);
                        self.flash_until = now + FLASH_SECONDS;
                    }
                }
            }
            self.prev_index = index;
        }

        let mut shapes = Shapes::new(w, h);

        // Trip line: dashed, like the framing check's guides in the mockups.
        let dash = 28.0 * unit;
        let mut y = 0.0;
        while y < h {
            shapes.rect(line_x - 2.0 * unit, y, 4.0 * unit, dash * 0.6, rgb(0xFFFFFF, 0.75));
            y += dash;
        }

        // Fingertips: the first hand cyan, the second amber. The index tip is the big one.
        if let Some(s) = &snapshot {
            for (i, hand) in s.hands.iter().enumerate() {
                let color = if i % 2 == 0 { 0x3DD9FF } else { 0xFFB020 };
                for (j, tip) in hand.tips.iter().enumerate() {
                    let Some(tip) = tip else { continue };
                    let (x, y) = cam_rect.to_screen(tip.x, tip.y);
                    if j == INDEX_TIP {
                        shapes.circle(x, y, 26.0 * unit, rgb(color, 0.35));
                        shapes.circle(x, y, 15.0 * unit, rgb(color, 1.0));
                        shapes.circle(x, y, 6.0 * unit, rgb(0xFFFFFF, 1.0));
                    } else {
                        shapes.circle(x, y, 8.0 * unit, rgb(color, 0.9));
                    }
                }
            }
        }

        let flashing = now < self.flash_until;
        if flashing {
            shapes.rect(0.0, 0.0, w, h, rgb(0xFFFFFF, 1.0));
        } else if self.show_hud {
            self.draw_hud(&mut shapes, unit);
        }

        let camera_layer = (self.show_camera && !flashing).then_some((cam_rect, 0.16));
        self.renderer.as_mut().unwrap().draw(frame, camera_layer, &shapes);
        let t_queued = host_now();

        // Timings. A camera frame is measured once, on the first display frame that used it.
        let t = (t_queued - self.t_start) as f32;
        let warm = t_queued - self.t_start >= WARMUP_SECONDS;
        if warm && self.warmup_frames.is_none() {
            self.warmup_frames = Some(self.shared.frames_delivered.load(Ordering::Relaxed));
            self.shared.frames_dropped.store(0, Ordering::Relaxed);
        }
        if let Some(last) = self.t_last_present.filter(|_| warm) {
            self.stats.frame_ms.push(((t_queued - last) * 1000.0) as f32);
            self.stats.frame_cpu_ms.push(((t_queued - now) * 1000.0) as f32);
        }
        self.t_last_present = Some(t_queued);
        self.recent_frames.push_back(t_queued);
        if let Some(s) = new_snapshot {
            let delivery = ((s.t_callback - s.t_capture) * 1000.0) as f32;
            if !warm {
                // Left out: Vision loads its model on the first frame.
            } else if (0.0..500.0).contains(&delivery) {
                // Camera timestamps should be on the host clock, a little in the past.
                let sample = Sample {
                    t,
                    delivery,
                    vision: ((s.t_vision_done - s.t_callback) * 1000.0) as f32,
                    wait: ((t_queued - s.t_vision_done) * 1000.0) as f32,
                    total: ((t_queued - s.t_capture) * 1000.0) as f32,
                    hands: s.hands.len(),
                };
                self.recent.push_back((t_queued, sample.total, sample.vision));
                self.stats.samples.push(sample);
                if let Some(t_capture) = flashed_from {
                    self.stats.flashes.push(Flash {
                        t,
                        software_ms: ((t_queued - t_capture) * 1000.0) as f32,
                    });
                }
            } else {
                self.stats.bad_timestamps += 1;
            }
            self.hud.hands = s.hands.len();
        }
        self.update_hud(t_queued);
    }

    /// Refreshes the on-screen numbers four times a second from the last two seconds.
    fn update_hud(&mut self, now: f64) {
        while self.recent.front().is_some_and(|r| now - r.0 > 2.0) {
            self.recent.pop_front();
        }
        while self.recent_frames.front().is_some_and(|&t| now - t > 1.0) {
            self.recent_frames.pop_front();
        }
        if now - self.hud_updated < 0.25 {
            return;
        }
        let delivered = self.shared.frames_delivered.load(Ordering::Relaxed);
        if self.hud_updated > 0.0 {
            let fps = (delivered - self.hud_cam_frames) as f64 / (now - self.hud_updated);
            self.hud.camera_fps = self.hud.camera_fps * 0.7 + fps as f32 * 0.3;
        }
        self.hud_cam_frames = delivered;
        self.hud_updated = now;
        self.hud.total_ms = dist(self.recent.iter().map(|r| r.1)).map(|d| d.p50);
        self.hud.vision_ms = dist(self.recent.iter().map(|r| r.2)).map(|d| d.p50);
        self.hud.render_fps = self.recent_frames.len() as f32;
    }

    fn draw_hud(&self, shapes: &mut Shapes, unit: f32) {
        let px = (2.0 * unit).round().max(2.0);
        let line_height = 11.0 * px;
        let (x, mut y) = (24.0 * unit, 24.0 * unit);
        let cam = &self.camera.info;
        let ms = |v: Option<f32>| v.map_or("--".to_string(), |v| format!("{v:.1}"));

        let mut lines: Vec<(String, u32)> = Vec::new();
        match self.hud.total_ms {
            Some(total) => {
                let color = if total < 60.0 { 0x4ADE80 } else if total < 80.0 { 0xFFB020 } else { 0xFF4D6D };
                lines.push((format!("CAMERA TO FRAME QUEUED  {total:.1} MS"), color));
            }
            None => lines.push(("WAITING FOR THE CAMERA".into(), 0xFFB020)),
        }
        lines.push((format!("VISION HAND POSE  {} MS   HANDS {}", ms(self.hud.vision_ms), self.hud.hands), 0xF5F7FA));
        lines.push((
            format!("CAMERA {}X{}  {:.0} FPS ASKED  {:.0} DELIVERED", cam.width, cam.height, cam.fps, self.hud.camera_fps),
            0xF5F7FA,
        ));
        lines.push((format!("RENDER {:.0} FPS  DISPLAY {:.0} HZ", self.hud.render_fps, self.refresh_hz), 0xF5F7FA));
        lines.push((format!("FLASHES {}", self.stats.flashes.len()), 0xF5F7FA));
        lines.push((String::new(), 0));
        lines.push(("LEFT/RIGHT MOVE LINE   SPACE TEST FLASH".into(), 0xC9D1DC));
        lines.push(("C CAMERA   H HIDE THIS   ESC QUIT + REPORT".into(), 0xC9D1DC));

        let width = lines.iter().map(|l| l.0.len()).max().unwrap_or(0) as f32 * 6.0 * px;
        shapes.rect(
            x - 12.0 * unit,
            y - 12.0 * unit,
            width + 24.0 * unit,
            lines.len() as f32 * line_height + 16.0 * unit,
            rgb(0x0E1116, 0.82),
        );
        for (text, color) in &lines {
            shapes.text(x, y, px, text, rgb(*color, 1.0));
            y += line_height;
        }
    }

    fn key(&mut self, key: &Key, event_loop: &ActiveEventLoop) {
        match key {
            Key::Named(NamedKey::Escape) => event_loop.exit(),
            Key::Named(NamedKey::ArrowLeft) => self.line = (self.line - 0.01).max(0.05),
            Key::Named(NamedKey::ArrowRight) => self.line = (self.line + 0.01).min(0.95),
            Key::Named(NamedKey::Space) => self.flash_until = host_now() + FLASH_SECONDS,
            Key::Character(c) => match c.to_lowercase().as_str() {
                "q" => event_loop.exit(),
                "h" => self.show_hud = !self.show_hud,
                "c" if !self.opts.native_pixels => {
                    self.show_camera = !self.show_camera;
                    self.shared.want_pixels.store(self.show_camera, Ordering::Relaxed);
                }
                _ => {}
            },
            _ => {}
        }
    }

    /// Writes the report and the per-frame samples, and prints the report.
    fn finish(&self) {
        let seconds = (host_now() - self.t_start - WARMUP_SECONDS).max(0.001);
        let delivered = self.shared.frames_delivered.load(Ordering::Relaxed);
        let chip = std::process::Command::new("sysctl")
            .args(["-n", "machdep.cpu.brand_string"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        let report = self.stats.report(&RunInfo {
            camera: &self.camera.info,
            gpu: self.renderer.as_ref().map_or("", |r| r.adapter_name.as_str()),
            chip: &chip,
            refresh_hz: self.refresh_hz,
            fullscreen: self.fullscreen,
            camera_layer: self.show_camera,
            bgra: !self.opts.native_pixels,
            frame_latency: self.opts.frame_latency,
            max_hands: self.opts.hands,
            seconds,
            frames_delivered: delivered - self.warmup_frames.unwrap_or(delivered),
            frames_dropped: self.shared.frames_dropped.load(Ordering::Relaxed),
            vision_errors: self.shared.vision_errors.load(Ordering::Relaxed),
        });
        println!("{report}");
        let written = std::fs::create_dir_all(&self.opts.out)
            .and_then(|_| std::fs::write(self.opts.out.join("report.txt"), &report))
            .and_then(|_| std::fs::write(self.opts.out.join("samples.csv"), self.stats.csv()));
        match written {
            Ok(()) => println!("Wrote report.txt and samples.csv to {}", self.opts.out.display()),
            Err(e) => eprintln!("Could not write the report to {}: {e}", self.opts.out.display()),
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let mut attributes = Window::default_attributes().with_title("M0 latency spike");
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
        self.fullscreen = !self.opts.windowed;
        window.set_cursor_visible(self.opts.windowed);
        if let Some(mhz) = window.current_monitor().and_then(|m| m.refresh_rate_millihertz()) {
            self.refresh_hz = mhz as f32 / 1000.0;
        }
        match Renderer::new(window.clone(), self.opts.frame_latency) {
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
                event: KeyEvent { logical_key, state: ElementState::Pressed, .. },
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

    let shared = Arc::new(Shared::default());
    shared.want_pixels.store(opts.camera_layer, Ordering::Relaxed);
    let camera = match capture::start(
        shared.clone(),
        opts.fps,
        opts.hands,
        !opts.native_pixels,
        opts.vision_device.as_deref(),
    ) {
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
    let mut app = App::new(opts, shared, camera);
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("Event loop: {e}");
    }
    if let Some(e) = &app.error {
        eprintln!("{e}");
        std::process::exit(1);
    }
    app.finish();
}

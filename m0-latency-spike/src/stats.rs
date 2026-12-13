//! Per-stage timings and the end-of-run report.

use std::fmt::Write as _;

use crate::capture::CameraInfo;

/// M0's gate and the v1 goal from the design doc, in milliseconds.
pub const GATE_MS: f32 = 80.0;
pub const GOAL_MS: f32 = 60.0;

/// The first second is left out of every number: Vision loads its model on the
/// first frame and the camera is still settling.
pub const WARMUP_SECONDS: f64 = 1.0;

/// One camera frame's trip through the pipeline, in milliseconds.
pub struct Sample {
    /// Seconds since the run started.
    pub t: f32,
    /// Camera capture timestamp to the capture delegate being called.
    pub delivery: f32,
    /// Apple Vision hand pose.
    pub vision: f32,
    /// Vision done to the frame that used it being handed to the display queue.
    pub wait: f32,
    /// Capture timestamp to that hand-off.
    pub total: f32,
    pub hands: usize,
}

pub struct Flash {
    pub t: f32,
    /// Capture timestamp of the frame that showed the crossing, to the flash
    /// frame being handed to the display queue.
    pub software_ms: f32,
}

#[derive(Default)]
pub struct Stats {
    pub samples: Vec<Sample>,
    /// Time between consecutive presented frames.
    pub frame_ms: Vec<f32>,
    /// CPU time per display frame, from the drawable arriving to the frame being queued.
    pub frame_cpu_ms: Vec<f32>,
    pub flashes: Vec<Flash>,
    /// Camera frames whose timestamp was not on the host clock.
    pub bad_timestamps: u64,
}

pub struct Dist {
    pub n: usize,
    pub p50: f32,
    pub p95: f32,
    pub max: f32,
}

pub fn dist(values: impl Iterator<Item = f32>) -> Option<Dist> {
    let mut v: Vec<f32> = values.filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return None;
    }
    v.sort_by(f32::total_cmp);
    let at = |q: f32| v[((v.len() - 1) as f32 * q).round() as usize];
    Some(Dist { n: v.len(), p50: at(0.5), p95: at(0.95), max: v[v.len() - 1] })
}

fn row(out: &mut String, label: &str, d: &Option<Dist>) {
    match d {
        Some(d) => {
            let _ = writeln!(out, "  {label:<34} {:>7.1} {:>7.1} {:>7.1}   n={}", d.p50, d.p95, d.max, d.n);
        }
        None => {
            let _ = writeln!(out, "  {label:<34}  no data");
        }
    }
}

pub struct RunInfo<'a> {
    pub camera: &'a CameraInfo,
    pub gpu: &'a str,
    pub chip: &'a str,
    pub refresh_hz: f32,
    pub fullscreen: bool,
    pub camera_layer: bool,
    pub bgra: bool,
    pub frame_latency: u32,
    pub max_hands: usize,
    pub seconds: f64,
    pub frames_delivered: u64,
    pub frames_dropped: u64,
    pub vision_errors: u64,
}

impl Stats {
    pub fn report(&self, run: &RunInfo) -> String {
        let mut o = String::new();
        let cam = run.camera;
        let refresh_ms = 1000.0 / run.refresh_hz;
        let cam_interval_ms = (1000.0 / cam.fps) as f32;

        let _ = writeln!(o, "Motion Arcade - M0 latency spike");
        let _ = writeln!(o, "================================\n");
        let _ = writeln!(o, "Setup");
        let _ = writeln!(o, "  Chip            {}", run.chip);
        let _ = writeln!(o, "  GPU             {}", run.gpu);
        let _ = writeln!(
            o,
            "  Display         {:.0} Hz, {}",
            run.refresh_hz,
            if run.fullscreen { "fullscreen" } else { "windowed (adds compositor delay)" }
        );
        let _ = writeln!(o, "  Display queue   FIFO, at most {} frame(s) queued", run.frame_latency);
        let _ = writeln!(o, "  Camera          {}", cam.name);
        let _ = writeln!(o, "  Camera format   {}x{} at {:.0} fps requested", cam.width, cam.height, cam.fps);
        let _ = writeln!(
            o,
            "  Center Stage    {}",
            if cam.center_stage_supported { "supported by this camera; switched off" } else { "not supported by this camera" }
        );
        let _ = writeln!(o, "  Vision          hand pose, up to {} hands", run.max_hands);
        let _ = writeln!(o, "  Vision runs on  {} (offered: {})", cam.vision_device, cam.vision_devices.join(", "));
        let _ = writeln!(o, "  Camera pixels   {}", if run.bgra { "converted to BGRA" } else { "camera's own format (no conversion)" });
        let _ = writeln!(o, "  Camera layer    {}", if run.camera_layer { "on (CPU copy)" } else { "off" });
        let _ = writeln!(o, "  Measured for    {:.1} s (after {WARMUP_SECONDS:.0} s of warm-up)\n", run.seconds);

        let _ = writeln!(o, "Camera frame rate (open question in the design doc)");
        let delivered_fps = run.frames_delivered as f64 / run.seconds.max(0.001);
        let _ = writeln!(o, "  Delivered       {delivered_fps:.1} fps ({} frames, {} dropped because Vision was busy)", run.frames_delivered, run.frames_dropped);
        let _ = writeln!(o, "  Every format the camera offers:");
        for f in &cam.formats {
            let _ = writeln!(o, "    {f}");
        }
        if run.vision_errors > 0 {
            let _ = writeln!(o, "  Vision failed on {} frames", run.vision_errors);
        }
        let _ = writeln!(o);

        let with_hands = |s: &&Sample| s.hands > 0;
        let tracked = self.samples.iter().filter(with_hands).count();
        // Use frames with a hand in view when there are enough: Vision does less work on an empty frame.
        let use_tracked = tracked >= 30;
        let chosen: Vec<&Sample> = self.samples.iter().filter(|s| !use_tracked || s.hands > 0).collect();
        let _ = writeln!(
            o,
            "Stage timings, ms ({})",
            if use_tracked {
                format!("{tracked} camera frames with a hand in view")
            } else {
                format!("all {} camera frames; fewer than 30 had a hand in view, so Vision time is optimistic", self.samples.len())
            }
        );
        let _ = writeln!(o, "  {:<34} {:>7} {:>7} {:>7}", "", "p50", "p95", "max");
        row(&mut o, "Camera timestamp -> delivered", &dist(chosen.iter().map(|s| s.delivery)));
        row(&mut o, "Vision hand pose", &dist(chosen.iter().map(|s| s.vision)));
        row(&mut o, "Tracked -> frame queued", &dist(chosen.iter().map(|s| s.wait)));
        let total = dist(chosen.iter().map(|s| s.total));
        row(&mut o, "Camera timestamp -> frame queued", &total);
        if self.bad_timestamps > 0 {
            let _ = writeln!(o, "  {} frames had a timestamp that was not on the host clock and were left out", self.bad_timestamps);
        }
        let _ = writeln!(o);

        let _ = writeln!(o, "Rendering");
        let frames = dist(self.frame_ms.iter().copied());
        if let Some(f) = &frames {
            let late = self.frame_ms.iter().filter(|&&ms| ms > refresh_ms * 1.5).count();
            let mean = self.frame_ms.iter().sum::<f32>() / self.frame_ms.len() as f32;
            let _ = writeln!(o, "  Frame rate      {:.1} fps average (display is {:.0} Hz)", 1000.0 / mean, run.refresh_hz);
            let _ = writeln!(o, "  Frame interval  p50 {:.2} ms, p95 {:.2} ms, max {:.1} ms", f.p50, f.p95, f.max);
            let _ = writeln!(o, "  Late frames     {late} of {} (longer than 1.5 refresh intervals)", f.n);
            if let Some(c) = dist(self.frame_cpu_ms.iter().copied()) {
                let _ = writeln!(o, "  Build + submit  p50 {:.2} ms, p95 {:.2} ms, max {:.1} ms of CPU per frame", c.p50, c.p95, c.max);
            }
            let _ = writeln!(o);
        } else {
            let _ = writeln!(o, "  No frames were presented\n");
        }

        let _ = writeln!(o, "Trip-line flashes: {}", self.flashes.len());
        if let Some(d) = dist(self.flashes.iter().map(|f| f.software_ms)) {
            let _ = writeln!(o, "  Crossing frame's timestamp -> flash frame queued: p50 {:.1} ms, max {:.1} ms", d.p50, d.max);
            for flash in self.flashes.iter().take(20) {
                let _ = writeln!(o, "    at {:>6.1} s  {:.1} ms", flash.t, flash.software_ms);
            }
        }
        let _ = writeln!(o);

        let _ = writeln!(o, "Motion-to-photon estimate (software only)");
        match &total {
            Some(t) => {
                let queue_ms = refresh_ms * run.frame_latency as f32;
                let estimate = t.p50 + cam_interval_ms / 2.0 + queue_ms;
                let worst = t.p95 + cam_interval_ms + queue_ms;
                let _ = writeln!(o, "  {:>6.1} ms  camera timestamp -> frame queued (p50, measured)", t.p50);
                let _ = writeln!(o, "  {:>6.1} ms  motion waits half a camera frame on average to be captured", cam_interval_ms / 2.0);
                let _ = writeln!(o, "  {:>6.1} ms  queued frame waits up to {} refresh(es) to reach the display", queue_ms, run.frame_latency);
                let _ = writeln!(o, "  ---------");
                let _ = writeln!(o, "  {estimate:>6.1} ms  typical;  about {worst:.0} ms at the slow end (p95, full camera frame)");
                let _ = writeln!(o, "  Not included: sensor exposure and readout before the timestamp, and the panel's response.\n");
                let verdict = if estimate < GOAL_MS {
                    "under the 60 ms goal"
                } else if estimate < GATE_MS {
                    "under the 80 ms gate, over the 60 ms goal"
                } else {
                    "OVER the 80 ms gate"
                };
                let _ = writeln!(o, "Gate (under {GATE_MS:.0} ms): software estimate is {verdict}.");
                let _ = writeln!(o, "This is an estimate. The gate is decided by the 240 fps phone measurement in the README.");
            }
            None => {
                let _ = writeln!(o, "  No camera frames were tracked, so there is nothing to estimate.");
            }
        }
        o
    }

    pub fn csv(&self) -> String {
        let mut o = String::from("t_s,delivery_ms,vision_ms,wait_ms,total_ms,hands\n");
        for s in &self.samples {
            let _ = writeln!(o, "{:.3},{:.2},{:.2},{:.2},{:.2},{}", s.t, s.delivery, s.vision, s.wait, s.total, s.hands);
        }
        o
    }
}

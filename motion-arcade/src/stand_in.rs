//! Somebody to play with in the iOS simulator, which has no camera. A finger
//! on the screen moves a hand, and a body and a face with it, and they stay
//! where the finger left them. They go the same way as what the camera sees,
//! from `Shared::latest` on, so everything after Vision is the real thing.

use std::f32::consts::TAU;
use std::ffi::c_void;
use std::sync::Arc;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Imp, Sel};
use objc2::sel;

use crate::capture::{FaceMarks, Hand, Shared, Snapshot, Tip};
use crate::render::CamRect;

#[derive(Default)]
pub struct StandIn {
    seq: u64,
    at: Option<(f32, f32)>,
    /// How far open the mouth is: it opens under a finger.
    open: f32,
}

impl StandIn {
    /// Puts out what a camera frame taken at `now` would have shown. `finger`
    /// is where the screen is touched and `tip` says the hand is followed by
    /// its index fingertip, so that is what goes under the finger.
    pub fn pose(&mut self, shared: &Shared, now: f64, finger: Option<(f32, f32)>, tip: bool, rect: CamRect, (w, h): (f32, f32)) {
        self.at = finger.or(self.at).or(Some((w * 0.5, h * 0.55)));
        let (x, y) = self.at.unwrap();
        self.open = if finger.is_some() { 1.0 } else { 0.0 };
        // From the screen back to the camera's own coordinates, undoing the mirror.
        let seen = |(x, y): (f32, f32)| Tip { x: 1.0 - (x - rect.x) / rect.w, y: 1.0 - (y - rect.y) / rect.h };

        let size = 0.06 * h;
        let (from_x, from_y) = if tip { (-0.25, 1.9) } else { (0.0, 0.6) };
        let joint = |(a, b): (f32, f32)| Some(seen((x + (a - from_x) * size, y - (b - from_y) * size)));
        let hand = Hand {
            tips: [(-0.75, 1.0), (-0.25, 1.9), (0.0, 2.0), (0.22, 1.85), (0.45, 1.55)].map(joint),
            wrist: joint((0.0, 0.0)),
            middle_base: joint((0.0, 1.0)),
            other_bases: [(-0.25, 1.0), (0.2, 0.95), (0.4, 0.85)].map(joint),
        };

        // Standing with the arms a little out. Up and down count for less.
        let tall = 0.15 * h;
        let neck = 0.34 * h + 0.35 * (y - 0.55 * h);
        let body = [
            (0.0, -0.45), (0.0, 0.0), (-0.45, 0.05), (0.45, 0.05), (-0.75, 0.7), (0.75, 0.7), (-0.95, 1.3), (0.95, 1.3),
            (-0.28, 1.45), (0.28, 1.45), (-0.3, 2.35), (0.3, 2.35), (-0.3, 3.2), (0.3, 3.2),
        ]
        .map(|(a, b)| Some(seen((x + a * tall, neck + b * tall))));

        let ring = |rx: f32, ry: f32, points: usize| {
            (0..points).map(|i| (i as f32 / points as f32 * TAU).sin_cos()).map(|(sin, cos)| seen((x + rx * cos, y + ry * sin))).collect()
        };
        let face = FaceMarks {
            center: seen((x, y - 0.07 * h)),
            size: (0.28 * h / rect.w, 0.3 * h / rect.h),
            outer_lips: ring(0.05 * h, (0.018 + 0.03 * self.open) * h, 12),
            inner_lips: ring(0.038 * h, (0.003 + 0.03 * self.open) * h, 8),
        };

        self.seq += 1;
        *shared.latest.lock().unwrap() = Some(Arc::new(Snapshot { seq: self.seq, t_capture: now - 0.03, hands: vec![hand], bodies: vec![body], faces: vec![face] }));
    }
}

#[link(name = "Metal", kind = "framework")]
unsafe extern "C" {
    fn MTLCreateSystemDefaultDevice() -> *mut AnyObject;
}

/// When it starts, wgpu tries out a way of drawing that the app does not use,
/// to see whether the GPU can do it. The simulator's GPU cannot, and ends the
/// app for asking. This has it say no instead, which wgpu takes for an answer.
/// Call it before the renderer is made.
pub fn let_wgpu_ask() {
    extern "C-unwind" fn no(_device: *mut AnyObject, _ask: Sel, _descriptor: *mut c_void, _most: usize, _options: usize) -> *mut AnyObject {
        std::ptr::null_mut()
    }
    let ask = sel!(newIndirectCommandBufferWithDescriptor:maxCommandCount:options:);
    // The class is only there once a GPU has been asked for.
    // SAFETY: the function gives back a device to keep, or nothing.
    let Some(device) = (unsafe { Retained::from_raw(MTLCreateSystemDefaultDevice()) }) else { return };
    let Some(method) = device.class().instance_method(ask) else { return };
    // SAFETY: `no` takes and returns what the method it replaces does, which
    // is declared as giving back nothing when it fails.
    unsafe {
        let no: extern "C-unwind" fn(*mut AnyObject, Sel, *mut c_void, usize, usize) -> *mut AnyObject = no;
        method.set_implementation(std::mem::transmute::<_, Imp>(no));
    }
}

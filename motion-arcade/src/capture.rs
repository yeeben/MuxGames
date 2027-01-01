//! Camera capture (AVFoundation) and hand pose, body pose and faces (Apple Vision).
//!
//! The capture delegate runs on its own dispatch queue. For each frame it runs
//! Vision, publishes the fingertips (and, while a game wants them, everyone's
//! body joints and everyone's face and lips) into `Shared::latest`, and (if the camera
//! layer is on) copies the pixels for the renderer. The render loop never waits
//! on any of this: it only reads the newest snapshot.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use block2::RcBlock;
use dispatch2::{DispatchQoS, DispatchQueue, DispatchQueueAttr, DispatchRetained};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_av_foundation::{
    AVAuthorizationStatus, AVCaptureCenterStageControlMode, AVCaptureConnection, AVCaptureDevice,
    AVCaptureDeviceFormat, AVCaptureDeviceInput, AVCaptureDevicePosition,
    AVCaptureDeviceTypeBuiltInWideAngleCamera, AVCaptureOutput, AVCaptureSession,
    AVCaptureVideoDataOutput, AVCaptureVideoDataOutputSampleBufferDelegate, AVMediaTypeVideo,
};
use objc2_core_foundation::CFString;
use objc2_core_media::{CMSampleBuffer, CMTime, CMVideoFormatDescriptionGetDimensions};
use objc2_core_video::{
    CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow, CVPixelBufferGetHeight,
    CVPixelBufferGetWidth, CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags,
    CVPixelBufferUnlockBaseAddress, kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_32BGRA,
};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};
use objc2_vision::{
    VNDetectFaceLandmarksRequest, VNFaceLandmarkRegion2D,
    VNDetectHumanBodyPoseRequest, VNHumanBodyPoseObservationJointName,
    VNHumanBodyPoseObservationJointNameLeftAnkle, VNHumanBodyPoseObservationJointNameLeftElbow,
    VNHumanBodyPoseObservationJointNameLeftHip, VNHumanBodyPoseObservationJointNameLeftKnee,
    VNHumanBodyPoseObservationJointNameLeftShoulder, VNHumanBodyPoseObservationJointNameLeftWrist,
    VNHumanBodyPoseObservationJointNameNeck, VNHumanBodyPoseObservationJointNameNose,
    VNHumanBodyPoseObservationJointNameRightAnkle, VNHumanBodyPoseObservationJointNameRightElbow,
    VNHumanBodyPoseObservationJointNameRightHip, VNHumanBodyPoseObservationJointNameRightKnee,
    VNHumanBodyPoseObservationJointNameRightShoulder, VNHumanBodyPoseObservationJointNameRightWrist,
    VNDetectHumanHandPoseRequest, VNHumanHandPoseObservationJointName,
    VNHumanHandPoseObservationJointNameIndexMCP, VNHumanHandPoseObservationJointNameIndexTip,
    VNHumanHandPoseObservationJointNameLittleMCP, VNHumanHandPoseObservationJointNameLittleTip,
    VNHumanHandPoseObservationJointNameRingMCP,
    VNHumanHandPoseObservationJointNameMiddleMCP, VNHumanHandPoseObservationJointNameMiddleTip,
    VNHumanHandPoseObservationJointNameRingTip, VNHumanHandPoseObservationJointNameWrist,
    VNHumanHandPoseObservationJointNameThumbTip, VNRequest,
    VNSequenceRequestHandler,
};
#[cfg(target_os = "ios")]
use objc2_av_foundation::AVCaptureDeviceRotationCoordinator;

/// Joints below this confidence are dropped, as the design doc's tracker does.
pub const MIN_CONFIDENCE: f32 = 0.3;

/// Index into `Hand::tips`.
pub const INDEX_TIP: usize = 1;

/// Body joints below this confidence are dropped. Vision is less sure of
/// body joints than of fingertips, so this is a little lower.
pub const MIN_BODY_CONFIDENCE: f32 = 0.2;

/// One person's joints, in camera coordinates, in the order of the SDK's
/// `Joint`: nose, neck, shoulders, elbows, wrists, hips, knees, ankles (each
/// pair left then right).
pub type BodyJoints = [Option<Tip>; 14];

/// A fingertip in camera coordinates: 0..1, origin bottom-left, not mirrored.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tip {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Hand {
    /// Thumb, index, middle, ring, little.
    pub tips: [Option<Tip>; 5],
    pub wrist: Option<Tip>,
    /// The knuckle at the base of the middle finger. With the wrist it gives
    /// the hand's size, which gestures are measured against.
    pub middle_base: Option<Tip>,
    /// The knuckles at the base of the index, ring and little fingers. In a
    /// fist or a hand seen edge-on the fingertips are hidden, and these with
    /// the wrist are what is left to say where the hand is.
    pub other_bases: [Option<Tip>; 3],
}

/// One face in camera coordinates: the box round it, and the points Vision
/// puts along the outer and inner edges of the lips.
#[derive(Clone, Debug, Default)]
pub struct FaceMarks {
    /// The middle of the face's box, and its width and height.
    pub center: Tip,
    pub size: (f32, f32),
    pub outer_lips: Vec<Tip>,
    pub inner_lips: Vec<Tip>,
}

/// The result of one camera frame.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub seq: u64,
    /// The frame's presentation timestamp: when the camera captured it, in
    /// host-clock seconds.
    pub t_capture: f64,
    pub hands: Vec<Hand>,
    /// Empty unless `Shared::want_bodies` was set for this frame. The app
    /// sets it for a game that tracks bodies, and for any game played with
    /// hands, whose arms say where a hand is when the hand cannot be read.
    pub bodies: Vec<BodyJoints>,
    /// Empty unless `Shared::want_faces` was set for this frame.
    pub faces: Vec<FaceMarks>,
}

/// One camera frame's pixels, BGRA, for the camera layer.
pub struct CamFrame {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub data: Vec<u8>,
}

#[derive(Default)]
pub struct Shared {
    pub latest: Mutex<Option<Arc<Snapshot>>>,
    pub frame: Mutex<Option<CamFrame>>,
    /// Buffers handed back by the renderer so the capture thread can reuse them.
    pub spare: Mutex<Option<Vec<u8>>>,
    pub want_pixels: AtomicBool,
    /// Run body pose as well as hand pose on each frame.
    pub want_bodies: AtomicBool,
    /// Look for faces and their lips on each frame.
    pub want_faces: AtomicBool,
    pub frames_delivered: AtomicU64,
    pub frames_dropped: AtomicU64,
}

struct Ivars {
    shared: Arc<Shared>,
    request: Retained<VNDetectHumanHandPoseRequest>,
    requests: Retained<NSArray<VNRequest>>,
    body_request: Retained<VNDetectHumanBodyPoseRequest>,
    face_request: Retained<VNDetectFaceLandmarksRequest>,
    handler: Retained<VNSequenceRequestHandler>,
    seq: Cell<u64>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "MotionArcadeFrameDelegate"]
    #[ivars = Ivars]
    struct FrameDelegate;

    unsafe impl NSObjectProtocol for FrameDelegate {}

    unsafe impl AVCaptureVideoDataOutputSampleBufferDelegate for FrameDelegate {
        #[unsafe(method(captureOutput:didOutputSampleBuffer:fromConnection:))]
        fn did_output(
            &self,
            _output: &AVCaptureOutput,
            sample_buffer: &CMSampleBuffer,
            _connection: &AVCaptureConnection,
        ) {
            self.on_frame(sample_buffer);
        }

        #[unsafe(method(captureOutput:didDropSampleBuffer:fromConnection:))]
        fn did_drop(
            &self,
            _output: &AVCaptureOutput,
            _sample_buffer: &CMSampleBuffer,
            _connection: &AVCaptureConnection,
        ) {
            self.ivars().shared.frames_dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
);

impl FrameDelegate {
    fn new(shared: Arc<Shared>, max_hands: usize) -> Retained<Self> {
        let request = unsafe { VNDetectHumanHandPoseRequest::new() };
        unsafe { request.setMaximumHandCount(max_hands) };
        let as_request: &VNRequest = &request;
        let requests = NSArray::from_slice(&[as_request]);
        let body_request = unsafe { VNDetectHumanBodyPoseRequest::new() };
        let face_request = unsafe { VNDetectFaceLandmarksRequest::new() };
        let handler = unsafe { VNSequenceRequestHandler::new() };
        let this = Self::alloc().set_ivars(Ivars {
            shared,
            request,
            requests,
            body_request,
            face_request,
            handler,
            seq: Cell::new(0),
        });
        unsafe { msg_send![super(this), init] }
    }

    fn on_frame(&self, sample_buffer: &CMSampleBuffer) {
        let iv = self.ivars();
        let t_capture = unsafe { sample_buffer.presentation_time_stamp().seconds() };
        let Some(pixels) = (unsafe { sample_buffer.image_buffer() }) else {
            return;
        };

        let mut hands = Vec::new();
        let mut bodies = Vec::new();
        let mut faces = Vec::new();
        let want_bodies = iv.shared.want_bodies.load(Ordering::Relaxed);
        let want_faces = iv.shared.want_faces.load(Ordering::Relaxed);
        // Hand pose on every frame; body pose and faces only while they are
        // wanted.
        let extra = (want_bodies || want_faces).then(|| {
            let mut all: Vec<&VNRequest> = vec![&iv.request];
            if want_bodies {
                all.push(&iv.body_request);
            }
            if want_faces {
                all.push(&iv.face_request);
            }
            NSArray::from_slice(&all)
        });
        let requests = extra.as_ref().unwrap_or(&iv.requests);
        let performed = unsafe {
            iv.handler
                .performRequests_onCVPixelBuffer_error(requests, &pixels)
        };
        // A frame Vision could not read has nobody in it.
        if performed.is_ok() {
            hands = read_hands(&iv.request);
            if want_bodies {
                bodies = read_bodies(&iv.body_request);
            }
            if want_faces {
                faces = read_faces(&iv.face_request);
            }
        }

        let seq = iv.seq.get() + 1;
        iv.seq.set(seq);
        *iv.shared.latest.lock().unwrap() = Some(Arc::new(Snapshot {
            seq,
            t_capture,
            hands,
            bodies,
            faces,
        }));
        iv.shared.frames_delivered.fetch_add(1, Ordering::Relaxed);

        // The camera layer is published after tracking, so it never delays the dots.
        if iv.shared.want_pixels.load(Ordering::Relaxed) {
            unsafe {
                CVPixelBufferLockBaseAddress(&pixels, CVPixelBufferLockFlags::ReadOnly);
                let base = CVPixelBufferGetBaseAddress(&pixels) as *const u8;
                let stride = CVPixelBufferGetBytesPerRow(&pixels);
                let width = CVPixelBufferGetWidth(&pixels);
                let height = CVPixelBufferGetHeight(&pixels);
                if !base.is_null() {
                    let len = stride * height;
                    let mut data = iv.shared.spare.lock().unwrap().take().unwrap_or_default();
                    data.clear();
                    data.extend_from_slice(std::slice::from_raw_parts(base, len));
                    *iv.shared.frame.lock().unwrap() = Some(CamFrame {
                        width: width as u32,
                        height: height as u32,
                        stride: stride as u32,
                        data,
                    });
                }
                CVPixelBufferUnlockBaseAddress(&pixels, CVPixelBufferLockFlags::ReadOnly);
            }
        }
    }
}

/// Every hand from a hand pose request that has just been performed.
fn read_hands(request: &VNDetectHumanHandPoseRequest) -> Vec<Hand> {
    let Some(results) = (unsafe { request.results() }) else {
        return Vec::new();
    };
    let joints: [&VNHumanHandPoseObservationJointName; 10] = unsafe {
        [
            VNHumanHandPoseObservationJointNameThumbTip,
            VNHumanHandPoseObservationJointNameIndexTip,
            VNHumanHandPoseObservationJointNameMiddleTip,
            VNHumanHandPoseObservationJointNameRingTip,
            VNHumanHandPoseObservationJointNameLittleTip,
            VNHumanHandPoseObservationJointNameWrist,
            VNHumanHandPoseObservationJointNameMiddleMCP,
            VNHumanHandPoseObservationJointNameIndexMCP,
            VNHumanHandPoseObservationJointNameRingMCP,
            VNHumanHandPoseObservationJointNameLittleMCP,
        ]
    };
    results
        .iter()
        .map(|observation| {
            let mut found: [Option<Tip>; 10] = [None; 10];
            for (slot, joint) in found.iter_mut().zip(joints) {
                let Ok(point) = (unsafe { observation.recognizedPointForJointName_error(joint) }) else {
                    continue;
                };
                if unsafe { point.confidence() } >= MIN_CONFIDENCE {
                    *slot = Some(Tip { x: unsafe { point.x() } as f32, y: unsafe { point.y() } as f32 });
                }
            }
            Hand {
                tips: [found[0], found[1], found[2], found[3], found[4]],
                wrist: found[5],
                middle_base: found[6],
                other_bases: [found[7], found[8], found[9]],
            }
        })
        .collect()
}

/// Everyone's joints from a body pose request that has just been performed.
fn read_bodies(request: &VNDetectHumanBodyPoseRequest) -> Vec<BodyJoints> {
    let Some(results) = (unsafe { request.results() }) else {
        return Vec::new();
    };
    let names: [&VNHumanBodyPoseObservationJointName; 14] = unsafe {
        [
            VNHumanBodyPoseObservationJointNameNose,
            VNHumanBodyPoseObservationJointNameNeck,
            VNHumanBodyPoseObservationJointNameLeftShoulder,
            VNHumanBodyPoseObservationJointNameRightShoulder,
            VNHumanBodyPoseObservationJointNameLeftElbow,
            VNHumanBodyPoseObservationJointNameRightElbow,
            VNHumanBodyPoseObservationJointNameLeftWrist,
            VNHumanBodyPoseObservationJointNameRightWrist,
            VNHumanBodyPoseObservationJointNameLeftHip,
            VNHumanBodyPoseObservationJointNameRightHip,
            VNHumanBodyPoseObservationJointNameLeftKnee,
            VNHumanBodyPoseObservationJointNameRightKnee,
            VNHumanBodyPoseObservationJointNameLeftAnkle,
            VNHumanBodyPoseObservationJointNameRightAnkle,
        ]
    };
    results
        .iter()
        .map(|observation| {
            let mut joints: BodyJoints = [None; 14];
            for (slot, name) in joints.iter_mut().zip(names) {
                let Ok(point) = (unsafe { observation.recognizedPointForJointName_error(name) }) else {
                    continue;
                };
                if unsafe { point.confidence() } >= MIN_BODY_CONFIDENCE {
                    *slot = Some(Tip { x: unsafe { point.x() } as f32, y: unsafe { point.y() } as f32 });
                }
            }
            joints
        })
        // Someone with almost nothing visible is not worth a game's attention.
        .filter(|joints| joints.iter().flatten().count() >= 3)
        .collect()
}

/// Everyone's face from a face landmarks request that has just been performed.
fn read_faces(request: &VNDetectFaceLandmarksRequest) -> Vec<FaceMarks> {
    let Some(results) = (unsafe { request.results() }) else {
        return Vec::new();
    };
    results
        .iter()
        .filter_map(|face| {
            // The box is in camera coordinates; the lips are in the box's own,
            // 0..1 from its bottom-left corner.
            let bounds = unsafe { face.boundingBox() };
            let (x, y) = (bounds.origin.x as f32, bounds.origin.y as f32);
            let (w, h) = (bounds.size.width as f32, bounds.size.height as f32);
            let marks = unsafe { face.landmarks() }?;
            let points = |region: Option<Retained<VNFaceLandmarkRegion2D>>| -> Vec<Tip> {
                let Some(region) = region else { return Vec::new() };
                let count = unsafe { region.pointCount() };
                let first = unsafe { region.normalizedPoints() };
                if first.is_null() || count == 0 {
                    return Vec::new();
                }
                // The points belong to the region, which is alive until this returns.
                unsafe { std::slice::from_raw_parts(first, count) }
                    .iter()
                    .map(|p| Tip { x: x + p.x as f32 * w, y: y + p.y as f32 * h })
                    .collect()
            };
            let outer_lips = points(unsafe { marks.outerLips() });
            let inner_lips = points(unsafe { marks.innerLips() });
            // A face with no mouth to be seen is of no use to a game.
            (outer_lips.len() >= 2).then_some(FaceMarks {
                center: Tip { x: x + w / 2.0, y: y + h / 2.0 },
                size: (w, h),
                outer_lips,
                inner_lips,
            })
        })
        .collect()
}

/// The camera, and the picture it was set to give.
#[derive(Clone, Debug)]
pub struct CameraInfo {
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub fps: f64,
}

/// Keeps the capture session alive. Dropping it stops the camera.
pub struct Camera {
    session: Retained<AVCaptureSession>,
    #[cfg(target_os = "ios")]
    level: Level,
    _delegate: Retained<FrameDelegate>,
    _queue: DispatchRetained<DispatchQueue>,
    pub info: CameraInfo,
}

/// Keeps the picture the right way up on a phone or tablet, which can be
/// stood on either of its long sides.
#[cfg(target_os = "ios")]
struct Level {
    device: Retained<AVCaptureDevice>,
    output: Retained<AVCaptureVideoDataOutput>,
    coordinator: Option<Retained<AVCaptureDeviceRotationCoordinator>>,
}

// SAFETY: on iOS the camera is opened on a thread of its own, because that
// waits for somebody to allow it, and is then handed to the main thread, which
// is the only one to use it from there on. AVFoundation's capture classes may
// be used from any thread, one at a time.
#[cfg(target_os = "ios")]
unsafe impl Send for Camera {}

#[cfg(target_os = "ios")]
impl Camera {
    /// Turns the picture if the device has been turned. Call it now and then,
    /// on the main thread.
    pub fn keep_level(&mut self) {
        let level = &mut self.level;
        let coordinator = level.coordinator.get_or_insert_with(|| unsafe {
            AVCaptureDeviceRotationCoordinator::initWithDevice_previewLayer(AVCaptureDeviceRotationCoordinator::alloc(), &level.device, None)
        });
        unsafe {
            let angle = coordinator.videoRotationAngleForHorizonLevelCapture();
            // The app is only ever wider than it is tall. Held upright the
            // camera would give a tall picture, which fits no screen here.
            if angle != 0.0 && angle != 180.0 {
                return;
            }
            let Some(connection) = AVMediaTypeVideo.and_then(|media| level.output.connectionWithMediaType(media)) else { return };
            if connection.videoRotationAngle() != angle && connection.isVideoRotationAngleSupported(angle) {
                connection.setVideoRotationAngle(angle);
                println!("Camera: turned to {angle:.0} degrees");
            }
        }
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        unsafe { self.session.stopRunning() };
    }
}

fn format_dims(format: &AVCaptureDeviceFormat) -> (i32, i32) {
    let dims = unsafe { CMVideoFormatDescriptionGetDimensions(&format.formatDescription()) };
    (dims.width, dims.height)
}

/// The highest frame rate a format supports, and the frame duration that gives it.
fn format_max_rate(format: &AVCaptureDeviceFormat) -> (f64, Option<CMTime>) {
    let mut best = (0.0, None);
    for range in unsafe { format.videoSupportedFrameRateRanges() }.iter() {
        let rate = unsafe { range.maxFrameRate() };
        if rate > best.0 {
            best = (rate, Some(unsafe { range.minFrameDuration() }));
        }
    }
    best
}

#[cfg(target_os = "macos")]
const DENIED: &str = "Camera access is denied for this app. Allow it in System Settings > Privacy & Security > Camera, then run again.";
#[cfg(target_os = "ios")]
const DENIED: &str = "The camera is turned off for this app. Turn it on in Settings > Apps > Motion Arcade.";

fn ensure_camera_access() -> Result<(), String> {
    let media = unsafe { AVMediaTypeVideo }.ok_or("AVMediaTypeVideo is unavailable")?;
    let status = unsafe { AVCaptureDevice::authorizationStatusForMediaType(media) };
    if status == AVAuthorizationStatus::Authorized {
        return Ok(());
    }
    if status != AVAuthorizationStatus::NotDetermined {
        return Err(DENIED.into());
    }
    let (tx, rx) = mpsc::channel();
    let block = RcBlock::new(move |granted: Bool| {
        let _ = tx.send(granted.as_bool());
    });
    unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(media, &block) };
    match rx.recv_timeout(Duration::from_secs(120)) {
        Ok(true) => Ok(()),
        Ok(false) => Err("Camera access was not allowed.".into()),
        Err(_) => Err("Nobody answered the camera access prompt within 2 minutes.".into()),
    }
}

/// Opens the built-in camera at 720p and the highest frame rate up to `target_fps`,
/// and starts delivering frames to Vision.
pub fn start(shared: Arc<Shared>, target_fps: f64, max_hands: usize) -> Result<Camera, String> {
    ensure_camera_access()?;
    let media = unsafe { AVMediaTypeVideo }.ok_or("AVMediaTypeVideo is unavailable")?;

    // The built-in camera only: no iPhone (Continuity) or external camera. A
    // phone or tablet has several, and it is the one facing the players.
    let facing = if cfg!(target_os = "ios") { AVCaptureDevicePosition::Front } else { AVCaptureDevicePosition::Unspecified };
    let device = unsafe {
        AVCaptureDevice::defaultDeviceWithDeviceType_mediaType_position(
            AVCaptureDeviceTypeBuiltInWideAngleCamera,
            Some(media),
            facing,
        )
    }
    .ok_or("No built-in camera found.")?;
    if unsafe { device.isContinuityCamera() } {
        return Err("The default camera is an iPhone, not the built-in camera.".into());
    }

    // Center Stage would crop and pan the image under the player's hands.
    unsafe {
        AVCaptureDevice::setCenterStageControlMode(AVCaptureCenterStageControlMode::App);
        AVCaptureDevice::setCenterStageEnabled(false);
    }

    // Pick the 1280x720 format with the highest frame rate (capped at the target).
    // Without a 720p format, fall back to the closest size.
    let formats = unsafe { device.formats() };
    let mut best: Option<(i64, Retained<AVCaptureDeviceFormat>, f64, Option<CMTime>)> = None;
    for format in formats.iter() {
        let (w, h) = format_dims(&format);
        let (max_rate, min_duration) = format_max_rate(&format);
        let usable_rate = max_rate.min(target_fps);
        let size_penalty = ((w - 1280).abs() + (h - 720).abs()) as i64;
        let score = -size_penalty * 1000 + (usable_rate * 10.0) as i64;
        if best.as_ref().is_none_or(|b| score > b.0) {
            best = Some((score, format.clone(), max_rate, min_duration));
        }
    }
    let (_, format, max_rate, min_duration) = best.ok_or("The camera reports no formats.")?;

    let session = unsafe { AVCaptureSession::new() };
    let input = unsafe { AVCaptureDeviceInput::deviceInputWithDevice_error(&device) }
        .map_err(|e| format!("Could not open the camera: {}", e.localizedDescription()))?;
    let output = unsafe { AVCaptureVideoDataOutput::new() };
    let delegate = FrameDelegate::new(shared, max_hands);
    // User-interactive priority: without it the queue can land on the efficiency cores.
    let attr = DispatchQueueAttr::with_qos_class(
        DispatchQueueAttr::SERIAL,
        DispatchQoS::UserInteractive,
        0,
    );
    let queue = DispatchQueue::new("motion-arcade.capture", Some(&attr));

    let fps = unsafe {
        session.beginConfiguration();
        if !session.canAddInput(&input) {
            return Err("The capture session rejected the camera input.".into());
        }
        session.addInput(&input);

        // BGRA so the same buffer feeds Vision and the camera layer.
        let key: &NSString = &*(kCVPixelBufferPixelFormatTypeKey as *const CFString).cast();
        let value = NSNumber::new_u32(kCVPixelFormatType_32BGRA);
        let value: &AnyObject = &value;
        let settings: Retained<NSDictionary<NSString, AnyObject>> =
            NSDictionary::from_slices(&[key], &[value]);
        output.setVideoSettings(Some(&settings));
        // A frame that arrives while Vision is busy is dropped, never queued.
        output.setAlwaysDiscardsLateVideoFrames(true);
        output.setSampleBufferDelegate_queue(Some(ProtocolObject::from_ref(&*delegate)), Some(&queue));
        if !session.canAddOutput(&output) {
            return Err("The capture session rejected the video output.".into());
        }
        session.addOutput(&output);
        // The app mirrors the picture itself, when it draws it.
        #[cfg(target_os = "ios")]
        if let Some(connection) = output.connectionWithMediaType(media) {
            connection.setAutomaticallyAdjustsVideoMirroring(false);
            connection.setVideoMirrored(false);
        }

        device
            .lockForConfiguration()
            .map_err(|e| format!("Could not configure the camera: {}", e.localizedDescription()))?;
        device.setActiveFormat(&format);
        let (fps, duration) = if max_rate <= target_fps {
            (max_rate, min_duration.unwrap_or(CMTime::new(1, max_rate.round() as i32)))
        } else {
            (target_fps, CMTime::new(1, target_fps.round() as i32))
        };
        device.setActiveVideoMinFrameDuration(duration);
        device.setActiveVideoMaxFrameDuration(duration);
        device.unlockForConfiguration();
        session.commitConfiguration();
        session.startRunning();
        fps
    };

    let (width, height) = format_dims(&format);
    let name = unsafe { device.localizedName() }.to_string();
    Ok(Camera {
        session,
        #[cfg(target_os = "ios")]
        level: Level { device, output, coordinator: None },
        _delegate: delegate,
        _queue: queue,
        info: CameraInfo { name, width, height, fps },
    })
}

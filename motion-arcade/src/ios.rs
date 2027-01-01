//! The few things the app asks of UIKit itself on a phone or tablet: a scene
//! for its window to be in, how much of the screen is covered, and that the
//! screen stays on while nobody touches it. The window library, winit, does
//! the rest, but does not know about scenes, without which an app built for
//! iOS 27 does not start.

use std::cell::RefCell;

use objc2::encode::{Encode, Encoding};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{ClassType, class, define_class, extern_protocol, msg_send};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

extern_protocol!(
    /// What UIKit looks for on the class that `Info.plist` names.
    unsafe trait UIWindowSceneDelegate: NSObjectProtocol {}
);

thread_local! {
    /// The scene the system gave the app to show its window in.
    static SCENE: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}

define_class!(
    // `Info.plist` names this class for the app's one scene.
    #[unsafe(super(NSObject))]
    #[name = "MotionArcadeScene"]
    struct Scene;

    unsafe impl NSObjectProtocol for Scene {}
    unsafe impl UIWindowSceneDelegate for Scene {}

    impl Scene {
        #[unsafe(method(scene:willConnectToSession:options:))]
        fn connect(&self, scene: &AnyObject, _session: &AnyObject, _options: &AnyObject) {
            // SAFETY: UIKit passes a live scene, on the main thread.
            let scene = unsafe { Retained::retain(std::ptr::from_ref(scene).cast_mut()) };
            SCENE.with(|kept| *kept.borrow_mut() = scene);
        }
    }
);

/// Call this before the event loop starts, so that UIKit finds the class.
pub fn prepare() {
    let _ = Scene::class();
}

/// The distances from each edge that something covers, in points.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Insets {
    top: f64,
    left: f64,
    bottom: f64,
    right: f64,
}

// SAFETY: this is UIKit's `UIEdgeInsets`.
unsafe impl Encode for Insets {
    const ENCODING: Encoding = Encoding::Struct("UIEdgeInsets", &[f64::ENCODING, f64::ENCODING, f64::ENCODING, f64::ENCODING]);
}

fn view(window: &Window) -> Option<&AnyObject> {
    match window.window_handle().ok()?.as_raw() {
        // SAFETY: the view lives as long as its window.
        RawWindowHandle::UiKit(handle) => Some(unsafe { handle.ui_view.cast::<AnyObject>().as_ref() }),
        _ => None,
    }
}

/// Puts the window in the app's scene, where it can be seen, and keeps the
/// screen from going dark while it is played in front of and not touched.
pub fn show(window: &Window) {
    let Some(view) = view(window) else { return };
    // SAFETY: plain UIKit calls, on the main thread, with the argument types
    // they are declared with.
    unsafe {
        let app: Retained<AnyObject> = msg_send![class!(UIApplication), sharedApplication];
        let _: () = msg_send![&app, setIdleTimerDisabled: true];
        let window: Option<Retained<AnyObject>> = msg_send![view, window];
        let Some(window) = window else { return };
        SCENE.with(|scene| {
            if let Some(scene) = &*scene.borrow() {
                let _: () = msg_send![&window, setWindowScene: &**scene];
                let _: () = msg_send![&window, makeKeyAndVisible];
            }
        });
    }
}

/// How far in from the left or the right the screen is covered, in points,
/// whichever is more: a phone's camera can be at either end.
///
/// The window is made while the phone still counts as upright, and UIKit goes
/// on giving what it measured then, with the camera at the top, after it has
/// turned the window on its side. So the top counts too, when it is as deep as
/// a phone's camera. An iPad's status bar is not, nor is anything at the top
/// of a phone lying on its side.
pub fn side_covered(window: &Window) -> f32 {
    const CAMERA_DEPTH: f64 = 40.0;
    let Some(view) = view(window) else { return 0.0 };
    // SAFETY: as above.
    let insets: Insets = unsafe { msg_send![view, safeAreaInsets] };
    let top = if insets.top > CAMERA_DEPTH { insets.top } else { 0.0 };
    insets.left.max(insets.right).max(top) as f32
}

//! How a game becomes a package the host can load.
//!
//! A game is a dynamic library. `export_game!` gives it three entry points
//! with C calling conventions, named after the game's id so that several
//! games can also be linked into one program (the scripted checks do that):
//!
//! - `arcade_fingerprint_<id>`: the SDK this game was built against.
//! - `arcade_create_<id>`: makes the game.
//! - `arcade_cover_<id>`: draws the game's picture for its library card.
//!
//! Everything after that goes through the `Game` trait: plain Rust calls
//! across the library boundary. That only works when host and game were built
//! from the same SDK source by the same compiler, which is what the
//! fingerprint says. The host checks it before calling anything else, and
//! shows "Rebuild needed" on the game's card when it differs.
//!
//! Two more things follow from sharing Rust types this way. Host and game
//! must use the same memory allocator, so a game must not set its own
//! `#[global_allocator]`. And a panic inside a game cannot be caught by the
//! host: it ends the app.

use crate::{Game, Shapes};

/// The version of this SDK. A package's `manifest.toml` names the one it was
/// written for.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// This SDK's version, compiler and source hash, ending in a NUL so it can
/// be read through a C pointer.
pub const FINGERPRINT: &str = concat!(
    "arcade-sdk ",
    env!("CARGO_PKG_VERSION"),
    " / ",
    env!("ARCADE_SDK_COMPILER"),
    " / source ",
    env!("ARCADE_SDK_SOURCE"),
    "\0"
);

/// The fingerprint without its closing NUL.
pub fn fingerprint() -> &'static str {
    FINGERPRINT.trim_end_matches('\0')
}

/// A game behind a pointer of the ordinary one-word kind, which is what can
/// cross a C entry point.
pub struct GameBox(pub Box<dyn Game>);

pub type FingerprintFn = unsafe extern "C" fn() -> *const std::ffi::c_char;
pub type CreateFn = unsafe extern "C" fn(saved: bool, seed: u64) -> *mut GameBox;
pub type CoverFn = unsafe extern "C" fn(g: *mut Shapes, cx: f32, cy: f32, unit: f32);

/// The names of a game's three entry points. `id` is the manifest's id;
/// dashes in it are underscores in the names.
pub fn symbols(id: &str) -> [String; 3] {
    let id = id.replace('-', "_");
    [format!("arcade_fingerprint_{id}"), format!("arcade_create_{id}"), format!("arcade_cover_{id}")]
}

/// Makes a crate a Motion Arcade game.
///
/// ```ignore
/// arcade_sdk::export_game!(dot_tap, DotTap, cover);
/// ```
///
/// - The first argument is the game's id from `manifest.toml`, with
///   underscores for dashes.
/// - The second is the game's type. It must implement `Game` and have
///   `fn new(saved: bool, seed: u64) -> Self`: with `saved` false it must not
///   read or write files, and `seed` is for its random numbers.
/// - The third is `fn(g: &mut Shapes, cx: f32, cy: f32, unit: f32)`, which
///   draws the picture on the game's library card: centred on (`cx`, `cy`),
///   within about 360 by 130 units, where one unit is `unit` pixels.
#[macro_export]
macro_rules! export_game {
    ($id:ident, $game:ty, $cover:path) => {
        #[doc(hidden)]
        #[unsafe(export_name = concat!("arcade_fingerprint_", stringify!($id)))]
        pub extern "C" fn __arcade_fingerprint() -> *const ::std::ffi::c_char {
            $crate::abi::FINGERPRINT.as_ptr().cast()
        }

        #[doc(hidden)]
        #[unsafe(export_name = concat!("arcade_create_", stringify!($id)))]
        pub extern "C" fn __arcade_create(saved: bool, seed: u64) -> *mut $crate::abi::GameBox {
            let game: ::std::boxed::Box<dyn $crate::Game> = ::std::boxed::Box::new(<$game>::new(saved, seed));
            ::std::boxed::Box::into_raw(::std::boxed::Box::new($crate::abi::GameBox(game)))
        }

        /// # Safety
        /// `g` must point to a live `Shapes` built against the same SDK.
        #[doc(hidden)]
        #[unsafe(export_name = concat!("arcade_cover_", stringify!($id)))]
        pub unsafe extern "C" fn __arcade_cover(g: *mut $crate::Shapes, cx: f32, cy: f32, unit: f32) {
            $cover(unsafe { &mut *g }, cx, cy, unit)
        }
    };
}

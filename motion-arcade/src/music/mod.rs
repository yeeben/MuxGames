//! Music for games: songs, their beats, and playing them.
//!
//! A game asks for things through `arcade_sdk::music`, and `jukebox` does
//! them. `fetch` gets the sound of a video, `songs` keeps it on disk,
//! `beats` finds its beat, and `player` plays it inside the app's mixer.
//! `tune` is the song that is always there.

pub mod beats;
pub mod fetch;
mod fourier;
pub mod jukebox;
pub mod player;
pub mod songs;
mod synth;
#[cfg(test)]
mod testing;
pub mod tune;

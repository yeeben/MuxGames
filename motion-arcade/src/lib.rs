//! Motion Arcade's host: the app that owns the camera, hand tracking, the GPU
//! and sound, and runs one game at a time on top.
//!
//! The games are not part of it. Each is a package, a folder ending in
//! `.mgame` that holds a dynamic library built against `arcade-sdk`, which
//! `packages` finds and loads when the app starts. This crate is also a
//! library so the scripted checks (`arcade-check`) can use the host's
//! screens, renderer and sound without a window or a camera.

pub mod app;
pub mod art;
pub mod audio;
pub mod bodies;
pub mod capture;
mod clipboard;
pub mod clock;
pub mod faces;
pub mod lettering;
pub mod library;
pub mod motion;
pub mod music;
pub mod noise;
pub mod packages;
pub mod pause;
pub mod players;
pub mod render;
pub mod tracker;

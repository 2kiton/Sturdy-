//! The rules of the app, with no macOS code.
//!
//! Keeping this separate means it can be tested without opening a window,
//! and reused if a Windows version is ever made.
//!
//! Each file added to this folder must also be listed here.

// Nothing draws the pet yet, so Rust would warn that these are unused.
// TODO: remove both `allow`s once the pet is on screen and chases apps.
#[allow(dead_code)]
pub mod lines;
#[allow(dead_code)]
pub mod pet;
pub mod settings;
pub mod timer;

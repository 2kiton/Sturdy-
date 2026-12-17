//! The rules of the app, with no macOS code.
//!
//! Keeping this separate means it can be tested without opening a window,
//! and reused if a Windows version is ever made.
//!
//! Each file added to this folder must also be listed here.

// Nothing on screen uses the timer yet, so Rust would warn that it is unused.
// TODO: remove this `allow` once the timer window is added.
#[allow(dead_code)]
pub mod timer;

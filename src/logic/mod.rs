//! The rules of the app, with no macOS code.
//!
//! Keeping this separate means it can be tested without opening a window,
//! and reused if a Windows version is ever made.
//!
//! Each file added to this folder must also be listed here.

pub mod lines;
// TODO: remove this `allow` once the pet chases apps. Until then, Rust would
// warn that the chasing code is unused.
#[allow(dead_code)]
pub mod pet;
pub mod settings;
pub mod timer;

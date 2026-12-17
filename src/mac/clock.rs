//! Reads the current time in the form `logic/timer.rs` needs.
//!
//! Rust's built-in `Instant` stops while a Mac is asleep, so a 25 minute
//! session would silently grow if the lid was closed. This clock keeps going.

use std::time::Duration;

/// Time since a fixed starting point. Never goes backwards, and isn't
/// affected by the user changing the date or time.
pub fn now() -> Duration {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `time` is a valid place for macOS to write the answer.
    let result = unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC_RAW, &mut time) };
    // This clock exists on every supported macOS version, so it can't fail.
    assert_eq!(result, 0, "macOS could not read the clock");
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

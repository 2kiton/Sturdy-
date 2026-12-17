//! The repeating update that keeps the countdown moving.
//!
//! `app.rs` creates a `Ticker` when the timer starts and drops it when the
//! timer stops, so the app does no work at all while nothing is counting.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2_foundation::{
    NSActivityOptions, NSObjectProtocol, NSProcessInfo, NSRunLoop, NSRunLoopCommonModes, NSTimer,
    ns_string,
};

/// Seconds between updates. Shorter than a second so the display never
/// visibly skips a number.
const UPDATE_INTERVAL: f64 = 0.25;

/// Calls a method over and over until it is dropped.
pub struct Ticker {
    timer: Retained<NSTimer>,
    /// Our request to macOS not to slow the app down. See `start`.
    activity: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

impl Ticker {
    /// Starts calling `action` on `target`.
    ///
    /// # Safety
    /// `target` must have the method `action`, and it must accept an `NSTimer`.
    pub unsafe fn start(target: &AnyObject, action: Sel) -> Self {
        // SAFETY: the caller promises that `target` and `action` match.
        let timer = unsafe {
            NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                UPDATE_INTERVAL,
                target,
                action,
                None,
                true,
            )
        };
        // "Common modes" keeps the countdown moving while a menu is open or
        // the window is being dragged.
        // SAFETY: the app only runs on the main thread, which owns this run
        // loop.
        unsafe {
            NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
        }

        // macOS slows down apps whose windows are hidden ("App Nap"), which
        // could make the end-of-phase sound late. This asks it not to, while
        // still letting the Mac go to sleep normally.
        let activity = NSProcessInfo::processInfo().beginActivityWithOptions_reason(
            NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
            ns_string!("Pomodoro countdown is running"),
        );

        Self { timer, activity }
    }
}

/// Runs automatically when a `Ticker` is thrown away.
impl Drop for Ticker {
    fn drop(&mut self) {
        self.timer.invalidate();
        // SAFETY: this is the activity we began in `start`, ended only once.
        unsafe { NSProcessInfo::processInfo().endActivity(&self.activity) };
    }
}

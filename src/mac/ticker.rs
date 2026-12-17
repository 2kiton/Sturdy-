//! Calls a method over and over, for things that change with time.
//!
//! Used for the countdown and for moving the pet. Dropping a `Ticker` stops
//! it, so the app does no work while nothing is changing.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2_foundation::{
    NSActivityOptions, NSObjectProtocol, NSProcessInfo, NSRunLoop, NSRunLoopCommonModes, NSString,
    NSTimer,
};

pub struct Ticker {
    timer: Retained<NSTimer>,
    /// Our request to macOS not to slow the app down. See `keep_punctual`.
    activity: Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
}

impl Ticker {
    /// Starts calling `action` on `target` every `interval` seconds.
    ///
    /// # Safety
    /// `target` must have the method `action`, and it must accept an `NSTimer`.
    pub unsafe fn start(target: &AnyObject, action: Sel, interval: f64) -> Self {
        // SAFETY: the caller promises that `target` and `action` match.
        let timer = unsafe {
            NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                interval, target, action, None, true,
            )
        };
        // "Common modes" keeps it going while a menu is open or a window is
        // being dragged.
        // SAFETY: the app only runs on the main thread, which owns this run
        // loop.
        unsafe {
            NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
        }
        Self {
            timer,
            activity: None,
        }
    }

    /// Asks macOS to keep this on time.
    ///
    /// macOS slows down apps whose windows are hidden ("App Nap"), which
    /// could make the end-of-phase sound late. The Mac can still go to sleep
    /// normally. `reason` is shown in macOS's own diagnostic tools.
    pub fn keep_punctual(mut self, reason: &str) -> Self {
        let activity = NSProcessInfo::processInfo().beginActivityWithOptions_reason(
            NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
            &NSString::from_str(reason),
        );
        self.activity = Some(activity);
        self
    }
}

/// Runs automatically when a `Ticker` is thrown away.
impl Drop for Ticker {
    fn drop(&mut self) {
        self.timer.invalidate();
        if let Some(activity) = &self.activity {
            // SAFETY: we began this activity ourselves and end it only once.
            unsafe { NSProcessInfo::processInfo().endActivity(activity) };
        }
    }
}

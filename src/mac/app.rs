//! Starts the macOS app and connects the timer logic to the window.
//!
//! How a click travels through the app:
//!   button in `timer_window.rs` -> `AppDelegate` here -> `logic/timer.rs`
//!   -> `refresh`, which updates the window to match.

use std::cell::{OnceCell, RefCell};
use std::time::Duration;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate};
use objc2_foundation::{
    NSNotification, NSObject, NSObjectProtocol, NSRunLoop, NSRunLoopCommonModes, NSTimer,
};

use crate::logic::timer::{PomodoroTimer, TimerConfig};
use crate::mac::timer_window::TimerWindow;
use crate::mac::{clock, main_menu};

/// Seconds between screen updates while counting down. Shorter than a second
/// so the display never visibly skips a number.
const UPDATE_INTERVAL: f64 = 0.25;

/// Everything the app needs to remember while it runs.
///
/// macOS only gives us shared access to this, so values that change are
/// wrapped in a `RefCell`, which allows changing them safely.
pub struct AppState {
    timer: RefCell<PomodoroTimer>,
    /// Empty until macOS says the app has finished launching.
    window: OnceCell<TimerWindow>,
    /// The repeating update. Only exists while the timer is running, so the
    /// app does no work at all when it is stopped.
    updates: RefCell<Option<Retained<NSTimer>>>,
}

define_class!(
    /// The object macOS notifies about app events and button clicks.
    // SAFETY: NSObject has no special rules for subclasses, and this type
    // has no custom clean-up code.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = AppState]
    struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    // Events sent by macOS.
    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _notification: &NSNotification) {
            self.open_window();
        }

        /// Clicking the Dock icon brings the window back after it was closed.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn should_handle_reopen(&self, _app: &NSApplication, _has_windows: bool) -> bool {
            if let Some(window) = self.ivars().window.get() {
                window.show();
            }
            false // We handled it, so macOS doesn't need to do anything.
        }
    }

    // Our own events: button clicks and the repeating update.
    impl AppDelegate {
        #[unsafe(method(startOrPause:))]
        fn start_or_pause(&self, _sender: Option<&AnyObject>) {
            let now = clock::now();
            {
                let mut timer = self.ivars().timer.borrow_mut();
                // If time ran out since the last screen update, the button
                // still said "Pause", so pause instead of starting the next
                // phase. (If the screen updates while the mouse is held down,
                // the click acts on the new phase. That is rare and harmless.)
                let just_ended = timer.tick(now).is_some();
                if just_ended || timer.is_running() {
                    timer.pause(now);
                } else {
                    timer.start(now);
                }
            }
            self.refresh(now);
        }

        #[unsafe(method(skipPhase:))]
        fn skip_phase(&self, _sender: Option<&AnyObject>) {
            let now = clock::now();
            self.ivars().timer.borrow_mut().skip(now);
            self.refresh(now);
        }

        #[unsafe(method(resetPhase:))]
        fn reset_phase(&self, _sender: Option<&AnyObject>) {
            let now = clock::now();
            {
                let mut timer = self.ivars().timer.borrow_mut();
                // Count a session that ran out just before the click.
                timer.tick(now);
                timer.reset();
            }
            self.refresh(now);
        }

        /// Runs every `UPDATE_INTERVAL` while the timer is running.
        #[unsafe(method(update:))]
        fn update(&self, _timer: &NSTimer) {
            let now = clock::now();
            self.ivars().timer.borrow_mut().tick(now);
            self.refresh(now);
        }
    }
);

impl AppDelegate {
    fn new(config: TimerConfig, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(AppState {
            timer: RefCell::new(PomodoroTimer::new(config)),
            window: OnceCell::new(),
            updates: RefCell::new(None),
        });
        // SAFETY: calls NSObject's normal `init`.
        unsafe { msg_send![super(this), init] }
    }

    /// Creates the timer window and shows it.
    fn open_window(&self) {
        let window = self
            .ivars()
            .window
            .get_or_init(|| TimerWindow::new(self, self.mtm()));
        self.refresh(clock::now());
        window.show();
        NSApplication::sharedApplication(self.mtm()).activate();
    }

    /// Makes the window match the timer. Call after anything changes.
    fn refresh(&self, now: Duration) {
        let timer = self.ivars().timer.borrow();
        if let Some(window) = self.ivars().window.get() {
            window.update(&timer, now);
        }
        self.set_updating(timer.is_running());
    }

    /// Turns the repeating update on or off. Does nothing if already correct.
    fn set_updating(&self, on: bool) {
        let mut updates = self.ivars().updates.borrow_mut();
        if on && updates.is_none() {
            // SAFETY: `update:` is defined above and accepts an NSTimer.
            let repeating = unsafe {
                NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                    UPDATE_INTERVAL,
                    self,
                    sel!(update:),
                    None,
                    true,
                )
            };
            // "Common modes" keeps the countdown moving while a menu is open
            // or the window is being dragged.
            // SAFETY: we are on the main thread, which owns this run loop.
            unsafe {
                NSRunLoop::currentRunLoop().addTimer_forMode(&repeating, NSRunLoopCommonModes);
            }
            *updates = Some(repeating);
        } else if !on && let Some(repeating) = updates.take() {
            repeating.invalidate();
        }
    }
}

/// Starts the app and keeps it running.
///
/// Quitting ends the whole program from inside `app.run()`, so code placed
/// after that line never runs. Anything that must happen on quit belongs in
/// the delegate, in a method for `applicationWillTerminate:`.
pub fn run() {
    let mtm = MainThreadMarker::new().expect("the app must start on the main thread");
    let app = NSApplication::sharedApplication(mtm);

    // "Regular" means a normal app with a Dock icon and menus.
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    main_menu::install(&app, mtm);

    // macOS doesn't keep the delegate alive for us. This variable does, as
    // `app.run()` below doesn't return while the app is open.
    let delegate = AppDelegate::new(starting_config(), mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));

    app.run();
}

/// The timer lengths to start with.
///
/// For testing, `STURDY_FAST=1 cargo run` makes every phase 10 seconds long.
/// This only works in development builds, never in the released app.
fn starting_config() -> TimerConfig {
    if cfg!(debug_assertions) && std::env::var_os("STURDY_FAST").is_some() {
        let ten_seconds = Duration::from_secs(10);
        return TimerConfig {
            focus: ten_seconds,
            short_break: ten_seconds,
            long_break: ten_seconds,
            ..TimerConfig::default()
        };
    }
    TimerConfig::default()
}

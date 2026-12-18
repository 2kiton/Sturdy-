//! Everything to do with other apps: which one is in front, where its window
//! is, and closing it.
//!
//! `app.rs` decides whether the app in front deserves to be chased, and
//! `pet_controller.rs` runs the chase and calls `quit` when the pet gets there.
//!
//! None of this needs the user to grant a permission:
//! - macOS tells every app when another one comes to the front.
//! - Window positions are open to every app. (Window titles are not, and
//!   aren't used.)
//! - An app may ask another app of the same user to quit, or force it to.

use std::ptr;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSRunningApplication, NSScreen, NSWorkspace, NSWorkspaceDidActivateApplicationNotification,
};
use objc2_core_graphics::{CGWindowListCopyWindowInfo, CGWindowListOption};
use objc2_foundation::{
    NSArray, NSDictionary, NSNumber, NSObject, NSObjectNSDelayedPerforming, NSRunLoopCommonModes,
    NSString,
};

use crate::logic::pet::Point;

/// How long an app gets to quit politely before it is forced to, in seconds.
/// Apps that ask "Save changes?" are forced after this too, which is why
/// the README warns that unsaved work can be lost.
const FORCE_QUIT_DELAY: f64 = 1.5;

/// Where the close button is, measured from the window's top-left corner.
/// This is where macOS puts it on standard windows; most apps with their own
/// title bar, like Discord, put theirs about here too.
const CLOSE_BUTTON_OFFSET: (f64, f64) = (20.0, 14.0);

/// Windows smaller than this are skipped, as they are usually menus,
/// tooltips or invisible helpers rather than the app's real window.
const SMALLEST_WINDOW: (f64, f64) = (100.0, 50.0);

/// An app that is running, with the ID the settings list it by.
pub struct OtherApp {
    app: Retained<NSRunningApplication>,
    /// Such as "com.hnc.Discord".
    pub bundle_id: String,
}

impl OtherApp {
    /// The app's process number, which stays the same while it runs.
    pub fn pid(&self) -> libc::pid_t {
        self.app.processIdentifier()
    }
}

/// Calls `action` on `target` whenever a different app comes to the front,
/// including this one.
///
/// # Safety
///
/// `action` must be a method of `target` that takes one NSNotification, and
/// `target` must live as long as the app. (macOS doesn't keep it alive, but
/// does stop calling it once it is gone.)
pub unsafe fn on_front_app_changed(target: &AnyObject, action: Sel) {
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: the caller promises `action` fits; the name is the right type.
    unsafe {
        center.addObserver_selector_name_object(
            target,
            action,
            Some(NSWorkspaceDidActivateApplicationNotification),
            None,
        );
    }
}

/// The app the user is using now, unless it is this one or has no ID.
pub fn front_app() -> Option<OtherApp> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    if app.processIdentifier() == NSRunningApplication::currentApplication().processIdentifier() {
        return None;
    }
    let bundle_id = app.bundleIdentifier()?.to_string();
    Some(OtherApp { app, bundle_id })
}

/// Where the close button of the app's front window is, in the same
/// coordinates as the pet. `None` if it has no window on screen, such as
/// Discord after its window is closed.
pub fn close_button(app: &OtherApp, mtm: MainThreadMarker) -> Option<Point> {
    let options =
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let windows = CGWindowListCopyWindowInfo(options, 0)?;
    // SAFETY: Core Graphics' list type and Foundation's NSArray are the same
    // object underneath ("toll-free bridged"), and Apple documents each item
    // of this list as a dictionary with text keys.
    let windows: &NSArray<NSDictionary<NSString, AnyObject>> =
        unsafe { &*ptr::from_ref(&*windows).cast() };

    // Core Graphics measures from the top of the main display, going down.
    // The pet's coordinates go up from its bottom, so the numbers are flipped.
    let main_height = NSScreen::screens(mtm).firstObject()?.frame().size.height;

    // The list goes from the front window to the back one, so the first
    // match is the one the user is looking at.
    windows.iter().find_map(|window| {
        let number = |key: &str| {
            let value = window.objectForKey(&NSString::from_str(key))?;
            Some(value.downcast::<NSNumber>().ok()?.as_f64())
        };
        // Layer 0 holds normal windows; menus and overlays are above it.
        let is_its_window = number("kCGWindowOwnerPID")? == f64::from(app.pid())
            && number("kCGWindowLayer")? == 0.0
            && number("kCGWindowAlpha").unwrap_or(1.0) > 0.0;
        if !is_its_window {
            return None;
        }

        let bounds = window.objectForKey(&NSString::from_str("kCGWindowBounds"))?;
        let bounds = bounds.downcast::<NSDictionary>().ok()?;
        let side = |key: &str| {
            let value = bounds.objectForKey(&*NSString::from_str(key))?;
            Some(value.downcast::<NSNumber>().ok()?.as_f64())
        };
        let (x, top, width, height) = (side("X")?, side("Y")?, side("Width")?, side("Height")?);
        if width < SMALLEST_WINDOW.0 || height < SMALLEST_WINDOW.1 {
            return None;
        }
        Some(Point {
            x: x + CLOSE_BUTTON_OFFSET.0,
            y: main_height - (top + CLOSE_BUTTON_OFFSET.1),
        })
    })
}

/// Asks the app to quit, the same way choosing Quit in its menu does. If it
/// is still running after `FORCE_QUIT_DELAY`, it is force-quit.
pub fn quit(app: &OtherApp, mtm: MainThreadMarker) {
    app.app.terminate();

    // A small object whose only job is to run `forceQuit:` later. macOS keeps
    // it and the app alive until then.
    // SAFETY: calls NSObject's normal `init`.
    let force_quitter: Retained<ForceQuitter> =
        unsafe { msg_send![ForceQuitter::alloc(mtm), init] };
    // "Common modes" means it also runs while a menu is open.
    // SAFETY: reading a constant that macOS sets up before the app starts.
    let modes = NSArray::from_slice(&[unsafe { NSRunLoopCommonModes }]);
    // SAFETY: `forceQuit:` is defined below and takes an NSRunningApplication.
    unsafe {
        force_quitter.performSelector_withObject_afterDelay_inModes(
            sel!(forceQuit:),
            Some(&app.app),
            FORCE_QUIT_DELAY,
            &modes,
        );
    }
}

define_class!(
    /// Force-quits an app later, if it is still running. See `quit`.
    // SAFETY: NSObject has no special rules for subclasses, and this type
    // has no custom clean-up code.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    struct ForceQuitter;

    impl ForceQuitter {
        #[unsafe(method(forceQuit:))]
        fn force_quit(&self, app: &NSRunningApplication) {
            if !app.isTerminated() {
                app.forceTerminate();
            }
        }
    }
);

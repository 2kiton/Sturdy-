//! The small timer window: phase name, countdown, progress and buttons.
//!
//! This file only builds the window and updates its text. Button clicks are
//! sent to `app.rs`, which owns the timer and decides what happens.

use std::time::Duration;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{
    NSBackingStoreType, NSButton, NSColor, NSFont, NSFontWeightLight, NSFontWeightSemibold,
    NSLayoutAttribute, NSStackView, NSTextField, NSUserInterfaceLayoutOrientation, NSView,
    NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSArray, NSEdgeInsets, NSPoint, NSRect, NSSize, NSString, ns_string};

use crate::logic::timer::{Phase, PomodoroTimer, format_countdown};

// Sizes are in points, macOS's unit of length (1 point = 2 pixels on Retina).
const WINDOW_WIDTH: f64 = 280.0;
const PADDING: f64 = 20.0;
const PHASE_FONT_SIZE: f64 = 15.0;
const COUNTDOWN_FONT_SIZE: f64 = 56.0;
const PROGRESS_FONT_SIZE: f64 = 12.0;
/// Wide enough for "Resume", so the buttons don't shift when the text changes.
const START_BUTTON_WIDTH: f64 = 88.0;

/// The window, plus the parts of it whose contents change.
pub struct TimerWindow {
    window: Retained<NSWindow>,
    phase_label: Retained<NSTextField>,
    countdown_label: Retained<NSTextField>,
    progress_label: Retained<NSTextField>,
    start_button: Retained<NSButton>,
}

impl TimerWindow {
    /// Builds the window without showing it.
    ///
    /// `target` is the object that receives button clicks. It must have the
    /// methods `startOrPause:`, `skipPhase:` and `resetPhase:`.
    pub fn new(target: &AnyObject, mtm: MainThreadMarker) -> Self {
        // SAFETY: these are constants provided by macOS.
        let (light, semibold) = unsafe { (NSFontWeightLight, NSFontWeightSemibold) };

        // --- Text ---
        let phase_label = label(mtm);
        phase_label.setFont(Some(&NSFont::systemFontOfSize_weight(
            PHASE_FONT_SIZE,
            semibold,
        )));

        // In this font all digits are equally wide, so the countdown
        // doesn't wobble as it changes.
        let countdown_label = label(mtm);
        countdown_label.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(
            COUNTDOWN_FONT_SIZE,
            light,
        )));

        let progress_label = label(mtm);
        progress_label.setFont(Some(&NSFont::systemFontOfSize(PROGRESS_FONT_SIZE)));
        progress_label.setTextColor(Some(&NSColor::secondaryLabelColor()));

        // --- Buttons ---
        let reset_button = button("Reset", sel!(resetPhase:), target, mtm);
        let start_button = button("Start", sel!(startOrPause:), target, mtm);
        let skip_button = button("Skip", sel!(skipPhase:), target, mtm);

        // "\r" is the Return key. This also highlights it as the main button.
        start_button.setKeyEquivalent(ns_string!("\r"));
        start_button
            .widthAnchor()
            .constraintGreaterThanOrEqualToConstant(START_BUTTON_WIDTH)
            .setActive(true);

        // --- Layout: a row of buttons inside a column ---
        let buttons = NSStackView::stackViewWithViews(
            &NSArray::from_slice(&[
                as_view(&reset_button),
                as_view(&start_button),
                as_view(&skip_button),
            ]),
            mtm,
        );

        let column = NSStackView::stackViewWithViews(
            &NSArray::from_slice(&[
                as_view(&phase_label),
                as_view(&countdown_label),
                as_view(&progress_label),
                &buttons,
            ]),
            mtm,
        );
        column.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        column.setAlignment(NSLayoutAttribute::CenterX);
        column.setSpacing(4.0);
        column.setCustomSpacing_afterView(16.0, &progress_label);
        column.setEdgeInsets(NSEdgeInsets {
            top: PADDING,
            left: PADDING,
            bottom: PADDING,
            right: PADDING,
        });
        column
            .widthAnchor()
            .constraintEqualToConstant(WINDOW_WIDTH)
            .setActive(true);

        let window = empty_window(mtm);
        window.setContentView(Some(&column));
        window.setContentSize(column.fittingSize());

        // Start in the middle of the screen, or where the window was last
        // time. macOS saves and restores the position under this name. With
        // several displays, it may use the matching spot on the active one.
        window.center();
        window.setFrameAutosaveName(ns_string!("TimerWindow"));

        Self {
            window,
            phase_label,
            countdown_label,
            progress_label,
            start_button,
        }
    }

    /// Shows the window in front of others, reopening it if it was closed.
    pub fn show(&self) {
        self.window.makeKeyAndOrderFront(None);
    }

    /// Updates all the text to match the timer.
    pub fn update(&self, timer: &PomodoroTimer, now: Duration) {
        let (phase_name, phase_color) = match timer.phase() {
            Phase::Focus => ("Focus", NSColor::systemRedColor()),
            Phase::ShortBreak => ("Short break", NSColor::systemBlueColor()),
            Phase::LongBreak => ("Long break", NSColor::systemPurpleColor()),
        };
        set_text(&self.phase_label, phase_name);
        self.phase_label.setTextColor(Some(&phase_color));

        set_text(
            &self.countdown_label,
            &format_countdown(timer.remaining(now)),
        );

        let (done, goal) = timer.progress();
        set_text(
            &self.progress_label,
            &format!("{done} of {goal} focus sessions done"),
        );

        let start_title = if timer.is_running() {
            "Pause"
        } else if timer.is_paused() {
            "Resume"
        } else {
            "Start"
        };
        self.start_button.setTitle(&NSString::from_str(start_title));
    }
}

// ----- Small helpers -----

/// Creates a window with a title bar but nothing in it.
fn empty_window(mtm: MainThreadMarker) -> Retained<NSWindow> {
    // Leaving out `Resizable` keeps the window at its fixed size.
    let style =
        NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable;
    // The size is a placeholder; it is set once the contents are known.
    let frame = NSRect::new(NSPoint::ZERO, NSSize::new(WINDOW_WIDTH, 200.0));

    // SAFETY: a normal window with valid settings.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            frame,
            style,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    // By default macOS destroys a window when it is closed. We keep it, so it
    // can be reopened. SAFETY: `TimerWindow` owns it and frees it normally.
    unsafe { window.setReleasedWhenClosed(false) };
    window.setTitle(ns_string!("Sturdy+"));
    window
}

/// Creates an empty piece of text that can't be edited.
fn label(mtm: MainThreadMarker) -> Retained<NSTextField> {
    NSTextField::labelWithString(ns_string!(""), mtm)
}

/// Creates a button that calls `action` on `target` when clicked.
fn button(
    title: &str,
    action: Sel,
    target: &AnyObject,
    mtm: MainThreadMarker,
) -> Retained<NSButton> {
    // SAFETY: `target` has every action used in this file; see `new`.
    unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(title),
            Some(target),
            Some(action),
            mtm,
        )
    }
}

/// Labels and buttons are both kinds of view. A list needs all its items to
/// be the same type, so this treats each one as a plain view.
fn as_view<T: AsRef<NSView>>(item: &T) -> &NSView {
    item.as_ref()
}

/// Changes a label's text.
fn set_text(label: &NSTextField, text: &str) {
    label.setStringValue(&NSString::from_str(text));
}

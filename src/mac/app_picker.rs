//! Finds apps the user can add to the hostile list: from the apps running
//! now, or by choosing one in the Applications folder.
//!
//! Used by the "Add App…" button in `settings_window.rs`. Whether an app is
//! allowed on the list is decided in `logic/settings.rs`; this file only
//! makes sure Sturdy+ can't be added to its own list.

use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSAlert, NSAlertStyle, NSApplicationActivationPolicy, NSModalResponseOK, NSOpenPanel,
    NSRunningApplication, NSWorkspace,
};
use objc2_foundation::{NSArray, NSBundle, NSString, NSURL, ns_string};

/// An app that could be added to the list.
pub struct Candidate {
    /// What the user sees, such as "Discord".
    pub name: String,
    /// What the settings store, such as "com.hnc.Discord".
    pub bundle_id: String,
}

/// The apps running now that have a Dock icon, sorted by name. Background
/// helpers are left out, as are Sturdy+ and anything `skip` returns true for.
pub fn running_apps(skip: impl Fn(&str) -> bool) -> Vec<Candidate> {
    let this_app = NSRunningApplication::currentApplication().processIdentifier();
    let mut apps: Vec<Candidate> = NSWorkspace::sharedWorkspace()
        .runningApplications()
        .iter()
        .filter(|app| {
            // "Regular" apps are the ones in the Dock.
            app.activationPolicy() == NSApplicationActivationPolicy::Regular
                && app.processIdentifier() != this_app
        })
        .filter_map(|app| {
            let bundle_id = app.bundleIdentifier()?.to_string();
            let name = app
                .localizedName()
                .map_or_else(|| bundle_id.clone(), |n| n.to_string());
            Some(Candidate { name, bundle_id })
        })
        .filter(|app| !skip(&app.bundle_id))
        .collect();
    apps.sort_by_key(|app| app.name.to_lowercase());
    // The same app can run twice; list it once.
    apps.dedup_by(|a, b| a.bundle_id.eq_ignore_ascii_case(&b.bundle_id));
    apps
}

/// Asks the user to pick an app in the Applications folder. Returns `None`
/// if they cancel, or tells them why the file can't be used.
pub fn choose_app_file(mtm: MainThreadMarker) -> Option<Candidate> {
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setMessage(Some(ns_string!("Choose an app for the pet to chase")));
    panel.setPrompt(Some(ns_string!("Add")));
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(false);
    panel.setAllowsMultipleSelection(false);
    panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(ns_string!("/Applications"))));
    // Only let apps be picked. The newer way to say this needs an extra
    // library, and this one still works on every macOS version we support.
    #[allow(deprecated)]
    panel.setAllowedFileTypes(Some(&NSArray::from_slice(&[ns_string!("app")])));

    if panel.runModal() != NSModalResponseOK {
        return None; // Cancelled.
    }
    let url = panel.URL()?;

    // Every proper app has an ID inside it. Read it the same way macOS does.
    let bundle_id = NSBundle::bundleWithURL(&url).and_then(|bundle| bundle.bundleIdentifier());
    let Some(bundle_id) = bundle_id.map(|id| id.to_string()) else {
        show_problem(
            "That app can't be added",
            "It has no app ID, so the pet couldn't recognise it.",
            mtm,
        );
        return None;
    };
    if is_this_app(&bundle_id) {
        show_problem("The pet won't chase Sturdy+", "That's its home.", mtm);
        return None;
    }

    // "Discord.app" is shown as "Discord".
    let name = url
        .lastPathComponent()
        .map(|file| file.to_string())
        .unwrap_or_default();
    let name = name.strip_suffix(".app").unwrap_or(&name).to_owned();
    Some(Candidate { name, bundle_id })
}

/// Shows a small message box and waits for the user to close it.
pub fn show_problem(message: &str, detail: &str, mtm: MainThreadMarker) {
    let alert = NSAlert::new(mtm);
    alert.setAlertStyle(NSAlertStyle::Warning);
    alert.setMessageText(&NSString::from_str(message));
    alert.setInformativeText(&NSString::from_str(detail));
    alert.runModal();
}

/// Whether `bundle_id` is Sturdy+ itself. When run with `cargo run` it has
/// no ID, so it can't be picked from a file anyway.
fn is_this_app(bundle_id: &str) -> bool {
    NSBundle::mainBundle()
        .bundleIdentifier()
        .is_some_and(|own| own.to_string().eq_ignore_ascii_case(bundle_id))
}

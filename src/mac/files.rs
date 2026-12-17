//! Where the app keeps its files on a Mac.

use std::path::PathBuf;

/// The settings file:
/// `~/Library/Application Support/Sturdy+/settings.json`
///
/// Application Support is where macOS expects apps to keep their data.
/// Returns `None` in the unlikely case that the user has no home folder.
pub fn settings_path() -> Option<PathBuf> {
    let home = std::env::home_dir()?;
    Some(home.join("Library/Application Support/Sturdy+/settings.json"))
}

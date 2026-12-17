//! The user's settings: their defaults, and loading and saving them.
//!
//! They are stored as a small JSON file that can be read and edited by hand.
//! This file doesn't decide where that is; `mac/files.rs` does.
//!
//! To add a setting, add a field to `Settings` and its default below. Files
//! saved by older versions keep working, as missing settings use the default.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::logic::timer::TimerConfig;

/// The longest a phase can be: 24 hours. `timer.rs` has the same limit as a
/// safety net, so change both together.
const MAX_MINUTES: u32 = 24 * 60;

/// Everything the user can change.
// `derive` writes the JSON conversion for us. `serde(default)` fills in any
// setting missing from the file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub focus_minutes: u32,
    pub short_break_minutes: u32,
    pub long_break_minutes: u32,
    /// How many focus sessions to finish before a long break.
    pub sessions_before_long_break: u32,
    /// Whether the next phase starts by itself or waits for Start.
    pub auto_start: bool,
    /// Whether to play a sound when a phase ends.
    pub sound: bool,
    /// Whether the pet comes out when the app starts.
    pub show_pet: bool,
}

impl Default for Settings {
    /// The classic pomodoro lengths, with the sound and pet on.
    fn default() -> Self {
        Self {
            focus_minutes: 25,
            short_break_minutes: 5,
            long_break_minutes: 15,
            sessions_before_long_break: 4,
            auto_start: false,
            sound: true,
            show_pet: true,
        }
    }
}

impl Settings {
    /// The settings the timer needs, in the form it needs them.
    ///
    /// Someone may have typed 0 or a huge number into the file, so each
    /// value is moved to the nearest sensible one.
    pub fn timer_config(&self) -> TimerConfig {
        let minutes = |m: u32| Duration::from_secs(u64::from(m.clamp(1, MAX_MINUTES)) * 60);
        TimerConfig {
            focus: minutes(self.focus_minutes),
            short_break: minutes(self.short_break_minutes),
            long_break: minutes(self.long_break_minutes),
            sessions_before_long_break: self.sessions_before_long_break.max(1),
            auto_start: self.auto_start,
        }
    }

    /// Loads the settings, creating the file if there isn't one yet.
    ///
    /// Always returns something usable. If the file can't be read, for
    /// example because of a typo, the defaults are used for now and the file
    /// is left alone so the mistake can be fixed.
    pub fn load_or_create(path: &Path) -> Self {
        match Self::load(path) {
            Ok(settings) => settings,
            Err(error) => {
                let defaults = Self::default();
                if error.kind() != ErrorKind::NotFound {
                    eprintln!("Using default settings. Problem with {path:?}: {error}");
                } else if let Err(error) = defaults.save(path) {
                    eprintln!("Could not create {path:?}: {error}");
                }
                defaults
            }
        }
    }

    fn load(path: &Path) -> io::Result<Self> {
        let text = fs::read_to_string(path)?;
        // `?` turns a JSON mistake into the same error type as a file problem.
        Ok(serde_json::from_str(&text)?)
    }

    /// Writes the settings to the file, creating its folder if needed.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let mut text = serde_json::to_string_pretty(self)?;
        text.push('\n');

        // Write a temporary file first, then swap it in. If the app crashed
        // or the disk filled up half-way, the old settings would be intact.
        let temporary = path.with_extension("json.tmp");
        let mut file = File::create(&temporary)?;
        file.write_all(text.as_bytes())?;
        // Wait until the data is really on the disk, not just queued, so that
        // losing power can't leave an empty file after the swap.
        file.sync_all()?;
        fs::rename(&temporary, path)
    }
}

// Tests: run with `cargo test`. Not included in the finished app.
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A temporary folder that deletes itself when the test ends, so tests
    /// never touch your real settings.
    struct TestFolder(PathBuf);

    impl TestFolder {
        /// `name` must be different in each test, as tests run side by side.
        fn new(name: &str) -> Self {
            let unique = format!("sturdy-test-{}-{name}", std::process::id());
            let folder = std::env::temp_dir().join(unique);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn settings_file(&self) -> PathBuf {
            self.0.join("settings.json")
        }
    }

    impl Drop for TestFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn minutes(minutes: u64) -> Duration {
        Duration::from_secs(minutes * 60)
    }

    #[test]
    fn default_settings_are_the_classic_pomodoro() {
        let settings = Settings::default();
        assert!(settings.sound);
        assert!(settings.show_pet);
        assert_eq!(
            settings.timer_config(),
            TimerConfig {
                focus: minutes(25),
                short_break: minutes(5),
                long_break: minutes(15),
                sessions_before_long_break: 4,
                auto_start: false,
            }
        );
    }

    #[test]
    fn first_launch_creates_the_file_and_its_folder() {
        let folder = TestFolder::new("first-launch");
        let path = folder.0.join("new folder").join("settings.json");
        assert_eq!(Settings::load_or_create(&path), Settings::default());
        assert_eq!(Settings::load(&path).unwrap(), Settings::default());
    }

    #[test]
    fn saved_settings_are_the_same_when_loaded() {
        let folder = TestFolder::new("save-and-load");
        let path = folder.settings_file();
        // Every value differs from its default, so none can be missed.
        let settings = Settings {
            focus_minutes: 50,
            short_break_minutes: 10,
            long_break_minutes: 30,
            sessions_before_long_break: 2,
            auto_start: true,
            sound: false,
            show_pet: false,
        };
        // Saving twice checks that an existing file can be replaced.
        Settings::default().save(&path).unwrap();
        settings.save(&path).unwrap();
        let loaded = Settings::load_or_create(&path);
        assert_eq!(loaded, settings);
        // The timer must receive every one of them too.
        assert_eq!(
            loaded.timer_config(),
            TimerConfig {
                focus: minutes(50),
                short_break: minutes(10),
                long_break: minutes(30),
                sessions_before_long_break: 2,
                auto_start: true,
            }
        );

        // No temporary file is left behind.
        assert_eq!(fs::read_dir(&folder.0).unwrap().count(), 1);
    }

    #[test]
    fn missing_settings_use_defaults_and_unknown_ones_are_ignored() {
        let folder = TestFolder::new("other-versions");
        let path = folder.settings_file();
        fs::write(&path, r#"{ "focus_minutes": 40, "from_the_future": 1 }"#).unwrap();
        assert_eq!(
            Settings::load_or_create(&path),
            Settings {
                focus_minutes: 40,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn a_damaged_file_gives_defaults_and_is_not_overwritten() {
        let folder = TestFolder::new("damaged");
        let path = folder.settings_file();
        // Not JSON, empty, a negative number, and text instead of a number.
        for damaged in [
            "{ focus_minutes: 40",
            "",
            r#"{ "focus_minutes": -5 }"#,
            r#"{ "focus_minutes": "forty" }"#,
        ] {
            fs::write(&path, damaged).unwrap();
            assert_eq!(Settings::load_or_create(&path), Settings::default());
            assert_eq!(fs::read_to_string(&path).unwrap(), damaged);
        }
    }

    #[test]
    fn unreasonable_numbers_are_moved_into_range() {
        let settings = Settings {
            focus_minutes: 0,
            short_break_minutes: u32::MAX,
            sessions_before_long_break: 0,
            ..Settings::default()
        };
        let config = settings.timer_config();
        assert_eq!(config.focus, minutes(1));
        assert_eq!(config.short_break, minutes(24 * 60));
        assert_eq!(config.sessions_before_long_break, 1);
    }
}

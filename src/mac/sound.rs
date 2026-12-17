//! Plays a sound when a phase ends.

use objc2_app_kit::NSSound;
use objc2_foundation::NSString;

use crate::logic::timer::{Phase, PhaseEnded};

/// Plays a different sound for "time for a break" and "back to work", so you
/// can tell them apart without looking.
///
/// Both sounds come with macOS, so the app doesn't need its own audio files.
pub fn play_phase_end(ended: PhaseEnded) {
    let name = match ended.finished {
        Phase::Focus => "Glass",
        Phase::ShortBreak | Phase::LongBreak => "Ping",
    };
    // If macOS ever removed the sound, staying silent is better than crashing.
    if let Some(sound) = NSSound::soundNamed(&NSString::from_str(name)) {
        // A sound that is already playing ignores `play`, so rewind it first.
        sound.stop();
        sound.play();
    }
}

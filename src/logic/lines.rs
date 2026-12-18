//! Everything the pet says.
//!
//! To add a line, add it to one of the lists below. Keep lines short so the
//! speech bubble stays small, and don't mention what animal the pet is, as
//! users can choose their own picture.

use fastrand::Rng;

use crate::logic::timer::{Phase, PhaseEnded};

/// Said just before charging at a distracting app.
pub const CHASE: &str = "LOCK IN";

/// Said after closing a distracting app.
pub const CAUGHT: &str = "Not on my watch.";

/// Said when held for a moment.
pub const HELD: &str = "Let me down!";

/// What the user is doing, which decides what the pet says when idle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    /// It is time to focus, but the timer isn't running.
    Waiting,
    /// A focus session is running.
    Working,
    /// It is time for a break.
    Resting,
}

const WAITING: &[&str] = &[
    "That timer won't start itself.",
    "So... are we working or what?",
    "I've seen glaciers start faster.",
    "Any day now.",
    "I cleared my whole schedule for this.",
];

pub(super) const WORKING: &[&str] = &[
    "I'm watching you.",
    "That better be work.",
    "Less staring at me, more typing.",
    "Your deadline says hi.",
    "You blinked. That was your break.",
    "Don't even think about Discord.",
];

const RESTING: &[&str] = &[
    "Stand up. Your spine called.",
    "Go and drink some water.",
    "Look at something far away. Not me.",
    "Enjoy it while it lasts.",
    "I'm counting the seconds.",
];

/// Picks a random idle line to suit the mood. Never repeats `previous`, the
/// last line said, so the pet doesn't sound stuck.
pub fn idle(mood: Mood, previous: Option<&str>, rng: &mut Rng) -> &'static str {
    let lines = match mood {
        Mood::Waiting => WAITING,
        Mood::Working => WORKING,
        Mood::Resting => RESTING,
    };
    let pick = rng.usize(..lines.len());
    if Some(lines[pick]) == previous {
        // Use the next line in the list, going back to the start if needed.
        lines[(pick + 1) % lines.len()]
    } else {
        lines[pick]
    }
}

/// The announcement when a phase ends.
pub fn phase_end(ended: PhaseEnded) -> &'static str {
    match ended.next {
        Phase::Focus => "Break's over. Back to work!",
        Phase::ShortBreak => "Break time. You may look away.",
        Phase::LongBreak => "Long break! You earned it. Barely.",
    }
}

// Tests: run with `cargo test`. Not included in the finished app.
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn idle_lines_suit_the_mood_and_never_repeat() {
        let mut rng = Rng::with_seed(1);
        for (mood, lines) in [
            (Mood::Waiting, WAITING),
            (Mood::Working, WORKING),
            (Mood::Resting, RESTING),
        ] {
            let mut previous = None;
            let mut heard = HashSet::new();
            for _ in 0..200 {
                let line = idle(mood, previous, &mut rng);
                assert!(lines.contains(&line));
                assert_ne!(Some(line), previous);
                previous = Some(line);
                heard.insert(line);
            }
            assert_eq!(heard.len(), lines.len(), "some lines are never said");
        }
    }

    #[test]
    fn announcements_are_about_the_phase_that_comes_next() {
        let line = |finished, next| phase_end(PhaseEnded { finished, next });
        assert!(line(Phase::ShortBreak, Phase::Focus).contains("Back to work"));
        assert!(line(Phase::LongBreak, Phase::Focus).contains("Back to work"));
        assert!(line(Phase::Focus, Phase::ShortBreak).contains("Break time"));
        assert!(line(Phase::Focus, Phase::LongBreak).contains("Long break"));
    }
}

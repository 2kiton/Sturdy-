//! Entry point: the first code that runs when Sturdy+ starts.
//!
//! This file stays small on purpose. The real work lives in two folders:
//! - `logic/`: the rules (timer, pet behaviour, settings). No macOS code.
//! - `mac/`: everything the user sees, plus anything that talks to macOS.

mod logic;
mod mac;

fn main() {
    mac::app::run();
}

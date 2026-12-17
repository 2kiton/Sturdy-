//! The macOS side of the app: windows, the menu bar, the pet on screen,
//! and noticing which app is in front.
//!
//! Code here displays things and passes events along. Decisions, such as
//! when a break starts, belong in `logic/`.
//!
//! Each file added to this folder must also be listed here.

pub mod app;
mod clock;
mod files;
mod labels;
mod main_menu;
mod menu_bar;
mod sound;
mod ticker;
mod timer_window;

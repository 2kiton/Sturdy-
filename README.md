# Sturdy+

A lightweight pomodoro timer for macOS with a desktop pet that gets hostile
when you open distracting apps. Written in Rust, with no login, no backend and
no network access.

**Status:** early development. The timer works, in a window and in the menu
bar, and the pet wanders around the screen. It doesn't chase apps yet. The
roadmap below shows what is finished.

## Running it

You need macOS 14 or later, [Rust](https://rustup.rs) and Apple's command line
tools (`xcode-select --install`).

```bash
cargo run              # build and start the app
cargo test             # run the tests
cargo clippy           # check for common mistakes
cargo build --release  # build the small, optimised version
```

To test without waiting 25 minutes, make every phase 10 seconds long:

```bash
STURDY_FAST=1 cargo run
```

## Settings

Until the settings window exists, you can change settings by editing this file
and restarting the app. It is created the first time the app runs.

```bash
open -e ~/Library/Application\ Support/Sturdy+/settings.json
```

- If the app can't read the file, for example because of a missing comma, it
  uses the default settings and leaves the file alone.
- A misspelled setting name is ignored, so that setting keeps its default.
- Lengths are kept between 1 minute and 24 hours, in whole minutes.
- `"show_pet": false` keeps the pet away when the app starts. Hide Pet in the
  menu bar only lasts until you restart the app.
- A file made by an older version may be missing newer settings. You can add
  them yourself.
- Deleting the file resets everything.

## Project layout

```
src/
  main.rs    Entry point
  logic/     The rules: timer, pet behaviour, settings. No macOS code.
  mac/       Windows, menu bar, the pet on screen, and anything that talks to
             macOS
assets/      The default pet picture
scripts/     Helper scripts; draw_goose.py is where the goose can be edited
```

## Roadmap

- [x] Project setup
- [x] Timer logic
- [x] Timer window
- [x] Menu bar countdown
- [x] Saved settings
- [x] Pet logic
- [x] Pet on screen
- [ ] Chasing distracting apps
- [ ] Settings window
- [ ] Custom pet images
- [ ] App bundle
- [ ] Downloadable release

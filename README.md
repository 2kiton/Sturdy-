# Sturdy+

A lightweight pomodoro timer for macOS with a desktop pet that gets hostile
when you open distracting apps. Written in Rust, with no login, no backend and
no network access.

**Status:** early development. The timer works, in a window and in
the menu bar; the pet doesn't exist yet. The roadmap below shows what is finished.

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

## Project layout

```
src/
  main.rs    Entry point
  logic/     The rules: timer, pet behaviour, settings. No macOS code.
  mac/       Windows, menu bar and anything that talks to macOS
```

## Roadmap

- [x] Project setup
- [x] Timer logic
- [x] Timer window
- [x] Menu bar countdown
- [ ] Saved settings
- [ ] Pet logic
- [ ] Pet on screen
- [ ] Chasing distracting apps
- [ ] Settings window
- [ ] Custom pet images
- [ ] App bundle
- [ ] Downloadable release

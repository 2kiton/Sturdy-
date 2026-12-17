# Sturdy+

A lightweight pomodoro timer for macOS with a desktop pet that gets hostile
when you open distracting apps. Written in Rust, with no login, no backend and
no network access.

**Status:** early development. There is nothing to see on screen yet;
the roadmap below shows what is finished.

## Running it

You need [Rust](https://rustup.rs) and Apple's command line tools
(`xcode-select --install`).

```bash
cargo run              # build and start the app
cargo test             # run the tests
cargo clippy           # check for common mistakes
cargo build --release  # build the small, optimised version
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
- [ ] Timer window
- [ ] Menu bar countdown
- [ ] Saved settings
- [ ] Pet logic
- [ ] Pet on screen
- [ ] Chasing distracting apps
- [ ] Settings window
- [ ] Custom pet images
- [ ] App bundle
- [ ] Downloadable release

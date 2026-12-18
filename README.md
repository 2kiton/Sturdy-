# Sturdy+

A lightweight pomodoro timer for macOS with a desktop pet that gets hostile
when you open distracting apps. Written in Rust, with no login, no backend and
no network access.

**Status:** early development. The timer works, in a window and in the menu
bar, the pet wanders the screen and closes distracting apps, and everything
can be changed in Settings. The roadmap below shows what is finished.

## Download

Get `Sturdy-plus-<version>.dmg` from the
[Releases page](https://github.com/2kiton/Sturdy-/releases). It runs on
macOS 14 or later, on Macs with Apple or Intel chips.

1. Open the .dmg and drag **Sturdy+** onto the **Applications** shortcut.
2. Open Sturdy+ from Applications. macOS says it can't check the app for
   malicious software and won't open it. Click **Done** (or **OK**).
3. Open **System Settings > Privacy & Security** and scroll down to the
   message about Sturdy+. Click **Open Anyway**, click **Open Anyway** again
   in the box that appears, then confirm with your password or Touch ID.

The message stays in Settings for about an hour. If it isn't there, try to
open the app again and it comes back. You only need to do this once. It happens because the app is free and
isn't notarised by Apple, which needs a paid Apple Developer account.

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

## Building the app

```bash
scripts/bundle.sh
```

This makes `target/Sturdy+.app`, a normal Mac app with an icon. Double-click
it, or drag it into your Applications folder to keep it.

It runs on Macs with Apple or Intel chips: the script builds the program for
both and joins them into one. The first run adds Rust's Intel target, a
one-off download.

It is signed without an Apple Developer account and isn't checked by Apple
("notarised"). That's fine on the Mac that built it, but a copy downloaded
onto another Mac is blocked until it is allowed; see [Download](#download).

To pack it into a .dmg for sharing:

```bash
scripts/make_dmg.sh    # makes target/Sturdy-plus-<version>.dmg
```

On a Mac with Apple chips, the finished app measured:

| | |
| --- | --- |
| Size | 4.7 MB, or a 2.9 MB download as a .dmg. The program is in it twice, once for each kind of chip, and each copy holds 1.5 MB of fonts. |
| Memory (as shown in Activity Monitor) | 28 MB |
| CPU while the pet is out | about 2% |
| CPU while the timer runs with the pet hidden | about 1% |
| CPU while paused with the pet hidden | 0% |

The app icon is drawn by `scripts/make_icon.py`, from the default pet
picture in `assets/pet.png`.

### Publishing a release

GitHub builds and publishes the .dmg by itself
(`.github/workflows/release.yml`):

1. Change `version` in `Cargo.toml`, for example to `0.2.0`, and run
   `cargo build` so `Cargo.lock` picks up the new number. Commit both.
2. Tag the commit with the same version and push the tag:

   ```bash
   git tag v0.2.0
   git push origin main v0.2.0
   ```

3. Watch it in the repo's **Actions** tab. After about five minutes the
   .dmg is on the Releases page.

If the tag and `Cargo.toml` disagree, the build stops without publishing
anything. People can only download from the Releases page if the repo is
public.

## Look

The colours and fonts follow Incline: cream and moss green, or deep green
in Dark Mode, which the app follows by itself. Focus is shown in green and
breaks in gold. The pet speaks in a square, pixel-style bubble that
rises gently into place (unless Reduce Motion is on). The fonts are built
into the app, so nothing needs installing:

- [Bricolage Grotesque](https://github.com/ateliertriay/bricolage) for headings
- [Inter](https://github.com/rsms/inter) for text
- [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) for the countdown

All three are free under the SIL Open Font License; the licences are in
`assets/fonts/`.

## Settings

Open **Settings…** from the Sturdy+ menu (Cmd+,) or from the menu bar
countdown. Changes count straight away and are saved for next time.

The settings are kept in a file, which can also be edited by hand while the
app is closed. (If it is open, it may save over your edits.) The file is
created the first time the app runs.

```bash
open -e ~/Library/Application\ Support/Sturdy+/settings.json
```

- If the app can't read the file, for example because of a missing comma, it
  uses the default settings and leaves the file alone.
- A misspelled setting name is ignored, so that setting keeps its default.
- Lengths are kept between 1 minute and 24 hours, in whole minutes.
- "Show the pet" in Settings (`"show_pet"` in the file) is remembered. Hide
  Pet in the menu bar only lasts until you restart the app.
- A file made by an older version may be missing newer settings. You can add
  them yourself.
- Deleting the file resets everything.

### Pet picture

Under **Pet** in Settings, drop a picture onto the preview box or click
**Choose…**. PNG, JPEG, WebP and GIF pictures up to 20 MB work, and animated
GIFs play.

- Pictures are fitted into the pet's square without stretching. One with a
  see-through background looks best; backgrounds aren't removed.
- Small pictures (128 pixels across or fewer) are enlarged with sharp
  pixels, which suits pixel art. Larger ones are smoothed.
- Set **Picture faces** to the way your picture faces, so the pet looks
  where it walks.
- The picture is copied into the app's folder, so the original can be moved
  or deleted. **Use Default** brings the built-in pet back.

### Distracting apps

Add apps under **Distracting apps** in Settings, from the apps that are open
or from your Applications folder. When an app on the list comes to the
front, the pet shakes and shouts "LOCK IN", runs to the app's close button
and quits the app. Switch to something else before it gets there and it
gives up.

> **Warning:** if the app doesn't quit within 1.5 seconds, for example because
> it asks "Save changes?", it is force-quit and **unsaved work in it is lost**.
> Only list apps you don't mind losing that way.

In the settings file, the list looks like this:

```json
"chase_apps": "during_focus",
"hostile_apps": [
  { "name": "Discord", "bundle_id": "com.hnc.Discord", "enabled": true },
  { "name": "Steam", "bundle_id": "com.valvesoftware.steam", "enabled": true },
  { "name": "Snapchat", "bundle_id": "com.toyopagroup.picaboo", "enabled": true }
]
```

- `"chase_apps"` is `"during_focus"` (only while a focus session is running)
  or `"always"` (whenever the pet is out, even with the timer stopped).
- Apps are matched by their ID, not their name, so a different app with a
  similar name is never closed. To find an app's ID, run
  `osascript -e 'id of app "Discord"'`.
- `"enabled": false` pauses an app without removing it.
- Apps not on the list, such as web browsers, are always left alone. Finder,
  the Dock and other parts of macOS are never closed, even if listed.
- No permissions are needed: macOS lets any app see which app is in front and
  where its windows are, and quit other apps running under your account.

## Project layout

```
src/
  main.rs    Entry point
  logic/     The rules: timer, pet behaviour, settings. No macOS code.
  mac/       Windows, menu bar, the pet on screen, and anything that talks to
             macOS
assets/      The default pet picture, the app icon, the fonts and the app's
             Info.plist
scripts/     bundle.sh builds the app, make_dmg.sh packs it into a .dmg,
             make_icon.py draws the icon
.github/     release.yml publishes a .dmg when a version tag is pushed
```

## Roadmap

- [x] Project setup
- [x] Timer logic
- [x] Timer window
- [x] Menu bar countdown
- [x] Saved settings
- [x] Pet logic
- [x] Pet on screen
- [x] Chasing distracting apps
- [x] Settings window
- [x] Custom pet images
- [x] App bundle
- [x] Downloadable release

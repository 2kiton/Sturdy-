#!/bin/bash
# Builds Sturdy+.app, a normal Mac app that can be double-clicked or dragged
# into the Applications folder.
#
#     scripts/bundle.sh
#
# The app is made at target/Sturdy+.app.
#
# A Mac app is a folder that Finder shows as one file:
#
#   Sturdy+.app/Contents/
#     Info.plist          the app's identity card (from assets/Info.plist)
#     MacOS/sturdy-plus   the program built by `cargo build --release`
#     Resources/AppIcon.icns
#     Resources/Fonts/    the licences of the fonts built into the program
#
# The program is "universal": it holds one copy built for Apple chips and one
# for Intel chips, and macOS picks the right one. That needs Rust's Intel
# target, which the script adds if it's missing.
#
# It is signed "ad hoc", which needs no Apple Developer account. Macs with
# Apple chips only run signed programs, and this lets macOS check the app
# hasn't been changed since it was built. It isn't checked by Apple
# ("notarised"), so a copy downloaded onto another Mac is blocked until it
# is allowed by hand; see the README.

# Stop at the first command that fails, instead of carrying on.
set -euo pipefail

# Run from the project folder, wherever this script was started from.
cd "$(dirname "$0")/.."

# The full path, so the messages at the end are right wherever the script
# was started from.
APP="$PWD/target/Sturdy+.app"

# The version from Cargo.toml, such as 0.1.0: the first `version = "..."`
# line, which is the one under [package]. Anything after the closing quote,
# like a comment, is left out.
VERSION=$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' Cargo.toml | head -n 1)
# macOS expects up to three numbers separated by dots. Stop rather than make
# an app with a missing or unusable version.
if [[ ! "$VERSION" =~ ^[0-9]+(\.[0-9]+){0,2}$ ]]; then
    echo "Couldn't read a version like 1.2.3 from Cargo.toml (found \"$VERSION\")." >&2
    exit 1
fi

# The two kinds of Mac chip, in Rust's names.
ARM=aarch64-apple-darwin # Apple chips (M1 and later)
INTEL=x86_64-apple-darwin

# Rust only comes with the parts for the chip it was installed on. Add the
# missing one (a one-off download of about 30 MB). That needs rustup, the
# installer from rustup.rs; Rust from Homebrew can't add targets.
if ! command -v rustup > /dev/null; then
    echo "Building for both chips needs Rust installed with rustup (https://rustup.rs)." >&2
    exit 1
fi
INSTALLED=$(rustup target list --installed)
for TARGET in "$ARM" "$INTEL"; do
    if ! grep -qx "$TARGET" <<< "$INSTALLED"; then
        echo "Adding Rust's $TARGET target..."
        rustup target add "$TARGET"
    fi
done

echo "Building Sturdy+ $VERSION for Apple and Intel chips..."
cargo build --release --target "$ARM"
cargo build --release --target "$INTEL"

# Start from an empty app folder, so no old files are left inside.
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
# `lipo` joins the two programs into one universal program.
lipo -create \
    "target/$ARM/release/sturdy-plus" \
    "target/$INTEL/release/sturdy-plus" \
    -output "$APP/Contents/MacOS/sturdy-plus"
cp assets/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
# The fonts themselves are inside the program, but their licence (the SIL
# Open Font License) asks for a copy of it to go along with them.
mkdir -p "$APP/Contents/Resources/Fonts"
cp assets/fonts/*-OFL.txt "$APP/Contents/Resources/Fonts/"
sed "s/__VERSION__/$VERSION/g" assets/Info.plist > "$APP/Contents/Info.plist"

# "-" means ad hoc. `--options runtime` turns on the hardened runtime, extra
# protection Apple requires for notarised apps, so the app is tested with it
# from the start.
codesign --force --sign - --options runtime "$APP"
codesign --verify --strict "$APP"

echo "Made $APP ($(du -sh "$APP" | cut -f1))"
echo "Open it with:  open \"$APP\""

#!/bin/bash
# Packs the finished app into a .dmg, the usual way Mac apps are downloaded.
#
#     scripts/bundle.sh     # make target/Sturdy+.app first
#     scripts/make_dmg.sh
#
# The .dmg is made at target/Sturdy-plus-<version>.dmg, such as
# target/Sturdy-plus-0.1.0.dmg. ("+" is spelled out because GitHub renames
# downloads with unusual characters in their names.) Opening it shows the
# app next to a shortcut to the Applications folder, so it can be installed
# by dragging one onto the other.
#
# The GitHub Action in .github/workflows/release.yml runs both scripts and
# publishes the .dmg.

# Stop at the first command that fails, instead of carrying on.
set -euo pipefail

# Run from the project folder, wherever this script was started from.
cd "$(dirname "$0")/.."

APP="$PWD/target/Sturdy+.app"
if [[ ! -d "$APP" ]]; then
    echo "There's no $APP yet. Run scripts/bundle.sh first." >&2
    exit 1
fi

# The version the app was built with, read back from inside it, so the .dmg's
# name always matches the app it holds.
VERSION=$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$APP/Contents/Info.plist")
DMG="$PWD/target/Sturdy-plus-$VERSION.dmg"

# Lay out what the .dmg will show in a temporary folder: the app and a
# shortcut to Applications. The folder is deleted when the script ends, even
# if it fails part way.
STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
# `ditto` copies the app exactly, keeping its signature intact.
ditto "$APP" "$STAGE/Sturdy+.app"
ln -s /Applications "$STAGE/Applications"

# Make a compressed, read-only disk image ("UDZO") from the folder. The
# volume name is what shows in Finder's sidebar once it's opened.
#
# hdiutil now and then fails with "Resource busy", mostly on GitHub's Macs,
# for no reason to do with the app. Try up to three times before giving up.
rm -f "$DMG"
for ATTEMPT in 1 2 3; do
    if hdiutil create \
        -volname "Sturdy+" \
        -srcfolder "$STAGE" \
        -fs HFS+ \
        -format UDZO \
        -ov \
        "$DMG" > /dev/null; then
        break
    fi
    if [[ $ATTEMPT == 3 ]]; then
        echo "hdiutil couldn't make the .dmg after 3 tries." >&2
        exit 1
    fi
    echo "hdiutil failed; trying again in 5 seconds..."
    sleep 5
done

# Check the image isn't damaged before anyone downloads it.
hdiutil verify -quiet "$DMG"

echo "Made $DMG ($(du -h "$DMG" | cut -f1))"

#!/bin/sh
# Draws the app's icon again, after `icon` in ../check/src/main.rs has changed.
set -e
cd "$(dirname "$0")/.."
cargo build --release --locked -p arcade-check
drawn=$(mktemp -d)
target/release/arcade-check --icon "$drawn/icon.bmp"
sips -s format png "$drawn/icon.bmp" --out ios/app/Assets.xcassets/AppIcon.appiconset/icon.png >/dev/null
rm -r "$drawn"

#!/bin/sh
# Builds Motion Arcade and its games, wraps them in an ad-hoc signed .app (so
# macOS can ask for camera access), and runs it.
#
#   ./run.sh               fullscreen, until you press Esc
#   ./run.sh --windowed    in a window
#   ./run.sh --help        every option
set -eu
cd "$(dirname "$0")"

# The app, and the arcade tool that packages games.
cargo build --release --bin motion-arcade
cargo build --release -p arcade

app="target/Motion Arcade.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/games"
cp Info.plist "$app/Contents/Info.plist"
cp target/release/motion-arcade "$app/Contents/MacOS/"
# Every game in games/ goes inside the app as a package.
for game in games/*/; do
    target/release/arcade pack "$game" --to "$app/Contents/Resources/games" >/dev/null
done
codesign --force --sign - "$app" 2>/dev/null

mkdir -p runs
log="$PWD/runs/$(date +%Y-%m-%d_%H-%M-%S).txt"
# -W waits for the app to quit; -n starts a fresh copy.
open -W -n "$app" --stdout "$log" --stderr "$log" --args "$@"
cat "$log"
case " $* " in *" --help "*|*" -h "*|*" --list "*) exit 0 ;; esac
if ! grep -q "Camera frames:" "$log"; then
    echo "The app did not shut down normally. If nothing is printed above, it crashed:"
    echo "look for motion-arcade in ~/Library/Logs/DiagnosticReports."
    exit 1
fi

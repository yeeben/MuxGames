#!/bin/sh
# Builds the spike, wraps it in an ad-hoc signed .app (so macOS can ask for
# camera access), runs it, and prints the report when it quits.
#
#   ./run.sh                 fullscreen, until you press Esc
#   ./run.sh --seconds 30    quit by itself after 30 s
#   ./run.sh --help          every option
set -eu
cd "$(dirname "$0")"

cargo build --release

app="target/M0 Latency Spike.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp Info.plist "$app/Contents/Info.plist"
cp target/release/m0-latency-spike "$app/Contents/MacOS/"
codesign --force --sign - "$app" 2>/dev/null

run="runs/$(date +%Y-%m-%d_%H-%M-%S)"
mkdir -p "$run"
# -W waits for the app to quit; -n starts a fresh copy.
open -W -n "$app" --stdout "$PWD/$run/log.txt" --stderr "$PWD/$run/log.txt" \
    --args --out "$PWD/$run" "$@"
cat "$run/log.txt"
case " $* " in *" --help "*|*" -h "*) exit 0 ;; esac
if [ ! -f "$run/report.txt" ]; then
    echo "The app quit without writing a report. If nothing is printed above, it crashed:"
    echo "look for m0-latency-spike in ~/Library/Logs/DiagnosticReports."
    exit 1
fi

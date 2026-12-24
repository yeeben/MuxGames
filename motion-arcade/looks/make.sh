#!/bin/bash
# Draws the mockups again, all of them or the ones named, into new/.
# Turning them into PNGs takes ffmpeg, which nothing else here needs.
set -euo pipefail
cd "$(dirname "$0")"
raw=../runs/looks
mkdir -p "$raw" new
CARGO_TARGET_DIR=../target/looks cargo run --release --locked --quiet -- "$raw" "$@"
if [ $# -eq 0 ]; then
    set -- $(cd "$raw" && ls *.bmp | sed 's/\.bmp$//')
fi
# The last bit of each colour is dropped: it cannot be seen, and the files
# are a fifth smaller without it.
even="min(254,2*trunc((val+1)/2))"
for id in "$@"; do
    ffmpeg -v error -y -i "$raw/$id.bmp" -vf "format=rgb24,lutrgb=r='$even':g='$even':b='$even'" \
        -map_metadata -1 -compression_level 9 -pred mixed "new/$id.png"
done

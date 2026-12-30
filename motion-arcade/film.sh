#!/bin/bash
# Films a few seconds of every game, or of the ones named, for the README,
# into docs/play/. The players are stand-ins, so it needs no camera. Turning
# the pictures into clips takes ffmpeg and img2webp, which building the app
# does not.
set -euo pipefail
cd "$(dirname "$0")"
for tool in ffmpeg img2webp; do
    command -v "$tool" >/dev/null || { echo "This needs $tool: brew install ffmpeg webp"; exit 1; }
done
cargo build --release --locked --quiet -p arcade-check
mkdir -p docs/play

film() {
    set -euo pipefail
    raw=runs/film/$1
    # Every take of a game should be the same to the last bit. macOS can give
    # up on drawing part of a picture when the graphics chip is busy, and says
    # nothing. So a take is only used when it matches an earlier one.
    takes=" "
    while true; do
        rm -rf "$raw"
        target/release/arcade-check "$raw" --film "$1" >/dev/null
        take=$(cat "$raw"/*.bmp | shasum | cut -c1-40)
        case "$takes" in *" $take "*) break ;; esac
        takes="$takes$take "
        if [ ${#takes} -gt 200 ]; then
            echo "$1: no two takes were the same."
            exit 1
        fi
    done
    [ ${#takes} -gt 42 ] && echo "$1: a take that did not match was thrown away."
    # Blade Rush is the big one at the top of the README.
    wide=560
    [ "$1" = blade-rush ] && wide=880
    ffmpeg -nostdin -v error -y -i "$raw/%04d.bmp" -vf "scale=$wide:-2:flags=lanczos" -compression_level 1 "$raw/%04d.png"
    # A whole picture at least every five: between them, blocks that have
    # only changed a little are left as they were, and it shows.
    img2webp -loop 0 -kmin 3 -kmax 5 -lossy -q 45 -m 4 -d 50 "$raw"/*.png -o "docs/play/$1.webp" >/dev/null 2>&1
    # The pictures of one clip take up half a gigabyte.
    rm -rf "$raw"
    echo "docs/play/$1.webp: $(($(wc -c <"docs/play/$1.webp") / 1024)) KB"
}
export -f film

# Four at a time.
if [ $# -eq 0 ]; then
    set -- $(ls games)
fi
printf '%s\n' "$@" | xargs -P 4 -I GAME bash -c 'film GAME'

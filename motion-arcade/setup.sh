#!/bin/sh
# Checks that this Mac has what Motion Arcade needs, then builds everything
# and runs the checks that need no camera, window or sound.
#
#   ./setup.sh           check, build, test
#   ./setup.sh --check   only check what is installed; build nothing
#
# It installs nothing itself. When something is missing it says what, and the
# command that gets it. It exits 0 only if every step passed.
set -eu
cd "$(dirname "$0")"

NEED_MACOS=14
NEED_RUST_MINOR=87   # Rust 1.87

missing=0
ok()   { echo "  ok       $1"; }
bad()  { echo "  MISSING  $1"; echo "           $2"; missing=1; }
note() { echo "  note     $1"; }

echo "Checking this machine"

# 1. macOS: the app uses Apple's camera, Vision and Metal frameworks.
if [ "$(uname -s)" != "Darwin" ]; then
    bad "macOS" "Motion Arcade only builds and runs on a Mac."
    echo
    echo "Setup stopped: this is not a Mac."
    exit 1
fi
macos="$(sw_vers -productVersion)"
if [ "${macos%%.*}" -ge "$NEED_MACOS" ]; then
    ok "macOS $macos"
else
    bad "macOS $NEED_MACOS or newer (this is $macos)" "Update macOS in System Settings > General > Software Update."
fi

if [ "$(uname -m)" = "arm64" ]; then
    ok "Apple Silicon"
else
    note "This Mac is not Apple Silicon. Motion Arcade has only been built and run on Apple Silicon."
fi

# 2. Apple's command line tools: the linker, the macOS SDK and codesign.
if xcrun --show-sdk-path >/dev/null 2>&1 && command -v cc >/dev/null 2>&1 && command -v codesign >/dev/null 2>&1; then
    ok "Apple command line tools ($(xcode-select -p))"
else
    bad "Apple command line tools" "Run: xcode-select --install   (it opens a dialog that a person has to confirm)"
fi

# 3. Rust.
if command -v cargo >/dev/null 2>&1; then
    rust="$(cargo --version | awk '{print $2}')"
    minor="$(echo "$rust" | cut -d. -f2)"
    if [ "$(echo "$rust" | cut -d. -f1)" -ge 1 ] && [ "$minor" -ge "$NEED_RUST_MINOR" ]; then
        ok "Rust $rust"
        if [ "$minor" -ne "$NEED_RUST_MINOR" ]; then
            note "Built and tested with Rust 1.$NEED_RUST_MINOR. If this newer one fails to build it, run"
            note "'rustup toolchain install 1.$NEED_RUST_MINOR.0' and then 'RUSTUP_TOOLCHAIN=1.$NEED_RUST_MINOR.0 ./setup.sh'."
        fi
    else
        bad "Rust 1.$NEED_RUST_MINOR or newer (this is $rust)" "Run: rustup toolchain install 1.$NEED_RUST_MINOR.0 && rustup default 1.$NEED_RUST_MINOR.0"
    fi
else
    bad "Rust (cargo is not on the PATH)" "Install rustup from https://rustup.rs, open a new shell, then run this again."
fi

if [ "$missing" -ne 0 ]; then
    echo
    echo "Setup stopped: install what is marked MISSING above, then run ./setup.sh again."
    exit 1
fi
if [ "${1:-}" = "--check" ]; then
    echo
    echo "This machine has everything Motion Arcade needs."
    exit 0
fi

# 4. Build. The first build downloads the Rust libraries from crates.io
# (the versions in Cargo.lock) and takes a few minutes.
echo
echo "Building the app, the games and the tools"
cargo build --release --workspace --locked

echo
echo "Running the unit tests"
cargo test --release --workspace --locked

# 5. Pack each game the way the app loads it, then play scripted rounds of
# every game with stand-in hands. No camera, window or sound card is used.
echo
echo "Packing the games and playing scripted rounds"
for game in games/*/; do
    target/release/arcade pack "$game" >/dev/null
done
mkdir -p runs/check
target/release/arcade-check runs/check --packages target/games >runs/check/log.txt 2>&1 || {
    cat runs/check/log.txt
    echo
    echo "Setup failed: a scripted round did not pass. The lines above say which."
    exit 1
}
tail -1 runs/check/log.txt

echo
echo "Setup is complete: everything built, and every test and scripted round passed."
echo "Start the app with:   ./run.sh --windowed"
echo "The first start asks for camera access, which a person has to allow."

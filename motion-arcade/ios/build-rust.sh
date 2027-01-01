#!/bin/sh
# Builds the Rust half of the iOS app, as a static library. Xcode runs this
# before it links the app; PLATFORM_NAME says for a device or the simulator.
set -eu
cd "$(dirname "$0")/.."

case "${PLATFORM_NAME:-iphonesimulator}" in
    iphoneos) target=aarch64-apple-ios ;;
    *) target=aarch64-apple-ios-sim ;;
esac

# An app started from the Dock, as Xcode is, is not given the shell's PATH.
PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
if ! command -v cargo >/dev/null; then
    echo "error: cargo was not found. Install Rust from https://rustup.rs"
    exit 1
fi
if ! rustc --print sysroot | xargs -I{} test -d "{}/lib/rustlib/$target"; then
    echo "error: Rust cannot build for $target yet. Run: rustup target add $target"
    exit 1
fi

# Nothing else of Xcode's surroundings: they would make the parts of the build
# that run on this Mac come out for iOS.
exec env -i HOME="$HOME" PATH="$PATH" ${RUSTUP_TOOLCHAIN:+RUSTUP_TOOLCHAIN="$RUSTUP_TOOLCHAIN"} \
    IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-17.0}" \
    cargo rustc --release --locked -p motion-arcade-ios --lib --target "$target" --crate-type staticlib

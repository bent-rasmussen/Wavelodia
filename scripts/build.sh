#!/bin/sh
# Builds both programs on Linux or a Mac: target/release/wavelodia-gui and target/release/wavelodia
#
# usage: sh scripts/build.sh          build
#        sh scripts/build.sh --test   build, then run the tests (some minutes)
set -eu
cd "$(dirname "$0")/.."

command -v cargo >/dev/null || { echo "Rust is missing. Get it from https://rustup.rs" >&2; exit 1; }
if [ "$(uname)" = Darwin ]; then
    xcode-select -p >/dev/null 2>&1 || { echo "Apple's compiler is missing. Get it with: xcode-select --install" >&2; exit 1; }
    # The oldest system it is to run on.
    export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
elif ! command -v cc >/dev/null || ! command -v pkg-config >/dev/null || ! pkg-config --exists alsa; then
    echo "A C compiler, pkg-config or the ALSA headers are missing:" >&2
    echo "  Debian, Ubuntu  sudo apt install gcc pkg-config libasound2-dev" >&2
    echo "  Fedora          sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel" >&2
    echo "  Arch            sudo pacman -S gcc pkgconf alsa-lib" >&2
    exit 1
fi

# The programs name source files in their error messages. Leave out where those are on this computer.
sep=$(printf '\037')
flags="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo$sep--remap-path-prefix=$PWD=wavelodia"
[ -z "${CARGO_TARGET_DIR:-}" ] || flags="$flags$sep--remap-path-prefix=$CARGO_TARGET_DIR=target"
for f in ${RUSTFLAGS:-}; do flags="$flags$sep$f"; done
export CARGO_ENCODED_RUSTFLAGS="$flags"

cargo build --release --locked
if [ "${1:-}" = "--test" ]; then
    cargo test --release --locked --workspace
fi
echo "Built ${CARGO_TARGET_DIR:-target}/${CARGO_BUILD_TARGET:+$CARGO_BUILD_TARGET/}release/wavelodia-gui and wavelodia"

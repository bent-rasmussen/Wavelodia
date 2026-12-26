#!/bin/sh
# Builds, and packs what a user needs into dist/wavelodia-VERSION-linux-x86_64.tar.gz
set -eu
cd "$(dirname "$0")/.."
sh scripts/build.sh

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name=wavelodia-$version-linux-$(uname -m)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/$name" dist

# Nobody needs to know whose computer it was built on.
for p in wavelodia wavelodia-gui; do
    if grep -qaF -e "${CARGO_HOME:-$HOME/.cargo}/" -e "$PWD/" "${CARGO_TARGET_DIR:-target}/release/$p"; then
        echo "$p holds the names of folders on this computer" >&2
        exit 1
    fi
done

for p in wavelodia wavelodia-gui; do install -m 755 "${CARGO_TARGET_DIR:-target}/release/$p" "$work/$name/"; done
install -m 755 packaging/linux/install.sh "$work/$name/"
install -m 644 packaging/linux/wavelodia.desktop packaging/wavelodia.png README.md CONTRIBUTING.md CHANGELOG.md LICENSE "$work/$name/"
mkdir "$work/$name/licenses"
install -m 644 licenses/* "$work/$name/licenses/"
mkdir "$work/$name/docs"
install -m 644 docs/* "$work/$name/docs/"

tar -C "$work" --owner=0 --group=0 --sort=name -czf "dist/$name.tar.gz" "$name"
(cd dist && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "Packed dist/$name.tar.gz"

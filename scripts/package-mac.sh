#!/bin/sh
# Builds on a Mac for both kinds of processor, and packs dist/wavelodia-VERSION-macos.zip with Wavelodia.app in it
set -eu
cd "$(dirname "$0")/.."
[ "$(uname)" = Darwin ] || { echo "This one needs a Mac." >&2; exit 1; }
both="aarch64-apple-darwin x86_64-apple-darwin"
for t in $both; do CARGO_BUILD_TARGET=$t sh scripts/build.sh; done

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name=wavelodia-$version-macos
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
app=$work/$name/Wavelodia.app/Contents
mkdir -p "$app/MacOS" "$app/Resources" "$work/wavelodia.iconset" dist

# One program for both.
built=${CARGO_TARGET_DIR:-target}
for p in wavelodia wavelodia-gui; do
    lipo -create "$built/aarch64-apple-darwin/release/$p" "$built/x86_64-apple-darwin/release/$p" -output "$work/$p"
    # Nobody needs to know whose computer it was built on.
    if grep -qaF -e "${CARGO_HOME:-$HOME/.cargo}/" -e "$PWD/" "$work/$p"; then
        echo "$p holds the names of folders on this computer" >&2
        exit 1
    fi
done
install -m 755 "$work/wavelodia-gui" "$app/MacOS/"
install -m 755 "$work/wavelodia" "$work/$name/"
# A Mac wants numbers alone, without what comes after them in 1.0.0-rc.1.
sed "s/VERSION/${version%%-*}/" packaging/mac/Info.plist > "$app/Info.plist"
plutil -lint "$app/Info.plist"

for size in 16 32 128 256 512; do
    sips -z $size $size packaging/mac/icon.png --out "$work/wavelodia.iconset/icon_${size}x$size.png" >/dev/null
    sips -z $((2 * size)) $((2 * size)) packaging/mac/icon.png --out "$work/wavelodia.iconset/icon_${size}x$size@2x.png" >/dev/null
done
iconutil -c icns "$work/wavelodia.iconset" -o "$app/Resources/wavelodia.icns"

# A Mac with an Apple processor starts nothing that is not sealed. This seal names nobody, so the Mac still asks the first time.
codesign --force --sign - "$work/$name/wavelodia"
codesign --force --sign - "$work/$name/Wavelodia.app"
codesign --verify --strict "$work/$name/Wavelodia.app"

install -m 644 README.md CONTRIBUTING.md CHANGELOG.md LICENSE "$work/$name/"
mkdir "$work/$name/licenses" "$work/$name/docs"
install -m 644 licenses/* "$work/$name/licenses/"
install -m 644 docs/* "$work/$name/docs/"

rm -f "dist/$name.zip"
ditto -c -k --keepParent "$work/$name" "dist/$name.zip"
(cd dist && shasum -a 256 "$name.zip" > "$name.zip.sha256")
echo "Packed dist/$name.zip"

#!/bin/sh
# Installs Wavelodia for you alone, without root: programs in ~/.local/bin, and an entry in the menu.
#
# usage: ./install.sh            install, or update
#        ./install.sh --remove   take it away again; your own presets stay
set -eu
cd "$(dirname "$0")"
bin=$HOME/.local/bin
share=${XDG_DATA_HOME:-$HOME/.local/share}
entry=$share/applications/wavelodia.desktop
icon=$share/icons/hicolor/256x256/apps/wavelodia.png

# Tells the desktop which files we open.
known() { update-desktop-database "$share/applications" >/dev/null 2>&1 || true; }

if [ "${1:-}" = "--remove" ]; then
    rm -f "$bin/wavelodia" "$bin/wavelodia-gui" "$entry" "$icon"
    known
    echo "Removed."
    exit
fi
mkdir -p "$bin" "$(dirname "$entry")" "$(dirname "$icon")"
install -m 755 wavelodia wavelodia-gui "$bin/"
install -m 644 wavelodia.png "$icon"
# The menu does not always know ~/.local/bin, so it gets the whole path.
sed "s|^Exec=wavelodia-gui|Exec=\"$bin/wavelodia-gui\"|" wavelodia.desktop > "$entry"
known
missing=$(ldd "$bin/wavelodia-gui" 2>/dev/null | sed -n 's/^[[:space:]]*\(lib[^ ]*\) => not found.*/\1/p')
if [ -n "$missing" ]; then
    echo "Your system lacks: $missing" >&2
    echo "For libasound.so.2, install libasound2 (Debian, Ubuntu) or alsa-lib (Fedora, Arch)." >&2
fi
# This one is only looked for when the window opens.
PATH=$PATH:/usr/sbin:/sbin
if [ -z "${WAYLAND_DISPLAY:-}" ] && command -v ldconfig >/dev/null && ! ldconfig -p | grep -q libxkbcommon-x11; then
    echo "On X11 the window also needs libxkbcommon-x11 (libxkbcommon-x11-0 on Debian and Ubuntu)." >&2
fi
echo "Installed. Look for Wavelodia in the menu, or run: $bin/wavelodia-gui"

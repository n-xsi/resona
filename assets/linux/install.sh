#!/bin/sh
# Installs Resona for your user account (no root needed): the program in ~/.local/bin, plus a
# launcher and icon so it shows up in your app menu. Resona keeps itself up to date there.
#   ./install.sh               install, or reinstall over an earlier copy
#   ./install.sh --uninstall   remove it (your settings stay in ~/.config/Resona)
set -e
here="$(cd "$(dirname "$0")" && pwd)"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/bin"
apps="$data/applications"
icons="$data/icons/hicolor/256x256/apps"

if [ "$1" = "--uninstall" ]; then
    rm -f "$bin/resona" "$bin/resona.old" "$apps/resona.desktop" "$icons/resona.png"
    rm -rf "${XDG_CACHE_HOME:-$HOME/.cache}/Resona"
    echo "Resona is removed. Your settings are still in ~/.config/Resona; delete that folder too if you like."
    exit 0
fi

mkdir -p "$bin" "$apps" "$icons"
install -m 755 "$here/resona" "$bin/resona"
install -m 644 "$here/resona.png" "$icons/resona.png"
sed "s|^Exec=.*|Exec=$bin/resona|" "$here/resona.desktop" > "$apps/resona.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$apps" 2>/dev/null || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q "$data/icons/hicolor" 2>/dev/null || true
echo "Resona is installed. Open it from your app menu, or run $bin/resona"

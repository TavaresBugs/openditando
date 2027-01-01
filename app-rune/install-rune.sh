#!/bin/bash
# Builds and installs the Rust + Rune OpenDitando desktop app (`app-rune/`).
# Does NOT modify the original Qt/QML app (`app/`) or engine (`engine/`).
# Pass `restore-qt` to switch `~/.local/bin/openditando` back to the Qt build if present.
set -euo pipefail

here=$(dirname "$(realpath "$0")")
repo=$(dirname "$here")
bin_dst="$HOME/.local/bin/openditando"
qt_backup="$HOME/.local/bin/openditando.qt-backup"
desktop_file="$HOME/.local/share/applications/openditando.desktop"
icon_file="$HOME/.local/share/icons/hicolor/scalable/apps/openditando.svg"

if [[ ${1:-} == restore-qt ]]; then
  if [[ ! -f $qt_backup ]]; then
    echo "No Qt backup found at $qt_backup." >&2
    exit 1
  fi
  pkill -x openditando || true
  sleep 0.3
  install -Dm755 "$qt_backup" "$bin_dst"
  echo "Restored Qt OpenDitando at $bin_dst."
  exit 0
fi

cargo build --release --manifest-path "$here/Cargo.toml"

if [[ -f $bin_dst && ! -f $qt_backup ]]; then
  cp -a "$bin_dst" "$qt_backup"
  echo "Backed up existing OpenDitando binary to $qt_backup."
fi

if pkill -x openditando; then
  sleep 0.4
fi

install -Dm755 "$here/target/release/openditando-rune" "$bin_dst"

mkdir -p "$HOME/.local/share/applications"
sed "s|^Exec=openditando|Exec=$bin_dst|" "$repo/shared/desktop/openditando.desktop" > "$desktop_file"
chmod 644 "$desktop_file"
install -Dm644 "$repo/shared/desktop/openditando.svg" "$icon_file"

command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$HOME/.local/share/applications" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f "$HOME/.local/share/icons/hicolor" || true

echo "Installed OpenDitando (Rune) to $bin_dst."
echo "Launcher entry updated at $desktop_file."
echo "Existing Omarchy plugin, Hyprland binds, history, words, settings, and models are shared automatically."

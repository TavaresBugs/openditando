#!/bin/bash
# Builds the engine and app, and installs OpenDitando in the Omarchy shell and launcher.
# "remove" takes everything out again.
set -euo pipefail
here=$(dirname "$(realpath "$0")")
id=jhontavares.ditando
folder=~/.config/omarchy/plugins/$id
hypr_dir=~/.config/hypr
hypr_file="$hypr_dir/ditando.lua"
bindings="$hypr_dir/bindings.lua"
desktop_file=~/.local/share/applications/openditando.desktop
icon_file=~/.local/share/icons/hicolor/scalable/apps/openditando.svg

if [[ ${1:-} == remove ]]; then
  omarchy plugin disable "$id" || true
  rm -rf "$folder" ~/.local/bin/ditando ~/.local/bin/ditando-model ~/.local/bin/openditando \
    "$desktop_file" "$icon_file"
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database ~/.local/share/applications || true
  command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f ~/.local/share/icons/hicolor || true
  echo "Language packs remain in ~/.local/share/ditando and settings remain in ~/.config/ditando."
  # The line left behind would ask Hyprland for a file that is gone, and break its config.
  if [[ -f $bindings ]] && grep -qxF 'require("ditando")' "$bindings"; then
    sed -i.bak-"$(date +%Y%m%d%H%M%S)" '/^require("ditando")$/d' "$bindings"
  fi
  rm -f "$hypr_file"
  exit
fi

if [[ -f $bindings ]] && grep -qE 'o\.ditando_tecla|Ditado \(Ditando\)' "$bindings"; then
  echo "Found an old OpenDitando shortcut block in $bindings. Remove that block first so the shortcut is not bound twice, then run ./install.sh again." >&2
  exit 1
fi

# Build everything first; only touch installed files once both builds succeed.
cargo build --release --manifest-path "$here/engine/Cargo.toml"
cmake -S "$here/app" -B "$here/app/build" -DCMAKE_BUILD_TYPE=Release
cmake --build "$here/app/build" -j4

install -Dm755 "$here/engine/target/release/ditando" ~/.local/bin/ditando
install -Dm755 "$here/engine/target/release/ditando-model" ~/.local/bin/ditando-model
install -Dm755 "$here/app/build/openditando" ~/.local/bin/openditando
# An open window would stay the old version, and opening it again only brings it to the front.
if pkill -x openditando; then
  sleep 0.5
  setsid ~/.local/bin/openditando >/dev/null 2>&1 &
fi

mkdir -p ~/.local/share/applications
sed "s|^Exec=openditando|Exec=$HOME/.local/bin/openditando|" "$here/app/share/openditando.desktop" > "$desktop_file"
chmod 644 "$desktop_file"
install -Dm644 "$here/app/share/openditando.svg" "$icon_file"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database ~/.local/share/applications || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f ~/.local/share/icons/hicolor || true

# Install the Hyprland shortcut module owned by OpenDitando without rewriting user binds.
install -Dm644 "$here/hypr/ditando.lua" "$hypr_file"
if [[ -f $bindings ]] && ! grep -qE 'require\(["'\'']ditando["'\'']\)' "$bindings"; then
  backup="$bindings.bak-$(date +%Y%m%d%H%M%S)"
  cp -a "$bindings" "$backup"
  printf '\nrequire("ditando")\n' >> "$bindings"
  echo "Added require(\"ditando\") to $bindings (backup saved at $backup)."
fi

# A copy following symlinks (Logic.js and i18n point to app/): the shell only notices edits in a real folder.
[[ -L $folder ]] && rm "$folder"
mkdir -p "$folder"
before=$(mktemp -d)
cp -a "$folder/." "$before/"
rsync -aL --delete "$here/plugin/" "$folder/"
omarchy plugin validate "$folder"
# A name the shell has not seen yet must be looked for first.
omarchy-shell shell rescanPlugins
sleep 1
omarchy plugin enable "$id" --section right
# A running shell keeps the old code of a plugin it already loaded.
omarchy restart shell
# If the shell does not answer with the new version, the one before goes back.
for _ in {1..15}; do
  sleep 1
  if [[ $(timeout 2 omarchy-shell ditando state 2>/dev/null) == idle ]]; then
    rm -rf "$before"
    echo "OpenDitando is installed and the bar is responding."
    exit
  fi
done
rsync -a --delete "$before/" "$folder/"
rm -rf "$before"
omarchy restart shell
echo "The bar did not respond with the new version, so the previous version was restored." >&2
exit 1

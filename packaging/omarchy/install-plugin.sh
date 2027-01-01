#!/usr/bin/env bash
# Installs and enables the OpenDitando Omarchy shell plugin (jhontavares.ditando).
# Works both from a packaged install (/usr/share/openditando/plugin) and from a repo/tarball.
set -euo pipefail

here="$(dirname "$(realpath "$0")")"
id="jhontavares.ditando"
dst="$HOME/.config/omarchy/plugins/$id"

if [[ ${1:-} == remove ]]; then
  command -v omarchy >/dev/null 2>&1 && omarchy plugin disable "$id" || true
  rm -rf "$dst"
  echo "Removed Omarchy plugin $id from $dst."
  exit 0
fi

src=""
for candidate in "$here/plugin" "$here/../../plugin" "/usr/share/openditando/plugin"; do
  if [[ -f "$candidate/manifest.json" ]]; then
    src="$candidate"
    break
  fi
done

if [[ -z "$src" ]]; then
  echo "Could not locate plugin/manifest.json." >&2
  exit 1
fi

[[ -L "$dst" ]] && rm "$dst"
mkdir -p "$dst"
cp -rL "$src/." "$dst/"

if command -v omarchy >/dev/null 2>&1; then
  omarchy plugin validate "$dst"
  omarchy-shell shell rescanPlugins || true
  omarchy plugin enable "$id" --section right || true
  echo "Plugin $id installed, validated, and enabled in Omarchy."
else
  echo "Plugin $id copied to $dst (omarchy CLI not found on PATH)."
fi

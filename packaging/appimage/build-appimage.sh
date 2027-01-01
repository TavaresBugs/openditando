#!/usr/bin/env bash
# Builds an AppDir and OpenDitando-x86_64.AppImage (requires appimagetool on PATH).
# IMPORTANT: Build binaries on Ubuntu 22.04/24.04 for broad distro glibc compatibility.
set -euo pipefail

if [[ $# -lt 2 ]]; then
  echo "Usage: $0 <version> <staged-dir> [output.AppImage]" >&2
  exit 1
fi

ver="$1"
stage="$(realpath "$2")"
out="${3:-OpenDitando-${ver}-x86_64.AppImage}"

if ! command -v appimagetool >/dev/null 2>&1; then
  echo "appimagetool not found on PATH. Install it or run via .github/workflows/release.yml." >&2
  exit 1
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

appdir="$work/OpenDitando.AppDir"
mkdir -p "$appdir/usr/bin" \
  "$appdir/usr/share/icons/hicolor/scalable/apps" \
  "$appdir/usr/share/openditando/plugin"

install -Dm755 "$stage/openditando-rune" "$appdir/usr/bin/openditando"
install -Dm755 "$stage/ditando" "$appdir/usr/bin/ditando"
install -Dm755 "$stage/ditando-model" "$appdir/usr/bin/ditando-model"
install -Dm644 "$stage/openditando.desktop" "$appdir/openditando.desktop"
install -Dm644 "$stage/openditando.svg" "$appdir/openditando.svg"
install -Dm644 "$stage/openditando.svg" "$appdir/usr/share/icons/hicolor/scalable/apps/openditando.svg"
cp -a "$stage/plugin/." "$appdir/usr/share/openditando/plugin/"

cat > "$appdir/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export PATH="$HERE/usr/bin:$PATH"
export DITANDO_ENGINE="${DITANDO_ENGINE:-$HERE/usr/bin/ditando}"
exec "$HERE/usr/bin/openditando" "$@"
EOF
chmod 755 "$appdir/AppRun"

ARCH=x86_64 appimagetool "$appdir" "$out"
echo "Built $out"

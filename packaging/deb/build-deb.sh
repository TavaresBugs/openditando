#!/usr/bin/env bash
# Builds a Debian/Ubuntu .deb package for OpenDitando (Rune UI + engine + Omarchy plugin assets).
# IMPORTANT: Build the binaries on an older glibc baseline (e.g. Ubuntu 22.04/24.04) when
# distributing broadly; Arch binaries link against a newer glibc symbol version.
set -euo pipefail

if [[ $# -lt 2 ]]; then
  echo "Usage: $0 <version> <staged-dir> [output.deb]" >&2
  echo "  <staged-dir> must contain: openditando-rune, ditando, ditando-model, openditando.desktop, openditando.svg, plugin/" >&2
  exit 1
fi

ver="$1"
stage="$(realpath "$2")"
out="${3:-openditando_${ver}_amd64.deb}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

root="$work/pkg"
mkdir -p "$root/DEBIAN" \
  "$root/usr/bin" \
  "$root/usr/share/applications" \
  "$root/usr/share/icons/hicolor/scalable/apps" \
  "$root/usr/share/openditando/plugin"

install -Dm755 "$stage/openditando-rune" "$root/usr/bin/openditando"
install -Dm755 "$stage/ditando" "$root/usr/bin/ditando"
install -Dm755 "$stage/ditando-model" "$root/usr/bin/ditando-model"
install -Dm644 "$stage/openditando.desktop" "$root/usr/share/applications/openditando.desktop"
install -Dm644 "$stage/openditando.svg" "$root/usr/share/icons/hicolor/scalable/apps/openditando.svg"
cp -a "$stage/plugin/." "$root/usr/share/openditando/plugin/"
if [[ -f "$stage/hypr/ditando.lua" ]]; then
  install -Dm644 "$stage/hypr/ditando.lua" "$root/usr/share/openditando/hypr/ditando.lua"
fi
if [[ -f "$stage/install-plugin.sh" ]]; then
  install -Dm755 "$stage/install-plugin.sh" "$root/usr/share/openditando/install-plugin.sh"
fi

installed_kb="$(du -sk "$root/usr" | awk '{print $1}')"
cat > "$root/DEBIAN/control" <<EOF
Package: openditando
Version: ${ver}
Section: utils
Priority: optional
Architecture: amd64
Installed-Size: ${installed_kb}
Maintainer: TavaresBugs <https://github.com/TavaresBugs/openditando>
Depends: libc6, libgcc-s1, libvulkan1, libwayland-client0, pipewire
Recommends: wl-clipboard
Description: Offline voice dictation desktop app (Rust + Rune)
 OpenDitando runs local speech recognition with a fast native Vulkan/Wayland UI,
 dictionary, history heatmap, model manager, and optional Omarchy bar plugin.
EOF

cat > "$root/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database /usr/share/applications || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
exit 0
EOF
chmod 755 "$root/DEBIAN/postinst"

if command -v dpkg-deb >/dev/null 2>&1; then
  dpkg-deb --build --root-owner-group "$root" "$out"
else
  # Pure ar + tar.gz fallback for non-Debian hosts (valid Debian binary format 2.0)
  printf '2.0\n' > "$work/debian-binary"
  tar -C "$root/DEBIAN" --owner=0 --group=0 -czf "$work/control.tar.gz" .
  tar -C "$root" --exclude='./DEBIAN' --owner=0 --group=0 -czf "$work/data.tar.gz" ./usr
  rm -f "$out"
  ar rcs "$out" "$work/debian-binary" "$work/control.tar.gz" "$work/data.tar.gz"
fi

echo "Built $out"

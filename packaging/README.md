# Packaging OpenDitando (Rune)

Three distribution targets are supported from the same staged layout:

1. **Arch Linux / Omarchy (`.pkg.tar.zst`)** — native `makepkg` package using [arch/PKGBUILD](arch/PKGBUILD).
   - Installs `/usr/bin/openditando`, `/usr/bin/ditando`, `/usr/bin/ditando-model`, `.desktop`, `.svg` icon, Hyprland snippet (`/usr/share/openditando/hypr/ditando.lua`), and Omarchy plugin (`/usr/share/openditando/plugin/`).
   - Install with: `sudo pacman -U openditando-rune-bin-*.pkg.tar.zst`
   - Enable bar plugin with: `/usr/share/openditando/install-plugin.sh`

2. **Omarchy plugin standalone (`openditando-omarchy-plugin-*.tar.gz`)**
   - Self-contained folder passing `omarchy plugin validate`.
   - Extract and run `./install-plugin.sh` (copies to `~/.config/omarchy/plugins/jhontavares.ditando/`, validates, rescans, and enables it).
   - Also works with `omarchy plugin add <git-url> --enable` when published in a dedicated repo whose root contains `manifest.json`.

3. **Debian / Ubuntu (`.deb`) and portable `.AppImage`**
   - Scripts: [deb/build-deb.sh](deb/build-deb.sh) and [appimage/build-appimage.sh](appimage/build-appimage.sh).
   - **Important compatibility note:** binaries compiled on rolling Arch Linux require the host's `glibc` (`2.43` on this dev machine), so distributable `.deb` and `.AppImage` builds **must** be compiled on an older baseline such as `ubuntu-24.04` (`glibc 2.39`) or `ubuntu-22.04` (`glibc 2.35`).
   - See [../.github/workflows/release.yml](../.github/workflows/release.yml) for the automated CI release workflow (requires switching `app-rune/Cargo.toml` from local `path = ...` Rune dependencies to `git = "https://github.com/anomalyco/rune", rev = "f5a03feb454ef6101b8ddb841319c0da6d119e48"` first).

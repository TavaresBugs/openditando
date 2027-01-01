<div align="center">

<img src="docs/images/logo.svg" alt="OpenDitando — offline voice dictation for Omarchy" width="680" />

[![Built with Rust](https://img.shields.io/badge/built%20with-Rust-orange?style=flat)](app-rune/Cargo.toml)
[![Runs on Omarchy](https://img.shields.io/badge/runs%20on-Omarchy-1a1b26?style=flat)](#quick-start)
[![Speech engine: TinyASR](https://img.shields.io/badge/speech%20engine-TinyASR-6E56CF?style=flat)](THIRD-PARTY.md)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue?style=flat)](LICENSE)

</div>

# OpenDitando

Press a shortcut, speak, and the text is typed where your cursor is. A small balloon shows your voice and the words as
they come. Speech is recognized on your processor: no account, no API key, and with the default engine your voice does
not leave the computer.

![The balloon at the bottom of the screen: a sound wave, then the dictated words appear, grey while being heard and white once written](docs/images/balloon.gif)

![Press the shortcut and speak, PipeWire records, the local engine writes each phrase, and the text goes to your cursor](docs/images/overview.svg)

One shortcut, text at your cursor. See [how it is built](#architecture).

## Quick start

Needs [Omarchy](https://omarchy.org) (Hyprland and its shell), PipeWire, a GPU with Vulkan for the window,
[Rust](https://rustup.rs) and `rsync`. Building also needs the development files of ALSA, Wayland, xkbcommon, Vulkan,
Fontconfig, FreeType and D-Bus.

```sh
git clone https://github.com/TavaresBugs/openditando
cd openditando
./install.sh
```

The script builds the engine and the app, installs them in `~/.local/bin`, adds the bar plugin, adds the shortcut to
your Hyprland bindings (keeping a backup) and restarts the Omarchy shell. If the shell does not answer, the plugin
files from before are put back. `./install.sh remove` takes it out again.

Then download a language once: open OpenDitando, go to **Models > TinyASR Languages** and press **Download**. Each
pack is 30 to 40 MB, plus 7 MB of voice and language detection the first time. After that it works offline: press
<kbd>Alt</kbd> + <kbd>Space</kbd> and speak.

## Features

| History and activity | Your words |
| :--- | :--- |
| ![Home page: words dictated in the last 12 months, a year heatmap and the history with search](docs/images/home.png) | ![Words page: names and terms with what the model tends to hear instead](docs/images/words.png) |
| **Models** | **Settings** |
| ![Models page: TinyASR in use, another local model, a local server found on the computer and a field to add one](docs/images/models.png) | ![Settings page: balloon position, language, window buttons, microphone, shortcut and history](docs/images/settings.png) |

## How to use

The shortcut can be changed in **Settings**. The window and the bar panel are in English or Portuguese (Brazil).

| Key or command | Does |
| :--- | :--- |
| <kbd>Alt</kbd> + <kbd>Space</kbd> | Starts dictating; again, stops and writes |
| <kbd>Enter</kbd> or the orange button | Stops and writes |
| <kbd>Esc</kbd> or ✕ | Discards everything |
| Broom button | Click erases the last phrase, holding it for 1 second erases all. Recording goes on |
| `omarchy-shell ditando toggle` | Same as the shortcut. Also `start`, `stop`, `erase`, `eraseAll`, `cancel`, `state`, `window` |
| `openditando settings` | Opens the window on a page: `home`, `words`, `models`, `settings` |
| `ditando download tinyasr-en-es-it-pt` | Downloads a language pack from the terminal (`ditando packs` lists them) |
| `ditando find-models` | Lists models and local servers already on this computer |

A pause of about one second ends a phrase. With more than one language enabled, each phrase is written in the language
it was spoken in.

[Use another model](docs/models.md) · [Teach it your words](docs/words.md) · [Packaging](packaging/README.md)

## Footprint

| What | Measured |
| :--- | :--- |
| Engine between dictations | Not running |
| Engine while listening, English and Portuguese | 66 MB (PSS) |
| Programs on disk | Engine 4 MB, model helper 5 MB, app 56 MB |
| Language packs | 38 packs covering 73 languages, 30 to 40 MB each |

Measured on one x86-64 Linux machine with release builds. The memory figure is with the models loaded and silence as
input; memory while transcribing speech and speed of recognition were not measured.

## Architecture

![The Omarchy plugin and the desktop app run the engine and share files on disk; the engine uses TinyASR packs and an optional model of your own](docs/images/architecture.svg)

| Concern | How | Decision |
| :--- | :--- | :--- |
| Idle cost | [The engine starts when you dictate](plugin/Service.qml) | Nothing stays loaded while you are not speaking |
| Live text | [Words are written as they come, and again at each pause](engine/src/phrases.rs) | You see it hearing you, and the final text uses the whole phrase |
| Languages | [Each phrase is checked for its language](engine/src/phrases.rs) | A model takes one language at a time, and people mix them |
| Your own model | [Writes the final text; TinyASR keeps the live one](engine/src/models.rs) | If it fails, you still get your sentence |
| Keyboard | [The balloon never takes focus](plugin/Balloon.qml) | The text has to go to the window you were in |
| Shortcut | [Enter and Esc are bound only while listening](hypr/ditando.lua) | The rest of the time they stay yours |
| Window | [Native Rust app on Rune, drawn with Vulkan](app-rune/src/main.rs) | One binary, no web view |

## License

[MIT](LICENSE). Third-party parts keep their own licenses, listed in [THIRD-PARTY.md](THIRD-PARTY.md): TinyASR
(Apache-2.0), transcribe.cpp (MIT), Inter (OFL-1.1) and the Liquid Glass recipe (MIT).

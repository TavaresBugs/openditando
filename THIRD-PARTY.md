# Third-Party Components

- **TinyASR** (`engine/vendor/tinyasr`)
  - Upstream: https://github.com/dkaraush/tinyasr
  - License: Apache-2.0

- **transcribe-cpp** (`engine/runner/Cargo.toml`, `engine/runner/src/main.rs`)
  - Upstream: https://github.com/handy-computer/transcribe.cpp (`transcribe-cpp` 0.6.0, used by Handy)
  - License: MIT
  - Notes: Used in the separate `ditando-model` helper binary to run GGUF and whisper.cpp `.bin` models; Whisper `.bin` header geometry check in `engine/src/discover.rs` mirrors `src/transcribe-bin-loader.cpp` from the same MIT-licensed library.

- **Inter** (`plugin/window/fonts/Inter-Regular.ttf`, `Inter-Medium.ttf`, `Inter-SemiBold.ttf`, `OFL-1.1.txt`)
  - Upstream: https://github.com/rsms/inter (v4.1)
  - License: SIL Open Font License 1.1 (OFL-1.1)

- **Liquid Glass React (shader math & material recipe)** (`plugin/window/shaders/liquid_glass.frag`, `plugin/window/shaders/liquid_glass.frag.qsb`, `plugin/window/UiGlass.qml`)
  - Upstream: https://github.com/bilalgursen/liquid-glass (`engine.ts`, `glass-surface.tsx`), derived squircle & material math from https://github.com/unzoid/liquid-glass (`corners.glsl`), Glass HQ, and ktiays (UiUi / IPR / Respring)
  - License: MIT

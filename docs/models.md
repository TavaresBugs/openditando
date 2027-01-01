# Using another model

TinyASR, made by Telegram, is what OpenDitando ships with, and it is enough to start. To add another model, open
OpenDitando on the **Models** page (or the bar panel, then Model). Each model is one JSON file in
`~/.config/ditando/models/`. You can give that file to someone else; remove the `key` first.

## Ask your agent

If you use a coding agent on this computer, it can set up and test a model for you: open
**Models > Copy Request for Agent** and paste it into the chat, or ask the agent to run `ditando guide`. As soon as it
adds the file to `~/.config/ditando/models/`, OpenDitando shows the model without reopening the window.

## See what is already on this computer

`ditando find-models` lists, as JSON, what is already available, without running anything heavy:

- local servers on common ports that speak the OpenAI format (`/v1/audio/transcriptions`), such as Speaches (`8000`),
  LocalAI (`8080`), `whisper-server` (`8080`/`8081`) and `whisper-asr-webservice` (`9000`);
- programs in `PATH` that transcribe (`whisper-cli`, `whisper-cpp`, `transcribe-cli`, `handy-transcribe`);
- model files (`.gguf` and whisper.cpp `.bin`) in the usual folders and in the Hugging Face cache.

Each item comes with a ready `recipe` that can be passed to `ditando add-model`.

## Recipe format

A recipe is a JSON object with a `name` and one of these modes.

**1. A local model file** (`.gguf` or whisper.cpp `.bin`; runs in the separate `ditando-model` helper, only when chosen):

```json
{ "name": "Whisper Tiny", "file": "~/models/whisper-tiny-Q4_K_M.gguf" }
```

**2. An HTTPS link to a model on Hugging Face** (downloads only the `.gguf` or `.bin` file and never runs anything from
it; `/blob/` links become `/resolve/`):

```json
{ "name": "Whisper Tiny", "url": "https://huggingface.co/handy-computer/whisper-tiny-gguf/resolve/main/whisper-tiny-Q4_K_M.gguf" }
```

**3. A local program** that gets the recording (WAV, 16 kHz, mono) in `{audio}` and the language in `{language}`, and
prints the text:

```json
{ "name": "Whisper", "run": "whisper-cli -m ~/ggml-base.bin -f {audio} -l {language} -nt -np" }
```

**4. A server with the OpenAI `/v1/audio/transcriptions` format** (`model` and `key` are optional; if `run` already has
a path, such as `/inference`, it is kept):

```json
{ "name": "My server", "run": "http://localhost:8000", "model": "whisper-1", "key": "" }
```

From the command line: `ditando add-model < recipe.json`, then `ditando models` and `ditando remove-model ID`.

## What to expect

- The chosen model writes the final text. The live text still comes from TinyASR.
- If the file cannot be read, the program is missing or the server is off, TinyASR writes the phrase and the balloon
  says why.
- A server outside this computer means your voice goes over the internet, and the panel says so.

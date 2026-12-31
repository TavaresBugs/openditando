//! Separate helper for running local GGUF and whisper.cpp `.bin` ASR models via `transcribe-cpp`.
//! Started by `ditando` only when a file-based model is chosen, so the main binary stays light.

use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, Write},
    path::Path,
    process::ExitCode,
};
use transcribe_cpp::{Error, Model, ModelOptions, Role, RunOptions, Session, SessionOptions, TimestampKind};

const DEFAULT_THREADS: i32 = 4;

fn main() -> ExitCode {
    transcribe_cpp::disable_logging();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["--probe", model] => probe(Path::new(model)),
        ["--serve", model] => serve(Path::new(model), DEFAULT_THREADS),
        ["--serve", model, "--threads", count] => {
            let threads = count.parse::<i32>().ok().filter(|&n| n > 0).unwrap_or(DEFAULT_THREADS);
            serve(Path::new(model), threads)
        }
        [model, audio] => one_shot(Path::new(model), Path::new(audio), ""),
        [model, audio, language] => one_shot(Path::new(model), Path::new(audio), language),
        _ => {
            eprintln!("ditando-model --probe MODEL\nditando-model --serve MODEL [--threads N]\nditando-model MODEL AUDIO.wav [LANGUAGE]");
            ExitCode::from(2)
        }
    }
}

fn send(value: Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{value}");
    let _ = out.flush();
}

fn classify_error(error: &Error) -> &'static str {
    match error {
        Error::ModelFileNotFound(_) | Error::ModelLoad(_) | Error::UnsupportedRole(_) => "model-file",
        _ => "model",
    }
}

fn load_asr_model(path: &Path, metadata_only: bool) -> Result<Model, (&'static str, String)> {
    transcribe_cpp::disable_logging();
    let options = ModelOptions { metadata_only, ..ModelOptions::default() };
    let model = Model::load_with(path, &options).map_err(|error| (classify_error(&error), error.to_string()))?;
    if !model.roles().contains(Role::Asr) {
        return Err(("model-file", "file is not a speech recognition model".into()));
    }
    Ok(model)
}

fn probe(path: &Path) -> ExitCode {
    match load_asr_model(path, true) {
        Ok(model) => {
            send(json!({ "ok": true, "arch": model.arch(), "variant": model.variant() }));
            ExitCode::SUCCESS
        }
        Err((code, error)) => {
            send(json!({ "ok": false, "code": code, "error": error }));
            ExitCode::FAILURE
        }
    }
}

fn serve(path: &Path, threads: i32) -> ExitCode {
    let model = match load_asr_model(path, false) {
        Ok(model) => model,
        Err((code, error)) => {
            send(json!({ "ok": false, "code": code, "error": error }));
            return ExitCode::FAILURE;
        }
    };
    let options = SessionOptions { n_threads: threads, ..SessionOptions::default() };
    let mut session = match model.session_with(&options) {
        Ok(session) => session,
        Err(error) => {
            send(json!({ "ok": false, "code": classify_error(&error), "error": error.to_string() }));
            return ExitCode::FAILURE;
        }
    };
    send(json!({ "ok": true, "ready": true }));

    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(request) = serde_json::from_str::<Value>(line) else {
            send(json!({ "ok": false, "code": "model", "error": "invalid request" }));
            continue;
        };
        let audio = request["audio"].as_str().unwrap_or_default();
        let language = request["language"].as_str().unwrap_or_default();
        match transcribe_file(&mut session, Path::new(audio), language) {
            Ok(text) => send(json!({ "ok": true, "text": text })),
            Err((code, error)) => send(json!({ "ok": false, "code": code, "error": error })),
        }
    }
    ExitCode::SUCCESS
}

fn one_shot(model_path: &Path, audio_path: &Path, language: &str) -> ExitCode {
    let model = match load_asr_model(model_path, false) {
        Ok(model) => model,
        Err((code, error)) => {
            eprintln!("{code}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let options = SessionOptions { n_threads: DEFAULT_THREADS, ..SessionOptions::default() };
    let mut session = match model.session_with(&options) {
        Ok(session) => session,
        Err(error) => {
            eprintln!("{}: {error}", classify_error(&error));
            return ExitCode::FAILURE;
        }
    };
    match transcribe_file(&mut session, audio_path, language) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err((code, error)) => {
            eprintln!("{code}: {error}");
            ExitCode::FAILURE
        }
    }
}

fn transcribe_file(session: &mut Session, audio_path: &Path, language: &str) -> Result<String, (&'static str, String)> {
    let pcm = read_wav(audio_path).map_err(|error| ("model", error))?;
    if pcm.is_empty() {
        return Ok(String::new());
    }
    let language = language.trim();
    let mut options = RunOptions {
        timestamps: TimestampKind::None,
        language: (!language.is_empty()).then(|| language.to_string()),
        ..RunOptions::default()
    };
    let result = match session.run(&pcm, &options) {
        Ok(transcript) => transcript,
        // Monolingual or language-agnostic models may reject an explicit language hint.
        Err(Error::Unsupported(_)) if options.language.is_some() => {
            options.language = None;
            session.run(&pcm, &options).map_err(|error| (classify_error(&error), error.to_string()))?
        }
        Err(error) => return Err((classify_error(&error), error.to_string())),
    };
    Ok(result.text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Reads a mono 16 kHz WAV file (16-bit PCM or 32-bit float) into normalized `[-1.0, 1.0]` samples.
fn read_wav(path: &Path) -> Result<Vec<f32>, String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    parse_wav(&bytes)
}

fn parse_wav(bytes: &[u8]) -> Result<Vec<f32>, String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }
    let (mut format, mut channels, mut bits) = (0u16, 0u16, 0u16);
    let mut data: Option<&[u8]> = None;
    let mut offset = 12;
    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()) as usize;
        let start = offset + 8;
        let end = start.saturating_add(size).min(bytes.len());
        let body = &bytes[start..end];
        if id == b"fmt " && body.len() >= 16 {
            format = u16::from_le_bytes([body[0], body[1]]);
            channels = u16::from_le_bytes([body[2], body[3]]);
            bits = u16::from_le_bytes([body[14], body[15]]);
        } else if id == b"data" {
            data = Some(body);
            break;
        }
        offset = start.saturating_add(size + (size & 1));
    }
    let Some(raw) = data else { return Err("WAV has no audio data".into()) };
    if channels == 0 {
        return Err("WAV has no format header".into());
    }
    let stride = channels as usize;
    match (format, bits) {
        (1, 16) => {
            let frames = raw.len() / (2 * stride);
            let mut out = Vec::with_capacity(frames);
            for frame in raw.chunks_exact(2 * stride) {
                let mut sum = 0.0f32;
                for ch in 0..stride {
                    let s = i16::from_le_bytes([frame[ch * 2], frame[ch * 2 + 1]]);
                    sum += s as f32 / 32768.0;
                }
                out.push(sum / stride as f32);
            }
            Ok(out)
        }
        (3, 32) => {
            let frames = raw.len() / (4 * stride);
            let mut out = Vec::with_capacity(frames);
            for frame in raw.chunks_exact(4 * stride) {
                let mut sum = 0.0f32;
                for ch in 0..stride {
                    let s = f32::from_le_bytes(frame[ch * 4..ch * 4 + 4].try_into().unwrap());
                    sum += s;
                }
                out.push(sum / stride as f32);
            }
            Ok(out)
        }
        _ => Err(format!("unsupported WAV format {format}/{bits}-bit")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_pcm16_wav(samples: &[i16]) -> Vec<u8> {
        let size = (samples.len() * 2) as u32;
        let mut bytes = Vec::with_capacity(44 + size as usize);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + size).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&16000u32.to_le_bytes());
        bytes.extend_from_slice(&32000u32.to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&size.to_le_bytes());
        for s in samples {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn parses_pcm16_wav() {
        let wav = make_pcm16_wav(&[0, 16384, -16384]);
        let pcm = parse_wav(&wav).unwrap();
        assert_eq!(pcm.len(), 3);
        assert!((pcm[0] - 0.0).abs() < 1e-6);
        assert!((pcm[1] - 0.5).abs() < 1e-4);
        assert!((pcm[2] + 0.5).abs() < 1e-4);
    }

    #[test]
    fn rejects_non_wav() {
        assert!(parse_wav(b"not a wav").is_err());
    }

    #[test]
    fn rejects_unreadable_model_file() {
        let dir = std::env::temp_dir().join(format!("ditando-model-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let fake = dir.join("fake.gguf");
        fs::write(&fake, b"this is not a real model").unwrap();
        let err = load_asr_model(&fake, true).unwrap_err();
        assert_eq!(err.0, "model-file");
        let _ = fs::remove_dir_all(&dir);
    }
}

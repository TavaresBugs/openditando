//! Finds what is already on this computer without running anything heavy:
//! local OpenAI-compatible audio servers on their usual ports (localhost only),
//! transcription programs in PATH, and ASR model files in usual folders.

use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{BufReader, Read, Seek, SeekFrom, Write},
    net::{SocketAddr, TcpStream},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::Duration,
};

/// Documented default ports for local OpenAI-audio-compatible servers:
/// - 8000: Speaches (faster-whisper-server), openedai-whisper, WhisperLive REST
/// - 8080: LocalAI, whisper-server (whisper.cpp)
/// - 8081: whisper-server alternate
/// - 9000: whisper-asr-webservice
const SERVER_PORTS: &[u16] = &[8000, 8080, 8081, 9000];
const CONNECT_TIMEOUT: Duration = Duration::from_millis(200);
const IO_TIMEOUT: Duration = Duration::from_millis(400);
const MAX_HTTP_BYTES: u64 = 256 * 1024;
const MAX_GGUF_KV_SCAN: u64 = 256;

/// ASR architectures supported by `transcribe.cpp` 0.6 (`general.architecture` in GGUF).
pub const ASR_ARCHS: &[&str] = &[
    "whisper",
    "parakeet",
    "cohere",
    "cohere_v2",
    "canary",
    "canary_qwen",
    "qwen3_asr",
    "voxtral",
    "voxtral_realtime",
    "moonshine",
    "moonshine_streaming",
    "sensevoice",
    "funasr_nano",
    "gigaam",
    "granite",
    "granite_nar",
    "granite5_ctc",
    "medasr",
    "moss",
    "sava",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelFileInfo {
    pub format: &'static str,
    pub arch: String,
}

struct FoundFile {
    name: String,
    path: PathBuf,
    info: ModelFileInfo,
    bytes: u64,
}

/// Checks whether a file on disk is a GGUF ASR model or a whisper.cpp GGML `.bin` model,
/// reading only the header.
pub fn inspect_model_file(path: &Path) -> Option<ModelFileInfo> {
    let file = File::open(path).ok()?;
    let mut reader = BufReader::new(file);
    let mut magic = [0u8; 4];
    reader.read_exact(&mut magic).ok()?;
    if &magic == b"GGUF" {
        let arch = read_gguf_arch(&mut reader)?;
        ASR_ARCHS.contains(&arch.as_str()).then_some(ModelFileInfo { format: "gguf", arch })
    } else if u32::from_le_bytes(magic) == 0x6767_6d6c {
        looks_like_whisper_bin(&mut reader)
            .then(|| ModelFileInfo { format: "ggml", arch: "whisper".to_string() })
    } else {
        None
    }
}

fn read_u32(r: &mut impl Read) -> Option<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).ok()?;
    Some(u32::from_le_bytes(b))
}

fn read_i32(r: &mut impl Read) -> Option<i32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).ok()?;
    Some(i32::from_le_bytes(b))
}

fn read_u64(r: &mut impl Read) -> Option<u64> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b).ok()?;
    Some(u64::from_le_bytes(b))
}

fn read_gguf_string(r: &mut impl Read, max_len: u64) -> Option<String> {
    let len = read_u64(r)?;
    if len > max_len {
        return None;
    }
    let mut buf = vec![0u8; len as usize];
    r.read_exact(&mut buf).ok()?;
    String::from_utf8(buf).ok()
}

fn gguf_scalar_size(kind: u32) -> Option<u64> {
    match kind {
        0 | 1 | 7 => Some(1),
        2 | 3 => Some(2),
        4 | 5 | 6 => Some(4),
        10 | 11 | 12 => Some(8),
        _ => None,
    }
}

fn skip_gguf_value<R: Read + Seek>(r: &mut R, kind: u32) -> Option<()> {
    if let Some(size) = gguf_scalar_size(kind) {
        r.seek(SeekFrom::Current(size as i64)).ok()?;
        return Some(());
    }
    match kind {
        8 => {
            let len = read_u64(r)?;
            r.seek(SeekFrom::Current(i64::try_from(len).ok()?)).ok()?;
            Some(())
        }
        9 => {
            let elem_kind = read_u32(r)?;
            let count = read_u64(r)?;
            if let Some(size) = gguf_scalar_size(elem_kind) {
                let total = count.checked_mul(size)?;
                r.seek(SeekFrom::Current(i64::try_from(total).ok()?)).ok()?;
                Some(())
            } else if elem_kind == 8 && count <= 1024 {
                for _ in 0..count {
                    skip_gguf_value(r, 8)?;
                }
                Some(())
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Reads `general.architecture` from a GGUF v2/v3 header without loading tensor weights.
fn read_gguf_arch<R: Read + Seek>(r: &mut R) -> Option<String> {
    let version = read_u32(r)?;
    if version != 2 && version != 3 {
        return None;
    }
    let _tensor_count = read_u64(r)?;
    let kv_count = read_u64(r)?;
    for _ in 0..kv_count.min(MAX_GGUF_KV_SCAN) {
        let key = read_gguf_string(r, 4096)?;
        let kind = read_u32(r)?;
        if key == "general.architecture" {
            return if kind == 8 { read_gguf_string(r, 128) } else { None };
        }
        skip_gguf_value(r, kind)?;
    }
    None
}

/// Mirrors the Whisper geometry check in `transcribe.cpp` (`transcribe-bin-loader.cpp`) so
/// non-Whisper GGML files such as Silero VAD are not mistaken for ASR models.
fn looks_like_whisper_bin(r: &mut impl Read) -> bool {
    let mut hp = [0i32; 11];
    for slot in &mut hp {
        let Some(val) = read_i32(r) else { return false };
        *slot = val;
    }
    let [n_vocab, _n_audio_ctx, n_audio_state, n_audio_head, n_audio_layer, _n_text_ctx, n_text_state, n_text_head, n_text_layer, n_mels, _ftype] = hp;
    (1..=64).contains(&n_audio_layer)
        && (1..=64).contains(&n_text_layer)
        && (n_mels == 80 || n_mels == 128)
        && matches!(n_vocab, 51864..=51866)
        && n_audio_state > 0
        && n_audio_head > 0
        && n_text_state > 0
        && n_text_head > 0
}

/// Lists local servers, ASR model files, and transcription programs found on this computer.
pub fn find_all() -> Value {
    let mut found = Vec::new();

    for server in probe_servers(SERVER_PORTS) {
        found.push(server);
    }

    let files = find_model_files(&default_model_dirs(), &default_hf_hub_dirs());
    for file in &files {
        let mb = (file.bytes as f64 / 1_000_000.0).round().max(1.0) as u64;
        found.push(json!({
            "kind": "file",
            "name": file.name,
            "detail": format!("{} · {} MB", file.info.arch, mb),
            "recipe": {
                "name": file.name,
                "file": file.path.to_string_lossy(),
            }
        }));
    }

    let path_env = std::env::var("PATH").unwrap_or_default();
    for program in find_programs(&path_env, &files) {
        found.push(program);
    }

    json!(found)
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from).filter(|path| !path.as_os_str().is_empty())
}

fn xdg_dir(env: &str, fallback_suffix: &str) -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(env).map(PathBuf::from).filter(|path| path.is_absolute()) {
        return Some(dir);
    }
    home_dir().map(|home| home.join(fallback_suffix))
}

fn default_model_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(data) = xdg_dir("XDG_DATA_HOME", ".local/share") {
        dirs.push(data.join("ditando/models/files"));
        dirs.push(data.join("whisper.cpp"));
        dirs.push(data.join("whisper"));
        dirs.push(data.join("pywhispercpp/models"));
    }
    if let Some(cache) = xdg_dir("XDG_CACHE_HOME", ".cache") {
        dirs.push(cache.join("whisper.cpp"));
        dirs.push(cache.join("whisper"));
    }
    if let Some(home) = home_dir() {
        dirs.push(home.join("models"));
    }
    dirs.push(PathBuf::from("/usr/share/whisper.cpp"));
    dirs.push(PathBuf::from("/usr/share/whisper"));
    dirs
}

fn default_hf_hub_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(hf) = std::env::var_os("HF_HOME").map(PathBuf::from).filter(|p| !p.as_os_str().is_empty()) {
        dirs.push(hf.join("hub"));
    }
    if let Some(cache) = xdg_dir("XDG_CACHE_HOME", ".cache") {
        let hub = cache.join("huggingface/hub");
        if !dirs.contains(&hub) {
            dirs.push(hub);
        }
    }
    dirs
}

fn find_model_files(dirs: &[PathBuf], hf_hubs: &[PathBuf]) -> Vec<FoundFile> {
    let mut seen = HashSet::new();
    let mut results = Vec::new();

    for dir in dirs {
        scan_dir(dir, 2, &mut seen, &mut results);
    }
    for hub in hf_hubs {
        scan_hf_hub(hub, &mut seen, &mut results);
    }

    results.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    results
}

fn scan_dir(dir: &Path, depth: usize, seen: &mut HashSet<PathBuf>, out: &mut Vec<FoundFile>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if name.to_str().is_some_and(|s| s.starts_with('.')) {
            continue;
        }
        let Ok(meta) = fs::metadata(&path) else { continue };
        if meta.is_dir() {
            if depth > 0 {
                scan_dir(&path, depth - 1, seen, out);
            }
        } else if meta.is_file() {
            consider_model_file(&path, meta.len(), seen, out);
        }
    }
}

/// Scans Hugging Face cache (`models--*/snapshots/*/`), keeping snapshot filenames while
/// deduplicating against the canonical blob path.
fn scan_hf_hub(hub: &Path, seen: &mut HashSet<PathBuf>, out: &mut Vec<FoundFile>) {
    let Ok(repos) = fs::read_dir(hub) else { return };
    for repo in repos.flatten() {
        let repo_name = repo.file_name();
        if !repo_name.to_str().is_some_and(|s| s.starts_with("models--")) {
            continue;
        }
        let snapshots = repo.path().join("snapshots");
        let Ok(revs) = fs::read_dir(snapshots) else { continue };
        for rev in revs.flatten() {
            scan_dir(&rev.path(), 1, seen, out);
        }
    }
}

fn consider_model_file(path: &Path, bytes: u64, seen: &mut HashSet<PathBuf>, out: &mut Vec<FoundFile>) {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    if ext != "gguf" && ext != "bin" {
        return;
    }
    let key = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if seen.contains(&key) {
        return;
    }
    let Some(info) = inspect_model_file(path) else { return };
    seen.insert(key);
    let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("model").to_string();
    out.push(FoundFile { name, path: path.to_path_buf(), info, bytes });
}

fn quote_arg(path: &Path) -> String {
    let text = path.to_string_lossy();
    if text.chars().any(char::is_whitespace) {
        format!("'{}'", text.replace('\'', ""))
    } else {
        text.into_owned()
    }
}

fn is_executable_file(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && (meta.permissions().mode() & 0o111 != 0))
}

fn find_in_path(path_env: &str, binary: &str) -> Option<PathBuf> {
    for dir in std::env::split_paths(path_env) {
        let candidate = dir.join(binary);
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn find_programs(path_env: &str, files: &[FoundFile]) -> Vec<Value> {
    let whisper_bin = files.iter().find(|file| file.info.format == "ggml");
    let any_model = files.first();
    let mut found = Vec::new();

    for binary in ["whisper-cli", "whisper-cpp"] {
        if let Some(full) = find_in_path(path_env, binary) {
            let model_arg = whisper_bin.map_or_else(|| "~/ggml-base.bin".to_string(), |f| quote_arg(&f.path));
            let name = match whisper_bin {
                Some(file) => format!("{binary} ({})", file.name),
                None => binary.to_string(),
            };
            found.push(json!({
                "kind": "program",
                "name": name,
                "detail": full.to_string_lossy(),
                "recipe": {
                    "name": name,
                    "run": format!("{binary} -m {model_arg} -f {{audio}} -l {{language}} -nt -np"),
                }
            }));
        }
    }

    if let Some(full) = find_in_path(path_env, "transcribe-cli") {
        let model_arg = any_model.map_or_else(|| "~/model.gguf".to_string(), |f| quote_arg(&f.path));
        let name = match any_model {
            Some(file) => format!("transcribe-cli ({})", file.name),
            None => "transcribe-cli".to_string(),
        };
        found.push(json!({
            "kind": "program",
            "name": name,
            "detail": full.to_string_lossy(),
            "recipe": {
                "name": name,
                "run": format!("transcribe-cli -m {model_arg} -l {{language}} {{audio}}"),
            }
        }));
    }

    if let Some(full) = find_in_path(path_env, "handy-transcribe") {
        found.push(json!({
            "kind": "program",
            "name": "handy-transcribe",
            "detail": full.to_string_lossy(),
            "recipe": {
                "name": "handy-transcribe",
                "run": "handy-transcribe {audio}",
            }
        }));
    }

    found
}

struct HttpResponse {
    status: u16,
    headers: String,
    body: String,
}

fn http_get(port: u16, path: &str) -> Option<HttpResponse> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT).ok()?;
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    let request = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).ok()?;

    let mut raw = Vec::new();
    let _ = stream.take(MAX_HTTP_BYTES).read_to_end(&mut raw);
    let text = String::from_utf8_lossy(&raw);
    let (head, body) = text.split_once("\r\n\r\n").or_else(|| text.split_once("\n\n"))?;
    let status = head.lines().next()?.split_whitespace().nth(1)?.parse::<u16>().ok()?;
    let body = if head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        decode_chunked(body)
    } else {
        body.to_string()
    };
    Some(HttpResponse { status, headers: head.to_string(), body })
}

fn decode_chunked(raw: &str) -> String {
    let mut out = String::new();
    let mut rest = raw;
    loop {
        let Some((size_line, after)) = rest.split_once("\r\n") else { break };
        let hex = size_line.split(';').next().unwrap_or_default().trim();
        let Ok(size) = usize::from_str_radix(hex, 16) else { break };
        if size == 0 || after.len() < size {
            break;
        }
        out.push_str(&after[..size]);
        rest = after[size..].strip_prefix("\r\n").unwrap_or(&after[size..]);
    }
    out
}

fn probe_servers(ports: &[u16]) -> Vec<Value> {
    ports.iter().filter_map(|&port| probe_server(port)).collect()
}

fn probe_server(port: u16) -> Option<Value> {
    // Fast port check: localhost refuses immediately when nothing listens.
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT).ok()?;

    let base = format!("http://127.0.0.1:{port}");

    // 1. FastAPI / OpenAPI servers (Speaches, faster-whisper-server, whisper-asr-webservice, openedai-whisper).
    if let Some(resp) = http_get(port, "/openapi.json").filter(|r| r.status == 200) {
        if let Ok(doc) = serde_json::from_str::<Value>(&resp.body) {
            if doc["paths"]["/v1/audio/transcriptions"].is_object() {
                let title = doc["info"]["title"].as_str().unwrap_or("").trim();
                let label = if title.is_empty() { "Local server" } else { title };
                let model = first_audio_model(port).unwrap_or_else(|| "whisper-1".to_string());
                let name = format!("{label} (:{port})");
                return Some(json!({
                    "kind": "server",
                    "name": name,
                    "detail": base,
                    "recipe": { "name": name, "run": base, "model": model }
                }));
            }
        }
    }

    // 2. OpenAI-compatible audio endpoint (LocalAI, whisper-server with --inference-path /v1/audio/transcriptions).
    if let Some(resp) = http_get(port, "/v1/audio/transcriptions") {
        if matches!(resp.status, 405 | 400 | 422) {
            let allow_post = resp
                .headers
                .lines()
                .any(|line| line.to_ascii_lowercase().starts_with("allow:") && line.to_ascii_uppercase().contains("POST"));
            let models_resp = http_get(port, "/v1/models").filter(|r| r.status == 200);
            let has_models = models_resp
                .as_ref()
                .and_then(|r| serde_json::from_str::<Value>(&r.body).ok())
                .is_some_and(|v| v["data"].is_array());
            let has_readyz = http_get(port, "/readyz").is_some_and(|r| r.status == 200);
            let has_health = http_get(port, "/health").is_some_and(|r| r.status == 200);

            if allow_post || has_models || has_readyz || has_health {
                let label = if has_readyz {
                    "LocalAI"
                } else if is_whisper_cpp_root(port) {
                    "whisper-server"
                } else {
                    "Local server"
                };
                let model = models_resp
                    .as_ref()
                    .and_then(|r| pick_audio_model(&r.body))
                    .unwrap_or_else(|| "whisper-1".to_string());
                let name = format!("{label} (:{port})");
                return Some(json!({
                    "kind": "server",
                    "name": name,
                    "detail": base,
                    "recipe": { "name": name, "run": base, "model": model }
                }));
            }
        }
    }

    // 3. Default whisper.cpp `whisper-server` listening on `/inference`.
    if is_whisper_cpp_root(port) {
        if let Some(resp) = http_get(port, "/inference") {
            if matches!(resp.status, 400 | 405 | 501) {
                let url = format!("{base}/inference");
                let name = format!("whisper-server (:{port})");
                return Some(json!({
                    "kind": "server",
                    "name": name,
                    "detail": url,
                    "recipe": { "name": name, "run": url }
                }));
            }
        }
    }

    None
}

fn is_whisper_cpp_root(port: u16) -> bool {
    http_get(port, "/")
        .filter(|r| r.status == 200)
        .is_some_and(|r| r.body.to_ascii_lowercase().contains("whisper.cpp"))
}

fn first_audio_model(port: u16) -> Option<String> {
    let resp = http_get(port, "/v1/models").filter(|r| r.status == 200)?;
    pick_audio_model(&resp.body)
}

fn pick_audio_model(body: &str) -> Option<String> {
    let doc: Value = serde_json::from_str(body).ok()?;
    let ids: Vec<&str> = doc["data"]
        .as_array()?
        .iter()
        .filter_map(|item| item["id"].as_str())
        .filter(|id| !id.is_empty())
        .collect();
    let hints = ["whisper", "parakeet", "asr", "stt", "sensevoice", "moonshine", "canary"];
    ids.iter()
        .find(|id| {
            let lower = id.to_ascii_lowercase();
            hints.iter().any(|hint| lower.contains(hint))
        })
        .or_else(|| ids.first())
        .map(|id| (*id).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{net::TcpListener, thread};

    fn make_gguf_header(arch: &str) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"GGUF");
        bytes.extend_from_slice(&3u32.to_le_bytes()); // version 3
        bytes.extend_from_slice(&0u64.to_le_bytes()); // tensor_count
        bytes.extend_from_slice(&1u64.to_le_bytes()); // kv_count
        let key = b"general.architecture";
        bytes.extend_from_slice(&(key.len() as u64).to_le_bytes());
        bytes.extend_from_slice(key);
        bytes.extend_from_slice(&8u32.to_le_bytes()); // string
        bytes.extend_from_slice(&(arch.len() as u64).to_le_bytes());
        bytes.extend_from_slice(arch.as_bytes());
        bytes
    }

    fn make_whisper_bin_header() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&0x6767_6d6cu32.to_le_bytes());
        let hp: [i32; 11] = [51865, 1500, 384, 6, 4, 448, 384, 6, 4, 80, 1];
        for v in hp {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn inspects_asr_gguf_and_rejects_llm_gguf() {
        let dir = std::env::temp_dir().join(format!("ditando-discover-gguf-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);

        let whisper = dir.join("whisper-tiny.gguf");
        fs::write(&whisper, make_gguf_header("whisper")).unwrap();
        assert_eq!(
            inspect_model_file(&whisper),
            Some(ModelFileInfo { format: "gguf", arch: "whisper".into() })
        );

        let parakeet = dir.join("parakeet.gguf");
        fs::write(&parakeet, make_gguf_header("parakeet")).unwrap();
        assert_eq!(
            inspect_model_file(&parakeet),
            Some(ModelFileInfo { format: "gguf", arch: "parakeet".into() })
        );

        let llm = dir.join("llama-3.gguf");
        fs::write(&llm, make_gguf_header("llama")).unwrap();
        assert_eq!(inspect_model_file(&llm), None);

        let vad = dir.join("silero.gguf");
        fs::write(&vad, make_gguf_header("silero_vad")).unwrap();
        assert_eq!(inspect_model_file(&vad), None);

        let junk = dir.join("notes.gguf");
        fs::write(&junk, b"hello world").unwrap();
        assert_eq!(inspect_model_file(&junk), None);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn inspects_whisper_bin_and_rejects_other_ggml_bin() {
        let dir = std::env::temp_dir().join(format!("ditando-discover-bin-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);

        let good = dir.join("ggml-tiny.bin");
        fs::write(&good, make_whisper_bin_header()).unwrap();
        assert_eq!(
            inspect_model_file(&good),
            Some(ModelFileInfo { format: "ggml", arch: "whisper".into() })
        );

        // Silero VAD-like ggml header with invalid whisper geometry.
        let mut bad_bytes = Vec::new();
        bad_bytes.extend_from_slice(&0x6767_6d6cu32.to_le_bytes());
        for v in [100i32, 0, 0, 0, 131072, 0, 0, 0, 0, 8454144, 0] {
            bad_bytes.extend_from_slice(&v.to_le_bytes());
        }
        let bad = dir.join("silero_vad.bin");
        fs::write(&bad, bad_bytes).unwrap();
        assert_eq!(inspect_model_file(&bad), None);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn finds_files_and_programs_with_ready_recipes() {
        let dir = std::env::temp_dir().join(format!("ditando-discover-scan-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let models_dir = dir.join("whisper");
        let hf_snap = dir.join("hf/models--handy-computer--whisper-tiny-gguf/snapshots/abc123");
        let bin_dir = dir.join("bin");
        fs::create_dir_all(&models_dir).unwrap();
        fs::create_dir_all(&hf_snap).unwrap();
        fs::create_dir_all(&bin_dir).unwrap();

        let bin_model = models_dir.join("ggml-tiny.bin");
        fs::write(&bin_model, make_whisper_bin_header()).unwrap();
        fs::write(hf_snap.join("whisper-tiny-Q4_K_M.gguf"), make_gguf_header("whisper")).unwrap();
        fs::write(hf_snap.join("llama-3.gguf"), make_gguf_header("llama")).unwrap();

        let whisper_cli = bin_dir.join("whisper-cli");
        fs::write(&whisper_cli, b"#!/bin/sh\n").unwrap();
        fs::set_permissions(&whisper_cli, fs::Permissions::from_mode(0o755)).unwrap();

        let files = find_model_files(&[models_dir], &[dir.join("hf")]);
        assert_eq!(files.len(), 2);
        assert!(files.iter().any(|f| f.name == "ggml-tiny"));
        assert!(files.iter().any(|f| f.name == "whisper-tiny-Q4_K_M"));

        let programs = find_programs(bin_dir.to_str().unwrap(), &files);
        assert_eq!(programs.len(), 1);
        let run = programs[0]["recipe"]["run"].as_str().unwrap();
        assert!(run.starts_with("whisper-cli -m "));
        assert!(run.contains("ggml-tiny.bin"));
        assert!(run.contains("{audio}"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn probes_mock_openai_audio_server_on_localhost() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            for _ in 0..4 {
                let Ok((mut stream, _)) = listener.accept() else { break };
                let mut buf = [0u8; 1024];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req.split_whitespace().nth(1).unwrap_or("/");
                let resp = match path {
                    "/openapi.json" => {
                        let body = r#"{"info":{"title":"Speaches"},"paths":{"/v1/audio/transcriptions":{}}}"#;
                        format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}", body.len(), body)
                    }
                    "/v1/models" => {
                        let body = r#"{"object":"list","data":[{"id":"Systran/faster-whisper-small"}]}"#;
                        format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}", body.len(), body)
                    }
                    _ => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_string(),
                };
                let _ = stream.write_all(resp.as_bytes());
            }
        });

        let found = probe_server(port).expect("should detect Speaches server");
        assert_eq!(found["kind"], "server");
        assert_eq!(found["recipe"]["run"], format!("http://127.0.0.1:{port}"));
        assert_eq!(found["recipe"]["model"], "Systran/faster-whisper-small");
        drop(handle);
    }

    #[test]
    fn ignores_non_audio_http_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            for _ in 0..6 {
                let Ok((mut stream, _)) = listener.accept() else { break };
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
            }
        });

        assert!(probe_server(port).is_none());
        drop(handle);
    }

    #[test]
    fn probes_mock_localai_and_whisper_server_on_localhost() {
        // LocalAI style: 405 on /v1/audio/transcriptions, 200 on /v1/models and /readyz.
        let localai = TcpListener::bind("127.0.0.1:0").unwrap();
        let localai_port = localai.local_addr().unwrap().port();
        let h1 = thread::spawn(move || {
            for _ in 0..8 {
                let Ok((mut stream, _)) = localai.accept() else { break };
                let mut buf = [0u8; 1024];
                let n = stream.read(&mut buf).unwrap_or(0);
                let path = String::from_utf8_lossy(&buf[..n]).split_whitespace().nth(1).unwrap_or("/").to_string();
                let resp = match path.as_str() {
                    "/v1/audio/transcriptions" => "HTTP/1.1 405 Method Not Allowed\r\nAllow: POST\r\nContent-Length: 0\r\n\r\n".into(),
                    "/v1/models" => {
                        let b = r#"{"object":"list","data":[{"id":"whisper-1"}]}"#;
                        format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}", b.len(), b)
                    }
                    "/readyz" => "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok".into(),
                    _ => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".into(),
                };
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        let found = probe_server(localai_port).expect("should detect LocalAI");
        assert!(found["name"].as_str().unwrap().starts_with("LocalAI"));
        assert_eq!(found["recipe"]["run"], format!("http://127.0.0.1:{localai_port}"));
        assert_eq!(found["recipe"]["model"], "whisper-1");
        drop(h1);

        // whisper.cpp whisper-server default: /inference + HTML root mentioning whisper.cpp.
        let whisper = TcpListener::bind("127.0.0.1:0").unwrap();
        let whisper_port = whisper.local_addr().unwrap().port();
        let h2 = thread::spawn(move || {
            for _ in 0..8 {
                let Ok((mut stream, _)) = whisper.accept() else { break };
                let mut buf = [0u8; 1024];
                let n = stream.read(&mut buf).unwrap_or(0);
                let path = String::from_utf8_lossy(&buf[..n]).split_whitespace().nth(1).unwrap_or("/").to_string();
                let resp = match path.as_str() {
                    "/" => {
                        let b = "<html><title>whisper.cpp server</title></html>";
                        format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}", b.len(), b)
                    }
                    "/inference" => "HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\n\r\n".into(),
                    _ => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".into(),
                };
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        let found = probe_server(whisper_port).expect("should detect whisper-server");
        assert!(found["name"].as_str().unwrap().starts_with("whisper-server"));
        assert_eq!(found["recipe"]["run"], format!("http://127.0.0.1:{whisper_port}/inference"));
        drop(h2);
    }
}

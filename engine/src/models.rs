//! Models other than TinyASR. Each is a small JSON file in `~/.config/ditando/models`, so a recipe
//! can be passed on:
//! - a local GGUF or whisper.cpp `.bin` model file (run by the separate `ditando-model` helper)
//! - an HTTPS link to a model file on Hugging Face (downloaded locally, never executed)
//! - a program that is given a recording and prints the text
//! - a server that speaks the usual `/v1/audio/transcriptions`

use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{ChildStdin, Command, Stdio},
    sync::{
        Arc, Condvar, Mutex,
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[cfg(target_os = "linux")]
use std::os::unix::process::CommandExt;

use crate::{
    catalog::{Catalog, entry_json},
    discover,
    download::{self, Control, Options, Outcome, Progress},
    packs,
    phrases::SAMPLE_RATE,
};

/// Longer than this for one phrase and it is taken as stuck.
const PATIENCE: Duration = Duration::from_secs(60);
const LONGEST_ANSWER: u64 = 1 << 20;

#[derive(Debug, PartialEq, Eq)]
pub enum AddOutcome {
    Added(String),
    Paused { bytes: u64, total: u64 },
    Cancelled,
}

pub struct Model {
    run: String,
    file: String,
    model: String,
    key: String,
    patience: Duration,
    helper: Arc<HelperSlot>,
}

struct HelperSlot {
    state: Mutex<HelperState>,
    ready: Condvar,
    pid: Mutex<Option<u32>>,
}

impl HelperSlot {
    fn new() -> Self {
        Self { state: Mutex::new(HelperState::Idle), ready: Condvar::new(), pid: Mutex::new(None) }
    }
}

enum HelperState {
    Idle,
    Starting,
    Ready(Helper),
    Busy,
    Failed(String),
    Closed,
}

struct Helper {
    stdin: Option<ChildStdin>,
    lines: Receiver<Option<String>>,
    pid: u32,
    slot: Arc<HelperSlot>,
    reaper: Option<thread::JoinHandle<()>>,
}

impl Drop for Helper {
    fn drop(&mut self) {
        // Closing stdin lets `ditando-model --serve` exit cleanly on its own.
        self.stdin.take();
        let deadline = Instant::now() + Duration::from_millis(200);
        while Instant::now() < deadline {
            if self.reaper.as_ref().is_some_and(thread::JoinHandle::is_finished) {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        if self.reaper.as_ref().is_some_and(|h| !h.is_finished()) {
            kill_raw_pid(self.pid);
        }
        if let Some(handle) = self.reaper.take() {
            let _ = handle.join();
        }
        let mut stored = self.slot.pid.lock().unwrap_or_else(|e| e.into_inner());
        if *stored == Some(self.pid) {
            *stored = None;
        }
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        self.close();
    }
}

enum RunError {
    NotFound,
    Exit,
    Timeout,
    Other,
}

pub fn config() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|path| path.is_absolute());
    config.unwrap_or_else(|| home.join(".config")).join("ditando")
}

fn folder() -> PathBuf {
    config().join("models")
}

pub fn files_folder() -> PathBuf {
    packs::folder().join("files")
}

fn path_in(recipes_folder: &Path, id: &str) -> Result<PathBuf, String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if id.is_empty() || !id.chars().all(plain) {
        return Err("unknown model".into());
    }
    Ok(recipes_folder.join(format!("{id}.json")))
}

fn path_of(id: &str) -> Result<PathBuf, String> {
    path_in(&folder(), id)
}

fn read(path: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().trim().to_string()
}

fn is_server(run: &str) -> bool {
    run.starts_with("http://") || run.starts_with("https://")
}

fn has_model_extension(path: &str) -> bool {
    let clean = path.split(['?', '#']).next().unwrap_or(path);
    let lower = clean.to_ascii_lowercase();
    lower.ends_with(".gguf") || lower.ends_with(".bin")
}

fn expand_home(raw: &str) -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    if let Some(rest) = raw.strip_prefix("~/") {
        PathBuf::from(home).join(rest)
    } else {
        PathBuf::from(raw)
    }
}

/// Validates and normalizes a model file link (never executes anything; `.gguf` or `.bin` only).
/// HTTPS is mandatory in production; `allow_localhost_http` is only for local tests.
/// Converts Hugging Face `/blob/` browser links to `/resolve/` download links.
pub fn parse_model_url(raw: &str, allow_localhost_http: bool) -> Result<(String, String), String> {
    let raw = raw.trim();
    let (scheme, rest) = if let Some(rest) = raw.strip_prefix("https://") {
        ("https", rest)
    } else if allow_localhost_http && let Some(rest) = raw.strip_prefix("http://") {
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let host_name = if host.starts_with('[') {
            host.split(']').next().map(|h| format!("{h}]")).unwrap_or_default()
        } else {
            host.split(':').next().unwrap_or_default().to_string()
        };
        if matches!(host_name.as_str(), "localhost" | "127.0.0.1" | "[::1]") && !host.contains('@') {
            ("http", rest)
        } else {
            return Err("https-only".into());
        }
    } else {
        return Err("https-only".into());
    };

    if rest.is_empty() || raw.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("not-model-link".into());
    }
    let (host, path_and_query) = rest.split_once('/').ok_or("not-model-link")?;
    let host_lower = host.to_ascii_lowercase();
    if host_lower.is_empty() || host_lower.contains('@') {
        return Err("not-model-link".into());
    }
    let path_only = path_and_query.split(['?', '#']).next().unwrap_or_default();
    if path_only.split('/').any(|part| part == "..") {
        return Err("not-model-link".into());
    }
    let file_part = path_only.rsplit('/').next().unwrap_or_default();
    if !has_model_extension(file_part) || file_part.len() <= 4 {
        return Err("not-model-link".into());
    }
    let safe_name: String = file_part
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '-' })
        .collect();
    if safe_name.starts_with('.') || !has_model_extension(&safe_name) {
        return Err("not-model-link".into());
    }

    let normalized = if scheme == "https" && (host_lower == "huggingface.co" || host_lower == "hf.co") {
        let fixed_path = normalize_hf_path(path_and_query);
        format!("https://huggingface.co/{fixed_path}")
    } else {
        raw.to_string()
    };
    Ok((normalized, safe_name))
}

fn normalize_hf_path(path: &str) -> String {
    let parts: Vec<&str> = path.splitn(4, '/').collect();
    if parts.len() == 4 && parts[2] == "blob" {
        format!("{}/{}/resolve/{}", parts[0], parts[1], parts[3])
    } else {
        path.to_string()
    }
}

/// Downloads a model file using the resumable native downloader (`download.rs`):
/// keeps `.part` on pause or failure, resumes from offset, checks `x-linked-etag` SHA-256
/// when Hugging Face provides one, and always checks size plus readable ASR model header.
pub fn download_model_file(
    url: &str,
    destination: &Path,
    control: &Control,
    options: &Options,
    progress: impl FnMut(Progress),
) -> Result<Outcome, String> {
    download::fetch_url(
        url,
        destination,
        control,
        options,
        |part| discover::inspect_model_file(part).map(|_| ()).ok_or_else(|| "model-file".to_string()),
        progress,
    )
}

/// Whether the voice stays in this computer.
fn is_here(run: &str) -> bool {
    let Some((_, rest)) = run.split_once("://").filter(|_| is_server(run)) else { return true };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = host.rsplit('@').next().unwrap_or_default();
    let name = if host.starts_with('[') { host.split(']').next().unwrap_or_default() } else { host.split(':').next().unwrap_or_default() };
    matches!(name, "localhost" | "127.0.0.1" | "[::1")
}

/// The recipes (without their keys) and any downloadable models from the catalog, each with state.
pub fn all() -> Value {
    all_with(&Catalog::embedded(), &packs::folder(), &folder())
}

pub fn all_with(catalog: &Catalog, data_folder: &Path, recipes_folder: &Path) -> Value {
    let mut models: Vec<Value> = catalog.models().map(|entry| entry_json(entry, data_folder)).collect();
    let files = fs::read_dir(recipes_folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut recipes: Vec<Value> = files
        .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
        .filter_map(|path| {
            let id = path.file_stem()?.to_str()?.to_string();
            path_in(recipes_folder, &id).ok()?;
            let recipe = read(&path)?;
            let run = text(&recipe, "run");
            let file = text(&recipe, "file");
            let name = Some(text(&recipe, "name")).filter(|name| !name.is_empty()).unwrap_or(id.clone());
            if !file.is_empty() {
                let expanded = expand_home(&file);
                let bytes = fs::metadata(&expanded).map(|m| m.len()).unwrap_or(0);
                let ready = expanded.is_file();
                Some(json!({
                    "id": id,
                    "name": name,
                    "kind": "custom",
                    "here": true,
                    "installed": ready,
                    "state": if ready { "ready" } else { "missing" },
                    "downloaded": if ready { bytes } else { 0 },
                    "bytes": bytes,
                }))
            } else if !run.is_empty() {
                Some(json!({
                    "id": id,
                    "name": name,
                    "kind": "custom",
                    "here": is_here(&run),
                    "installed": true,
                    "state": "ready",
                    "downloaded": 0,
                    "bytes": 0,
                }))
            } else {
                None
            }
        })
        .collect();
    recipes.sort_by_key(|model| text(model, "name").to_lowercase());
    models.extend(recipes);
    json!(models)
}

/// Keeps a recipe (downloading an HTTPS model link first when given) and answers with its outcome.
pub fn add_with_control(
    recipe: &str,
    control: &Control,
    options: &Options,
    progress: impl FnMut(Progress),
) -> Result<AddOutcome, String> {
    add_in(&folder(), &files_folder(), recipe, control, options, progress)
}

pub fn add_in(
    recipes_folder: &Path,
    files_dir: &Path,
    recipe: &str,
    control: &Control,
    options: &Options,
    progress: impl FnMut(Progress),
) -> Result<AddOutcome, String> {
    let recipe: Value = serde_json::from_str(recipe).map_err(|_| "recipe")?;
    let name = text(&recipe, "name");
    let (run, file, url) = (text(&recipe, "run"), text(&recipe, "file"), text(&recipe, "url"));

    // Allow pasting a model file path or HTTPS model link into the single `run` input field.
    let (run, file, url) = if file.is_empty() && url.is_empty() && !run.is_empty() {
        if is_server(&run) && has_model_extension(&run) {
            (String::new(), String::new(), run)
        } else if !is_server(&run) && !run.contains("{audio}") && has_model_extension(&run) {
            (String::new(), run, String::new())
        } else {
            (run, file, url)
        }
    } else if url.is_empty() && is_server(&file) {
        (run, String::new(), file)
    } else {
        (run, file, url)
    };

    if name.is_empty() || (run.is_empty() && file.is_empty() && url.is_empty()) {
        return Err("recipe".into());
    }

    let kept = if !url.is_empty() {
        let (normalized_url, filename) = parse_model_url(&url, options.allow_localhost_http)?;
        let destination = files_dir.join(&filename);
        match download_model_file(&normalized_url, &destination, control, options, progress)? {
            Outcome::Finished => json!({
                "name": name,
                "file": destination.to_string_lossy(),
                "url": normalized_url,
            }),
            Outcome::Paused { bytes, total } => return Ok(AddOutcome::Paused { bytes, total }),
            Outcome::Cancelled => return Ok(AddOutcome::Cancelled),
        }
    } else if !file.is_empty() {
        let expanded = expand_home(&file);
        if !expanded.is_file() || discover::inspect_model_file(&expanded).is_none() {
            return Err("model-file".into());
        }
        json!({ "name": name, "file": file })
    } else {
        if !is_server(&run) && !run.contains("{audio}") {
            return Err("audio".into());
        }
        if run.starts_with("http://") && !is_here(&run) && !text(&recipe, "key").is_empty() {
            return Err("open-key".into());
        }
        let mut kept = json!({ "name": name, "run": run });
        for key in ["model", "key"] {
            let value = text(&recipe, key);
            if !value.is_empty() {
                kept[key] = json!(value);
            }
        }
        kept
    };

    let plain: String =
        name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let base = Some(plain.trim_matches('-')).filter(|base| !base.is_empty()).unwrap_or("model").to_string();
    let taken = |id: &String| path_in(recipes_folder, id).is_ok_and(|path| path.exists());
    let id = (1..)
        .map(|count| if count == 1 { base.clone() } else { format!("{base}-{count}") })
        .find(|id| !taken(id))
        .ok_or("recipe")?;
    fs::create_dir_all(recipes_folder).map_err(|error| error.to_string())?;
    let recipe = serde_json::to_string_pretty(&kept).map_err(|error| error.to_string())?;
    private_file(&path_in(recipes_folder, &id)?, format!("{recipe}\n").as_bytes())?;
    Ok(AddOutcome::Added(id))
}

pub fn remove(id: &str) -> Result<(), String> {
    fs::remove_file(path_of(id)?).map_err(|error| error.to_string())
}

/// What a model writes for a recording, and the seconds it takes: the first time it also loads.
pub fn test(id: &str, recording: &str, language: &str) -> Result<Value, String> {
    let sound = read_wav(&fs::read(recording).map_err(|_| "recording")?).ok_or("recording")?;
    let model = Model::open(id)?;
    let turn = || {
        let started = Instant::now();
        let text = model.transcribe(&sound, language)?;
        Ok::<_, String>((text, (started.elapsed().as_secs_f64() * 100.0).round() / 100.0))
    };
    let (_, first) = turn()?;
    let (text, next) = turn()?;
    if text.is_empty() {
        return Err("model".into());
    }
    let audio = (sound.len() as f64 / SAMPLE_RATE as f64 * 100.0).round() / 100.0;
    let memory = model.helper.pid.lock().unwrap_or_else(|e| e.into_inner()).and_then(memory_of);
    Ok(json!({ "type": "tested", "text": text, "audio": audio, "first": first, "next": next, "memory": memory }))
}

/// The most a process has used, in MB, where the system tells it.
fn memory_of(pid: u32) -> Option<u64> {
    let status = fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let line = status.lines().find_map(|line| line.strip_prefix("VmHWM:"))?;
    Some(line.split_whitespace().next()?.parse::<u64>().ok()? / 1024)
}

/// The samples of a 16-bit mono recording at the rate the models hear.
fn read_wav(bytes: &[u8]) -> Option<Vec<f32>> {
    if bytes.get(..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut at, mut right_format) = (12, false);
    loop {
        let size = u32::from_le_bytes(bytes.get(at + 4..at + 8)?.try_into().ok()?) as usize;
        let body = &bytes[at + 8..(at + 8).saturating_add(size).min(bytes.len())];
        match &bytes[at..at + 4] {
            b"fmt " => {
                let field = |from| Some(u16::from_le_bytes(body.get(from..from + 2)?.try_into().ok()?));
                let rate = u32::from_le_bytes(body.get(4..8)?.try_into().ok()?);
                right_format = field(0)? == 1 && field(2)? == 1 && field(14)? == 16 && rate as usize == SAMPLE_RATE;
            }
            b"data" => {
                let samples = body.as_chunks::<2>().0.iter().map(|s| f32::from(i16::from_le_bytes(*s)) / 32768.0);
                return Some(samples.collect()).filter(|samples: &Vec<f32>| right_format && !samples.is_empty());
            }
            _ => {}
        }
        at = at.checked_add(8 + size + size % 2)?;
    }
}

/// Only this user reads it: there may be a key, or a voice, inside.
fn private_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let _ = fs::remove_file(path);
    let file = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path);
    file.and_then(|mut file| file.write_all(bytes)).map_err(|error| error.to_string())
}

/// Where the phrase waits while a model reads it.
pub fn recording() -> PathBuf {
    let folder = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    folder.join(format!("ditando-{}.wav", std::process::id()))
}

fn helper_program() -> PathBuf {
    if let Some(custom) = std::env::var_os("DITANDO_HELPER").filter(|v| !v.is_empty()) {
        return PathBuf::from(custom);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join("ditando-model");
        if sibling.is_file() {
            return sibling;
        }
    }
    PathBuf::from("ditando-model")
}

fn kill_raw_pid(pid: u32) {
    #[cfg(unix)]
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGKILL);
    }
    #[cfg(not(unix))]
    let _ = pid;
}

fn kill_pid(slot: &HelperSlot) {
    let pid = slot.pid.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(pid) = pid {
        kill_raw_pid(pid);
    }
}

impl Model {
    pub fn open(id: &str) -> Result<Model, String> {
        let recipe = read(&path_of(id)?).ok_or("model")?;
        Ok(Model {
            run: text(&recipe, "run"),
            file: text(&recipe, "file"),
            model: text(&recipe, "model"),
            key: text(&recipe, "key"),
            patience: PATIENCE,
            helper: Arc::new(HelperSlot::new()),
        })
    }

    /// Loads the `ditando-model` helper in the background so live text never waits for it.
    pub fn warm_up(&self) {
        if self.file.is_empty() {
            return;
        }
        let mut state = self.helper.state.lock().unwrap_or_else(|e| e.into_inner());
        if !matches!(*state, HelperState::Idle) {
            return;
        }
        *state = HelperState::Starting;
        drop(state);

        let slot = Arc::clone(&self.helper);
        let file = self.file.clone();
        start_helper_supervisor(slot, file);
    }

    /// Immediately stops any running or loading helper process. Safe to call from another thread.
    pub fn close(&self) {
        let prev = {
            let mut state = self.helper.state.lock().unwrap_or_else(|e| e.into_inner());
            let prev = std::mem::replace(&mut *state, HelperState::Closed);
            self.helper.ready.notify_all();
            prev
        };
        kill_pid(&self.helper);
        drop(prev);
    }

    pub fn transcribe(&self, sound: &[f32], language: &str) -> Result<String, String> {
        let language = language.split(['-', '_']).next().unwrap_or(language);
        let wav_bytes = wav(sound);
        let answer = if !self.file.is_empty() {
            let audio = recording();
            private_file(&audio, &wav_bytes)?;
            let res = self.run_file(&audio, language);
            let _ = fs::remove_file(&audio);
            res
        } else if is_server(&self.run) {
            self.ask(&wav_bytes, language)
        } else {
            let audio = recording();
            private_file(&audio, &wav_bytes)?;
            let res = self.start(&audio, language);
            let _ = fs::remove_file(&audio);
            res
        };
        Ok(answer?.split_whitespace().collect::<Vec<_>>().join(" "))
    }

    fn take_helper(&self) -> Result<Helper, String> {
        self.warm_up();
        let deadline = Instant::now() + self.patience;
        let mut state = self.helper.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            match std::mem::replace(&mut *state, HelperState::Idle) {
                HelperState::Ready(helper) => {
                    *state = HelperState::Busy;
                    return Ok(helper);
                }
                HelperState::Failed(code) => {
                    // Stay Idle so a subsequent phrase retries if the file appears later.
                    *state = HelperState::Idle;
                    return Err(code);
                }
                HelperState::Closed => {
                    *state = HelperState::Closed;
                    return Err("model".into());
                }
                HelperState::Starting => {
                    *state = HelperState::Starting;
                    let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                        drop(state);
                        kill_pid(&self.helper);
                        return Err("model".into());
                    };
                    let (guard, _) = self
                        .helper
                        .ready
                        .wait_timeout(state, left)
                        .unwrap_or_else(|e| e.into_inner());
                    state = guard;
                }
                HelperState::Idle => {
                    *state = HelperState::Starting;
                    drop(state);
                    start_helper_supervisor(Arc::clone(&self.helper), self.file.clone());
                    state = self.helper.state.lock().unwrap_or_else(|e| e.into_inner());
                }
                HelperState::Busy => {
                    *state = HelperState::Busy;
                    return Err("model".into());
                }
            }
        }
    }

    fn run_file(&self, audio: &Path, language: &str) -> Result<String, String> {
        let mut helper = self.take_helper()?;
        let request = json!({ "audio": audio.to_string_lossy(), "language": language });
        let result = (|| {
            let stdin = helper.stdin.as_mut().ok_or("model")?;
            writeln!(stdin, "{request}").and_then(|()| stdin.flush()).map_err(|_| "model")?;
            let line = match helper.lines.recv_timeout(self.patience) {
                Ok(Some(line)) => line,
                Ok(None) | Err(RecvTimeoutError::Disconnected) | Err(RecvTimeoutError::Timeout) => {
                    return Err("model".into());
                }
            };
            let reply: Value = serde_json::from_str(&line).map_err(|_| "model")?;
            if reply["ok"].as_bool() == Some(true) {
                reply["text"].as_str().map(String::from).ok_or_else(|| "model".to_string())
            } else {
                Err(reply["code"].as_str().filter(|c| !c.is_empty()).unwrap_or("model").to_string())
            }
        })();

        let mut state = self.helper.state.lock().unwrap_or_else(|e| e.into_inner());
        if result.is_ok() && matches!(*state, HelperState::Busy) {
            *state = HelperState::Ready(helper);
        } else {
            if matches!(*state, HelperState::Busy) {
                *state = HelperState::Idle;
            }
            *self.helper.pid.lock().unwrap_or_else(|e| e.into_inner()) = None;
            drop(state);
            // Force-kill if hung before waiting so `Drop` returns promptly.
            if result.is_err() {
                kill_raw_pid(helper.pid);
            }
            drop(helper);
        }
        result
    }

    fn start(&self, audio: &Path, language: &str) -> Result<String, String> {
        let words = words_of(&self.run);
        let home = std::env::var("HOME").unwrap_or_default();
        let filled = words.iter().map(|word| {
            let word = word.strip_prefix("~/").map_or(word.clone(), |rest| format!("{home}/{rest}"));
            word.replace("{audio}", &audio.to_string_lossy()).replace("{language}", language)
        });
        let filled: Vec<String> = filled.collect();
        let (program, arguments) = filled.split_first().ok_or("model")?;
        let mut command = Command::new(program);
        command.args(arguments);
        finish(command, self.patience).map_err(|error| match error {
            RunError::NotFound => "missing-program".into(),
            _ => "model".into(),
        })
    }

    fn ask(&self, wav_bytes: &[u8], language: &str) -> Result<String, String> {
        let bare = self.run.trim_end_matches('/');
        let has_path = bare.split_once("://").is_some_and(|(_, rest)| rest.contains('/'));
        let url = if has_path { bare.to_string() } else { format!("{bare}/v1/audio/transcriptions") };
        let model = if self.model.is_empty() { "whisper-1" } else { &self.model };

        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let boundary = format!("----ditando-{}-{nanos}", std::process::id());
        let mut body = Vec::with_capacity(wav_bytes.len() + 512);
        for (field, value) in [("model", model), ("language", language), ("response_format", "json")] {
            let _ = write!(
                body,
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"\r\n\r\n{value}\r\n"
            );
        }
        let _ = write!(
            body,
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        );
        body.extend_from_slice(wav_bytes);
        let _ = write!(body, "\r\n--{boundary}--\r\n");

        download::ensure_tls_provider();
        let config = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(5)))
            .timeout_global(Some(self.patience))
            .max_redirects(5)
            .http_status_as_error(false)
            .build();
        let agent = ureq::Agent::new_with_config(config);

        let mut req = agent
            .post(&url)
            .header("Content-Type", &format!("multipart/form-data; boundary={boundary}"));
        if !self.key.is_empty() {
            let clean = self.key.replace(['\r', '\n'], "");
            req = req.header("Authorization", &format!("Bearer {clean}"));
        }

        let response = req.send(body).map_err(|error| match error {
            ureq::Error::HostNotFound
            | ureq::Error::ConnectionFailed
            | ureq::Error::Timeout(_)
            | ureq::Error::Io(_) => "server-off".to_string(),
            _ => "model".to_string(),
        })?;
        if !response.status().is_success() {
            return Err("model".into());
        }
        let mut raw = Vec::new();
        response
            .into_body()
            .into_reader()
            .take(LONGEST_ANSWER)
            .read_to_end(&mut raw)
            .map_err(|_| "model")?;
        let answer: Value = serde_json::from_slice(&raw).map_err(|_| "model")?;
        answer["text"].as_str().map(String::from).ok_or_else(|| "model".to_string())
    }
}

/// Runs the helper in a dedicated supervisor thread that stays alive for the child's whole
/// lifetime. Keeping the spawning thread alive ensures Linux `PR_SET_PDEATHSIG` fires only when
/// the parent process dies (including `SIGKILL`), not when warmup finishes.
fn start_helper_supervisor(slot: Arc<HelperSlot>, file: String) {
    let slot_for_thread = Arc::clone(&slot);
    let (handle_tx, handle_rx) = mpsc::channel::<thread::JoinHandle<()>>();
    let handle = thread::spawn(move || {
        let model_path = expand_home(&file);
        if !model_path.is_file() || discover::inspect_model_file(&model_path).is_none() {
            publish_failure(&slot_for_thread, "model-file".into());
            return;
        }

        let mut command = Command::new(helper_program());
        command
            .arg("--serve")
            .arg(&model_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        #[cfg(target_os = "linux")]
        {
            let parent_pid = unsafe { libc::getpid() };
            unsafe {
                command.pre_exec(move || {
                    libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                    if libc::getppid() != parent_pid {
                        libc::_exit(1);
                    }
                    Ok(())
                });
            }
        }

        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                let code = if error.kind() == ErrorKind::NotFound { "missing-program" } else { "model" };
                publish_failure(&slot_for_thread, code.into());
                return;
            }
        };
        let pid = child.id();
        *slot_for_thread.pid.lock().unwrap_or_else(|e| e.into_inner()) = Some(pid);

        if matches!(*slot_for_thread.state.lock().unwrap_or_else(|e| e.into_inner()), HelperState::Closed) {
            let _ = child.kill();
            let _ = child.wait();
            *slot_for_thread.pid.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return;
        }

        let stdin = child.stdin.take();
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            publish_failure(&slot_for_thread, "model".into());
            return;
        };

        let mut reader = BufReader::new(stdout);
        let mut first = String::new();
        let read_ok = reader.read_line(&mut first).is_ok_and(|n| n > 0);
        let parsed = read_ok.then(|| serde_json::from_str::<Value>(&first).ok()).flatten();
        let ready = parsed
            .as_ref()
            .is_some_and(|v| v["ok"].as_bool() == Some(true) && v["ready"].as_bool() == Some(true));

        if !ready {
            let code = parsed
                .as_ref()
                .and_then(|v| v["code"].as_str())
                .filter(|c| !c.is_empty())
                .unwrap_or("model")
                .to_string();
            let _ = child.kill();
            let _ = child.wait();
            publish_failure(&slot_for_thread, code);
            return;
        }

        let (tx, rx) = mpsc::channel();
        let reaper = handle_rx.recv().ok();
        let helper = Helper { stdin, lines: rx, pid, slot: Arc::clone(&slot_for_thread), reaper };

        {
            let mut state = slot_for_thread.state.lock().unwrap_or_else(|e| e.into_inner());
            if matches!(*state, HelperState::Closed) {
                drop(state);
                let _ = child.kill();
                let _ = child.wait();
                *slot_for_thread.pid.lock().unwrap_or_else(|e| e.into_inner()) = None;
                // Avoid joining self when dropping `helper`.
                let mut h = helper;
                h.reaper.take();
                drop(h);
                return;
            }
            *state = HelperState::Ready(helper);
            slot_for_thread.ready.notify_all();
        }

        for line in reader.lines() {
            let Ok(line) = line else { break };
            if tx.send(Some(line)).is_err() {
                break;
            }
        }
        let _ = tx.send(None);
        let _ = child.wait();
    });
    let _ = handle_tx.send(handle);
}

fn publish_failure(slot: &HelperSlot, code: String) {
    let mut state = slot.state.lock().unwrap_or_else(|e| e.into_inner());
    if !matches!(*state, HelperState::Closed) {
        *state = HelperState::Failed(code);
    }
    *slot.pid.lock().unwrap_or_else(|e| e.into_inner()) = None;
    slot.ready.notify_all();
}

/// What the program prints, given time but not forever.
fn finish(mut command: Command, patience: Duration) -> Result<String, RunError> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| if error.kind() == ErrorKind::NotFound { RunError::NotFound } else { RunError::Other })?;
    let out = child.stdout.take().ok_or(RunError::Other)?;
    let reader = thread::spawn(move || {
        let mut text = Vec::new();
        let _ = out.take(LONGEST_ANSWER).read_to_end(&mut text);
        String::from_utf8_lossy(&text).into_owned()
    });
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return reader.join().map_err(|_| RunError::Other),
            Ok(Some(_)) => return Err(RunError::Exit),
            Ok(None) if started.elapsed() < patience => thread::sleep(Duration::from_millis(15)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(RunError::Timeout);
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(RunError::Other);
            }
        }
    }
}

/// The words of a command, with quotes around the ones that have spaces. No shell reads it.
fn words_of(command: &str) -> Vec<String> {
    let (mut words, mut word, mut quote) = (Vec::new(), None::<String>, None);
    for c in command.chars() {
        match quote {
            Some(open) if c == open => quote = None,
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            None if c.is_whitespace() => words.extend(word.take()),
            _ => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    words
}

/// 16-bit mono, which everything reads.
fn wav(sound: &[f32]) -> Vec<u8> {
    let size = sound.len() as u32 * 2;
    let rate = SAMPLE_RATE as u32;
    let mut bytes = Vec::with_capacity(44 + size as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + size).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&size.to_le_bytes());
    for sample in sound {
        bytes.extend_from_slice(&((sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::{AddOutcome, HelperSlot, Model, add_in, is_here, parse_model_url, read_wav, wav, words_of};
    use crate::download::{Control, Options};
    use std::{
        fs,
        io::{Read, Write},
        net::TcpListener,
        os::unix::fs::PermissionsExt,
        sync::{Arc, Mutex},
        thread,
        time::{Duration, Instant},
    };

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn make_gguf_header(arch: &str) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"GGUF");
        bytes.extend_from_slice(&3u32.to_le_bytes());
        bytes.extend_from_slice(&0u64.to_le_bytes());
        bytes.extend_from_slice(&1u64.to_le_bytes());
        let key = b"general.architecture";
        bytes.extend_from_slice(&(key.len() as u64).to_le_bytes());
        bytes.extend_from_slice(key);
        bytes.extend_from_slice(&8u32.to_le_bytes());
        bytes.extend_from_slice(&(arch.len() as u64).to_le_bytes());
        bytes.extend_from_slice(arch.as_bytes());
        bytes
    }

    fn process_alive(pid: u32) -> bool {
        #[cfg(unix)]
        unsafe {
            libc::kill(pid as libc::pid_t, 0) == 0
        }
        #[cfg(not(unix))]
        {
            let _ = pid;
            false
        }
    }

    #[test]
    fn reads_back_its_own_recording_and_refuses_others() {
        let back = read_wav(&wav(&[0.0, 0.5, -0.5])).unwrap();
        assert!(back.iter().zip([0.0, 0.5, -0.5]).all(|(a, b)| (a - b).abs() < 1e-3) && back.len() == 3);
        let mut stereo = wav(&[0.1; 8]);
        stereo[22] = 2;
        let mut huge = wav(&[0.1; 8]);
        huge[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        for bad in [&stereo[..], &huge, &wav(&[]), b"", b"RIFF", &wav(&[0.1])[..38], b"RIFF0000WAVEfmt "] {
            assert!(read_wav(bad).is_none());
        }
    }

    #[test]
    fn splits_a_command() {
        assert_eq!(words_of("a  -m '/my models/x.bin' \"\" -f {audio}"), ["a", "-m", "/my models/x.bin", "", "-f", "{audio}"]);
    }

    #[test]
    fn knows_when_the_voice_leaves() {
        for run in ["whisper-cli -f {audio}", "http://localhost:8000", "http://127.0.0.1/v1", "http://[::1]:80/x"] {
            assert!(is_here(run), "{run}");
        }
        for run in ["https://api.example.com", "http://localhost.example.com", "http://localhost@example.com/", "http://192.168.0.2:8000"] {
            assert!(!is_here(run), "{run}");
        }
    }

    #[test]
    fn validates_and_normalizes_model_urls() {
        let (url, file) = parse_model_url("https://huggingface.co/handy-computer/whisper-tiny-gguf/blob/main/whisper-tiny-Q4_K_M.gguf", false).unwrap();
        assert_eq!(url, "https://huggingface.co/handy-computer/whisper-tiny-gguf/resolve/main/whisper-tiny-Q4_K_M.gguf");
        assert_eq!(file, "whisper-tiny-Q4_K_M.gguf");

        let (url, file) = parse_model_url("https://hf.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin", false).unwrap();
        assert_eq!(url, "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin");
        assert_eq!(file, "ggml-tiny.bin");

        assert_eq!(parse_model_url("http://huggingface.co/org/repo/resolve/main/model.gguf", false).unwrap_err(), "https-only");
        assert_eq!(parse_model_url("file:///etc/passwd.gguf", false).unwrap_err(), "https-only");
        assert_eq!(parse_model_url("https://huggingface.co/org/repo/resolve/main/install.sh", false).unwrap_err(), "not-model-link");
        assert_eq!(parse_model_url("https://huggingface.co/org/repo", false).unwrap_err(), "not-model-link");
        assert_eq!(parse_model_url("https://huggingface.co/org/repo/../evil.gguf", false).unwrap_err(), "not-model-link");
    }

    #[test]
    fn distinguishes_missing_program_bad_file_and_server_off() {
        let _guard = TEST_LOCK.lock().unwrap();
        let missing = Model {
            run: "ditando-nonexistent-program-xyz -f {audio}".into(),
            file: String::new(),
            model: String::new(),
            key: String::new(),
            patience: Duration::from_secs(5),
            helper: Arc::new(HelperSlot::new()),
        };
        assert_eq!(missing.transcribe(&[0.0; 160], "en").unwrap_err(), "missing-program");

        let bad_file = Model {
            run: String::new(),
            file: "/nonexistent/ditando-missing-model.gguf".into(),
            model: String::new(),
            key: String::new(),
            patience: Duration::from_secs(5),
            helper: Arc::new(HelperSlot::new()),
        };
        assert_eq!(bad_file.transcribe(&[0.0; 160], "en").unwrap_err(), "model-file");

        // Bind then immediately drop a port so localhost actively refuses the connection.
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let off = Model {
            run: format!("http://127.0.0.1:{port}"),
            file: String::new(),
            model: "whisper-1".into(),
            key: "super-secret-key".into(),
            patience: Duration::from_secs(5),
            helper: Arc::new(HelperSlot::new()),
        };
        let err = off.transcribe(&[0.0; 160], "en").unwrap_err();
        assert_eq!(err, "server-off");
        assert!(!err.contains("super-secret-key"));
    }

    #[test]
    fn transcribes_via_command_and_ureq_server_with_key() {
        let _guard = TEST_LOCK.lock().unwrap();
        let cmd_model = Model {
            run: "printf 'hello   world' {audio}".into(),
            file: String::new(),
            model: String::new(),
            key: String::new(),
            patience: Duration::from_secs(5),
            helper: Arc::new(HelperSlot::new()),
        };
        assert_eq!(cmd_model.transcribe(&[0.0; 160], "en").unwrap(), "hello world");

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen_req = Arc::new(Mutex::new(String::new()));
        let seen_clone = Arc::clone(&seen_req);
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = vec![0u8; 8192];
            let n = stream.read(&mut buf).unwrap_or(0);
            *seen_clone.lock().unwrap() = String::from_utf8_lossy(&buf[..n]).into_owned();
            let body = r#"{"text":"  from ureq server  "}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(resp.as_bytes());
        });

        let server_model = Model {
            run: format!("http://127.0.0.1:{port}"),
            file: String::new(),
            model: "whisper-1".into(),
            key: "tok-123".into(),
            patience: Duration::from_secs(5),
            helper: Arc::new(HelperSlot::new()),
        };
        assert_eq!(server_model.transcribe(&[0.0; 160], "en").unwrap(), "from ureq server");
        let _ = handle.join();
        let raw = seen_req.lock().unwrap().to_ascii_lowercase();
        assert!(raw.contains("post /v1/audio/transcriptions"));
        assert!(raw.contains("authorization: bearer tok-123"));
        assert!(raw.contains("multipart/form-data"));
    }

    #[test]
    fn adds_valid_file_recipe_and_rejects_invalid_ones() {
        let dir = std::env::temp_dir().join(format!("ditando-models-add-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let recipes = dir.join("recipes");
        let files = dir.join("files");
        fs::create_dir_all(&recipes).unwrap();
        fs::create_dir_all(&files).unwrap();

        let good_file = dir.join("whisper-tiny.gguf");
        fs::write(&good_file, make_gguf_header("whisper")).unwrap();
        let recipe = serde_json::json!({ "name": "Tiny", "file": good_file.to_string_lossy() }).to_string();
        assert_eq!(
            add_in(&recipes, &files, &recipe, &Control::new(), &Options::default(), |_| {}).unwrap(),
            AddOutcome::Added("tiny".into())
        );

        let bad_file = dir.join("notes.gguf");
        fs::write(&bad_file, b"not a model").unwrap();
        let bad_recipe = serde_json::json!({ "name": "Bad", "file": bad_file.to_string_lossy() }).to_string();
        assert_eq!(
            add_in(&recipes, &files, &bad_recipe, &Control::new(), &Options::default(), |_| {}).unwrap_err(),
            "model-file"
        );

        let http_link = serde_json::json!({ "name": "BadLink", "url": "http://huggingface.co/a/b/resolve/main/m.gguf" }).to_string();
        assert_eq!(
            add_in(&recipes, &files, &http_link, &Control::new(), &Options::default(), |_| {}).unwrap_err(),
            "https-only"
        );

        let script_link = serde_json::json!({ "name": "Script", "url": "https://huggingface.co/a/b/resolve/main/run.sh" }).to_string();
        assert_eq!(
            add_in(&recipes, &files, &script_link, &Control::new(), &Options::default(), |_| {}).unwrap_err(),
            "not-model-link"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn slow_helper_loads_in_background_and_never_blocks_caller() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = std::env::temp_dir().join(format!("ditando-helper-warm-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let model_file = dir.join("whisper-tiny.gguf");
        fs::write(&model_file, make_gguf_header("whisper")).unwrap();
        let ready_stamp = dir.join("ready.flag");
        let pid_file = dir.join("helper.pid");

        let slow_helper = dir.join("slow-helper.sh");
        fs::write(
            &slow_helper,
            format!(
                "#!/bin/sh\necho $$ > '{}'\nsleep 0.45\ntouch '{}'\necho '{{\"ok\":true,\"ready\":true}}'\nwhile IFS= read -r line; do\n  echo '{{\"ok\":true,\"text\":\"warmed phrase\"}}'\ndone\n",
                pid_file.display(),
                ready_stamp.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&slow_helper, fs::Permissions::from_mode(0o755)).unwrap();

        let prev = std::env::var_os("DITANDO_HELPER");
        unsafe { std::env::set_var("DITANDO_HELPER", &slow_helper) };

        let model = Model {
            run: String::new(),
            file: model_file.to_string_lossy().into_owned(),
            model: String::new(),
            key: String::new(),
            patience: Duration::from_secs(5),
            helper: Arc::new(HelperSlot::new()),
        };

        let t0 = Instant::now();
        model.warm_up();
        // warm_up must return immediately while the slow helper is still loading.
        assert!(t0.elapsed() < Duration::from_millis(80), "warm_up blocked: {:?}", t0.elapsed());
        assert!(!ready_stamp.exists(), "live work runs before slow helper finishes loading");

        // Now transcribe waits for the already-started helper and reuses it across phrases.
        assert_eq!(model.transcribe(&[0.0; 160], "en").unwrap(), "warmed phrase");
        assert!(ready_stamp.exists());
        assert_eq!(model.transcribe(&[0.0; 160], "pt").unwrap(), "warmed phrase");

        let pid: u32 = fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
        assert!(process_alive(pid));
        drop(model);
        thread::sleep(Duration::from_millis(50));
        assert!(!process_alive(pid), "helper pid {pid} survived drop");

        match prev {
            Some(val) => unsafe { std::env::set_var("DITANDO_HELPER", val) },
            None => unsafe { std::env::remove_var("DITANDO_HELPER") },
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn hanging_helper_is_killed_on_timeout_and_on_cancel() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = std::env::temp_dir().join(format!("ditando-helper-hang-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let model_file = dir.join("whisper-tiny.gguf");
        fs::write(&model_file, make_gguf_header("whisper")).unwrap();
        let pid_file = dir.join("hang.pid");

        // Case 1: helper prints ready, then hangs forever ignoring stdin on transcribe.
        let hang_helper = dir.join("hang-helper.sh");
        fs::write(
            &hang_helper,
            format!(
                "#!/bin/sh\necho $$ > '{}'\necho '{{\"ok\":true,\"ready\":true}}'\ntrap '' TERM\nexec sleep 60\n",
                pid_file.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&hang_helper, fs::Permissions::from_mode(0o755)).unwrap();

        let prev = std::env::var_os("DITANDO_HELPER");
        unsafe { std::env::set_var("DITANDO_HELPER", &hang_helper) };

        let model = Model {
            run: String::new(),
            file: model_file.to_string_lossy().into_owned(),
            model: String::new(),
            key: String::new(),
            patience: Duration::from_millis(250),
            helper: Arc::new(HelperSlot::new()),
        };
        assert_eq!(model.transcribe(&[0.0; 160], "en").unwrap_err(), "model");
        let pid: u32 = fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
        thread::sleep(Duration::from_millis(50));
        assert!(!process_alive(pid), "hanging helper pid {pid} survived timeout");

        // Case 2: cancel (`close()`) while helper is still loading kills it immediately.
        let slow_pid = dir.join("cancel.pid");
        let slow_hang = dir.join("slow-hang.sh");
        fs::write(
            &slow_hang,
            format!("#!/bin/sh\necho $$ > '{}'\nexec sleep 60\n", slow_pid.display()),
        )
        .unwrap();
        fs::set_permissions(&slow_hang, fs::Permissions::from_mode(0o755)).unwrap();
        unsafe { std::env::set_var("DITANDO_HELPER", &slow_hang) };

        let model2 = Model {
            run: String::new(),
            file: model_file.to_string_lossy().into_owned(),
            model: String::new(),
            key: String::new(),
            patience: Duration::from_secs(5),
            helper: Arc::new(HelperSlot::new()),
        };
        model2.warm_up();
        let deadline = Instant::now() + Duration::from_secs(2);
        while !slow_pid.exists() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        let pid2: u32 = fs::read_to_string(&slow_pid).unwrap().trim().parse().unwrap();
        assert!(process_alive(pid2));
        model2.close();
        thread::sleep(Duration::from_millis(50));
        assert!(!process_alive(pid2), "helper pid {pid2} survived cancel");

        match prev {
            Some(val) => unsafe { std::env::set_var("DITANDO_HELPER", val) },
            None => unsafe { std::env::remove_var("DITANDO_HELPER") },
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn killed_parent_kills_helper() {
        if std::env::var_os("DITANDO_SIGKILL_CHILD").is_some() {
            let model_file = std::env::var("DITANDO_SIGKILL_MODEL").unwrap();
            let pid_file = std::env::var("DITANDO_SIGKILL_PID").unwrap();
            let model = Model {
                run: String::new(),
                file: model_file,
                model: String::new(),
                key: String::new(),
                patience: Duration::from_secs(5),
                helper: Arc::new(HelperSlot::new()),
            };
            model.warm_up();
            let deadline = Instant::now() + Duration::from_secs(3);
            while !std::path::Path::new(&pid_file).exists() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(10));
            }
            thread::sleep(Duration::from_secs(60));
            return;
        }

        let dir = std::env::temp_dir().join(format!("ditando-sigkill-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let model_file = dir.join("whisper-tiny.gguf");
        fs::write(&model_file, make_gguf_header("whisper")).unwrap();
        let pid_file = dir.join("helper.pid");
        let fake_helper = dir.join("fake-helper.sh");
        fs::write(
            &fake_helper,
            format!(
                "#!/bin/sh\necho $$ > '{}'\necho '{{\"ok\":true,\"ready\":true}}'\ntrap '' TERM\nexec sleep 60\n",
                pid_file.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&fake_helper, fs::Permissions::from_mode(0o755)).unwrap();

        let exe = std::env::current_exe().unwrap();
        let mut parent = std::process::Command::new(exe)
            .args(["--exact", "models::tests::killed_parent_kills_helper"])
            .env("DITANDO_SIGKILL_CHILD", "1")
            .env("DITANDO_HELPER", &fake_helper)
            .env("DITANDO_SIGKILL_MODEL", &model_file)
            .env("DITANDO_SIGKILL_PID", &pid_file)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();

        let deadline = Instant::now() + Duration::from_secs(5);
        while !pid_file.exists() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        let helper_pid: u32 = fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
        assert!(process_alive(helper_pid), "helper should be running before parent SIGKILL");

        // Kill parent hard (SIGKILL): Drop cannot run, Linux PR_SET_PDEATHSIG must kill the helper.
        parent.kill().unwrap();
        let _ = parent.wait();

        let death_deadline = Instant::now() + Duration::from_secs(1);
        while process_alive(helper_pid) && Instant::now() < death_deadline {
            thread::sleep(Duration::from_millis(20));
        }
        assert!(!process_alive(helper_pid), "helper pid {helper_pid} survived SIGKILL of parent");
        let _ = fs::remove_dir_all(&dir);
    }
}

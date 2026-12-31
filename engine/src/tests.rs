use crate::{
    catalog::{Catalog, Compression, Entry, FileSpec, Kind, Language, License, suggest, validate_url},
    download::{self, Control, Options, Outcome},
    models, packs,
};
use flate2::{Compression as GzLevel, write::GzEncoder};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("ditando-test-{}-{id}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn gzip_bytes(raw: &[u8]) -> Vec<u8> {
    let mut enc = GzEncoder::new(Vec::new(), GzLevel::fast());
    enc.write_all(raw).unwrap();
    enc.finish().unwrap()
}

#[derive(Clone)]
struct ServerState {
    body: Vec<u8>,
    etag: String,
    linked_etag: Option<String>,
    linked_size: Option<u64>,
    support_range: bool,
    cut_after: Option<usize>,
    stall: bool,
    chunk_delay: Duration,
    chunk_size: usize,
    redirect_to: Option<String>,
    ignore_if_range_with_206: bool,
    requests: Vec<RecordedRequest>,
}

#[derive(Clone, Debug)]
struct RecordedRequest {
    at: Instant,
    range: Option<String>,
    if_range: Option<String>,
}

struct LocalServer {
    addr: SocketAddr,
    state: Arc<Mutex<ServerState>>,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl LocalServer {
    fn start(state: ServerState) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let addr = listener.local_addr().unwrap();
        let shared = Arc::new(Mutex::new(state));
        let stop = Arc::new(AtomicBool::new(false));
        let s_clone = shared.clone();
        let stop_clone = stop.clone();

        let handle = thread::spawn(move || {
            while !stop_clone.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let st = s_clone.clone();
                        let stop_conn = stop_clone.clone();
                        thread::spawn(move || handle_client(stream, st, stop_conn));
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });

        Self { addr, state: shared, stop, handle: Some(handle) }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}/{path}", self.addr)
    }

    fn requests(&self) -> Vec<RecordedRequest> {
        self.state.lock().unwrap().requests.clone()
    }
}

impl Drop for LocalServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn handle_client(mut stream: TcpStream, state: Arc<Mutex<ServerState>>, stop: Arc<AtomicBool>) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut req_line = String::new();
    if reader.read_line(&mut req_line).unwrap_or(0) == 0 {
        return;
    }
    let mut range = None;
    let mut if_range = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            match k.trim().to_ascii_lowercase().as_str() {
                "range" => range = Some(v.trim().to_string()),
                "if-range" => if_range = Some(v.trim().to_string()),
                _ => {}
            }
        }
    }

    let snapshot = {
        let mut guard = state.lock().unwrap();
        guard.requests.push(RecordedRequest { at: Instant::now(), range: range.clone(), if_range: if_range.clone() });
        let cut = guard.cut_after.take();
        (
            guard.body.clone(),
            guard.etag.clone(),
            guard.linked_etag.clone(),
            guard.linked_size,
            guard.support_range,
            cut,
            guard.stall,
            guard.chunk_delay,
            guard.chunk_size,
            guard.redirect_to.clone(),
            guard.ignore_if_range_with_206,
        )
    };
    let (
        body,
        etag,
        linked_etag,
        linked_size,
        support_range,
        cut_after,
        stall,
        chunk_delay,
        chunk_size,
        redirect_to,
        ignore_if_range_with_206,
    ) = snapshot;

    if stall {
        // Hold the socket open silently until client times out or test stops.
        let end = Instant::now() + Duration::from_secs(2);
        while Instant::now() < end && !stop.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(20));
        }
        return;
    }

    if let Some(target) = redirect_to {
        let mut extra = String::new();
        if let Some(sha) = linked_etag {
            extra.push_str(&format!("x-linked-etag: \"{sha}\"\r\n"));
        }
        if let Some(sz) = linked_size {
            extra.push_str(&format!("x-linked-size: {sz}\r\n"));
        }
        let header = format!(
            "HTTP/1.1 302 Found\r\nLocation: {target}\r\n{extra}Content-Length: 0\r\nConnection: close\r\n\r\n"
        );
        let _ = stream.write_all(header.as_bytes());
        return;
    }

    let mut start = 0usize;
    let mut partial = false;
    if support_range
        && let Some(r) = range.as_deref()
        && let Some(offset) = r.strip_prefix("bytes=").and_then(|s| s.strip_suffix('-')).and_then(|s| s.parse::<usize>().ok())
    {
        let if_range_ok = match if_range.as_deref() {
            Some(val) => val == etag || ignore_if_range_with_206,
            None => true,
        };
        if if_range_ok {
            if offset >= body.len() {
                let header = format!(
                    "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                return;
            }
            start = offset;
            partial = true;
        }
    }

    let slice = &body[start..];
    let header = if partial {
        format!(
            "HTTP/1.1 206 Partial Content\r\nETag: {etag}\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len() - 1,
            body.len(),
            slice.len()
        )
    } else {
        format!(
            "HTTP/1.1 200 OK\r\nETag: {etag}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
    };
    if stream.write_all(header.as_bytes()).is_err() {
        return;
    }

    let limit = cut_after.map_or(slice.len(), |n| n.min(slice.len()));
    let step = chunk_size.max(1);
    let mut sent = 0usize;
    while sent < limit {
        let end = (sent + step).min(limit);
        if stream.write_all(&slice[sent..end]).is_err() {
            return;
        }
        let _ = stream.flush();
        sent = end;
        if !chunk_delay.is_zero() {
            thread::sleep(chunk_delay);
        }
    }
}

fn default_state(body: Vec<u8>) -> ServerState {
    ServerState {
        body,
        etag: "\"v1\"".into(),
        linked_etag: None,
        linked_size: None,
        support_range: true,
        cut_after: None,
        stall: false,
        chunk_delay: Duration::ZERO,
        chunk_size: 8192,
        redirect_to: None,
        ignore_if_range_with_206: false,
        requests: Vec::new(),
    }
}

fn test_options() -> Options {
    Options {
        stall_timeout: Duration::from_millis(250),
        max_retries: 3,
        initial_backoff: Duration::from_millis(30),
        allow_localhost_http: true,
        progress_interval: Duration::from_millis(10),
        free_space: |_| Some(10 * 1024 * 1024 * 1024),
    }
}

fn single_pack_catalog(url: String, path: &str, data: &[u8], compression: Compression) -> Catalog {
    Catalog {
        schema: 1,
        version: "test".into(),
        entries: vec![Entry {
            id: "tinyasr-test".into(),
            name: "Test Pack".into(),
            kind: Kind::Tinyasr,
            languages: vec![Language { code: "pt".into(), name: "Portuguese".into() }],
            license: License {
                spdx: "Apache-2.0".into(),
                url: "https://www.apache.org/licenses/LICENSE-2.0".into(),
                accept_required: false,
            },
            size: data.len() as u64,
            requires: Vec::new(),
            files: vec![FileSpec {
                path: path.into(),
                url,
                mirrors: Vec::new(),
                size: data.len() as u64,
                unpacked_size: None,
                sha256: sha256_hex(data),
                compression,
            }],
        }],
    }
}

#[test]
fn cut_in_the_middle_and_gone_on() {
    let raw: Vec<u8> = (0..180_000u32).map(|i| (i % 251) as u8).collect();
    let gz = gzip_bytes(&raw);
    let half = gz.len() / 2;

    let mut state = default_state(gz.clone());
    state.cut_after = Some(half);
    let server = LocalServer::start(state);
    let catalog = single_pack_catalog(server.url("pack.tzf.gz"), "pack.tzf", &gz, Compression::Gzip);
    let dir = TempDir::new("cut-and-resume");

    // First run with 0 retries stops right where the server cut the connection, keeping .part.
    let mut no_retry = test_options();
    no_retry.max_retries = 0;
    let err = packs::download_in(&catalog, dir.path(), "tinyasr-test", &Control::new(), &no_retry, |_| {}).unwrap_err();
    assert_eq!(err, "download");
    assert!(!dir.path().join("pack.tzf").exists());
    assert_eq!(fs::metadata(download::part_path(dir.path(), "pack.tzf")).unwrap().len(), half as u64);

    let listed = packs::all_in(&catalog, dir.path());
    assert_eq!(listed[0]["state"], "partial");
    assert_eq!(listed[0]["downloaded"], half as u64);
    assert_eq!(listed[0]["installed"], false);

    // Second run resumes with Range + If-Range and finishes cleanly.
    let mut saw_progress = Vec::new();
    let outcome = packs::download_in(&catalog, dir.path(), "tinyasr-test", &Control::new(), &test_options(), |p| {
        saw_progress.push(p);
    })
    .unwrap();
    assert_eq!(outcome, Outcome::Finished);
    assert_eq!(fs::read(dir.path().join("pack.tzf")).unwrap(), raw);
    assert!(!download::part_path(dir.path(), "pack.tzf").exists());
    assert!(!download::meta_path(dir.path(), "pack.tzf").exists());

    let reqs = server.requests();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[1].range.as_deref(), Some(format!("bytes={half}-").as_str()));
    assert_eq!(reqs[1].if_range.as_deref(), Some("\"v1\""));
    assert!(saw_progress.first().unwrap().bytes >= half as u64);
    assert_eq!(saw_progress.last().unwrap().value, 1.0);

    let listed = packs::all_in(&catalog, dir.path());
    assert_eq!(listed[0]["state"], "ready");
    assert_eq!(listed[0]["installed"], true);
}

#[test]
fn cut_in_the_middle_auto_retries_in_single_run() {
    let payload: Vec<u8> = (0..120_000u32).map(|i| ((i * 7) % 256) as u8).collect();
    let cut = payload.len() / 3;
    let mut state = default_state(payload.clone());
    state.cut_after = Some(cut);
    let server = LocalServer::start(state);
    let catalog = single_pack_catalog(server.url("model.bin"), "model.bin", &payload, Compression::None);
    let dir = TempDir::new("auto-resume");

    let outcome = packs::download_in(&catalog, dir.path(), "model.bin", &Control::new(), &test_options(), |_| {}).unwrap();
    assert_eq!(outcome, Outcome::Finished);
    assert_eq!(fs::read(dir.path().join("model.bin")).unwrap(), payload);
    let reqs = server.requests();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[1].range.as_deref(), Some(format!("bytes={cut}-").as_str()));
    assert_eq!(reqs[1].if_range.as_deref(), Some("\"v1\""));
}

#[test]
fn file_changed_on_server_restarts_cleanly() {
    let v1: Vec<u8> = vec![b'A'; 64_000];
    let v2: Vec<u8> = (0..64_000u32).map(|i| (b'B' as u32 + (i % 20)) as u8).collect();

    let mut state = default_state(v1.clone());
    state.cut_after = Some(30_000);
    let server = LocalServer::start(state);

    let dir = TempDir::new("file-changed");
    let cat_v1 = single_pack_catalog(server.url("data.bin"), "data.bin", &v1, Compression::None);
    let mut no_retry = test_options();
    no_retry.max_retries = 0;
    assert!(packs::download_in(&cat_v1, dir.path(), "tinyasr-test", &Control::new(), &no_retry, |_| {}).is_err());
    assert_eq!(fs::metadata(download::part_path(dir.path(), "data.bin")).unwrap().len(), 30_000);

    // Server updates the file and its ETag; catalog now expects v2.
    {
        let mut guard = server.state.lock().unwrap();
        guard.body = v2.clone();
        guard.etag = "\"v2\"".into();
        guard.cut_after = None;
    }
    let cat_v2 = single_pack_catalog(server.url("data.bin"), "data.bin", &v2, Compression::None);
    let outcome = packs::download_in(&cat_v2, dir.path(), "tinyasr-test", &Control::new(), &test_options(), |_| {}).unwrap();
    assert_eq!(outcome, Outcome::Finished);
    assert_eq!(fs::read(dir.path().join("data.bin")).unwrap(), v2);

    // Verify client sent If-Range: "v1" and accepted the server's 200 OK full restart.
    let reqs = server.requests();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[1].range.as_deref(), Some("bytes=30000-"));
    assert_eq!(reqs[1].if_range.as_deref(), Some("\"v1\""));
}

#[test]
fn server_ignoring_if_range_with_new_etag_restarts() {
    let v1: Vec<u8> = vec![b'X'; 40_000];
    let v2: Vec<u8> = vec![b'Y'; 40_000];

    let mut state = default_state(v1.clone());
    state.cut_after = Some(16_000);
    let server = LocalServer::start(state);

    let dir = TempDir::new("etag-mismatch-206");
    let cat_v1 = single_pack_catalog(server.url("data.bin"), "data.bin", &v1, Compression::None);
    let mut no_retry = test_options();
    no_retry.max_retries = 0;
    assert!(packs::download_in(&cat_v1, dir.path(), "tinyasr-test", &Control::new(), &no_retry, |_| {}).is_err());

    {
        let mut guard = server.state.lock().unwrap();
        guard.body = v2.clone();
        guard.etag = "\"v2\"".into();
        guard.ignore_if_range_with_206 = true;
    }
    let cat_v2 = single_pack_catalog(server.url("data.bin"), "data.bin", &v2, Compression::None);
    let outcome = packs::download_in(&cat_v2, dir.path(), "tinyasr-test", &Control::new(), &test_options(), |_| {}).unwrap();
    assert_eq!(outcome, Outcome::Finished);
    assert_eq!(fs::read(dir.path().join("data.bin")).unwrap(), v2);
}

#[test]
fn wrong_sha256_is_refused_and_never_reaches_final_name() {
    let payload: Vec<u8> = vec![42u8; 32_768];
    let server = LocalServer::start(default_state(payload.clone()));
    let mut catalog = single_pack_catalog(server.url("bad.bin"), "bad.bin", &payload, Compression::None);
    catalog.entries[0].files[0].sha256 = "0".repeat(64);
    let dir = TempDir::new("wrong-sha");

    let err = packs::download_in(&catalog, dir.path(), "tinyasr-test", &Control::new(), &test_options(), |_| {}).unwrap_err();
    assert_eq!(err, "damaged");
    assert!(!dir.path().join("bad.bin").exists());
    assert!(!download::part_path(dir.path(), "bad.bin").exists());
}

#[test]
fn no_range_support_restarts_from_zero_cleanly() {
    let payload: Vec<u8> = (0..50_000u32).map(|i| (i % 199) as u8).collect();
    let mut state = default_state(payload.clone());
    state.support_range = false;
    let server = LocalServer::start(state);
    let catalog = single_pack_catalog(server.url("norange.bin"), "norange.bin", &payload, Compression::None);
    let dir = TempDir::new("no-range");

    // Pre-seed a partial file as if a previous run stopped midway.
    fs::write(download::part_path(dir.path(), "norange.bin"), &payload[..12_000]).unwrap();

    let outcome = packs::download_in(&catalog, dir.path(), "tinyasr-test", &Control::new(), &test_options(), |_| {}).unwrap();
    assert_eq!(outcome, Outcome::Finished);
    assert_eq!(fs::read(dir.path().join("norange.bin")).unwrap(), payload);
    assert_eq!(server.requests().len(), 1);
    assert_eq!(server.requests()[0].range.as_deref(), Some("bytes=12000-"));
}

#[test]
fn no_answer_times_out_and_retries_three_times_with_growing_wait() {
    let payload = vec![1u8; 4096];
    let mut state = default_state(payload.clone());
    state.stall = true;
    let server = LocalServer::start(state);
    let catalog = single_pack_catalog(server.url("stall.bin"), "stall.bin", &payload, Compression::None);
    let dir = TempDir::new("no-answer");

    let mut opts = test_options();
    opts.stall_timeout = Duration::from_millis(120);
    opts.max_retries = 3;
    opts.initial_backoff = Duration::from_millis(60);

    let err = packs::download_in(&catalog, dir.path(), "tinyasr-test", &Control::new(), &opts, |_| {}).unwrap_err();
    assert_eq!(err, "download");

    let reqs = server.requests();
    assert_eq!(reqs.len(), 4, "expected 1 initial try + 3 retries, got {}", reqs.len());
    let gap1 = reqs[1].at.duration_since(reqs[0].at);
    let gap2 = reqs[2].at.duration_since(reqs[1].at);
    let gap3 = reqs[3].at.duration_since(reqs[2].at);
    // Each gap = stall_timeout (~120ms) + backoff (60ms, 120ms, 240ms).
    assert!(gap3 > gap1, "expected growing wait: gap1={gap1:?}, gap2={gap2:?}, gap3={gap3:?}");
}

#[test]
fn pause_keeps_part_and_resumes_from_offset() {
    let payload: Vec<u8> = (0..160_000u32).map(|i| (i % 233) as u8).collect();
    let mut state = default_state(payload.clone());
    state.chunk_size = 4096;
    state.chunk_delay = Duration::from_millis(10);
    let server = LocalServer::start(state);
    let catalog = single_pack_catalog(server.url("slow.bin"), "slow.bin", &payload, Compression::None);
    let dir = TempDir::new("pause-resume");

    let control = Control::new();
    let paused_control = control.clone();
    let outcome = packs::download_in(&catalog, dir.path(), "tinyasr-test", &control, &test_options(), move |p| {
        if p.bytes >= 20_000 {
            paused_control.pause();
        }
    })
    .unwrap();

    let paused_bytes = match outcome {
        Outcome::Paused { bytes, total } => {
            assert_eq!(total, payload.len() as u64);
            assert!(bytes >= 20_000 && bytes < total);
            bytes
        }
        other => panic!("expected Paused, got {other:?}"),
    };
    assert!(!dir.path().join("slow.bin").exists());
    assert_eq!(fs::metadata(download::part_path(dir.path(), "slow.bin")).unwrap().len(), paused_bytes);

    let listed = packs::all_in(&catalog, dir.path());
    assert_eq!(listed[0]["state"], "partial");
    assert_eq!(listed[0]["downloaded"], paused_bytes);

    // Speed up server and resume.
    server.state.lock().unwrap().chunk_delay = Duration::ZERO;
    let resumed = packs::download_in(&catalog, dir.path(), "tinyasr-test", &Control::new(), &test_options(), |_| {}).unwrap();
    assert_eq!(resumed, Outcome::Finished);
    assert_eq!(fs::read(dir.path().join("slow.bin")).unwrap(), payload);

    let reqs = server.requests();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[1].range.as_deref(), Some(format!("bytes={paused_bytes}-").as_str()));
}

#[test]
fn cancel_removes_part_and_reports_missing() {
    let payload: Vec<u8> = vec![9u8; 160_000];
    let mut state = default_state(payload.clone());
    state.chunk_size = 4096;
    state.chunk_delay = Duration::from_millis(10);
    let server = LocalServer::start(state);
    let catalog = single_pack_catalog(server.url("cancel.bin"), "cancel.bin", &payload, Compression::None);
    let dir = TempDir::new("cancel");

    let control = Control::new();
    let cancel_control = control.clone();
    let outcome = packs::download_in(&catalog, dir.path(), "tinyasr-test", &control, &test_options(), move |p| {
        if p.bytes >= 16_000 {
            cancel_control.cancel();
        }
    })
    .unwrap();
    assert_eq!(outcome, Outcome::Cancelled);
    assert!(!dir.path().join("cancel.bin").exists());
    assert!(!download::part_path(dir.path(), "cancel.bin").exists());
    assert!(!download::meta_path(dir.path(), "cancel.bin").exists());

    let listed = packs::all_in(&catalog, dir.path());
    assert_eq!(listed[0]["state"], "missing");
    assert_eq!(listed[0]["downloaded"], 0);
}

#[test]
fn refuses_when_disk_lacks_room() {
    let payload = vec![7u8; 64_000];
    let server = LocalServer::start(default_state(payload.clone()));
    let catalog = single_pack_catalog(server.url("big.bin"), "big.bin", &payload, Compression::None);
    let dir = TempDir::new("no-room");

    let mut opts = test_options();
    opts.free_space = |_| Some(1024);

    let err = packs::download_in(&catalog, dir.path(), "tinyasr-test", &Control::new(), &opts, |_| {}).unwrap_err();
    assert_eq!(err, "no-space");
    assert!(server.requests().is_empty(), "must refuse before contacting server");
    assert!(!download::part_path(dir.path(), "big.bin").exists());
}

#[test]
fn old_folder_with_packs_already_there() {
    let dir = TempDir::new("old-folder");
    fs::write(dir.path().join(packs::VOICE), b"vad").unwrap();
    fs::write(dir.path().join(packs::LANGUAGE), b"lid").unwrap();
    fs::write(dir.path().join("en-es-it-pt.tzf"), b"pack").unwrap();

    let embedded = Catalog::embedded();
    assert!(packs::shared_ready_in(dir.path()));

    let listed = packs::all_in(&embedded, dir.path());
    let arr = listed.as_array().unwrap();
    let pt = arr.iter().find(|p| p["file"] == "en-es-it-pt.tzf").unwrap();
    assert_eq!(pt["id"], "tinyasr-en-es-it-pt");
    assert_eq!(pt["installed"], true);
    assert_eq!(pt["state"], "ready");
    assert_eq!(pt["downloaded"], pt["bytes"]);

    let fr = arr.iter().find(|p| p["file"] == "fr-de.tzf").unwrap();
    assert_eq!(fr["installed"], false);
    assert_eq!(fr["state"], "missing");
    assert_eq!(fr["downloaded"], 0);

    let covered = packs::covering_in(&embedded, dir.path(), &["pt".into(), "en".into()], true).unwrap();
    assert_eq!(covered, vec![dir.path().join("en-es-it-pt.tzf")]);

    // Downloading an already-installed pack (by legacy filename OR declarative id) skips network.
    let mut opts = test_options();
    opts.allow_localhost_http = false;
    assert_eq!(
        packs::download_in(&embedded, dir.path(), "en-es-it-pt.tzf", &Control::new(), &opts, |_| {}).unwrap(),
        Outcome::Finished
    );
    assert_eq!(
        packs::download_in(&embedded, dir.path(), "tinyasr-en-es-it-pt", &Control::new(), &opts, |_| {}).unwrap(),
        Outcome::Finished
    );
}

#[test]
fn https_only_and_redirect_downgrade_blocked() {
    assert!(validate_url("https://huggingface.co/file.gz", false).is_ok());
    assert!(validate_url("http://example.com/file.gz", false).is_err());
    assert!(validate_url("http://example.com/file.gz", true).is_err());
    assert!(validate_url("http://localhost:8080/file.gz", false).is_err());
    assert!(validate_url("http://localhost:8080/file.gz", true).is_ok());
    assert!(validate_url("http://localhost@evil.com/file.gz", true).is_err());
    assert!(validate_url("file:///etc/passwd", true).is_err());

    let payload = vec![1u8; 64];
    let mut state = default_state(payload.clone());
    state.redirect_to = Some("http://example.com/downgrade.bin".into());
    let server = LocalServer::start(state);
    let catalog = single_pack_catalog(server.url("start"), "out.bin", &payload, Compression::None);
    let dir = TempDir::new("redirect-downgrade");

    let err = packs::download_in(&catalog, dir.path(), "tinyasr-test", &Control::new(), &test_options(), |_| {}).unwrap_err();
    assert_eq!(err, "insecure-url");
}

#[test]
fn catalog_refuses_unknown_fields_and_commands_and_supports_large_models() {
    // Embedded catalog must parse cleanly and contain all 38 TinyASR packs + 2 shared deps.
    let embedded = Catalog::embedded();
    assert_eq!(embedded.entries.len(), 40);
    assert_eq!(embedded.packs().count(), 38);
    assert!(embedded.find("tinyasr-en-es-it-pt").is_some());
    assert!(embedded.find("en-es-it-pt.tzf").is_some());

    // Any command or unknown field (including removed min_ram_mb) must be rejected.
    for bad_field in [
        r#""run": "rm -rf /""#,
        r#""command": "sh -c id""#,
        r#""min_ram_mb": 120"#,
        r#""unknown_extra": true"#,
    ] {
        let json = format!(
            r#"{{
              "schema": 1,
              "version": "1",
              "entries": [{{
                "id": "x",
                "name": "X",
                "kind": "tinyasr",
                {bad_field},
                "license": {{ "spdx": "MIT", "url": "https://opensource.org/licenses/MIT" }},
                "size": 10,
                "files": [{{
                  "path": "x.tzf",
                  "url": "https://example.com/x.tzf",
                  "size": 10,
                  "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                }}]
              }}]
            }}"#
        );
        assert!(Catalog::parse(&json).is_err(), "expected failure for {bad_field}");
    }

    // Room for ~1 GB models: parses cleanly and `models::all_with` reports missing / partial / ready.
    let big_size: u64 = 1_073_741_824;
    let json = format!(
        r#"{{
          "schema": 1,
          "version": "1",
          "entries": [{{
            "id": "whisper-large-turbo",
            "name": "Whisper Large Turbo",
            "kind": "whisper_ggml",
            "languages": [{{ "code": "pt", "name": "Portuguese" }}],
            "license": {{ "spdx": "MIT", "url": "https://opensource.org/licenses/MIT" }},
            "size": {big_size},
            "files": [{{
              "path": "ggml-large-v3-turbo.bin",
              "url": "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo.bin",
              "size": {big_size},
              "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
            }}]
          }}]
        }}"#
    );
    let cat = Catalog::parse(&json).unwrap();
    let data_dir = TempDir::new("model-state");
    let recipes_dir = TempDir::new("recipes");

    let list = models::all_with(&cat, data_dir.path(), recipes_dir.path());
    assert_eq!(list[0]["id"], "whisper-large-turbo");
    assert_eq!(list[0]["state"], "missing");
    assert_eq!(list[0]["downloaded"], 0);

    fs::write(download::part_path(data_dir.path(), "ggml-large-v3-turbo.bin"), vec![0u8; 4096]).unwrap();
    let list = models::all_with(&cat, data_dir.path(), recipes_dir.path());
    assert_eq!(list[0]["state"], "partial");
    assert_eq!(list[0]["downloaded"], 4096);

    download::remove_partial(data_dir.path(), "ggml-large-v3-turbo.bin");
    fs::write(data_dir.path().join("ggml-large-v3-turbo.bin"), b"ok").unwrap();
    let list = models::all_with(&cat, data_dir.path(), recipes_dir.path());
    assert_eq!(list[0]["state"], "ready");
    assert_eq!(list[0]["downloaded"], big_size);
}

#[test]
fn suggest_picks_tinyasr_pack_for_system_language_and_flags_multiple() {
    let embedded = Catalog::embedded();
    let dir = TempDir::new("suggest");

    let pt = suggest(&embedded, &["pt_BR.UTF-8".into()], dir.path()).unwrap();
    assert_eq!(pt["id"], "tinyasr-en-es-it-pt");
    assert_eq!(pt["file"], "en-es-it-pt.tzf");
    assert_eq!(pt["kind"], "tinyasr");
    assert_eq!(pt["language"], "pt");
    assert_eq!(pt["multiple"], false);

    let ja = suggest(&embedded, &["ja_JP.UTF-8".into()], dir.path()).unwrap();
    assert_eq!(ja["id"], "tinyasr-ja");
    assert_eq!(ja["multiple"], false);

    let same = suggest(&embedded, &["pt_BR".into(), "pt".into()], dir.path()).unwrap();
    assert_eq!(same["id"], "tinyasr-en-es-it-pt");
    assert_eq!(same["multiple"], false);

    let multi = suggest(&embedded, &["pt_BR.UTF-8".into(), "en_US.UTF-8".into()], dir.path()).unwrap();
    assert_eq!(multi["id"], "tinyasr-en-es-it-pt");
    assert_eq!(multi["multiple"], true);
    assert_eq!(multi["why"], "multiple");

    let en_fallback = suggest(&embedded, &["C".into()], dir.path()).unwrap();
    assert_eq!(en_fallback["id"], "tinyasr-en-fa");
    assert_eq!(en_fallback["multiple"], false);
    assert_eq!(en_fallback["language"], "en");
}

fn fake_whisper_gguf(total_len: usize) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(total_len);
    bytes.extend_from_slice(b"GGUF");
    bytes.extend_from_slice(&3u32.to_le_bytes());
    bytes.extend_from_slice(&0u64.to_le_bytes());
    bytes.extend_from_slice(&1u64.to_le_bytes());
    let key = b"general.architecture";
    bytes.extend_from_slice(&(key.len() as u64).to_le_bytes());
    bytes.extend_from_slice(key);
    bytes.extend_from_slice(&8u32.to_le_bytes());
    let arch = b"whisper";
    bytes.extend_from_slice(&(arch.len() as u64).to_le_bytes());
    bytes.extend_from_slice(arch);
    if bytes.len() < total_len {
        bytes.resize(total_len, 0x55);
    }
    bytes
}

#[test]
fn model_url_download_checks_hf_linked_etag_sha256_on_redirect() {
    let payload = fake_whisper_gguf(64_000);
    let sha = sha256_hex(&payload);
    let cdn = LocalServer::start(default_state(payload.clone()));

    let mut hf_state = default_state(Vec::new());
    hf_state.redirect_to = Some(cdn.url("blob"));
    hf_state.linked_etag = Some(sha.clone());
    hf_state.linked_size = Some(payload.len() as u64);
    let hf = LocalServer::start(hf_state);

    let dir = TempDir::new("hf-linked-etag-ok");
    let recipes = dir.path().join("recipes");
    let files = dir.path().join("files");
    let recipe = serde_json::json!({ "name": "Tiny HF", "url": hf.url("whisper-tiny.gguf") }).to_string();

    let mut progress = Vec::new();
    let out = models::add_in(&recipes, &files, &recipe, &Control::new(), &test_options(), |p| progress.push(p)).unwrap();
    assert_eq!(out, models::AddOutcome::Added("tiny-hf".into()));
    assert_eq!(fs::read(files.join("whisper-tiny.gguf")).unwrap(), payload);
    let last = progress.last().unwrap();
    assert_eq!(last.value, 1.0);
    assert_eq!(last.bytes, payload.len() as u64);
    assert_eq!(last.total, payload.len() as u64);

    // Wrong x-linked-etag must fail as "damaged" and leave no file or part behind.
    let mut bad_hf_state = default_state(Vec::new());
    bad_hf_state.redirect_to = Some(cdn.url("blob"));
    bad_hf_state.linked_etag = Some("0".repeat(64));
    bad_hf_state.linked_size = Some(payload.len() as u64);
    let bad_hf = LocalServer::start(bad_hf_state);
    let dir2 = TempDir::new("hf-linked-etag-bad");
    let bad_recipe = serde_json::json!({ "name": "Bad HF", "url": bad_hf.url("bad.gguf") }).to_string();
    let err = models::add_in(&dir2.path().join("r"), &dir2.path().join("f"), &bad_recipe, &Control::new(), &test_options(), |_| {}).unwrap_err();
    assert_eq!(err, "damaged");
    assert!(!dir2.path().join("f/bad.gguf").exists());
    assert!(!download::part_path(&dir2.path().join("f"), "bad.gguf").exists());
}

#[test]
fn model_url_without_etag_validates_model_and_supports_pause_resume_cancel() {
    // Non-model payload without x-linked-etag is rejected as "model-file".
    let junk = vec![b'Z'; 4096];
    let junk_server = LocalServer::start(default_state(junk));
    let dir_junk = TempDir::new("url-not-model");
    let junk_recipe = serde_json::json!({ "name": "Junk", "url": junk_server.url("fake.gguf") }).to_string();
    let err = models::add_in(
        &dir_junk.path().join("r"),
        &dir_junk.path().join("f"),
        &junk_recipe,
        &Control::new(),
        &test_options(),
        |_| {},
    )
    .unwrap_err();
    assert_eq!(err, "model-file");
    assert!(!dir_junk.path().join("f/fake.gguf").exists());

    // Valid model without x-linked-etag: pause keeps .part, resume finishes with Range, cancel removes .part.
    let payload = fake_whisper_gguf(120_000);
    let mut state = default_state(payload.clone());
    state.chunk_size = 4096;
    state.chunk_delay = Duration::from_millis(8);
    let server = LocalServer::start(state);

    let dir = TempDir::new("url-pause-resume");
    let recipes = dir.path().join("recipes");
    let files = dir.path().join("files");
    let recipe = serde_json::json!({ "name": "Resumable", "url": server.url("resumable.gguf") }).to_string();

    let control = Control::new();
    let stopper = control.clone();
    let paused = models::add_in(&recipes, &files, &recipe, &control, &test_options(), move |p| {
        if p.bytes >= 20_000 {
            stopper.pause();
        }
    })
    .unwrap();
    let paused_bytes = match paused {
        models::AddOutcome::Paused { bytes, total } => {
            assert_eq!(total, payload.len() as u64);
            assert!(bytes >= 20_000 && bytes < total);
            bytes
        }
        other => panic!("expected Paused, got {other:?}"),
    };
    assert_eq!(fs::metadata(download::part_path(&files, "resumable.gguf")).unwrap().len(), paused_bytes);
    assert!(!files.join("resumable.gguf").exists());

    // Resume from where it stopped.
    server.state.lock().unwrap().chunk_delay = Duration::ZERO;
    let finished = models::add_in(&recipes, &files, &recipe, &Control::new(), &test_options(), |_| {}).unwrap();
    assert_eq!(finished, models::AddOutcome::Added("resumable".into()));
    assert_eq!(fs::read(files.join("resumable.gguf")).unwrap(), payload);
    let reqs = server.requests();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[1].range.as_deref(), Some(format!("bytes={paused_bytes}-").as_str()));

    // Cancel removes .part cleanly.
    server.state.lock().unwrap().chunk_delay = Duration::from_millis(8);
    let dir_c = TempDir::new("url-cancel");
    let files_c = dir_c.path().join("files");
    let c_ctrl = Control::new();
    let c_stop = c_ctrl.clone();
    let cancelled = models::add_in(&dir_c.path().join("recipes"), &files_c, &recipe, &c_ctrl, &test_options(), move |p| {
        if p.bytes >= 12_000 {
            c_stop.cancel();
        }
    })
    .unwrap();
    assert_eq!(cancelled, models::AddOutcome::Cancelled);
    assert!(!files_c.join("resumable.gguf").exists());
    assert!(!download::part_path(&files_c, "resumable.gguf").exists());
}

#[test]
fn add_model_stdin_reads_recipe_without_eating_pause_order() {
    let input = b"{\"name\":\"M\",\"url\":\"https://example.com/m.gguf\"}\npause\n";
    let mut reader = BufReader::new(&input[..]);
    let recipe = crate::read_recipe_json(&mut reader).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&recipe).unwrap();
    assert_eq!(parsed["name"], "M");
    let mut next = String::new();
    reader.read_line(&mut next).unwrap();
    assert_eq!(next.trim(), "pause");

    let pretty = b"{\n  \"name\": \"Pretty\",\n  \"run\": \"http://localhost:8000\"\n}\n";
    let mut reader2 = BufReader::new(&pretty[..]);
    let recipe2 = crate::read_recipe_json(&mut reader2).unwrap();
    let parsed2: serde_json::Value = serde_json::from_str(&recipe2).unwrap();
    assert_eq!(parsed2["name"], "Pretty");
}

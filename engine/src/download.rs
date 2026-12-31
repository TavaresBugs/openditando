//! Resumable, verified, cross-platform file downloader built on ureq (rustls), sha2 and flate2.
//! Keeps `.part` on pause, interruption or failure; deletes it only on cancel, corruption or completion.

use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Once,
        atomic::{AtomicU8, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use crate::catalog::{Compression, FileSpec, validate_url};

const BUFFER_SIZE: usize = 64 * 1024;
const MAX_REDIRECTS: usize = 10;

pub const CONTROL_RUNNING: u8 = 0;
pub const CONTROL_PAUSED: u8 = 1;
pub const CONTROL_CANCELLED: u8 = 2;

#[derive(Clone, Default)]
pub struct Control(Arc<AtomicU8>);

impl Control {
    pub fn new() -> Self {
        Self(Arc::new(AtomicU8::new(CONTROL_RUNNING)))
    }

    pub fn pause(&self) {
        let _ = self.0.compare_exchange(CONTROL_RUNNING, CONTROL_PAUSED, Ordering::SeqCst, Ordering::SeqCst);
    }

    pub fn cancel(&self) {
        self.0.store(CONTROL_CANCELLED, Ordering::SeqCst);
    }

    pub fn state(&self) -> u8 {
        self.0.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Progress {
    pub value: f64,
    pub bytes: u64,
    pub total: u64,
    pub rate: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Finished,
    Paused { bytes: u64, total: u64 },
    Cancelled,
}

#[derive(Clone)]
pub struct Options {
    pub stall_timeout: Duration,
    pub max_retries: usize,
    pub initial_backoff: Duration,
    pub allow_localhost_http: bool,
    pub progress_interval: Duration,
    pub free_space: fn(&Path) -> Option<u64>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            stall_timeout: Duration::from_secs(30),
            max_retries: 3,
            initial_backoff: Duration::from_secs(1),
            allow_localhost_http: false,
            progress_interval: Duration::from_millis(120),
            free_space: available_space,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct PartMeta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    etag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_modified: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    size: Option<u64>,
}

impl PartMeta {
    /// RFC 9110: If-Range accepts a strong ETag or an HTTP-date Last-Modified, never a weak ETag.
    fn if_range(&self) -> Option<&str> {
        if let Some(etag) = self.etag.as_deref()
            && !etag.is_empty()
            && !etag.starts_with("W/")
            && !etag.starts_with("w/")
        {
            return Some(etag);
        }
        self.last_modified.as_deref().filter(|value| !value.is_empty())
    }
}

pub fn part_path(folder: &Path, rel: &str) -> PathBuf {
    folder.join(format!("{rel}.part"))
}

pub fn meta_path(folder: &Path, rel: &str) -> PathBuf {
    folder.join(format!("{rel}.part.meta"))
}

pub fn tmp_path(folder: &Path, rel: &str) -> PathBuf {
    folder.join(format!("{rel}.tmp"))
}

pub fn remove_partial(folder: &Path, rel: &str) {
    let _ = fs::remove_file(part_path(folder, rel));
    let _ = fs::remove_file(meta_path(folder, rel));
    let _ = fs::remove_file(tmp_path(folder, rel));
    // Also clean legacy `.gz.part` if an older version left one behind.
    let legacy = folder.join(rel).with_extension("gz.part");
    if legacy != folder.join(rel) {
        let _ = fs::remove_file(legacy);
    }
}

pub fn ensure_tls_provider() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

fn build_agent(options: &Options) -> ureq::Agent {
    ensure_tls_provider();
    let config = ureq::Agent::config_builder()
        .timeout_connect(Some(options.stall_timeout))
        .timeout_recv_response(Some(options.stall_timeout))
        .timeout_per_read(Some(options.stall_timeout))
        .timeout_per_write(Some(options.stall_timeout))
        .max_redirects(0)
        .http_status_as_error(false)
        .build();
    ureq::Agent::new_with_config(config)
}

/// Downloads a single file from `url` into `destination` with resume, pause/cancel, disk space check,
/// Hugging Face `x-linked-etag` SHA-256 verification when present, size check, and caller validation.
pub fn fetch_url(
    url: &str,
    destination: &Path,
    control: &Control,
    options: &Options,
    verify: impl Fn(&Path) -> Result<(), String>,
    mut on_progress: impl FnMut(Progress),
) -> Result<Outcome, String> {
    validate_url(url, options.allow_localhost_http)?;
    let folder = destination.parent().unwrap_or_else(|| Path::new("."));
    let rel = destination
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "model-file".to_string())?;
    fs::create_dir_all(folder).map_err(|error| error.to_string())?;

    let part = part_path(folder, rel);
    let meta_file = meta_path(folder, rel);
    let agent = build_agent(options);
    let mut tracker = RateTracker::new(options.progress_interval);

    let initial_meta = read_meta(&meta_file);
    let initial_offset = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let mut known_total = initial_meta.size.unwrap_or(0);
    let mut known_sha256 = initial_meta.sha256.clone();

    on_progress(Progress {
        value: if known_total == 0 { 0.0 } else { ratio(initial_offset, known_total) },
        bytes: initial_offset,
        total: known_total,
        rate: 0,
    });

    let mut retries_without_progress = 0usize;
    let mut range_resets = 0usize;
    let mut total_attempts = 0usize;
    let max_total_attempts = options.max_retries.saturating_add(5);

    loop {
        if let Some(stopped) = check_control(control, &part, folder, rel) {
            return Ok(match stopped {
                FileOutcome::Paused(bytes) => Outcome::Paused { bytes, total: known_total },
                FileOutcome::Cancelled => Outcome::Cancelled,
                FileOutcome::Done => Outcome::Finished,
            });
        }

        let offset = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        let saved_meta = read_meta(&meta_file);
        if known_total == 0
            && let Some(size) = saved_meta.size
        {
            known_total = size;
        }
        if known_sha256.is_none() {
            known_sha256 = saved_meta.sha256.clone();
        }
        if known_total > 0 && offset > known_total {
            remove_partial(folder, rel);
            continue;
        }
        if known_total > 0 && offset == known_total {
            break;
        }

        let attempt = download_url_attempt(
            &agent,
            url,
            &part,
            &meta_file,
            folder,
            offset,
            &saved_meta,
            &mut known_total,
            &mut known_sha256,
            control,
            options,
            &mut |written, total, added| {
                if let Some(rate) = tracker.record(added) {
                    let value = if total == 0 { 0.0 } else { ratio(written, total) };
                    on_progress(Progress { value, bytes: written, total, rate });
                }
            },
        );

        match attempt {
            AttemptResult::Complete => break,
            AttemptResult::Paused(done) => return Ok(Outcome::Paused { bytes: done, total: known_total }),
            AttemptResult::Cancelled => {
                remove_partial(folder, rel);
                return Ok(Outcome::Cancelled);
            }
            AttemptResult::ResetRange => {
                remove_partial(folder, rel);
                range_resets += 1;
                if range_resets > 2 {
                    return Err("download".into());
                }
                continue;
            }
            AttemptResult::Fatal(code) => return Err(code),
            AttemptResult::Retryable { made_progress } => {
                total_attempts += 1;
                if made_progress {
                    retries_without_progress = 0;
                } else {
                    retries_without_progress += 1;
                }
                if options.max_retries == 0
                    || retries_without_progress > options.max_retries
                    || total_attempts >= max_total_attempts
                {
                    return Err("download".into());
                }
                let shift = retries_without_progress.saturating_sub(1).min(5) as u32;
                let wait = options.initial_backoff.saturating_mul(1u32 << shift);
                if let Some(stopped) = sleep_with_control(wait, control, &part, folder, rel) {
                    return Ok(match stopped {
                        FileOutcome::Paused(bytes) => Outcome::Paused { bytes, total: known_total },
                        FileOutcome::Cancelled => Outcome::Cancelled,
                        FileOutcome::Done => Outcome::Finished,
                    });
                }
            }
        }
    }

    if let Some(stopped) = check_control(control, &part, folder, rel) {
        return Ok(match stopped {
            FileOutcome::Paused(bytes) => Outcome::Paused { bytes, total: known_total },
            FileOutcome::Cancelled => Outcome::Cancelled,
            FileOutcome::Done => Outcome::Finished,
        });
    }

    let actual_size = fs::metadata(&part).map_err(|_| "damaged".to_string())?.len();
    if actual_size == 0 || (known_total > 0 && actual_size != known_total) {
        remove_partial(folder, rel);
        return Err("damaged".into());
    }
    if let Some(expected_sha) = known_sha256.as_deref() {
        let hash = match sha256_file(&part, control) {
            Ok(Some(digest)) => digest,
            Ok(None) => {
                remove_partial(folder, rel);
                return Ok(Outcome::Cancelled);
            }
            Err(_) => {
                remove_partial(folder, rel);
                return Err("damaged".into());
            }
        };
        if !hash.eq_ignore_ascii_case(expected_sha) {
            remove_partial(folder, rel);
            return Err("damaged".into());
        }
    }
    if let Err(code) = verify(&part) {
        remove_partial(folder, rel);
        return Err(code);
    }

    atomic_rename(&part, destination)?;
    let _ = fs::remove_file(&meta_file);
    let final_total = if known_total > 0 { known_total } else { actual_size };
    let rate = tracker.current_rate();
    on_progress(Progress { value: 1.0, bytes: actual_size, total: final_total, rate });
    Ok(Outcome::Finished)
}

#[allow(clippy::too_many_arguments)]
fn download_url_attempt(
    agent: &ureq::Agent,
    initial_url: &str,
    part: &Path,
    meta_file: &Path,
    folder: &Path,
    offset: u64,
    saved_meta: &PartMeta,
    known_total: &mut u64,
    known_sha256: &mut Option<String>,
    control: &Control,
    options: &Options,
    report: &mut impl FnMut(u64, u64, u64),
) -> AttemptResult {
    let (response, hints) = match send_with_redirects(agent, initial_url, offset, saved_meta.if_range(), options) {
        Ok(result) => result,
        Err(SendError::Insecure) => return AttemptResult::Fatal("insecure-url".into()),
        Err(SendError::Retryable) => return AttemptResult::Retryable { made_progress: false },
    };

    if let Some(sha) = hints.sha256 {
        if let Some(prev) = known_sha256.as_deref()
            && !prev.eq_ignore_ascii_case(&sha)
            && offset > 0
        {
            *known_sha256 = Some(sha);
            return AttemptResult::ResetRange;
        }
        *known_sha256 = Some(sha);
    }
    if let Some(size) = hints.size {
        if *known_total > 0 && *known_total != size && offset > 0 {
            *known_total = size;
            return AttemptResult::ResetRange;
        }
        *known_total = size;
    }

    let status = response.status().as_u16();
    let resp_etag = header_str(&response, "etag").map(String::from);
    let resp_last_mod = header_str(&response, "last-modified").map(String::from);
    let resp_content_len = header_str(&response, "content-length").and_then(|s| s.parse::<u64>().ok());
    let resp_content_range = header_str(&response, "content-range").map(String::from);

    let (mut writer, mut written, expected_body_len) = match status {
        206 if offset > 0 => {
            let Some((start, end, total)) = resp_content_range.as_deref().and_then(parse_content_range) else {
                return AttemptResult::ResetRange;
            };
            if start != offset {
                return AttemptResult::ResetRange;
            }
            if let Some(total) = total {
                if *known_total > 0 && *known_total != total {
                    return AttemptResult::ResetRange;
                }
                *known_total = total;
            }
            if validator_changed(saved_meta, resp_etag.as_deref(), resp_last_mod.as_deref()) {
                return AttemptResult::ResetRange;
            }
            let expected = resp_content_len.or_else(|| end.checked_sub(start).and_then(|d| d.checked_add(1)));
            if let Some(remaining) = expected
                && let Some(free) = (options.free_space)(folder)
                && free < remaining
            {
                return AttemptResult::Fatal("no-space".into());
            }
            let updated_meta = PartMeta {
                etag: resp_etag.or_else(|| saved_meta.etag.clone()),
                last_modified: resp_last_mod.or_else(|| saved_meta.last_modified.clone()),
                sha256: known_sha256.clone(),
                size: (*known_total > 0).then_some(*known_total),
            };
            write_meta(meta_file, &updated_meta);
            let mut f = match OpenOptions::new().write(true).open(part) {
                Ok(f) => f,
                Err(error) => return AttemptResult::Fatal(error.to_string()),
            };
            if f.set_len(offset).is_err() || f.seek(SeekFrom::Start(offset)).is_err() {
                return AttemptResult::Fatal("download".into());
            }
            (f, offset, expected)
        }
        200 => {
            if let Some(len) = resp_content_len {
                if *known_total == 0 {
                    *known_total = len;
                } else if *known_total != len {
                    let _ = fs::remove_file(part);
                    let _ = fs::remove_file(meta_file);
                    return AttemptResult::Fatal("damaged".into());
                }
            }
            if let Some(need) = (*known_total > 0).then_some(*known_total).or(resp_content_len)
                && let Some(free) = (options.free_space)(folder)
                && free < need
            {
                return AttemptResult::Fatal("no-space".into());
            }
            let meta = PartMeta {
                etag: resp_etag,
                last_modified: resp_last_mod,
                sha256: known_sha256.clone(),
                size: (*known_total > 0).then_some(*known_total),
            };
            write_meta(meta_file, &meta);
            let f = match File::create(part) {
                Ok(f) => f,
                Err(error) => return AttemptResult::Fatal(error.to_string()),
            };
            (f, 0u64, resp_content_len)
        }
        416 if offset > 0 => return AttemptResult::ResetRange,
        408 | 429 | 500..=599 => return AttemptResult::Retryable { made_progress: false },
        _ => return AttemptResult::Fatal("download".into()),
    };

    let mut body = response.into_body().into_reader();
    let mut buf = vec![0u8; BUFFER_SIZE];
    let mut body_read = 0u64;

    loop {
        match control.state() {
            CONTROL_PAUSED => {
                let _ = writer.flush();
                return AttemptResult::Paused(written);
            }
            CONTROL_CANCELLED => return AttemptResult::Cancelled,
            _ => {}
        }

        match body.read(&mut buf) {
            Ok(0) => {
                let _ = writer.flush();
                let short_body = expected_body_len.is_some_and(|expected| body_read < expected);
                let short_file = *known_total > 0 && written < *known_total;
                if short_body || short_file {
                    return AttemptResult::Retryable { made_progress: body_read > 0 };
                }
                return AttemptResult::Complete;
            }
            Ok(n) => {
                let chunk = n as u64;
                if *known_total > 0 && written.saturating_add(chunk) > *known_total {
                    drop(writer);
                    let _ = fs::remove_file(part);
                    let _ = fs::remove_file(meta_file);
                    return AttemptResult::Fatal("damaged".into());
                }
                if writer.write_all(&buf[..n]).is_err() {
                    return AttemptResult::Fatal("no-space".into());
                }
                written += chunk;
                body_read += chunk;
                report(written, *known_total, chunk);
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => {
                let _ = writer.flush();
                match control.state() {
                    CONTROL_PAUSED => return AttemptResult::Paused(written),
                    CONTROL_CANCELLED => return AttemptResult::Cancelled,
                    _ => return AttemptResult::Retryable { made_progress: body_read > 0 },
                }
            }
        }
    }
}

/// Downloads a sequence of catalog files into `folder`, skipping those already installed.
pub fn fetch_all(
    folder: &Path,
    files: &[&FileSpec],
    control: &Control,
    options: &Options,
    mut on_progress: impl FnMut(Progress),
) -> Result<Outcome, String> {
    let wanted: Vec<&FileSpec> = files.iter().copied().filter(|file| !folder.join(&file.path).is_file()).collect();
    if wanted.is_empty() {
        on_progress(Progress { value: 1.0, bytes: 0, total: 0, rate: 0 });
        return Ok(Outcome::Finished);
    }

    let total: u64 = wanted.iter().map(|file| file.size).sum();
    check_space(folder, &wanted, options)?;
    fs::create_dir_all(folder).map_err(|error| error.to_string())?;

    let agent = build_agent(options);
    let mut completed_before = 0u64;
    let mut tracker = RateTracker::new(options.progress_interval);

    let initial_partial: u64 = wanted
        .iter()
        .map(|file| fs::metadata(part_path(folder, &file.path)).map(|m| m.len().min(file.size)).unwrap_or(0))
        .sum();
    on_progress(Progress {
        value: ratio(initial_partial, total),
        bytes: initial_partial,
        total,
        rate: 0,
    });

    for file in &wanted {
        match fetch_one(&agent, folder, file, control, options, |file_done, added| {
            let done = (completed_before + file_done).min(total);
            if let Some(rate) = tracker.record(added) {
                on_progress(Progress { value: ratio(done, total), bytes: done, total, rate });
            }
        })? {
            FileOutcome::Done => {
                completed_before += file.size;
                let rate = tracker.current_rate();
                on_progress(Progress {
                    value: ratio(completed_before, total),
                    bytes: completed_before,
                    total,
                    rate,
                });
            }
            FileOutcome::Paused(file_done) => {
                let done = (completed_before + file_done).min(total);
                return Ok(Outcome::Paused { bytes: done, total });
            }
            FileOutcome::Cancelled => {
                for pending in &wanted {
                    if !folder.join(&pending.path).is_file() {
                        remove_partial(folder, &pending.path);
                    }
                }
                return Ok(Outcome::Cancelled);
            }
        }
    }

    let rate = tracker.current_rate();
    on_progress(Progress { value: 1.0, bytes: total, total, rate });
    Ok(Outcome::Finished)
}

enum FileOutcome {
    Done,
    Paused(u64),
    Cancelled,
}

fn fetch_one(
    agent: &ureq::Agent,
    folder: &Path,
    file: &FileSpec,
    control: &Control,
    options: &Options,
    mut report: impl FnMut(u64, u64),
) -> Result<FileOutcome, String> {
    let target = folder.join(&file.path);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let part = part_path(folder, &file.path);
    let meta_file = meta_path(folder, &file.path);
    let urls: Vec<&str> = std::iter::once(file.url.as_str()).chain(file.mirrors.iter().map(String::as_str)).collect();
    for url in &urls {
        validate_url(url, options.allow_localhost_http)?;
    }

    let mut url_index = 0usize;
    let mut retries_without_progress = 0usize;
    let mut range_resets = 0usize;
    let mut total_attempts = 0usize;
    let max_total_attempts = options.max_retries.saturating_add(1).saturating_mul(urls.len()).saturating_add(4);

    loop {
        if let Some(stopped) = check_control(control, &part, folder, &file.path) {
            return Ok(stopped);
        }

        let mut offset = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if file.size > 0 && offset > file.size {
            remove_partial(folder, &file.path);
            offset = 0;
        }
        if file.size > 0 && offset == file.size {
            break;
        }

        let saved_meta = read_meta(&meta_file);
        let url = urls[url_index];
        let attempt_result = download_attempt(
            agent,
            url,
            &part,
            &meta_file,
            file,
            offset,
            &saved_meta,
            control,
            options,
            &mut report,
        );

        match attempt_result {
            AttemptResult::Complete => break,
            AttemptResult::Paused(done) => return Ok(FileOutcome::Paused(done)),
            AttemptResult::Cancelled => {
                remove_partial(folder, &file.path);
                return Ok(FileOutcome::Cancelled);
            }
            AttemptResult::ResetRange => {
                remove_partial(folder, &file.path);
                range_resets += 1;
                if range_resets > 2 {
                    return Err("download".into());
                }
                continue;
            }
            AttemptResult::Fatal(code) => return Err(code),
            AttemptResult::Retryable { made_progress } => {
                total_attempts += 1;
                if made_progress {
                    retries_without_progress = 0;
                } else {
                    retries_without_progress += 1;
                }
                if options.max_retries == 0
                    || retries_without_progress > options.max_retries
                    || total_attempts >= max_total_attempts
                {
                    if url_index + 1 < urls.len() {
                        url_index += 1;
                        retries_without_progress = 0;
                        continue;
                    }
                    return Err("download".into());
                }
                let shift = retries_without_progress.saturating_sub(1).min(5) as u32;
                let wait = options.initial_backoff.saturating_mul(1u32 << shift);
                if let Some(stopped) = sleep_with_control(wait, control, &part, folder, &file.path) {
                    return Ok(stopped);
                }
            }
        }
    }

    if let Some(stopped) = check_control(control, &part, folder, &file.path) {
        return Ok(stopped);
    }

    verify_and_finalize(folder, file, control, options)
}

enum AttemptResult {
    Complete,
    Paused(u64),
    Cancelled,
    ResetRange,
    Retryable { made_progress: bool },
    Fatal(String),
}

#[allow(clippy::too_many_arguments)]
fn download_attempt(
    agent: &ureq::Agent,
    initial_url: &str,
    part: &Path,
    meta_file: &Path,
    file: &FileSpec,
    offset: u64,
    saved_meta: &PartMeta,
    control: &Control,
    options: &Options,
    report: &mut impl FnMut(u64, u64),
) -> AttemptResult {
    let (response, _) = match send_with_redirects(agent, initial_url, offset, saved_meta.if_range(), options) {
        Ok(resp) => resp,
        Err(SendError::Insecure) => return AttemptResult::Fatal("insecure-url".into()),
        Err(SendError::Retryable) => return AttemptResult::Retryable { made_progress: false },
    };

    let status = response.status().as_u16();
    let resp_etag = header_str(&response, "etag").map(String::from);
    let resp_last_mod = header_str(&response, "last-modified").map(String::from);
    let resp_content_len = header_str(&response, "content-length").and_then(|s| s.parse::<u64>().ok());
    let resp_content_range = header_str(&response, "content-range").map(String::from);

    let (mut writer, mut written, expected_body_len) = match status {
        206 if offset > 0 => {
            let Some((start, end, total)) = resp_content_range.as_deref().and_then(parse_content_range) else {
                return AttemptResult::ResetRange;
            };
            if start != offset {
                return AttemptResult::ResetRange;
            }
            if let Some(total) = total
                && file.size > 0
                && total != file.size
            {
                remove_partial(part.parent().unwrap_or_else(|| Path::new(".")), &file.path);
                return AttemptResult::Fatal("damaged".into());
            }
            // Guard against a server that ignores If-Range and sends 206 for a changed file.
            if validator_changed(saved_meta, resp_etag.as_deref(), resp_last_mod.as_deref()) {
                return AttemptResult::ResetRange;
            }
            let updated_meta = PartMeta {
                etag: resp_etag.or_else(|| saved_meta.etag.clone()),
                last_modified: resp_last_mod.or_else(|| saved_meta.last_modified.clone()),
                sha256: None,
                size: None,
            };
            write_meta(meta_file, &updated_meta);
            let mut f = match OpenOptions::new().write(true).open(part) {
                Ok(f) => f,
                Err(error) => return AttemptResult::Fatal(error.to_string()),
            };
            if f.set_len(offset).is_err() || f.seek(SeekFrom::Start(offset)).is_err() {
                return AttemptResult::Fatal("download".into());
            }
            let expected = resp_content_len.or_else(|| end.checked_sub(start).and_then(|d| d.checked_add(1)));
            (f, offset, expected)
        }
        200 => {
            if let Some(len) = resp_content_len
                && file.size > 0
                && len != file.size
            {
                let _ = fs::remove_file(part);
                let _ = fs::remove_file(meta_file);
                return AttemptResult::Fatal("damaged".into());
            }
            write_meta(meta_file, &PartMeta { etag: resp_etag, last_modified: resp_last_mod, sha256: None, size: None });
            let f = match File::create(part) {
                Ok(f) => f,
                Err(error) => return AttemptResult::Fatal(error.to_string()),
            };
            (f, 0u64, resp_content_len)
        }
        416 if offset > 0 => return AttemptResult::ResetRange,
        408 | 429 | 500..=599 => return AttemptResult::Retryable { made_progress: false },
        _ => return AttemptResult::Fatal("download".into()),
    };

    let mut body = response.into_body().into_reader();
    let mut buf = vec![0u8; BUFFER_SIZE];
    let mut body_read = 0u64;

    loop {
        match control.state() {
            CONTROL_PAUSED => {
                let _ = writer.flush();
                return AttemptResult::Paused(written);
            }
            CONTROL_CANCELLED => return AttemptResult::Cancelled,
            _ => {}
        }

        match body.read(&mut buf) {
            Ok(0) => {
                let _ = writer.flush();
                let short_body = expected_body_len.is_some_and(|expected| body_read < expected);
                let short_file = file.size > 0 && written < file.size;
                if short_body || short_file {
                    return AttemptResult::Retryable { made_progress: body_read > 0 };
                }
                return AttemptResult::Complete;
            }
            Ok(n) => {
                let chunk = n as u64;
                if file.size > 0 && written.saturating_add(chunk) > file.size {
                    drop(writer);
                    let _ = fs::remove_file(part);
                    let _ = fs::remove_file(meta_file);
                    return AttemptResult::Fatal("damaged".into());
                }
                if writer.write_all(&buf[..n]).is_err() {
                    return AttemptResult::Fatal("no-space".into());
                }
                written += chunk;
                body_read += chunk;
                report(written, chunk);
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => {
                let _ = writer.flush();
                match control.state() {
                    CONTROL_PAUSED => return AttemptResult::Paused(written),
                    CONTROL_CANCELLED => return AttemptResult::Cancelled,
                    _ => return AttemptResult::Retryable { made_progress: body_read > 0 },
                }
            }
        }
    }
}

enum SendError {
    Insecure,
    Retryable,
}

struct LinkedHints {
    sha256: Option<String>,
    size: Option<u64>,
}

fn parse_sha256_etag(value: &str) -> Option<String> {
    let trimmed = value.trim().trim_matches('"');
    (trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit())).then(|| trimmed.to_ascii_lowercase())
}

fn send_with_redirects(
    agent: &ureq::Agent,
    initial_url: &str,
    offset: u64,
    if_range: Option<&str>,
    options: &Options,
) -> Result<(ureq::http::Response<ureq::Body>, LinkedHints), SendError> {
    let mut url = initial_url.to_string();
    let mut hints = LinkedHints { sha256: None, size: None };
    for _ in 0..=MAX_REDIRECTS {
        validate_url(&url, options.allow_localhost_http).map_err(|_| SendError::Insecure)?;
        let mut req = agent.get(&url);
        if offset > 0 {
            req = req.header("Range", &format!("bytes={offset}-"));
            if let Some(validator) = if_range {
                req = req.header("If-Range", validator);
            }
        }
        let response = req.call().map_err(|_| SendError::Retryable)?;
        if hints.sha256.is_none()
            && let Some(sha) = header_str(&response, "x-linked-etag").and_then(parse_sha256_etag)
        {
            hints.sha256 = Some(sha);
        }
        if hints.size.is_none()
            && let Some(size) = header_str(&response, "x-linked-size").and_then(|s| s.parse::<u64>().ok())
        {
            hints.size = Some(size);
        }
        let status = response.status().as_u16();
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            let Some(location) = header_str(&response, "location") else {
                return Err(SendError::Retryable);
            };
            url = resolve_redirect(&url, location).ok_or(SendError::Insecure)?;
            continue;
        }
        return Ok((response, hints));
    }
    Err(SendError::Retryable)
}

fn resolve_redirect(base: &str, location: &str) -> Option<String> {
    let location = location.trim();
    if location.starts_with("https://") || location.starts_with("http://") {
        return Some(location.to_string());
    }
    let (scheme, rest) = base.split_once("://")?;
    if let Some(without_slashes) = location.strip_prefix("//") {
        return Some(format!("{scheme}://{without_slashes}"));
    }
    let origin_end = rest.find('/').unwrap_or(rest.len());
    let origin = &rest[..origin_end];
    if location.starts_with('/') {
        Some(format!("{scheme}://{origin}{location}"))
    } else {
        let path = &rest[origin_end..];
        let dir = path.rsplit_once('/').map_or("/", |(head, _)| head);
        Some(format!("{scheme}://{origin}{dir}/{location}"))
    }
}

fn header_str<'a>(response: &'a ureq::http::Response<ureq::Body>, name: &str) -> Option<&'a str> {
    response.headers().get(name).and_then(|value| value.to_str().ok()).map(str::trim)
}

fn parse_content_range(value: &str) -> Option<(u64, u64, Option<u64>)> {
    let rest = value.strip_prefix("bytes ")?;
    let (range, total_str) = rest.split_once('/')?;
    let (start_str, end_str) = range.split_once('-')?;
    let start = start_str.parse::<u64>().ok()?;
    let end = end_str.parse::<u64>().ok()?;
    let total = if total_str == "*" { None } else { Some(total_str.parse::<u64>().ok()?) };
    if end < start {
        return None;
    }
    Some((start, end, total))
}

fn validator_changed(saved: &PartMeta, resp_etag: Option<&str>, resp_last_mod: Option<&str>) -> bool {
    if let (Some(a), Some(b)) = (saved.etag.as_deref(), resp_etag)
        && a != b
    {
        return true;
    }
    if let (Some(a), Some(b)) = (saved.last_modified.as_deref(), resp_last_mod)
        && a != b
    {
        return true;
    }
    false
}

fn verify_and_finalize(
    folder: &Path,
    file: &FileSpec,
    control: &Control,
    options: &Options,
) -> Result<FileOutcome, String> {
    let target = folder.join(&file.path);
    let part = part_path(folder, &file.path);
    let meta = meta_path(folder, &file.path);

    let actual_size = fs::metadata(&part).map_err(|_| "damaged".to_string())?.len();
    if file.size > 0 && actual_size != file.size {
        remove_partial(folder, &file.path);
        return Err("damaged".into());
    }

    let hash = match sha256_file(&part, control) {
        Ok(Some(digest)) => digest,
        Ok(None) => {
            remove_partial(folder, &file.path);
            return Ok(FileOutcome::Cancelled);
        }
        Err(_) => {
            remove_partial(folder, &file.path);
            return Err("damaged".into());
        }
    };
    if !hash.eq_ignore_ascii_case(&file.sha256) {
        remove_partial(folder, &file.path);
        return Err("damaged".into());
    }

    match file.compression {
        Compression::None => {
            atomic_rename(&part, &target)?;
            let _ = fs::remove_file(&meta);
            Ok(FileOutcome::Done)
        }
        Compression::Gzip => {
            let unpack_need = file.unpacked_size.unwrap_or(file.size);
            if let Some(free) = (options.free_space)(folder)
                && free < unpack_need
            {
                return Err("no-space".into());
            }
            let tmp = tmp_path(folder, &file.path);
            let unpack_result = unpack_gzip(&part, &tmp, file.unpacked_size, control);
            match unpack_result {
                Ok(true) => {
                    atomic_rename(&tmp, &target)?;
                    let _ = fs::remove_file(&part);
                    let _ = fs::remove_file(&meta);
                    Ok(FileOutcome::Done)
                }
                Ok(false) => {
                    let _ = fs::remove_file(&tmp);
                    remove_partial(folder, &file.path);
                    Ok(FileOutcome::Cancelled)
                }
                Err(code) => {
                    let _ = fs::remove_file(&tmp);
                    if code == "damaged" {
                        remove_partial(folder, &file.path);
                    }
                    Err(code)
                }
            }
        }
    }
}

fn sha256_file(path: &Path, control: &Control) -> io::Result<Option<String>> {
    let mut reader = BufReader::new(File::open(path)?);
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; BUFFER_SIZE];
    loop {
        if control.state() == CONTROL_CANCELLED {
            return Ok(None);
        }
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    Ok(Some(hex))
}

fn unpack_gzip(src: &Path, dst: &Path, expected_size: Option<u64>, control: &Control) -> Result<bool, String> {
    let input = File::open(src).map_err(|_| "damaged".to_string())?;
    let mut decoder = GzDecoder::new(BufReader::new(input));
    let mut writer = BufWriter::new(File::create(dst).map_err(|_| "no-space".to_string())?);
    let mut buf = vec![0u8; BUFFER_SIZE];
    let mut written = 0u64;
    loop {
        if control.state() == CONTROL_CANCELLED {
            return Ok(false);
        }
        let n = decoder.read(&mut buf).map_err(|_| "damaged".to_string())?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n]).map_err(|_| "no-space".to_string())?;
        written += n as u64;
    }
    writer.flush().map_err(|_| "no-space".to_string())?;
    if expected_size.is_some_and(|expected| written != expected) {
        return Err("damaged".into());
    }
    Ok(true)
}

fn atomic_rename(from: &Path, to: &Path) -> Result<(), String> {
    let mut last_err = None;
    // Windows antivirus scanners can briefly hold a freshly written file.
    for attempt in 0..5 {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(error) => {
                #[cfg(windows)]
                if to.exists() {
                    let _ = fs::remove_file(to);
                }
                last_err = Some(error);
                if attempt < 4 {
                    thread::sleep(Duration::from_millis(50 * (attempt + 1)));
                }
            }
        }
    }
    Err(last_err.map_or_else(|| "download".into(), |e| e.to_string()))
}

fn check_space(folder: &Path, wanted: &[&FileSpec], options: &Options) -> Result<(), String> {
    let Some(free) = (options.free_space)(folder) else {
        return Ok(());
    };
    let mut final_total = 0u64;
    let mut max_temp = 0u64;
    for file in wanted {
        let existing = fs::metadata(part_path(folder, &file.path)).map(|m| m.len().min(file.size)).unwrap_or(0);
        let remaining = file.size.saturating_sub(existing);
        match file.compression {
            Compression::None => {
                final_total = final_total.saturating_add(remaining);
            }
            Compression::Gzip => {
                let unpacked = file.unpacked_size.unwrap_or(file.size);
                final_total = final_total.saturating_add(unpacked);
                max_temp = max_temp.max(remaining);
            }
        }
    }
    let needed = final_total.saturating_add(max_temp);
    if free < needed {
        return Err("no-space".into());
    }
    Ok(())
}

fn check_control(control: &Control, part: &Path, folder: &Path, rel: &str) -> Option<FileOutcome> {
    match control.state() {
        CONTROL_PAUSED => {
            let done = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
            Some(FileOutcome::Paused(done))
        }
        CONTROL_CANCELLED => {
            remove_partial(folder, rel);
            Some(FileOutcome::Cancelled)
        }
        _ => None,
    }
}

fn sleep_with_control(
    duration: Duration,
    control: &Control,
    part: &Path,
    folder: &Path,
    rel: &str,
) -> Option<FileOutcome> {
    let deadline = Instant::now() + duration;
    while Instant::now() < deadline {
        if let Some(stopped) = check_control(control, part, folder, rel) {
            return Some(stopped);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        thread::sleep(left.min(Duration::from_millis(50)));
    }
    check_control(control, part, folder, rel)
}

fn read_meta(path: &Path) -> PartMeta {
    fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn write_meta(path: &Path, meta: &PartMeta) {
    if let Ok(text) = serde_json::to_string(meta) {
        let _ = fs::write(path, text);
    }
}

fn ratio(done: u64, total: u64) -> f64 {
    if total == 0 { 1.0 } else { (done as f64 / total as f64).clamp(0.0, 1.0) }
}

struct RateTracker {
    interval: Duration,
    started: Instant,
    last_emit: Instant,
    session_bytes: u64,
    window_bytes: u64,
    ema_rate: f64,
}

impl RateTracker {
    fn new(interval: Duration) -> Self {
        let now = Instant::now();
        Self { interval, started: now, last_emit: now, session_bytes: 0, window_bytes: 0, ema_rate: 0.0 }
    }

    fn record(&mut self, added: u64) -> Option<u64> {
        self.session_bytes = self.session_bytes.saturating_add(added);
        self.window_bytes = self.window_bytes.saturating_add(added);
        let dt = self.last_emit.elapsed();
        if dt < self.interval {
            return None;
        }
        let instant_rate = self.window_bytes as f64 / dt.as_secs_f64().max(1e-6);
        self.ema_rate = if self.ema_rate == 0.0 { instant_rate } else { 0.7 * self.ema_rate + 0.3 * instant_rate };
        self.window_bytes = 0;
        self.last_emit = Instant::now();
        Some(self.ema_rate.round() as u64)
    }

    fn current_rate(&self) -> u64 {
        if self.ema_rate > 0.0 {
            self.ema_rate.round() as u64
        } else {
            let secs = self.started.elapsed().as_secs_f64();
            if secs > 0.0 && self.session_bytes > 0 {
                (self.session_bytes as f64 / secs).round() as u64
            } else {
                0
            }
        }
    }
}

fn nearest_existing(path: &Path) -> Option<PathBuf> {
    let mut cur = path.to_path_buf();
    loop {
        if cur.exists() {
            return Some(cur);
        }
        if !cur.pop() {
            return None;
        }
    }
}

#[cfg(unix)]
pub fn available_space(path: &Path) -> Option<u64> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let existing = nearest_existing(path)?;
    let c_path = CString::new(existing.as_os_str().as_bytes()).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) };
    if rc != 0 {
        return None;
    }
    let unit = if stat.f_frsize > 0 { stat.f_frsize as u64 } else { stat.f_bsize as u64 };
    Some((stat.f_bavail as u64).saturating_mul(unit))
}

#[cfg(windows)]
pub fn available_space(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(
            dir: *const u16,
            free_available: *mut u64,
            total: *mut u64,
            total_free: *mut u64,
        ) -> i32;
    }

    let existing = nearest_existing(path)?;
    let wide: Vec<u16> = existing.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let (mut avail, mut total, mut total_free) = (0u64, 0u64, 0u64);
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut avail, &mut total, &mut total_free) };
    (ok != 0).then_some(avail)
}

#[cfg(not(any(unix, windows)))]
pub fn available_space(_path: &Path) -> Option<u64> {
    None
}

//! Port of `app/src/watchedfile.{h,cpp}` to Rust using `rune-fs-watch` + `libc::flock`.
//!
//! Guarantees:
//! - Companion advisory lock file (`.<name>.lock`) serializes read-modify-write across processes.
//! - Atomic temp-file write + `sync_all` + `rename` (with `0600` when `owner_only = true`).
//! - Directory signature mode (`directory = true`) skips dotfiles, matching the Qt implementation.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[cfg(unix)]
struct AdvisoryLock {
    fd: libc::c_int,
    locked: bool,
}

#[cfg(unix)]
impl AdvisoryLock {
    fn acquire(target_path: &Path) -> std::io::Result<Self> {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;

        let dir = target_path.parent().unwrap_or_else(|| Path::new("."));
        if !dir.as_os_str().is_empty() {
            fs::create_dir_all(dir)?;
        }
        let name = target_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file");
        let lock_path = dir.join(format!(".{name}.lock"));
        let c_path = CString::new(lock_path.as_os_str().as_bytes())
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "NUL in path"))?;

        let fd = unsafe {
            libc::open(
                c_path.as_ptr(),
                libc::O_CREAT | libc::O_RDWR | libc::O_CLOEXEC,
                0o600,
            )
        };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        loop {
            let rc = unsafe { libc::flock(fd, libc::LOCK_EX) };
            if rc == 0 {
                return Ok(Self { fd, locked: true });
            }
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() != Some(libc::EINTR) {
                unsafe { libc::close(fd) };
                return Err(err);
            }
        }
    }
}

#[cfg(unix)]
impl Drop for AdvisoryLock {
    fn drop(&mut self) {
        if self.fd >= 0 {
            if self.locked {
                unsafe { libc::flock(self.fd, libc::LOCK_UN) };
            }
            unsafe { libc::close(self.fd) };
        }
    }
}

#[cfg(not(unix))]
struct AdvisoryLock;

#[cfg(not(unix))]
impl AdvisoryLock {
    fn acquire(target_path: &Path) -> std::io::Result<Self> {
        if let Some(dir) = target_path.parent() {
            if !dir.as_os_str().is_empty() {
                fs::create_dir_all(dir)?;
            }
        }
        Ok(Self)
    }
}

pub fn read_file_content(path: &Path) -> (String, bool) {
    if !path.exists() {
        return (String::new(), false);
    }
    match fs::read_to_string(path) {
        Ok(s) => (s, true),
        Err(_) => (String::new(), true),
    }
}

pub fn read_directory_signature(path: &Path) -> (String, bool) {
    if !path.is_dir() {
        return (String::new(), false);
    }
    let Ok(read_dir) = fs::read_dir(path) else {
        return (String::new(), true);
    };
    let mut entries: Vec<(String, u64, u128)> = Vec::new();
    for entry in read_dir.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            let mtime_ms = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis())
                .unwrap_or(0);
            entries.push((name, meta.len(), mtime_ms));
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let sig = entries
        .into_iter()
        .map(|(n, len, ms)| format!("{n}:{len}:{ms}"))
        .collect::<Vec<_>>()
        .join("\n");
    (sig, true)
}

fn write_atomic_locked(path: &Path, content: &str, owner_only: bool) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    if !dir.as_os_str().is_empty() {
        fs::create_dir_all(dir)?;
    }
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("tmp");
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = dir.join(format!(".{file_name}.{}.{seq}.tmp", std::process::id()));

    let mut file: File = {
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(if owner_only { 0o600 } else { 0o644 });
        }
        opts.open(&tmp_path)?
    };

    let write_res = (|| -> std::io::Result<()> {
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        #[cfg(unix)]
        if owner_only {
            use std::os::unix::fs::PermissionsExt;
            let _ = file.set_permissions(fs::Permissions::from_mode(0o600));
        }
        Ok(())
    })();

    drop(file);
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }

    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    Ok(())
}

pub fn write_atomic(path: &Path, content: &str, owner_only: bool) -> std::io::Result<()> {
    let _lock = AdvisoryLock::acquire(path)?;
    write_atomic_locked(path, content, owner_only)
}

pub fn update_atomic<F>(
    path: &Path,
    owner_only: bool,
    mutator: F,
) -> std::io::Result<Option<String>>
where
    F: FnOnce(&str) -> Option<String>,
{
    let _lock = AdvisoryLock::acquire(path)?;
    let (current, _) = read_file_content(path);
    match mutator(&current) {
        Some(next) => {
            write_atomic_locked(path, &next, owner_only)?;
            Ok(Some(next))
        }
        None => Ok(None),
    }
}

/// Finds the nearest existing ancestor directory so `rune-fs-watch` detects files
/// created later (e.g., `~/.config/ditando/models/` or `~/.config/omarchy/language`).
pub fn nearest_existing_dir(path: &Path) -> PathBuf {
    let mut cur = if path.is_dir() {
        path.to_path_buf()
    } else {
        path.parent()
            .unwrap_or_else(|| Path::new("/"))
            .to_path_buf()
    };
    while !cur.exists() {
        match cur.parent() {
            Some(p) if p != cur => cur = p.to_path_buf(),
            _ => break,
        }
    }
    cur
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn atomic_write_and_update_preserve_concurrent_increments() {
        let dir = std::env::temp_dir().join(format!("ditando-wf-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("counter.json");

        write_atomic(&file, "0", true).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&file).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let shared = Arc::new(file.clone());
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let p = Arc::clone(&shared);
                thread::spawn(move || {
                    for _ in 0..25 {
                        update_atomic(&p, true, |cur| {
                            let n: u64 = cur.trim().parse().unwrap_or(0);
                            Some((n + 1).to_string())
                        })
                        .unwrap();
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        let (final_text, exists) = read_file_content(&file);
        assert!(exists);
        assert_eq!(final_text.trim(), "200");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn directory_signature_skips_dotfiles() {
        let dir = std::env::temp_dir().join(format!("ditando-dirsig-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(".hidden.json"), b"a").unwrap();
        fs::write(dir.join("whisper.json"), b"abc").unwrap();

        let (sig, exists) = read_directory_signature(&dir);
        assert!(exists);
        assert!(sig.starts_with("whisper.json:3:"));
        assert!(!sig.contains(".hidden.json"));

        let _ = fs::remove_dir_all(&dir);
    }
}

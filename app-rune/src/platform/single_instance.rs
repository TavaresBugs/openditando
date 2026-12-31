//! Port of `app/src/singleinstance.{h,cpp}` to pure Rust (`std::os::unix::net`).
//!
//! Keeps exact protocol compatibility with the Qt version and CLI:
//! `<page>[\t<XDG_ACTIVATION_TOKEN>]\n` -> `ok\n`, owner-only socket (0600),
//! SHA-256 hash of `HOME` to isolate tests, and stale-socket recovery on startup.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use sha2::{Digest, Sha256};

const MAX_MESSAGE_BYTES: usize = 512;
const VALID_PAGES: [&str; 5] = ["home", "words", "models", "languages", "settings"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Activation {
    pub page: String,
    pub token: String,
}

pub fn is_valid_page(page: &str) -> bool {
    VALID_PAGES.contains(&page)
}

pub fn normalize_cli_page(raw: &str) -> String {
    if is_valid_page(raw) {
        raw.to_owned()
    } else {
        "home".to_owned()
    }
}

pub fn sanitize_token(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() <= 256 && trimmed.bytes().all(|b| (0x21..=0x7e).contains(&b)) {
        trimmed.to_owned()
    } else {
        String::new()
    }
}

pub fn default_socket_path() -> PathBuf {
    if let Ok(override_path) = std::env::var("DITANDO_SOCKET") {
        if !override_path.is_empty() {
            return PathBuf::from(override_path);
        }
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let digest = Sha256::digest(home.as_bytes());
    let mut hex = String::with_capacity(16);
    for b in &digest[..8] {
        hex.push_str(&format!("{b:02x}"));
    }

    #[cfg(windows)]
    {
        return PathBuf::from(format!("openditando-{hex}"));
    }
    #[cfg(not(windows))]
    {
        let dir = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
            .unwrap_or_else(std::env::temp_dir);
        dir.join(format!("openditando-{hex}.sock"))
    }
}

#[cfg(unix)]
pub fn send_activation(socket_path: &Path, page: &str, token: &str) -> bool {
    use std::os::unix::net::UnixStream;

    if socket_path.as_os_str().is_empty() || !is_valid_page(page) {
        return false;
    }
    let Ok(mut stream) = UnixStream::connect(socket_path) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(300)));

    let mut payload = String::with_capacity(page.len() + token.len() + 2);
    payload.push_str(page);
    let clean_token = sanitize_token(token);
    if !clean_token.is_empty() {
        payload.push('\t');
        payload.push_str(&clean_token);
    }
    payload.push('\n');

    if stream.write_all(payload.as_bytes()).is_err() {
        return false;
    }
    let _ = stream.flush();

    let mut reader = BufReader::new(stream);
    let mut reply = String::new();
    match reader.read_line(&mut reply) {
        Ok(n) if n > 0 => reply.starts_with("ok"),
        _ => false,
    }
}

#[cfg(not(unix))]
pub fn send_activation(_socket_path: &Path, _page: &str, _token: &str) -> bool {
    false
}

pub fn parse_activation_line(line: &str) -> Option<Activation> {
    let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
    if trimmed.is_empty() || trimmed.len() > MAX_MESSAGE_BYTES {
        return None;
    }
    let mut parts = trimmed.splitn(2, '\t');
    let raw_page = parts.next().unwrap_or("");
    let page = if is_valid_page(raw_page) {
        raw_page
    } else {
        return None;
    };
    let token = parts.next().map(sanitize_token).unwrap_or_default();
    Some(Activation {
        page: page.to_owned(),
        token,
    })
}

pub struct SingleInstance {
    #[cfg(unix)]
    socket_path: PathBuf,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    pub rx: Receiver<Activation>,
}

impl SingleInstance {
    #[cfg(unix)]
    pub fn listen(
        socket_path: PathBuf,
        on_activate: impl Fn() + Send + Sync + 'static,
    ) -> std::io::Result<Self> {
        use std::os::unix::fs::PermissionsExt;
        use std::os::unix::net::{UnixListener, UnixStream};

        if let Some(parent) = socket_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }

        let listener = match UnixListener::bind(&socket_path) {
            Ok(l) => l,
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                // Recover from a stale socket left behind after a crash.
                if UnixStream::connect(&socket_path).is_err() {
                    let _ = std::fs::remove_file(&socket_path);
                    UnixListener::bind(&socket_path)?
                } else {
                    return Err(e);
                }
            }
            Err(e) => return Err(e),
        };

        let _ = std::fs::set_permissions(&socket_path, std::fs::Permissions::from_mode(0o600));
        listener.set_nonblocking(true)?;

        let (tx, rx): (Sender<Activation>, Receiver<Activation>) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = Arc::clone(&stop);
        let notify = Arc::new(on_activate);

        let thread = thread::spawn(move || {
            while !stop_bg.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
                        let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
                        let mut buf = Vec::with_capacity(128);
                        let mut limited = (&stream).take((MAX_MESSAGE_BYTES + 1) as u64);
                        use std::io::Read;
                        if limited.read_to_end(&mut buf).is_ok() || !buf.is_empty() {
                            if let Ok(line) = std::str::from_utf8(&buf) {
                                if let Some(act) = parse_activation_line(line) {
                                    let _ = stream.write_all(b"ok\n");
                                    let _ = stream.flush();
                                    let _ = tx.send(act);
                                    notify();
                                }
                            }
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(25));
                    }
                    Err(_) => break,
                }
            }
        });

        Ok(Self {
            socket_path,
            stop,
            thread: Some(thread),
            rx,
        })
    }

    #[cfg(not(unix))]
    pub fn listen(
        _socket_path: PathBuf,
        _on_activate: impl Fn() + Send + Sync + 'static,
    ) -> std::io::Result<Self> {
        let (_, rx) = mpsc::channel();
        Ok(Self {
            stop: Arc::new(AtomicBool::new(false)),
            thread: None,
            rx,
        })
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        #[cfg(unix)]
        let _ = std::fs::remove_file(&self.socket_path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_pages_and_sanitizes_tokens() {
        assert_eq!(normalize_cli_page("settings"), "settings");
        assert_eq!(normalize_cli_page("unknown"), "home");
        assert_eq!(sanitize_token("  abc-123_XYZ  "), "abc-123_XYZ");
        assert_eq!(sanitize_token("bad token\nwith newline"), "");
        assert_eq!(sanitize_token(&"x".repeat(257)), "");
    }

    #[cfg(unix)]
    #[test]
    fn sends_and_receives_activation_and_recovers_stale_socket() {
        let dir = std::env::temp_dir().join(format!("ditando-si-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sock = dir.join("app.sock");

        // Create stale socket file first.
        std::fs::write(&sock, b"").unwrap();
        let woke = Arc::new(AtomicBool::new(false));
        let woke2 = Arc::clone(&woke);
        let inst =
            SingleInstance::listen(sock.clone(), move || woke2.store(true, Ordering::Release))
                .expect("listen recovers stale socket");

        assert!(send_activation(&sock, "models", "tok_123"));
        assert!(!send_activation(&sock, "invalid", "tok_123"));

        let act = inst
            .rx
            .recv_timeout(Duration::from_secs(1))
            .expect("activation received");
        assert_eq!(
            act,
            Activation {
                page: "models".into(),
                token: "tok_123".into()
            }
        );
        assert!(woke.load(Ordering::Acquire));

        drop(inst);
        assert!(!sock.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

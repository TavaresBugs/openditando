//! Live filesystem watcher backed by `rune-fs-watch` (inotify on Linux).
//!
//! Coalesces events by domain (`settings`, `words`, `history`, `days`, `shortcut`,
//! `models`, `packs`, `language`) and wakes the Rune UI loop only when something
//! actually changes — 0% CPU at rest.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use rune::Waker;
use rune_fs_watch::{RecursiveMode, Watcher};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum WatchKind {
    Settings,
    Words,
    History,
    Days,
    Shortcut,
    Models,
    Packs,
    Language,
}

#[derive(Clone, Debug)]
pub struct WatchTargets {
    pub settings: PathBuf,
    pub words: PathBuf,
    pub history: PathBuf,
    pub days: PathBuf,
    pub shortcut: PathBuf,
    pub models_dir: PathBuf,
    pub packs_dir: PathBuf,
    pub language_file: PathBuf,
}

pub struct LiveWatcher {
    _watcher: Watcher,
    rx: Receiver<WatchKind>,
}

fn classify_event_path(path: &Path, targets: &WatchTargets) -> Vec<WatchKind> {
    let mut hits = Vec::new();
    let is_same_or_under = |target: &Path, is_dir: bool| -> bool {
        if is_dir {
            path == target || path.starts_with(target)
        } else {
            path == target
                || path.file_name() == target.file_name() && path.parent() == target.parent()
        }
    };

    if is_same_or_under(&targets.settings, false) {
        hits.push(WatchKind::Settings);
    }
    if is_same_or_under(&targets.words, false) {
        hits.push(WatchKind::Words);
    }
    if is_same_or_under(&targets.history, false) {
        hits.push(WatchKind::History);
    }
    if is_same_or_under(&targets.days, false) {
        hits.push(WatchKind::Days);
    }
    if is_same_or_under(&targets.shortcut, false) {
        hits.push(WatchKind::Shortcut);
    }
    if is_same_or_under(&targets.models_dir, true) {
        hits.push(WatchKind::Models);
    }
    if is_same_or_under(&targets.packs_dir, true) {
        hits.push(WatchKind::Packs);
    }
    if is_same_or_under(&targets.language_file, false) {
        hits.push(WatchKind::Language);
    }
    hits
}

impl LiveWatcher {
    pub fn start(targets: WatchTargets, wake: Waker) -> Option<Self> {
        let (tx, rx) = mpsc::channel();
        let targets_cb = targets.clone();

        let mut watcher = Watcher::new(
            move |res: rune_fs_watch::Result<rune_fs_watch::WatchEvent>| {
                let Ok(ev) = res else {
                    return;
                };
                let mut any = false;
                for p in &ev.paths {
                    for kind in classify_event_path(p, &targets_cb) {
                        let _ = tx.send(kind);
                        any = true;
                    }
                }
                if any {
                    wake();
                }
            },
        )
        .ok()?;

        // Watch parent directories non-recursively so atomic rename replacements always trigger,
        // and use `watch_when_present` so missing folders created later are picked up cleanly.
        let mut watch_dirs = BTreeSet::new();
        for file in [
            &targets.settings,
            &targets.words,
            &targets.history,
            &targets.days,
            &targets.shortcut,
            &targets.language_file,
        ] {
            if let Some(parent) = file.parent() {
                watch_dirs.insert(parent.to_path_buf());
            }
        }
        for dir in watch_dirs {
            let _ = watcher.watch_when_present(&dir, RecursiveMode::NonRecursive);
        }
        for dir in [&targets.models_dir, &targets.packs_dir] {
            let _ = watcher.watch_when_present(dir, RecursiveMode::NonRecursive);
        }

        Some(Self {
            _watcher: watcher,
            rx,
        })
    }

    pub fn drain(&self) -> BTreeSet<WatchKind> {
        let mut out = BTreeSet::new();
        while let Ok(kind) = self.rx.try_recv() {
            out.insert(kind);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    #[test]
    fn watches_atomic_file_replacement_and_wakes() {
        let dir = std::env::temp_dir().join(format!("ditando-live-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let targets = WatchTargets {
            settings: dir.join("settings.json"),
            words: dir.join("words.json"),
            history: dir.join("history.json"),
            days: dir.join("days.json"),
            shortcut: dir.join("shortcut"),
            models_dir: dir.join("models"),
            packs_dir: dir.join("packs"),
            language_file: dir.join("language"),
        };
        let woke = Arc::new(AtomicBool::new(false));
        let woke_cb = Arc::clone(&woke);
        let lw = LiveWatcher::start(
            targets.clone(),
            Arc::new(move || woke_cb.store(true, Ordering::Release)),
        )
        .expect("live watcher starts");

        crate::platform::watched_file::write_atomic(&targets.settings, "{\"on\":false}\n", false)
            .unwrap();

        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        let mut saw_settings = false;
        while std::time::Instant::now() < deadline {
            if lw.drain().contains(&WatchKind::Settings) {
                saw_settings = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(saw_settings, "watcher should report Settings update");
        assert!(woke.load(Ordering::Acquire));

        drop(lw);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

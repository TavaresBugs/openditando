//! Port of `app/src/AppService.qml` — loads/persists the exact same files as the Qt app
//! and Omarchy plugin (`settings.json`, `words.json`, `history.json`, `days.json`, `models/*.json`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::logic::{self, DayStats, HistoryEntry, WordEntry};
use crate::platform::desktop;
use crate::platform::microphones::{self, Microphone};
use crate::platform::watched_file::{self, read_file_content, update_atomic};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default = "default_languages")]
    pub languages: Vec<String>,
    #[serde(default)]
    pub microphone: String,
    #[serde(default = "default_true")]
    pub live: bool,
    #[serde(default = "default_true")]
    pub on: bool,
    #[serde(default = "default_edge")]
    pub edge: String,
    #[serde(default)]
    pub model: String,
    #[serde(default = "default_true")]
    pub save_history: bool,
    #[serde(default = "default_retention")]
    pub history_retention: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

fn default_languages() -> Vec<String> {
    vec!["pt".into(), "en".into()]
}
fn default_true() -> bool {
    true
}
fn default_edge() -> String {
    "bottom".into()
}
fn default_retention() -> String {
    "forever".into()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            languages: default_languages(),
            microphone: String::new(),
            live: true,
            on: true,
            edge: default_edge(),
            model: String::new(),
            save_history: true,
            history_retention: default_retention(),
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub local: bool,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoundModel {
    pub name: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub recipe: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PackLang {
    pub code: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LanguagePack {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub installed: bool,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub downloaded: u64,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub languages: Vec<PackLang>,
}

pub struct DataPaths {
    pub settings: PathBuf,
    pub words: PathBuf,
    pub history: PathBuf,
    pub days: PathBuf,
    pub models_dir: PathBuf,
}

impl DataPaths {
    pub fn default_paths() -> Self {
        Self {
            settings: desktop::settings_path(),
            words: desktop::words_path(),
            history: desktop::history_path(),
            days: desktop::days_path(),
            models_dir: desktop::models_dir(),
        }
    }
}

pub struct AppService {
    pub paths: DataPaths,
    pub settings: AppSettings,
    pub words: Vec<WordEntry>,
    pub history: Vec<HistoryEntry>,
    pub days: BTreeMap<String, DayStats>,
    pub models: Vec<ModelInfo>,
    pub found_models: Vec<FoundModel>,
    pub packs: Vec<LanguagePack>,
    pub microphones: Vec<Microphone>,
    pub shortcut_keys: Vec<String>,
    pub engine_path: PathBuf,
}

impl AppService {
    pub fn load_default() -> Self {
        Self::load(DataPaths::default_paths(), true)
    }

    pub fn load(paths: DataPaths, probe_system: bool) -> Self {
        let settings = parse_settings(&read_file_content(&paths.settings).0);
        let words = parse_words(&read_file_content(&paths.words).0);
        let history = parse_history(&read_file_content(&paths.history).0);
        let days = parse_days(&read_file_content(&paths.days).0);
        let models = load_models_from_dir(&paths.models_dir);
        let microphones = if probe_system {
            microphones::list_microphones()
        } else {
            Vec::new()
        };
        let engine_path = desktop::engine_path();

        Self {
            paths,
            settings,
            words,
            history,
            days,
            models,
            found_models: Vec::new(),
            packs: Vec::new(),
            microphones,
            shortcut_keys: vec!["ALT".into(), "SPACE".into()],
            engine_path,
        }
    }

    pub fn reload_settings(&mut self) {
        self.settings = parse_settings(&read_file_content(&self.paths.settings).0);
    }

    pub fn reload_words(&mut self) {
        self.words = parse_words(&read_file_content(&self.paths.words).0);
    }

    pub fn reload_history(&mut self) {
        self.history = parse_history(&read_file_content(&self.paths.history).0);
    }

    pub fn reload_days(&mut self) {
        self.days = parse_days(&read_file_content(&self.paths.days).0);
    }

    pub fn reload_models(&mut self) {
        self.models = load_models_from_dir(&self.paths.models_dir);
    }

    pub fn refresh_microphones(&mut self) {
        self.microphones = microphones::list_microphones();
    }

    pub fn refresh_engine_packs(&mut self) {
        let Ok(out) = Command::new(&self.engine_path).arg("packs").output() else {
            return;
        };
        if out.status.success() {
            if let Ok(parsed) = serde_json::from_slice::<Vec<LanguagePack>>(&out.stdout) {
                self.packs = parsed;
            }
        }
    }

    pub fn find_models(&mut self) {
        let Ok(out) = Command::new(&self.engine_path).arg("find-models").output() else {
            return;
        };
        if out.status.success() {
            if let Ok(parsed) = serde_json::from_slice::<Vec<FoundModel>>(&out.stdout) {
                self.found_models = parsed;
            }
        }
    }

    pub fn update_settings(
        &mut self,
        mutator: impl FnOnce(&mut AppSettings),
    ) -> std::io::Result<()> {
        let mut updated = self.settings.clone();
        let res = update_atomic(&self.paths.settings, false, |raw| {
            let mut s = parse_settings(raw);
            mutator(&mut s);
            updated = s.clone();
            serde_json::to_string_pretty(&s)
                .ok()
                .map(|json| format!("{json}\n"))
        })?;
        if res.is_some() {
            self.settings = updated;
        }
        Ok(())
    }

    pub fn save_words(&mut self, words: Vec<WordEntry>) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(&words)
            .map(|s| format!("{s}\n"))
            .unwrap_or_else(|_| "[]\n".into());
        watched_file::write_atomic(&self.paths.words, &json, false)?;
        self.words = words;
        Ok(())
    }

    pub fn add_word(&mut self, word: &str, heard_csv: &str) -> std::io::Result<()> {
        let clean = word.trim();
        if clean.is_empty() {
            return Ok(());
        }
        let heard = logic::parse_heard(heard_csv);
        let mut next = self.words.clone();
        if let Some(existing) = next.iter_mut().find(|w| w.word.eq_ignore_ascii_case(clean)) {
            existing.word = clean.to_owned();
            existing.heard = heard;
        } else {
            next.push(WordEntry {
                word: clean.to_owned(),
                heard,
            });
        }
        self.save_words(next)
    }

    pub fn remove_word(&mut self, index: usize) -> std::io::Result<()> {
        if index >= self.words.len() {
            return Ok(());
        }
        let mut next = self.words.clone();
        next.remove(index);
        self.save_words(next)
    }

    pub fn clear_history(&mut self) -> std::io::Result<()> {
        watched_file::write_atomic(&self.paths.history, "[]\n", true)?;
        self.history.clear();
        Ok(())
    }

    pub fn remove_history_entry(&mut self, index: usize) -> std::io::Result<()> {
        let mut next = self.history.clone();
        let res = update_atomic(&self.paths.history, true, |raw| {
            let mut h = parse_history(raw);
            if index >= h.len() {
                return None;
            }
            h.remove(index);
            next = h.clone();
            serde_json::to_string_pretty(&h)
                .ok()
                .map(|s| format!("{s}\n"))
        })?;
        if res.is_some() {
            self.history = next;
        }
        Ok(())
    }

    pub fn apply_retention(&mut self, retention: &str, now_ms: i64) -> std::io::Result<usize> {
        let valid = logic::valid_retention(retention).to_owned();
        let mut removed = 0usize;
        let mut kept = self.history.clone();
        let res = update_atomic(&self.paths.history, true, |raw| {
            let h = parse_history(raw);
            let p = logic::prune_history(&h, &valid, now_ms);
            removed = h.len().saturating_sub(p.len());
            if removed == 0 {
                return None;
            }
            kept = p.clone();
            serde_json::to_string_pretty(&p)
                .ok()
                .map(|s| format!("{s}\n"))
        })?;
        if res.is_some() {
            self.history = kept;
        }
        self.update_settings(|s| s.history_retention = valid)?;
        Ok(removed)
    }

    pub fn active_model(&self) -> Option<&ModelInfo> {
        if self.settings.model.is_empty() {
            return None;
        }
        self.models.iter().find(|m| m.id == self.settings.model)
    }
}

pub fn parse_settings(raw: &str) -> AppSettings {
    if raw.trim().is_empty() {
        return AppSettings::default();
    }
    serde_json::from_str::<AppSettings>(raw)
        .map(|mut s| {
            s.edge = if s.edge == "top" {
                "top".into()
            } else {
                "bottom".into()
            };
            s.history_retention = logic::valid_retention(&s.history_retention).to_owned();
            s
        })
        .unwrap_or_default()
}

pub fn parse_words(raw: &str) -> Vec<WordEntry> {
    if raw.trim().is_empty() {
        return Vec::new();
    }
    serde_json::from_str::<Vec<WordEntry>>(raw).unwrap_or_default()
}

pub fn parse_history(raw: &str) -> Vec<HistoryEntry> {
    if raw.trim().is_empty() {
        return Vec::new();
    }
    serde_json::from_str::<Vec<HistoryEntry>>(raw).unwrap_or_default()
}

pub fn parse_days(raw: &str) -> BTreeMap<String, DayStats> {
    if raw.trim().is_empty() {
        return BTreeMap::new();
    }
    serde_json::from_str::<BTreeMap<String, DayStats>>(raw).unwrap_or_default()
}

pub fn load_models_from_dir(dir: &PathBuf) -> Vec<ModelInfo> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in rd.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        let name = v
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(stem)
            .to_owned();
        let (kind, local, detail) = if let Some(file) = v.get("file").and_then(Value::as_str) {
            ("file".to_owned(), true, file.to_owned())
        } else if let Some(url) = v.get("url").and_then(Value::as_str) {
            ("link".to_owned(), true, url.to_owned())
        } else if let Some(run) = v.get("run").and_then(Value::as_str) {
            let is_server = logic::classify_model_target(run) == "server";
            let is_local_host = is_server
                && (run.contains("localhost")
                    || run.contains("127.0.0.1")
                    || run.contains("[::1]"));
            (
                if is_server { "server" } else { "command" }.to_owned(),
                !is_server || is_local_host,
                run.to_owned(),
            )
        } else {
            ("unknown".to_owned(), true, String::new())
        };
        out.push(ModelInfo {
            id: stem.to_owned(),
            name,
            local,
            detail,
            kind,
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_and_unknown_fields_preserved() {
        let raw = r#"{"languages":["pt"],"live":false,"edge":"top","futureFlag":42}"#;
        let s = parse_settings(raw);
        assert!(!s.live);
        assert_eq!(s.edge, "top");
        assert_eq!(s.extra.get("futureFlag"), Some(&Value::from(42)));
    }

    #[test]
    fn word_and_history_mutations_persist_atomically() {
        let dir = std::env::temp_dir().join(format!("ditando-svc-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = DataPaths {
            settings: dir.join("settings.json"),
            words: dir.join("words.json"),
            history: dir.join("history.json"),
            days: dir.join("days.json"),
            models_dir: dir.join("models"),
        };
        let mut svc = AppService::load(paths, false);
        svc.add_word("Nasdaq", "nasdaque, naz dak").unwrap();
        assert_eq!(svc.words.len(), 1);
        assert_eq!(svc.words[0].heard, vec!["nasdaque", "naz dak"]);
        svc.remove_word(0).unwrap();
        assert!(svc.words.is_empty());

        let now = 100 * 86_400_000i64;
        watched_file::write_atomic(
            &svc.paths.history,
            &serde_json::to_string(&vec![
                HistoryEntry {
                    text: "keep".into(),
                    at: now - 1000,
                    seconds: Some(1.0),
                },
                HistoryEntry {
                    text: "drop".into(),
                    at: now - 20 * 86_400_000,
                    seconds: None,
                },
            ])
            .unwrap(),
            true,
        )
        .unwrap();
        svc.reload_history();
        assert_eq!(svc.apply_retention("1w", now).unwrap(), 1);
        assert_eq!(svc.history.len(), 1);
        assert_eq!(svc.history[0].text, "keep");

        let _ = std::fs::remove_dir_all(&dir);
    }
}

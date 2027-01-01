//! Port of `app/src/AppService.qml` — loads/persists the exact same files as the Qt app
//! and Omarchy plugin (`settings.json`, `words.json`, `history.json`, `days.json`,
//! `shortcut`, `catalog.stamp`, `models/*.json`, `~/.local/share/ditando/models/*`)
//! and drives the `ditando` engine + `hyprctl` asynchronously via `ProcessRunner`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::logic::{self, DayStats, HistoryEntry, WordEntry};
use crate::platform::desktop;
use crate::platform::microphones::{self, Microphone};
use crate::platform::process_runner::{ProcessEvent, ProcessRunner};
use crate::platform::watched_file::{self, read_file_content, update_atomic};

pub type WakeFn = Arc<dyn Fn() + Send + Sync>;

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
    #[serde(default)]
    pub ui_language: String,
    #[serde(default = "default_show_window_controls")]
    pub show_window_controls: bool,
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
fn default_show_window_controls() -> bool {
    // Hyprland/Omarchy already provides window controls/tiling; enable CSD on GNOME & other desktops.
    std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none()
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
            ui_language: String::new(),
            show_window_controls: default_show_window_controls(),
            extra: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    #[serde(default, alias = "here")]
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
    #[serde(default)]
    pub name: String,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SuggestedPack {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub languages: Vec<String>,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub total_size: u64,
    #[serde(default)]
    pub downloaded: u64,
    #[serde(default)]
    pub state: String,
}

#[derive(Clone, Debug)]
pub struct SuggestedPackInfo {
    pub id: String,
    pub file: String,
    pub code: String,
    pub title: String,
    pub summary: String,
    pub bytes: u64,
    pub total_bytes: u64,
    pub downloaded: u64,
    pub state: String,
}

#[derive(Clone, Debug)]
pub struct LanguageItem {
    pub code: String,
    pub label: String,
    pub on: bool,
}

#[derive(Clone, Debug)]
pub struct InstalledPackItem {
    pub id: String,
    pub file: String,
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug)]
pub struct AvailablePackItem {
    pub id: String,
    pub file: String,
    pub code: String,
    pub label: String,
    pub bytes: u64,
    pub downloaded: u64,
    pub rate: f64,
    pub state: String,
    pub downloading: bool,
    pub paused: bool,
    pub partial: bool,
    pub progress: f64,
    pub value: String,
}

pub struct DataPaths {
    pub settings: PathBuf,
    pub words: PathBuf,
    pub history: PathBuf,
    pub days: PathBuf,
    pub shortcut: PathBuf,
    pub catalog_stamp: PathBuf,
    pub models_dir: PathBuf,
    pub packs_dir: PathBuf,
}

impl DataPaths {
    pub fn default_paths() -> Self {
        Self {
            settings: desktop::settings_path(),
            words: desktop::words_path(),
            history: desktop::history_path(),
            days: desktop::days_path(),
            shortcut: desktop::shortcut_path(),
            catalog_stamp: desktop::catalog_stamp_path(),
            models_dir: desktop::models_dir(),
            packs_dir: desktop::packs_dir(),
        }
    }
}

pub fn pack_matches(id: &str, file: &str, target: &str) -> bool {
    !target.is_empty() && ((!file.is_empty() && file == target) || (!id.is_empty() && id == target))
}

fn bases_of(pack: &LanguagePack) -> Vec<String> {
    let mut out = Vec::new();
    for lang in &pack.languages {
        let base = logic::base_of(&lang.code);
        if !base.is_empty() && !out.contains(&base) {
            out.push(base);
        }
    }
    out
}

pub struct PollOutcome {
    pub changed: bool,
    pub model_added: bool,
    pub shortcut_applied: Option<bool>,
    pub reduce_motion: Option<bool>,
}

pub struct AppService {
    pub paths: DataPaths,
    pub settings: AppSettings,
    pub words: Vec<WordEntry>,
    pub history: Vec<HistoryEntry>,
    pub days: BTreeMap<String, DayStats>,
    pub models: Vec<ModelInfo>,
    pub found_models: Vec<FoundModel>,
    pub finding_models: bool,
    pub packs: Vec<LanguagePack>,
    pub suggested: Option<SuggestedPack>,
    pub microphones: Vec<Microphone>,
    pub binds: Vec<Value>,
    pub shortcut_keys: Vec<String>,
    pub shortcut_error: String,
    pub pending_shortcut_keys: Option<Vec<String>>,
    pub previous_shortcut_line: String,
    pub recipe_error: String,
    pub error: String,
    pub engine_path: PathBuf,

    // Pack download state (`UiDownload`)
    pub downloading: String,
    pub paused: String,
    pub wanted: String,
    pub progress: f64,
    pub download_bytes: u64,
    pub download_total: u64,
    pub download_rate: f64,

    // Custom model add/download state (`ModelPlugForm`)
    pub adding_model: bool,
    pub model_progress: f64,
    pub model_download_bytes: u64,
    pub model_download_total: u64,
    pub model_download_rate: f64,
    pub model_paused: bool,
    pub last_model_recipe: Option<Value>,

    // Live background process slots & wakeup
    wake: WakeFn,
    packs_proc: ProcessRunner,
    suggest_proc: ProcessRunner,
    models_proc: ProcessRunner,
    finder_proc: ProcessRunner,
    binds_proc: ProcessRunner,
    reduce_motion_proc: ProcessRunner,
    apply_shortcut_proc: ProcessRunner,
    fetch_proc: ProcessRunner,
    adding_proc: ProcessRunner,
    removal_proc: ProcessRunner,
    mic_rx: Option<Receiver<Vec<Microphone>>>,
    mic_inflight: Arc<Mutex<bool>>,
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
        let shortcut_keys = {
            let parsed = parse_shortcut_file_text(&read_file_content(&paths.shortcut).0);
            if parsed.is_empty() {
                vec!["ALT".into(), "SPACE".into()]
            } else {
                parsed
            }
        };
        let microphones = if probe_system {
            microphones::list_microphones()
        } else {
            Vec::new()
        };
        let engine_path = desktop::engine_path();

        let mut svc = Self {
            paths,
            settings,
            words,
            history,
            days,
            models,
            found_models: Vec::new(),
            finding_models: false,
            packs: Vec::new(),
            suggested: None,
            microphones,
            binds: Vec::new(),
            shortcut_keys,
            shortcut_error: String::new(),
            pending_shortcut_keys: None,
            previous_shortcut_line: String::new(),
            recipe_error: String::new(),
            error: String::new(),
            engine_path,
            downloading: String::new(),
            paused: String::new(),
            wanted: String::new(),
            progress: 0.0,
            download_bytes: 0,
            download_total: 0,
            download_rate: 0.0,
            adding_model: false,
            model_progress: -1.0,
            model_download_bytes: 0,
            model_download_total: 0,
            model_download_rate: 0.0,
            model_paused: false,
            last_model_recipe: None,
            wake: Arc::new(|| {}),
            packs_proc: ProcessRunner::default(),
            suggest_proc: ProcessRunner::default(),
            models_proc: ProcessRunner::default(),
            finder_proc: ProcessRunner::default(),
            binds_proc: ProcessRunner::default(),
            reduce_motion_proc: ProcessRunner::default(),
            apply_shortcut_proc: ProcessRunner::default(),
            fetch_proc: ProcessRunner::default(),
            adding_proc: ProcessRunner::default(),
            removal_proc: ProcessRunner::default(),
            mic_rx: None,
            mic_inflight: Arc::new(Mutex::new(false)),
        };
        svc.maybe_backfill_days();
        svc
    }

    pub fn set_waker(&mut self, wake: WakeFn) {
        self.wake = wake;
    }

    pub fn has_active_processes(&self) -> bool {
        self.packs_proc.running
            || self.suggest_proc.running
            || self.models_proc.running
            || self.finder_proc.running
            || self.binds_proc.running
            || self.reduce_motion_proc.running
            || self.apply_shortcut_proc.running
            || self.fetch_proc.running
            || self.adding_proc.running
            || self.removal_proc.running
            || self.mic_rx.is_some()
    }

    pub fn installed_packs(&self) -> Vec<&LanguagePack> {
        self.packs.iter().filter(|p| p.installed).collect()
    }

    pub fn usable_languages(&self) -> Vec<String> {
        if self.active_model().is_some() {
            return self.settings.languages.clone();
        }
        let mut here = BTreeSet::new();
        for p in self.installed_packs() {
            for l in &p.languages {
                here.insert(l.code.clone());
            }
        }
        self.settings
            .languages
            .iter()
            .filter(|code| here.contains(*code))
            .cloned()
            .collect()
    }

    pub fn active_languages_summary(
        &self,
        t: &dyn Fn(&str) -> String,
        fmt_num: &dyn Fn(f64) -> String,
    ) -> String {
        let (installed, _) = self.language_items(t);
        let active: Vec<&LanguageItem> = installed.iter().filter(|i| i.on).collect();
        match active.len() {
            0 => t("tinyAsrLanguagesNone"),
            1 => logic::arg_fmt(&t("tinyAsrLanguagesOne"), &[&active[0].label]),
            2 => logic::arg_fmt(
                &t("tinyAsrLanguagesTwo"),
                &[&active[0].label, &active[1].label],
            ),
            n => {
                let extra = fmt_num((n - 2) as f64);
                logic::arg_fmt(
                    &t("tinyAsrLanguagesMany"),
                    &[&active[0].label, &active[1].label, &extra],
                )
            }
        }
    }

    pub fn language_items(
        &self,
        t: &dyn Fn(&str) -> String,
    ) -> (Vec<LanguageItem>, Vec<LanguageItem>) {
        let mut installed = Vec::new();
        for pack in self.installed_packs() {
            for lang in &pack.languages {
                let on = self.settings.languages.iter().any(|l| l == &lang.code);
                installed.push(LanguageItem {
                    code: lang.code.clone(),
                    label: logic::language_name(&lang.code, t),
                    on,
                });
            }
        }
        let mut extra = Vec::new();
        if self.active_model().is_some() {
            let here: BTreeSet<String> =
                installed.iter().map(|i| logic::base_of(&i.code)).collect();
            let mut others = BTreeSet::new();
            for pack in &self.packs {
                for b in bases_of(pack) {
                    if !here.contains(&b) {
                        others.insert(b);
                    }
                }
            }
            extra = others
                .into_iter()
                .map(|c| LanguageItem {
                    on: self.settings.languages.iter().any(|l| l == &c),
                    label: logic::language_name(&c, t),
                    code: c,
                })
                .collect();
            extra.sort_by(|a, b| {
                b.on.cmp(&a.on)
                    .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
            });
        }
        (installed, extra)
    }

    pub fn suggested_pack_info(
        &self,
        t: &dyn Fn(&str) -> String,
        fmt_num: &dyn Fn(f64) -> String,
    ) -> Option<SuggestedPackInfo> {
        let s = self.suggested.as_ref()?;
        if s.file.is_empty() && s.id.is_empty() {
            return None;
        }
        let matched = self
            .packs
            .iter()
            .find(|p| pack_matches(&p.id, &p.file, &s.id) || pack_matches(&p.id, &p.file, &s.file));
        let bases: Vec<String> = if let Some(m) = matched {
            bases_of(m)
        } else if !s.languages.is_empty() {
            s.languages.iter().map(|l| logic::base_of(l)).collect()
        } else {
            vec![logic::base_of(if s.language.is_empty() {
                "en"
            } else {
                &s.language
            })]
        };
        let primary = logic::base_of(if !s.language.is_empty() {
            &s.language
        } else {
            bases.first().map(String::as_str).unwrap_or("en")
        });
        let extra = bases.len().saturating_sub(1);
        let title = if extra > 0 {
            logic::arg_fmt(
                &t("packAndMore"),
                &[&logic::language_name(&primary, t), &fmt_num(extra as f64)],
            )
        } else {
            logic::language_name(&primary, t)
        };
        let bytes = if s.size > 0 {
            s.size
        } else if let Some(m) = matched {
            if m.bytes > 0 { m.bytes } else { s.total_size }
        } else {
            s.total_size
        };
        let total_bytes = if s.total_size > 0 {
            s.total_size
        } else {
            bytes
        };
        let downloaded = matched
            .map(|m| m.downloaded)
            .filter(|_| matched.is_some())
            .unwrap_or(s.downloaded);
        let state = matched
            .and_then(|m| (!m.state.is_empty()).then(|| m.state.clone()))
            .unwrap_or_else(|| {
                if s.state.is_empty() {
                    "missing".into()
                } else {
                    s.state.clone()
                }
            });
        let target = if !s.file.is_empty() {
            s.file.clone()
        } else {
            s.id.clone()
        };
        let mb = fmt_num((bytes as f64 / 1_000_000.0).round());
        Some(SuggestedPackInfo {
            id: s.id.clone(),
            file: target,
            code: if s.language.is_empty() {
                primary
            } else {
                s.language.clone()
            },
            summary: format!("{title} · {}", logic::arg_fmt(&t("megabytes"), &[&mb])),
            title,
            bytes,
            total_bytes,
            downloaded,
            state,
        })
    }

    pub fn pack_catalog(
        &self,
        t: &dyn Fn(&str) -> String,
        fmt_num: &dyn Fn(f64) -> String,
    ) -> (Vec<InstalledPackItem>, Vec<AvailablePackItem>) {
        let mut offers: BTreeMap<String, (&LanguagePack, String)> = BTreeMap::new();
        for pack in &self.packs {
            if pack.installed {
                continue;
            }
            for lang in &pack.languages {
                let base = logic::base_of(&lang.code);
                let replace = offers
                    .get(&base)
                    .is_none_or(|(prev, _)| pack.languages.len() < prev.languages.len());
                if replace {
                    offers.insert(base, (pack, lang.code.clone()));
                }
            }
        }
        for pack in self.installed_packs() {
            for b in bases_of(pack) {
                offers.remove(&b);
            }
        }
        let usable = self.usable_languages();
        let usable_bases: Vec<String> = usable.iter().map(|c| logic::base_of(c)).collect();
        let installed: Vec<InstalledPackItem> = self
            .installed_packs()
            .into_iter()
            .map(|p| {
                let bases = bases_of(p);
                let primary_base = bases
                    .iter()
                    .find(|b| usable_bases.contains(b))
                    .or_else(|| bases.first())
                    .map(String::as_str)
                    .unwrap_or("en");
                let primary = logic::language_name(primary_base, t);
                let label = if bases.len() > 1 {
                    logic::arg_fmt(
                        &t("packAndMore"),
                        &[&primary, &fmt_num((bases.len() - 1) as f64)],
                    )
                } else {
                    primary
                };
                InstalledPackItem {
                    id: p.id.clone(),
                    file: p.file.clone(),
                    label,
                    value: t("downloaded"),
                }
            })
            .collect();

        let mut available: Vec<AvailablePackItem> = offers
            .into_iter()
            .map(|(base, (p, code))| {
                let arriving = pack_matches(&p.id, &p.file, &self.downloading);
                let is_paused = !arriving && pack_matches(&p.id, &p.file, &self.paused);
                let state = if p.state.is_empty() {
                    "missing".into()
                } else {
                    p.state.clone()
                };
                let downloaded = if arriving {
                    self.download_bytes
                } else if is_paused && self.download_bytes > 0 {
                    self.download_bytes
                } else {
                    p.downloaded
                };
                let total = if arriving && self.download_total > 0 {
                    self.download_total
                } else if is_paused && self.download_total > 0 {
                    self.download_total
                } else {
                    p.bytes
                };
                let partial = !arriving && (is_paused || state == "partial" || downloaded > 0);
                let prog = if arriving {
                    self.progress.clamp(0.0, 1.0)
                } else if partial && total > 0 {
                    (downloaded as f64 / total as f64).clamp(0.0, 1.0)
                } else {
                    -1.0
                };
                let value = if arriving {
                    format!("{}%", fmt_num((prog * 100.0).round()))
                } else {
                    logic::arg_fmt(
                        &t("megabytes"),
                        &[&fmt_num((p.bytes as f64 / 1_000_000.0).round())],
                    )
                };
                AvailablePackItem {
                    id: p.id.clone(),
                    file: p.file.clone(),
                    code,
                    label: logic::language_name(&base, t),
                    bytes: total,
                    downloaded,
                    rate: if arriving { self.download_rate } else { 0.0 },
                    state,
                    downloading: arriving,
                    paused: is_paused,
                    partial,
                    progress: prog,
                    value,
                }
            })
            .collect();
        available.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
        (installed, available)
    }

    pub fn reload_settings(&mut self) {
        self.settings = parse_settings(&read_file_content(&self.paths.settings).0);
    }

    pub fn reload_words(&mut self) {
        self.words = parse_words(&read_file_content(&self.paths.words).0);
    }

    pub fn reload_history(&mut self) {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let loaded = parse_history(&read_file_content(&self.paths.history).0);
        let pruned = logic::prune_history(&loaded, &self.settings.history_retention, now_ms);
        if pruned.len() != loaded.len() {
            let retention = self.settings.history_retention.clone();
            let _ = update_atomic(&self.paths.history, true, |fresh_raw| {
                let fresh = parse_history(fresh_raw);
                let fresh_pruned = logic::prune_history(&fresh, &retention, now_ms);
                if fresh_pruned.len() == fresh.len() {
                    return None;
                }
                serde_json::to_string(&fresh_pruned).ok()
            });
        }
        self.history = pruned;
        self.maybe_backfill_days();
    }

    pub fn reload_days(&mut self) {
        self.days = parse_days(&read_file_content(&self.paths.days).0);
        self.maybe_backfill_days();
    }

    /// Matches `AppService.qml:175-183`: if `days.json` is missing/empty while `history.json`
    /// has entries, rebuild `days.json` atomically so the year heatmap never stays blank.
    pub fn maybe_backfill_days(&mut self) {
        let (raw, exists) = read_file_content(&self.paths.days);
        if exists && !raw.trim().is_empty() && !self.days.is_empty() {
            return;
        }
        if self.history.is_empty() {
            return;
        }
        let built = logic::days_from_history(&self.history);
        if let Ok(json) = serde_json::to_string(&built) {
            if watched_file::write_atomic(&self.paths.days, &json, false).is_ok() {
                self.days = built;
            }
        }
    }

    pub fn reload_models(&mut self) {
        self.models = load_models_from_dir(&self.paths.models_dir);
    }

    pub fn sync_shortcut_from_file(&mut self) {
        let from_file = parse_shortcut_file_text(&read_file_content(&self.paths.shortcut).0);
        if !from_file.is_empty() {
            self.shortcut_keys = from_file;
        }
    }

    pub fn touch_catalog_stamp(&self) {
        let ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let _ = watched_file::write_atomic(&self.paths.catalog_stamp, &format!("{ms}\n"), false);
    }

    pub fn refresh_microphones(&mut self) {
        self.microphones = microphones::list_microphones();
    }

    pub fn refresh_microphones_async(&mut self) {
        {
            let mut busy = self.mic_inflight.lock().unwrap();
            if *busy {
                return;
            }
            *busy = true;
        }
        let (tx, rx) = mpsc::channel();
        self.mic_rx = Some(rx);
        let wake = Arc::clone(&self.wake);
        let inflight = Arc::clone(&self.mic_inflight);
        std::thread::spawn(move || {
            let list = microphones::list_microphones();
            let _ = tx.send(list);
            *inflight.lock().unwrap() = false;
            wake();
        });
    }

    pub fn refresh_all_async(&mut self) {
        self.refresh_packs_async();
        self.refresh_models_async();
        self.find_models_async();
        self.refresh_binds_async();
        self.refresh_reduce_motion_async();
        self.refresh_microphones_async();
    }

    pub fn refresh_packs_async(&mut self) {
        if !self.engine_path.is_file() {
            return;
        }
        let eng = self.engine_path.to_string_lossy().into_owned();
        if !self.packs_proc.running {
            let w = Arc::clone(&self.wake);
            let _ = self.packs_proc.start(&eng, &["packs"], move || w());
        }
        if !self.suggest_proc.running {
            let w = Arc::clone(&self.wake);
            let _ = self.suggest_proc.start(&eng, &["suggest"], move || w());
        }
    }

    pub fn refresh_models_async(&mut self) {
        if !self.engine_path.is_file() {
            self.reload_models();
            return;
        }
        if !self.models_proc.running {
            let eng = self.engine_path.to_string_lossy().into_owned();
            let w = Arc::clone(&self.wake);
            let _ = self.models_proc.start(&eng, &["models"], move || w());
        }
    }

    pub fn find_models_async(&mut self) {
        if !self.engine_path.is_file() || self.finder_proc.running {
            return;
        }
        let eng = self.engine_path.to_string_lossy().into_owned();
        let w = Arc::clone(&self.wake);
        if self
            .finder_proc
            .start(&eng, &["find-models"], move || w())
            .is_ok()
        {
            self.finding_models = true;
        }
    }

    pub fn refresh_binds_async(&mut self) {
        let Some(hyprctl) = desktop::hyprctl_path() else {
            self.sync_shortcut_from_file();
            return;
        };
        if self.binds_proc.running {
            return;
        }
        let w = Arc::clone(&self.wake);
        let prog = hyprctl.to_string_lossy().into_owned();
        let _ = self.binds_proc.start(&prog, &["binds", "-j"], move || w());
    }

    pub fn refresh_reduce_motion_async(&mut self) {
        let Some(hyprctl) = desktop::hyprctl_path() else {
            return;
        };
        if self.reduce_motion_proc.running {
            return;
        }
        let w = Arc::clone(&self.wake);
        let prog = hyprctl.to_string_lossy().into_owned();
        let _ = self.reduce_motion_proc.start(
            &prog,
            &["-j", "getoption", "animations:enabled"],
            move || w(),
        );
    }

    pub fn start_download(&mut self, name: &str, language: &str) {
        if !self.downloading.is_empty() || name.is_empty() || !self.engine_path.is_file() {
            return;
        }
        self.wanted = language.to_owned();
        self.downloading = name.to_owned();
        self.paused.clear();
        self.progress = 0.0;
        self.download_bytes = 0;
        self.download_total = 0;
        self.download_rate = 0.0;
        self.error.clear();

        let eng = self.engine_path.to_string_lossy().into_owned();
        let w = Arc::clone(&self.wake);
        if self
            .fetch_proc
            .start(&eng, &["download", name], move || w())
            .is_err()
        {
            self.downloading.clear();
            self.error = "other".into();
        }
    }

    pub fn pause_download(&mut self) {
        if self.downloading.is_empty() || !self.fetch_proc.running {
            return;
        }
        self.paused = self.downloading.clone();
        let _ = self.fetch_proc.write("pause\n");
    }

    pub fn resume_download(&mut self, name: &str, language: Option<&str>) {
        let target = if name.is_empty() {
            self.paused.clone()
        } else {
            name.to_owned()
        };
        if target.is_empty() || !self.downloading.is_empty() {
            return;
        }
        let lang = language
            .map(str::to_owned)
            .unwrap_or_else(|| self.wanted.clone());
        self.start_download(&target, &lang);
    }

    pub fn cancel_download(&mut self, name: &str) {
        if !self.downloading.is_empty()
            && self.fetch_proc.running
            && (name.is_empty() || name == self.downloading)
        {
            if self.paused == self.downloading {
                self.paused.clear();
            }
            let _ = self.fetch_proc.write("cancel\n");
            return;
        }
        let target = if name.is_empty() {
            self.paused.clone()
        } else {
            name.to_owned()
        };
        if target.is_empty() {
            return;
        }
        if self.paused == target {
            self.paused.clear();
        }
        if self.engine_path.is_file() {
            let eng = self.engine_path.to_string_lossy().into_owned();
            let w = Arc::clone(&self.wake);
            let _ = self
                .removal_proc
                .start(&eng, &["cancel", &target], move || w());
        }
    }

    pub fn remove_pack(&mut self, name: &str) {
        if name.is_empty() || !self.engine_path.is_file() {
            return;
        }
        let eng = self.engine_path.to_string_lossy().into_owned();
        let w = Arc::clone(&self.wake);
        let _ = self
            .removal_proc
            .start(&eng, &["remove", name], move || w());
    }

    pub fn remove_model(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        if self.settings.model == id {
            let _ = self.update_settings(|cfg| cfg.model.clear());
        }
        if self.engine_path.is_file() {
            let eng = self.engine_path.to_string_lossy().into_owned();
            let w = Arc::clone(&self.wake);
            let _ = self
                .removal_proc
                .start(&eng, &["remove-model", id], move || w());
        } else {
            let path = self.paths.models_dir.join(format!("{id}.json"));
            let _ = std::fs::remove_file(path);
            self.reload_models();
            self.touch_catalog_stamp();
        }
    }

    /// Streams `ditando add-model` asynchronously when the engine binary is available
    /// (supports progress, pause, resume, and cancel), falling back to atomic local file
    /// writes only when running offline without the engine binary.
    pub fn start_add_model_recipe(&mut self, recipe: Value) -> Result<(), String> {
        if self.adding_proc.running {
            return Ok(());
        }
        self.recipe_error.clear();
        let has_target = recipe
            .get("file")
            .or_else(|| recipe.get("url"))
            .or_else(|| recipe.get("run"))
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty());
        if !has_target {
            self.recipe_error = "recipe".into();
            return Err(self.recipe_error.clone());
        }

        if !self.engine_path.is_file() {
            return self.add_model_recipe(recipe).map(|_| ());
        }

        let is_url = recipe
            .get("url")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty());
        self.last_model_recipe = Some(recipe.clone());
        self.adding_model = true;
        self.model_paused = false;
        self.model_progress = if is_url { 0.0 } else { -1.0 };
        self.model_download_bytes = 0;
        self.model_download_total = 0;
        self.model_download_rate = 0.0;

        let eng = self.engine_path.to_string_lossy().into_owned();
        let w = Arc::clone(&self.wake);
        if self
            .adding_proc
            .start(&eng, &["add-model"], move || w())
            .is_err()
        {
            self.adding_model = false;
            self.recipe_error = "other".into();
            return Err(self.recipe_error.clone());
        }
        let payload = format!(
            "{}\n",
            serde_json::to_string(&recipe).unwrap_or_else(|_| "{}".into())
        );
        let _ = self.adding_proc.write(&payload);
        if !is_url {
            self.adding_proc.close_stdin();
        }
        Ok(())
    }

    pub fn pause_model_download(&mut self) {
        if !self.adding_model || !self.adding_proc.running {
            return;
        }
        self.model_paused = true;
        let _ = self.adding_proc.write("pause\n");
    }

    pub fn resume_model_download(&mut self) {
        if !self.model_paused || self.adding_model {
            return;
        }
        if let Some(recipe) = self.last_model_recipe.clone() {
            let _ = self.start_add_model_recipe(recipe);
        }
    }

    pub fn cancel_model_download(&mut self) {
        if self.adding_model && self.adding_proc.running {
            self.model_paused = false;
            let _ = self.adding_proc.write("cancel\n");
            return;
        }
        self.model_paused = false;
        self.model_progress = -1.0;
        self.model_download_bytes = 0;
        self.model_download_total = 0;
        self.model_download_rate = 0.0;
        self.last_model_recipe = None;
    }

    /// Synchronous `refresh_engine_packs` kept for tests/tools.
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

    /// Synchronous `find_models` kept for tests/tools.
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

    /// Drains all background `ProcessRunner` streams and async microphone results.
    pub fn poll_processes(&mut self) -> PollOutcome {
        let mut outcome = PollOutcome {
            changed: false,
            model_added: false,
            shortcut_applied: None,
            reduce_motion: None,
        };

        if let Some(rx) = self.mic_rx.as_ref() {
            if let Ok(list) = rx.try_recv() {
                if self.microphones != list {
                    self.microphones = list;
                    outcome.changed = true;
                }
                self.mic_rx = None;
            }
        }

        for ev in self.packs_proc.poll() {
            if let ProcessEvent::Finished {
                exit_code: 0,
                crashed: false,
                output,
            } = ev
            {
                if let Ok(parsed) = serde_json::from_str::<Vec<LanguagePack>>(&output) {
                    self.packs = parsed;
                    outcome.changed = true;
                }
            }
        }

        for ev in self.suggest_proc.poll() {
            if let ProcessEvent::Finished {
                exit_code: 0,
                crashed: false,
                output,
            } = ev
            {
                if let Ok(parsed) = serde_json::from_str::<SuggestedPack>(&output) {
                    self.suggested = Some(parsed);
                    outcome.changed = true;
                } else {
                    self.suggested = None;
                }
            }
        }

        for ev in self.models_proc.poll() {
            if let ProcessEvent::Finished {
                exit_code: 0,
                crashed: false,
                output,
            } = ev
            {
                if let Ok(parsed) = serde_json::from_str::<Vec<ModelInfo>>(&output) {
                    self.models = parsed;
                    outcome.changed = true;
                }
            }
        }

        for ev in self.finder_proc.poll() {
            if let ProcessEvent::Finished {
                exit_code,
                crashed,
                output,
            } = ev
            {
                self.finding_models = false;
                if exit_code == 0 && !crashed {
                    self.found_models =
                        serde_json::from_str::<Vec<FoundModel>>(&output).unwrap_or_default();
                } else {
                    self.found_models.clear();
                }
                outcome.changed = true;
            }
        }

        for ev in self.apply_shortcut_proc.poll() {
            if let ProcessEvent::Finished {
                exit_code, crashed, ..
            } = ev
            {
                if exit_code != 0 || crashed {
                    self.rollback_shortcut();
                    outcome.shortcut_applied = Some(false);
                }
                self.refresh_binds_async();
                outcome.changed = true;
            }
        }

        for ev in self.binds_proc.poll() {
            if let ProcessEvent::Finished {
                exit_code,
                crashed,
                output,
            } = ev
            {
                if exit_code == 0 && !crashed {
                    if let Ok(parsed) = serde_json::from_str::<Vec<Value>>(&output) {
                        self.binds = parsed;
                        let from_binds = logic::shortcut_keys_from_binds(&self.binds);
                        self.shortcut_keys = from_binds;
                    } else {
                        self.binds.clear();
                        self.shortcut_keys.clear();
                    }
                    outcome.changed = true;
                } else {
                    self.binds.clear();
                }
                if let Some(pending) = self.pending_shortcut_keys.clone() {
                    if !logic::equal_shortcut_keys(&self.shortcut_keys, &pending) {
                        self.rollback_shortcut();
                        outcome.shortcut_applied = Some(false);
                    } else {
                        self.pending_shortcut_keys = None;
                        self.shortcut_error.clear();
                        outcome.shortcut_applied = Some(true);
                    }
                    outcome.changed = true;
                }
            }
        }

        for ev in self.reduce_motion_proc.poll() {
            if let ProcessEvent::Finished {
                exit_code: 0,
                crashed: false,
                output,
            } = ev
            {
                if let Ok(obj) = serde_json::from_str::<Value>(&output) {
                    let next = if let Some(b) = obj.get("bool").and_then(Value::as_bool) {
                        Some(!b)
                    } else {
                        obj.get("int").and_then(Value::as_i64).map(|n| n == 0)
                    };
                    if let Some(rm) = next {
                        outcome.reduce_motion = Some(rm);
                        outcome.changed = true;
                    }
                }
            }
        }

        for ev in self.adding_proc.poll() {
            match ev {
                ProcessEvent::Line(line) => {
                    if let Ok(msg) = serde_json::from_str::<Value>(&line) {
                        let ty = msg.get("type").and_then(Value::as_str).unwrap_or("");
                        match ty {
                            "progress" => {
                                if let Some(v) = msg.get("value").and_then(Value::as_f64) {
                                    self.model_progress = v;
                                }
                                if let Some(b) = msg.get("bytes").and_then(Value::as_u64) {
                                    self.model_download_bytes = b;
                                }
                                if let Some(tot) = msg.get("total").and_then(Value::as_u64) {
                                    self.model_download_total = tot;
                                }
                                if let Some(r) = msg.get("rate").and_then(Value::as_f64) {
                                    self.model_download_rate = r;
                                }
                            }
                            "paused" => {
                                self.model_paused = true;
                                if let Some(b) = msg.get("bytes").and_then(Value::as_u64) {
                                    self.model_download_bytes = b;
                                }
                                if let Some(tot) = msg.get("total").and_then(Value::as_u64) {
                                    self.model_download_total = tot;
                                }
                            }
                            "cancelled" => {
                                self.model_paused = false;
                                self.model_progress = -1.0;
                                self.model_download_bytes = 0;
                                self.model_download_total = 0;
                                self.model_download_rate = 0.0;
                                self.last_model_recipe = None;
                            }
                            "added" => {
                                self.model_paused = false;
                                self.last_model_recipe = None;
                                if let Some(id) = msg.get("id").and_then(Value::as_str) {
                                    let id_own = id.to_owned();
                                    let _ = self.update_settings(|cfg| cfg.model = id_own);
                                }
                                self.touch_catalog_stamp();
                                outcome.model_added = true;
                            }
                            _ => {
                                const KNOWN: &[&str] = &[
                                    "recipe",
                                    "audio",
                                    "open-key",
                                    "model-file",
                                    "https-only",
                                    "not-model-link",
                                    "download",
                                    "no-space",
                                    "missing-program",
                                ];
                                let code = msg.get("code").and_then(Value::as_str).unwrap_or("");
                                self.recipe_error = if KNOWN.contains(&code) {
                                    code.to_owned()
                                } else {
                                    "other".into()
                                };
                            }
                        }
                        outcome.changed = true;
                    }
                }
                ProcessEvent::Finished { exit_code, .. } => {
                    self.adding_model = false;
                    self.model_download_rate = 0.0;
                    if exit_code == 0 || !self.model_paused {
                        self.model_progress = -1.0;
                    }
                    self.refresh_models_async();
                    self.find_models_async();
                    outcome.changed = true;
                }
            }
        }

        for ev in self.fetch_proc.poll() {
            match ev {
                ProcessEvent::Line(line) => {
                    if let Ok(msg) = serde_json::from_str::<Value>(&line) {
                        let ty = msg.get("type").and_then(Value::as_str).unwrap_or("");
                        match ty {
                            "progress" => {
                                if let Some(v) = msg.get("value").and_then(Value::as_f64) {
                                    self.progress = v;
                                }
                                if let Some(b) = msg.get("bytes").and_then(Value::as_u64) {
                                    self.download_bytes = b;
                                }
                                if let Some(tot) = msg.get("total").and_then(Value::as_u64) {
                                    self.download_total = tot;
                                }
                                if let Some(r) = msg.get("rate").and_then(Value::as_f64) {
                                    self.download_rate = r;
                                }
                            }
                            "paused" => {
                                self.paused = self.downloading.clone();
                                if let Some(b) = msg.get("bytes").and_then(Value::as_u64) {
                                    self.download_bytes = b;
                                }
                                if let Some(tot) = msg.get("total").and_then(Value::as_u64) {
                                    self.download_total = tot;
                                }
                            }
                            "cancelled" => {
                                self.paused.clear();
                                self.progress = 0.0;
                                self.download_bytes = 0;
                                self.download_total = 0;
                                self.download_rate = 0.0;
                            }
                            "error" => {
                                self.error = msg
                                    .get("code")
                                    .and_then(Value::as_str)
                                    .unwrap_or("other")
                                    .to_owned();
                            }
                            _ => {}
                        }
                        outcome.changed = true;
                    }
                }
                ProcessEvent::Finished { exit_code, .. } => {
                    let wanted = self.wanted.clone();
                    self.downloading.clear();
                    self.download_rate = 0.0;
                    if exit_code == 0 {
                        self.paused.clear();
                        if !wanted.is_empty() {
                            let _ = self.set_language(&wanted, true);
                        }
                        self.touch_catalog_stamp();
                    }
                    self.refresh_packs_async();
                    outcome.changed = true;
                }
            }
        }

        for ev in self.removal_proc.poll() {
            if matches!(ev, ProcessEvent::Finished { .. }) {
                self.touch_catalog_stamp();
                self.refresh_packs_async();
                self.refresh_models_async();
                outcome.changed = true;
            }
        }

        outcome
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
        self.add_word_replacing(word, heard_csv, None)
    }

    pub fn add_word_replacing(
        &mut self,
        word: &str,
        heard_csv: &str,
        before: Option<&str>,
    ) -> std::io::Result<()> {
        let clean = word.trim();
        if clean.is_empty() {
            return Ok(());
        }
        let heard = logic::parse_heard(heard_csv);
        let before_owned = before.map(str::to_owned);
        let clean_owned = clean.to_owned();
        let mut next = self.words.clone();
        let res = update_atomic(&self.paths.words, false, |raw| {
            let mut list: Vec<WordEntry> = parse_words(raw)
                .into_iter()
                .filter(|w| {
                    before_owned.as_deref().is_none_or(|b| w.word != b)
                        && !w.word.eq_ignore_ascii_case(&clean_owned)
                })
                .collect();
            list.push(WordEntry {
                word: clean_owned.clone(),
                heard: heard.clone(),
            });
            list.sort_by(|a, b| a.word.to_lowercase().cmp(&b.word.to_lowercase()));
            next = list.clone();
            serde_json::to_string_pretty(&list)
                .ok()
                .map(|s| format!("{s}\n"))
        })?;
        if res.is_some() {
            self.words = next;
        }
        Ok(())
    }

    pub fn remove_word(&mut self, index: usize) -> std::io::Result<()> {
        let Some(target_word) = self.words.get(index).map(|w| w.word.clone()) else {
            return Ok(());
        };
        let mut next = self.words.clone();
        let res = update_atomic(&self.paths.words, false, |raw| {
            let list = parse_words(raw);
            let filtered: Vec<WordEntry> = list
                .iter()
                .filter(|w| w.word != target_word)
                .cloned()
                .collect();
            if filtered.len() == list.len() {
                return None;
            }
            next = filtered.clone();
            serde_json::to_string_pretty(&filtered)
                .ok()
                .map(|s| format!("{s}\n"))
        })?;
        if res.is_some() {
            self.words = next;
        }
        Ok(())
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

    pub fn remove_history_matching(&mut self, at: i64, text: &str) -> std::io::Result<()> {
        let mut next = self.history.clone();
        let res = update_atomic(&self.paths.history, true, |raw| {
            let mut h = parse_history(raw);
            if let Some(pos) = h.iter().position(|e| e.at == at && e.text == text) {
                h.remove(pos);
                next = h.clone();
                serde_json::to_string_pretty(&h)
                    .ok()
                    .map(|s| format!("{s}\n"))
            } else {
                None
            }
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

    pub fn set_language(&mut self, code: &str, enabled: bool) -> std::io::Result<()> {
        let clean = code.trim().to_owned();
        if clean.is_empty() {
            return Ok(());
        }
        self.update_settings(|cfg| {
            cfg.languages.retain(|l| l != &clean);
            if enabled {
                cfg.languages.push(clean.clone());
            }
        })
    }

    pub fn set_shortcut_keys(&mut self, keys: Vec<String>) -> Result<(), String> {
        let valid_text = logic::safe_lua_shortcut(&keys);
        if valid_text.is_empty() {
            let err = logic::validate_shortcut_keys(&keys).error.to_owned();
            self.shortcut_error = err.clone();
            return Err(err);
        }
        if self.apply_shortcut_proc.running {
            return Err("busy".into());
        }
        self.shortcut_error.clear();
        self.previous_shortcut_line = logic::safe_lua_shortcut(&self.shortcut_keys);
        let canonical = logic::validate_shortcut_keys(&keys).keys;
        let _ = watched_file::write_atomic(&self.paths.shortcut, &format!("{valid_text}\n"), false);

        let Some(hyprctl) = desktop::hyprctl_path() else {
            self.shortcut_keys = canonical;
            self.pending_shortcut_keys = None;
            return Ok(());
        };
        self.pending_shortcut_keys = Some(canonical.clone());
        self.shortcut_keys = canonical;
        let prog = hyprctl.to_string_lossy().into_owned();
        let expr = format!("o.ditando_atalho(\"{valid_text}\")");
        let w = Arc::clone(&self.wake);
        if self
            .apply_shortcut_proc
            .start(&prog, &["eval", &expr], move || w())
            .is_err()
        {
            self.rollback_shortcut();
            return Err("shortcut-apply".into());
        }
        Ok(())
    }

    fn rollback_shortcut(&mut self) {
        if !self.previous_shortcut_line.is_empty() {
            let _ = watched_file::write_atomic(
                &self.paths.shortcut,
                &format!("{}\n", self.previous_shortcut_line),
                false,
            );
            let parsed = parse_shortcut_file_text(&self.previous_shortcut_line);
            if !parsed.is_empty() {
                self.shortcut_keys = parsed;
            }
        }
        self.pending_shortcut_keys = None;
        self.shortcut_error = "shortcut-apply".into();
    }

    /// Synchronous `add_model_recipe`: runs engine CLI via stdin when available, or writes
    /// `models/<slug>.json` atomically for local/offline recipes.
    pub fn add_model_recipe(&mut self, recipe: Value) -> Result<String, String> {
        self.recipe_error.clear();
        let target = recipe
            .get("file")
            .or_else(|| recipe.get("url"))
            .or_else(|| recipe.get("run"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if target.is_empty() {
            self.recipe_error = "badModel".into();
            return Err(self.recipe_error.clone());
        }
        let raw_name = recipe
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let display_name = if !raw_name.is_empty() {
            raw_name.to_owned()
        } else {
            logic::derive_model_name(target)
        };
        let slug: String = display_name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .trim_matches('-')
            .to_owned();
        let id = if slug.is_empty() {
            "custom-model".into()
        } else {
            slug
        };

        if self.engine_path.is_file() {
            let json_payload = serde_json::to_vec(&recipe).unwrap_or_default();
            if let Ok(mut child) = Command::new(&self.engine_path)
                .arg("add-model")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    use std::io::Write;
                    let _ = stdin.write_all(&json_payload);
                }
                if let Ok(out) = child.wait_with_output() {
                    if out.status.success() {
                        self.reload_models();
                        self.touch_catalog_stamp();
                        return Ok(id);
                    }
                    let err_txt = String::from_utf8_lossy(&out.stderr).trim().to_owned();
                    self.recipe_error = if err_txt.is_empty() {
                        "badModel".into()
                    } else {
                        err_txt
                    };
                    return Err(self.recipe_error.clone());
                }
            }
        }

        let mut obj = recipe.clone();
        if let Some(map) = obj.as_object_mut() {
            map.entry("name".to_owned())
                .or_insert_with(|| Value::String(display_name));
        }
        let path = self.paths.models_dir.join(format!("{id}.json"));
        let content = format!(
            "{}\n",
            serde_json::to_string_pretty(&obj).map_err(|_| "badModel".to_owned())?
        );
        watched_file::write_atomic(&path, &content, false).map_err(|_| {
            self.recipe_error = "badModel".into();
            self.recipe_error.clone()
        })?;
        self.reload_models();
        self.touch_catalog_stamp();
        Ok(id)
    }

    pub fn active_model(&self) -> Option<&ModelInfo> {
        if self.settings.model.is_empty() {
            return None;
        }
        self.models.iter().find(|m| m.id == self.settings.model)
    }
}

pub fn parse_shortcut_file_text(raw: &str) -> Vec<String> {
    let line = raw.lines().next().unwrap_or("");
    let parts: Vec<String> = line
        .split('+')
        .map(|p| p.trim().to_owned())
        .filter(|p| !p.is_empty())
        .collect();
    let check = logic::validate_shortcut_keys(&parts);
    if check.ok { check.keys } else { Vec::new() }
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
            shortcut: dir.join("shortcut"),
            catalog_stamp: dir.join("catalog.stamp"),
            models_dir: dir.join("models"),
            packs_dir: dir.join("packs"),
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

        svc.set_language("es", true).unwrap();
        assert!(svc.settings.languages.contains(&"es".to_owned()));
        svc.set_language("es", true).unwrap();
        assert_eq!(
            svc.settings.languages.iter().filter(|l| *l == "es").count(),
            1
        );
        svc.set_language("es", false).unwrap();
        assert!(!svc.settings.languages.contains(&"es".to_owned()));

        assert!(svc.set_shortcut_keys(vec!["K".into()]).is_err());
        let saved_shortcut = parse_shortcut_file_text("CTRL + SHIFT + SPACE\n");
        assert_eq!(saved_shortcut, vec!["CTRL", "SHIFT", "SPACE"]);

        svc.engine_path = dir.join("missing-engine");
        let id = svc
            .add_model_recipe(logic::build_model_recipe(
                "Test Whisper",
                "/tmp/whisper-test.bin",
                "",
                "",
            ))
            .unwrap();
        assert_eq!(id, "test-whisper");
        assert!(svc.models.iter().any(|m| m.id == "test-whisper"));
        assert!(svc.paths.catalog_stamp.exists());

        svc.remove_model("test-whisper");
        assert!(svc.models.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn suggested_pack_and_catalog_build_cleanly() {
        let dir = std::env::temp_dir().join(format!("ditando-cat-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let paths = DataPaths {
            settings: dir.join("settings.json"),
            words: dir.join("words.json"),
            history: dir.join("history.json"),
            days: dir.join("days.json"),
            shortcut: dir.join("shortcut"),
            catalog_stamp: dir.join("catalog.stamp"),
            models_dir: dir.join("models"),
            packs_dir: dir.join("packs"),
        };
        let mut svc = AppService::load(paths, false);
        svc.packs = vec![
            LanguagePack {
                id: "tinyasr-en-es-it-pt".into(),
                file: "en-es-it-pt.tzf".into(),
                installed: false,
                bytes: 38_000_000,
                downloaded: 10_000_000,
                state: "partial".into(),
                languages: vec![
                    PackLang {
                        code: "pt".into(),
                        name: "Portuguese".into(),
                    },
                    PackLang {
                        code: "en".into(),
                        name: "English".into(),
                    },
                ],
            },
            LanguagePack {
                id: "tinyasr-fr".into(),
                file: "fr.tzf".into(),
                installed: true,
                bytes: 30_000_000,
                downloaded: 30_000_000,
                state: "ready".into(),
                languages: vec![PackLang {
                    code: "fr".into(),
                    name: "French".into(),
                }],
            },
        ];
        svc.suggested = Some(SuggestedPack {
            id: "tinyasr-en-es-it-pt".into(),
            file: "en-es-it-pt.tzf".into(),
            language: "pt".into(),
            languages: vec!["pt".into(), "en".into()],
            size: 38_000_000,
            total_size: 38_000_000,
            downloaded: 10_000_000,
            state: "partial".into(),
        });
        let t = |k: &str| match k {
            "language.pt" => "Português".into(),
            "language.en" => "Inglês".into(),
            "language.fr" => "Francês".into(),
            "packAndMore" => "%1 e +%2".into(),
            "megabytes" => "%1 MB".into(),
            "downloaded" => "Baixado".into(),
            _ => k.into(),
        };
        let fmt = |v: f64| format!("{v:.0}");
        let info = svc.suggested_pack_info(&t, &fmt).unwrap();
        assert_eq!(info.title, "Português e +1");
        assert_eq!(info.downloaded, 10_000_000);
        let (inst, avail) = svc.pack_catalog(&t, &fmt);
        assert_eq!(inst.len(), 1);
        assert_eq!(inst[0].label, "Francês");
        assert_eq!(avail.len(), 2);
        assert!(avail.iter().all(|a| a.partial));

        let _ = std::fs::remove_dir_all(&dir);
    }
}

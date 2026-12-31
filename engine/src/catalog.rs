//! Declarative catalog for language packs and downloadable models.
//! Unknown fields are refused at parse time, and no entry can ever describe a command.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use crate::download;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub schema: u32,
    pub version: String,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Shared,
    Tinyasr,
    WhisperGgml,
    OnnxAsr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Compression {
    #[default]
    None,
    Gzip,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Language {
    pub code: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct License {
    pub spdx: String,
    pub url: String,
    #[serde(default)]
    pub accept_required: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileSpec {
    pub path: String,
    pub url: String,
    #[serde(default)]
    pub mirrors: Vec<String>,
    pub size: u64,
    #[serde(default)]
    pub unpacked_size: Option<u64>,
    pub sha256: String,
    #[serde(default)]
    pub compression: Compression,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    #[serde(default)]
    pub languages: Vec<Language>,
    pub license: License,
    pub size: u64,
    #[serde(default)]
    pub requires: Vec<String>,
    pub files: Vec<FileSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryState {
    Missing,
    Partial { downloaded: u64, total: u64 },
    Ready { total: u64 },
}

impl EntryState {
    pub fn label(self) -> &'static str {
        match self {
            EntryState::Missing => "missing",
            EntryState::Partial { .. } => "partial",
            EntryState::Ready { .. } => "ready",
        }
    }

    pub fn downloaded(self) -> u64 {
        match self {
            EntryState::Missing => 0,
            EntryState::Partial { downloaded, .. } => downloaded,
            EntryState::Ready { total } => total,
        }
    }

    pub fn is_ready(self) -> bool {
        matches!(self, EntryState::Ready { .. })
    }
}

impl Entry {
    pub fn primary_file(&self) -> Option<&str> {
        self.files.first().map(|file| file.path.as_str())
    }

    pub fn state(&self, folder: &Path) -> EntryState {
        let all_ready = !self.files.is_empty() && self.files.iter().all(|file| folder.join(&file.path).is_file());
        if all_ready {
            return EntryState::Ready { total: self.size };
        }
        let downloaded: u64 = self
            .files
            .iter()
            .map(|file| {
                if folder.join(&file.path).is_file() {
                    file.size
                } else {
                    std::fs::metadata(download::part_path(folder, &file.path))
                        .map(|meta| meta.len().min(file.size))
                        .unwrap_or(0)
                }
            })
            .sum();
        if downloaded > 0 {
            EntryState::Partial { downloaded: downloaded.min(self.size), total: self.size }
        } else {
            EntryState::Missing
        }
    }
}

impl Catalog {
    pub fn embedded() -> Self {
        Self::parse(include_str!("../catalog.json")).expect("the catalog is part of the program")
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        Self::parse_with_options(raw, false)
    }

    pub fn parse_with_options(raw: &str, allow_localhost_http: bool) -> Result<Self, String> {
        let catalog: Catalog = serde_json::from_str(raw).map_err(|error| format!("catalog: {error}"))?;
        catalog.validate(allow_localhost_http)?;
        Ok(catalog)
    }

    fn validate(&self, allow_localhost_http: bool) -> Result<(), String> {
        if self.schema != 1 {
            return Err(format!("unsupported catalog schema {}", self.schema));
        }
        if self.version.trim().is_empty() {
            return Err("catalog version is empty".into());
        }
        let mut by_id = HashMap::new();
        for entry in &self.entries {
            if entry.id.is_empty()
                || !entry.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return Err(format!("invalid entry id '{}'", entry.id));
            }
            if by_id.insert(entry.id.as_str(), entry).is_some() {
                return Err(format!("duplicate entry id '{}'", entry.id));
            }
            if entry.name.trim().is_empty() {
                return Err(format!("entry '{}' has no name", entry.id));
            }
            if entry.license.spdx.trim().is_empty() {
                return Err(format!("entry '{}' has no license", entry.id));
            }
            validate_url(&entry.license.url, false)?;
            if entry.files.is_empty() {
                return Err(format!("entry '{}' has no files", entry.id));
            }
            let mut sum = 0u64;
            for file in &entry.files {
                validate_rel_path(&file.path)?;
                validate_url(&file.url, allow_localhost_http)?;
                for mirror in &file.mirrors {
                    validate_url(mirror, allow_localhost_http)?;
                }
                validate_sha256(&file.sha256)?;
                sum = sum.checked_add(file.size).ok_or_else(|| "catalog size overflow".to_string())?;
            }
            if sum != entry.size {
                return Err(format!("entry '{}' size {} does not match files sum {}", entry.id, entry.size, sum));
            }
        }
        for entry in &self.entries {
            let mut visiting = HashSet::new();
            check_requires(entry, &by_id, &mut visiting)?;
        }
        Ok(())
    }

    /// Finds an entry by its declarative id or by its legacy primary filename.
    pub fn find(&self, id_or_file: &str) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|entry| entry.id == id_or_file || entry.primary_file() == Some(id_or_file))
    }

    pub fn packs(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|entry| entry.kind == Kind::Tinyasr)
    }

    pub fn models(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|entry| !matches!(entry.kind, Kind::Shared | Kind::Tinyasr))
    }

    /// All files required by an entry: its dependencies first, then its own files, deduplicated.
    pub fn resolve_files<'a>(&'a self, entry: &'a Entry) -> Vec<&'a FileSpec> {
        let mut seen_entries = HashSet::new();
        let mut seen_paths = HashSet::new();
        let mut files = Vec::new();
        self.collect_files(entry, &mut seen_entries, &mut seen_paths, &mut files);
        files
    }

    fn collect_files<'a>(
        &'a self,
        entry: &'a Entry,
        seen_entries: &mut HashSet<&'a str>,
        seen_paths: &mut HashSet<&'a str>,
        out: &mut Vec<&'a FileSpec>,
    ) {
        if !seen_entries.insert(entry.id.as_str()) {
            return;
        }
        for req in &entry.requires {
            if let Some(dep) = self.entries.iter().find(|candidate| candidate.id == *req) {
                self.collect_files(dep, seen_entries, seen_paths, out);
            }
        }
        for file in &entry.files {
            if seen_paths.insert(file.path.as_str()) {
                out.push(file);
            }
        }
    }
}

fn check_requires<'a>(
    entry: &'a Entry,
    by_id: &HashMap<&'a str, &'a Entry>,
    visiting: &mut HashSet<&'a str>,
) -> Result<(), String> {
    if !visiting.insert(entry.id.as_str()) {
        return Err(format!("cyclic requires involving '{}'", entry.id));
    }
    for req in &entry.requires {
        let dep = by_id.get(req.as_str()).ok_or_else(|| format!("unknown requirement '{req}'"))?;
        check_requires(dep, by_id, visiting)?;
    }
    visiting.remove(entry.id.as_str());
    Ok(())
}

pub fn validate_rel_path(path: &str) -> Result<(), String> {
    if path.is_empty()
        || path.starts_with('/')
        || path.contains('\\')
        || path.chars().any(|c| c.is_control())
        || Path::new(path).components().any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err(format!("invalid file path '{path}'"));
    }
    Ok(())
}

pub fn validate_sha256(hash: &str) -> Result<(), String> {
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("invalid sha256 '{hash}'"));
    }
    Ok(())
}

pub fn validate_url(url: &str, allow_localhost_http: bool) -> Result<(), String> {
    if url.is_empty() || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("insecure-url".into());
    }
    if let Some(rest) = url.strip_prefix("https://") {
        return if host_of(rest).is_some_and(|host| !host.is_empty()) {
            Ok(())
        } else {
            Err("insecure-url".into())
        };
    }
    if allow_localhost_http
        && let Some(rest) = url.strip_prefix("http://")
        && let Some(host) = host_of(rest)
        && matches!(host, "localhost" | "127.0.0.1" | "[::1]")
    {
        return Ok(());
    }
    Err("insecure-url".into())
}

fn host_of(after_scheme: &str) -> Option<&str> {
    let authority = after_scheme.split(['/', '?', '#']).next()?;
    // Reject embedded credentials so `http://localhost@evil.com` can never look local.
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    if authority.starts_with('[') {
        let end = authority.find(']')?;
        Some(&authority[..=end])
    } else {
        Some(authority.split(':').next().unwrap_or_default())
    }
}

/// Formats an entry for `packs` or `models`, keeping fields existing UI code reads.
pub fn entry_json(entry: &Entry, folder: &Path) -> Value {
    let state = entry.state(folder);
    let mut object = json!({
        "id": entry.id,
        "name": entry.name,
        "kind": entry.kind,
        "languages": entry.languages,
        "license": entry.license,
        "bytes": entry.size,
        "installed": state.is_ready(),
        "state": state.label(),
        "downloaded": state.downloaded(),
    });
    if let Some(file) = entry.primary_file() {
        object["file"] = json!(file);
    }
    if !matches!(entry.kind, Kind::Shared | Kind::Tinyasr) {
        object["here"] = json!(true);
    }
    object
}

/// Picks the TinyASR language pack that fits the system language(s).
/// Never suggests any model other than TinyASR.
pub fn suggest(catalog: &Catalog, locales: &[String], folder: &Path) -> Result<Value, String> {
    let mut distinct_raw = Vec::new();
    let mut matched = Vec::new();
    for raw in locales {
        let Some(norm) = normalize_locale(raw) else { continue };
        let base = base_of(&norm);
        if !distinct_raw.iter().any(|existing: &String| existing.eq_ignore_ascii_case(&base)) {
            distinct_raw.push(base);
        }
        if let Some(code) = match_language(catalog, &norm)
            && !matched.contains(&code)
        {
            matched.push(code);
        }
    }

    let multiple = distinct_raw.len() > 1 || matched.len() > 1;
    let fallback = matched.is_empty();
    let wanted: Vec<String> = if fallback { vec!["en".to_string()] } else { matched.clone() };
    let primary = &wanted[0];

    let pack = catalog
        .packs()
        .filter(|pack| pack.languages.iter().any(|lang| lang.code == *primary))
        .max_by(|a, b| {
            let cov_a = wanted.iter().filter(|code| a.languages.iter().any(|l| l.code == **code)).count();
            let cov_b = wanted.iter().filter(|code| b.languages.iter().any(|l| l.code == **code)).count();
            cov_a
                .cmp(&cov_b)
                .then_with(|| b.languages.len().cmp(&a.languages.len()))
                .then_with(|| b.size.cmp(&a.size))
                .then_with(|| b.id.cmp(&a.id))
        })
        .ok_or_else(|| "no-pack".to_string())?;

    let state = pack.state(folder);
    let total_size: u64 = catalog.resolve_files(pack).iter().map(|file| file.size).sum();
    let why = if multiple {
        "multiple".to_string()
    } else if fallback {
        "fallback to en".to_string()
    } else {
        format!("matches system language ({primary})")
    };

    Ok(json!({
        "id": pack.id,
        "file": pack.primary_file().unwrap_or_default(),
        "name": pack.name,
        "kind": pack.kind,
        "language": primary,
        "languages": wanted,
        "multiple": multiple,
        "size": pack.size,
        "total_size": total_size,
        "license": pack.license,
        "state": state.label(),
        "downloaded": state.downloaded(),
        "why": why,
    }))
}

pub fn system_locales() -> Vec<String> {
    if let Ok(list) = std::env::var("LANGUAGE") {
        let items: Vec<String> =
            list.split(':').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect();
        if !items.is_empty() {
            return items;
        }
    }
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(key) {
            let val = val.trim();
            if !val.is_empty() {
                return vec![val.to_string()];
            }
        }
    }
    #[cfg(target_os = "windows")]
    if let Some(locale) = windows_locale() {
        return vec![locale];
    }
    Vec::new()
}

#[cfg(target_os = "windows")]
fn windows_locale() -> Option<String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultLocaleName(name: *mut u16, len: i32) -> i32;
    }
    let mut buf = [0u16; 85];
    let len = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if len > 1 {
        Some(String::from_utf16_lossy(&buf[..(len as usize - 1)]))
    } else {
        None
    }
}

fn normalize_locale(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (before_at, modifier) = match trimmed.split_once('@') {
        Some((head, tail)) => (head, Some(tail)),
        None => (trimmed, None),
    };
    let core = before_at.split('.').next().unwrap_or_default().trim();
    if core.is_empty() || core.eq_ignore_ascii_case("c") || core.eq_ignore_ascii_case("posix") {
        return None;
    }
    let normalized = core.replace('_', "-");
    if modifier.is_some_and(|m| m.eq_ignore_ascii_case("latin")) {
        Some(format!("{normalized}-Latn"))
    } else {
        Some(normalized)
    }
}

fn base_of(locale: &str) -> String {
    locale.split('-').next().unwrap_or(locale).to_ascii_lowercase()
}

fn match_language(catalog: &Catalog, locale: &str) -> Option<String> {
    let lower = locale.to_ascii_lowercase();
    let all_codes = || catalog.packs().flat_map(|pack| pack.languages.iter().map(|lang| lang.code.as_str()));

    if let Some(exact) = all_codes().find(|code| code.eq_ignore_ascii_case(locale)) {
        return Some(exact.to_string());
    }

    let mapped = match lower.as_str() {
        s if s.starts_with("zh-tw") || s.starts_with("zh-hk") || s.starts_with("zh-mo") || s.starts_with("zh-hant") => {
            Some("zh-Hant")
        }
        s if s == "zh" || s.starts_with("zh-cn") || s.starts_with("zh-sg") || s.starts_with("zh-hans") => {
            Some("zh-Hans")
        }
        s if s == "nb" || s.starts_with("nb-") || s == "no" || s.starts_with("no-") => Some("no-Bokmål"),
        s if s == "nn" || s.starts_with("nn-") => Some("no-Nynorsk"),
        s if s.starts_with("sr") && s.contains("latn") => Some("sr_latn"),
        s if s == "ku" || s.starts_with("ku-") => Some("ku-Kurmanji"),
        s if s == "uz" || s.starts_with("uz-latn") => Some("uz-Latn"),
        s if s.starts_with("uz-cyrl") => Some("uz-Cyrl"),
        _ => None,
    };
    if let Some(code) = mapped
        && all_codes().any(|candidate| candidate == code)
    {
        return Some(code.to_string());
    }

    let base = base_of(locale);
    if let Some(exact_base) = all_codes().find(|code| code.eq_ignore_ascii_case(&base)) {
        return Some(exact_base.to_string());
    }
    all_codes()
        .find(|code| code.split(['-', '_']).next().is_some_and(|head| head.eq_ignore_ascii_case(&base)))
        .map(String::from)
}

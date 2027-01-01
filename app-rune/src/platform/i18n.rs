//! Port of `app/src/translator.{h,cpp}` to Rust.
//!
//! Layers `en.json` -> base language (`pt.json`) -> regional (`pt-BR.json`) directly from
//! `app/i18n/`, and tracks `~/.config/omarchy/language` live.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const EN_JSON: &str = include_str!("../../../shared/i18n/en.json");
const PT_BR_JSON: &str = include_str!("../../../shared/i18n/pt-BR.json");

pub fn normalize_code(raw: &str) -> String {
    let mut code = raw.trim().replace('_', "-");
    if let Some(dot) = code.find('.') {
        code.truncate(dot);
    }
    if let Some(at) = code.find('@') {
        code.truncate(at);
    }
    let parts: Vec<&str> = code.split('-').filter(|p| !p.is_empty()).collect();
    let Some(first) = parts.first() else {
        return "en".to_owned();
    };
    let lang = first.to_ascii_lowercase();
    if !(2..=3).contains(&lang.len()) || !lang.bytes().all(|b| b.is_ascii_lowercase()) {
        return "en".to_owned();
    }
    if let Some(second) = parts.get(1) {
        let region = second.to_ascii_uppercase();
        if region.len() == 2 && region.bytes().all(|b| b.is_ascii_uppercase()) {
            return format!("{lang}-{region}");
        }
    }
    lang
}

pub fn read_language(path: &Path, system_fallback: &str) -> String {
    if let Ok(content) = fs::read_to_string(path) {
        let first_line = content.lines().next().unwrap_or("").trim();
        let valid = !first_line.is_empty()
            && first_line
                .bytes()
                .all(|b| b.is_ascii_alphabetic() || b == b'-');
        if valid {
            return normalize_code(first_line);
        }
        return "en".to_owned();
    }
    if !system_fallback.is_empty() {
        return normalize_code(system_fallback);
    }
    let env_lang = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_else(|_| "en".to_owned());
    normalize_code(&env_lang)
}

pub fn default_language_file() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"));
    config.join("omarchy/language")
}

pub fn normalize_override(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let norm = normalize_code(trimmed);
    if norm == "pt-BR" {
        "pt-BR".to_owned()
    } else if norm == "en" || norm.starts_with("en-") {
        "en".to_owned()
    } else {
        // Factory default for any non-pt-BR system/override is English.
        "en".to_owned()
    }
}

/// Resolves an effective UI locale with strict factory default:
/// `pt-BR` stays `pt-BR`; every other locale (including `pt-PT`, `es`, `fr`, empty) becomes `en`.
pub fn resolve_ui_language(raw: &str) -> String {
    if normalize_code(raw) == "pt-BR" {
        "pt-BR".to_owned()
    } else {
        "en".to_owned()
    }
}

#[derive(Clone, Debug)]
pub struct Translator {
    pub language: String,
    pub override_lang: String,
    strings: HashMap<String, String>,
    language_file: PathBuf,
}

impl Translator {
    pub fn load_default() -> Self {
        Self::load_with_override("")
    }

    pub fn load_with_override(override_lang: &str) -> Self {
        let file = default_language_file();
        let ov = normalize_override(override_lang);
        let lang = if !ov.is_empty() {
            ov.clone()
        } else {
            read_language(&file, "")
        };
        let mut tr = Self::for_language(lang, file);
        tr.override_lang = ov;
        tr
    }

    pub fn for_language(language: String, language_file: PathBuf) -> Self {
        let mut strings: HashMap<String, String> =
            serde_json::from_str(EN_JSON).unwrap_or_default();
        let resolved = resolve_ui_language(&language);
        if resolved == "pt-BR" {
            if let Ok(overlay) = serde_json::from_str::<HashMap<String, String>>(PT_BR_JSON) {
                strings.extend(overlay);
            }
        }
        Self {
            language: resolved,
            override_lang: String::new(),
            strings,
            language_file,
        }
    }

    pub fn language_file(&self) -> &Path {
        &self.language_file
    }

    pub fn reload(&mut self) -> bool {
        let ov = self.override_lang.clone();
        self.reload_with_override(&ov)
    }

    pub fn reload_with_override(&mut self, override_lang: &str) -> bool {
        let ov = normalize_override(override_lang);
        let next = if !ov.is_empty() {
            ov.clone()
        } else {
            read_language(&self.language_file, "")
        };
        if next == self.language && ov == self.override_lang {
            return false;
        }
        let mut tr = Self::for_language(next, self.language_file.clone());
        tr.override_lang = ov;
        *self = tr;
        true
    }

    pub fn t(&self, key: &str) -> String {
        self.strings
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.to_owned())
    }

    pub fn group_sep(&self) -> &str {
        self.strings
            .get("number.group")
            .map(String::as_str)
            .unwrap_or(",")
    }

    pub fn decimal_sep(&self) -> &str {
        self.strings
            .get("number.decimal")
            .map(String::as_str)
            .unwrap_or(".")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_locale_codes() {
        assert_eq!(normalize_code("pt_BR.UTF-8"), "pt-BR");
        assert_eq!(normalize_code("en_US@euro"), "en-US");
        assert_eq!(normalize_code("fr"), "fr");
        assert_eq!(normalize_code("123"), "en");
    }

    #[test]
    fn layers_english_and_pt_br_catalogs() {
        let tr_pt = Translator::for_language("pt-BR".into(), PathBuf::from("/nonexistent"));
        assert_eq!(tr_pt.t("nav.settings"), "Configurações");
        assert_eq!(tr_pt.decimal_sep(), ",");

        let tr_en = Translator::for_language("en".into(), PathBuf::from("/nonexistent"));
        assert_eq!(tr_en.t("nav.settings"), "Settings");
        assert_eq!(tr_en.decimal_sep(), ".");
    }

    #[test]
    fn override_language_beats_file_and_falls_back_when_empty() {
        let dir = std::env::temp_dir().join(format!("ditando-i18n-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let lang_file = dir.join("language");
        fs::write(&lang_file, "pt-BR\n").unwrap();

        let mut tr = Translator::for_language("pt-BR".into(), lang_file.clone());
        assert!(tr.reload_with_override("en"));
        assert_eq!(tr.language, "en");
        assert_eq!(tr.t("nav.settings"), "Settings");

        assert!(tr.reload_with_override(""));
        assert_eq!(tr.language, "pt-BR");
        assert_eq!(tr.t("nav.settings"), "Configurações");

        // Any non-pt-BR locale strictly defaults to English (factory default).
        for non_pt_br in ["pt-PT", "pt", "es-ES", "fr", "", "invalid"] {
            let other = Translator::for_language(non_pt_br.into(), PathBuf::from("/nonexistent"));
            assert_eq!(other.language, "en", "expected en for {non_pt_br}");
            assert_eq!(other.t("nav.settings"), "Settings");
        }
        let br_utf8 = Translator::for_language("pt_BR.UTF-8".into(), PathBuf::from("/nonexistent"));
        assert_eq!(br_utf8.language, "pt-BR");
        assert_eq!(br_utf8.t("nav.settings"), "Configurações");

        let _ = fs::remove_dir_all(&dir);
    }
}

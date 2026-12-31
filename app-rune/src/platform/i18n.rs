//! Port of `app/src/translator.{h,cpp}` to Rust.
//!
//! Layers `en.json` -> base language (`pt.json`) -> regional (`pt-BR.json`) directly from
//! `app/i18n/`, and tracks `~/.config/omarchy/language` live.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const EN_JSON: &str = include_str!("../../../app/i18n/en.json");
const PT_BR_JSON: &str = include_str!("../../../app/i18n/pt-BR.json");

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

#[derive(Clone, Debug)]
pub struct Translator {
    pub language: String,
    strings: HashMap<String, String>,
    language_file: PathBuf,
}

impl Translator {
    pub fn load_default() -> Self {
        let file = default_language_file();
        let lang = read_language(&file, "");
        Self::for_language(lang, file)
    }

    pub fn for_language(language: String, language_file: PathBuf) -> Self {
        let mut strings: HashMap<String, String> =
            serde_json::from_str(EN_JSON).unwrap_or_default();
        let norm = normalize_code(&language);
        let base = norm.split('-').next().unwrap_or("en");
        if base == "pt" || norm == "pt-BR" {
            if let Ok(overlay) = serde_json::from_str::<HashMap<String, String>>(PT_BR_JSON) {
                strings.extend(overlay);
            }
        }
        Self {
            language: norm,
            strings,
            language_file,
        }
    }

    pub fn language_file(&self) -> &Path {
        &self.language_file
    }

    pub fn reload(&mut self) -> bool {
        let next = read_language(&self.language_file, "");
        if next == self.language {
            return false;
        }
        *self = Self::for_language(next, self.language_file.clone());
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
}

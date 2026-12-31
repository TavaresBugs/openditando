//! The language packs and downloadable models: which are here, which are partway, and how they arrive.

use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{
    catalog::{Catalog, Entry, entry_json, suggest as suggest_pack, system_locales},
    download::{self, Control, Options, Outcome, Progress},
};

pub const VOICE: &str = "silero_vad.onnx";
pub const LANGUAGE: &str = "tinylid.bin";

pub fn folder() -> PathBuf {
    if let Some(dir) = std::env::var_os("DITANDO_MODELS_DIR")
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
    {
        return dir;
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(data) = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|path| path.is_absolute()) {
            return data.join("ditando/models");
        }
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        home.join("Library/Application Support/OpenDitando/models")
    }
    #[cfg(target_os = "windows")]
    {
        let base = std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("APPDATA"))
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_default();
        base.join("OpenDitando").join("models")
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|path| path.is_absolute());
        data.unwrap_or_else(|| home.join(".local/share")).join("ditando/models")
    }
}

/// The TinyASR packs, each with its state (`missing`, `partial`, `ready`) and downloaded bytes.
pub fn all() -> Value {
    all_in(&Catalog::embedded(), &folder())
}

pub fn all_in(catalog: &Catalog, folder: &Path) -> Value {
    let packs: Vec<Value> = catalog.packs().map(|entry| entry_json(entry, folder)).collect();
    json!(packs)
}

/// Whether what every pack needs beside it is here.
pub fn shared_ready() -> bool {
    shared_ready_in(&folder())
}

pub fn shared_ready_in(folder: &Path) -> bool {
    folder.join(VOICE).is_file() && folder.join(LANGUAGE).is_file()
}

/// The fewest packs that cover the languages: English comes in several. With `all`, a language
/// without a pack is an error; otherwise it is left out.
pub fn covering(languages: &[String], all: bool) -> Result<Vec<PathBuf>, String> {
    covering_in(&Catalog::embedded(), &folder(), languages, all)
}

pub fn covering_in(catalog: &Catalog, folder: &Path, languages: &[String], all: bool) -> Result<Vec<PathBuf>, String> {
    let mut missing: Vec<&str> = languages.iter().map(String::as_str).collect();
    let mut chosen = Vec::new();
    while !missing.is_empty() {
        let covers = |pack: &&Entry| {
            pack.languages.iter().filter(|language| missing.contains(&language.code.as_str())).count()
        };
        let best = catalog
            .packs()
            .filter(|pack| pack.state(folder).is_ready())
            .max_by_key(covers);
        let Some(pack) = best.filter(|pack| covers(pack) > 0) else {
            if all {
                return Err("no-pack".into());
            }
            break;
        };
        if let Some(file) = pack.primary_file() {
            chosen.push(folder.join(file));
        }
        let has: Vec<&str> = pack.languages.iter().map(|language| language.code.as_str()).collect();
        missing.retain(|language| !has.contains(language));
    }
    Ok(chosen)
}

/// Downloads a catalog entry (by id or legacy filename), plus any missing required shared files.
pub fn download(
    id_or_file: &str,
    control: &Control,
    options: &Options,
    progress: impl FnMut(Progress),
) -> Result<Outcome, String> {
    download_in(&Catalog::embedded(), &folder(), id_or_file, control, options, progress)
}

pub fn download_in(
    catalog: &Catalog,
    folder: &Path,
    id_or_file: &str,
    control: &Control,
    options: &Options,
    progress: impl FnMut(Progress),
) -> Result<Outcome, String> {
    let entry = catalog.find(id_or_file).ok_or_else(|| "unknown pack".to_string())?;
    let files = catalog.resolve_files(entry);
    download::fetch_all(folder, &files, control, options, progress)
}

/// Removes any partial download files for a catalog entry without touching finished files.
pub fn cancel(id_or_file: &str) -> Result<(), String> {
    cancel_in(&Catalog::embedded(), &folder(), id_or_file)
}

pub fn cancel_in(catalog: &Catalog, folder: &Path, id_or_file: &str) -> Result<(), String> {
    let entry = catalog.find(id_or_file).ok_or_else(|| "unknown pack".to_string())?;
    for file in catalog.resolve_files(entry) {
        if !folder.join(&file.path).is_file() {
            download::remove_partial(folder, &file.path);
        }
    }
    Ok(())
}

/// Removes an installed catalog entry (and any leftover partial files of its own).
pub fn remove(id_or_file: &str) -> Result<(), String> {
    remove_in(&Catalog::embedded(), &folder(), id_or_file)
}

pub fn remove_in(catalog: &Catalog, folder: &Path, id_or_file: &str) -> Result<(), String> {
    let entry = catalog.find(id_or_file).ok_or_else(|| "unknown pack".to_string())?;
    let mut removed_any = false;
    let mut last_error = None;
    for file in &entry.files {
        let had_part = download::part_path(folder, &file.path).exists();
        download::remove_partial(folder, &file.path);
        if had_part {
            removed_any = true;
        }
        match fs::remove_file(folder.join(&file.path)) {
            Ok(()) => removed_any = true,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => last_error = Some(error.to_string()),
        }
    }
    if let Some(error) = last_error {
        return Err(error);
    }
    if !removed_any {
        return Err("not found".into());
    }
    Ok(())
}

/// Suggests which TinyASR pack fits the language of the system.
pub fn suggest() -> Result<Value, String> {
    suggest_pack(&Catalog::embedded(), &system_locales(), &folder())
}

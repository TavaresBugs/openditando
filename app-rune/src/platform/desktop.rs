//! Port of `app/src/desktopplatform.{h}` + `platform_linux.cpp` + `platform_other.cpp`.

use std::path::{Path, PathBuf};
use std::process::Command;

pub fn home_path() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_path().join(".config"))
        .join("ditando")
}

pub fn engine_path() -> PathBuf {
    if let Ok(env) = std::env::var("DITANDO_ENGINE") {
        if !env.is_empty() {
            return PathBuf::from(env);
        }
    }
    if let Some(found) = find_in_path("ditando") {
        return found;
    }
    home_path().join(".local/bin/ditando")
}

pub fn find_in_path(program: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(program);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn is_safe_window_class(window_class: &str) -> bool {
    !window_class.is_empty()
        && window_class
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

pub fn focus_window(window_class: &str) {
    if !is_safe_window_class(window_class) {
        return;
    }
    let Some(hyprctl) = find_in_path("hyprctl") else {
        return;
    };
    let lua_expr = format!("hl.dsp.focus({{ window = \"class:^{window_class}$\" }})");
    let legacy = format!("class:^{window_class}$");
    std::thread::spawn(move || {
        let ok = Command::new(&hyprctl)
            .args(["dispatch", &lua_expr])
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            let _ = Command::new(&hyprctl)
                .args(["dispatch", "focuswindow", &legacy])
                .status();
        }
    });
}

pub fn query_reduce_motion() -> bool {
    let Some(hyprctl) = find_in_path("hyprctl") else {
        return false;
    };
    let Ok(out) = Command::new(hyprctl)
        .args(["-j", "getoption", "animations:enabled"])
        .output()
    else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    serde_json::from_slice::<serde_json::Value>(&out.stdout)
        .ok()
        .and_then(|v| v.get("int").and_then(serde_json::Value::as_i64))
        .is_some_and(|n| n == 0)
}

pub fn copy_to_clipboard(text: &str) {
    if text.is_empty() {
        return;
    }
    // Primary fallback for Wayland/Linux when invoked outside a Rune Tx.
    if let Some(wl_copy) = find_in_path("wl-copy") {
        let mut child = match Command::new(wl_copy)
            .stdin(std::process::Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(_) => return,
        };
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(text.as_bytes());
        }
    }
}

pub fn state_dir() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_path().join(".local/state"))
        .join("ditando")
}

pub fn models_dir() -> PathBuf {
    config_dir().join("models")
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

pub fn history_path() -> PathBuf {
    state_dir().join("history.json")
}

pub fn days_path() -> PathBuf {
    state_dir().join("days.json")
}

pub fn words_path() -> PathBuf {
    config_dir().join("words.json")
}

pub fn shortcut_path() -> PathBuf {
    config_dir().join("shortcut")
}

pub fn catalog_stamp_path() -> PathBuf {
    state_dir().join("catalog.stamp")
}

pub fn packs_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_path().join(".local/share"))
        .join("ditando/models")
}

pub fn hyprctl_path() -> Option<PathBuf> {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        return None;
    }
    if std::env::var_os("DITANDO_NO_HYPRCTL").is_some() {
        return None;
    }
    find_in_path("hyprctl")
}

pub fn hyprland_active() -> bool {
    hyprctl_path().is_some()
}

pub fn ensure_parent(path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_window_class_names() {
        assert!(is_safe_window_class("openditando"));
        assert!(is_safe_window_class("org.example.App-1_2"));
        assert!(!is_safe_window_class("bad; rm -rf /"));
        assert!(!is_safe_window_class(""));
    }
}

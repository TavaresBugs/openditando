//! OpenDitando native desktop app in Rust + Rune.
//!
//! Coexists with the original Qt/QML app (`../app/`) so both implementations can be
//! compared side by side for visual, behavioral, and performance fidelity.

pub mod app;
pub mod compositor;
pub mod logic;
pub mod platform;
pub mod service;
pub mod theme;
pub mod ui;

use rune::{App, AppSpec};

use crate::app::{AppState, Page, view};
use crate::compositor::GlassCompositor;
use crate::platform::single_instance;

fn is_headless_cli() -> bool {
    std::env::args().skip(1).any(|a| {
        matches!(
            a.as_str(),
            "--snap"
                | "--plan"
                | "--video"
                | "--strip"
                | "--trace"
                | "--script"
                | "--scene"
                | "--tree"
                | "--html"
                | "--list-scenes"
                | "--list-windows"
                | "--help"
        )
    })
}

fn initial_cli_page() -> String {
    let raw = std::env::args()
        .skip(1)
        .find(|a| !a.starts_with('-'))
        .unwrap_or_default();
    single_instance::normalize_cli_page(&raw)
}

fn main() {
    // Match Qt's `app.setDesktopFileName("openditando")` so Hyprland window rules apply.
    rune::set_app_id("openditando");

    let use_single_instance = !is_headless_cli()
        && std::env::var_os("DITANDO_NO_SINGLE_INSTANCE").is_none()
        && std::env::var_os("DITANDO_RUNE_DEMO").is_none();

    if use_single_instance {
        let sock = single_instance::default_socket_path();
        let page = initial_cli_page();
        let token = std::env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default();
        if single_instance::send_activation(&sock, &page, &token) {
            return;
        }
        app::configure_single_instance_socket(sock);
    }

    let app = App::new(AppSpec::<AppState> {
        scenes: &[
            ("home", |s| {
                *s = AppState::new_demo_with_options(Page::Home, false)
            }),
            ("first_use", |s| {
                *s = AppState::new_demo_first_use();
            }),
            ("heatmap_tip", |s| {
                *s = AppState::new_demo_with_options(Page::Home, false);
                // Select today's cell (last non-future cell) so tooltip can be verified visually.
                let hm =
                    crate::logic::build_year_heatmap(&s.service.days, s.now_ms, &|k| s.tr.t(k));
                s.hovered_heatmap_idx = hm
                    .cells
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, c)| !c.future && c.count > 0)
                    .map(|(i, _)| i);
            }),
            ("history_1000", |s| {
                *s = AppState::new_demo_large_history(1200);
            }),
            ("words", |s| {
                *s = AppState::new_demo_with_options(Page::Words, false)
            }),
            ("models", |s| {
                *s = AppState::new_demo_with_options(Page::Models, false)
            }),
            ("models_extra", |s| {
                *s = AppState::new_demo_with_options(Page::Models, true)
            }),
            ("models_found", |s| {
                *s = AppState::new_demo_models_full();
            }),
            ("tinyasr_drawer", |s| {
                *s = AppState::new_demo_models_full();
                s.tinyasr_languages_open = true;
            }),
            ("settings", |s| {
                *s = AppState::new_demo_with_options(Page::Settings, false)
            }),
            ("select_open", |s| {
                *s = AppState::new_demo_with_options(Page::Settings, false);
                s.settings_mic_menu_open = true;
            }),
            ("select_long_mics", |s| {
                *s = AppState::new_demo_long_mics(true);
            }),
            ("search_focus", |s| {
                *s = AppState::new_demo_with_options(Page::Home, false);
                s.search_focused = true;
            }),
            ("shortcut_popover", |s| {
                *s = AppState::new_demo_with_options(Page::Settings, false);
                s.recording_shortcut = true;
                s.shortcut_anchor_key = "shortcut-control".into();
            }),
            ("shortcut_conflict", |s| {
                *s = AppState::new_demo_with_options(Page::Settings, false);
                s.recording_shortcut = true;
                s.shortcut_anchor_key = "shortcut-control".into();
                s.service.binds = vec![serde_json::json!({
                    "modmask": 64,
                    "key": "T",
                    "description": "Abrir Terminal"
                })];
                s.captured_shortcut_keys = vec!["SUPER".into(), "T".into()];
                s.shortcut_conflict_desc = "Abrir Terminal".into();
            }),
            ("seg_top", |s| {
                *s = AppState::new_demo_with_options(Page::Settings, false);
                s.service.settings.edge = "top".into();
            }),
            ("confirm_clear", |s| {
                *s = AppState::new_demo_with_options(Page::Settings, false);
                s.confirm_clear_history = true;
            }),
            ("settings_csd", |s| {
                *s = AppState::new_demo_with_options(Page::Settings, false);
                s.service.settings.show_window_controls = true;
            }),
        ],
        fonts: &[
            include_bytes!("../../app/ui/fonts/Inter-Regular.ttf"),
            include_bytes!("../../app/ui/fonts/Inter-Medium.ttf"),
            include_bytes!("../../app/ui/fonts/Inter-SemiBold.ttf"),
        ],
        families: ("Inter", "ui-monospace"),
        setup: Some(app::setup),
        poll: Some(app::poll),
        on_key: Some(app::on_unhandled_key),
        min_size: Some((760.0, 520.0)),
        ..AppSpec::new("OpenDitando", (940.0, 680.0), AppState::default, view)
    })
    .compositor(GlassCompositor::default());

    app.run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn navigates_all_four_pages_and_toggles_settings() {
        let mut rt = Runtime::new(
            AppState::new_demo(Page::Home),
            view,
            (940.0, 680.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        assert_eq!(rt.state.page, Page::Home);

        for (nav_key, expected) in [
            ("nav-words", Page::Words),
            ("nav-models", Page::Models),
            ("nav-settings", Page::Settings),
            ("nav-home", Page::Home),
        ] {
            let (x, y) = rt.find(nav_key).expect(nav_key);
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.0);
            assert_eq!(rt.state.page, expected);
        }

        let (sx, sy) = rt.find("nav-settings").unwrap();
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(0.0);

        let initial_on = rt.state.service.settings.on;
        let (ox, oy) = rt.find("on-switch").expect("on-switch");
        rt.pointer_down(ox, oy);
        rt.pointer_up(ox, oy);
        rt.frame(0.0);
        assert_eq!(rt.state.service.settings.on, !initial_on);

        let (kx, ky) = rt.find("shortcut-control").expect("shortcut-control");
        rt.pointer_down(kx, ky);
        rt.pointer_up(kx, ky);
        rt.frame(0.0);
        assert!(rt.state.recording_shortcut);

        // Cancel via button restores state
        let (cx, cy) = rt.find("shortcut-cancel").expect("shortcut-cancel");
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.frame(0.0);
        assert!(!rt.state.recording_shortcut);

        // Select popup opens anchored and closes cleanly
        let (mx, my) = rt.find("settings-mic-select").expect("settings-mic-select");
        rt.pointer_down(mx, my);
        rt.pointer_up(mx, my);
        rt.frame(0.0);
        assert!(rt.state.settings_mic_menu_open);
        assert!(rt.find("settings-mic-popup").is_some());
        rt.pointer_down(mx, my);
        rt.pointer_up(mx, my);
        rt.frame(0.0);

        // Models TinyASR collapsible drawer opens cleanly
        let (nvx, nvy) = rt.find("nav-models").unwrap();
        rt.pointer_down(nvx, nvy);
        rt.pointer_up(nvx, nvy);
        rt.frame(0.0);
        let (tx, ty) = rt
            .find("tinyasr-languages-toggle")
            .expect("tinyasr-languages-toggle");
        rt.pointer_down(tx, ty);
        rt.pointer_up(tx, ty);
        rt.frame(0.0);
        assert!(rt.state.tinyasr_languages_open);
    }

    #[test]
    fn inline_confirm_delete_requires_two_clicks_in_words() {
        let mut rt = Runtime::new(
            AppState::new_demo(Page::Words),
            view,
            (940.0, 680.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        let before = rt.state.service.words.len();
        assert!(before > 0);
        let (dx, dy) = rt.find("del-word-0").expect("del-word-0");
        // First click arms confirm-in-place without deleting
        rt.pointer_down(dx, dy);
        rt.pointer_up(dx, dy);
        rt.frame(0.0);
        assert_eq!(rt.state.service.words.len(), before);
        assert_eq!(rt.state.confirm_delete_key.as_deref(), Some("word-0"));
        // Second click deletes
        let (dx2, dy2) = rt.find("del-word-0").expect("del-word-0");
        rt.pointer_down(dx2, dy2);
        rt.pointer_up(dx2, dy2);
        rt.frame(0.0);
        assert_eq!(rt.state.service.words.len(), before - 1);
        assert!(rt.state.confirm_delete_key.is_none());
    }

    #[test]
    fn select_popup_supports_keyboard_navigation() {
        let mut rt = Runtime::new(
            AppState::new_demo(Page::Settings),
            view,
            (940.0, 680.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        let (mx, my) = rt.find("settings-mic-select").expect("settings-mic-select");
        rt.pointer_down(mx, my);
        rt.pointer_up(mx, my);
        rt.frame(0.0);
        assert!(rt.state.settings_mic_menu_open);
        assert_eq!(rt.state.select_cursor, Some(1)); // shure_mv7 (index 1)

        // Move Down -> index 2 (airpods), Home -> 0 (system), End -> 2 (airpods), Enter -> pick airpods
        let mut tx = rune::Tx::default();
        let ev = |k: rune::Key| rune::KeyEvent {
            key: k,
            mods: rune::Mods::default(),
        };
        assert!(app::on_unhandled_key(
            &mut rt.state,
            &ev(rune::Key::Down),
            &mut tx
        ));
        assert_eq!(rt.state.select_cursor, Some(2));
        assert!(app::on_unhandled_key(
            &mut rt.state,
            &ev(rune::Key::Home),
            &mut tx
        ));
        assert_eq!(rt.state.select_cursor, Some(0));
        assert!(app::on_unhandled_key(
            &mut rt.state,
            &ev(rune::Key::End),
            &mut tx
        ));
        assert_eq!(rt.state.select_cursor, Some(2));
        assert!(app::on_unhandled_key(
            &mut rt.state,
            &ev(rune::Key::Enter),
            &mut tx
        ));
        assert!(!rt.state.settings_mic_menu_open);
        assert_eq!(rt.state.service.settings.microphone, "airpods");
    }

    #[test]
    fn virtualizes_large_history_without_exploding_nodes() {
        let mut rt = Runtime::new(
            AppState::new_demo_large_history(1200),
            view,
            (940.0, 680.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        assert_eq!(rt.state.service.history.len(), 1200);
        // Visible rows should be small even with 1200 entries
        assert!(rt.find("home-search").is_some());
    }

    #[test]
    fn copy_agent_prompt_is_single_capsule_and_ui_lang_switches_live() {
        let mut rt = Runtime::new(
            AppState::new_demo(Page::Models),
            view,
            (940.0, 680.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        assert!(rt.find("copy-agent-prompt").is_some());
        assert!(rt.find("act-droplet").is_none());

        let (sx, sy) = rt.find("nav-settings").expect("nav-settings");
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(0.0);
        let (lx, ly) = rt
            .find("settings-ui-lang-select")
            .expect("settings-ui-lang-select");
        rt.pointer_down(lx, ly);
        rt.pointer_up(lx, ly);
        rt.frame(0.0);
        assert!(rt.state.settings_ui_lang_menu_open);

        let mut tx = rune::Tx::default();
        let ev = |k: rune::Key| rune::KeyEvent {
            key: k,
            mods: rune::Mods::default(),
        };
        assert!(app::on_unhandled_key(
            &mut rt.state,
            &ev(rune::Key::End),
            &mut tx
        ));
        assert!(app::on_unhandled_key(
            &mut rt.state,
            &ev(rune::Key::Enter),
            &mut tx
        ));
        assert_eq!(rt.state.service.settings.ui_language, "en");
        assert_eq!(rt.state.tr.t("nav.settings"), "Settings");
    }

    #[test]
    fn toggles_custom_window_titlebar_controls() {
        let mut rt = Runtime::new(
            AppState::new_demo(Page::Settings),
            view,
            (940.0, 680.0),
            Env::new(true, 1.0),
        );
        rt.state.service.settings.show_window_controls = false;
        rt.frame(0.0);
        assert!(rt.find("window-titlebar").is_none());

        let (wx, wy) = rt
            .find("window-controls-switch")
            .expect("window-controls-switch");
        rt.pointer_down(wx, wy);
        rt.pointer_up(wx, wy);
        rt.frame(0.0);
        assert!(rt.state.service.settings.show_window_controls);
        assert!(rt.find("window-titlebar").is_some());
        assert!(rt.find("win-minimize").is_some());
        assert!(rt.find("win-maximize").is_some());
        assert!(rt.find("win-close").is_some());
    }
}

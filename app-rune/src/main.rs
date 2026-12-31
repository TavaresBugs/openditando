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

fn main() {
    // Match Qt's `app.setDesktopFileName("openditando")` so Hyprland window rules apply.
    rune::set_app_id("openditando");

    let app = App::new(AppSpec::<AppState> {
        scenes: &[
            ("home", |s| {
                *s = AppState::new_demo_with_options(Page::Home, false)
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
            ("settings", |s| {
                *s = AppState::new_demo_with_options(Page::Settings, false)
            }),
            ("select_open", |s| {
                *s = AppState::new_demo_with_options(Page::Settings, false);
                s.settings_mic_menu_open = true;
            }),
            ("search_focus", |s| {
                *s = AppState::new_demo_with_options(Page::Home, false);
                s.search_focused = true;
            }),
            ("tinyasr_drawer", |s| {
                *s = AppState::new_demo_with_options(Page::Models, false);
                s.tinyasr_languages_open = true;
            }),
            ("shortcut_popover", |s| {
                *s = AppState::new_demo_with_options(Page::Settings, false);
                s.recording_shortcut = true;
                s.shortcut_anchor_key = "shortcut-control".into();
            }),
            ("seg_top", |s| {
                *s = AppState::new_demo_with_options(Page::Settings, false);
                s.service.settings.edge = "top".into();
            }),
        ],
        fonts: &[
            include_bytes!("../../app/ui/fonts/Inter-Regular.ttf"),
            include_bytes!("../../app/ui/fonts/Inter-Medium.ttf"),
            include_bytes!("../../app/ui/fonts/Inter-SemiBold.ttf"),
        ],
        families: ("Inter", "ui-monospace"),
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

        // Cancel via Escape restores state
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
}

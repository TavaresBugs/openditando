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
    let app = App::new(AppSpec::<AppState> {
        scenes: &[
            ("home", |s| *s = AppState::new_demo(Page::Home)),
            ("words", |s| *s = AppState::new_demo(Page::Words)),
            ("models", |s| *s = AppState::new_demo(Page::Models)),
            ("settings", |s| *s = AppState::new_demo(Page::Settings)),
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
    }
}

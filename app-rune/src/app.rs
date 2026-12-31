//! Application shell mirroring `app/ui/App.qml` + `app/src/Main.qml`.

use std::time::{SystemTime, UNIX_EPOCH};

use rune::{Cx, El, Key, KeyEvent, Pixels, TextEdit, Tx, col, el, row, text};
use rune_kit::SelectState;

use crate::logic::{DayStats, HistoryEntry, WordEntry};
use crate::platform::i18n::Translator;
use crate::platform::microphones::Microphone;
use crate::service::{AppService, DataPaths, ModelInfo};
use crate::theme;
use crate::ui::brand_logo::{brand_logo, load_brand_logo};
use crate::ui::icons::{IconName, icon};
use crate::ui::{home_page, models_page, settings_page, words_page};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Home,
    Words,
    Models,
    Settings,
}

impl Page {
    pub fn from_cli(raw: &str) -> Self {
        match raw {
            "words" => Self::Words,
            "models" | "languages" => Self::Models,
            "settings" => Self::Settings,
            _ => Self::Home,
        }
    }
}

pub struct AppState {
    pub page: Page,
    pub tr: Translator,
    pub service: AppService,
    pub logo: Pixels,
    pub now_ms: i64,

    // UI transient state
    pub search_query: TextEdit,
    pub search_focused: bool,
    pub heatmap_width: f32,
    pub expanded_history_key: Option<String>,
    pub word_input: TextEdit,
    pub heard_input: TextEdit,
    pub editing_word_index: Option<usize>,
    pub model_target_input: TextEdit,
    pub model_name_input: TextEdit,
    pub model_field_input: TextEdit,
    pub model_key_input: TextEdit,
    pub copied_agent_prompt: bool,
    pub formats_open: bool,
    pub tinyasr_languages_open: bool,
    pub tinyasr_lang_filter: TextEdit,
    pub tinyasr_filter_focused: bool,
    pub mic_open: SelectState,
    pub retention_open: SelectState,
    pub settings_mic_menu_open: bool,
    pub settings_ret_menu_open: bool,
    pub home_mic_menu_open: bool,
    pub recording_shortcut: bool,
    pub shortcut_anchor_key: String,
    pub captured_shortcut_keys: Vec<String>,
    pub shortcut_validation_reason: String,
    pub confirm_clear_history: bool,
    pub pending_retention: Option<(String, usize)>,
}

fn load_logo() -> Pixels {
    // Transparent in-app mark matching `app/ui/BrandLogo.qml` (NOT the launcher square icon).
    load_brand_logo(theme::HEX_TEXT, theme::HEX_ACCENT, false, 96)
}

fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl AppState {
    pub fn new_real(initial_page: Page) -> Self {
        Self {
            page: initial_page,
            tr: Translator::load_default(),
            service: AppService::load_default(),
            logo: load_logo(),
            now_ms: now_epoch_ms(),
            search_query: TextEdit::default(),
            search_focused: false,
            heatmap_width: 680.0,
            expanded_history_key: None,
            word_input: TextEdit::default(),
            heard_input: TextEdit::default(),
            editing_word_index: None,
            model_target_input: TextEdit::default(),
            model_name_input: TextEdit::default(),
            model_field_input: TextEdit::default(),
            model_key_input: TextEdit::default(),
            copied_agent_prompt: false,
            formats_open: false,
            tinyasr_languages_open: false,
            tinyasr_lang_filter: TextEdit::default(),
            tinyasr_filter_focused: false,
            mic_open: SelectState::default(),
            retention_open: SelectState::default(),
            settings_mic_menu_open: false,
            settings_ret_menu_open: false,
            home_mic_menu_open: false,
            recording_shortcut: false,
            shortcut_anchor_key: "shortcut-control".into(),
            captured_shortcut_keys: Vec::new(),
            shortcut_validation_reason: String::new(),
            confirm_clear_history: false,
            pending_retention: None,
        }
    }

    /// Rich deterministic sample dataset for side-by-side headless comparison with Qt screenshots.
    pub fn new_demo(initial_page: Page) -> Self {
        Self::new_demo_with_options(initial_page, true)
    }

    pub fn new_demo_with_options(initial_page: Page, include_extra_model: bool) -> Self {
        let now_ms = 1_798_750_000_000i64; // 2026-12-31
        let temp =
            std::env::temp_dir().join(format!("openditando-rune-demo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        let paths = DataPaths {
            settings: temp.join("settings.json"),
            words: temp.join("words.json"),
            history: temp.join("history.json"),
            days: temp.join("days.json"),
            models_dir: temp.join("models"),
        };
        let mut service = AppService::load(paths, false);
        service.microphones = vec![
            Microphone {
                name: "shure_mv7".into(),
                description: "Shure MV7 USB".into(),
            },
            Microphone {
                name: "airpods".into(),
                description: "AirPods Pro".into(),
            },
        ];
        service.settings.microphone = "shure_mv7".into();
        service.history = vec![
            HistoryEntry {
                text: "Vamos comparar a versão em Rust com Rune lado a lado com o Qt atual.".into(),
                at: now_ms - 120_000,
                seconds: Some(4.2),
            },
            HistoryEntry {
                text: "Revisar a consistência visual dos switches, bordas e tipografia Inter."
                    .into(),
                at: now_ms - 3_600_000,
                seconds: Some(3.8),
            },
            HistoryEntry {
                text: "Testar o modelo Whisper Base Q8_0 em português e inglês.".into(),
                at: now_ms - 86_400_000 - 1_200_000,
                seconds: Some(2.9),
            },
        ];
        for (offset_days, count, words, secs) in [
            (0i64, 5u64, 142u64, 42.0),
            (1, 3, 88, 25.0),
            (2, 7, 210, 61.0),
            (4, 2, 46, 14.0),
            (7, 4, 120, 38.0),
            (12, 6, 185, 53.0),
            (18, 1, 24, 8.0),
            (25, 5, 160, 46.0),
            (40, 3, 95, 29.0),
            (65, 8, 260, 74.0),
            (90, 4, 112, 33.0),
            (120, 6, 198, 57.0),
            (150, 2, 54, 16.0),
        ] {
            let key = crate::logic::local_day_key(now_ms - offset_days * 86_400_000);
            service.days.insert(
                key,
                DayStats {
                    count,
                    words,
                    seconds: secs,
                    timed: words,
                },
            );
        }
        service.words = vec![
            WordEntry {
                word: "OpenDitando".into(),
                heard: vec!["open ditando".into()],
            },
            WordEntry {
                word: "Hyprland".into(),
                heard: vec!["hyper land".into()],
            },
            WordEntry {
                word: "Fair Value Gap".into(),
                heard: vec!["fair velho garp".into()],
            },
        ];
        service.models = if include_extra_model {
            vec![ModelInfo {
                id: "whisper-base".into(),
                name: "Whisper Base Q8_0".into(),
                local: true,
                detail: "85 MB · Offline".into(),
                kind: "file".into(),
            }]
        } else {
            Vec::new()
        };

        Self {
            page: initial_page,
            tr: Translator::for_language("pt-BR".into(), temp.join("language")),
            service,
            logo: load_logo(),
            now_ms,
            search_query: TextEdit::default(),
            search_focused: false,
            heatmap_width: 680.0,
            expanded_history_key: None,
            word_input: TextEdit::default(),
            heard_input: TextEdit::default(),
            editing_word_index: None,
            model_target_input: TextEdit::default(),
            model_name_input: TextEdit::default(),
            model_field_input: TextEdit::default(),
            model_key_input: TextEdit::default(),
            copied_agent_prompt: false,
            formats_open: false,
            tinyasr_languages_open: false,
            tinyasr_lang_filter: TextEdit::default(),
            tinyasr_filter_focused: false,
            mic_open: SelectState::default(),
            retention_open: SelectState::default(),
            settings_mic_menu_open: false,
            settings_ret_menu_open: false,
            home_mic_menu_open: false,
            recording_shortcut: false,
            shortcut_anchor_key: "shortcut-control".into(),
            captured_shortcut_keys: Vec::new(),
            shortcut_validation_reason: String::new(),
            confirm_clear_history: false,
            pending_retention: None,
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        let initial = std::env::args()
            .nth(1)
            .map(|a| Page::from_cli(&a))
            .unwrap_or(Page::Home);
        if std::env::var_os("DITANDO_RUNE_DEMO").is_some() {
            Self::new_demo(initial)
        } else {
            Self::new_real(initial)
        }
    }
}

fn nav_item(
    key: &str,
    label: &str,
    ico: IconName,
    target: Page,
    active: bool,
    scale: f32,
    hair: f32,
) -> El {
    let mut r = row()
        .key(key)
        .role("tab")
        .focusable(true)
        .w_full()
        .h(36.0)
        .px(12.0)
        .gap(11.0)
        .center_y()
        .radius(theme::RADIUS_SMALL)
        .on_press(move |st: &mut AppState| {
            st.page = target;
            st.recording_shortcut = false;
            st.settings_mic_menu_open = false;
            st.settings_ret_menu_open = false;
            st.home_mic_menu_open = false;
        })
        .child(icon(
            ico,
            if active {
                theme::HEX_TEXT
            } else {
                theme::HEX_TEXT_MUTED
            },
            16.0,
            scale,
        ))
        .child(
            text(label)
                .font(theme::font_body_medium())
                .color(if active {
                    theme::text()
                } else {
                    theme::text_muted()
                }),
        );

    if active {
        r = r.fill(theme::l2()).border(hair, theme::rim_subtle());
    }
    r
}

fn rune_key_to_shortcut_name(key: &Key) -> Option<String> {
    match key {
        Key::Text(s) if s == " " => Some("SPACE".into()),
        Key::Text(s) if !s.is_empty() => Some(s.to_uppercase()),
        Key::Enter => Some("RETURN".into()),
        Key::Tab => Some("TAB".into()),
        Key::Backspace => Some("BACKSPACE".into()),
        Key::Delete => Some("DELETE".into()),
        Key::Left => Some("LEFT".into()),
        Key::Right => Some("RIGHT".into()),
        Key::Up => Some("UP".into()),
        Key::Down => Some("DOWN".into()),
        Key::Home => Some("HOME".into()),
        Key::End => Some("END".into()),
        Key::PageUp => Some("PAGEUP".into()),
        Key::PageDown => Some("PAGEDOWN".into()),
        Key::Function(n) => Some(format!("F{n}")),
        _ => None,
    }
}

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let scale = cx.env().scale;
    let hair = 1.0 / scale;
    let k = theme::make_kit();
    let mut overlays = Vec::new();

    let sidebar = col()
        .key("sidebar")
        .w(theme::SIDEBAR_WIDTH)
        .h_full()
        .px(10.0)
        .py(18.0)
        .fill(theme::bg())
        .child(
            row()
                .h(24.0)
                .px(10.0)
                .mb(16.0)
                .gap(10.0)
                .center_y()
                .child(brand_logo(&s.logo, 24.0, s.service.settings.on))
                .child(
                    text("OpenDitando")
                        .font(theme::font_subtitle())
                        .color(theme::text()),
                ),
        )
        .child(nav_item(
            "nav-home",
            &s.tr.t("nav.home"),
            IconName::Home,
            Page::Home,
            s.page == Page::Home,
            scale,
            hair,
        ))
        .child(nav_item(
            "nav-words",
            &s.tr.t("nav.words"),
            IconName::Words,
            Page::Words,
            s.page == Page::Words,
            scale,
            hair,
        ))
        .child(nav_item(
            "nav-models",
            &s.tr.t("nav.models"),
            IconName::Models,
            Page::Models,
            s.page == Page::Models,
            scale,
            hair,
        ))
        .child(el().grow(1.0))
        .child(nav_item(
            "nav-settings",
            &s.tr.t("nav.settings"),
            IconName::Settings,
            Page::Settings,
            s.page == Page::Settings,
            scale,
            hair,
        ));

    let page_el = match s.page {
        Page::Home => home_page::view(s, &k, scale, hair, &mut overlays).key("page-home"),
        Page::Words => words_page::view(s, &k, scale, hair).key("page-words"),
        Page::Models => models_page::view(s, &k, scale, hair).key("page-models"),
        Page::Settings => settings_page::view(s, scale, hair, &mut overlays).key("page-settings"),
    };

    let main_panel = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .my(8.0)
        .mr(8.0)
        .radius(theme::RADIUS_PANEL)
        .fill(theme::page_bg())
        .border(hair, theme::page_border())
        .clip_rounded(14.0)
        .child(page_el);

    if s.recording_shortcut {
        let t = |key: &str| s.tr.t(key);
        let captured_labels: Vec<String> = s
            .captured_shortcut_keys
            .iter()
            .map(|k| crate::logic::format_shortcut_key(k, &t))
            .collect();
        let status_msg = match s.shortcut_validation_reason.as_str() {
            "incomplete" | "need-key" => None,
            "needModifier" | "need-mod" => Some(t("shortcutNeedMod")),
            "shift-letter" => Some(t("shortcutShiftLetter")),
            _ => None,
        };
        let can_save =
            !s.captured_shortcut_keys.is_empty() && s.shortcut_validation_reason.is_empty();
        let anchor = if s.shortcut_anchor_key.is_empty() {
            "shortcut-control"
        } else {
            s.shortcut_anchor_key.as_str()
        };
        overlays.push(crate::ui::controls::ui_shortcut_popover(
            anchor,
            t("shortcutPrompt"),
            t("shortcutWaiting"),
            status_msg,
            !s.shortcut_validation_reason.is_empty(),
            &captured_labels,
            can_save,
            t("cancel"),
            t("form.change"),
            scale,
            hair,
            |st: &mut AppState, tx: &mut Tx| {
                st.recording_shortcut = false;
                st.captured_shortcut_keys.clear();
                st.shortcut_validation_reason.clear();
                tx.set_inhibit_shortcuts(false);
            },
            |st: &mut AppState, tx: &mut Tx| {
                st.recording_shortcut = false;
                st.captured_shortcut_keys.clear();
                st.shortcut_validation_reason.clear();
                tx.set_inhibit_shortcuts(false);
            },
            |st: &mut AppState, tx: &mut Tx| {
                if st
                    .service
                    .set_shortcut_keys(st.captured_shortcut_keys.clone())
                    .is_ok()
                {
                    st.recording_shortcut = false;
                    st.captured_shortcut_keys.clear();
                    st.shortcut_validation_reason.clear();
                    tx.set_inhibit_shortcuts(false);
                }
            },
        ));
    }

    let root_body = row()
        .key("root")
        .w_full()
        .h_full()
        .fill(theme::bg())
        .on_key(|st: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            if !st.recording_shortcut {
                return false;
            }
            if ev.key == Key::Escape {
                st.recording_shortcut = false;
                st.captured_shortcut_keys.clear();
                st.shortcut_validation_reason.clear();
                tx.set_inhibit_shortcuts(false);
                return true;
            }
            let mut mods = Vec::new();
            if ev.mods.logo {
                mods.push("SUPER".to_owned());
            }
            if ev.mods.ctrl {
                mods.push("CTRL".to_owned());
            }
            if ev.mods.alt {
                mods.push("ALT".to_owned());
            }
            if ev.mods.shift {
                mods.push("SHIFT".to_owned());
            }
            if let Some(main_key) = rune_key_to_shortcut_name(&ev.key) {
                mods.push(main_key);
                let check = crate::logic::validate_shortcut_keys(&mods);
                if check.ok {
                    st.captured_shortcut_keys = check.keys;
                    st.shortcut_validation_reason.clear();
                } else {
                    st.captured_shortcut_keys = mods;
                    st.shortcut_validation_reason = check.error.to_owned();
                }
            } else if !mods.is_empty() {
                st.captured_shortcut_keys = mods;
                st.shortcut_validation_reason = "incomplete".into();
            }
            true
        })
        .child(sidebar)
        .child(main_panel);

    rune_kit::root(root_body, overlays)
}

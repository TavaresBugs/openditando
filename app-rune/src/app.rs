//! Application shell mirroring `app/ui/App.qml` + `app/src/Main.qml`.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rune::{Cx, El, Key, KeyEvent, Pixels, TextEdit, Tx, Waker, col, el, row, text};
use rune_kit::SelectState;

use crate::logic::{DayStats, HistoryEntry, WordEntry};
use crate::platform::desktop;
use crate::platform::i18n::Translator;
use crate::platform::live::{HyprEventListener, LiveWatcher, WatchKind, WatchTargets};
use crate::platform::microphones::Microphone;
use crate::platform::single_instance::SingleInstance;
use crate::service::{
    AppService, DataPaths, FoundModel, LanguagePack, ModelInfo, PackLang, SuggestedPack,
};
use crate::theme;
use crate::ui::brand_logo::{brand_logo, load_brand_logo};
use crate::ui::icons::{IconName, icon};
use crate::ui::{home_page, models_page, settings_page, words_page};

static SINGLE_INSTANCE_SOCK: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

pub fn configure_single_instance_socket(sock: PathBuf) {
    let slot = SINGLE_INSTANCE_SOCK.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = slot.lock() {
        *guard = Some(sock);
    }
}

fn take_single_instance_socket() -> Option<PathBuf> {
    SINGLE_INSTANCE_SOCK
        .get()
        .and_then(|m| m.lock().ok().and_then(|mut g| g.take()))
}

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
    pub now_s: f64,
    pub is_demo: bool,

    // Live runtime handles (not active in demo / headless snapshot mode)
    pub live_watcher: Option<LiveWatcher>,
    pub hypr_listener: Option<HyprEventListener>,
    pub single_instance: Option<SingleInstance>,

    // UI transient state
    pub window_width: f32,
    pub hovered_nav: Option<Page>,
    pub hovered_word_idx: Option<usize>,
    pub search_query: TextEdit,
    pub search_focused: bool,
    pub heatmap_width: f32,
    pub hovered_heatmap_idx: Option<usize>,
    pub last_heatmap_idx: Option<usize>,
    pub shortcut_popover_size: (f32, f32),
    pub confirm_dialog_size: (f32, f32),
    pub expanded_history_key: Option<String>,
    pub word_input: TextEdit,
    pub heard_input: TextEdit,
    pub editing_word_index: Option<usize>,
    pub editing_word_before: Option<String>,
    pub word_error: String,
    pub model_target_input: TextEdit,
    pub model_name_input: TextEdit,
    pub model_field_input: TextEdit,
    pub model_key_input: TextEdit,
    pub formats_open: bool,
    pub tinyasr_languages_open: bool,
    pub tinyasr_lang_filter: TextEdit,
    pub tinyasr_filter_focused: bool,
    pub mic_open: SelectState,
    pub retention_open: SelectState,
    pub settings_mic_menu_open: bool,
    pub settings_ret_menu_open: bool,
    pub settings_ui_lang_menu_open: bool,
    pub home_mic_menu_open: bool,
    pub recording_shortcut: bool,
    pub shortcut_anchor_key: String,
    pub captured_shortcut_keys: Vec<String>,
    pub shortcut_validation_reason: String,
    pub shortcut_conflict_desc: String,
    pub shortcut_feedback: String,
    pub shortcut_feedback_error: bool,
    pub shortcut_feedback_deadline: Option<f64>,
    pub confirm_clear_history: bool,
    pub pending_retention: Option<(String, usize)>,

    // Confirm-in-place (`UiButton.confirmInPlace`) & copy feedback timers
    pub confirm_delete_key: Option<String>,
    pub confirm_delete_deadline: Option<f64>,
    pub copied_key: Option<String>,
    pub copied_deadline: Option<f64>,

    // Spotlight radial hover light `(button_key, local_x, local_y)`
    pub spotlight: Option<(String, f32, f32)>,

    // Active pressed switch (`UiSwitch.qml` thumb pill stretch `20 -> 26px`)
    pub pressed_switch: Option<String>,

    // Focused text capsule (`UiField.qml` focus halo + border focus)
    pub focused_field: Option<String>,

    // Hyprland `animations:enabled` -> `cx.reduced_motion(...)` (`platform_linux.cpp:40-80`)
    pub reduce_motion: bool,

    // `UiSelect` keyboard & sliding hover cursor (`UiSelect.qml:181-243`)
    pub select_cursor: Option<usize>,
    pub select_scroll_y: f32,

    // `HomePage.qml:115-120` `holdTop()` scroll anchoring on resize
    pub home_scroll_y: f32,
    pub home_hold_top_pending: bool,

    // `UiButton.qml:155-158` checkmark pop scale animation (`0.3 -> 1.15 -> 1.0`, 320ms)
    pub copy_pop_start: Option<f64>,

    // Elastic segmented highlight (`UiHighlight` lead/lag "a gota")
    pub seg_from_idx: usize,
    pub seg_to_idx: usize,
    pub seg_anim_start: Option<f64>,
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
    fn base_state(
        initial_page: Page,
        tr: Translator,
        service: AppService,
        now_ms: i64,
        is_demo: bool,
    ) -> Self {
        let seg_idx = if service.settings.edge == "top" { 0 } else { 1 };
        Self {
            page: initial_page,
            tr,
            service,
            logo: load_logo(),
            now_ms,
            now_s: 0.0,
            is_demo,
            live_watcher: None,
            hypr_listener: None,
            single_instance: None,
            window_width: 940.0,
            hovered_nav: None,
            hovered_word_idx: None,
            search_query: TextEdit::default(),
            search_focused: false,
            heatmap_width: 680.0,
            hovered_heatmap_idx: None,
            last_heatmap_idx: None,
            shortcut_popover_size: (280.0, 140.0),
            confirm_dialog_size: (360.0, 160.0),
            expanded_history_key: None,
            word_input: TextEdit::default(),
            heard_input: TextEdit::default(),
            editing_word_index: None,
            editing_word_before: None,
            word_error: String::new(),
            model_target_input: TextEdit::default(),
            model_name_input: TextEdit::default(),
            model_field_input: TextEdit::default(),
            model_key_input: TextEdit::default().secure(),
            formats_open: false,
            tinyasr_languages_open: false,
            tinyasr_lang_filter: TextEdit::default(),
            tinyasr_filter_focused: false,
            mic_open: SelectState::default(),
            retention_open: SelectState::default(),
            settings_mic_menu_open: false,
            settings_ret_menu_open: false,
            settings_ui_lang_menu_open: false,
            home_mic_menu_open: false,
            recording_shortcut: false,
            shortcut_anchor_key: "shortcut-control".into(),
            captured_shortcut_keys: Vec::new(),
            shortcut_validation_reason: String::new(),
            shortcut_conflict_desc: String::new(),
            shortcut_feedback: String::new(),
            shortcut_feedback_error: false,
            shortcut_feedback_deadline: None,
            confirm_clear_history: false,
            pending_retention: None,
            confirm_delete_key: None,
            confirm_delete_deadline: None,
            copied_key: None,
            copied_deadline: None,
            spotlight: None,
            pressed_switch: None,
            focused_field: None,
            reduce_motion: false,
            select_cursor: None,
            select_scroll_y: 0.0,
            home_scroll_y: 0.0,
            home_hold_top_pending: false,
            copy_pop_start: None,
            seg_from_idx: seg_idx,
            seg_to_idx: seg_idx,
            seg_anim_start: None,
        }
    }

    pub fn new_real(initial_page: Page) -> Self {
        let service = AppService::load_default();
        let tr = Translator::load_with_override(&service.settings.ui_language);
        Self::base_state(initial_page, tr, service, now_epoch_ms(), false)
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
            shortcut: temp.join("shortcut"),
            catalog_stamp: temp.join("catalog.stamp"),
            models_dir: temp.join("models"),
            packs_dir: temp.join("packs"),
        };
        let mut service = AppService::load(paths, false);
        service.engine_path = temp.join("missing-engine");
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
        let initial_words = vec![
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
        let _ = service.save_words(initial_words);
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

        Self::base_state(
            initial_page,
            Translator::for_language("pt-BR".into(), temp.join("language")),
            service,
            now_ms,
            true,
        )
    }

    pub fn new_demo_long_mics(open_popup: bool) -> Self {
        let mut s = Self::new_demo_with_options(Page::Settings, false);
        s.service.microphones = vec![
            Microphone {
                name: "headset_mono".into(),
                description: "500 Series Chipset Family HD Audio Headset Mono Microphone".into(),
            },
            Microphone {
                name: "digital_mic".into(),
                description: "500 Series Chipset Family HD Audio Digital Microphone".into(),
            },
        ];
        s.service.settings.microphone = "headset_mono".into();
        s.settings_mic_menu_open = open_popup;
        s
    }

    pub fn new_demo_first_use() -> Self {
        let mut s = Self::new_demo_with_options(Page::Home, false);
        s.service.packs = vec![LanguagePack {
            id: "tinyasr-en-es-it-pt".into(),
            file: "en-es-it-pt.tzf".into(),
            installed: false,
            bytes: 38_016_698,
            downloaded: 0,
            state: "missing".into(),
            languages: vec![
                PackLang {
                    code: "pt".into(),
                    name: "Portuguese".into(),
                },
                PackLang {
                    code: "en".into(),
                    name: "English".into(),
                },
                PackLang {
                    code: "es".into(),
                    name: "Spanish".into(),
                },
                PackLang {
                    code: "it".into(),
                    name: "Italian".into(),
                },
            ],
        }];
        s.service.suggested = Some(SuggestedPack {
            id: "tinyasr-en-es-it-pt".into(),
            file: "en-es-it-pt.tzf".into(),
            language: "pt".into(),
            languages: vec!["pt".into(), "en".into(), "es".into(), "it".into()],
            size: 38_016_698,
            total_size: 38_016_698,
            downloaded: 0,
            state: "missing".into(),
        });
        s.service.history.clear();
        s
    }

    pub fn new_demo_models_full() -> Self {
        let mut s = Self::new_demo_with_options(Page::Models, true);
        s.service.packs = vec![
            LanguagePack {
                id: "tinyasr-en-es-it-pt".into(),
                file: "en-es-it-pt.tzf".into(),
                installed: true,
                bytes: 38_016_698,
                downloaded: 38_016_698,
                state: "ready".into(),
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
                installed: false,
                bytes: 32_000_000,
                downloaded: 14_400_000,
                state: "partial".into(),
                languages: vec![PackLang {
                    code: "fr".into(),
                    name: "French".into(),
                }],
            },
            LanguagePack {
                id: "tinyasr-de".into(),
                file: "de.tzf".into(),
                installed: false,
                bytes: 34_000_000,
                downloaded: 0,
                state: "missing".into(),
                languages: vec![PackLang {
                    code: "de".into(),
                    name: "German".into(),
                }],
            },
        ];
        s.service.downloading = "de.tzf".into();
        s.service.progress = 0.62;
        s.service.download_bytes = 21_080_000;
        s.service.download_total = 34_000_000;
        s.service.download_rate = 1_800_000.0;
        s.service.found_models = vec![FoundModel {
            name: "Servidor local (porta 8080)".into(),
            detail: "neste computador · http://127.0.0.1:8080".into(),
            recipe: serde_json::json!({
                "name": "Servidor local",
                "run": "http://127.0.0.1:8080"
            }),
        }];
        s
    }

    pub fn new_demo_large_history(count: usize) -> Self {
        let mut s = Self::new_demo_with_options(Page::Home, false);
        let now_ms = s.now_ms;
        s.service.history = (0..count)
            .map(|i| {
                let day_off = (i / 12) as i64;
                let min_off = ((i % 12) * 18) as i64;
                HistoryEntry {
                    text: format!(
                        "Ditado #{}: teste de virtualização com mais de mil linhas no Rune.",
                        i + 1
                    ),
                    at: now_ms - day_off * 86_400_000 - min_off * 60_000,
                    seconds: Some(2.5 + (i % 5) as f64 * 0.7),
                }
            })
            .collect();
        s
    }

    pub fn is_compact_for(win_w: f32) -> bool {
        win_w <= theme::COMPACT_BREAKPOINT
    }

    pub fn sidebar_width_for(win_w: f32) -> f32 {
        if Self::is_compact_for(win_w) {
            theme::SIDEBAR_WIDTH_COMPACT
        } else {
            theme::SIDEBAR_WIDTH
        }
    }

    pub fn pad_x_for(win_w: f32) -> f32 {
        if Self::is_compact_for(win_w) {
            18.0
        } else {
            32.0
        }
    }

    pub fn pad_y_for(win_w: f32) -> f32 {
        if Self::is_compact_for(win_w) {
            22.0
        } else {
            28.0
        }
    }

    pub fn content_width_for(win_w: f32) -> f32 {
        (win_w - Self::sidebar_width_for(win_w) - 8.0 - Self::pad_x_for(win_w) * 2.0).max(200.0)
    }

    pub fn content_width(&self) -> f32 {
        Self::content_width_for(self.window_width)
    }

    pub fn spot_for(&self, key: &str) -> Option<(f32, f32)> {
        self.spotlight
            .as_ref()
            .filter(|(k, _, _)| k == key)
            .map(|(_, x, y)| (*x, *y))
    }

    pub fn set_spot(&mut self, key: &str, pos: Option<(f32, f32)>) {
        match pos {
            Some((x, y)) => self.spotlight = Some((key.to_owned(), x, y)),
            None => {
                if self.spotlight.as_ref().is_some_and(|(k, _, _)| k == key) {
                    self.spotlight = None;
                }
            }
        }
    }

    pub fn is_switch_pressed(&self, key: &str) -> bool {
        self.pressed_switch.as_deref() == Some(key)
    }

    pub fn set_switch_pressed(&mut self, key: &str, pressed: bool) {
        if pressed {
            self.pressed_switch = Some(key.to_owned());
        } else if self.pressed_switch.as_deref() == Some(key) {
            self.pressed_switch = None;
        }
    }

    pub fn arm_confirm_delete(&mut self, key: String, tx: &mut Tx) {
        self.confirm_delete_key = Some(key);
        self.confirm_delete_deadline = Some(self.now_s + 2.4);
        tx.wake_after(Duration::from_millis(2400));
    }

    pub fn mark_copied(&mut self, key: String, text: &str, tx: &mut Tx) {
        if !text.is_empty() {
            tx.copy(text.to_owned());
            desktop::copy_to_clipboard(text);
        }
        self.copied_key = Some(key);
        self.copied_deadline = Some(self.now_s + 1.3);
        self.copy_pop_start = Some(self.now_s);
        tx.wake_after(Duration::from_millis(16));
    }

    /// Exact checkmark pop curve from `UiButton.qml:155-158`: `0.3 -> 1.15 -> 1.0` (320ms OutCubic).
    pub fn copy_check_scale(&self) -> f32 {
        let Some(start_s) = self.copy_pop_start else {
            return 1.0;
        };
        let elapsed = (self.now_s - start_s).max(0.0) as f32;
        let out_cubic = |t: f32| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
        if elapsed < 0.17 {
            0.3 + (1.15 - 0.3) * out_cubic(elapsed / 0.17)
        } else if elapsed < 0.32 {
            1.15 + (1.0 - 1.15) * out_cubic((elapsed - 0.17) / 0.15)
        } else {
            1.0
        }
    }

    pub fn set_shortcut_feedback(&mut self, text: String, is_error: bool, tx: &mut Tx) {
        self.shortcut_feedback = text;
        self.shortcut_feedback_error = is_error;
        self.shortcut_feedback_deadline = Some(self.now_s + 3.0);
        tx.wake_after(Duration::from_millis(3000));
    }

    pub fn close_popups(&mut self, tx: &mut Tx) {
        self.settings_mic_menu_open = false;
        self.settings_ret_menu_open = false;
        self.settings_ui_lang_menu_open = false;
        self.home_mic_menu_open = false;
        self.select_cursor = None;
        self.select_scroll_y = 0.0;
        if self.recording_shortcut {
            self.recording_shortcut = false;
            self.captured_shortcut_keys.clear();
            self.shortcut_validation_reason.clear();
            self.shortcut_conflict_desc.clear();
            tx.set_inhibit_shortcuts(false);
        }
    }

    pub fn start_edge_animation(&mut self, next_idx: usize, tx: &mut Tx) {
        if self.seg_to_idx == next_idx {
            return;
        }
        self.seg_from_idx = self.seg_to_idx;
        self.seg_to_idx = next_idx;
        self.seg_anim_start = Some(self.now_s);
        tx.wake_after(Duration::from_millis(16));
    }

    /// Returns `(start_x, width)` of the elastic `UiHighlight` pill ("a gota") for `ui_segmented`.
    pub fn seg_pill_geometry(&self, pad: f32, seg_w: f32, max_idx: usize) -> (f32, f32) {
        let from_x = pad + self.seg_from_idx.min(max_idx) as f32 * seg_w;
        let to_x = pad + self.seg_to_idx.min(max_idx) as f32 * seg_w;
        let Some(start_s) = self.seg_anim_start else {
            return (to_x, seg_w);
        };
        let elapsed = (self.now_s - start_s).max(0.0) as f32;
        let progress = (elapsed / 0.48).clamp(0.0, 1.0);
        let forward = to_x >= from_x;
        let lead_t = theme::mola((progress * 1.35).min(1.0)).min(1.0);
        let lag_t = theme::mola((progress * 1.12 - 0.10).max(0.0));
        let raw_start = from_x + (to_x - from_x) * if forward { lag_t } else { lead_t };
        let raw_end = (from_x + seg_w)
            + ((to_x + seg_w) - (from_x + seg_w)) * if forward { lead_t } else { lag_t };
        let min_pos = pad;
        let max_end = pad + (max_idx + 1) as f32 * seg_w;
        let cur_start = raw_start.max(min_pos);
        let cur_end = raw_end.min(max_end);
        (cur_start, (cur_end - cur_start).max(8.0))
    }
}

impl Default for AppState {
    fn default() -> Self {
        let initial = std::env::args()
            .skip(1)
            .find(|a| !a.starts_with('-'))
            .map(|a| Page::from_cli(&a))
            .unwrap_or(Page::Home);
        if std::env::var_os("DITANDO_RUNE_DEMO").is_some() {
            Self::new_demo(initial)
        } else {
            Self::new_real(initial)
        }
    }
}

pub fn setup(s: &mut AppState, waker: Waker) {
    if s.is_demo {
        return;
    }
    s.service.set_waker(waker.clone());

    if let Some(sock) = take_single_instance_socket() {
        let w = waker.clone();
        if let Ok(inst) = SingleInstance::listen(sock, move || w()) {
            s.single_instance = Some(inst);
        }
    }

    let targets = WatchTargets {
        settings: s.service.paths.settings.clone(),
        words: s.service.paths.words.clone(),
        history: s.service.paths.history.clone(),
        days: s.service.paths.days.clone(),
        shortcut: s.service.paths.shortcut.clone(),
        models_dir: s.service.paths.models_dir.clone(),
        packs_dir: s.service.paths.packs_dir.clone(),
        language_file: s.tr.language_file().to_path_buf(),
    };
    s.live_watcher = LiveWatcher::start(targets, waker.clone());
    if let Some(hypr_sock) = HyprEventListener::default_socket_path() {
        s.hypr_listener = Some(HyprEventListener::start(hypr_sock, waker));
    }
    s.service.refresh_all_async();
}

pub fn poll(s: &mut AppState, now: f64, tx: &mut Tx) -> bool {
    s.now_s = now;
    let mut dirty = false;

    // 1. Elastic segmented pill animation tick
    if let Some(start_s) = s.seg_anim_start {
        if now - start_s >= 0.48 {
            s.seg_anim_start = None;
        } else {
            tx.wake_after(Duration::from_millis(16));
        }
        dirty = true;
    }

    // 1b. Copy checkmark pop animation tick (`UiButton.qml:155-158`)
    if let Some(start_s) = s.copy_pop_start {
        if now - start_s >= 0.32 {
            s.copy_pop_start = None;
        } else {
            tx.wake_after(Duration::from_millis(16));
        }
        dirty = true;
    }

    // 1c. `HomePage.qml:115-120` `holdTop()` after window resize when already scrolled to top
    if s.home_hold_top_pending {
        s.home_hold_top_pending = false;
        tx.scroll_to_instant("home-scroll", 0.0, 0.0);
        dirty = true;
    }

    // 2. Timed transient UI resets (confirm-in-place, copy checkmark, shortcut feedback)
    if let Some(dl) = s.confirm_delete_deadline {
        if now >= dl {
            s.confirm_delete_key = None;
            s.confirm_delete_deadline = None;
            dirty = true;
        } else {
            tx.wake_at(dl);
        }
    }
    if let Some(dl) = s.copied_deadline {
        if now >= dl {
            s.copied_key = None;
            s.copied_deadline = None;
            dirty = true;
        } else {
            tx.wake_at(dl);
        }
    }
    if let Some(dl) = s.shortcut_feedback_deadline {
        if now >= dl {
            s.shortcut_feedback.clear();
            s.shortcut_feedback_error = false;
            s.shortcut_feedback_deadline = None;
            dirty = true;
        } else {
            tx.wake_at(dl);
        }
    }

    if s.is_demo {
        return dirty;
    }

    // 3. Single-instance activation from a second CLI invocation
    let activations: Vec<_> = s
        .single_instance
        .as_ref()
        .map(|si| {
            let mut out = Vec::new();
            while let Ok(act) = si.rx.try_recv() {
                out.push(act);
            }
            out
        })
        .unwrap_or_default();
    for act in activations {
        s.page = Page::from_cli(&act.page);
        s.close_popups(tx);
        match s.page {
            Page::Models => s.service.find_models_async(),
            Page::Home | Page::Settings => s.service.refresh_microphones_async(),
            Page::Words => {}
        }
        desktop::focus_window("openditando");
        dirty = true;
    }

    // 4. Live filesystem watcher events
    if let Some(lw) = s.live_watcher.as_ref() {
        let kinds = lw.drain();
        for kind in kinds {
            match kind {
                WatchKind::Settings => {
                    s.service.reload_settings();
                    let next_idx = if s.service.settings.edge == "top" {
                        0
                    } else {
                        1
                    };
                    s.seg_from_idx = next_idx;
                    s.seg_to_idx = next_idx;
                    s.seg_anim_start = None;
                    s.tr.reload_with_override(&s.service.settings.ui_language);
                }
                WatchKind::Words => s.service.reload_words(),
                WatchKind::History => {
                    s.now_ms = now_epoch_ms();
                    s.service.reload_history();
                }
                WatchKind::Days => {
                    s.now_ms = now_epoch_ms();
                    s.service.reload_days();
                }
                WatchKind::Shortcut => {
                    if !desktop::hyprland_active() {
                        s.service.sync_shortcut_from_file();
                    }
                }
                WatchKind::Models => s.service.refresh_models_async(),
                WatchKind::Packs => s.service.refresh_packs_async(),
                WatchKind::Language => {
                    s.tr.reload_with_override(&s.service.settings.ui_language);
                }
            }
            dirty = true;
        }
    }

    // 4b. Hyprland `.socket2.sock` `configreloaded>>` listener
    if let Some(hl) = s.hypr_listener.as_ref() {
        if hl.take_reloaded() {
            s.service.refresh_binds_async();
            s.service.refresh_reduce_motion_async();
            dirty = true;
        }
    }

    // 5. Async background processes (downloads, models, binds, microphones)
    let outcome = s.service.poll_processes();
    if outcome.changed {
        dirty = true;
    }
    if let Some(rm) = outcome.reduce_motion {
        if s.reduce_motion != rm {
            s.reduce_motion = rm;
            dirty = true;
        }
    }
    if outcome.model_added {
        s.model_target_input.clear();
        s.model_name_input.clear();
        s.model_field_input.clear();
        s.model_key_input.clear();
        dirty = true;
    }
    if let Some(ok) = outcome.shortcut_applied {
        let msg = if ok {
            s.tr.t("shortcutSaved")
        } else {
            s.tr.t("shortcutApplyFailed")
        };
        s.set_shortcut_feedback(msg, !ok, tx);
        dirty = true;
    }

    // If background downloads are running, keep polling gently if stdout didn't wake yet
    if s.service.has_active_processes() {
        tx.wake_after(Duration::from_millis(80));
    }

    dirty
}

/// Mirrors `UiSelect.qml:181-187` (`ensureCursorVisible`) so keyboard navigation keeps
/// the highlighted option inside the scrollable viewport for menus with >8 options.
pub fn ensure_select_cursor_visible(s: &mut AppState, tx: &mut Tx, scroll_key: &str, idx: usize) {
    let view_h = crate::ui::controls::SELECT_MAX_H;
    let row_y = 5.0 + idx as f32 * theme::CONTROL_HEIGHT;
    let row_bottom = row_y + theme::CONTROL_HEIGHT;
    if row_y < s.select_scroll_y {
        s.select_scroll_y = (row_y - 5.0).max(0.0);
        tx.scroll_to_instant(scroll_key, 0.0, s.select_scroll_y);
    } else if row_bottom > s.select_scroll_y + view_h {
        s.select_scroll_y = (row_bottom + 5.0 - view_h).max(0.0);
        tx.scroll_to_instant(scroll_key, 0.0, s.select_scroll_y);
    }
}

pub fn on_unhandled_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    // `UiSelect.qml:229-243`: full keyboard navigation when any select popup is open.
    if s.home_mic_menu_open || s.settings_mic_menu_open {
        let scroll_key = if s.home_mic_menu_open {
            "home-mic-popup-scroll"
        } else {
            "settings-mic-popup-scroll"
        };
        let len = s.service.microphones.len() + 1;
        match &ev.key {
            Key::Escape => {
                s.close_popups(tx);
                return true;
            }
            Key::Down => {
                let next = s.select_cursor.map_or(0, |c| (c + 1) % len);
                s.select_cursor = Some(next);
                ensure_select_cursor_visible(s, tx, scroll_key, next);
                return true;
            }
            Key::Up => {
                let next = s.select_cursor.map_or(len - 1, |c| (c + len - 1) % len);
                s.select_cursor = Some(next);
                ensure_select_cursor_visible(s, tx, scroll_key, next);
                return true;
            }
            Key::Home => {
                s.select_cursor = Some(0);
                ensure_select_cursor_visible(s, tx, scroll_key, 0);
                return true;
            }
            Key::End => {
                s.select_cursor = Some(len - 1);
                ensure_select_cursor_visible(s, tx, scroll_key, len - 1);
                return true;
            }
            Key::Enter | Key::Text(_)
                if matches!(&ev.key, Key::Enter) || matches!(&ev.key, Key::Text(t) if t == " ") =>
            {
                let idx = s.select_cursor.unwrap_or(0).min(len - 1);
                let val = if idx == 0 {
                    String::new()
                } else {
                    s.service
                        .microphones
                        .get(idx - 1)
                        .map(|m| m.name.clone())
                        .unwrap_or_default()
                };
                let _ = s.service.update_settings(|cfg| cfg.microphone = val);
                s.close_popups(tx);
                return true;
            }
            _ => {}
        }
    } else if s.settings_ui_lang_menu_open {
        let len = crate::ui::settings_page::UI_LANG_KEYS.len();
        match &ev.key {
            Key::Escape => {
                s.close_popups(tx);
                return true;
            }
            Key::Down => {
                let next = s.select_cursor.map_or(0, |c| (c + 1) % len);
                s.select_cursor = Some(next);
                return true;
            }
            Key::Up => {
                let next = s.select_cursor.map_or(len - 1, |c| (c + len - 1) % len);
                s.select_cursor = Some(next);
                return true;
            }
            Key::Home => {
                s.select_cursor = Some(0);
                return true;
            }
            Key::End => {
                s.select_cursor = Some(len - 1);
                return true;
            }
            Key::Enter | Key::Text(_)
                if matches!(&ev.key, Key::Enter) || matches!(&ev.key, Key::Text(t) if t == " ") =>
            {
                let idx = s.select_cursor.unwrap_or(0).min(len - 1);
                let next_val = crate::ui::settings_page::UI_LANG_KEYS[idx].to_owned();
                let _ = s
                    .service
                    .update_settings(|cfg| cfg.ui_language = next_val.clone());
                s.tr.reload_with_override(&next_val);
                s.close_popups(tx);
                return true;
            }
            _ => {}
        }
    } else if s.settings_ret_menu_open {
        const RET_KEYS: [&str; 5] = ["forever", "1y", "3m", "1m", "1w"];
        let len = RET_KEYS.len();
        match &ev.key {
            Key::Escape => {
                s.close_popups(tx);
                return true;
            }
            Key::Down => {
                let next = s.select_cursor.map_or(0, |c| (c + 1) % len);
                s.select_cursor = Some(next);
                return true;
            }
            Key::Up => {
                let next = s.select_cursor.map_or(len - 1, |c| (c + len - 1) % len);
                s.select_cursor = Some(next);
                return true;
            }
            Key::Home => {
                s.select_cursor = Some(0);
                return true;
            }
            Key::End => {
                s.select_cursor = Some(len - 1);
                return true;
            }
            Key::Enter | Key::Text(_)
                if matches!(&ev.key, Key::Enter) || matches!(&ev.key, Key::Text(t) if t == " ") =>
            {
                let idx = s.select_cursor.unwrap_or(0).min(len - 1);
                let next_val = RET_KEYS[idx];
                if next_val != s.service.settings.history_retention {
                    let expired =
                        crate::logic::count_expired_history(&s.service.history, next_val, s.now_ms);
                    if expired > 0 {
                        s.pending_retention = Some((next_val.to_owned(), expired));
                    } else {
                        let _ = s.service.apply_retention(next_val, s.now_ms);
                    }
                }
                s.close_popups(tx);
                return true;
            }
            _ => {}
        }
    }

    if ev.key == Key::Escape {
        if s.recording_shortcut
            || s.settings_mic_menu_open
            || s.settings_ret_menu_open
            || s.settings_ui_lang_menu_open
            || s.home_mic_menu_open
        {
            s.close_popups(tx);
            return true;
        }
        if s.confirm_clear_history || s.pending_retention.is_some() {
            s.confirm_clear_history = false;
            s.pending_retention = None;
            return true;
        }
        if s.confirm_delete_key.is_some() {
            s.confirm_delete_key = None;
            s.confirm_delete_deadline = None;
            return true;
        }
        if s.page == Page::Home && !s.search_query.text.is_empty() {
            s.search_query.clear();
            return true;
        }
    }

    if s.page == Page::Home
        && !s.recording_shortcut
        && !ev.mods.ctrl
        && !ev.mods.alt
        && !ev.mods.logo
    {
        if matches!(&ev.key, Key::Text(t) if t == "/") {
            s.search_focused = true;
            tx.focus("home-search-input", true);
            return true;
        }
    }
    false
}

fn nav_item(
    key: &str,
    label: &str,
    ico: IconName,
    target: Page,
    active: bool,
    hovered: bool,
    compact: bool,
    sidebar_w: f32,
    scale: f32,
) -> El {
    let pill_w = (sidebar_w - 20.0).max(36.0);
    let lit = active || hovered;
    let ico_hex = if lit {
        theme::HEX_TEXT
    } else {
        theme::HEX_TEXT_MUTED
    };

    // Match `App.qml:115-185`: ONLY the active item draws the 3D `UiHighlight` pill (`l2` +
    // curved top rim). Hovered inactive rows NEVER draw a background rectangle (which made
    // adjacent items touch and look stuck together) — they only brighten icon + text.
    let mut inner = if compact {
        row()
            .w_full()
            .h_full()
            .center()
            .child(icon(ico, ico_hex, 16.0, scale))
    } else {
        row()
            .w_full()
            .h_full()
            .px(12.0)
            .gap(11.0)
            .center_y()
            .child(icon(ico, ico_hex, 16.0, scale))
            .child(
                text(label)
                    .font(theme::font_body_medium())
                    .color(if lit {
                        theme::text()
                    } else {
                        theme::text_muted()
                    })
                    .max_lines(1)
                    .ellipsis("…"),
            )
    };

    let mut r = el()
        .key(key)
        .role("tab")
        .label(label)
        .focusable(true)
        .size(pill_w, 36.0)
        .radius(theme::RADIUS_SMALL)
        .on_hover_change(move |st: &mut AppState, inside: bool, _tx: &mut Tx| {
            if inside {
                st.hovered_nav = Some(target);
            } else if st.hovered_nav == Some(target) {
                st.hovered_nav = None;
            }
        })
        .on_press(move |st: &mut AppState, tx: &mut Tx| {
            st.page = target;
            st.close_popups(tx);
            st.confirm_delete_key = None;
            st.confirm_delete_deadline = None;
            st.spotlight = None;
            if !st.is_demo {
                match target {
                    Page::Models => st.service.find_models_async(),
                    Page::Home | Page::Settings => st.service.refresh_microphones_async(),
                    Page::Words => {}
                }
            }
        });

    if active {
        // Match `UiHighlight.qml` + `capsule_fill.frag` in linear light (softened from raw sRGB
        // so the top specular rim whispers instead of rendering a harsh wireframe line).
        r = r.fill(theme::l2()).child(crate::ui::controls::capsule_rim(
            pill_w,
            36.0,
            theme::RADIUS_SMALL,
            0.055,
            0.020,
            scale,
        ));
    }
    inner = inner.a11y_hidden();
    r.child(inner)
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
        Key::PageUp => Some("PAGE_UP".into()),
        Key::PageDown => Some("PAGE_DOWN".into()),
        Key::Function(n) => Some(format!("F{n}")),
        _ => None,
    }
}

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    cx.reduced_motion(s.reduce_motion || cx.system_reduced_motion());
    let scale = cx.env().scale;
    let hair = 1.0 / scale;
    let k = theme::make_kit();
    let mut overlays = Vec::new();

    let (win_w_raw, _win_h_raw) = cx.window_size();
    let win_w = if win_w_raw > 120.0 {
        win_w_raw
    } else {
        s.window_width
    };
    let compact = AppState::is_compact_for(win_w);
    let sidebar_w = AppState::sidebar_width_for(win_w);

    let brand_header = if compact {
        row().h(24.0).w_full().mb(16.0).center().child(brand_logo(
            &s.logo,
            24.0,
            s.service.settings.on,
        ))
    } else {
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
            )
    };

    let sidebar = col()
        .key("sidebar")
        .w(sidebar_w)
        .h_full()
        .px(10.0)
        .py(18.0)
        .fill(theme::bg())
        .child(brand_header)
        .child(nav_item(
            "nav-home",
            &s.tr.t("nav.home"),
            IconName::Home,
            Page::Home,
            s.page == Page::Home,
            s.hovered_nav == Some(Page::Home),
            compact,
            sidebar_w,
            scale,
        ))
        .child(nav_item(
            "nav-words",
            &s.tr.t("nav.words"),
            IconName::Words,
            Page::Words,
            s.page == Page::Words,
            s.hovered_nav == Some(Page::Words),
            compact,
            sidebar_w,
            scale,
        ))
        .child(nav_item(
            "nav-models",
            &s.tr.t("nav.models"),
            IconName::Models,
            Page::Models,
            s.page == Page::Models,
            s.hovered_nav == Some(Page::Models),
            compact,
            sidebar_w,
            scale,
        ))
        .child(el().grow(1.0))
        .child(nav_item(
            "nav-settings",
            &s.tr.t("nav.settings"),
            IconName::Settings,
            Page::Settings,
            s.page == Page::Settings,
            s.hovered_nav == Some(Page::Settings),
            compact,
            sidebar_w,
            scale,
        ));

    let page_el = match s.page {
        Page::Home => home_page::view(s, win_w, &k, scale, hair, &mut overlays).key("page-home"),
        Page::Words => words_page::view(s, win_w, &k, scale, hair).key("page-words"),
        Page::Models => models_page::view(s, win_w, &k, scale, hair).key("page-models"),
        Page::Settings => {
            settings_page::view(s, win_w, scale, hair, &mut overlays).key("page-settings")
        }
    };

    let main_panel = col()
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .radius(theme::RADIUS_PANEL)
        .fill(theme::page_bg())
        .border(hair, theme::page_border())
        .clip_rounded(14.0)
        .child(page_el);

    // Wrap `main_panel` in a padded slot instead of `.h_full().my(8.0)` so the bottom margin
    // shrinks the panel cleanly instead of pushing its bottom border 8px past the window edge!
    let main_slot = el()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .py(8.0)
        .pr(8.0)
        .child(main_panel);

    if s.recording_shortcut {
        let t = |key: &str| s.tr.t(key);
        let captured_labels: Vec<String> = s
            .captured_shortcut_keys
            .iter()
            .map(|k| crate::logic::format_shortcut_key(k, &t))
            .collect();
        let (status_msg, status_is_error) = match s.shortcut_validation_reason.as_str() {
            "incomplete" | "need-key" => (None, false),
            "needModifier" | "need-mod" => (Some(t("shortcutNeedMod")), true),
            "shift-letter" => (Some(t("shortcutShiftLetter")), true),
            "" if !s.shortcut_conflict_desc.is_empty() => (
                Some(crate::logic::arg_fmt(
                    &t("shortcutConflict"),
                    &[&s.shortcut_conflict_desc],
                )),
                false,
            ),
            _ => (None, false),
        };
        let can_save =
            !s.captured_shortcut_keys.is_empty() && s.shortcut_validation_reason.is_empty();
        let save_label = if !s.shortcut_conflict_desc.is_empty() {
            t("shortcutReplaceAnyway")
        } else {
            t("form.change")
        };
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
            status_is_error,
            &captured_labels,
            can_save,
            t("cancel"),
            save_label,
            s.shortcut_popover_size,
            s.spot_for("shortcut-cancel"),
            s.spot_for("shortcut-save"),
            scale,
            hair,
            |st: &mut AppState, pos| st.set_spot("shortcut-cancel", pos),
            |st: &mut AppState, pos| st.set_spot("shortcut-save", pos),
            |st: &mut AppState, rect: [f32; 4]| {
                if rect[2] > 10.0
                    && rect[3] > 10.0
                    && ((st.shortcut_popover_size.0 - rect[2]).abs() > 0.5
                        || (st.shortcut_popover_size.1 - rect[3]).abs() > 0.5)
                {
                    st.shortcut_popover_size = (rect[2], rect[3]);
                }
            },
            |st: &mut AppState, tx: &mut Tx| {
                st.close_popups(tx);
            },
            |st: &mut AppState, tx: &mut Tx| {
                st.close_popups(tx);
            },
            |st: &mut AppState, tx: &mut Tx| {
                let keys = st.captured_shortcut_keys.clone();
                if st.service.set_shortcut_keys(keys).is_ok() {
                    let msg = st.tr.t("shortcutSaved");
                    st.close_popups(tx);
                    st.set_shortcut_feedback(msg, false, tx);
                } else {
                    let msg = st.tr.t("shortcutApplyFailed");
                    st.set_shortcut_feedback(msg, true, tx);
                }
            },
        ));
    }

    let root_body = row()
        .key("root")
        .w_full()
        .h_full()
        .fill(theme::bg())
        .on_layout(|st: &mut AppState, rect: [f32; 4]| {
            if rect[2] > 120.0 && (st.window_width - rect[2]).abs() > 1.0 {
                if st.page == Page::Home && st.home_scroll_y <= 1.0 {
                    st.home_hold_top_pending = true;
                }
                st.window_width = rect[2];
                let est = st.content_width();
                if (st.heatmap_width - est).abs() > 1.5 {
                    st.heatmap_width = est;
                }
            }
        })
        .on_key(|st: &mut AppState, ev: &KeyEvent, tx: &mut Tx| {
            if !st.recording_shortcut {
                return false;
            }
            if ev.key == Key::Escape {
                st.close_popups(tx);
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
                    let t_fn = |key: &str| st.tr.t(key);
                    st.shortcut_conflict_desc =
                        crate::logic::find_shortcut_conflict(&check.keys, &st.service.binds, &t_fn);
                    st.captured_shortcut_keys = check.keys;
                    st.shortcut_validation_reason.clear();
                } else {
                    st.captured_shortcut_keys = mods;
                    st.shortcut_validation_reason = check.error.to_owned();
                    st.shortcut_conflict_desc.clear();
                }
            } else if !mods.is_empty() {
                st.captured_shortcut_keys = mods;
                st.shortcut_validation_reason = "incomplete".into();
                st.shortcut_conflict_desc.clear();
            }
            true
        })
        .child(sidebar)
        .child(main_slot);

    let content = if s.service.settings.show_window_controls {
        let win_btn = |key: &'static str,
                       lbl: &'static str,
                       ico: IconName,
                       hover_bg: rune::Color,
                       on_press: fn(&mut AppState, &mut Tx)| {
            el().key(key)
                .role("button")
                .label(lbl)
                .focusable(false)
                .size(34.0, 24.0)
                .radius(7.0)
                .hover_fill(hover_bg)
                .center()
                .on_press(on_press)
                .child(icon(ico, theme::HEX_TEXT_MUTED, 14.0, scale))
        };
        let titlebar = row()
            .key("window-titlebar")
            .w_full()
            .h(32.0)
            .px(8.0)
            .gap(2.0)
            .fill(theme::bg())
            .center_y()
            .child(
                el().key("window-drag-strip")
                    .grow(1.0)
                    .h_full()
                    .window_drag(),
            )
            .child(win_btn(
                "win-minimize",
                "Minimize",
                IconName::Minimize,
                theme::l2(),
                |_, tx| tx.minimize(),
            ))
            .child(win_btn(
                "win-maximize",
                "Maximize",
                IconName::Maximize,
                theme::l2(),
                |_, tx| tx.toggle_maximized(),
            ))
            .child(win_btn(
                "win-close",
                "Close",
                IconName::Close,
                rune::Color::srgb(0xe25446).alpha(0.32),
                |_, tx| tx.close_window(),
            ));

        col()
            .w_full()
            .h_full()
            .child(titlebar)
            .child(root_body.grow(1.0).min_h(0.0))
    } else {
        root_body
    };

    // Plain stack (instead of `rune_kit::root`) so floating glass overlays mount directly at
    // `opacity: 1.0` without an isolated enter-fade wrapper that starves `effect_backdrop(true)`
    // and causes text behind the popup to bleed through before snapping to glass.
    let mut shell = el().key("app-shell").w_full().h_full().child(content);
    for ov in overlays {
        shell = shell.child(ov);
    }
    shell
}

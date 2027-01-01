//! High-fidelity port of `app/ui/SettingsPage.qml` using exact OpenDitando controls
//! (`controls.rs` + `icons.rs`) — matched to Qt vertical rhythm (`58px` rows, elastic "a gota"
//! segmented pill, frosted Liquid Glass popups and confirmation dialogs).

use rune::{El, ScrollSpec, Tx, col, el, text};

use crate::app::AppState;
use crate::logic;
use crate::theme;
use crate::ui::controls::{
    self, ButtonVariant, ui_confirm_dialog, ui_section_card, ui_segmented_elastic,
    ui_select_trigger, ui_setting, ui_shortcut_control_with_feedback, ui_switch,
};
use crate::ui::icons::IconName;

const RETENTION_KEYS: [&str; 5] = ["forever", "1y", "3m", "1m", "1w"];
pub const UI_LANG_KEYS: [&str; 3] = ["", "pt-BR", "en"];

fn ui_lang_label(code: &str, t: &dyn Fn(&str) -> String) -> String {
    match code {
        "pt-BR" => t("uiLanguagePtBr"),
        "en" => t("uiLanguageEn"),
        _ => t("uiLanguageSystem"),
    }
}

pub fn view(s: &AppState, win_w: f32, scale: f32, hair: f32, overlays: &mut Vec<El>) -> El {
    let t = |key: &str| s.tr.t(key);

    let on_switch = ui_switch(
        "on-switch",
        t("dictationActive"),
        s.service.settings.on,
        s.is_switch_pressed("on-switch"),
        hair,
        |st: &mut AppState, p, _tx| st.set_switch_pressed("on-switch", p),
        |st: &mut AppState| {
            let next = !st.service.settings.on;
            let _ = st.service.update_settings(|cfg| cfg.on = next);
        },
    );

    let live_switch = ui_switch(
        "live-switch",
        t("live"),
        s.service.settings.live,
        s.is_switch_pressed("live-switch"),
        hair,
        |st: &mut AppState, p, _tx| st.set_switch_pressed("live-switch", p),
        |st: &mut AppState| {
            let next = !st.service.settings.live;
            let _ = st.service.update_settings(|cfg| cfg.live = next);
        },
    );

    let pos_idx = if s.service.settings.edge == "top" {
        0
    } else {
        1
    };
    let drop_geom = s.seg_anim_start.map(|_| s.seg_pill_geometry(3.0, 90.0, 1));
    let pos_seg = ui_segmented_elastic(
        "position-segmented",
        &[("top", t("top")), ("bottom", t("bottom"))],
        pos_idx,
        drop_geom,
        scale,
        hair,
        |st: &mut AppState, idx, tx: &mut Tx| {
            let edge = if idx == 0 { "top" } else { "bottom" };
            st.start_edge_animation(idx, tx);
            let _ = st.service.update_settings(|cfg| cfg.edge = edge.to_owned());
        },
    );

    let win_ctrl_switch = ui_switch(
        "window-controls-switch",
        t("windowControls"),
        s.service.settings.show_window_controls,
        s.is_switch_pressed("window-controls-switch"),
        hair,
        |st: &mut AppState, p, _tx| st.set_switch_pressed("window-controls-switch", p),
        |st: &mut AppState| {
            let next = !st.service.settings.show_window_controls;
            let _ = st
                .service
                .update_settings(|cfg| cfg.show_window_controls = next);
        },
    );

    let current_ui_lang =
        crate::platform::i18n::normalize_override(&s.service.settings.ui_language);
    let ui_lang_select = ui_select_trigger(
        "settings-ui-lang-select",
        ui_lang_label(&current_ui_lang, &t),
        None,
        s.settings_ui_lang_menu_open,
        s.spot_for("settings-ui-lang-select"),
        scale,
        |st: &mut AppState, pos| st.set_spot("settings-ui-lang-select", pos),
        |st: &mut AppState, tx: &mut Tx| {
            tx.instant();
            let next = !st.settings_ui_lang_menu_open;
            st.settings_ui_lang_menu_open = next;
            st.settings_mic_menu_open = false;
            st.settings_ret_menu_open = false;
            st.select_scroll_y = 0.0;
            st.select_cursor = next.then(|| {
                let norm =
                    crate::platform::i18n::normalize_override(&st.service.settings.ui_language);
                UI_LANG_KEYS.iter().position(|k| *k == norm).unwrap_or(0)
            });
        },
    );

    let current_mic_label = s
        .service
        .microphones
        .iter()
        .find(|m| m.name == s.service.settings.microphone)
        .map(|m| m.description.clone())
        .unwrap_or_else(|| t("systemMicrophone"));

    let mic_select = ui_select_trigger(
        "settings-mic-select",
        current_mic_label,
        Some(IconName::Mic),
        s.settings_mic_menu_open,
        s.spot_for("settings-mic-select"),
        scale,
        |st: &mut AppState, pos| st.set_spot("settings-mic-select", pos),
        |st: &mut AppState, tx: &mut Tx| {
            tx.instant();
            let next = !st.settings_mic_menu_open;
            st.settings_mic_menu_open = next;
            st.settings_ret_menu_open = false;
            st.settings_ui_lang_menu_open = false;
            st.select_scroll_y = 0.0;
            if next {
                let idx = st
                    .service
                    .microphones
                    .iter()
                    .position(|m| m.name == st.service.settings.microphone)
                    .map_or(0, |i| i + 1);
                st.select_cursor = Some(idx);
                crate::app::ensure_select_cursor_visible(st, tx, "settings-mic-popup-scroll", idx);
                if !st.is_demo {
                    st.service.refresh_microphones_async();
                }
            } else {
                st.select_cursor = None;
            }
        },
    );

    let shortcut_labels: Vec<String> = s
        .service
        .shortcut_keys
        .iter()
        .map(|k| logic::format_shortcut_key(k, &t))
        .collect();

    let shortcut_ctrl = ui_shortcut_control_with_feedback(
        "shortcut-control",
        &shortcut_labels,
        s.recording_shortcut && s.shortcut_anchor_key == "shortcut-control",
        &s.shortcut_feedback,
        s.shortcut_feedback_error,
        s.spot_for("shortcut-control"),
        scale,
        |st: &mut AppState, pos| st.set_spot("shortcut-control", pos),
        |st: &mut AppState, tx: &mut Tx| {
            tx.instant();
            let next = !st.recording_shortcut;
            st.recording_shortcut = next;
            st.shortcut_anchor_key = "shortcut-control".into();
            st.captured_shortcut_keys.clear();
            st.shortcut_validation_reason.clear();
            st.shortcut_conflict_desc.clear();
            st.settings_mic_menu_open = false;
            st.settings_ret_menu_open = false;
            tx.set_inhibit_shortcuts(next);
        },
    );

    let save_hist_switch = ui_switch(
        "save-history-switch",
        t("saveHistory"),
        s.service.settings.save_history,
        s.is_switch_pressed("save-history-switch"),
        hair,
        |st: &mut AppState, p, _tx| st.set_switch_pressed("save-history-switch", p),
        |st: &mut AppState| {
            let next = !st.service.settings.save_history;
            let _ = st.service.update_settings(|cfg| cfg.save_history = next);
        },
    );

    let current_ret_key = logic::valid_retention(&s.service.settings.history_retention);
    let current_ret_label = t(&format!("retention.{current_ret_key}"));

    let retention_select = ui_select_trigger(
        "retention-select",
        current_ret_label,
        None,
        s.settings_ret_menu_open,
        s.spot_for("retention-select"),
        scale,
        |st: &mut AppState, pos| st.set_spot("retention-select", pos),
        |st: &mut AppState, tx: &mut Tx| {
            tx.instant();
            let next = !st.settings_ret_menu_open;
            st.settings_ret_menu_open = next;
            st.settings_mic_menu_open = false;
            st.settings_ui_lang_menu_open = false;
            st.select_scroll_y = 0.0;
            st.select_cursor = next.then(|| {
                RETENTION_KEYS
                    .iter()
                    .position(|k| *k == st.service.settings.history_retention)
                    .unwrap_or(0)
            });
        },
    );

    let can_clear = !s.service.history.is_empty();
    let clear_btn = controls::ui_button_spot(
        "clear-history-button",
        t("clearHistory"),
        None,
        ButtonVariant::Soft,
        can_clear,
        s.spot_for("clear-history-button"),
        scale,
        |st: &mut AppState, pos| st.set_spot("clear-history-button", pos),
        |st: &mut AppState, tx: &mut Tx| {
            tx.instant();
            st.confirm_clear_history = true;
        },
    );

    if s.settings_ui_lang_menu_open {
        let opts: Vec<(String, String)> = UI_LANG_KEYS
            .iter()
            .map(|k| ((*k).to_owned(), ui_lang_label(k, &t)))
            .collect();
        overlays.push(controls::ui_select_popup(
            "settings-ui-lang-popup",
            "settings-ui-lang-select",
            &opts,
            &current_ui_lang,
            s.select_cursor,
            scale,
            hair,
            |st: &mut AppState, y| st.select_scroll_y = y,
            |st: &mut AppState, i| st.select_cursor = Some(i),
            |st: &mut AppState| {
                st.settings_ui_lang_menu_open = false;
                st.select_cursor = None;
                st.select_scroll_y = 0.0;
            },
            |st: &mut AppState, idx| {
                if let Some(&next_val) = UI_LANG_KEYS.get(idx) {
                    let owned = next_val.to_owned();
                    let _ = st
                        .service
                        .update_settings(|cfg| cfg.ui_language = owned.clone());
                    st.tr.reload_with_override(&owned);
                }
                st.settings_ui_lang_menu_open = false;
                st.select_cursor = None;
                st.select_scroll_y = 0.0;
            },
        ));
    }

    if s.settings_mic_menu_open {
        let mut opts = vec![(String::new(), t("systemMicrophone"))];
        for m in &s.service.microphones {
            opts.push((m.name.clone(), m.description.clone()));
        }
        let values: Vec<String> = opts.iter().map(|(v, _)| v.clone()).collect();
        overlays.push(controls::ui_select_popup(
            "settings-mic-popup",
            "settings-mic-select",
            &opts,
            &s.service.settings.microphone,
            s.select_cursor,
            scale,
            hair,
            |st: &mut AppState, y| st.select_scroll_y = y,
            |st: &mut AppState, i| st.select_cursor = Some(i),
            |st: &mut AppState| {
                st.settings_mic_menu_open = false;
                st.select_cursor = None;
                st.select_scroll_y = 0.0;
            },
            move |st: &mut AppState, idx| {
                if let Some(val) = values.get(idx) {
                    let v = val.clone();
                    let _ = st.service.update_settings(|cfg| cfg.microphone = v.clone());
                }
                st.settings_mic_menu_open = false;
                st.select_cursor = None;
                st.select_scroll_y = 0.0;
            },
        ));
    }

    if s.settings_ret_menu_open {
        let opts: Vec<(String, String)> = RETENTION_KEYS
            .iter()
            .map(|k| ((*k).to_owned(), t(&format!("retention.{k}"))))
            .collect();
        overlays.push(controls::ui_select_popup(
            "settings-ret-popup",
            "retention-select",
            &opts,
            current_ret_key,
            s.select_cursor,
            scale,
            hair,
            |st: &mut AppState, y| st.select_scroll_y = y,
            |st: &mut AppState, i| st.select_cursor = Some(i),
            |st: &mut AppState| {
                st.settings_ret_menu_open = false;
                st.select_cursor = None;
                st.select_scroll_y = 0.0;
            },
            |st: &mut AppState, idx| {
                if let Some(&next_val) = RETENTION_KEYS.get(idx) {
                    if next_val != st.service.settings.history_retention {
                        let expired =
                            logic::count_expired_history(&st.service.history, next_val, st.now_ms);
                        if expired > 0 {
                            st.pending_retention = Some((next_val.to_owned(), expired));
                        } else {
                            let _ = st.service.apply_retention(next_val, st.now_ms);
                        }
                    }
                }
                st.settings_ret_menu_open = false;
                st.select_cursor = None;
                st.select_scroll_y = 0.0;
            },
        ));
    }

    if s.confirm_clear_history {
        overlays.push(ui_confirm_dialog(
            "clear-confirm-backdrop",
            t("clearHistoryConfirmTitle"),
            t("clearHistoryConfirmBody"),
            "cancel-clear",
            "confirm-clear",
            t("cancel"),
            t("clearHistory"),
            s.window_width.min(win_w),
            s.confirm_dialog_size,
            s.spot_for("cancel-clear"),
            s.spot_for("confirm-clear"),
            scale,
            hair,
            |st: &mut AppState, pos| st.set_spot("cancel-clear", pos),
            |st: &mut AppState, pos| st.set_spot("confirm-clear", pos),
            |st: &mut AppState, rect: [f32; 4]| {
                if rect[2] > 10.0
                    && rect[3] > 10.0
                    && ((st.confirm_dialog_size.0 - rect[2]).abs() > 0.5
                        || (st.confirm_dialog_size.1 - rect[3]).abs() > 0.5)
                {
                    st.confirm_dialog_size = (rect[2], rect[3]);
                }
            },
            |st: &mut AppState| st.confirm_clear_history = false,
            |st: &mut AppState| {
                let _ = st.service.clear_history();
                st.confirm_clear_history = false;
            },
        ));
    }

    if let Some((ref target_ret, expired)) = s.pending_retention {
        let body_text = if expired == 1 {
            t("retentionConfirmOne")
        } else {
            logic::arg_fmt(&t("retentionConfirmMany"), &[&expired.to_string()])
        };
        let target_clone = target_ret.clone();
        overlays.push(ui_confirm_dialog(
            "retention-confirm-backdrop",
            t("retentionConfirmTitle"),
            body_text,
            "cancel-retention",
            "confirm-retention",
            t("cancel"),
            t("retentionConfirmAction"),
            s.window_width.min(win_w),
            s.confirm_dialog_size,
            s.spot_for("cancel-retention"),
            s.spot_for("confirm-retention"),
            scale,
            hair,
            |st: &mut AppState, pos| st.set_spot("cancel-retention", pos),
            |st: &mut AppState, pos| st.set_spot("confirm-retention", pos),
            |st: &mut AppState, rect: [f32; 4]| {
                if rect[2] > 10.0
                    && rect[3] > 10.0
                    && ((st.confirm_dialog_size.0 - rect[2]).abs() > 0.5
                        || (st.confirm_dialog_size.1 - rect[3]).abs() > 0.5)
                {
                    st.confirm_dialog_size = (rect[2], rect[3]);
                }
            },
            |st: &mut AppState| st.pending_retention = None,
            move |st: &mut AppState| {
                let _ = st.service.apply_retention(&target_clone, st.now_ms);
                st.pending_retention = None;
            },
        ));
    }

    let version_line = format!(
        "{} · {}",
        t("name"),
        logic::arg_fmt(&t("versionLabel"), &["0.1.0"])
    );
    let pad_x = AppState::pad_x_for(win_w);
    let pad_y = AppState::pad_y_for(win_w);

    let body = col()
        .w_full()
        .px(pad_x)
        .py(pad_y)
        .child(controls::section_heading(&t("settings")))
        .child(el().h(20.0))
        .child(ui_section_card(
            &t("settingsGeneral"),
            vec![
                ui_setting(
                    "row-on",
                    &t("dictationActive"),
                    Some(&t("dictationActiveHint")),
                    on_switch,
                ),
                ui_setting("row-live", &t("live"), Some(&t("liveHint")), live_switch),
                ui_setting("row-position", &t("position"), None, pos_seg),
                ui_setting(
                    "row-ui-language",
                    &t("uiLanguage"),
                    Some(&t("uiLanguageHint")),
                    ui_lang_select,
                ),
                ui_setting(
                    "row-window-controls",
                    &t("windowControls"),
                    Some(&t("windowControlsHint")),
                    win_ctrl_switch,
                ),
            ],
            hair,
        ))
        .child(el().h(22.0))
        .child(ui_section_card(
            &t("settingsAudioShortcut"),
            vec![
                ui_setting("row-mic", &t("microphone"), None, mic_select),
                ui_setting("row-shortcut", &t("shortcut"), None, shortcut_ctrl),
            ],
            hair,
        ))
        .child(el().h(22.0))
        .child(ui_section_card(
            &t("settingsHistory"),
            vec![
                ui_setting(
                    "row-save-history",
                    &t("saveHistory"),
                    Some(&t("saveHistoryHint")),
                    save_hist_switch,
                ),
                ui_setting(
                    "row-retention",
                    &t("historyRetention"),
                    None,
                    retention_select,
                ),
                ui_setting(
                    "row-clear-history",
                    &t("clearHistory"),
                    Some(&t("clearHistoryHint")),
                    clear_btn,
                ),
            ],
            hair,
        ))
        .child(
            text(version_line)
                .font(theme::font_small())
                .color(theme::text_faint())
                .mt(20.0),
        );

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(body)
}

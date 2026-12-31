//! High-fidelity port of `app/ui/SettingsPage.qml` using exact OpenDitando controls
//! (`controls.rs` + `icons.rs`) — matched to Qt vertical rhythm (`58px` rows, curved capsule rims).

use rune::{El, ScrollSpec, Tx, col, el, row, text};

use crate::app::AppState;
use crate::logic;
use crate::theme;
use crate::ui::controls::{
    self, ButtonVariant, ui_button, ui_section_card, ui_segmented, ui_select_trigger, ui_setting,
    ui_shortcut_control, ui_switch,
};
use crate::ui::icons::IconName;

const RETENTION_KEYS: [&str; 5] = ["forever", "1y", "3m", "1m", "1w"];

pub fn view(s: &AppState, scale: f32, hair: f32, overlays: &mut Vec<El>) -> El {
    let t = |key: &str| s.tr.t(key);

    let on_switch = ui_switch(
        "on-switch",
        t("dictationActive"),
        s.service.settings.on,
        hair,
        |st: &mut AppState| {
            let next = !st.service.settings.on;
            let _ = st.service.update_settings(|cfg| cfg.on = next);
        },
    );

    let live_switch = ui_switch(
        "live-switch",
        t("live"),
        s.service.settings.live,
        hair,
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
    let pos_seg = ui_segmented(
        "position-segmented",
        &[("top", t("top")), ("bottom", t("bottom"))],
        pos_idx,
        scale,
        hair,
        |st: &mut AppState, idx| {
            let edge = if idx == 0 { "top" } else { "bottom" };
            let _ = st.service.update_settings(|cfg| cfg.edge = edge.to_owned());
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
        scale,
        |st: &mut AppState| {
            st.settings_mic_menu_open = !st.settings_mic_menu_open;
            st.settings_ret_menu_open = false;
        },
    );

    let shortcut_labels: Vec<String> = s
        .service
        .shortcut_keys
        .iter()
        .map(|k| logic::format_shortcut_key(k, &t))
        .collect();

    let shortcut_ctrl = ui_shortcut_control(
        "shortcut-control",
        &shortcut_labels,
        s.recording_shortcut && s.shortcut_anchor_key == "shortcut-control",
        scale,
        |st: &mut AppState, tx: &mut Tx| {
            let next = !st.recording_shortcut;
            st.recording_shortcut = next;
            st.shortcut_anchor_key = "shortcut-control".into();
            st.captured_shortcut_keys.clear();
            st.shortcut_validation_reason.clear();
            st.settings_mic_menu_open = false;
            st.settings_ret_menu_open = false;
            tx.set_inhibit_shortcuts(next);
        },
    );

    let save_hist_switch = ui_switch(
        "save-history-switch",
        t("saveHistory"),
        s.service.settings.save_history,
        hair,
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
        scale,
        |st: &mut AppState| {
            st.settings_ret_menu_open = !st.settings_ret_menu_open;
            st.settings_mic_menu_open = false;
        },
    );

    let can_clear = !s.service.history.is_empty();
    let clear_btn = ui_button(
        "clear-history-button",
        t("clearHistory"),
        ButtonVariant::Soft,
        can_clear,
        scale,
        |st: &mut AppState| {
            st.confirm_clear_history = true;
        },
    );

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
            scale,
            hair,
            |st: &mut AppState| st.settings_mic_menu_open = false,
            move |st: &mut AppState, idx| {
                if let Some(val) = values.get(idx) {
                    let v = val.clone();
                    let _ = st.service.update_settings(|cfg| cfg.microphone = v.clone());
                }
                st.settings_mic_menu_open = false;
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
            scale,
            hair,
            |st: &mut AppState| st.settings_ret_menu_open = false,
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
            },
        ));
    }

    if s.confirm_clear_history {
        let dialog = el()
            .key("clear-confirm-backdrop")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .fill(theme::backdrop_dim())
            .center()
            .child(
                col()
                    .w(360.0)
                    .padding(22.0)
                    .gap(12.0)
                    .radius(theme::RADIUS_POPUP)
                    .fill(theme::float_tint())
                    .border(hair, theme::rim_top())
                    .shadow(10.0, 24.0, theme::shadow_main())
                    .child(
                        text(t("clearHistoryConfirmTitle"))
                            .font(theme::font_title())
                            .color(theme::text()),
                    )
                    .child(
                        text(t("clearHistoryConfirmBody"))
                            .font(theme::font_small())
                            .color(theme::text_muted()),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .justify_end()
                            .child(ui_button(
                                "cancel-clear",
                                t("cancel"),
                                ButtonVariant::Soft,
                                true,
                                scale,
                                |st: &mut AppState| st.confirm_clear_history = false,
                            ))
                            .child(ui_button(
                                "confirm-clear",
                                t("clearHistory"),
                                ButtonVariant::Danger,
                                true,
                                scale,
                                |st: &mut AppState| {
                                    let _ = st.service.clear_history();
                                    st.confirm_clear_history = false;
                                },
                            )),
                    ),
            );
        overlays.push(dialog);
    }

    if let Some((ref target_ret, expired)) = s.pending_retention {
        let body_text = if expired == 1 {
            t("retentionConfirmOne")
        } else {
            logic::arg_fmt(&t("retentionConfirmMany"), &[&expired.to_string()])
        };
        let target_clone = target_ret.clone();
        let dialog = el()
            .key("retention-confirm-backdrop")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .fill(theme::backdrop_dim())
            .center()
            .child(
                col()
                    .w(360.0)
                    .padding(22.0)
                    .gap(12.0)
                    .radius(theme::RADIUS_POPUP)
                    .fill(theme::float_tint())
                    .border(hair, theme::rim_top())
                    .shadow(10.0, 24.0, theme::shadow_main())
                    .child(
                        text(t("retentionConfirmTitle"))
                            .font(theme::font_title())
                            .color(theme::text()),
                    )
                    .child(
                        text(body_text)
                            .font(theme::font_small())
                            .color(theme::text_muted()),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .justify_end()
                            .child(ui_button(
                                "cancel-retention",
                                t("cancel"),
                                ButtonVariant::Soft,
                                true,
                                scale,
                                |st: &mut AppState| st.pending_retention = None,
                            ))
                            .child(ui_button(
                                "confirm-retention",
                                t("retentionConfirmAction"),
                                ButtonVariant::Danger,
                                true,
                                scale,
                                move |st: &mut AppState| {
                                    let _ = st.service.apply_retention(&target_clone, st.now_ms);
                                    st.pending_retention = None;
                                },
                            )),
                    ),
            );
        overlays.push(dialog);
    }

    let version_line = format!(
        "{} · {}",
        t("name"),
        logic::arg_fmt(&t("versionLabel"), &["0.1.0"])
    );

    let body = col()
        .w_full()
        .px(32.0)
        .py(28.0)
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

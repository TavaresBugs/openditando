//! High-fidelity port of `app/ui/HomePage.qml` using full-width `Heatmap`,
//! capsule `UiSearch`, curved SDF capsule rims, and exact Qt spacing.

use rune::{El, ScrollSpec, Tx, col, el, row, text};
use rune_kit::Kit;

use crate::app::AppState;
use crate::logic::{self, FlatHistoryRow};
use crate::theme;
use crate::ui::components;
use crate::ui::controls::{
    self, ButtonVariant, ui_button, ui_search, ui_select_trigger, ui_shortcut_control,
};
use crate::ui::icons::IconName;

pub fn view(s: &AppState, k: &Kit, scale: f32, hair: f32, overlays: &mut Vec<El>) -> El {
    let t = |key: &str| s.tr.t(key);
    let grp = s.tr.group_sep().to_owned();
    let dec = s.tr.decimal_sep().to_owned();
    let fmt_int = |v: f64| logic::format_number(v, None, &grp, &dec);

    let stats = logic::year_stats(&s.service.days, s.now_ms);
    let heatmap = logic::build_year_heatmap(&s.service.days, s.now_ms, &t);

    let subtitle = if stats.wpm > 0 {
        format!(
            "{} · {}",
            t("wordsLastYear"),
            logic::arg_fmt(&t("wpmInline"), &[&fmt_int(stats.wpm as f64)])
        )
    } else {
        t("wordsLastYear")
    };

    let shortcut_labels: Vec<String> = s
        .service
        .shortcut_keys
        .iter()
        .map(|key| logic::format_shortcut_key(key, &t))
        .collect();

    let shortcut_pill = ui_shortcut_control(
        "home-shortcut",
        &shortcut_labels,
        false,
        scale,
        |st: &mut AppState, tx: &mut Tx| {
            st.page = crate::app::Page::Settings;
            st.recording_shortcut = true;
            tx.set_inhibit_shortcuts(true);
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
        "home-mic-select",
        current_mic_label,
        Some(IconName::Mic),
        s.home_mic_menu_open,
        scale,
        |st: &mut AppState| {
            st.home_mic_menu_open = !st.home_mic_menu_open;
        },
    );

    if s.home_mic_menu_open {
        let mut opts = vec![(String::new(), t("systemMicrophone"))];
        for m in &s.service.microphones {
            opts.push((m.name.clone(), m.description.clone()));
        }
        let values: Vec<String> = opts.iter().map(|(v, _)| v.clone()).collect();
        overlays.push(controls::ui_select_popup(
            "home-mic-popup",
            &opts,
            &s.service.settings.microphone,
            hair,
            |st: &mut AppState| st.home_mic_menu_open = false,
            move |st: &mut AppState, idx| {
                if let Some(val) = values.get(idx) {
                    let v = val.clone();
                    let _ = st.service.update_settings(|cfg| cfg.microphone = v.clone());
                }
                st.home_mic_menu_open = false;
            },
        ));
    }

    let hero = row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(4.0)
                .child(
                    text(fmt_int(stats.words as f64))
                        .font(theme::font_hero())
                        .color(theme::text()),
                )
                .child(
                    text(subtitle)
                        .font(theme::font_body())
                        .color(theme::text_muted()),
                ),
        )
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(shortcut_pill)
                .child(mic_select),
        );

    let search = ui_search(
        "home-search",
        &s.search_query,
        t("searchPlaceholder"),
        k,
        scale,
        hair,
        |st: &mut AppState| &mut st.search_query,
    );

    let (flat_rows, _) =
        logic::flatten_history(&s.service.history, &s.search_query.text, s.now_ms, &t);

    // Panel width = 940 - sidebar(188) - rightMargin(8) - padX(32*2) = 680px.
    let heatmap_w = (940.0 - theme::SIDEBAR_WIDTH - 8.0 - 64.0).max(240.0);

    let mut content = col()
        .w_full()
        .px(32.0)
        .py(28.0)
        .child(hero)
        .child(el().h(24.0))
        .child(components::heatmap_view(&heatmap, heatmap_w))
        .child(el().h(30.0))
        .child(
            row()
                .w_full()
                .h(36.0)
                .center_y()
                .gap(12.0)
                .child(
                    text(t("dictations"))
                        .font(theme::font_subtitle())
                        .color(theme::text()),
                )
                .child(el().grow(1.0))
                .child(search),
        )
        .child(el().h(12.0));

    if flat_rows.is_empty() {
        let msg = if s.service.history.is_empty() {
            t("noHistory")
        } else {
            t("searchEmpty")
        };
        content = content.child(components::empty_state(&msg, hair));
    } else {
        let mut list_col = col().w_full().gap(10.0);
        for row_item in flat_rows {
            match row_item {
                FlatHistoryRow::Day { key, label } => {
                    list_col = list_col.child(
                        text(label)
                            .key(key)
                            .font(theme::font_small_medium())
                            .color(theme::text_faint())
                            .mt(6.0),
                    );
                }
                FlatHistoryRow::Entry {
                    index,
                    key,
                    text: full_text,
                    preview,
                    time,
                    ..
                } => {
                    let expanded = s.expanded_history_key.as_deref() == Some(key.as_str());
                    let shown = if expanded { full_text.clone() } else { preview };
                    let key_toggle = key.clone();
                    let copy_text = full_text.clone();
                    let mut entry = row()
                        .key(format!("hist-{key}"))
                        .w_full()
                        .py(6.0)
                        .gap(16.0)
                        .center_y()
                        .on_press(move |st: &mut AppState| {
                            if st.expanded_history_key.as_deref() == Some(key_toggle.as_str()) {
                                st.expanded_history_key = None;
                            } else {
                                st.expanded_history_key = Some(key_toggle.clone());
                            }
                        })
                        .child(
                            el().w(42.0).child(
                                text(time)
                                    .font(theme::font_small())
                                    .color(theme::text_faint()),
                            ),
                        )
                        .child(
                            text(shown)
                                .font(theme::font_body())
                                .color(theme::text())
                                .grow(1.0)
                                .min_w(0.0),
                        );

                    if expanded {
                        entry = entry.child(
                            row()
                                .gap(6.0)
                                .child(ui_button(
                                    format!("copy-{key}"),
                                    t("copy"),
                                    ButtonVariant::Soft,
                                    true,
                                    scale,
                                    move |_st: &mut AppState| {
                                        crate::platform::desktop::copy_to_clipboard(&copy_text);
                                    },
                                ))
                                .child(ui_button(
                                    format!("del-{key}"),
                                    t("confirmDelete"),
                                    ButtonVariant::Danger,
                                    true,
                                    scale,
                                    move |st: &mut AppState| {
                                        let _ = st.service.remove_history_entry(index);
                                    },
                                )),
                        );
                    }
                    list_col = list_col.child(entry);
                }
            }
        }
        content = content.child(list_col);
    }

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(content)
}

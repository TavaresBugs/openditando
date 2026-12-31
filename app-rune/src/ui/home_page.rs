//! High-fidelity port of `app/ui/HomePage.qml` using full-width `Heatmap`,
//! capsule `UiSearch`, curved SDF capsule rims, and exact Qt spacing.

use rune::{El, ScrollSpec, Tx, col, el, row, text};
use rune_kit::Kit;

use crate::app::AppState;
use crate::logic::{self, FlatHistoryRow};
use crate::theme;
use crate::ui::components;
use crate::ui::controls::{self, ui_search, ui_select_trigger, ui_shortcut_control};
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
        s.recording_shortcut && s.shortcut_anchor_key == "home-shortcut",
        scale,
        |st: &mut AppState, tx: &mut Tx| {
            let next = !st.recording_shortcut;
            st.recording_shortcut = next;
            st.shortcut_anchor_key = "home-shortcut".into();
            st.captured_shortcut_keys.clear();
            st.shortcut_validation_reason.clear();
            st.home_mic_menu_open = false;
            tx.set_inhibit_shortcuts(next);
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
            "home-mic-select",
            &opts,
            &s.service.settings.microphone,
            scale,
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

    // `HomePage.qml:146-210`: top band = big number left + controls right; subtitle 4px below.
    let hero = col()
        .w_full()
        .gap(4.0)
        .child(
            row()
                .w_full()
                .gap(16.0)
                .child(
                    text(fmt_int(stats.words as f64))
                        .font(theme::font_hero())
                        .color(theme::text())
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(shortcut_pill)
                        .child(mic_select),
                ),
        )
        .child(
            text(subtitle)
                .font(theme::font_body())
                .color(theme::text_muted()),
        );

    let search = ui_search(
        "home-search",
        &s.search_query,
        t("searchPlaceholder"),
        s.search_focused,
        200.0,
        310.0,
        "/",
        k,
        scale,
        hair,
        |st: &mut AppState| &mut st.search_query,
        |st: &mut AppState, focused: bool, tx: &mut Tx| {
            tx.motion(theme::spring_ui());
            st.search_focused = focused;
        },
        |st: &mut AppState| {
            st.search_query.clear();
        },
    );

    let (flat_rows, _) =
        logic::flatten_history(&s.service.history, &s.search_query.text, s.now_ms, &t);

    // Live container width fed back by `on_layout` so the heatmap adapts at any window size.
    let heatmap_w = s.heatmap_width.max(240.0);

    let heatmap_host = col()
        .key("home-heatmap-host")
        .w_full()
        .min_w(0.0)
        .on_layout(|st: &mut AppState, rect: [f32; 4]| {
            if rect[2] > 120.0 && (st.heatmap_width - rect[2]).abs() > 1.5 {
                st.heatmap_width = rect[2];
            }
        })
        .child(components::heatmap_view(&heatmap, heatmap_w, scale));

    let mut content = col()
        .w_full()
        .px(32.0)
        .py(28.0)
        .child(hero)
        .child(el().h(24.0))
        .child(heatmap_host)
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
        );

    if flat_rows.is_empty() {
        let msg = if s.service.history.is_empty() {
            t("noHistory")
        } else {
            t("searchEmpty")
        };
        content = content
            .child(el().h(12.0))
            .child(components::empty_state(&msg, hair));
    } else {
        // Exact `HomePage.qml:400-515` spacing: dayLabel pt=18 pb=6, entryRect h=44, time w=48.
        let mut list_col = col().w_full();
        for row_item in flat_rows {
            match row_item {
                FlatHistoryRow::Day { key, label } => {
                    list_col = list_col.child(
                        text(label)
                            .key(key)
                            .font(theme::font_small_medium())
                            .color(theme::text_faint())
                            .pt(18.0)
                            .pb(6.0),
                    );
                }
                FlatHistoryRow::Entry {
                    index,
                    key,
                    text: full_text,
                    preview,
                    time,
                    words,
                    seconds,
                    ..
                } => {
                    let expanded = s.expanded_history_key.as_deref() == Some(key.as_str());
                    let key_toggle = key.clone();
                    let copy_text = full_text.clone();
                    let mut top_row = row()
                        .w_full()
                        .h(44.0)
                        .center_y()
                        .on_press(move |st: &mut AppState| {
                            if st.expanded_history_key.as_deref() == Some(key_toggle.as_str()) {
                                st.expanded_history_key = None;
                            } else {
                                st.expanded_history_key = Some(key_toggle.clone());
                            }
                        })
                        .child(
                            el().w(48.0).child(
                                text(time)
                                    .font(theme::font_small())
                                    .color(theme::text_faint()),
                            ),
                        );

                    if expanded {
                        let w_lbl = logic::format_count(
                            words,
                            "wordCountOne",
                            "wordCountMany",
                            None,
                            &t,
                            &fmt_int,
                        );
                        let meta = if seconds > 0.0 {
                            let fmt_sec = |v: f64| logic::format_number(v, Some(1), &grp, &dec);
                            format!(
                                "{w_lbl} · {}",
                                logic::format_duration(seconds, &t, &fmt_sec)
                            )
                        } else {
                            w_lbl
                        };
                        top_row = top_row
                            .child(
                                text(meta)
                                    .font(theme::font_small())
                                    .color(theme::text_muted())
                                    .grow(1.0)
                                    .min_w(0.0),
                            )
                            .child(
                                row()
                                    .gap(2.0)
                                    .child(controls::ui_icon_button(
                                        format!("copy-{key}"),
                                        t("copy"),
                                        IconName::Copy,
                                        theme::HEX_TEXT_MUTED,
                                        scale,
                                        move |_st: &mut AppState| {
                                            crate::platform::desktop::copy_to_clipboard(&copy_text);
                                        },
                                    ))
                                    .child(controls::ui_icon_button(
                                        format!("del-{key}"),
                                        t("confirmDelete"),
                                        IconName::Trash,
                                        theme::HEX_TEXT_MUTED,
                                        scale,
                                        move |st: &mut AppState| {
                                            let _ = st.service.remove_history_entry(index);
                                        },
                                    )),
                            );
                    } else {
                        top_row = top_row.child(
                            text(preview)
                                .font(theme::font_body())
                                .color(theme::text())
                                .grow(1.0)
                                .min_w(0.0),
                        );
                    }

                    let mut entry = col()
                        .key(format!("hist-{key}"))
                        .w_full()
                        .radius(theme::RADIUS_ROW)
                        .fill(if expanded {
                            theme::l1()
                        } else {
                            rune::Color::TRANSPARENT
                        })
                        .hover_fill(theme::l1())
                        .child(top_row);

                    if expanded {
                        entry = entry.child(
                            el().pl(48.0).pr(32.0).pb(15.0).child(
                                text(full_text)
                                    .font(theme::font_body())
                                    .color(theme::text()),
                            ),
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

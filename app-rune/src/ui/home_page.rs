//! High-fidelity port of `app/ui/HomePage.qml` using interactive single-bitmap `Heatmap`
//! with floating glass `UiTip`, first-use `UiDownload` bar, virtualized history rows for
//! 1,000+ entries, inline confirm-in-place `"Apagar?"`, copy feedback, and clipped `UiSearch`.

use std::borrow::Cow;
use std::rc::Rc;

use rune::{Color, El, ScrollSpec, Tx, col, el, row, text};
use rune_kit::Kit;

use crate::app::AppState;
use crate::logic::{self, FlatHistoryRow};
use crate::service::pack_matches;
use crate::theme;
use crate::ui::components;
use crate::ui::controls::{
    self, ButtonVariant, ui_button_spot, ui_card, ui_confirm_icon_button, ui_copy_icon_button,
    ui_download_bar, ui_search, ui_select_trigger, ui_shortcut_control_with_feedback,
};
use crate::ui::icons::IconName;

fn build_history_row(
    row_item: &FlatHistoryRow,
    s: &AppState,
    scale: f32,
    t: &dyn Fn(&str) -> String,
    grp: &str,
    dec: &str,
) -> El {
    let fmt_int = |v: f64| logic::format_number(v, None, grp, dec);
    let copy_scale = s.copy_check_scale();
    match row_item {
        FlatHistoryRow::Day { key, label } => text(label.clone())
            .key(key.clone())
            .font(theme::font_small_medium())
            .color(theme::text_faint())
            .pt(18.0)
            .pb(6.0),
        FlatHistoryRow::Entry {
            key,
            text: full_text,
            preview,
            at,
            time,
            words,
            seconds,
            ..
        } => {
            let expanded = s.expanded_history_key.as_deref() == Some(key.as_str());
            let confirm_id = format!("hist-{key}");
            let confirming = s.confirm_delete_key.as_deref() == Some(confirm_id.as_str());
            let copied = s.copied_key.as_deref() == Some(confirm_id.as_str());

            let key_toggle = key.clone();
            let copy_text = full_text.clone();
            let copy_id = confirm_id.clone();
            let confirm_arm_id = confirm_id.clone();
            let del_at = *at;
            let del_text = full_text.clone();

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
                        text(time.clone())
                            .font(theme::font_small())
                            .color(theme::text_faint()),
                    ),
                );

            if expanded || confirming {
                let w_lbl =
                    logic::format_count(*words, "wordCountOne", "wordCountMany", None, t, &fmt_int);
                let meta = if *seconds > 0.0 {
                    let fmt_sec = |v: f64| logic::format_number(v, Some(1), grp, dec);
                    format!(
                        "{w_lbl} · {}",
                        logic::format_duration(*seconds, t, &fmt_sec)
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
                            .child(ui_copy_icon_button(
                                format!("copy-{key}"),
                                t(if copied { "copied" } else { "copy" }),
                                copied,
                                if copied { copy_scale } else { 1.0 },
                                scale,
                                move |st: &mut AppState, tx: &mut Tx| {
                                    st.mark_copied(copy_id.clone(), &copy_text, tx);
                                },
                            ))
                            .child(ui_confirm_icon_button(
                                format!("del-{key}"),
                                t("confirmDelete"),
                                confirming,
                                scale,
                                move |st: &mut AppState, tx: &mut Tx| {
                                    st.arm_confirm_delete(confirm_arm_id.clone(), tx);
                                },
                                move |st: &mut AppState, _tx: &mut Tx| {
                                    st.confirm_delete_key = None;
                                    st.confirm_delete_deadline = None;
                                    st.expanded_history_key = None;
                                    let _ = st.service.remove_history_matching(del_at, &del_text);
                                },
                            )),
                    );
            } else {
                top_row = top_row.child(
                    text(preview.clone())
                        .font(theme::font_body())
                        .color(theme::text())
                        .max_lines(1)
                        .ellipsis("…")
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
                    Color::TRANSPARENT
                })
                .hover_fill(theme::l1())
                .child(top_row);

            if expanded {
                entry = entry.child(
                    el().pl(48.0).pr(32.0).pb(15.0).child(
                        text(full_text.clone())
                            .font(theme::font_body())
                            .color(theme::text())
                            .w_full()
                            .wrap(),
                    ),
                );
            }
            entry
        }
    }
}

pub fn view(
    s: &AppState,
    win_w: f32,
    k: &Kit,
    scale: f32,
    hair: f32,
    overlays: &mut Vec<El>,
) -> El {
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

    let shortcut_pill = ui_shortcut_control_with_feedback(
        "home-shortcut",
        &shortcut_labels,
        s.recording_shortcut && s.shortcut_anchor_key == "home-shortcut",
        &s.shortcut_feedback,
        s.shortcut_feedback_error,
        s.spot_for("home-shortcut"),
        scale,
        |st: &mut AppState, pos| st.set_spot("home-shortcut", pos),
        |st: &mut AppState, tx: &mut Tx| {
            tx.instant();
            let next = !st.recording_shortcut;
            st.recording_shortcut = next;
            st.shortcut_anchor_key = "home-shortcut".into();
            st.captured_shortcut_keys.clear();
            st.shortcut_validation_reason.clear();
            st.shortcut_conflict_desc.clear();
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
        s.spot_for("home-mic-select"),
        scale,
        |st: &mut AppState, pos| st.set_spot("home-mic-select", pos),
        |st: &mut AppState, tx: &mut Tx| {
            tx.instant();
            let next = !st.home_mic_menu_open;
            st.home_mic_menu_open = next;
            st.select_scroll_y = 0.0;
            if next {
                let idx = st
                    .service
                    .microphones
                    .iter()
                    .position(|m| m.name == st.service.settings.microphone)
                    .map_or(0, |i| i + 1);
                st.select_cursor = Some(idx);
                crate::app::ensure_select_cursor_visible(st, tx, "home-mic-popup-scroll", idx);
                if !st.is_demo {
                    st.service.refresh_microphones_async();
                }
            } else {
                st.select_cursor = None;
            }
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
            s.select_cursor,
            scale,
            hair,
            |st: &mut AppState, y| st.select_scroll_y = y,
            |st: &mut AppState, i| st.select_cursor = Some(i),
            |st: &mut AppState| {
                st.home_mic_menu_open = false;
                st.select_cursor = None;
                st.select_scroll_y = 0.0;
            },
            move |st: &mut AppState, idx| {
                if let Some(val) = values.get(idx) {
                    let v = val.clone();
                    let _ = st.service.update_settings(|cfg| cfg.microphone = v.clone());
                }
                st.home_mic_menu_open = false;
                st.select_cursor = None;
                st.select_scroll_y = 0.0;
            },
        ));
    }

    let compact = AppState::is_compact_for(win_w);
    let pad_x = AppState::pad_x_for(win_w);
    let pad_y = AppState::pad_y_for(win_w);
    let content_w = AppState::content_width_for(win_w);
    let stats_text = fmt_int(stats.words as f64);
    let est_words_w = controls::inter_text_width(&stats_text, 32.0, true);
    let est_controls_w = 136.0 + 8.0 + theme::SELECT_WIDTH;
    let stack_hero = est_words_w + 16.0 + est_controls_w > content_w;

    let hero_controls = row()
        .gap(8.0)
        .flex_wrap()
        .center_y()
        .child(shortcut_pill)
        .child(mic_select);

    let hero = if stack_hero {
        col()
            .w_full()
            .gap(8.0)
            .child(
                text(stats_text)
                    .font(theme::font_hero())
                    .color(theme::text())
                    .w_full(),
            )
            .child(hero_controls)
            .child(
                text(subtitle)
                    .font(theme::font_body())
                    .color(theme::text_muted())
                    .w_full()
                    .wrap(),
            )
    } else {
        col()
            .w_full()
            .gap(4.0)
            .child(
                row()
                    .w_full()
                    .gap(16.0)
                    .child(
                        text(stats_text)
                            .font(theme::font_hero())
                            .color(theme::text())
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(hero_controls),
            )
            .child(
                text(subtitle)
                    .font(theme::font_body())
                    .color(theme::text_muted())
                    .w_full()
                    .wrap(),
            )
    };

    let search_rest =
        (if compact { 170.0_f32 } else { 200.0_f32 }).min((content_w - 92.0).max(110.0));
    let search_exp =
        (if compact { 250.0_f32 } else { 310.0_f32 }).min((content_w - 92.0).max(search_rest));

    let search = ui_search(
        "home-search",
        &s.search_query,
        t("searchPlaceholder"),
        s.search_focused,
        search_rest,
        search_exp,
        "/",
        k,
        scale,
        hair,
        |st: &mut AppState| &mut st.search_query,
        |st: &mut AppState, focused: bool, tx: &mut Tx| {
            tx.motion(theme::spring_search());
            st.search_focused = focused;
        },
        |st: &mut AppState| {
            st.search_query.clear();
        },
    );

    let heatmap_w = content_w.max(220.0);
    let heatmap_host = col()
        .key("home-heatmap-host")
        .w_full()
        .min_w(0.0)
        .on_layout(|st: &mut AppState, rect: [f32; 4]| {
            if rect[2] > 120.0 && (st.heatmap_width - rect[2]).abs() > 1.5 {
                st.heatmap_width = rect[2];
            }
        })
        .child(components::heatmap_view(
            &heatmap,
            heatmap_w,
            s.hovered_heatmap_idx,
            s.last_heatmap_idx,
            s.now_ms,
            scale,
            hair,
            &t,
            &fmt_int,
            |st: &mut AppState, idx| {
                if st.hovered_heatmap_idx != idx {
                    if let Some(i) = idx {
                        st.last_heatmap_idx = Some(i);
                    }
                    st.hovered_heatmap_idx = idx;
                }
            },
        ));

    let mut content = col()
        .w_full()
        .px(pad_x)
        .py(pad_y)
        .child(hero)
        .child(el().h(24.0))
        .child(heatmap_host)
        .child(el().h(30.0));

    // First-use suggested pack card (`HomePage.qml:226-305`)
    let suggested_info = s.service.suggested_pack_info(&t, &fmt_int);
    let first_use = s.service.installed_packs().is_empty()
        && s.service.active_model().is_none()
        && suggested_info.is_some();

    if first_use {
        if let Some(info) = suggested_info {
            let dl_active = pack_matches(&info.id, &info.file, &s.service.downloading);
            let dl_paused = !dl_active
                && (pack_matches(&info.id, &info.file, &s.service.paused)
                    || info.state == "partial"
                    || info.downloaded > 0);
            let file_dl = info.file.clone();
            let code_dl = info.code.clone();
            let file_res = info.file.clone();
            let code_res = info.code.clone();
            let file_can = info.file.clone();

            let mut card_inner = col().w_full().padding(18.0).gap(14.0);
            let mut top = row().w_full().gap(16.0).center_y().child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(3.0)
                    .child(
                        text(info.summary)
                            .font(theme::font_title())
                            .color(theme::text()),
                    )
                    .child(
                        text(t("firstUseHint"))
                            .font(theme::font_body())
                            .color(theme::text_muted())
                            .w_full()
                            .wrap(),
                    ),
            );
            if !dl_active && !dl_paused {
                top = top.child(ui_button_spot(
                    "first-use-download-btn",
                    t("downloadAndStart"),
                    Some(IconName::Download),
                    ButtonVariant::Main,
                    true,
                    s.spot_for("first-use-download-btn"),
                    scale,
                    |st: &mut AppState, pos| st.set_spot("first-use-download-btn", pos),
                    move |st: &mut AppState, _tx: &mut Tx| {
                        st.service.start_download(&file_dl, &code_dl);
                    },
                ));
            }
            card_inner = card_inner.child(top);

            if dl_active || dl_paused {
                let bytes = if dl_active {
                    s.service.download_bytes
                } else if pack_matches(&info.id, &info.file, &s.service.paused)
                    && s.service.download_bytes > 0
                {
                    s.service.download_bytes
                } else {
                    info.downloaded
                };
                let total = if dl_active && s.service.download_total > 0 {
                    s.service.download_total
                } else {
                    info.total_bytes
                };
                let rate = if dl_active {
                    s.service.download_rate
                } else {
                    0.0
                };
                let prog = if dl_active {
                    s.service.progress
                } else if total > 0 {
                    bytes as f64 / total as f64
                } else {
                    0.0
                };
                let fmt_mb = |v: f64| logic::format_number(v, Some(1), &grp, &dec);
                let status_line =
                    logic::download_status_text(bytes, total, rate, dl_paused, &t, &fmt_mb);
                card_inner = card_inner.child(ui_download_bar(
                    "first-use-progress",
                    status_line,
                    prog,
                    dl_paused,
                    s.service.downloading.is_empty(),
                    t("pause"),
                    t("resume"),
                    t("cancel"),
                    s.spot_for("first-use-progress-action"),
                    s.spot_for("first-use-progress-cancel"),
                    scale,
                    |st: &mut AppState, pos| st.set_spot("first-use-progress-action", pos),
                    |st: &mut AppState, pos| st.set_spot("first-use-progress-cancel", pos),
                    |st: &mut AppState| st.service.pause_download(),
                    move |st: &mut AppState| st.service.resume_download(&file_res, Some(&code_res)),
                    move |st: &mut AppState| st.service.cancel_download(&file_can),
                ));
            }

            content = content
                .child(ui_card(vec![card_inner], hair).key("first-use-card"))
                .child(el().h(20.0));
        }
    }

    let has_any_history = !s.service.history.is_empty();
    let (flat_rows, _) =
        logic::flatten_history(&s.service.history, &s.search_query.text, s.now_ms, &t);

    if !first_use || has_any_history {
        content = content.child(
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
    }

    if flat_rows.is_empty() {
        if !first_use || has_any_history {
            let msg = if !has_any_history {
                if !shortcut_labels.is_empty() {
                    logic::arg_fmt(&t("emptyHint"), &[&shortcut_labels.join(" + ")])
                } else {
                    t("emptyHintNoShortcut")
                }
            } else {
                t("searchEmpty")
            };
            content = content
                .child(el().h(12.0))
                .child(components::empty_state(&msg, hair));
        }
    } else if flat_rows.len() > 80 {
        // Virtualized row mounting (`El::virtual_rows`) keeps 1,000+ dictations O(visible rows).
        let rows_rc = Rc::new(flat_rows);
        let keys_rc = Rc::clone(&rows_rc);
        let grp_rc = grp.clone();
        let dec_rc = dec.clone();
        let count = rows_rc.len();
        let list_el = col().key("history-virtual-list").w_full().virtual_rows(
            count,
            44.0,
            move |_st: &AppState, i| match &keys_rc[i] {
                FlatHistoryRow::Day { key, .. } => Cow::Owned(key.clone()),
                FlatHistoryRow::Entry { key, .. } => Cow::Owned(key.clone()),
            },
            move |st: &AppState, i| {
                let t_fn = |k: &str| st.tr.t(k);
                build_history_row(&rows_rc[i], st, scale, &t_fn, &grp_rc, &dec_rc)
            },
        );
        content = content.child(list_el);
    } else {
        let mut list_col = col().w_full();
        for row_item in &flat_rows {
            list_col = list_col.child(build_history_row(row_item, s, scale, &t, &grp, &dec));
        }
        content = content.child(list_col);
    }

    col()
        .key("home-scroll")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .on_scroll_offset_state(|st: &mut AppState, pos: rune::ScrollPos, _tx: &mut Tx| {
            st.home_scroll_y = pos.offset[1];
        })
        .child(content)
}

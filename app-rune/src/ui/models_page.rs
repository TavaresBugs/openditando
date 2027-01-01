//! High-fidelity port of `app/ui/ModelsPage.qml`, `TinyAsrCard.qml`, and `ModelPlugForm.qml`:
//! - Collapsible `Idiomas do TinyASR` drawer with language switches, extra languages when
//!   another model is active, installed pack removal (`confirmInPlace`), and resumable
//!   `UiDownload` capsules for available packs
//! - `Outros Modelos` with inline confirm-in-place removal
//! - `Encontrados neste Computador` (`found_models`) one-click add
//! - `ModelPlugForm` with `Enter` submit, resumable `UiDownload` bar, and copy feedback.

use std::f32::consts::PI;

use rune::{El, Key, KeyEvent, ScrollSpec, Tx, col, el, row, text};
use rune_kit::{Kit, TextInput};

use crate::app::AppState;
use crate::logic;
use crate::theme;
use crate::ui::controls::{
    self, ButtonVariant, ui_action_field, ui_button_spot, ui_card, ui_confirm_icon_button,
    ui_download_bar, ui_download_capsule, ui_search, ui_setting, ui_switch,
};
use crate::ui::icons::{IconName, icon};

fn in_use_label(label: String, scale: f32) -> El {
    row()
        .gap(6.0)
        .center_y()
        .child(icon(IconName::Check, theme::HEX_ACCENT_INK, 14.0, scale))
        .child(
            text(label)
                .font(theme::font_body_medium())
                .color(theme::accent_ink()),
        )
}

fn plain_capsule_field<S: 'static>(
    key: &str,
    edit: &rune::TextEdit,
    placeholder: String,
    secure: bool,
    k: &Kit,
    hair: f32,
    on_edit: impl for<'a> Fn(&'a mut S) -> &'a mut rune::TextEdit + 'static,
    on_enter: impl Fn(&mut S) + 'static,
) -> El {
    let mut input_kit = k.clone();
    input_kit.c.bg_base = rune::Color::TRANSPARENT;
    let mut input_builder = TextInput::new(edit).plain().placeholder(placeholder);
    if secure {
        input_builder = input_builder.secure();
    }
    let input = input_builder
        .on_edit(on_edit)
        .on_key_preview(move |st: &mut S, ev: &KeyEvent, _tx: &mut Tx| {
            if ev.key == Key::Enter {
                on_enter(st);
                return true;
            }
            false
        })
        .build(&input_kit)
        .key(format!("{key}-input"));

    el().key(key)
        .w_full()
        .h(theme::FIELD_HEIGHT)
        .px(14.0)
        .radius(theme::FIELD_HEIGHT * 0.5)
        .fill(theme::l2())
        .border(hair, theme::rim_subtle())
        .center_y()
        .child(input)
}

fn submit_model_recipe(st: &mut AppState) {
    let target_text = st.model_target_input.text.trim();
    if target_text.is_empty()
        || st.service.adding_model
        || logic::classify_model_target(target_text) == "hf-page"
    {
        return;
    }
    let recipe = logic::build_model_recipe(
        st.model_name_input.text.trim(),
        &st.model_target_input.text,
        &st.model_field_input.text,
        &st.model_key_input.text,
    );
    let was_offline = !st.service.engine_path.is_file();
    if st.service.start_add_model_recipe(recipe).is_ok() && was_offline {
        st.model_target_input.clear();
        st.model_name_input.clear();
        st.model_field_input.clear();
        st.model_key_input.clear();
    }
}

pub fn view(s: &AppState, win_w: f32, k: &Kit, scale: f32, hair: f32) -> El {
    let t = |key: &str| s.tr.t(key);
    let grp = s.tr.group_sep().to_owned();
    let dec = s.tr.decimal_sep().to_owned();
    let fmt_int = |v: f64| logic::format_number(v, None, &grp, &dec);
    let fmt_mb = |v: f64| logic::format_number(v, Some(1), &grp, &dec);

    let active_id = s.service.settings.model.as_str();
    let tiny_active = active_id.is_empty();
    let any_pack_downloading = !s.service.downloading.is_empty();

    let lang_summary = s.service.active_languages_summary(&t, &fmt_int);

    let mut tiny_rows = vec![
        ui_setting(
            "tinyasr-row",
            "TinyASR",
            Some(&t("tinyAsrDesc")),
            if tiny_active {
                in_use_label(t("inUse"), scale)
            } else {
                ui_button_spot(
                    "use-tinyasr",
                    t("use"),
                    None,
                    ButtonVariant::Soft,
                    true,
                    s.spot_for("use-tinyasr"),
                    scale,
                    |st: &mut AppState, pos| st.set_spot("use-tinyasr", pos),
                    |st: &mut AppState, _tx: &mut Tx| {
                        let _ = st.service.update_settings(|cfg| cfg.model.clear());
                    },
                )
            },
        ),
        row()
            .key("tinyasr-languages-toggle")
            .role("button")
            .label(t("tinyAsrLanguages"))
            .focusable(true)
            .w_full()
            .min_h(theme::ROW_HEIGHT)
            .px(theme::ROW_PAD_X)
            .py(10.0)
            .gap(12.0)
            .hover_fill(theme::l1())
            .center_y()
            .on_press(|st: &mut AppState, tx: &mut Tx| {
                tx.motion(theme::spring_ui());
                st.tinyasr_languages_open = !st.tinyasr_languages_open;
            })
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        text(t("tinyAsrLanguages"))
                            .font(theme::font_body_medium())
                            .color(theme::text()),
                    )
                    .child(
                        text(lang_summary)
                            .font(theme::font_small())
                            .color(theme::text_muted()),
                    ),
            )
            .child(
                el().size(16.0, 16.0)
                    .center()
                    .rotate(if s.tinyasr_languages_open { PI } else { 0.0 })
                    .rotate_motion(theme::curve_chevron())
                    .child(icon(
                        IconName::ChevronDown,
                        theme::HEX_TEXT_MUTED,
                        16.0,
                        scale,
                    )),
            ),
    ];

    if s.tinyasr_languages_open {
        let (inst_langs, _extra_langs) = s.service.language_items(&t);
        let (inst_packs, avail_packs) = s.service.pack_catalog(&t, &fmt_int);

        if !tiny_active {
            tiny_rows.push(
                el().w_full().px(theme::ROW_PAD_X).py(10.0).child(
                    text(t("tinyAsrLiveNote"))
                        .font(theme::font_small())
                        .color(theme::text_muted())
                        .w_full()
                        .wrap(),
                ),
            );
        }

        if inst_langs.is_empty() {
            tiny_rows.push(
                el().w_full().px(theme::ROW_PAD_X).py(11.0).child(
                    text(t("noLanguagesYet"))
                        .font(theme::font_small())
                        .color(theme::text_muted())
                        .w_full()
                        .wrap(),
                ),
            );
        } else {
            for item in inst_langs {
                let code_cb = item.code.clone();
                let sw_key = format!("lang-switch-{}", item.code);
                let sw_press_key = sw_key.clone();
                let sw_pressed = s.is_switch_pressed(&sw_key);
                tiny_rows.push(
                    row()
                        .key(format!("lang-row-{}", item.code))
                        .w_full()
                        .min_h(theme::ROW_HEIGHT_COMPACT)
                        .px(theme::ROW_PAD_X)
                        .center_y()
                        .gap(12.0)
                        .child(
                            text(item.label.clone())
                                .font(theme::font_body())
                                .color(theme::text())
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(ui_switch(
                            sw_key,
                            item.label,
                            item.on,
                            sw_pressed,
                            hair,
                            move |st: &mut AppState, p, _tx| {
                                st.set_switch_pressed(&sw_press_key, p);
                            },
                            move |st: &mut AppState| {
                                let on =
                                    st.service.settings.languages.iter().any(|l| l == &code_cb);
                                let _ = st.service.set_language(&code_cb, !on);
                            },
                        )),
                );
            }
        }

        // Installed packs management rows with inline confirm-in-place delete
        for ip in inst_packs {
            let confirm_key = format!("pack-{}", ip.file);
            let confirming = s.confirm_delete_key.as_deref() == Some(confirm_key.as_str());
            let confirm_arm = confirm_key.clone();
            let file_rm = ip.file.clone();
            tiny_rows.push(
                row()
                    .key(format!("inst-pack-{}", ip.id))
                    .w_full()
                    .min_h(theme::ROW_HEIGHT_COMPACT)
                    .pl(theme::ROW_PAD_X)
                    .pr(10.0)
                    .gap(12.0)
                    .center_y()
                    .child(
                        text(ip.label)
                            .font(theme::font_small())
                            .color(theme::text_muted())
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(
                        text(ip.value)
                            .font(theme::font_small())
                            .color(theme::text_faint()),
                    )
                    .child(ui_confirm_icon_button(
                        format!("rm-pack-{}", ip.id),
                        t("confirmDelete"),
                        confirming,
                        scale,
                        move |st: &mut AppState, tx: &mut Tx| {
                            st.arm_confirm_delete(confirm_arm.clone(), tx);
                        },
                        move |st: &mut AppState, _tx: &mut Tx| {
                            st.confirm_delete_key = None;
                            st.confirm_delete_deadline = None;
                            st.service.remove_pack(&file_rm);
                        },
                    )),
            );
        }

        // Downloadable packs section with filter & resumable UiDownload capsules
        if !avail_packs.is_empty() {
            let filter_q = s.tinyasr_lang_filter.text.trim().to_lowercase();
            let cw = AppState::content_width_for(win_w);
            let filter_rest = 188.0_f32.min((cw - 120.0).max(120.0));
            let filter_exp = 240.0_f32.min((cw * 0.5).max(filter_rest));
            let filter = ui_search(
                "tinyasr-lang-filter",
                &s.tinyasr_lang_filter,
                t("filterLanguages"),
                s.tinyasr_filter_focused,
                filter_rest,
                filter_exp,
                "",
                k,
                scale,
                hair,
                |st: &mut AppState| &mut st.tinyasr_lang_filter,
                |st: &mut AppState, focused: bool, tx: &mut Tx| {
                    tx.motion(theme::spring_search());
                    st.tinyasr_filter_focused = focused;
                },
                |st: &mut AppState| st.tinyasr_lang_filter.clear(),
            );
            tiny_rows.push(
                row()
                    .w_full()
                    .h(52.0)
                    .px(theme::ROW_PAD_X)
                    .gap(12.0)
                    .center_y()
                    .child(
                        text(t(if any_pack_downloading {
                            "oneDownloadAtATime"
                        } else {
                            "download"
                        }))
                        .font(theme::font_small_medium())
                        .color(theme::text_faint())
                        .grow(1.0)
                        .min_w(0.0),
                    )
                    .child(filter),
            );
            for pack in avail_packs {
                if !filter_q.is_empty() && !pack.label.to_lowercase().contains(&filter_q) {
                    continue;
                }
                let dl_state = if pack.downloading {
                    "downloading"
                } else if pack.partial {
                    "paused"
                } else {
                    "idle"
                };
                let mut left_col = col().grow(1.0).min_w(0.0).gap(1.0).child(
                    text(pack.label.clone())
                        .font(theme::font_body())
                        .color(theme::text()),
                );
                if pack.downloading || pack.partial {
                    let status_line = logic::download_status_text(
                        pack.downloaded,
                        pack.bytes,
                        pack.rate,
                        !pack.downloading,
                        &t,
                        &fmt_mb,
                    );
                    left_col = left_col.child(
                        text(status_line)
                            .font(theme::font_small())
                            .color(theme::text_muted()),
                    );
                }

                let file_dl = pack.file.clone();
                let code_dl = pack.code.clone();
                let file_res = pack.file.clone();
                let code_res = pack.code.clone();
                let file_can = pack.file.clone();

                let mut right_row = row().gap(10.0).center_y();
                if dl_state == "idle" {
                    right_row = right_row.child(
                        text(pack.value)
                            .font(theme::font_small())
                            .color(theme::text_muted()),
                    );
                }
                let dl_key = format!("dl-{}", pack.id);
                let dl_spot_key = dl_key.clone();
                right_row = right_row.child(ui_download_capsule(
                    dl_key.clone(),
                    dl_state,
                    if pack.progress >= 0.0 {
                        pack.progress
                    } else {
                        0.0
                    },
                    t("downloadButton"),
                    t("pausedLabel"),
                    !(dl_state == "idle" && any_pack_downloading),
                    !any_pack_downloading,
                    s.spot_for(&dl_key),
                    scale,
                    move |st: &mut AppState, pos| st.set_spot(&dl_spot_key, pos),
                    move |st: &mut AppState| {
                        st.service.start_download(&file_dl, &code_dl);
                    },
                    |st: &mut AppState| st.service.pause_download(),
                    move |st: &mut AppState| {
                        st.service.resume_download(&file_res, Some(&code_res));
                    },
                    move |st: &mut AppState| {
                        st.service.cancel_download(&file_can);
                    },
                ));

                tiny_rows.push(
                    row()
                        .key(format!("avail-pack-{}", pack.id))
                        .w_full()
                        .min_h(theme::ROW_HEIGHT_COMPACT)
                        .px(theme::ROW_PAD_X)
                        .py(6.0)
                        .gap(12.0)
                        .center_y()
                        .child(left_col)
                        .child(right_row),
                );
            }
        }
    }

    let tiny_card = ui_card(tiny_rows, hair);
    let pad_x = AppState::pad_x_for(win_w);
    let pad_y = AppState::pad_y_for(win_w);

    let mut content = col()
        .w_full()
        .px(pad_x)
        .py(pad_y)
        .child(controls::section_heading(&t("nav.models")))
        .child(el().h(4.0))
        .child(
            text(t("modelsSubtitle"))
                .font(theme::font_body())
                .color(theme::text_muted())
                .w_full()
                .wrap(),
        )
        .child(el().h(16.0))
        .child(tiny_card);

    // 2. Custom models ("Outros Modelos") with inline confirm-in-place delete
    if !s.service.models.is_empty() {
        let model_rows: Vec<El> = s
            .service
            .models
            .iter()
            .map(|m| {
                let picked = m.id == active_id;
                let id_use = m.id.clone();
                let id_rm = m.id.clone();
                let confirm_key = format!("model-{}", m.id);
                let confirming = s.confirm_delete_key.as_deref() == Some(confirm_key.as_str());
                let confirm_arm = confirm_key.clone();
                let loc = t(if m.local { "here" } else { "internet" });
                let mut actions = row().gap(6.0).center_y();
                if picked {
                    actions = actions.child(in_use_label(t("inUse"), scale));
                } else {
                    let btn_key = format!("use-{}", m.id);
                    let btn_spot_key = btn_key.clone();
                    actions = actions.child(ui_button_spot(
                        btn_key.clone(),
                        t("use"),
                        None,
                        ButtonVariant::Soft,
                        true,
                        s.spot_for(&btn_key),
                        scale,
                        move |st: &mut AppState, pos| st.set_spot(&btn_spot_key, pos),
                        move |st: &mut AppState, _tx: &mut Tx| {
                            let id = id_use.clone();
                            let _ = st.service.update_settings(|cfg| cfg.model = id.clone());
                        },
                    ));
                }
                actions = actions.child(ui_confirm_icon_button(
                    format!("rm-model-{}", m.id),
                    t("confirmDelete"),
                    confirming,
                    scale,
                    move |st: &mut AppState, tx: &mut Tx| {
                        st.arm_confirm_delete(confirm_arm.clone(), tx);
                    },
                    move |st: &mut AppState, _tx: &mut Tx| {
                        st.confirm_delete_key = None;
                        st.confirm_delete_deadline = None;
                        st.service.remove_model(&id_rm);
                    },
                ));
                ui_setting(&format!("model-{}", m.id), &m.name, Some(&loc), actions)
            })
            .collect();
        content = content
            .child(el().h(26.0))
            .child(controls::section_subheading(&t("useOtherModel")))
            .child(el().h(12.0))
            .child(ui_card(model_rows, hair));
    }

    // 3. Discovered models on this computer ("Encontrados neste Computador")
    if !s.service.found_models.is_empty() {
        let found_rows: Vec<El> = s
            .service
            .found_models
            .iter()
            .enumerate()
            .map(|(idx, fm)| {
                let title = logic::format_found_model_name(&fm.name, &t);
                let detail = logic::format_found_model_detail(&fm.detail, &t);
                let recipe = fm.recipe.clone();
                ui_setting(
                    &format!("found-model-{idx}"),
                    &title,
                    if detail.is_empty() {
                        None
                    } else {
                        Some(&detail)
                    },
                    {
                        let btn_key = format!("add-found-{idx}");
                        let btn_spot_key = btn_key.clone();
                        ui_button_spot(
                            btn_key.clone(),
                            t("form.save"),
                            Some(IconName::Plus),
                            ButtonVariant::Soft,
                            !s.service.adding_model,
                            s.spot_for(&btn_key),
                            scale,
                            move |st: &mut AppState, pos| st.set_spot(&btn_spot_key, pos),
                            move |st: &mut AppState, _tx: &mut Tx| {
                                let _ = st.service.start_add_model_recipe(recipe.clone());
                            },
                        )
                    },
                )
            })
            .collect();
        content = content
            .child(el().h(26.0))
            .child(controls::section_subheading(&t("foundHere")))
            .child(el().h(12.0))
            .child(ui_card(found_rows, hair).key("found-models-section"));
    }

    // 4. "Plugar um Modelo" form + resumable download bar
    let target_text = s.model_target_input.text.trim();
    let target_kind = logic::classify_model_target(target_text);
    let hf_page = target_kind == "hf-page";
    let is_server = target_kind == "server";
    let model_dl_active =
        (s.service.adding_model && s.service.model_progress >= 0.0) || s.service.model_paused;
    let can_add = !target_text.is_empty() && !hf_page && !s.service.adding_model;

    let plug_field = ui_action_field(
        "model-target-input",
        &s.model_target_input,
        t("form.run"),
        if model_dl_active {
            String::new()
        } else {
            t("form.save")
        },
        can_add,
        s.focused_field.as_deref() == Some("model-target-input"),
        None,
        s.spot_for("model-target-input-btn"),
        k,
        scale,
        hair,
        |st: &mut AppState| &mut st.model_target_input,
        |st: &mut AppState, focused, _tx| {
            if focused {
                st.focused_field = Some("model-target-input".into());
            } else if st.focused_field.as_deref() == Some("model-target-input") {
                st.focused_field = None;
            }
        },
        |st: &mut AppState, pos| st.set_spot("model-target-input-btn", pos),
        submit_model_recipe,
        |st: &mut AppState| {
            st.model_target_input.clear();
        },
    );

    let err_key = s.service.recipe_error.as_str();
    let hint_text = if !err_key.is_empty() {
        let translated = t(&format!("error.{err_key}"));
        if translated.starts_with("error.") {
            err_key.to_owned()
        } else {
            translated
        }
    } else if hf_page {
        t("form.hfPageHint")
    } else if is_server {
        t("form.serverHint")
    } else if target_kind == "link" {
        t("form.linkHint")
    } else if target_kind == "file" {
        t("form.fileHint")
    } else {
        t("form.agentHint")
    };

    let copy_active = s.copied_key.as_deref() == Some("copy-agent-prompt");
    let copy_label = if copy_active {
        t("copied")
    } else {
        t("form.copyAgentPrompt")
    };
    let copy_icon = if copy_active {
        IconName::Check
    } else {
        IconName::Copy
    };
    let copy_btn = controls::ui_button_spot_scaled(
        "copy-agent-prompt",
        copy_label,
        Some(copy_icon),
        if copy_active {
            s.copy_check_scale()
        } else {
            1.0
        },
        if hf_page {
            ButtonVariant::Main
        } else {
            ButtonVariant::Soft
        },
        true,
        s.spot_for("copy-agent-prompt"),
        scale,
        |st: &mut AppState, pos| st.set_spot("copy-agent-prompt", pos),
        |st: &mut AppState, tx: &mut Tx| {
            let t_fn = |key: &str| st.tr.t(key);
            let prompt = logic::build_agent_model_prompt(
                &st.model_target_input.text,
                &st.service.engine_path.to_string_lossy(),
                &t_fn,
            );
            st.mark_copied("copy-agent-prompt".into(), &prompt, tx);
        },
    );

    let formats_btn = el()
        .key("formats-toggle")
        .role("button")
        .label(t(if s.formats_open {
            "form.formatsHide"
        } else {
            "form.formatsToggle"
        }))
        .focusable(true)
        .h(theme::CONTROL_HEIGHT)
        .center_y()
        .on_press(|st: &mut AppState| st.formats_open = !st.formats_open)
        .child(
            text(t(if s.formats_open {
                "form.formatsHide"
            } else {
                "form.formatsToggle"
            }))
            .font(theme::font_small())
            .color(theme::text_faint()),
        );

    content = content
        .child(el().h(26.0))
        .child(controls::section_subheading(&t("addModel")))
        .child(el().h(10.0))
        .child(plug_field);

    if is_server || s.formats_open {
        content = content.child(el().h(10.0)).child(plain_capsule_field(
            "model-name-input",
            &s.model_name_input,
            t("form.name"),
            false,
            k,
            hair,
            |st: &mut AppState| &mut st.model_name_input,
            submit_model_recipe,
        ));
    }
    if is_server {
        content = content
            .child(el().h(10.0))
            .child(plain_capsule_field(
                "model-field-input",
                &s.model_field_input,
                t("form.model"),
                false,
                k,
                hair,
                |st: &mut AppState| &mut st.model_field_input,
                submit_model_recipe,
            ))
            .child(el().h(10.0))
            .child(plain_capsule_field(
                "model-key-input",
                &s.model_key_input,
                t("form.key"),
                true,
                k,
                hair,
                |st: &mut AppState| &mut st.model_key_input,
                submit_model_recipe,
            ));
    }

    if model_dl_active {
        let status_line = logic::download_status_text(
            s.service.model_download_bytes,
            s.service.model_download_total,
            s.service.model_download_rate,
            s.service.model_paused,
            &t,
            &fmt_mb,
        );
        let prog = if s.service.model_progress >= 0.0 {
            s.service.model_progress
        } else if s.service.model_download_total > 0 {
            s.service.model_download_bytes as f64 / s.service.model_download_total as f64
        } else {
            0.0
        };
        content = content.child(el().h(10.0)).child(ui_download_bar(
            "model-download-progress",
            status_line,
            prog,
            s.service.model_paused,
            !s.service.adding_model,
            t("pause"),
            t("resume"),
            t("cancel"),
            s.spot_for("model-download-progress-action"),
            s.spot_for("model-download-progress-cancel"),
            scale,
            |st: &mut AppState, pos| st.set_spot("model-download-progress-action", pos),
            |st: &mut AppState, pos| st.set_spot("model-download-progress-cancel", pos),
            |st: &mut AppState| st.service.pause_model_download(),
            |st: &mut AppState| st.service.resume_model_download(),
            |st: &mut AppState| st.service.cancel_model_download(),
        ));
    }

    content = content
        .child(el().h(10.0))
        .child(
            text(hint_text)
                .font(theme::font_small())
                .color(if !err_key.is_empty() {
                    theme::danger_text()
                } else if hf_page {
                    theme::text()
                } else {
                    theme::text_muted()
                })
                .w_full()
                .wrap(),
        )
        .child(el().h(10.0))
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(12.0)
                .center_y()
                .child(copy_btn)
                .child(formats_btn),
        );

    if s.formats_open {
        content = content.child(el().h(10.0)).child(
            text(t("form.formatsDetail"))
                .font(theme::font_small())
                .color(theme::text_muted())
                .w_full()
                .wrap(),
        );
    }

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(content)
}

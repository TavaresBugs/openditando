//! High-fidelity port of `app/ui/ModelsPage.qml`, `TinyAsrCard.qml`, and `ModelPlugForm.qml`
//! including the collapsible `Idiomas do TinyASR` drawer and real `add_model_recipe` submission.

use std::f32::consts::PI;

use rune::{El, ScrollSpec, Tx, col, el, row, text};
use rune_kit::{Kit, TextInput};

use crate::app::AppState;
use crate::logic;
use crate::theme;
use crate::ui::controls::{
    self, ButtonVariant, ui_action_field, ui_button, ui_button_with_icon, ui_card, ui_search,
    ui_setting, ui_switch,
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
    k: &Kit,
    hair: f32,
    on_edit: impl for<'a> Fn(&'a mut S) -> &'a mut rune::TextEdit + 'static,
) -> El {
    let mut input_kit = k.clone();
    input_kit.c.bg_base = rune::Color::TRANSPARENT;
    let input = TextInput::new(edit)
        .plain()
        .placeholder(placeholder)
        .on_edit(on_edit)
        .build(&input_kit);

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

pub fn view(s: &AppState, k: &Kit, scale: f32, hair: f32) -> El {
    let t = |key: &str| s.tr.t(key);
    let active_id = s.service.settings.model.as_str();
    let tiny_active = active_id.is_empty();

    let installed_packs: Vec<_> = s.service.packs.iter().filter(|p| p.installed).collect();
    let lang_summary = if installed_packs.is_empty() {
        t("tinyAsrLanguagesNone")
    } else if installed_packs.len() == 1 {
        logic::arg_fmt(&t("tinyAsrLanguagesOne"), &["1"])
    } else {
        logic::arg_fmt(
            &t("tinyAsrLanguagesMany"),
            &[&installed_packs.len().to_string()],
        )
    };

    let mut tiny_rows = vec![
        ui_setting(
            "tinyasr-row",
            "TinyASR",
            Some(&t("tinyAsrDesc")),
            if tiny_active {
                in_use_label(t("inUse"), scale)
            } else {
                ui_button(
                    "use-tinyasr",
                    t("use"),
                    ButtonVariant::Soft,
                    true,
                    scale,
                    |st: &mut AppState| {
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
            .hover_fill(theme::l2().alpha(0.5))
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
        if !tiny_active {
            tiny_rows.push(
                el().w_full().px(theme::ROW_PAD_X).py(10.0).child(
                    text(t("tinyAsrLiveNote"))
                        .font(theme::font_small())
                        .color(theme::text_muted()),
                ),
            );
        }

        if installed_packs.is_empty() {
            tiny_rows.push(
                el().w_full().px(theme::ROW_PAD_X).py(11.0).child(
                    text(t("noLanguagesYet"))
                        .font(theme::font_small())
                        .color(theme::text_muted()),
                ),
            );
        } else {
            for pack in &installed_packs {
                for pl in &pack.languages {
                    let code = pl.code.clone();
                    let label_key = format!("lang.{code}");
                    let translated = t(&label_key);
                    let display = if translated == label_key {
                        code.to_uppercase()
                    } else {
                        translated
                    };
                    let enabled = s.service.settings.languages.iter().any(|l| l == &code);
                    let code_cb = code.clone();
                    tiny_rows.push(
                        row()
                            .key(format!("lang-row-{code}"))
                            .w_full()
                            .min_h(theme::ROW_HEIGHT_COMPACT)
                            .px(theme::ROW_PAD_X)
                            .center_y()
                            .gap(12.0)
                            .child(
                                text(display.clone())
                                    .font(theme::font_body())
                                    .color(theme::text())
                                    .grow(1.0)
                                    .min_w(0.0),
                            )
                            .child(ui_switch(
                                format!("lang-switch-{code}"),
                                display,
                                enabled,
                                hair,
                                move |st: &mut AppState| {
                                    let on =
                                        st.service.settings.languages.iter().any(|l| l == &code_cb);
                                    let _ = st.service.set_language(&code_cb, !on);
                                },
                            )),
                    );
                }
            }
        }

        let available_packs: Vec<_> = s.service.packs.iter().filter(|p| !p.installed).collect();
        if !available_packs.is_empty() {
            let filter_q = s.tinyasr_lang_filter.text.trim().to_lowercase();
            let filter = ui_search(
                "tinyasr-lang-filter",
                &s.tinyasr_lang_filter,
                t("filterLanguages"),
                s.tinyasr_filter_focused,
                188.0,
                240.0,
                "",
                k,
                scale,
                hair,
                |st: &mut AppState| &mut st.tinyasr_lang_filter,
                |st: &mut AppState, focused: bool, tx: &mut Tx| {
                    tx.motion(theme::spring_ui());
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
                        text(t("download"))
                            .font(theme::font_small_medium())
                            .color(theme::text_faint())
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(filter),
            );
            for pack in available_packs {
                let code_lbl = pack
                    .languages
                    .iter()
                    .map(|l| l.code.to_uppercase())
                    .collect::<Vec<_>>()
                    .join(", ");
                if !filter_q.is_empty() && !code_lbl.to_lowercase().contains(&filter_q) {
                    continue;
                }
                let mb = pack.bytes as f64 / (1024.0 * 1024.0);
                tiny_rows.push(
                    row()
                        .key(format!("avail-pack-{}", pack.id))
                        .w_full()
                        .min_h(theme::ROW_HEIGHT_COMPACT)
                        .px(theme::ROW_PAD_X)
                        .gap(12.0)
                        .center_y()
                        .child(
                            text(code_lbl)
                                .font(theme::font_body())
                                .color(theme::text())
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(
                            text(format!("{mb:.0} MB"))
                                .font(theme::font_small())
                                .color(theme::text_muted()),
                        )
                        .child(ui_button(
                            format!("dl-{}", pack.id),
                            t("downloadButton"),
                            ButtonVariant::Soft,
                            true,
                            scale,
                            |_st: &mut AppState| {},
                        )),
                );
            }
        }
    }

    let tiny_card = ui_card(tiny_rows, hair);

    let mut content = col()
        .w_full()
        .px(32.0)
        .py(28.0)
        .child(controls::section_heading(&t("nav.models")))
        .child(el().h(4.0))
        .child(
            text(t("modelsSubtitle"))
                .font(theme::font_body())
                .color(theme::text_muted()),
        )
        .child(el().h(16.0))
        .child(tiny_card);

    if !s.service.models.is_empty() {
        let model_rows: Vec<El> = s
            .service
            .models
            .iter()
            .map(|m| {
                let picked = m.id == active_id;
                let id_use = m.id.clone();
                let loc = t(if m.local { "here" } else { "internet" });
                ui_setting(
                    &format!("model-{}", m.id),
                    &m.name,
                    Some(&loc),
                    if picked {
                        in_use_label(t("inUse"), scale)
                    } else {
                        ui_button(
                            format!("use-{}", m.id),
                            t("use"),
                            ButtonVariant::Soft,
                            true,
                            scale,
                            move |st: &mut AppState| {
                                let id = id_use.clone();
                                let _ = st.service.update_settings(|cfg| cfg.model = id.clone());
                            },
                        )
                    },
                )
            })
            .collect();
        content = content
            .child(el().h(26.0))
            .child(controls::section_subheading(&t("useOtherModel")))
            .child(el().h(12.0))
            .child(ui_card(model_rows, hair));
    }

    let target_text = s.model_target_input.text.trim();
    let target_kind = logic::classify_model_target(target_text);
    let hf_page = target_kind == "hf-page";
    let is_server = target_kind == "server";
    let can_add = !target_text.is_empty() && !hf_page;

    let plug_field = ui_action_field(
        "model-target-input",
        &s.model_target_input,
        t("form.run"),
        t("form.save"),
        can_add,
        k,
        scale,
        hair,
        |st: &mut AppState| {
            st.copied_agent_prompt = false;
            &mut st.model_target_input
        },
        |st: &mut AppState| {
            let recipe = logic::build_model_recipe(
                st.model_name_input.text.trim(),
                &st.model_target_input.text,
                &st.model_field_input.text,
                &st.model_key_input.text,
            );
            if st.service.add_model_recipe(recipe).is_ok() {
                st.model_target_input.clear();
                st.model_name_input.clear();
                st.model_field_input.clear();
                st.model_key_input.clear();
            }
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

    let copy_label = if s.copied_agent_prompt {
        t("copied")
    } else {
        t("form.copyAgentPrompt")
    };

    let copy_btn = ui_button_with_icon(
        "copy-agent-prompt",
        copy_label,
        Some(IconName::Copy),
        if hf_page {
            ButtonVariant::Main
        } else {
            ButtonVariant::Soft
        },
        true,
        scale,
        |st: &mut AppState| {
            let t_fn = |key: &str| st.tr.t(key);
            let prompt = logic::build_agent_model_prompt(
                &st.model_target_input.text,
                &st.service.engine_path.to_string_lossy(),
                &t_fn,
            );
            crate::platform::desktop::copy_to_clipboard(&prompt);
            st.copied_agent_prompt = true;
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
            k,
            hair,
            |st: &mut AppState| &mut st.model_name_input,
        ));
    }
    if is_server {
        content = content
            .child(el().h(10.0))
            .child(plain_capsule_field(
                "model-field-input",
                &s.model_field_input,
                t("form.model"),
                k,
                hair,
                |st: &mut AppState| &mut st.model_field_input,
            ))
            .child(el().h(10.0))
            .child(plain_capsule_field(
                "model-key-input",
                &s.model_key_input,
                t("form.key"),
                k,
                hair,
                |st: &mut AppState| &mut st.model_key_input,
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
                }),
        )
        .child(el().h(10.0))
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(copy_btn)
                .child(formats_btn),
        );

    if s.formats_open {
        content = content.child(el().h(10.0)).child(
            text(t("form.formatsDetail"))
                .font(theme::font_small())
                .color(theme::text_muted()),
        );
    }

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(content)
}

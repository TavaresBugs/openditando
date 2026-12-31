//! High-fidelity port of `app/ui/ModelsPage.qml`, `TinyAsrCard.qml`, and `ModelPlugForm.qml`.

use rune::{El, ScrollSpec, col, el, row, text};
use rune_kit::Kit;

use crate::app::AppState;
use crate::logic;
use crate::theme;
use crate::ui::controls::{
    self, ButtonVariant, ui_action_field, ui_button, ui_button_with_icon, ui_card, ui_setting,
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

pub fn view(s: &AppState, k: &Kit, scale: f32, hair: f32) -> El {
    let t = |key: &str| s.tr.t(key);
    let active_id = s.service.settings.model.as_str();
    let tiny_active = active_id.is_empty();

    let lang_summary = if s.service.packs.is_empty() {
        t("tinyAsrLanguagesNone")
    } else {
        let count = s.service.packs.iter().filter(|p| p.installed).count();
        if count == 0 {
            t("tinyAsrLanguagesNone")
        } else {
            logic::arg_fmt(&t("tinyAsrLanguagesOne"), &[&count.to_string()])
        }
    };

    let tiny_card = ui_card(
        vec![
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
            ui_setting(
                "tinyasr-languages-toggle",
                &t("tinyAsrLanguages"),
                Some(&lang_summary),
                icon(IconName::ChevronDown, theme::HEX_TEXT_MUTED, 14.0, scale),
            ),
        ],
        hair,
    );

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
        |st: &mut AppState| &mut st.model_target_input,
        |_st: &mut AppState| {},
    );

    let hint_text = if hf_page {
        t("form.hfPageHint")
    } else if target_kind == "server" {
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
        .child(plug_field)
        .child(el().h(10.0))
        .child(text(hint_text).font(theme::font_small()).color(if hf_page {
            theme::text()
        } else {
            theme::text_muted()
        }))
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

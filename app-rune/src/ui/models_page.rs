//! Port of `app/ui/ModelsPage.qml` (`TinyAsrCard`, other models, local discovery, agent prompt).

use rune::{El, ScrollSpec, col, el, row, text};
use rune_kit::{Button, Kit, TextInput};

use crate::app::AppState;
use crate::logic;
use crate::theme;
use crate::ui::components;

pub fn view(s: &AppState, k: &Kit, hair: f32) -> El {
    let t = |key: &str| s.tr.t(key);
    let active_id = s.service.settings.model.as_str();
    let tiny_active = active_id.is_empty();

    let tiny_card = components::card(
        vec![components::setting_row(
            "tinyasr-row",
            "TinyASR",
            Some(&t("here")),
            if tiny_active {
                components::badge(&t("inUse"), true, hair)
            } else {
                Button::new(t("use"))
                    .on_press(|st: &mut AppState| {
                        let _ = st.service.update_settings(|cfg| cfg.model.clear());
                    })
                    .build(k)
            },
        )],
        hair,
    );

    let mut content = col()
        .w_full()
        .px(32.0)
        .py(28.0)
        .gap(18.0)
        .child(components::heading(&t("nav.models")))
        .child(
            text(t("modelsSubtitle"))
                .font(theme::font_body())
                .color(theme::text_muted()),
        )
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
                components::setting_row(
                    &format!("model-{}", m.id),
                    &m.name,
                    Some(&loc),
                    if picked {
                        components::badge(&t("inUse"), true, hair)
                    } else {
                        Button::new(t("use"))
                            .on_press(move |st: &mut AppState| {
                                let id = id_use.clone();
                                let _ = st.service.update_settings(|cfg| cfg.model = id.clone());
                            })
                            .build(k)
                    },
                )
            })
            .collect();
        content = content.child(components::section_card(
            &t("useOtherModel"),
            model_rows,
            hair,
        ));
    }

    let target_input = TextInput::new(&s.model_target_input)
        .placeholder(t("form.run"))
        .on_edit(|st: &mut AppState| &mut st.model_target_input)
        .build(k);

    let copy_label = if s.copied_agent_prompt {
        t("copied")
    } else {
        t("form.copyAgentPrompt")
    };

    let plug_card = components::card(
        vec![
            col()
                .w_full()
                .padding(16.0)
                .gap(12.0)
                .child(
                    text(t("form.agentHint"))
                        .font(theme::font_desc())
                        .color(theme::text_muted()),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(el().grow(1.0).min_w(0.0).child(target_input))
                        .child(
                            Button::new(copy_label)
                                .on_press(|st: &mut AppState| {
                                    let t_fn = |key: &str| st.tr.t(key);
                                    let prompt = logic::build_agent_model_prompt(
                                        &st.model_target_input.text,
                                        &st.service.engine_path.to_string_lossy(),
                                        &t_fn,
                                    );
                                    crate::platform::desktop::copy_to_clipboard(&prompt);
                                    st.copied_agent_prompt = true;
                                })
                                .build(k),
                        ),
                ),
        ],
        hair,
    );

    content = content.child(
        col()
            .w_full()
            .gap(8.0)
            .child(components::section_title(&t("addModel")))
            .child(plug_card),
    );

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(content)
}

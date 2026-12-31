//! High-fidelity port of `app/ui/WordsPage.qml`:
//! - Long 46px capsule `UiField` with embedded brown-gradient `Adicionar` button inside
//! - Flat `UiCard` rows (50px compact) with quiet `trash` icon button on the right.

use rune::{El, ScrollSpec, TextEdit, col, el, row, text};
use rune_kit::{Kit, TextInput};

use crate::app::AppState;
use crate::theme;
use crate::ui::components;
use crate::ui::controls::{
    self, ButtonVariant, ui_action_field, ui_button, ui_card, ui_icon_button,
};
use crate::ui::icons::IconName;

pub fn view(s: &AppState, k: &Kit, scale: f32, hair: f32) -> El {
    let t = |key: &str| s.tr.t(key);
    let can_save = !s.word_input.text.trim().is_empty();
    let is_editing = s.editing_word_index.is_some();

    let action_field = ui_action_field(
        "word-input",
        &s.word_input,
        t("form.word"),
        if is_editing {
            t("form.change")
        } else {
            t("form.save")
        },
        can_save,
        k,
        scale,
        hair,
        |st: &mut AppState| &mut st.word_input,
        |st: &mut AppState| {
            let word = st.word_input.text.clone();
            let heard = st.heard_input.text.clone();
            if st.service.add_word(&word, &heard).is_ok() {
                st.word_input.clear();
                st.heard_input.clear();
                st.editing_word_index = None;
            }
        },
    );

    let mut content = col()
        .w_full()
        .px(32.0)
        .py(28.0)
        .child(controls::section_heading(&t("words")))
        .child(el().h(4.0))
        .child(
            text(t("wordsHint"))
                .font(theme::font_body())
                .color(theme::text_muted()),
        )
        .child(el().h(14.0))
        .child(action_field);

    if is_editing {
        let mut input_kit = k.clone();
        input_kit.c.bg_base = rune::Color::TRANSPARENT;
        let heard_input = TextInput::new(&s.heard_input)
            .plain()
            .placeholder(t("form.heard"))
            .on_edit(|st: &mut AppState| &mut st.heard_input)
            .build(&input_kit);

        content = content.child(el().h(10.0)).child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            el().grow(1.0)
                                .min_w(0.0)
                                .h(theme::CONTROL_HEIGHT)
                                .px(14.0)
                                .radius(theme::RADIUS_CAPSULE)
                                .fill(theme::l2())
                                .border(hair, theme::rim_subtle())
                                .center_y()
                                .child(heard_input),
                        )
                        .child(ui_button(
                            "cancel-edit-word",
                            t("cancel"),
                            ButtonVariant::Soft,
                            true,
                            scale,
                            |st: &mut AppState| {
                                st.editing_word_index = None;
                                st.word_input.clear();
                                st.heard_input.clear();
                            },
                        )),
                )
                .child(
                    text(t("form.wordHint"))
                        .font(theme::font_small())
                        .color(theme::text_faint()),
                ),
        );
    }

    content = content.child(el().h(16.0));

    if s.service.words.is_empty() {
        content = content.child(components::empty_state(&t("wordsEmpty"), hair));
    } else {
        let rows: Vec<El> = s
            .service
            .words
            .iter()
            .enumerate()
            .map(|(idx, entry)| {
                let heard_line = if entry.heard.is_empty() {
                    None
                } else {
                    Some(entry.heard.join(", "))
                };
                let word_clone = entry.word.clone();
                let heard_csv = entry.heard.join(", ");

                let mut text_col = col().grow(1.0).min_w(0.0).gap(1.0).child(
                    text(&entry.word)
                        .font(theme::font_body_medium())
                        .color(theme::text()),
                );
                if let Some(hl) = heard_line {
                    text_col = text_col.child(
                        text(hl)
                            .font(theme::font_small())
                            .color(theme::text_muted()),
                    );
                }

                row()
                    .key(format!("word-{idx}"))
                    .w_full()
                    .min_h(50.0)
                    .pl(theme::ROW_PAD_X)
                    .pr(8.0)
                    .py(8.0)
                    .center_y()
                    .gap(12.0)
                    .on_press(move |st: &mut AppState| {
                        st.editing_word_index = Some(idx);
                        st.word_input = TextEdit::new(word_clone.clone());
                        st.heard_input = TextEdit::new(heard_csv.clone());
                    })
                    .child(text_col)
                    .child(ui_icon_button(
                        format!("del-word-{idx}"),
                        t("confirmDelete"),
                        IconName::Trash,
                        theme::HEX_TEXT_MUTED,
                        scale,
                        move |st: &mut AppState| {
                            if st.editing_word_index == Some(idx) {
                                st.editing_word_index = None;
                                st.word_input.clear();
                                st.heard_input.clear();
                            }
                            let _ = st.service.remove_word(idx);
                        },
                    ))
            })
            .collect();
        content = content.child(ui_card(rows, hair));
    }

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(content)
}

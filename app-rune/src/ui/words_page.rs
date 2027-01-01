//! High-fidelity port of `app/ui/WordsPage.qml`:
//! - Long 46px capsule `UiField` with embedded brown-gradient `Adicionar` button + `Enter`/`Esc`
//! - Inline validation message
//! - Flat `UiCard` rows (50px compact) with hover `edit` icon and inline confirm-in-place `"Apagar?"`.

use rune::{Color, El, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, row, text};
use rune_kit::{Kit, TextInput};

use crate::app::AppState;
use crate::theme;
use crate::ui::components;
use crate::ui::controls::{
    self, ButtonVariant, ui_action_field, ui_button_spot, ui_card, ui_confirm_icon_button,
    ui_icon_button,
};
use crate::ui::icons::IconName;

fn submit_word(st: &mut AppState) {
    let word = st.word_input.text.trim().to_owned();
    if word.is_empty() {
        st.word_error = st.tr.t("form.word");
        return;
    }
    let heard = st.heard_input.text.clone();
    let before = st.editing_word_before.clone();
    if st
        .service
        .add_word_replacing(&word, &heard, before.as_deref())
        .is_ok()
    {
        st.word_input.clear();
        st.heard_input.clear();
        st.editing_word_index = None;
        st.editing_word_before = None;
        st.word_error.clear();
    }
}

fn reset_form(st: &mut AppState) {
    st.editing_word_index = None;
    st.editing_word_before = None;
    st.word_input.clear();
    st.heard_input.clear();
    st.word_error.clear();
}

pub fn view(s: &AppState, win_w: f32, k: &Kit, scale: f32, hair: f32) -> El {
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
        s.focused_field.as_deref() == Some("word-input"),
        Some(60),
        s.spot_for("word-input-btn"),
        k,
        scale,
        hair,
        |st: &mut AppState| {
            st.word_error.clear();
            &mut st.word_input
        },
        |st: &mut AppState, focused, _tx| {
            if focused {
                st.focused_field = Some("word-input".into());
            } else if st.focused_field.as_deref() == Some("word-input") {
                st.focused_field = None;
            }
        },
        |st: &mut AppState, pos| st.set_spot("word-input-btn", pos),
        submit_word,
        reset_form,
    );

    let pad_x = AppState::pad_x_for(win_w);
    let pad_y = AppState::pad_y_for(win_w);

    let mut content = col()
        .w_full()
        .px(pad_x)
        .py(pad_y)
        .child(controls::section_heading(&t("words")))
        .child(el().h(4.0))
        .child(
            text(t("wordsHint"))
                .font(theme::font_body())
                .color(theme::text_muted())
                .w_full()
                .wrap(),
        )
        .child(el().h(14.0))
        .child(action_field);

    if !s.word_error.is_empty() {
        content = content.child(el().h(6.0)).child(
            text(&s.word_error)
                .font(theme::font_small())
                .color(theme::danger_text())
                .w_full()
                .wrap(),
        );
    }

    if is_editing {
        let mut input_kit = k.clone();
        input_kit.c.bg_base = Color::TRANSPARENT;
        let heard_input = TextInput::new(&s.heard_input)
            .plain()
            .placeholder(t("form.heard"))
            .on_edit(|st: &mut AppState| &mut st.heard_input)
            .on_key_preview(|st: &mut AppState, ev: &KeyEvent, _tx: &mut Tx| {
                if ev.key == Key::Enter {
                    submit_word(st);
                    return true;
                }
                if ev.key == Key::Escape {
                    reset_form(st);
                    return true;
                }
                false
            })
            .build(&input_kit)
            .key("heard-input")
            .max_len(200);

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
                        .child(ui_button_spot(
                            "cancel-edit-word",
                            t("cancel"),
                            None,
                            ButtonVariant::Soft,
                            true,
                            s.spot_for("cancel-edit-word"),
                            scale,
                            |st: &mut AppState, pos| st.set_spot("cancel-edit-word", pos),
                            |st: &mut AppState, _tx: &mut Tx| reset_form(st),
                        )),
                )
                .child(
                    text(t("form.wordHint"))
                        .font(theme::font_small())
                        .color(theme::text_faint())
                        .w_full()
                        .wrap(),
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
                let word_edit = entry.word.clone();
                let heard_csv = entry.heard.join(", ");
                let heard_edit = heard_csv.clone();
                let confirm_key = format!("word-{idx}");
                let confirming = s.confirm_delete_key.as_deref() == Some(confirm_key.as_str());
                let confirm_arm = confirm_key.clone();

                let mut text_col = col().grow(1.0).min_w(0.0).gap(1.0).child(
                    text(&entry.word)
                        .font(theme::font_body_medium())
                        .color(theme::text())
                        .max_lines(1)
                        .ellipsis("…"),
                );
                if let Some(hl) = heard_line {
                    text_col = text_col.child(
                        text(hl)
                            .font(theme::font_small())
                            .color(theme::text_muted())
                            .max_lines(1)
                            .ellipsis("…"),
                    );
                }

                let is_hovered = s.hovered_word_idx == Some(idx);
                row()
                    .key(format!("word-{idx}"))
                    .w_full()
                    .min_h(50.0)
                    .pl(theme::ROW_PAD_X)
                    .pr(8.0)
                    .py(8.0)
                    .hover_fill(theme::l1())
                    .center_y()
                    .gap(12.0)
                    .on_hover_change(move |st: &mut AppState, inside: bool, _tx: &mut Tx| {
                        if inside {
                            st.hovered_word_idx = Some(idx);
                        } else if st.hovered_word_idx == Some(idx) {
                            st.hovered_word_idx = None;
                        }
                    })
                    .on_press(move |st: &mut AppState| {
                        st.editing_word_index = Some(idx);
                        st.editing_word_before = Some(word_clone.clone());
                        st.word_input = TextEdit::new(word_clone.clone());
                        st.heard_input = TextEdit::new(heard_csv.clone());
                        st.word_error.clear();
                    })
                    .child(text_col)
                    .child(
                        row()
                            .gap(2.0)
                            .center_y()
                            .child(
                                el().key(format!("edit-word-slot-{idx}"))
                                    .size(theme::ICON_BUTTON_SIZE, theme::ICON_BUTTON_SIZE)
                                    .opacity(if is_hovered { 1.0 } else { 0.0 })
                                    .child(ui_icon_button(
                                        format!("edit-word-{idx}"),
                                        t("form.change"),
                                        IconName::Edit,
                                        theme::HEX_TEXT_MUTED,
                                        scale,
                                        move |st: &mut AppState| {
                                            st.editing_word_index = Some(idx);
                                            st.editing_word_before = Some(word_edit.clone());
                                            st.word_input = TextEdit::new(word_edit.clone());
                                            st.heard_input = TextEdit::new(heard_edit.clone());
                                            st.word_error.clear();
                                        },
                                    )),
                            )
                            .child(ui_confirm_icon_button(
                                format!("del-word-{idx}"),
                                t("confirmDelete"),
                                confirming,
                                scale,
                                move |st: &mut AppState, tx: &mut Tx| {
                                    st.arm_confirm_delete(confirm_arm.clone(), tx);
                                },
                                move |st: &mut AppState, _tx: &mut Tx| {
                                    st.confirm_delete_key = None;
                                    st.confirm_delete_deadline = None;
                                    if st.editing_word_index == Some(idx) {
                                        reset_form(st);
                                    }
                                    let _ = st.service.remove_word(idx);
                                },
                            )),
                    )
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

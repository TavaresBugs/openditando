//! Port of `app/ui/WordsPage.qml` (add/edit dictionary words with optional "heard" aliases).

use rune::{El, ScrollSpec, TextEdit, col, row, text};
use rune_kit::{Button, Kit, TextInput};

use crate::app::AppState;
use crate::theme;
use crate::ui::components;

pub fn view(s: &AppState, k: &Kit, hair: f32) -> El {
    let t = |key: &str| s.tr.t(key);
    let can_save = !s.word_input.text.trim().is_empty();
    let is_editing = s.editing_word_index.is_some();

    let word_field = TextInput::new(&s.word_input)
        .placeholder(t("form.word"))
        .on_edit(|st: &mut AppState| &mut st.word_input)
        .build(k);

    let save_btn = Button::new(if is_editing {
        t("form.change")
    } else {
        t("form.save")
    })
    .disabled(!can_save)
    .on_press(|st: &mut AppState| {
        let word = st.word_input.text.clone();
        let heard = st.heard_input.text.clone();
        if st.service.add_word(&word, &heard).is_ok() {
            st.word_input.clear();
            st.heard_input.clear();
            st.editing_word_index = None;
        }
    })
    .build(k);

    let mut content = col()
        .w_full()
        .px(32.0)
        .py(28.0)
        .gap(16.0)
        .child(components::heading(&t("words")))
        .child(
            text(t("wordsHint"))
                .font(theme::font_body())
                .color(theme::text_muted()),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(rune::el().grow(1.0).min_w(0.0).child(word_field))
                .child(save_btn),
        );

    if is_editing {
        let heard_field = TextInput::new(&s.heard_input)
            .placeholder(t("form.heard"))
            .on_edit(|st: &mut AppState| &mut st.heard_input)
            .build(k);
        content = content.child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(rune::el().grow(1.0).min_w(0.0).child(heard_field))
                        .child(
                            Button::new(t("cancel"))
                                .on_press(|st: &mut AppState| {
                                    st.editing_word_index = None;
                                    st.word_input.clear();
                                    st.heard_input.clear();
                                })
                                .build(k),
                        ),
                )
                .child(
                    text(t("form.wordHint"))
                        .font(theme::font_desc())
                        .color(theme::text_faint()),
                ),
        );
    }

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
                components::setting_row(
                    &format!("word-{idx}"),
                    &entry.word,
                    heard_line.as_deref(),
                    row()
                        .gap(6.0)
                        .child(
                            Button::new(t("edit"))
                                .on_press(move |st: &mut AppState| {
                                    st.editing_word_index = Some(idx);
                                    st.word_input = TextEdit::new(word_clone.clone());
                                    st.heard_input = TextEdit::new(heard_csv.clone());
                                })
                                .build(k),
                        )
                        .child(
                            Button::new(t("confirmDelete"))
                                .on_press(move |st: &mut AppState| {
                                    let _ = st.service.remove_word(idx);
                                })
                                .build(k),
                        ),
                )
            })
            .collect();
        content = content.child(components::card(rows, hair));
    }

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(content)
}

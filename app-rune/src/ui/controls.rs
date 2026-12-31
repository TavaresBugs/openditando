//! High-fidelity ports of OpenDitando's Qt/QML controls:
//! - `SectionTitle.qml`
//! - `UiCard.qml`
//! - `UiSetting.qml` (exact 58px height matching Qt measurements)
//! - `UiSwitch.qml` (44x26 track, 20x20 thumb with shadow)
//! - `UiSegmented.qml` (capsule well + raised active pill with curved SDF rim)
//! - `UiButton.qml` (soft / main / danger / icon capsule with shadow & curved rim)
//! - `UiSelect.qml` (capsule trigger with leading icon, chevronDown, curved rim & floating menu)
//! - `UiField.qml` (long 46px capsule field with embedded `main` action button)
//! - `UiSearch.qml` (200x36 capsule search with leading `search` icon and trailing `/` chip)
//! - `KeyCaps.qml` (20px / 26px chips with radius 7 / 9)
//! - `ShortcutControl.qml` (soft UiButton + KeyCaps + 14px edit pencil icon)

use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::PI;

use rune::{Align, Color, El, Pixels, Side, SvgRasterOptions, TextEdit, Tx, col, el, row, text};
use rune_kit::{Kit, TextInput};

use crate::theme;
use crate::ui::icons::{IconName, icon};

thread_local! {
    static RIM_CACHE: RefCell<HashMap<(u32, u32, u32, u32, u32, bool), Pixels>> = RefCell::new(HashMap::new());
}

/// Exact curved 1px inner rim approximating `app/ui/shaders/capsule_fill.frag`.
/// When `main_grad` is true, also bakes the `#78422f -> #673727` vertical button gradient
/// from `UiButton.qml` into the same single cached bitmap so there are zero extra layers.
pub fn capsule_rim_with_grad(
    width: f32,
    height: f32,
    radius: f32,
    top_alpha: f32,
    border_alpha: f32,
    main_grad: bool,
    scale: f32,
) -> El {
    let w = width.max(2.0).round() as u32;
    let h = height.max(2.0).round() as u32;
    let r_x10 = (radius.min(height * 0.5) * 10.0).round() as u32;
    let ta_x100 = (top_alpha * 100.0).round() as u32;
    let ba_x100 = (border_alpha * 100.0).round() as u32;
    let key = (w, h, r_x10, ta_x100, ba_x100, main_grad);

    let px = RIM_CACHE.with(|cache| {
        if let Some(found) = cache.borrow().get(&key) {
            return found.clone();
        }
        let sc = scale.max(1.0);
        let rw = (w as f32 * sc).round() as u32;
        let rh = (h as f32 * sc).round() as u32;
        let r = radius.min(height * 0.5);
        let bg_fill = if main_grad {
            format!(
                "<linearGradient id='mg' x1='0' y1='0' x2='0' y2='1'>\
                   <stop offset='0%' stop-color='#78422f'/>\
                   <stop offset='100%' stop-color='#673727'/>\
                 </linearGradient>"
            )
        } else {
            String::new()
        };
        let bg_rect = if main_grad {
            format!(
                "<rect x='0' y='0' width='{w}' height='{h}' rx='{r:.2}' fill='url(#mg)'/>"
            )
        } else {
            String::new()
        };
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {w} {h}' width='{rw}' height='{rh}' fill='none'>\
             <defs>\
               {bg_fill}\
               <linearGradient id='toprim' x1='0' y1='0' x2='0' y2='1'>\
                 <stop offset='0%' stop-color='#ffffff' stop-opacity='{top_alpha:.3}'/>\
                 <stop offset='20%' stop-color='#ffffff' stop-opacity='{mid:.3}'/>\
                 <stop offset='40%' stop-color='#ffffff' stop-opacity='0'/>\
               </linearGradient>\
             </defs>\
             {bg_rect}\
             <rect x='0.5' y='0.5' width='{iw:.2}' height='{ih:.2}' rx='{ir:.2}' stroke='#ffffff' stroke-opacity='{border_alpha:.3}' stroke-width='1'/>\
             <rect x='0.5' y='0.5' width='{iw:.2}' height='{ih:.2}' rx='{ir:.2}' stroke='url(#toprim)' stroke-width='1'/>\
             </svg>",
            mid = top_alpha * 0.35,
            iw = (w as f32 - 1.0).max(1.0),
            ih = (h as f32 - 1.0).max(1.0),
            ir = (r - 0.5).max(0.5),
        );
        let out = Pixels::new();
        if let Ok((ow, oh, rgba)) =
            rune::svg_rgba_with_options(svg.as_bytes(), &SvgRasterOptions::new(rw.max(rh)))
        {
            out.replace(ow, oh, rgba);
        }
        cache.borrow_mut().insert(key, out.clone());
        out
    });

    el().absolute(0.0, 0.0)
        .size(width, height)
        .pixels(&px)
        .a11y_hidden()
}

pub fn capsule_rim(
    width: f32,
    height: f32,
    radius: f32,
    top_alpha: f32,
    border_alpha: f32,
    scale: f32,
) -> El {
    capsule_rim_with_grad(width, height, radius, top_alpha, border_alpha, false, scale)
}

/// `SectionTitle.qml` — `heading: true` (21px DemiBold), or group label (12px Medium faint).
pub fn section_heading(title: &str) -> El {
    text(title).font(theme::font_heading()).color(theme::text())
}

pub fn section_subheading(title: &str) -> El {
    text(title).font(theme::font_title()).color(theme::text())
}

pub fn section_label(title: &str) -> El {
    text(title)
        .font(theme::font_small_medium())
        .color(theme::text_faint())
        .mb(8.0)
}

/// `UiCard.qml` — flat dark surface, radius 16, `l1`, NO outer border.
/// Dividers are overlaid at `y = 0` inside rows `1..` (matching `UiRow.qml`) so rows keep
/// exact height (`58px` in Settings, `50px` in Words) with zero cumulative vertical drift.
pub fn ui_card(rows: Vec<El>, hair: f32) -> El {
    let mut c = col()
        .w_full()
        .radius(theme::RADIUS_CARD)
        .fill(theme::l1())
        .clip_rounded(theme::RADIUS_CARD);
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            c = c.child(
                el().w_full().child(r).child(
                    el().absolute(0.0, 0.0)
                        .w_full()
                        .h(hair)
                        .fill(theme::line())
                        .a11y_hidden(),
                ),
            );
        } else {
            c = c.child(r);
        }
    }
    c
}

pub fn ui_section_card(title: &str, rows: Vec<El>, hair: f32) -> El {
    col()
        .w_full()
        .child(section_label(title))
        .child(ui_card(rows, hair))
}

/// `UiSetting.qml` — measured 58px row height in Qt (`105 -> 163 -> 221 -> 279`).
pub fn ui_setting(key: &str, title: &str, hint: Option<&str>, control: El) -> El {
    let mut left = col().gap(1.0).grow(1.0).min_w(0.0).child(
        text(title)
            .font(theme::font_body_medium())
            .color(theme::text()),
    );
    if let Some(h) = hint {
        if !h.is_empty() {
            left = left.child(text(h).font(theme::font_small()).color(theme::text_muted()));
        }
    }
    row()
        .key(key)
        .w_full()
        .min_h(58.0)
        .px(theme::ROW_PAD_X)
        .py(10.0)
        .center_y()
        .gap(theme::ROW_PAD_X)
        .child(left)
        .child(control)
}

/// `UiSwitch.qml` — exact 44x26 track, terracotta when checked, 20x20 white thumb with shadow.
pub fn ui_switch<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    checked: bool,
    hair: f32,
    on_toggle: impl Fn(&mut S) + 'static,
) -> El {
    let thumb_x = if checked { 21.0 } else { 3.0 };
    el().key(key.into())
        .role("switch")
        .label(label)
        .checked(checked)
        .focusable(true)
        .size(44.0, 26.0)
        .radius(13.0)
        .fill(if checked {
            theme::accent()
        } else {
            theme::l3()
        })
        .border(hair, theme::shadow_soft())
        .on_press(on_toggle)
        .child(
            el().size(20.0, 20.0)
                .radius(10.0)
                .fill(theme::shadow_thumb())
                .absolute(thumb_x, 4.0)
                .a11y_hidden(),
        )
        .child(
            el().size(20.0, 20.0)
                .radius(10.0)
                .fill(Color::WHITE)
                .absolute(thumb_x, 3.0)
                .a11y_hidden(),
        )
}

/// `UiSegmented.qml` + `UiHighlight.qml` — capsule well (`black 28%`) with a single keyed
/// sliding active pill (`reflow_motion` spring matching "a gota") & curved SDF rim.
pub fn ui_segmented<S: 'static>(
    key: impl Into<String>,
    options: &[(&str, String)],
    active_index: usize,
    scale: f32,
    hair: f32,
    on_pick: impl Fn(&mut S, usize) + Clone + 'static,
) -> El {
    let key_str = key.into();
    let pad = 3.0f32;
    let seg_w = 90.0f32;
    let total_w = options.len() as f32 * seg_w + pad * 2.0;
    let h = theme::CONTROL_HEIGHT;
    let seg_h = h - pad * 2.0;
    let drop_x = pad + active_index.min(options.len().saturating_sub(1)) as f32 * seg_w;

    let drop = el()
        .key(format!("{key_str}-drop"))
        .absolute(drop_x, pad)
        .size(seg_w, seg_h)
        .radius(theme::RADIUS_SEGMENT)
        .fill(theme::segment_active_bg())
        .reflow_motion(theme::spring_segment())
        .child(capsule_rim(
            seg_w,
            seg_h,
            theme::RADIUS_SEGMENT,
            0.25,
            0.06,
            scale,
        ))
        .a11y_hidden();

    let mut seg_row = row().size(total_w, h).padding(pad).center_y();
    for (i, (id, label)) in options.iter().enumerate() {
        let active = i == active_index;
        let pick_cb = on_pick.clone();
        let pill = el()
            .key(format!("segment-{id}"))
            .role("radio")
            .label(label.clone())
            .checked(active)
            .focusable(true)
            .size(seg_w, seg_h)
            .radius(theme::RADIUS_SEGMENT)
            .center()
            .on_press(move |st: &mut S, tx: &mut Tx| {
                tx.motion(theme::spring_segment());
                pick_cb(st, i);
            })
            .child(
                text(label.clone())
                    .font(theme::font_body_medium())
                    .color(if active {
                        theme::text()
                    } else {
                        theme::text_muted()
                    })
                    .text_color_motion(theme::curve_color())
                    .a11y_hidden(),
            );
        seg_row = seg_row.child(pill);
    }

    el().key(key_str)
        .role("radiogroup")
        .size(total_w, h)
        .radius(theme::RADIUS_CAPSULE)
        .fill(theme::well_bg())
        .border(hair, theme::well_border())
        .child(drop)
        .child(seg_row)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    Soft,
    Main,
    Danger,
}

/// Proportional width estimate tuned to the embedded Inter Medium/SemiBold metrics
/// so `capsule_rim` and `UiButton` match Qt's `implicitWidth + 30` within ~1px.
fn inter_text_width(s: &str, size: f32, semibold: bool) -> f32 {
    let weight_scale = if semibold { 1.03 } else { 1.0 };
    let em: f32 = s
        .chars()
        .map(|c| match c {
            ' ' => 0.27,
            'i' | 'í' | 'ì' | 'î' | 'l' | 'j' | '!' | '.' | ',' | ':' | ';' | '|' | '\'' => 0.25,
            'I' | 'Í' | 'f' | 'r' | 't' | '-' | '(' | ')' | '[' | ']' => 0.36,
            'k' | 's' | 'v' | 'x' | 'y' | 'z' | 'c' | 'ç' | 'a' | 'á' | 'à' | 'ã' | 'â' | 'e'
            | 'é' | 'ê' => 0.54,
            'b' | 'd' | 'g' | 'h' | 'n' | 'o' | 'ó' | 'õ' | 'ô' | 'p' | 'q' | 'u' | 'ú' | 'L'
            | 'J' | 'F' | 'E' | 'P' | 'S' | 'T' => 0.59,
            'm' | 'w' => 0.85,
            'M' | 'W' => 0.90,
            'A'..='Z' | 'À'..='Ü' => 0.69,
            '0'..='9' => 0.59,
            _ => 0.57,
        })
        .sum();
    em * size * weight_scale
}

/// `UiButton.qml` — exact capsule (34px height, radius 17), shadow y=2, optional icon & curved rim.
pub fn ui_button_with_icon<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    leading: Option<IconName>,
    variant: ButtonVariant,
    enabled: bool,
    scale: f32,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let label_str = label.into();
    let (bg, fg, fg_hex, top_a, border_a, font) = match variant {
        ButtonVariant::Soft => (
            theme::l2(),
            theme::text(),
            theme::HEX_TEXT,
            0.14,
            0.06,
            theme::font_body_medium(),
        ),
        ButtonVariant::Main => (
            theme::main_top(),
            theme::main_text(),
            theme::HEX_MAIN_TEXT,
            0.22,
            0.07,
            theme::font_body_semibold(),
        ),
        ButtonVariant::Danger => (
            theme::danger_bg(),
            theme::danger_text(),
            theme::HEX_DANGER_TEXT,
            0.0,
            0.35,
            theme::font_body_medium(),
        ),
    };

    // Match Qt's proportional Inter width so `capsule_rim` follows the exact capsule corners.
    let est_text_w = inter_text_width(&label_str, 13.0, variant == ButtonVariant::Main);
    let icon_w = if leading.is_some() { 16.0 + 7.0 } else { 0.0 };
    let btn_w = (est_text_w + icon_w + 30.0).ceil();

    let mut content = row().gap(7.0).center_y();
    if let Some(ico) = leading {
        content = content.child(icon(ico, fg_hex, 16.0, scale));
    }
    content = content.child(text(label_str.clone()).font(font).color(fg).a11y_hidden());

    let mut btn = el()
        .key(key.into())
        .role("button")
        .label(label_str)
        .focusable(enabled)
        .size(btn_w, theme::CONTROL_HEIGHT)
        .radius(theme::RADIUS_CAPSULE)
        .fill(if variant == ButtonVariant::Main {
            Color::TRANSPARENT
        } else {
            bg
        })
        .shadow(
            1.0,
            2.0,
            if variant == ButtonVariant::Main {
                theme::shadow_main()
            } else {
                theme::shadow_soft()
            },
        )
        .center();

    if variant == ButtonVariant::Main {
        btn = btn
            .child(capsule_rim_with_grad(
                btn_w,
                theme::CONTROL_HEIGHT,
                theme::RADIUS_CAPSULE,
                top_a,
                border_a,
                true,
                scale,
            ))
            .hover_fill(theme::main_hover_top());
    } else if top_a > 0.0 {
        btn = btn
            .child(capsule_rim(
                btn_w,
                theme::CONTROL_HEIGHT,
                theme::RADIUS_CAPSULE,
                top_a,
                border_a,
                scale,
            ))
            .hover_fill(theme::l3());
    } else {
        btn = btn
            .border(1.0 / scale.max(1.0), theme::danger_border())
            .hover_fill(Color::srgb(0xe25446).alpha(0.24));
    }
    btn = btn.child(content);
    if enabled {
        btn = btn
            .press_scale(0.955)
            .press_motion(theme::curve_press_down(), theme::spring_press_up())
            .on_press(on_press);
    } else {
        btn = btn.opacity(0.45);
    }
    btn
}

pub fn ui_button<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    variant: ButtonVariant,
    enabled: bool,
    scale: f32,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    ui_button_with_icon(key, label, None, variant, enabled, scale, on_press)
}

/// `UiButton.qml` (`variant: "icon"`) — quiet 32x32 transparent icon button.
pub fn ui_icon_button<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    ico: IconName,
    color_hex: u32,
    scale: f32,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    el().key(key.into())
        .role("button")
        .label(label)
        .focusable(true)
        .size(theme::ICON_BUTTON_SIZE, theme::ICON_BUTTON_SIZE)
        .radius(theme::ICON_BUTTON_SIZE * 0.5)
        .hover_fill(theme::l2())
        .press_scale(0.93)
        .press_motion(theme::curve_press_down(), theme::spring_press_up())
        .center()
        .on_press(on_press)
        .child(icon(ico, color_hex, 16.0, scale))
}

/// `UiSelect.qml` trigger — exact 210x34 capsule, leading icon, `chevronDown`, curved SDF rim.
pub fn ui_select_trigger<S: 'static>(
    key: impl Into<String>,
    display_text: impl Into<String>,
    leading: Option<IconName>,
    open: bool,
    scale: f32,
    on_toggle: impl Fn(&mut S) + 'static,
) -> El {
    let text_str = display_text.into();
    let mut inner = row()
        .w_full()
        .h_full()
        .pl(if leading.is_some() { 13.0 } else { 14.0 })
        .pr(11.0)
        .gap(8.0)
        .center_y();

    if let Some(ico) = leading {
        inner = inner.child(icon(ico, theme::HEX_TEXT, 16.0, scale));
    }
    inner = inner
        .child(
            text(text_str.clone())
                .font(theme::font_body_medium())
                .color(theme::text())
                .grow(1.0)
                .min_w(0.0)
                .a11y_hidden(),
        )
        .child(
            el().size(14.0, 14.0)
                .center()
                .rotate(if open { PI } else { 0.0 })
                .rotate_motion(theme::spring_ui())
                .child(icon(
                    IconName::ChevronDown,
                    theme::HEX_TEXT_MUTED,
                    14.0,
                    scale,
                )),
        );

    el().key(key.into())
        .role("combobox")
        .label(text_str)
        .focusable(true)
        .size(theme::SELECT_WIDTH, theme::CONTROL_HEIGHT)
        .radius(theme::RADIUS_CAPSULE)
        .fill(if open { theme::l3() } else { theme::l2() })
        .hover_fill(theme::l3())
        .shadow(1.0, 2.0, theme::shadow_soft())
        .press_scale(0.955)
        .press_motion(theme::curve_press_down(), theme::spring_press_up())
        .on_press(on_toggle)
        .child(inner)
        .child(capsule_rim(
            theme::SELECT_WIDTH,
            theme::CONTROL_HEIGHT,
            theme::RADIUS_CAPSULE,
            0.14,
            0.06,
            scale,
        ))
}

/// Anchored floating glass popup menu matching `UiSelect.qml` (`width = max(selectWidth, 232)`,
/// right-aligned 8px below/above trigger, `check` mark on the picked item, hover highlight).
pub fn ui_select_popup<S: 'static>(
    key: impl Into<String>,
    trigger_key: &str,
    options: &[(String, String)],
    current_value: &str,
    scale: f32,
    hair: f32,
    on_close: impl Fn(&mut S) + 'static,
    on_pick: impl Fn(&mut S, usize) + Clone + 'static,
) -> El {
    let pop_w = theme::SELECT_WIDTH.max(232.0);
    let mut list = col().w(pop_w).padding(5.0).gap(0.0);
    for (i, (val, lbl)) in options.iter().enumerate() {
        let active = val == current_value;
        let pick_cb = on_pick.clone();
        let mut item = row()
            .key(format!("opt-{i}"))
            .w_full()
            .h(theme::CONTROL_HEIGHT)
            .px(12.0)
            .gap(12.0)
            .radius(theme::RADIUS_SELECT_ITEM)
            .hover_fill(theme::select_hover_bg())
            .center_y()
            .on_press(move |st: &mut S| pick_cb(st, i))
            .child(
                text(lbl.clone())
                    .font(theme::font_body())
                    .color(theme::text())
                    .grow(1.0)
                    .min_w(0.0),
            );
        if active {
            item = item.fill(theme::select_hover_bg()).child(icon(
                IconName::Check,
                theme::HEX_TEXT,
                14.0,
                scale,
            ));
        }
        list = list.child(item);
    }

    let popup_card = col()
        .key(key.into())
        .w(pop_w)
        .radius(theme::RADIUS_POPUP)
        .fill(theme::float_tint().alpha(0.98))
        .border(hair, theme::rim_top())
        .shadow(8.0, 18.0, theme::shadow_main())
        .anchored(trigger_key, Side::Bottom, Align::End, 8.0)
        .anchored_margin(18.0)
        .anchored_fit(trigger_key, Side::Bottom, Align::End, 8.0)
        .child(list);

    el().absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(on_close)
        .child(popup_card)
}

/// `UiSearch.qml` — expanding capsule search (`200 -> 310` on focus/text), halo ring,
/// rotating magnifying glass (`-8°`), `/` hint chip that becomes a clickable `×` clear button.
#[allow(clippy::too_many_arguments)]
pub fn ui_search<S: 'static>(
    key: impl Into<String>,
    edit: &TextEdit,
    placeholder: String,
    focused: bool,
    rest_width: f32,
    expanded_width: f32,
    shortcut_hint: &'static str,
    k: &Kit,
    scale: f32,
    hair: f32,
    on_edit: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
    on_focus: impl Fn(&mut S, bool, &mut Tx) + 'static,
    on_clear: impl Fn(&mut S) + 'static,
) -> El {
    let has_text = !edit.text.is_empty();
    let expanded = focused || has_text;
    let w = if expanded { expanded_width } else { rest_width };
    let key_str = key.into();

    let mut input_kit = k.clone();
    input_kit.c.bg_base = Color::TRANSPARENT;
    let input = TextInput::new(edit)
        .plain()
        .placeholder(placeholder)
        .on_edit(on_edit)
        .build(&input_kit);

    let show_chip = has_text || !shortcut_hint.is_empty();
    let trail = if show_chip {
        let mut chip = el()
            .size(24.0, 24.0)
            .radius(12.0)
            .fill(theme::chip_bg())
            .center();
        if has_text {
            chip = chip
                .role("button")
                .label("Limpar busca")
                .focusable(true)
                .hover_fill(theme::chip_bg_hover())
                .on_press(on_clear)
                .child(icon(IconName::Close, theme::HEX_TEXT_MUTED, 11.0, scale));
        } else {
            chip = chip.child(
                text(shortcut_hint)
                    .font(theme::font_caption())
                    .color(theme::text_faint())
                    .a11y_hidden(),
            );
        }
        Some(chip)
    } else {
        None
    };

    let mut bar = row()
        .key(key_str)
        .size(w, theme::FIELD_HEIGHT)
        .pl(13.0)
        .pr(if show_chip { 6.0 } else { 13.0 })
        .gap(8.0)
        .radius(theme::FIELD_HEIGHT * 0.5)
        .fill(if focused {
            theme::field_bg_hover()
        } else {
            theme::l2()
        })
        .hover_fill(theme::l3())
        .border(
            hair,
            if focused {
                theme::field_border_focus()
            } else {
                theme::rim_subtle()
            },
        )
        .reflow_motion(theme::spring_ui())
        .on_focus_within_change(on_focus)
        .center_y()
        .child(
            el().size(15.0, 15.0)
                .center()
                .rotate(if focused { -0.1396 } else { 0.0 })
                .scale(if focused { 1.08 } else { 1.0 })
                .rotate_motion(theme::spring_ui())
                .scale_motion(theme::spring_ui())
                .child(icon(
                    IconName::Search,
                    if focused {
                        theme::HEX_TEXT
                    } else {
                        theme::HEX_TEXT_MUTED
                    },
                    15.0,
                    scale,
                )),
        )
        .child(el().grow(1.0).min_w(0.0).child(input));

    if let Some(t) = trail {
        bar = bar.child(t);
    }

    // Keep the outer wrapper identical whether focused or not so `reflow_motion` never remounts
    // `bar` (which broke smooth 200->310 width interpolation on focus).
    el().size(w, theme::FIELD_HEIGHT)
        .reflow_motion(theme::spring_ui())
        .child(
            el().absolute(-4.0, -4.0)
                .size(w + 8.0, theme::FIELD_HEIGHT + 8.0)
                .radius((theme::FIELD_HEIGHT + 8.0) * 0.5)
                .fill(theme::focus_halo())
                .opacity(if focused { 1.0 } else { 0.0 })
                .reflow_motion(theme::spring_ui())
                .a11y_hidden(),
        )
        .child(bar)
}

/// `UiField.qml` (action variant) — exact 46px long capsule with embedded `main` button inside.
pub fn ui_action_field<S: 'static>(
    key: impl Into<String>,
    edit: &TextEdit,
    placeholder: String,
    action_label: String,
    action_enabled: bool,
    k: &Kit,
    scale: f32,
    hair: f32,
    on_edit: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
    on_action: impl Fn(&mut S) + 'static,
) -> El {
    let mut input_kit = k.clone();
    input_kit.c.bg_base = Color::TRANSPARENT;
    let input = TextInput::new(edit)
        .plain()
        .placeholder(placeholder)
        .on_edit(on_edit)
        .build(&input_kit);

    let action_btn = ui_button(
        format!("{}-btn", key.into()),
        action_label,
        ButtonVariant::Main,
        action_enabled,
        scale,
        on_action,
    );

    row()
        .w_full()
        .h(theme::FIELD_ACTION_HEIGHT)
        .pl(17.0)
        .pr(6.0)
        .gap(8.0)
        .radius(theme::RADIUS_FIELD)
        .fill(theme::l2())
        .border(hair, theme::rim_subtle())
        .center_y()
        .child(el().grow(1.0).min_w(0.0).child(input))
        .child(action_btn)
}

/// `KeyCaps.qml` — exact 20px / 26px chips with radius 7 / 9.
pub fn ui_keycaps(keys: &[String], large: bool) -> El {
    let h = if large { 26.0 } else { 20.0 };
    let px = if large { 11.0 } else { 7.0 };
    let r = if large {
        theme::RADIUS_CHIP_LARGE
    } else {
        theme::RADIUS_CHIP
    };
    let bg = if large {
        theme::key_cap_bg_large()
    } else {
        theme::key_cap_bg()
    };
    let gap = if large { 5.0 } else { 4.0 };

    let mut caps = row().gap(gap).center_y();
    for k in keys {
        caps = caps.child(
            el().h(h).px(px).radius(r).fill(bg).center().child(
                text(k.clone())
                    .font(theme::font_small_medium())
                    .color(theme::text()),
            ),
        );
    }
    caps
}

/// `ShortcutControl.qml` — soft `UiButton` containing `KeyCaps` + 14px `edit` pencil SVG icon.
pub fn ui_shortcut_control<S: 'static>(
    key: impl Into<String>,
    labels: &[String],
    recording: bool,
    scale: f32,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let mut inner = row().gap(8.0).center_y();
    let est_w = if recording {
        inner = inner.child(
            text("Pressione as teclas…")
                .font(theme::font_small_medium())
                .color(theme::text()),
        );
        164.0
    } else {
        inner = inner.child(ui_keycaps(labels, false));
        let caps_w: f32 = labels
            .iter()
            .map(|l| inter_text_width(l, 12.0, false) + 14.0)
            .sum::<f32>()
            + (labels.len().saturating_sub(1) as f32 * 4.0);
        (caps_w + 8.0 + 14.0 + 24.0).max(96.0).ceil()
    };
    inner = inner.child(icon(
        IconName::Edit,
        if recording {
            theme::HEX_TEXT
        } else {
            theme::HEX_TEXT_MUTED
        },
        14.0,
        scale,
    ));

    el().key(key.into())
        .role("button")
        .label("Editar atalho")
        .focusable(true)
        .size(est_w, theme::CONTROL_HEIGHT)
        .radius(theme::RADIUS_CAPSULE)
        .fill(if recording { theme::l3() } else { theme::l2() })
        .hover_fill(theme::l3())
        .shadow(1.0, 2.0, theme::shadow_soft())
        .press_scale(0.955)
        .press_motion(theme::curve_press_down(), theme::spring_press_up())
        .center()
        .on_press(on_press)
        .child(inner)
        .child(capsule_rim(
            est_w,
            theme::CONTROL_HEIGHT,
            theme::RADIUS_CAPSULE,
            0.14,
            0.06,
            scale,
        ))
}

/// Variant of `ui_button` whose press handler receives `&mut Tx` (e.g. shortcut inhibit control).
pub fn ui_button_tx<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    variant: ButtonVariant,
    enabled: bool,
    scale: f32,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let label_str = label.into();
    let (bg, fg, top_a, border_a, font) = match variant {
        ButtonVariant::Soft => (
            theme::l2(),
            theme::text(),
            0.14,
            0.06,
            theme::font_body_medium(),
        ),
        ButtonVariant::Main => (
            theme::main_top(),
            theme::main_text(),
            0.22,
            0.07,
            theme::font_body_semibold(),
        ),
        ButtonVariant::Danger => (
            theme::danger_bg(),
            theme::danger_text(),
            0.0,
            0.35,
            theme::font_body_medium(),
        ),
    };
    let est_text_w = inter_text_width(&label_str, 13.0, variant == ButtonVariant::Main);
    let btn_w = (est_text_w + 30.0).ceil();

    let mut btn = el()
        .key(key.into())
        .role("button")
        .label(label_str.clone())
        .focusable(enabled)
        .size(btn_w, theme::CONTROL_HEIGHT)
        .radius(theme::RADIUS_CAPSULE)
        .fill(if variant == ButtonVariant::Main {
            Color::TRANSPARENT
        } else {
            bg
        })
        .shadow(
            1.0,
            2.0,
            if variant == ButtonVariant::Main {
                theme::shadow_main()
            } else {
                theme::shadow_soft()
            },
        )
        .center();

    if variant == ButtonVariant::Main {
        btn = btn
            .child(capsule_rim_with_grad(
                btn_w,
                theme::CONTROL_HEIGHT,
                theme::RADIUS_CAPSULE,
                top_a,
                border_a,
                true,
                scale,
            ))
            .hover_fill(theme::main_hover_top());
    } else if top_a > 0.0 {
        btn = btn
            .child(capsule_rim(
                btn_w,
                theme::CONTROL_HEIGHT,
                theme::RADIUS_CAPSULE,
                top_a,
                border_a,
                scale,
            ))
            .hover_fill(theme::l3());
    } else {
        btn = btn
            .border(1.0 / scale.max(1.0), theme::danger_border())
            .hover_fill(Color::srgb(0xe25446).alpha(0.24));
    }
    btn = btn.child(text(label_str).font(font).color(fg).a11y_hidden());
    if enabled {
        btn = btn
            .press_scale(0.955)
            .press_motion(theme::curve_press_down(), theme::spring_press_up())
            .on_press(on_press);
    } else {
        btn = btn.opacity(0.45);
    }
    btn
}

/// Anchored floating glass shortcut recorder popover matching `ShortcutControl.qml`.
#[allow(clippy::too_many_arguments)]
pub fn ui_shortcut_popover<S: 'static>(
    trigger_key: &str,
    prompt_title: String,
    waiting_label: String,
    status_message: Option<String>,
    status_is_error: bool,
    captured_labels: &[String],
    can_save: bool,
    cancel_label: String,
    save_label: String,
    scale: f32,
    hair: f32,
    on_backdrop: impl Fn(&mut S, &mut Tx) + 'static,
    on_cancel: impl Fn(&mut S, &mut Tx) + 'static,
    on_save: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let pop_w = 280.0;
    let well_border = if status_is_error && !captured_labels.is_empty() {
        theme::danger_border()
    } else {
        Color::TRANSPARENT
    };
    let well_content = if captured_labels.is_empty() {
        text(waiting_label)
            .font(theme::font_body())
            .color(theme::text_faint())
    } else {
        ui_keycaps(captured_labels, true)
    };

    let mut content = col()
        .w(pop_w)
        .padding(14.0)
        .gap(10.0)
        .child(
            row().w_full().center().child(
                text(prompt_title)
                    .font(theme::font_body_semibold())
                    .color(theme::text()),
            ),
        )
        .child(
            el().w_full()
                .h(46.0)
                .radius(theme::RADIUS_ROW)
                .fill(theme::shadow_soft())
                .border(hair, well_border)
                .center()
                .child(well_content),
        );

    if let Some(msg) = status_message {
        content = content.child(
            row()
                .w_full()
                .center()
                .child(
                    text(msg)
                        .font(theme::font_small())
                        .color(if status_is_error {
                            theme::danger_text()
                        } else {
                            theme::text_muted()
                        }),
                ),
        );
    }

    content = content.child(
        row()
            .w_full()
            .gap(8.0)
            .center()
            .child(ui_button_tx(
                "shortcut-cancel",
                cancel_label,
                ButtonVariant::Soft,
                true,
                scale,
                on_cancel,
            ))
            .child(ui_button_tx(
                "shortcut-save",
                save_label,
                ButtonVariant::Main,
                can_save,
                scale,
                on_save,
            )),
    );

    let popover = col()
        .key("shortcut-popover")
        .w(pop_w)
        .radius(theme::RADIUS_POPUP)
        .fill(theme::float_tint().alpha(0.98))
        .border(hair, theme::rim_top())
        .shadow(10.0, 22.0, theme::shadow_main())
        .anchored(trigger_key, Side::Bottom, Align::End, 8.0)
        .anchored_margin(18.0)
        .child(content);

    el().absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(on_backdrop)
        .child(popover)
}

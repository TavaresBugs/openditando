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

use rune::{Color, El, Pixels, SvgRasterOptions, TextEdit, Tx, col, el, row, text};
use rune_kit::{Kit, TextInput};

use crate::theme;
use crate::ui::icons::{IconName, icon};

thread_local! {
    static RIM_CACHE: RefCell<HashMap<(u32, u32, u32, u32, u32), Pixels>> = RefCell::new(HashMap::new());
}

/// Exact curved 1px inner rim approximating `app/ui/shaders/capsule_fill.frag`.
/// Uses a linear vertical fade over the top 36% of the capsule height plus a subtle hairline
/// all around — following the rounded corner arc seamlessly with zero backdrop copy.
pub fn capsule_rim(
    width: f32,
    height: f32,
    radius: f32,
    top_alpha: f32,
    border_alpha: f32,
    scale: f32,
) -> El {
    let w = width.max(2.0).round() as u32;
    let h = height.max(2.0).round() as u32;
    let r_x10 = (radius.min(height * 0.5) * 10.0).round() as u32;
    let ta_x100 = (top_alpha * 100.0).round() as u32;
    let ba_x100 = (border_alpha * 100.0).round() as u32;
    let key = (w, h, r_x10, ta_x100, ba_x100);

    let px = RIM_CACHE.with(|cache| {
        if let Some(found) = cache.borrow().get(&key) {
            return found.clone();
        }
        let sc = scale.max(1.0);
        let rw = (w as f32 * sc).round() as u32;
        let rh = (h as f32 * sc).round() as u32;
        let r = radius.min(height * 0.5);
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {w} {h}' width='{rw}' height='{rh}' fill='none'>\
             <defs>\
               <linearGradient id='toprim' x1='0' y1='0' x2='0' y2='1'>\
                 <stop offset='0%' stop-color='#ffffff' stop-opacity='{top_alpha:.3}'/>\
                 <stop offset='20%' stop-color='#ffffff' stop-opacity='{mid:.3}'/>\
                 <stop offset='40%' stop-color='#ffffff' stop-opacity='0'/>\
               </linearGradient>\
             </defs>\
             <rect x='0.5' y='0.5' width='{iw:.2}' height='{ih:.2}' rx='{ir:.2}' stroke='#ffffff' stroke-opacity='{border_alpha:.3}' stroke-width='1'/>\
             <rect x='0.5' y='0.5' width='{iw:.2}' height='{ih:.2}' rx='{ir:.2}' stroke='url(#toprim)' stroke-width='1'/>\
             </svg>",
            mid = top_alpha * 0.35,
            iw = (w as f32 - 1.0).max(1.0),
            ih = (h as f32 - 1.0).max(1.0),
            ir = (r - 0.5).max(0.5),
        );
        let out = Pixels::new();
        if let Ok((ow, oh, rgba)) = rune::svg_rgba_with_options(svg.as_bytes(), &SvgRasterOptions::new(rw.max(rh))) {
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

/// `UiSegmented.qml` — capsule well (`black 28%`) with raised active pill & curved SDF rim.
pub fn ui_segmented<S: 'static>(
    key: impl Into<String>,
    options: &[(&str, String)],
    active_index: usize,
    scale: f32,
    hair: f32,
    on_pick: impl Fn(&mut S, usize) + Clone + 'static,
) -> El {
    let pad = 3.0f32;
    let seg_w = 90.0f32;
    let total_w = options.len() as f32 * seg_w + pad * 2.0;
    let h = theme::CONTROL_HEIGHT;
    let seg_h = h - pad * 2.0;

    let mut seg_row = row().size(total_w, h).padding(pad).center_y();
    for (i, (id, label)) in options.iter().enumerate() {
        let active = i == active_index;
        let pick_cb = on_pick.clone();
        let mut pill = el()
            .key(format!("segment-{id}"))
            .role("radio")
            .label(label.clone())
            .checked(active)
            .focusable(true)
            .size(seg_w, seg_h)
            .radius(theme::RADIUS_SEGMENT)
            .center()
            .on_press(move |st: &mut S| pick_cb(st, i))
            .child(
                text(label.clone())
                    .font(theme::font_body_medium())
                    .color(if active {
                        theme::text()
                    } else {
                        theme::text_muted()
                    })
                    .a11y_hidden(),
            );
        if active {
            pill = pill.fill(theme::segment_active_bg()).child(capsule_rim(
                seg_w,
                seg_h,
                theme::RADIUS_SEGMENT,
                0.25,
                0.06,
                scale,
            ));
        }
        seg_row = seg_row.child(pill);
    }

    el().key(key.into())
        .role("radiogroup")
        .size(total_w, h)
        .radius(theme::RADIUS_CAPSULE)
        .fill(theme::well_bg())
        .border(hair, theme::well_border())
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
        .fill(bg)
        .shadow(
            1.0,
            2.0,
            if variant == ButtonVariant::Main {
                theme::shadow_main()
            } else {
                theme::shadow_soft()
            },
        )
        .center()
        .child(content);

    if top_a > 0.0 {
        btn = btn.child(capsule_rim(
            btn_w,
            theme::CONTROL_HEIGHT,
            theme::RADIUS_CAPSULE,
            top_a,
            border_a,
            scale,
        ));
    } else {
        btn = btn.border(1.0 / scale.max(1.0), theme::danger_border());
    }
    if enabled {
        btn = btn.on_press(on_press);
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
        .child(icon(
            IconName::ChevronDown,
            theme::HEX_TEXT_MUTED,
            14.0,
            scale,
        ));

    el().key(key.into())
        .role("combobox")
        .label(text_str)
        .focusable(true)
        .size(theme::SELECT_WIDTH, theme::CONTROL_HEIGHT)
        .radius(theme::RADIUS_CAPSULE)
        .fill(if open { theme::l3() } else { theme::l2() })
        .shadow(1.0, 2.0, theme::shadow_soft())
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

/// Floating glass popup menu for `ui_select_trigger`.
pub fn ui_select_popup<S: 'static>(
    key: impl Into<String>,
    options: &[(String, String)],
    current_value: &str,
    hair: f32,
    on_close: impl Fn(&mut S) + 'static,
    on_pick: impl Fn(&mut S, usize) + Clone + 'static,
) -> El {
    let mut list = col().w(theme::SELECT_WIDTH).padding(6.0).gap(2.0);
    for (i, (val, lbl)) in options.iter().enumerate() {
        let active = val == current_value;
        let pick_cb = on_pick.clone();
        let mut item = row()
            .key(format!("opt-{i}"))
            .w_full()
            .h(32.0)
            .px(10.0)
            .radius(13.0)
            .center_y()
            .on_press(move |st: &mut S| pick_cb(st, i))
            .child(
                text(lbl.clone())
                    .font(theme::font_body_medium())
                    .color(if active {
                        theme::text()
                    } else {
                        theme::text_muted()
                    }),
            );
        if active {
            item = item.fill(theme::l2());
        }
        list = list.child(item);
    }

    el().key(key.into())
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(on_close)
        .child(
            col()
                .w(theme::SELECT_WIDTH)
                .radius(theme::RADIUS_POPUP)
                .fill(theme::float_tint().alpha(0.92))
                .border(hair, theme::rim_top())
                .shadow(8.0, 18.0, theme::shadow_main())
                .child(list)
                .absolute(0.0, 0.0),
        )
}

/// `UiSearch.qml` — exact 200x36 capsule with leading `search` icon (15px) and trailing `/` chip.
pub fn ui_search<S: 'static>(
    key: impl Into<String>,
    edit: &TextEdit,
    placeholder: String,
    k: &Kit,
    scale: f32,
    hair: f32,
    on_edit: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
) -> El {
    let mut input_kit = k.clone();
    input_kit.c.bg_base = Color::TRANSPARENT;
    let input = TextInput::new(edit)
        .plain()
        .placeholder(placeholder)
        .on_edit(on_edit)
        .build(&input_kit);

    row()
        .key(key.into())
        .size(200.0, theme::FIELD_HEIGHT)
        .pl(13.0)
        .pr(6.0)
        .gap(8.0)
        .radius(theme::FIELD_HEIGHT * 0.5)
        .fill(theme::l2())
        .border(hair, theme::rim_subtle())
        .center_y()
        .child(icon(IconName::Search, theme::HEX_TEXT_MUTED, 15.0, scale))
        .child(el().grow(1.0).min_w(0.0).child(input))
        .child(
            el().size(24.0, 24.0)
                .radius(12.0)
                .fill(Color::WHITE.alpha(0.055))
                .center()
                .child(
                    text("/")
                        .font(theme::font_caption())
                        .color(theme::text_faint())
                        .a11y_hidden(),
                ),
        )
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
        .shadow(1.0, 2.0, theme::shadow_soft())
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

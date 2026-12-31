//! High-fidelity ports of OpenDitando's Qt/QML controls:
//! - `SectionTitle.qml`
//! - `UiCard.qml`
//! - `UiSetting.qml`
//! - `UiSwitch.qml` (44x26 track, 20x20 thumb with shadow)
//! - `UiSegmented.qml` (capsule well + raised active pill with top rim)
//! - `UiButton.qml` (soft / main / danger capsule with shadow & top rim)
//! - `UiSelect.qml` (capsule trigger with leading icon, chevronDown, and floating glass menu)
//! - `KeyCaps.qml` (20px / 26px chips with radius 7 / 9)
//! - `ShortcutControl.qml` (soft UiButton + KeyCaps + 14px edit pencil icon)

use rune::{Color, El, Tx, col, el, row, text};

use crate::theme;
use crate::ui::icons::{IconName, icon};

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
pub fn ui_card(rows: Vec<El>, hair: f32) -> El {
    let mut c = col()
        .w_full()
        .radius(theme::RADIUS_CARD)
        .fill(theme::l1())
        .clip_rounded(theme::RADIUS_CARD);
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            c = c.child(el().w_full().h(hair).fill(theme::line()).a11y_hidden());
        }
        c = c.child(r);
    }
    c
}

pub fn ui_section_card(title: &str, rows: Vec<El>, hair: f32) -> El {
    col()
        .w_full()
        .child(section_label(title))
        .child(ui_card(rows, hair))
}

/// `UiSetting.qml` — title (13px Medium) + optional hint (12px muted), right-aligned control.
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
        .min_h(54.0)
        .px(theme::ROW_PAD_X)
        .py(10.0)
        .center_y()
        .gap(theme::ROW_PAD_X)
        .child(left)
        .child(control)
}

/// Subtle top rim approximating `capsule_fill.frag` on capsule controls without
/// triggering a full backdrop copy per button.
fn top_rim_highlight(width: f32, radius: f32, alpha: f32, hair: f32) -> El {
    let inset = (radius * 0.65).max(8.0);
    let bar_w = (width - inset * 2.0).max(4.0);
    el().absolute(inset, hair)
        .size(bar_w, hair)
        .fill(Color::WHITE.alpha(alpha))
        .a11y_hidden()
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
            // Thumb shadow (y + 1)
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

/// `UiSegmented.qml` — capsule well (`black 28%`) with raised active pill (`white 15%` + rim).
pub fn ui_segmented<S: 'static>(
    key: impl Into<String>,
    options: &[(&str, String)],
    active_index: usize,
    hair: f32,
    on_pick: impl Fn(&mut S, usize) + Clone + 'static,
) -> El {
    let pad = 3.0f32;
    let seg_w = 88.0f32;
    let total_w = options.len() as f32 * seg_w + pad * 2.0;
    let h = theme::CONTROL_HEIGHT;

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
            .size(seg_w, h - pad * 2.0)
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
            pill = pill
                .fill(theme::segment_active_bg())
                .border(hair, theme::rim_subtle())
                .child(top_rim_highlight(seg_w, theme::RADIUS_SEGMENT, 0.20, hair));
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

/// `UiButton.qml` — exact capsule (34px height, radius 17), shadow y=2, rim & crisp text.
pub fn ui_button<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    variant: ButtonVariant,
    enabled: bool,
    hair: f32,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let label_str = label.into();
    let (bg, fg, _rim_alpha, border_col, font) = match variant {
        ButtonVariant::Soft => (
            theme::l2(),
            theme::text(),
            0.14,
            theme::rim_subtle(),
            theme::font_body_medium(),
        ),
        ButtonVariant::Main => (
            theme::main_top(),
            theme::main_text(),
            0.18,
            theme::main_top_edge(),
            theme::font_body_semibold(),
        ),
        ButtonVariant::Danger => (
            theme::danger_bg(),
            theme::danger_text(),
            0.0,
            theme::danger_border(),
            theme::font_body_medium(),
        ),
    };

    let mut btn = row()
        .key(key.into())
        .role("button")
        .label(label_str.clone())
        .focusable(enabled)
        .h(theme::CONTROL_HEIGHT)
        .px(15.0)
        .radius(theme::RADIUS_CAPSULE)
        .fill(bg)
        .border(hair, border_col)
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
        .child(text(label_str).font(font).color(fg).a11y_hidden());

    if enabled {
        btn = btn.on_press(on_press);
    } else {
        btn = btn.opacity(0.45);
    }
    btn
}

/// `UiSelect.qml` trigger — exact 210x34 capsule, leading icon (16px at left=13),
/// trailing `chevronDown` (14px at right=11), soft shadow and top rim.
pub fn ui_select_trigger<S: 'static>(
    key: impl Into<String>,
    display_text: impl Into<String>,
    leading: Option<IconName>,
    open: bool,
    scale: f32,
    hair: f32,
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
        .border(hair, theme::rim_subtle())
        .shadow(1.0, 2.0, theme::shadow_soft())
        .on_press(on_toggle)
        .child(inner)
        .child(top_rim_highlight(
            theme::SELECT_WIDTH,
            theme::RADIUS_CAPSULE,
            0.14,
            hair,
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
    hair: f32,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let mut inner = row().gap(8.0).center_y();
    if recording {
        inner = inner.child(
            text("Pressione as teclas…")
                .font(theme::font_small_medium())
                .color(theme::text()),
        );
    } else {
        inner = inner.child(ui_keycaps(labels, false));
    }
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

    row()
        .key(key.into())
        .role("button")
        .label("Editar atalho")
        .focusable(true)
        .h(theme::CONTROL_HEIGHT)
        .px(12.0)
        .radius(theme::RADIUS_CAPSULE)
        .fill(if recording { theme::l3() } else { theme::l2() })
        .border(
            hair,
            if recording {
                theme::rim_top()
            } else {
                theme::rim_subtle()
            },
        )
        .shadow(1.0, 2.0, theme::shadow_soft())
        .center_y()
        .on_press(on_press)
        .child(inner)
}

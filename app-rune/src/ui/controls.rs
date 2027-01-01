//! High-fidelity ports of OpenDitando's Qt/QML controls:
//! - `SectionTitle.qml`
//! - `UiCard.qml`
//! - `UiSetting.qml` (exact 58px height matching Qt measurements)
//! - `UiSwitch.qml` (44x26 track, 20x20 thumb with shadow)
//! - `UiSegmented.qml` + `UiHighlight.qml` (elastic "a gota" lead/lag sliding pill)
//! - `UiButton.qml` (soft / main / danger / icon / confirmInPlace / copyAction + radial spotlight)
//! - `UiDownload.qml` (capsule progress pill + full-width bar with pause/resume/cancel)
//! - `UiGlass.qml` (real `GlassCompositor` `Fx::lens` frosted backdrop blur with clean fallback)
//! - `UiTip.qml` (floating glass tooltip balloon for the year heatmap)
//! - `UiSelect.qml` (capsule trigger with leading icon, chevronDown, curved rim & floating glass menu)
//! - `UiField.qml` (long 46px capsule field with embedded `main` action button & Enter/Esc handling)
//! - `UiSearch.qml` (200->310 clipped expanding capsule search with halo, rotating icon & `/` -> `×`)
//! - `KeyCaps.qml` (20px / 26px chips with radius 7 / 9)
//! - `ShortcutControl.qml` (soft UiButton + KeyCaps + 14px edit pencil + feedback text)

use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::PI;

use rune::{
    Align, Color, El, Key, KeyEvent, Pixels, PointerEvent, Side, SvgRasterOptions, TextEdit, Tx,
    col, el, row, text,
};
use rune_kit::{Kit, TextInput};

use crate::compositor;
use crate::theme;
use crate::ui::icons::{IconName, icon};

thread_local! {
    static RIM_CACHE: RefCell<HashMap<(u32, u32, u32, u32, u32, u8), Pixels>> = RefCell::new(HashMap::new());
    static SPOTLIGHT_PX: RefCell<Option<Pixels>> = const { RefCell::new(None) };
}

fn spotlight_bitmap(scale: f32) -> Pixels {
    SPOTLIGHT_PX.with(|cell| {
        if let Some(existing) = cell.borrow().as_ref() {
            return existing.clone();
        }
        let sz = (140.0 * scale.max(1.0)).round() as u32;
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 140 140' width='{sz}' height='{sz}'>\
               <defs>\
                 <radialGradient id='g' cx='50%' cy='50%' r='50%'>\
                   <stop offset='0%' stop-color='#ffffff' stop-opacity='0.17'/>\
                   <stop offset='55%' stop-color='#ffffff' stop-opacity='0.06'/>\
                   <stop offset='100%' stop-color='#ffffff' stop-opacity='0'/>\
                 </radialGradient>\
               </defs>\
               <circle cx='70' cy='70' r='70' fill='url(#g)'/>\
             </svg>"
        );
        let px = Pixels::new();
        if let Ok((ow, oh, rgba)) =
            rune::svg_rgba_with_options(svg.as_bytes(), &SvgRasterOptions::new(sz))
        {
            px.replace(ow, oh, rgba);
        }
        *cell.borrow_mut() = Some(px.clone());
        px
    })
}

/// Always-mounted radial spotlight matching `app/ui/shaders/radial_light.frag`
/// (`radial-gradient(70px circle at x y, rgba(255,255,255,.17), transparent 70%)`).
/// Keeps a permanently keyed slot (`"spot-layer"`) so toggling hover never shifts sibling
/// child indices (which caused the copy icon to morph/explode into the 140x140 spotlight bitmap).
pub fn radial_light_slot(active: Option<(f32, f32)>, radius: f32, scale: f32) -> El {
    let bmp = spotlight_bitmap(scale);
    let (visible, px, py) = match active {
        Some((x, y)) => (true, x, y),
        None => (false, 0.0, 0.0),
    };
    el().key("spot-layer")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .radius(radius)
        .clip_rounded(radius)
        .opacity(if visible { 1.0 } else { 0.0 })
        .a11y_hidden()
        .child(
            el().key("spot-disc")
                .absolute(px - 70.0, py - 70.0)
                .size(140.0, 140.0)
                .pixels(&bmp)
                .a11y_hidden(),
        )
}

/// Real Liquid Glass background layer (`UiGlass.qml` -> `GlassCompositor` `Fx::lens`).
/// `effect_applies_opacity(true)` prevents accidental layer isolation during transitions.
pub fn ui_glass_backdrop(mark: u32, radius: f32, hair: f32) -> El {
    el().key("glass-bg")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .radius(radius)
        .continuous_corners()
        .effect(mark)
        .effect_backdrop(true)
        .effect_applies_opacity(true)
        .effect_fallback(theme::float_tint().alpha(0.78))
        .effect_fallback_border(hair, theme::rim_subtle())
        .a11y_hidden()
}

/// Verbatim optical rim matching `app/ui/shaders/liquid_glass.frag` (`faceFinish` + `faceHairline`):
/// - Dark 1px outer hairline (`#000` 42%) giving dark glass physical thickness
/// - Subtle 6px inner top/bottom bevel sheen
/// - Crisp 1px Fresnel rim peaking at top (`0.26`) and bottom counter-reflection (`0.14`),
///   softening cleanly to `0.06` along sides.
pub fn liquid_glass_rim(width: f32, height: f32, radius: f32, scale: f32) -> El {
    let w = width.max(4.0).round() as u32;
    let h = height.max(4.0).round() as u32;
    let r_x10 = (radius.min(height * 0.5) * 10.0).round() as u32;
    let key = (w, h, r_x10, 26, 6, 3u8);

    let px = RIM_CACHE.with(|cache| {
        if let Some(found) = cache.borrow().get(&key) {
            return found.clone();
        }
        let sc = scale.max(1.0);
        let rw = (w as f32 * sc).round() as u32;
        let rh = (h as f32 * sc).round() as u32;
        let r = radius.min(height * 0.5);
        let iw = (w as f32 - 2.0).max(1.0);
        let ih = (h as f32 - 2.0).max(1.0);
        let ir = (r - 1.0).max(1.0);
        let ow = (w as f32 - 1.0).max(1.0);
        let oh = (h as f32 - 1.0).max(1.0);
        let or = (r - 0.5).max(1.0);
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {w} {h}' width='{rw}' height='{rh}' fill='none'>\
             <defs>\
               <linearGradient id='lgr' x1='0' y1='0' x2='0' y2='1'>\
                 <stop offset='0%' stop-color='#ffffff' stop-opacity='0.28'/>\
                 <stop offset='18%' stop-color='#ffffff' stop-opacity='0.10'/>\
                 <stop offset='50%' stop-color='#ffffff' stop-opacity='0.055'/>\
                 <stop offset='82%' stop-color='#ffffff' stop-opacity='0.09'/>\
                 <stop offset='100%' stop-color='#ffffff' stop-opacity='0.16'/>\
               </linearGradient>\
               <linearGradient id='lgb' x1='0' y1='0' x2='0' y2='1'>\
                 <stop offset='0%' stop-color='#ffffff' stop-opacity='0.065'/>\
                 <stop offset='14%' stop-color='#ffffff' stop-opacity='0'/>\
                 <stop offset='88%' stop-color='#000000' stop-opacity='0'/>\
                 <stop offset='100%' stop-color='#000000' stop-opacity='0.14'/>\
               </linearGradient>\
             </defs>\
             <rect x='1.5' y='1.5' width='{bw:.2}' height='{bh:.2}' rx='{br:.2}' fill='url(#lgb)'/>\
             <rect x='0.5' y='0.5' width='{ow:.2}' height='{oh:.2}' rx='{or:.2}' stroke='#000000' stroke-opacity='0.44' stroke-width='1'/>\
             <rect x='1.5' y='1.5' width='{iw:.2}' height='{ih:.2}' rx='{ir:.2}' stroke='url(#lgr)' stroke-width='1'/>\
             </svg>",
            bw = (w as f32 - 3.0).max(1.0),
            bh = (h as f32 - 3.0).max(1.0),
            br = (r - 1.5).max(1.0),
        );
        let out = Pixels::new();
        if let Ok((out_w, out_h, rgba)) =
            rune::svg_rgba_with_options(svg.as_bytes(), &SvgRasterOptions::new(rw.max(rh)))
        {
            out.replace(out_w, out_h, rgba);
        }
        cache.borrow_mut().insert(key, out.clone());
        out
    });

    el().key("glass-rim")
        .absolute(0.0, 0.0)
        .size(width, height)
        .pixels(&px)
        .a11y_hidden()
}

/// Tactile 3D inner keycap highlight matching `UiHighlight.qml` + `capsule_fill.frag`
/// inside `UiSelect.qml` (vertical specular lift + curved top rim + subtle hairline).
pub fn select_highlight_3d(width: f32, height: f32, radius: f32, scale: f32) -> El {
    let w = width.max(4.0).round() as u32;
    let h = height.max(4.0).round() as u32;
    let r_x10 = (radius.min(height * 0.5) * 10.0).round() as u32;
    let key = (w, h, r_x10, 22, 7, 4u8);

    let px = RIM_CACHE.with(|cache| {
        if let Some(found) = cache.borrow().get(&key) {
            return found.clone();
        }
        let sc = scale.max(1.0);
        let rw = (w as f32 * sc).round() as u32;
        let rh = (h as f32 * sc).round() as u32;
        let r = radius.min(height * 0.5);
        let iw = (w as f32 - 1.0).max(1.0);
        let ih = (h as f32 - 1.0).max(1.0);
        let ir = (r - 0.5).max(0.5);
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {w} {h}' width='{rw}' height='{rh}' fill='none'>\
             <defs>\
               <linearGradient id='hf' x1='0' y1='0' x2='0' y2='1'>\
                 <stop offset='0%' stop-color='#ffffff' stop-opacity='0.16'/>\
                 <stop offset='55%' stop-color='#ffffff' stop-opacity='0.11'/>\
                 <stop offset='100%' stop-color='#ffffff' stop-opacity='0.08'/>\
               </linearGradient>\
               <linearGradient id='hr' x1='0' y1='0' x2='0' y2='1'>\
                 <stop offset='0%' stop-color='#ffffff' stop-opacity='0.24'/>\
                 <stop offset='28%' stop-color='#ffffff' stop-opacity='0.09'/>\
                 <stop offset='72%' stop-color='#ffffff' stop-opacity='0.05'/>\
                 <stop offset='100%' stop-color='#ffffff' stop-opacity='0.08'/>\
               </linearGradient>\
             </defs>\
             <rect x='0' y='0' width='{w}' height='{h}' rx='{r:.2}' fill='url(#hf)'/>\
             <rect x='0.5' y='0.5' width='{iw:.2}' height='{ih:.2}' rx='{ir:.2}' stroke='url(#hr)' stroke-width='1'/>\
             </svg>"
        );
        let out = Pixels::new();
        if let Ok((out_w, out_h, rgba)) =
            rune::svg_rgba_with_options(svg.as_bytes(), &SvgRasterOptions::new(rw.max(rh)))
        {
            out.replace(out_w, out_h, rgba);
        }
        cache.borrow_mut().insert(key, out.clone());
        out
    });

    el().key("opt-3d-hl")
        .absolute(0.0, 0.0)
        .size(width, height)
        .pixels(&px)
        .a11y_hidden()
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
    let key = (
        w,
        h,
        r_x10,
        ta_x100,
        ba_x100,
        if main_grad { 1u8 } else { 0u8 },
    );

    let px = RIM_CACHE.with(|cache| {
        if let Some(found) = cache.borrow().get(&key) {
            return found.clone();
        }
        let sc = scale.max(1.0);
        let rw = (w as f32 * sc).round() as u32;
        let rh = (h as f32 * sc).round() as u32;
        let r = radius.min(height * 0.5);
        let bg_fill = if main_grad {
            "<linearGradient id='mg' x1='0' y1='0' x2='0' y2='1'>\
               <stop offset='0%' stop-color='#78422f'/>\
               <stop offset='100%' stop-color='#673727'/>\
             </linearGradient>"
        } else {
            ""
        };
        let bg_rect = if main_grad {
            format!("<rect x='0' y='0' width='{w}' height='{h}' rx='{r:.2}' fill='url(#mg)'/>")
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
/// Matches `UiSetting.qml:10, 29-39`: `title` elides only when `hint` is empty; when `hint`
/// is present, both `title` and `hint` wrap cleanly instead of truncating on narrow windows.
pub fn ui_setting(key: &str, title: &str, hint: Option<&str>, control: El) -> El {
    let has_hint = hint.is_some_and(|h| !h.is_empty());
    let title_el = if has_hint {
        text(title)
            .font(theme::font_body_medium())
            .color(theme::text())
            .w_full()
            .wrap()
    } else {
        text(title)
            .font(theme::font_body_medium())
            .color(theme::text())
            .max_lines(1)
            .ellipsis("…")
    };
    let mut left = col().gap(1.0).grow(1.0).min_w(0.0).child(title_el);
    if let Some(h) = hint {
        if !h.is_empty() {
            left = left.child(
                text(h)
                    .font(theme::font_small())
                    .color(theme::text_muted())
                    .w_full()
                    .wrap(),
            );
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

/// `UiSwitch.qml` — exact 44x26 track, terracotta when checked, 20x20 thumb stretching to
/// 26px while pressed (`liquidglass.onemorethink.dev` Switch docs + `UiSwitch.qml:16-17,69-78`).
#[allow(clippy::too_many_arguments)]
pub fn ui_switch<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    checked: bool,
    pressed: bool,
    hair: f32,
    on_pressing: impl Fn(&mut S, bool, &mut Tx) + 'static,
    on_toggle: impl Fn(&mut S) + 'static,
) -> El {
    let thumb_w = if pressed { 26.0 } else { 20.0 };
    let thumb_x = if checked {
        if pressed { 15.0 } else { 21.0 }
    } else {
        3.0
    };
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
        .on_pressing_change(on_pressing)
        .on_press(on_toggle)
        .child(
            el().key("sw-shadow")
                .size(thumb_w, 20.0)
                .radius(10.0)
                .fill(theme::shadow_thumb())
                .absolute(thumb_x, 4.0)
                .reflow_motion(theme::spring_press_up())
                .a11y_hidden(),
        )
        .child(
            el().key("sw-thumb")
                .size(thumb_w, 20.0)
                .radius(10.0)
                .fill(Color::WHITE)
                .absolute(thumb_x, 3.0)
                .reflow_motion(theme::spring_press_up())
                .a11y_hidden(),
        )
}

/// `UiSegmented.qml` + `UiHighlight.qml` ("a gota"): capsule well (`black 28%`) with an
/// elastic lead/lag stretching pill highlight driven by `(drop_x, drop_w)` or steady rest geometry.
#[allow(clippy::too_many_arguments)]
pub fn ui_segmented_elastic<S: 'static>(
    key: impl Into<String>,
    options: &[(&str, String)],
    active_index: usize,
    drop_geom: Option<(f32, f32)>,
    scale: f32,
    hair: f32,
    on_pick: impl Fn(&mut S, usize, &mut Tx) + Clone + 'static,
) -> El {
    let key_str = key.into();
    let pad = 3.0f32;
    let seg_w = 90.0f32;
    let total_w = options.len() as f32 * seg_w + pad * 2.0;
    let h = theme::CONTROL_HEIGHT;
    let seg_h = h - pad * 2.0;
    let default_x = pad + active_index.min(options.len().saturating_sub(1)) as f32 * seg_w;
    let (drop_x, drop_w) = drop_geom.unwrap_or((default_x, seg_w));

    let mut drop = el()
        .key(format!("{key_str}-drop"))
        .absolute(drop_x, pad)
        .size(drop_w, seg_h)
        .radius(theme::RADIUS_SEGMENT)
        .fill(theme::segment_active_bg())
        .child(capsule_rim(
            drop_w,
            seg_h,
            theme::RADIUS_SEGMENT,
            0.10,
            0.028,
            scale,
        ))
        .a11y_hidden();

    if drop_geom.is_none() {
        drop = drop.reflow_motion(theme::spring_segment());
    }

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
                pick_cb(st, i, tx);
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
pub fn inter_text_width(s: &str, size: f32, semibold: bool) -> f32 {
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

/// `UiButton.qml` — exact capsule (34px height, radius 17), shadow y=2, optional icon,
/// curved rim, and optional pointer-tracking radial spotlight.
pub fn ui_button_with_icon<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    leading: Option<IconName>,
    variant: ButtonVariant,
    enabled: bool,
    scale: f32,
    on_press: impl Fn(&mut S) + 'static,
) -> El {
    let key_str = key.into();
    let label_str = label.into();
    let (bg, fg, fg_hex, top_a, border_a, font) = match variant {
        ButtonVariant::Soft => (
            theme::l2(),
            theme::text(),
            theme::HEX_TEXT,
            0.055,
            0.022,
            theme::font_body_medium(),
        ),
        ButtonVariant::Main => (
            theme::main_top(),
            theme::main_text(),
            theme::HEX_MAIN_TEXT,
            0.10,
            0.032,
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

    let est_text_w = inter_text_width(&label_str, 13.0, variant == ButtonVariant::Main);
    let icon_w = if leading.is_some() { 16.0 + 7.0 } else { 0.0 };
    let btn_w = (est_text_w + icon_w + 30.0).ceil();

    let mut content = row().gap(7.0).center_y();
    if let Some(ico) = leading {
        content = content.child(icon(ico, fg_hex, 16.0, scale));
    }
    content = content.child(text(label_str.clone()).font(font).color(fg).a11y_hidden());

    // Exact offset capsule drop shadow matching `UiButton.qml:85` (`x: 0, y: 2`) — zero dark halo
    // above the button (`.shadow(...)` blurred dark pixels upward into `y-1`).
    let shadow_layer = el()
        .absolute(0.0, 2.0)
        .size(btn_w, theme::CONTROL_HEIGHT)
        .radius(theme::RADIUS_CAPSULE)
        .fill(if variant == ButtonVariant::Main {
            theme::shadow_main()
        } else {
            theme::shadow_soft()
        })
        .a11y_hidden();

    let mut btn = el()
        .key(key_str)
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
    el().size(btn_w, theme::CONTROL_HEIGHT)
        .child(shadow_layer)
        .child(btn)
}

/// Variant of `ui_button_with_icon` supporting live radial spotlight and `&mut Tx` press callback.
#[allow(clippy::too_many_arguments)]
pub fn ui_button_spot<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    leading: Option<IconName>,
    variant: ButtonVariant,
    enabled: bool,
    spotlight_pos: Option<(f32, f32)>,
    scale: f32,
    on_spot: impl Fn(&mut S, Option<(f32, f32)>) + 'static,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let key_str = key.into();
    let label_str = label.into();
    let (bg, fg, fg_hex, top_a, border_a, font) = match variant {
        ButtonVariant::Soft => (
            theme::l2(),
            theme::text(),
            theme::HEX_TEXT,
            0.055,
            0.022,
            theme::font_body_medium(),
        ),
        ButtonVariant::Main => (
            theme::main_top(),
            theme::main_text(),
            theme::HEX_MAIN_TEXT,
            0.10,
            0.032,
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
    let est_text_w = inter_text_width(&label_str, 13.0, variant == ButtonVariant::Main);
    let icon_w = if leading.is_some() { 16.0 + 7.0 } else { 0.0 };
    let btn_w = (est_text_w + icon_w + 30.0).ceil();

    let mut content = row().key("btn-content").gap(7.0).center_y();
    if let Some(ico) = leading {
        content = content.child(icon(ico, fg_hex, 16.0, scale).key("btn-icon"));
    }
    content = content.child(
        text(label_str.clone())
            .key("btn-label")
            .font(font)
            .color(fg)
            .a11y_hidden(),
    );

    let shadow_layer = el()
        .key("btn-shadow")
        .absolute(0.0, 2.0)
        .size(btn_w, theme::CONTROL_HEIGHT)
        .radius(theme::RADIUS_CAPSULE)
        .fill(if variant == ButtonVariant::Main {
            theme::shadow_main()
        } else {
            theme::shadow_soft()
        })
        .a11y_hidden();

    let mut btn = el()
        .key(key_str)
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
        .center();

    if variant == ButtonVariant::Main {
        btn = btn
            .child(
                capsule_rim_with_grad(
                    btn_w,
                    theme::CONTROL_HEIGHT,
                    theme::RADIUS_CAPSULE,
                    top_a,
                    border_a,
                    true,
                    scale,
                )
                .key("btn-rim"),
            )
            .hover_fill(theme::main_hover_top());
    } else if top_a > 0.0 {
        btn = btn
            .child(
                capsule_rim(
                    btn_w,
                    theme::CONTROL_HEIGHT,
                    theme::RADIUS_CAPSULE,
                    top_a,
                    border_a,
                    scale,
                )
                .key("btn-rim"),
            )
            .hover_fill(theme::l3());
    } else {
        btn = btn
            .border(1.0 / scale.max(1.0), theme::danger_border())
            .hover_fill(Color::srgb(0xe25446).alpha(0.24));
    }

    if enabled {
        let on_spot_rc = std::rc::Rc::new(on_spot);
        let on_move = std::rc::Rc::clone(&on_spot_rc);
        let on_leave = std::rc::Rc::clone(&on_spot_rc);
        btn = btn
            .child(radial_light_slot(
                spotlight_pos,
                theme::RADIUS_CAPSULE,
                scale,
            ))
            .on_pointer_move_local(move |st: &mut S, ev: PointerEvent, _tx: &mut Tx| {
                on_move(st, Some((ev.x, ev.y)));
            })
            .on_hover_change(move |st: &mut S, inside: bool, _tx: &mut Tx| {
                if !inside {
                    on_leave(st, None);
                }
            })
            .press_scale(0.955)
            .press_motion(theme::curve_press_down(), theme::spring_press_up())
            .on_press(on_press);
    } else {
        btn = btn.opacity(0.45);
    }
    el().size(btn_w, theme::CONTROL_HEIGHT)
        .child(shadow_layer)
        .child(btn.child(content))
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

/// `UiButton.qml` (`copyAction: true`) — switches from `copy` icon to `check` accent feedback
/// with spring pop scale (`0.3 -> 1.15 -> 1.0`).
pub fn ui_copy_icon_button<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    copied: bool,
    check_scale: f32,
    scale: f32,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let ico = icon(
        if copied {
            IconName::Check
        } else {
            IconName::Copy
        },
        if copied {
            theme::HEX_ACCENT_INK
        } else {
            theme::HEX_TEXT_MUTED
        },
        16.0,
        scale,
    );
    let ico_el = if copied {
        el().size(16.0, 16.0).center().scale(check_scale).child(ico)
    } else {
        ico
    };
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
        .child(ico_el)
}

/// `UiButton.qml` (`confirmInPlace: true`) — first click expands `trash` icon into
/// `"Apagar?"` danger capsule (`92px+`), second click executes deletion.
pub fn ui_confirm_icon_button<S: 'static>(
    key: impl Into<String>,
    confirm_label: String,
    confirming: bool,
    scale: f32,
    on_arm: impl Fn(&mut S, &mut Tx) + 'static,
    on_confirm: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let label_w = (inter_text_width(&confirm_label, 13.0, false) + 26.0)
        .max(88.0)
        .ceil();
    let w = if confirming {
        label_w
    } else {
        theme::ICON_BUTTON_SIZE
    };
    let h = theme::ICON_BUTTON_SIZE;
    let content = if confirming {
        text(confirm_label.clone())
            .font(theme::font_body_medium())
            .color(theme::danger_text())
            .a11y_hidden()
    } else {
        icon(IconName::Trash, theme::HEX_TEXT_MUTED, 16.0, scale)
    };
    let mut btn = el()
        .key(key.into())
        .role("button")
        .label(confirm_label)
        .focusable(true)
        .size(w, h)
        .radius(h * 0.5)
        .fill(if confirming {
            theme::danger_bg()
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(if confirming {
            Color::srgb(0xe25446).alpha(0.28)
        } else {
            theme::l2()
        })
        .reflow_motion(theme::spring_ui())
        .press_scale(0.95)
        .press_motion(theme::curve_press_down(), theme::spring_press_up())
        .center()
        .child(content);
    if confirming {
        btn = btn
            .border(1.0 / scale.max(1.0), theme::danger_border())
            .on_press(on_confirm);
    } else {
        btn = btn.on_press(on_arm);
    }
    btn
}

/// `UiDownload.qml` (capsule mode): 104x34 capsule filling terracotta while downloading,
/// showing pause/resume + cancel actions cleanly when active.
#[allow(clippy::too_many_arguments)]
pub fn ui_download_capsule<S: 'static>(
    key: impl Into<String>,
    status: &str, // "idle" | "downloading" | "paused"
    progress: f64,
    idle_label: String,
    paused_label: String,
    enabled: bool,
    can_resume: bool,
    scale: f32,
    on_download: impl Fn(&mut S) + 'static,
    on_pause: impl Fn(&mut S) + 'static,
    on_resume: impl Fn(&mut S) + 'static,
    on_cancel: impl Fn(&mut S) + 'static,
) -> El {
    let key_str = key.into();
    let clamped = progress.clamp(0.0, 1.0) as f32;
    let h = theme::CONTROL_HEIGHT;

    if status == "downloading" || status == "paused" {
        let is_paused = status == "paused";
        let w = 166.0f32;
        let fill_w = (w * clamped).max(if clamped > 0.0 { 12.0 } else { 0.0 });
        let fill_color = if is_paused {
            theme::accent().alpha(0.28)
        } else {
            theme::accent().alpha(0.45)
        };
        let status_txt = if is_paused {
            paused_label
        } else {
            format!("{}%", (clamped * 100.0).round() as u32)
        };
        let mut toggle_btn = el()
            .key(format!("{key_str}-toggle"))
            .role("button")
            .label(if is_paused { "Retomar" } else { "Pausar" })
            .focusable(is_paused && can_resume || !is_paused)
            .size(26.0, 24.0)
            .radius(12.0)
            .fill(Color::WHITE.alpha(0.10))
            .hover_fill(Color::WHITE.alpha(0.20))
            .center()
            .child(icon(
                if is_paused {
                    IconName::Play
                } else {
                    IconName::Pause
                },
                theme::HEX_TEXT,
                12.0,
                scale,
            ));
        if is_paused && can_resume {
            toggle_btn = toggle_btn.on_press(on_resume);
        } else if !is_paused {
            toggle_btn = toggle_btn.on_press(on_pause);
        } else {
            toggle_btn = toggle_btn.opacity(0.45);
        }

        let cancel_btn = el()
            .key(format!("{key_str}-cancel"))
            .role("button")
            .label("Cancelar")
            .focusable(true)
            .size(26.0, 24.0)
            .radius(12.0)
            .fill(Color::WHITE.alpha(0.10))
            .hover_fill(Color::srgb(0xe25446).alpha(0.35))
            .center()
            .on_press(on_cancel)
            .child(icon(IconName::Close, theme::HEX_TEXT, 12.0, scale));

        return el()
            .key(key_str)
            .size(w, h)
            .radius(theme::RADIUS_CAPSULE)
            .fill(theme::l2())
            .clip_rounded(theme::RADIUS_CAPSULE)
            .child(
                el().absolute(0.0, 0.0)
                    .size(fill_w, h)
                    .fill(fill_color)
                    .a11y_hidden(),
            )
            .child(capsule_rim(w, h, theme::RADIUS_CAPSULE, 0.14, 0.06, scale))
            .child(
                row()
                    .w_full()
                    .h_full()
                    .pl(12.0)
                    .pr(5.0)
                    .gap(4.0)
                    .center_y()
                    .child(
                        text(status_txt)
                            .font(theme::font_small_medium())
                            .color(if is_paused {
                                theme::text_muted()
                            } else {
                                theme::text()
                            })
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(toggle_btn)
                    .child(cancel_btn),
            );
    }

    ui_button_with_icon(
        key_str,
        idle_label,
        Some(IconName::Download),
        ButtonVariant::Soft,
        enabled,
        scale,
        on_download,
    )
}

// `UiDownload.qml` (bar mode): full-width resumable progress bar with status line + buttons.
#[allow(clippy::too_many_arguments)]
pub fn ui_download_bar<S: 'static>(
    key: impl Into<String>,
    status_line: String,
    progress: f64,
    paused: bool,
    can_resume: bool,
    pause_label: String,
    resume_label: String,
    cancel_label: String,
    action_spot: Option<(f32, f32)>,
    cancel_spot: Option<(f32, f32)>,
    scale: f32,
    on_action_spot: impl Fn(&mut S, Option<(f32, f32)>) + 'static,
    on_cancel_spot: impl Fn(&mut S, Option<(f32, f32)>) + 'static,
    on_pause: impl Fn(&mut S) + 'static,
    on_resume: impl Fn(&mut S) + 'static,
    on_cancel: impl Fn(&mut S) + 'static,
) -> El {
    let key_str = key.into();
    let clamped = progress.clamp(0.0, 1.0) as f32;
    let action_btn = if paused {
        ui_button_tx_spot(
            format!("{key_str}-resume"),
            resume_label,
            if can_resume {
                ButtonVariant::Main
            } else {
                ButtonVariant::Soft
            },
            can_resume,
            action_spot,
            scale,
            on_action_spot,
            move |st: &mut S, _tx: &mut Tx| on_resume(st),
        )
    } else {
        ui_button_tx_spot(
            format!("{key_str}-pause"),
            pause_label,
            ButtonVariant::Soft,
            true,
            action_spot,
            scale,
            on_action_spot,
            move |st: &mut S, _tx: &mut Tx| on_pause(st),
        )
    };
    let cancel_btn = ui_button_tx_spot(
        format!("{key_str}-cancel"),
        cancel_label,
        ButtonVariant::Danger,
        true,
        cancel_spot,
        scale,
        on_cancel_spot,
        move |st: &mut S, _tx: &mut Tx| on_cancel(st),
    );

    let bar_fill_color = if paused {
        theme::accent().alpha(0.55)
    } else {
        theme::accent()
    };

    col()
        .key(key_str)
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(
                    text(status_line)
                        .font(theme::font_small())
                        .color(if paused {
                            theme::text_muted()
                        } else {
                            theme::text()
                        })
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(row().gap(6.0).child(action_btn).child(cancel_btn)),
        )
        .child(
            el().w_full()
                .h(6.0)
                .radius(3.0)
                .fill(theme::l2())
                .clip_rounded(3.0)
                .child(
                    el().h(6.0)
                        .w_frac(clamped.max(if clamped > 0.0 { 0.02 } else { 0.0 }))
                        .radius(3.0)
                        .fill(bar_fill_color)
                        .a11y_hidden(),
                ),
        )
}

/// `UiTip.qml` — always-mounted floating dark tooltip balloon for the year heatmap.
/// Keeps a fixed key (`"heatmap-tip"`) and smoothly glides `(x, y)` + fades `opacity`
/// without triggering an isolated `effect_backdrop` copy on every cell move (which caused
/// black/blank blur flashes during opacity fade and stutter across cells).
pub fn ui_tip_persistent(text_str: String, x: f32, y: f32, visible: bool, hair: f32) -> El {
    let tip_w = (inter_text_width(&text_str, 12.0, false) + 34.0)
        .max(80.0)
        .ceil();
    let tip_h = 28.0f32;
    el().key("heatmap-tip")
        .absolute(x, y)
        .size(tip_w, tip_h)
        .radius(10.0)
        .continuous_corners()
        .fill(theme::float_tint().alpha(0.95))
        .border(hair, Color::WHITE.alpha(0.09))
        .opacity(if visible { 1.0 } else { 0.0 })
        .reflow_motion(theme::spring_ui())
        .shadow(4.0, 12.0, theme::shadow_main())
        .child(
            el().key("tip-sheen")
                .absolute(0.0, 0.0)
                .w_full()
                .h(hair)
                .px(6.0)
                .a11y_hidden()
                .child(
                    el().w_full()
                        .h(hair)
                        .fill(Color::WHITE.alpha(0.14))
                        .a11y_hidden(),
                ),
        )
        .child(
            el().key("tip-body")
                .w_full()
                .h_full()
                .px(12.0)
                .center()
                .child(
                    text(text_str)
                        .key("tip-text")
                        .font(theme::font_small_medium())
                        .color(theme::text())
                        .max_lines(1)
                        .a11y_hidden(),
                ),
        )
        .a11y_hidden()
}

/// `GlassActionButton` ("merge" droplet) from `liquidglass.onemorethink.dev/docs/action-button`:
/// At rest, the leading icon floats beside the capsule as a separate circular glass droplet.
/// When pressed or active (`merged = true`, e.g. copied / busy), the droplet smoothly glides and
/// melts into the main capsule with spring motion while revealing the `Check` icon inside.
#[allow(clippy::too_many_arguments)]
pub fn ui_action_button_merge<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    idle_icon: IconName,
    merged: bool,
    variant: ButtonVariant,
    spotlight_pos: Option<(f32, f32)>,
    scale: f32,
    on_spot: impl Fn(&mut S, Option<(f32, f32)>) + 'static,
    on_pressing: impl Fn(&mut S, bool, &mut Tx) + 'static,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let key_str = key.into();
    let label_str = label.into();
    let h = theme::CONTROL_HEIGHT;
    let (bg, fg, fg_hex, top_a, border_a, font) = match variant {
        ButtonVariant::Main => (
            theme::main_top(),
            theme::main_text(),
            theme::HEX_MAIN_TEXT,
            0.10,
            0.032,
            theme::font_body_semibold(),
        ),
        _ => (
            theme::l2(),
            theme::text(),
            theme::HEX_TEXT,
            0.055,
            0.022,
            theme::font_body_medium(),
        ),
    };
    let est_text_w = inter_text_width(&label_str, 13.0, variant == ButtonVariant::Main);
    let body_w = (est_text_w + if merged { 22.0 + 30.0 } else { 30.0 }).ceil();
    let drop_size = h;
    let gap = if merged { 0.0 } else { 6.0 };
    let total_w = if merged {
        body_w
    } else {
        body_w + gap + drop_size
    };
    let drop_x = if merged {
        body_w - drop_size
    } else {
        body_w + gap
    };
    let drop_scale = if merged { 0.55 } else { 1.0 };
    let drop_opacity = if merged { 0.0 } else { 1.0 };
    let shadow_col = if variant == ButtonVariant::Main {
        theme::shadow_main()
    } else {
        theme::shadow_soft()
    };

    let on_spot_rc = std::rc::Rc::new(on_spot);
    let on_move = std::rc::Rc::clone(&on_spot_rc);
    let on_leave = std::rc::Rc::clone(&on_spot_rc);

    let content = row()
        .key("act-content")
        .gap(7.0)
        .center_y()
        .child(
            el().key("act-check-slot")
                .size(if merged { 16.0 } else { 0.0 }, 16.0)
                .opacity(if merged { 1.0 } else { 0.0 })
                .reflow_motion(theme::spring_ui())
                .center()
                .child(icon(
                    IconName::Check,
                    if variant == ButtonVariant::Main {
                        fg_hex
                    } else {
                        theme::HEX_ACCENT_INK
                    },
                    16.0,
                    scale,
                ))
                .a11y_hidden(),
        )
        .child(text(label_str.clone()).font(font).color(fg).a11y_hidden());

    let mut body = el()
        .key("act-body")
        .absolute(0.0, 0.0)
        .size(body_w, h)
        .radius(theme::RADIUS_CAPSULE)
        .fill(if variant == ButtonVariant::Main {
            Color::TRANSPARENT
        } else if merged {
            theme::accent_soft_bg()
        } else {
            bg
        })
        .reflow_motion(theme::spring_ui())
        .center();

    if variant == ButtonVariant::Main {
        body = body
            .child(
                capsule_rim_with_grad(
                    body_w,
                    h,
                    theme::RADIUS_CAPSULE,
                    top_a,
                    border_a,
                    true,
                    scale,
                )
                .key("act-rim"),
            )
            .hover_fill(theme::main_hover_top());
    } else {
        body = body
            .child(
                capsule_rim(body_w, h, theme::RADIUS_CAPSULE, top_a, border_a, scale)
                    .key("act-rim"),
            )
            .hover_fill(if merged {
                theme::accent().alpha(0.22)
            } else {
                theme::l3()
            });
    }

    let body = body
        .child(radial_light_slot(
            spotlight_pos,
            theme::RADIUS_CAPSULE,
            scale,
        ))
        .child(content);

    // Floating circular glass droplet (`GlassActionButton` signature gooey merge).
    let drop_shadow = el()
        .key("act-drop-shadow")
        .absolute(drop_x, 2.0)
        .size(drop_size, drop_size)
        .radius(drop_size * 0.5)
        .fill(shadow_col)
        .opacity(drop_opacity)
        .scale(drop_scale)
        .reflow_motion(theme::spring_ui())
        .scale_motion(theme::spring_ui())
        .a11y_hidden();

    let droplet = el()
        .key("act-droplet")
        .absolute(drop_x, 0.0)
        .size(drop_size, drop_size)
        .radius(drop_size * 0.5)
        .fill(if variant == ButtonVariant::Main {
            theme::main_top()
        } else {
            bg
        })
        .opacity(drop_opacity)
        .scale(drop_scale)
        .reflow_motion(theme::spring_ui())
        .scale_motion(theme::spring_ui())
        .center()
        .child(capsule_rim(
            drop_size,
            drop_size,
            drop_size * 0.5,
            top_a,
            border_a,
            scale,
        ))
        .child(icon(idle_icon, fg_hex, 15.0, scale))
        .a11y_hidden();

    let body_shadow = el()
        .key("act-body-shadow")
        .absolute(0.0, 2.0)
        .size(body_w, h)
        .radius(theme::RADIUS_CAPSULE)
        .fill(shadow_col)
        .reflow_motion(theme::spring_ui())
        .a11y_hidden();

    el().key(key_str)
        .role("button")
        .label(label_str)
        .focusable(true)
        .size(total_w, h)
        .reflow_motion(theme::spring_ui())
        .press_scale(0.955)
        .press_motion(theme::curve_press_down(), theme::spring_press_up())
        .on_pointer_move_local(move |st: &mut S, ev: PointerEvent, _tx: &mut Tx| {
            on_move(st, Some((ev.x, ev.y)));
        })
        .on_hover_change(move |st: &mut S, inside: bool, _tx: &mut Tx| {
            if !inside {
                on_leave(st, None);
            }
        })
        .on_pressing_change(on_pressing)
        .on_press(on_press)
        .child(body_shadow)
        .child(drop_shadow)
        .child(body)
        .child(droplet)
}

/// `UiSelect.qml` trigger — exact 210x34 capsule, leading icon, `chevronDown`, curved SDF rim,
/// offset `y: +2` shadow, and live pointer-tracking radial spotlight (`radial_light.frag`).
#[allow(clippy::too_many_arguments)]
pub fn ui_select_trigger<S: 'static>(
    key: impl Into<String>,
    display_text: impl Into<String>,
    leading: Option<IconName>,
    open: bool,
    spotlight_pos: Option<(f32, f32)>,
    scale: f32,
    on_spot: impl Fn(&mut S, Option<(f32, f32)>) + 'static,
    on_toggle: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let text_str = display_text.into();
    let mut inner = row()
        .key("sel-content")
        .w_full()
        .h_full()
        .pl(if leading.is_some() { 13.0 } else { 14.0 })
        .pr(11.0)
        .gap(8.0)
        .radius(theme::RADIUS_CAPSULE)
        .clip_rounded(theme::RADIUS_CAPSULE)
        .center_y();

    if let Some(ico) = leading {
        inner = inner.child(icon(ico, theme::HEX_TEXT, 16.0, scale));
    }
    inner = inner
        .child(
            text(text_str.clone())
                .font(theme::font_body_medium())
                .color(theme::text())
                .max_lines(1)
                .ellipsis("…")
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

    let trig_shadow = el()
        .key("sel-shadow")
        .absolute(0.0, 2.0)
        .size(theme::SELECT_WIDTH, theme::CONTROL_HEIGHT)
        .radius(theme::RADIUS_CAPSULE)
        .fill(theme::shadow_soft())
        .a11y_hidden();

    let on_spot_rc = std::rc::Rc::new(on_spot);
    let on_move = std::rc::Rc::clone(&on_spot_rc);
    let on_leave = std::rc::Rc::clone(&on_spot_rc);

    let trig = el()
        .key(key.into())
        .role("combobox")
        .label(text_str)
        .focusable(true)
        .size(theme::SELECT_WIDTH, theme::CONTROL_HEIGHT)
        .radius(theme::RADIUS_CAPSULE)
        .fill(if open { theme::l3() } else { theme::l2() })
        .hover_fill(theme::l3())
        .press_scale(0.955)
        .press_motion(theme::curve_press_down(), theme::spring_press_up())
        .on_pointer_move_local(move |st: &mut S, ev: PointerEvent, _tx: &mut Tx| {
            on_move(st, Some((ev.x, ev.y)));
        })
        .on_hover_change(move |st: &mut S, inside: bool, _tx: &mut Tx| {
            if !inside {
                on_leave(st, None);
            }
        })
        .on_press(on_toggle)
        .child(radial_light_slot(
            spotlight_pos,
            theme::RADIUS_CAPSULE,
            scale,
        ))
        .child(inner)
        .child(
            capsule_rim(
                theme::SELECT_WIDTH,
                theme::CONTROL_HEIGHT,
                theme::RADIUS_CAPSULE,
                0.055,
                0.022,
                scale,
            )
            .key("sel-rim"),
        );

    el().size(theme::SELECT_WIDTH, theme::CONTROL_HEIGHT)
        .child(trig_shadow)
        .child(trig)
}

/// Anchored floating Liquid Glass popup menu matching `UiSelect.qml` with a single sliding
/// 3D `UiHighlight` drop following hover and keyboard cursor (`ArrowUp/Down`, `Home/End`, `Enter`).
#[allow(clippy::too_many_arguments)]
pub fn ui_select_popup<S: 'static>(
    key: impl Into<String>,
    trigger_key: &str,
    options: &[(String, String)],
    current_value: &str,
    cursor_idx: Option<usize>,
    scale: f32,
    hair: f32,
    on_hover_opt: impl Fn(&mut S, usize) + Clone + 'static,
    on_close: impl Fn(&mut S) + 'static,
    on_pick: impl Fn(&mut S, usize) + Clone + 'static,
) -> El {
    let pop_w = theme::SELECT_WIDTH.max(232.0);
    let pop_h = options.len() as f32 * theme::CONTROL_HEIGHT + 10.0;
    let item_w = pop_w - 10.0;
    let active_idx = options
        .iter()
        .position(|(v, _)| v == current_value)
        .unwrap_or(0);
    let drop_idx = cursor_idx
        .unwrap_or(active_idx)
        .min(options.len().saturating_sub(1));
    let drop_y = 5.0 + drop_idx as f32 * theme::CONTROL_HEIGHT;

    let mut list = col()
        .key("select-list")
        .w(pop_w)
        .padding(5.0)
        .gap(0.0)
        .radius(theme::RADIUS_POPUP)
        .clip_rounded(theme::RADIUS_POPUP);
    for (i, (val, lbl)) in options.iter().enumerate() {
        let active = val == current_value;
        let pick_cb = on_pick.clone();
        let hover_cb = on_hover_opt.clone();
        let mut item = row()
            .key(format!("opt-{i}"))
            .w_full()
            .h(theme::CONTROL_HEIGHT)
            .px(12.0)
            .gap(12.0)
            .radius(theme::RADIUS_SELECT_ITEM)
            .clip_rounded(theme::RADIUS_SELECT_ITEM)
            .center_y()
            .on_hover_change(move |st: &mut S, inside: bool, _tx: &mut Tx| {
                if inside {
                    hover_cb(st, i);
                }
            })
            .on_press(move |st: &mut S| pick_cb(st, i));
        item = item.child(
            text(lbl.clone())
                .font(theme::font_body())
                .color(theme::text())
                .max_lines(1)
                .ellipsis("…")
                .grow(1.0)
                .min_w(0.0),
        );
        if active {
            item = item.child(icon(IconName::Check, theme::HEX_TEXT, 14.0, scale));
        }
        list = list.child(item);
    }

    // Single sliding 3D glass pill (`UiHighlight`) gliding between options on hover & arrows.
    let sliding_drop = el()
        .key("select-hover-drop")
        .absolute(5.0, drop_y)
        .size(item_w, theme::CONTROL_HEIGHT)
        .reflow_motion(theme::spring_ui())
        .child(select_highlight_3d(
            item_w,
            theme::CONTROL_HEIGHT,
            theme::RADIUS_SELECT_ITEM,
            scale,
        ))
        .a11y_hidden();

    let popup_card = el()
        .key(key.into())
        .size(pop_w, pop_h)
        .radius(theme::RADIUS_POPUP)
        .shadow(10.0, 22.0, theme::shadow_main())
        .anchored(trigger_key, Side::Bottom, Align::End, 8.0)
        .anchored_margin(18.0)
        .anchored_fit(trigger_key, Side::Bottom, Align::End, 8.0)
        .child(ui_glass_backdrop(
            compositor::FX_LENS_FROST,
            theme::RADIUS_POPUP,
            hair,
        ))
        .child(sliding_drop)
        .child(list)
        .child(liquid_glass_rim(pop_w, pop_h, theme::RADIUS_POPUP, scale));

    el().absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(on_close)
        .child(popup_card)
}

/// `UiSearch.qml` — clipped expanding capsule search (`200 -> 310` on focus/text), halo ring,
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
    let input_key = format!("{key_str}-input");

    let mut input_kit = k.clone();
    input_kit.c.bg_base = Color::TRANSPARENT;
    let input = TextInput::new(edit)
        .plain()
        .placeholder(placeholder)
        .on_edit(on_edit)
        .build(&input_kit)
        .key(input_key);

    let show_chip = has_text || !shortcut_hint.is_empty();
    let trail = if show_chip {
        let mut chip = el()
            .key("search-trail")
            .size(24.0, 24.0)
            .radius(12.0)
            .fill(theme::chip_bg())
            .reflow_motion(theme::spring_ui())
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

    // Pin trailing chip relative to `bar`'s animated width using `reflow_motion` so `/` stays
    // cleanly at 6px from the right border throughout the 200 -> 310 spring expansion.
    let mut bar = row()
        .key(key_str)
        .size(w, theme::FIELD_HEIGHT)
        .pl(13.0)
        .pr(if show_chip { 6.0 } else { 13.0 })
        .gap(8.0)
        .radius(theme::FIELD_HEIGHT * 0.5)
        .clip_rounded(theme::FIELD_HEIGHT * 0.5)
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
            el().key("search-icon")
                .size(15.0, 15.0)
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
        .child(
            el().key("search-input-wrap")
                .grow(1.0)
                .min_w(0.0)
                .reflow_motion(theme::spring_ui())
                .child(input),
        );

    if let Some(t) = trail {
        bar = bar.child(t);
    }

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

/// `UiField.qml` (action variant) — exact 46px long capsule with focus halo, border focus,
/// `max_len` cap, embedded spotlighted `main` button inside, and `Enter`/`Escape` support.
#[allow(clippy::too_many_arguments)]
pub fn ui_action_field<S: 'static>(
    key: impl Into<String>,
    edit: &TextEdit,
    placeholder: String,
    action_label: String,
    action_enabled: bool,
    focused: bool,
    max_len: Option<usize>,
    action_spot: Option<(f32, f32)>,
    k: &Kit,
    scale: f32,
    hair: f32,
    on_edit: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
    on_focus: impl Fn(&mut S, bool, &mut Tx) + 'static,
    on_action_spot: impl Fn(&mut S, Option<(f32, f32)>) + 'static,
    on_action: impl Fn(&mut S) + Clone + 'static,
    on_escape: impl Fn(&mut S) + 'static,
) -> El {
    let key_str = key.into();
    let on_enter = on_action.clone();
    let mut input_kit = k.clone();
    input_kit.c.bg_base = Color::TRANSPARENT;
    let mut input = TextInput::new(edit)
        .plain()
        .placeholder(placeholder)
        .on_edit(on_edit)
        .on_key_preview(move |st: &mut S, ev: &KeyEvent, _tx: &mut Tx| {
            if ev.key == Key::Enter {
                on_enter(st);
                return true;
            }
            if ev.key == Key::Escape {
                on_escape(st);
                return true;
            }
            false
        })
        .build(&input_kit)
        .key(format!("{key_str}-input"));
    if let Some(limit) = max_len {
        input = input.max_len(limit);
    }

    let mut row_el = row()
        .key(key_str.clone())
        .w_full()
        .h(theme::FIELD_ACTION_HEIGHT)
        .pl(17.0)
        .pr(6.0)
        .gap(8.0)
        .radius(theme::RADIUS_FIELD)
        .fill(if focused {
            theme::field_bg_focus()
        } else {
            theme::l2()
        })
        .border(
            hair,
            if focused {
                theme::field_border_focus()
            } else {
                theme::rim_subtle()
            },
        )
        .on_focus_within_change(on_focus)
        .center_y()
        .child(el().grow(1.0).min_w(0.0).child(input));

    if !action_label.is_empty() {
        row_el = row_el.child(ui_button_spot(
            format!("{key_str}-btn"),
            action_label,
            None,
            ButtonVariant::Main,
            action_enabled,
            action_spot,
            scale,
            on_action_spot,
            move |st: &mut S, _tx: &mut Tx| on_action(st),
        ));
    }

    el().w_full()
        .h(theme::FIELD_ACTION_HEIGHT)
        .child(
            el().key("field-halo")
                .absolute(0.0, 0.0)
                .w_full()
                .h(theme::FIELD_ACTION_HEIGHT)
                .radius(theme::RADIUS_FIELD)
                .shadow(0.0, 4.0, theme::focus_halo())
                .opacity(if focused { 1.0 } else { 0.0 })
                .a11y_hidden(),
        )
        .child(row_el)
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

/// `ShortcutControl.qml` — soft `UiButton` containing `KeyCaps` + 14px `edit` pencil SVG icon
/// + optional transient feedback label (`Atalho salvo` / `Não foi possível aplicar`),
/// plus live pointer-tracking radial spotlight (`radial_light.frag`).
#[allow(clippy::too_many_arguments)]
pub fn ui_shortcut_control_with_feedback<S: 'static>(
    key: impl Into<String>,
    labels: &[String],
    recording: bool,
    feedback: &str,
    feedback_error: bool,
    spotlight_pos: Option<(f32, f32)>,
    scale: f32,
    on_spot: impl Fn(&mut S, Option<(f32, f32)>) + 'static,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let mut inner = row().key("sc-content").gap(8.0).center_y();
    let est_w = if labels.is_empty() {
        let empty = "Sem Atalho";
        inner = inner.child(
            text(empty)
                .font(theme::font_small_medium())
                .color(theme::text_muted()),
        );
        (inter_text_width(empty, 12.0, false) + 8.0 + 14.0 + 24.0).ceil()
    } else {
        inner = inner.child(ui_keycaps(labels, false));
        let caps_w: f32 = labels
            .iter()
            .map(|l| inter_text_width(l, 12.0, false) + 22.0)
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

    let sc_shadow = el()
        .key("sc-shadow")
        .absolute(0.0, 2.0)
        .size(est_w, theme::CONTROL_HEIGHT)
        .radius(theme::RADIUS_CAPSULE)
        .fill(theme::shadow_soft())
        .a11y_hidden();

    let on_spot_rc = std::rc::Rc::new(on_spot);
    let on_move = std::rc::Rc::clone(&on_spot_rc);
    let on_leave = std::rc::Rc::clone(&on_spot_rc);

    let btn = el()
        .size(est_w, theme::CONTROL_HEIGHT)
        .child(sc_shadow)
        .child(
            el().key(key.into())
                .role("button")
                .label("Editar atalho")
                .focusable(true)
                .size(est_w, theme::CONTROL_HEIGHT)
                .radius(theme::RADIUS_CAPSULE)
                .fill(if recording { theme::l3() } else { theme::l2() })
                .hover_fill(theme::l3())
                .press_scale(0.955)
                .press_motion(theme::curve_press_down(), theme::spring_press_up())
                .center()
                .on_pointer_move_local(move |st: &mut S, ev: PointerEvent, _tx: &mut Tx| {
                    on_move(st, Some((ev.x, ev.y)));
                })
                .on_hover_change(move |st: &mut S, inside: bool, _tx: &mut Tx| {
                    if !inside {
                        on_leave(st, None);
                    }
                })
                .on_press(on_press)
                .child(radial_light_slot(
                    spotlight_pos,
                    theme::RADIUS_CAPSULE,
                    scale,
                ))
                .child(inner)
                .child(
                    capsule_rim(
                        est_w,
                        theme::CONTROL_HEIGHT,
                        theme::RADIUS_CAPSULE,
                        0.055,
                        0.022,
                        scale,
                    )
                    .key("sc-rim"),
                ),
        );

    if feedback.is_empty() {
        btn
    } else {
        row()
            .gap(8.0)
            .center_y()
            .child(
                text(feedback)
                    .font(theme::font_small())
                    .color(if feedback_error {
                        theme::danger_text()
                    } else {
                        theme::text_muted()
                    }),
            )
            .child(btn)
    }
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
            0.055,
            0.022,
            theme::font_body_medium(),
        ),
        ButtonVariant::Main => (
            theme::main_top(),
            theme::main_text(),
            0.10,
            0.032,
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

    let shadow_layer = el()
        .absolute(0.0, 2.0)
        .size(btn_w, theme::CONTROL_HEIGHT)
        .radius(theme::RADIUS_CAPSULE)
        .fill(if variant == ButtonVariant::Main {
            theme::shadow_main()
        } else {
            theme::shadow_soft()
        })
        .a11y_hidden();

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
    el().size(btn_w, theme::CONTROL_HEIGHT)
        .child(shadow_layer)
        .child(btn)
}

/// Variant of `ui_button` whose press handler receives `&mut Tx` (e.g. shortcut inhibit control)
/// with live pointer-tracking radial spotlight (`radial_light.frag`).
#[allow(clippy::too_many_arguments)]
pub fn ui_button_tx_spot<S: 'static>(
    key: impl Into<String>,
    label: impl Into<String>,
    variant: ButtonVariant,
    enabled: bool,
    spotlight_pos: Option<(f32, f32)>,
    scale: f32,
    on_spot: impl Fn(&mut S, Option<(f32, f32)>) + 'static,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    ui_button_spot(
        key,
        label,
        None,
        variant,
        enabled,
        spotlight_pos,
        scale,
        on_spot,
        on_press,
    )
}

/// Anchored floating Liquid Glass shortcut recorder popover matching `ShortcutControl.qml`
/// and `liquidglass.onemorethink.dev/docs` (optical Fresnel rim, dark outer hairline, squircle).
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
    measured_size: (f32, f32),
    cancel_spot: Option<(f32, f32)>,
    save_spot: Option<(f32, f32)>,
    scale: f32,
    hair: f32,
    on_cancel_spot: impl Fn(&mut S, Option<(f32, f32)>) + 'static,
    on_save_spot: impl Fn(&mut S, Option<(f32, f32)>) + 'static,
    on_layout: impl Fn(&mut S, [f32; 4]) + 'static,
    on_backdrop: impl Fn(&mut S, &mut Tx) + 'static,
    on_cancel: impl Fn(&mut S, &mut Tx) + 'static,
    on_save: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let cancel_w = (inter_text_width(&cancel_label, 13.0, false) + 30.0).ceil();
    let save_w = (inter_text_width(&save_label, 13.0, true) + 30.0).ceil();
    let pop_w = 280.0_f32.max(cancel_w + 8.0 + save_w + 36.0);
    let est_h = if status_message.is_some() {
        162.0
    } else {
        136.0
    };
    let rim_h = if (measured_size.0 - pop_w).abs() < 2.0 && measured_size.1 > 80.0 {
        measured_size.1
    } else {
        est_h
    };
    let well_border = if status_is_error && !captured_labels.is_empty() {
        theme::danger_border()
    } else {
        theme::well_border()
    };
    let well_content = if captured_labels.is_empty() {
        text(waiting_label)
            .font(theme::font_body())
            .color(theme::text_muted())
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
            text(msg)
                .font(theme::font_small())
                .color(if status_is_error {
                    theme::danger_text()
                } else {
                    theme::text_muted()
                })
                .w_full()
                .wrap()
                .align(Align::Center),
        );
    }

    content = content.child(
        row()
            .w_full()
            .gap(8.0)
            .center()
            .child(ui_button_tx_spot(
                "shortcut-cancel",
                cancel_label,
                ButtonVariant::Soft,
                true,
                cancel_spot,
                scale,
                on_cancel_spot,
                on_cancel,
            ))
            .child(ui_button_tx_spot(
                "shortcut-save",
                save_label,
                ButtonVariant::Main,
                can_save,
                save_spot,
                scale,
                on_save_spot,
                on_save,
            )),
    );

    let popover = el()
        .key("shortcut-popover")
        .w(pop_w)
        .radius(theme::RADIUS_POPUP)
        .shadow(10.0, 22.0, theme::shadow_main())
        .anchored(trigger_key, Side::Bottom, Align::End, 8.0)
        .anchored_margin(18.0)
        .on_layout(on_layout)
        .child(ui_glass_backdrop(
            compositor::FX_LENS_FROST,
            theme::RADIUS_POPUP,
            hair,
        ))
        .child(content)
        .child(liquid_glass_rim(pop_w, rim_h, theme::RADIUS_POPUP, scale));

    el().absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(on_backdrop)
        .child(popover)
}

/// Reusable floating Liquid Glass confirmation modal (`UiConfirm.qml`) with optical 3D rim.
#[allow(clippy::too_many_arguments)]
pub fn ui_confirm_dialog<S: 'static>(
    key: impl Into<String>,
    title: String,
    body: String,
    cancel_key: &'static str,
    confirm_key: &'static str,
    cancel_label: String,
    confirm_label: String,
    window_width: f32,
    measured_size: (f32, f32),
    cancel_spot: Option<(f32, f32)>,
    confirm_spot: Option<(f32, f32)>,
    scale: f32,
    hair: f32,
    on_cancel_spot: impl Fn(&mut S, Option<(f32, f32)>) + 'static,
    on_confirm_spot: impl Fn(&mut S, Option<(f32, f32)>) + 'static,
    on_layout: impl Fn(&mut S, [f32; 4]) + 'static,
    on_cancel: impl Fn(&mut S) + 'static,
    on_confirm: impl Fn(&mut S) + 'static,
) -> El {
    let dialog_w = (window_width - 48.0).clamp(260.0, 360.0);
    let rim_h = if (measured_size.0 - dialog_w).abs() < 2.0 && measured_size.1 > 90.0 {
        measured_size.1
    } else {
        164.0
    };
    let dialog_box = el()
        .key("confirm-dialog-box")
        .w(dialog_w)
        .radius(theme::RADIUS_POPUP)
        .shadow(10.0, 24.0, theme::shadow_main())
        .on_layout(on_layout)
        .child(ui_glass_backdrop(
            compositor::FX_LENS_FROST,
            theme::RADIUS_POPUP,
            hair,
        ))
        .child(
            col()
                .w(dialog_w)
                .padding(20.0)
                .gap(12.0)
                .child(
                    text(title)
                        .font(theme::font_title())
                        .color(theme::text())
                        .w_full()
                        .wrap(),
                )
                .child(
                    text(body)
                        .font(theme::font_body())
                        .color(theme::text_muted())
                        .w_full()
                        .wrap(),
                )
                .child(
                    row()
                        .w_full()
                        .pt(6.0)
                        .gap(8.0)
                        .child(el().grow(1.0))
                        .child(ui_button_tx_spot(
                            cancel_key,
                            cancel_label,
                            ButtonVariant::Soft,
                            true,
                            cancel_spot,
                            scale,
                            on_cancel_spot,
                            move |st: &mut S, _tx: &mut Tx| on_cancel(st),
                        ))
                        .child(ui_button_tx_spot(
                            confirm_key,
                            confirm_label,
                            ButtonVariant::Danger,
                            true,
                            confirm_spot,
                            scale,
                            on_confirm_spot,
                            move |st: &mut S, _tx: &mut Tx| on_confirm(st),
                        )),
                ),
        )
        .child(liquid_glass_rim(
            dialog_w,
            rim_h,
            theme::RADIUS_POPUP,
            scale,
        ));

    el().key(key.into())
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(theme::backdrop_dim())
        .center()
        .child(dialog_box)
}

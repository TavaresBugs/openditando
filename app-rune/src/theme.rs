//! Exact visual tokens from `app/ui/Theme.qml`, converted sRGB -> linear for Rune.

use rune::{Color, Curve, Easing, Spring, TextStyle};
use rune_kit::Kit;

// Raw sRGB hex values kept alongside linear `Color` helpers for SVG icon rasterization.
pub const HEX_TEXT: u32 = 0xededf0;
pub const HEX_TEXT_MUTED: u32 = 0x94949c;
pub const HEX_TEXT_FAINT: u32 = 0x63636b;
pub const HEX_ACCENT: u32 = 0xc6613f;
pub const HEX_ACCENT_INK: u32 = 0xe59a7f;
pub const HEX_MAIN_TEXT: u32 = 0xfbeee8;
pub const HEX_DANGER_TEXT: u32 = 0xf39a90;

// Surfaces & lines (Theme.qml L37-L59)
pub fn bg() -> Color {
    Color::srgb(0x0d0d0f)
}
pub fn page_bg() -> Color {
    Color::WHITE.alpha(0.022)
}
pub fn page_border() -> Color {
    Color::WHITE.alpha(0.045)
}
pub fn l1() -> Color {
    Color::WHITE.alpha(0.036)
}
pub fn l2() -> Color {
    Color::WHITE.alpha(0.075)
}
pub fn l3() -> Color {
    Color::WHITE.alpha(0.115)
}
pub fn line() -> Color {
    Color::WHITE.alpha(0.065)
}
pub fn rim_top() -> Color {
    Color::WHITE.alpha(0.11)
}
pub fn rim_subtle() -> Color {
    Color::WHITE.alpha(0.06)
}
pub fn rim_button_top() -> Color {
    Color::WHITE.alpha(0.14)
}

// Text (Theme.qml L56-L58)
pub fn text() -> Color {
    Color::srgb(HEX_TEXT)
}
pub fn text_muted() -> Color {
    Color::srgb(HEX_TEXT_MUTED)
}
pub fn text_faint() -> Color {
    Color::srgb(HEX_TEXT_FAINT)
}

// Accent (Theme.qml L61-L65)
pub fn accent() -> Color {
    Color::srgb(HEX_ACCENT)
}
pub fn accent_ink() -> Color {
    Color::srgb(HEX_ACCENT_INK)
}
pub fn accent_soft_bg() -> Color {
    accent().alpha(0.16)
}
pub fn accent_border() -> Color {
    accent().alpha(0.40)
}

// Main button (Theme.qml L68-L74)
pub fn main_top() -> Color {
    Color::srgb(0x78422f)
}
pub fn main_bottom() -> Color {
    Color::srgb(0x673727)
}
pub fn main_hover_top() -> Color {
    Color::srgb(0x874b36)
}
pub fn main_hover_bottom() -> Color {
    Color::srgb(0x743f2d)
}
pub fn main_text() -> Color {
    Color::srgb(HEX_MAIN_TEXT)
}
pub fn main_top_edge() -> Color {
    Color::WHITE.alpha(0.18)
}

// Focus & field interaction tokens (Theme.qml L86-L106)
pub fn focus_ring() -> Color {
    Color::WHITE.alpha(0.40)
}
pub fn focus_halo() -> Color {
    Color::WHITE.alpha(0.045)
}
pub fn field_bg_focus() -> Color {
    Color::WHITE.alpha(0.095)
}
pub fn field_bg_hover() -> Color {
    Color::WHITE.alpha(0.10)
}
pub fn field_border_focus() -> Color {
    Color::WHITE.alpha(0.20)
}
pub fn chip_bg() -> Color {
    Color::WHITE.alpha(0.055)
}
pub fn chip_bg_hover() -> Color {
    Color::WHITE.alpha(0.14)
}
pub fn select_hover_bg() -> Color {
    Color::WHITE.alpha(0.12)
}

// Danger (Theme.qml L77-L83)
pub fn danger_text() -> Color {
    Color::srgb(HEX_DANGER_TEXT)
}
pub fn danger_bg() -> Color {
    Color::srgb(0xe25446).alpha(0.16)
}
pub fn danger_border() -> Color {
    Color::srgb(0xe25446).alpha(0.35)
}

// Control surfaces & shadows (Theme.qml L86-L106)
pub fn key_cap_bg() -> Color {
    Color::WHITE.alpha(0.10)
}
pub fn key_cap_bg_large() -> Color {
    Color::WHITE.alpha(0.12)
}
pub fn well_bg() -> Color {
    Color::BLACK.alpha(0.28)
}
pub fn well_border() -> Color {
    Color::WHITE.alpha(0.07)
}
pub fn segment_active_bg() -> Color {
    Color::WHITE.alpha(0.15)
}
pub fn segment_top_edge() -> Color {
    Color::WHITE.alpha(0.20)
}
pub fn shadow_soft() -> Color {
    Color::BLACK.alpha(0.25)
}
pub fn shadow_main() -> Color {
    Color::BLACK.alpha(0.40)
}
pub fn shadow_thumb() -> Color {
    Color::BLACK.alpha(0.35)
}
pub fn backdrop_dim() -> Color {
    Color::BLACK.alpha(0.46)
}
pub fn float_tint() -> Color {
    Color::srgb(0x26262a)
}

// Geometry (Theme.qml L128-L150)
pub const CONTROL_HEIGHT: f32 = 34.0;
pub const CONTROL_HEIGHT_COMPACT: f32 = 30.0;
pub const ICON_BUTTON_SIZE: f32 = 32.0;
pub const FIELD_HEIGHT: f32 = 36.0;
pub const FIELD_ACTION_HEIGHT: f32 = 46.0;
pub const ROW_HEIGHT: f32 = 58.0;
pub const ROW_HEIGHT_COMPACT: f32 = 50.0;
pub const ROW_PAD_X: f32 = 16.0;
pub const SELECT_WIDTH: f32 = 210.0;
pub const SIDEBAR_WIDTH: f32 = 188.0;
pub const SIDEBAR_WIDTH_COMPACT: f32 = 58.0;
pub const COMPACT_BREAKPOINT: f32 = 760.0;

pub const RADIUS_CARD: f32 = 16.0;
pub const RADIUS_PANEL: f32 = 12.0;
pub const RADIUS_SMALL: f32 = 12.0;
pub const RADIUS_ROW: f32 = 14.0;
pub const RADIUS_CAPSULE: f32 = 17.0;
pub const RADIUS_POPUP: f32 = 18.0;
pub const RADIUS_FIELD: f32 = 23.0;
pub const RADIUS_CHIP: f32 = 7.0;
pub const RADIUS_CHIP_LARGE: f32 = 9.0;
pub const RADIUS_SEGMENT: f32 = 14.0;
pub const RADIUS_SELECT_ITEM: f32 = 13.0;

/// Exact spring curve from `Theme.qml`: `mola(t) = 1 - exp(-6.2 * t) * cos(7.2 * t)`.
pub fn mola(t: f32) -> f32 {
    if t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else {
        1.0 - (-6.2 * t).exp() * (7.2 * t).cos()
    }
}

pub fn ease_out() -> Easing {
    Easing::cubic(0.22, 1.0, 0.36, 1.0)
}

pub fn spring_ui() -> Spring {
    Spring::new(0.28, 0.14)
}

/// Snappy critically-damped spring for `UiSearch` expand/collapse (`200ms`, zero sluggishness).
pub fn spring_search() -> Spring {
    Spring::new(0.20, 0.06)
}

/// Ultra-responsive critically-damped spring for Heatmap tooltip tracking (`100ms`, 0 overshoot).
pub fn spring_tip() -> Spring {
    Spring::new(0.10, 0.0)
}

/// Crisp hover pop for Heatmap cells (`80ms`, 0 overshoot).
pub fn spring_cell() -> Spring {
    Spring::new(0.08, 0.0)
}

pub fn spring_segment() -> Spring {
    Spring::new(0.32, 0.18)
}

pub fn spring_press_up() -> Spring {
    Spring::new(0.28, 0.22)
}

pub fn curve_press_down() -> Curve {
    Curve::tween(0.09, Easing::EASE_OUT)
}

pub fn curve_color() -> Curve {
    Curve::tween(0.18, ease_out())
}

pub fn curve_chevron() -> Curve {
    Curve::tween(0.32, ease_out())
}

// Typography scale (Theme.qml L119-L125)
pub fn font_caption() -> TextStyle {
    TextStyle::new(11.0, 400.0)
}
pub fn font_small() -> TextStyle {
    TextStyle::new(12.0, 400.0)
}
pub fn font_small_medium() -> TextStyle {
    TextStyle::new(12.0, 500.0)
}
pub fn font_body() -> TextStyle {
    TextStyle::new(13.0, 400.0)
}
pub fn font_body_medium() -> TextStyle {
    TextStyle::new(13.0, 500.0)
}
pub fn font_body_semibold() -> TextStyle {
    TextStyle::new(13.0, 600.0)
}
pub fn font_subtitle() -> TextStyle {
    TextStyle::new(14.0, 600.0)
}
pub fn font_title() -> TextStyle {
    TextStyle::new(15.0, 600.0)
}
pub fn font_heading() -> TextStyle {
    TextStyle::new(21.0, 600.0)
}
pub fn font_hero() -> TextStyle {
    TextStyle::new(32.0, 600.0).tracking(-1.1)
}

// Backwards-compatible aliases used by pages not yet upgraded to controls.rs
pub fn font_brand() -> TextStyle {
    font_subtitle()
}
pub fn font_section() -> TextStyle {
    font_small_medium()
}
pub fn font_nav() -> TextStyle {
    font_body_medium()
}
pub fn font_desc() -> TextStyle {
    font_small()
}
pub fn font_cap() -> TextStyle {
    font_small_medium()
}
pub fn font_stat_value() -> TextStyle {
    font_heading()
}
pub fn font_stat_label() -> TextStyle {
    font_small()
}

pub fn make_kit() -> Kit {
    let mut k = Kit::neutral(true).with_fill_fields(true);
    k.c.bg_base = bg();
    k.c.bg_accent = accent();
    k.c.border_focus = accent();
    k.c.text_base = text();
    k.c.text_muted = text_muted();
    k.c.text_faint = text_faint();
    // Match `UiField.qml:138,151` and `UiSearch.qml:78,86` (`fontSubtitle: 14px`).
    k.ty.ui_compact = font_subtitle();
    k
}

//! Literal port of `app/ui/BrandLogo.qml` (transparent mark for sidebar / in-app UI).
//!
//! IMPORTANT: Do NOT use `app/share/openditando.svg` here — that file is the rounded-square
//! launcher/window icon with dark gradient background. `BrandLogo.qml` is the bare mark on a
//! fixed `130x130` coordinate grid.

use rune::{El, Pixels, SvgRasterOptions};

/// Builds the exact SVG string matching `app/ui/BrandLogo.qml` (grid `130x130`).
pub fn brand_logo_svg(color_hex: u32, wave_hex: u32, small: bool, raster_px: u32) -> String {
    let fg = format!("#{:06x}", color_hex & 0x00ff_ffff);
    let wave = format!("#{:06x}", wave_hex & 0x00ff_ffff);
    let weight = if small { 8.0 } else { 5.6 };
    let bar_w = if small { 8.0 } else { 5.6 - 1.0 };
    let bar_step = if small { 14.4 } else { 8.8 };
    let heights: &[f32] = if small {
        &[16.0, 35.0, 16.0]
    } else {
        &[7.0, 21.0, 35.0, 21.0, 7.0]
    };
    let mid = (heights.len() - 1) as f32 / 2.0;

    let mut bars = String::new();
    for (i, &h) in heights.iter().enumerate() {
        let x = 100.6 + (i as f32 - mid) * bar_step - bar_w / 2.0;
        let y = 25.5 - h / 2.0;
        let r = bar_w / 2.0;
        bars.push_str(&format!(
            "<rect x='{x:.2}' y='{y:.2}' width='{bar_w:.2}' height='{h:.2}' rx='{r:.2}' fill='{wave}'/>"
        ));
    }

    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 130 130' width='{raster_px}' height='{raster_px}' fill='none'>\
         <path d='M73 18H36C21 18 14 26 14 41V78C14 88 17 94 22 98L16 113L39 102H82C97 102 104 94 104 79V49' stroke='{fg}' stroke-width='{weight}' stroke-linecap='round' stroke-linejoin='round'/>\
         <path d='M41.5 56V58A17.5 17.5 0 0 0 76.5 58V56M59 75.5V86M49 86H69' stroke='{fg}' stroke-width='{weight}' stroke-linecap='round'/>\
         <rect x='49' y='32' width='20' height='36' rx='10' fill='{fg}'/>\
         {bars}\
         </svg>"
    )
}

pub fn load_brand_logo(color_hex: u32, wave_hex: u32, small: bool, raster_px: u32) -> Pixels {
    let px = Pixels::new();
    let svg = brand_logo_svg(color_hex, wave_hex, small, raster_px);
    if let Ok((w, h, rgba)) =
        rune::svg_rgba_with_options(svg.as_bytes(), &SvgRasterOptions::new(raster_px))
    {
        px.replace(w, h, rgba);
    }
    px
}

pub fn brand_logo(pixels: &Pixels, size_pt: f32, active: bool) -> El {
    let mut e = rune::el()
        .size(size_pt, size_pt)
        .pixels(pixels)
        .a11y_hidden();
    if !active {
        e = e.opacity(0.45);
    }
    e
}

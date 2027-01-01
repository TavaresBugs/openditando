//! Exact port of `app/ui/Icon.qml` — all 18 crisp 1.6-stroke outline SVG icons.
//!
//! Rasterized via `rune::svg_rgba_with_options` at 2x/retina size and cached by
//! `(name, rgb_hex, pixel_size)` so repeated renders never re-rasterize.

use std::cell::RefCell;
use std::collections::HashMap;

use rune::{Pixels, SvgRasterOptions};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconName {
    Home,
    Words,
    Models,
    Languages,
    Settings,
    Mic,
    Search,
    Copy,
    Trash,
    Check,
    ChevronDown,
    ChevronRight,
    Download,
    Plus,
    Close,
    Minimize,
    Maximize,
    Edit,
    Pause,
    Play,
}

impl IconName {
    /// Verbatim SVG path geometry from `app/ui/Icon.qml` (viewBox `0 0 24 24`).
    fn paths(self) -> &'static str {
        match self {
            Self::Home => {
                "<path d='M3 10.5L12 3l9 7.5'/><path d='M5 9.5V20a1 1 0 0 0 1 1h4.5v-6h3v6H18a1 1 0 0 0 1-1V9.5'/>"
            }
            Self::Words => {
                "<path d='M4 4.5h16'/><path d='M4 10.5h12'/><path d='M4 16.5h8'/><path d='M17 13.5l3 3-3 3'/>"
            }
            Self::Models => {
                "<rect x='4' y='4' width='16' height='16' rx='3'/><rect x='9' y='9' width='6' height='6' rx='1'/><path d='M9 2v2M15 2v2M9 20v2M15 20v2M2 9h2M2 15h2M20 9h2M20 15h2'/>"
            }
            Self::Languages => {
                "<circle cx='12' cy='12' r='9'/><path d='M3 12h18'/><path d='M12 3a14 14 0 0 1 3.5 9A14 14 0 0 1 12 21a14 14 0 0 1-3.5-9A14 14 0 0 1 12 3z'/>"
            }
            Self::Settings => {
                "<circle cx='12' cy='12' r='3'/><path d='M19.4 15a1.6 1.6 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.6 1.6 0 0 0-1.8-.3 1.6 1.6 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.6 1.6 0 0 0-1-1.5 1.6 1.6 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.6 1.6 0 0 0 .3-1.8 1.6 1.6 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.6 1.6 0 0 0 1.5-1 1.6 1.6 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.6 1.6 0 0 0 1.8.3H9a1.6 1.6 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.6 1.6 0 0 0 1 1.5 1.6 1.6 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.6 1.6 0 0 0-.3 1.8V9a1.6 1.6 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.6 1.6 0 0 0-1.5 1z'/>"
            }
            Self::Mic => {
                "<rect x='9' y='3' width='6' height='11' rx='3'/><path d='M5 11a7 7 0 0 0 14 0'/><path d='M12 18v3'/><path d='M8.5 21h7'/>"
            }
            Self::Search => "<circle cx='11' cy='11' r='7'/><path d='M20 20l-4.2-4.2'/>",
            Self::Copy => {
                "<rect x='9' y='9' width='11' height='11' rx='2'/><path d='M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1'/>"
            }
            Self::Trash => {
                "<path d='M4 7h16'/><path d='M10 11v6'/><path d='M14 11v6'/><path d='M6 7l1 13a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-13'/><path d='M9 7V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v3'/>"
            }
            Self::Check => "<path d='M5 12.5l4.5 4.5L19 7.5'/>",
            Self::ChevronDown => "<path d='M6 9l6 6 6-6'/>",
            Self::ChevronRight => "<path d='M9 6l6 6-6 6'/>",
            Self::Download => {
                "<path d='M12 4.5v11'/><path d='M7.5 12L12 16.5l4.5-4.5'/><path d='M4 19.5h16'/>"
            }
            Self::Plus => "<path d='M12 5v14'/><path d='M5 12h14'/>",
            Self::Close => "<path d='M6 6l12 12'/><path d='M18 6L6 18'/>",
            Self::Minimize => "<path d='M6 12h12'/>",
            Self::Maximize => "<rect x='5.5' y='5.5' width='13' height='13' rx='2'/>",
            Self::Edit => "<path d='M16.5 4.5l3 3L8 19l-4 1 1-4L16.5 4.5z'/>",
            Self::Pause => "<path d='M9 6v12'/><path d='M15 6v12'/>",
            Self::Play => "<path d='M8 5.5l10 6.5-10 6.5z'/>",
        }
    }
}

thread_local! {
    static ICON_CACHE: RefCell<HashMap<(IconName, u32, u32), Pixels>> = RefCell::new(HashMap::new());
}

/// Returns a cached `Pixels` rasterization of `name` tinted to exact sRGB hex `rgb_hex`.
pub fn icon_pixels(name: IconName, rgb_hex: u32, raster_px: u32) -> Pixels {
    let key = (name, rgb_hex & 0x00ff_ffff, raster_px);
    ICON_CACHE.with(|cache| {
        if let Some(px) = cache.borrow().get(&key) {
            return px.clone();
        }
        let r = (rgb_hex >> 16) & 0xff;
        let g = (rgb_hex >> 8) & 0xff;
        let b = rgb_hex & 0xff;
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' width='{raster_px}' height='{raster_px}' fill='none' stroke='rgb({r},{g},{b})' stroke-width='1.6' stroke-linecap='round' stroke-linejoin='round'>{}</svg>",
            name.paths()
        );
        let px = Pixels::new();
        if let Ok((w, h, rgba)) = rune::svg_rgba_with_options(svg.as_bytes(), &SvgRasterOptions::new(raster_px)) {
            px.replace(w, h, rgba);
        }
        cache.borrow_mut().insert(key, px.clone());
        px
    })
}

pub fn icon(name: IconName, rgb_hex: u32, size_pt: f32, scale: f32) -> rune::El {
    let raster_px = (size_pt * scale.max(1.0) * 2.0).ceil().max(32.0) as u32;
    let px = icon_pixels(name, rgb_hex, raster_px);
    rune::el().size(size_pt, size_pt).pixels(&px).a11y_hidden()
}

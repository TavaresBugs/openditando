//! Shared UI primitives mirroring `app/ui/SectionTitle.qml`, `UiCard.qml`, `UiSetting.qml`,
//! `KeyCaps.qml`, `Badge`, and single-bitmap full-width `Heatmap.qml`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use rune::{El, Pixels, SvgRasterOptions, col, el, text};

use crate::logic::YearHeatmap;
use crate::theme;

thread_local! {
    static HEATMAP_CACHE: RefCell<HashMap<(u32, u32, u64), Pixels>> = RefCell::new(HashMap::new());
}

pub fn heading(title: &str) -> El {
    text(title).font(theme::font_heading()).color(theme::text())
}

pub fn section_title(title: &str) -> El {
    text(title)
        .font(theme::font_section())
        .color(theme::text_faint())
        .ml(4.0)
}

pub fn card(rows: Vec<El>, hair: f32) -> El {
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

pub fn section_card(title: &str, rows: Vec<El>, hair: f32) -> El {
    col()
        .w_full()
        .gap(8.0)
        .child(section_title(title))
        .child(card(rows, hair))
}

pub fn empty_state(message: &str, _hair: f32) -> El {
    col()
        .w_full()
        .py(36.0)
        .px(20.0)
        .radius(theme::RADIUS_CARD)
        .fill(theme::l1())
        .center()
        .child(
            text(message)
                .font(theme::font_body())
                .color(theme::text_muted()),
        )
}

/// Full-width 53x7 year heatmap mirroring `app/ui/Heatmap.qml`:
/// Rasterizes all 371 cells into **1 cached `Pixels` bitmap** (just like Qt's single GPU
/// `ShaderEffect` over a 53x7 PGM texture), avoiding 371 layout nodes in Rune.
pub fn heatmap_view(hm: &YearHeatmap, available_width: f32, scale: f32) -> El {
    let weeks = hm.weeks.max(1);
    let cell_gap = 3.0f32;
    let width = available_width.max(240.0);
    let raw_cell = ((width - cell_gap * (weeks - 1) as f32) / weeks as f32).max(4.0);
    let cell_size = raw_cell.floor().max(4.0);
    let col_step = if weeks > 1 {
        (width - cell_size) / (weeks - 1) as f32
    } else {
        cell_size + cell_gap
    };
    let row_step = cell_size + cell_gap;
    let grid_w = ((weeks - 1) as f32 * col_step + cell_size).round();
    let grid_h = 6.0 * row_step + cell_size;
    let month_row_h = 20.0f32;
    let cell_r = (cell_size * 0.28).round().max(2.0);

    let mut months_row = el().size(grid_w, month_row_h);
    for m in &hm.months {
        months_row = months_row.child(
            text(&m.label)
                .font(theme::font_caption())
                .color(theme::text_faint())
                .absolute((m.col as f32 * col_step).round().min(grid_w - 22.0), 0.0),
        );
    }

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    weeks.hash(&mut hasher);
    for cell in &hm.cells {
        cell.future.hash(&mut hasher);
        cell.level.hash(&mut hasher);
    }
    let cells_hash = hasher.finish();
    let sc_key = (scale.max(1.0) * 100.0).round() as u32;
    let key = (grid_w as u32, sc_key, cells_hash);

    let px = HEATMAP_CACHE.with(|cache| {
        if let Some(found) = cache.borrow().get(&key) {
            return found.clone();
        }
        let sc = scale.max(1.0);
        let rw = (grid_w * sc).round() as u32;
        let rh = (grid_h * sc).round() as u32;
        let mut svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {grid_w:.1} {grid_h:.1}' width='{rw}' height='{rh}'>"
        );
        for cell in &hm.cells {
            if cell.future {
                continue;
            }
            let (fill, opacity) = match cell.level {
                0 => ("#ffffff", 0.05),
                1 => ("#c6613f", 0.28),
                2 => ("#c6613f", 0.50),
                3 => ("#c6613f", 0.75),
                _ => ("#c6613f", 1.00),
            };
            let cx = (cell.col as f32 * col_step).round();
            let cy = cell.row as f32 * row_step;
            svg.push_str(&format!(
                "<rect x='{cx:.0}' y='{cy:.0}' width='{cell_size:.0}' height='{cell_size:.0}' rx='{cell_r:.0}' fill='{fill}' fill-opacity='{opacity:.2}'/>"
            ));
        }
        svg.push_str("</svg>");
        let out = Pixels::new();
        if let Ok((ow, oh, rgba)) =
            rune::svg_rgba_with_options(svg.as_bytes(), &SvgRasterOptions::new(rw.max(rh)))
        {
            out.replace(ow, oh, rgba);
        }
        // Keep cache tiny across live window resizes.
        let mut map = cache.borrow_mut();
        if map.len() > 8 {
            map.clear();
        }
        map.insert(key, out.clone());
        out
    });

    col()
        .w_full()
        .child(months_row)
        .child(el().size(grid_w, grid_h).pixels(&px).a11y_hidden())
}

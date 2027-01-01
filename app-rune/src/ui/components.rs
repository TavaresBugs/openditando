//! Shared UI primitives mirroring `app/ui/SectionTitle.qml`, `UiCard.qml`, `UiSetting.qml`,
//! `KeyCaps.qml`, `Badge`, and interactive single-bitmap full-width `Heatmap.qml` with `UiTip`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use rune::{Color, El, Pixels, PointerEvent, SvgRasterOptions, Tx, col, el, text};

use crate::logic::{self, YearHeatmap};
use crate::theme;
use crate::ui::controls;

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

fn level_color(level: u8) -> Color {
    match level {
        0 => Color::WHITE.alpha(0.09),
        1 => theme::accent().alpha(0.28),
        2 => theme::accent().alpha(0.50),
        3 => theme::accent().alpha(0.75),
        _ => theme::accent(),
    }
}

/// Interactive full-width 53x7 year heatmap mirroring `app/ui/Heatmap.qml`:
/// - Rasterizes all 371 cells into **1 cached `Pixels` bitmap** (0 layout nodes per cell).
/// - Tracks hover via `.on_pointer_move_local` to draw **1 popped hover cell** (`1.28x`) and
///   a floating Liquid Glass `UiTip` tooltip balloon with date + dictations + words.
#[allow(clippy::too_many_arguments)]
pub fn heatmap_view<S: 'static>(
    hm: &YearHeatmap,
    available_width: f32,
    hovered_idx: Option<usize>,
    last_idx: Option<usize>,
    now_ms: i64,
    scale: f32,
    hair: f32,
    t: &dyn Fn(&str) -> String,
    fmt_int: &dyn Fn(f64) -> String,
    on_hover: impl Fn(&mut S, Option<usize>) + Clone + 'static,
) -> El {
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
        let mut map = cache.borrow_mut();
        if map.len() > 8 {
            map.clear();
        }
        map.insert(key, out.clone());
        out
    });

    // Future cell mask stored compactly for pointer hit-testing without cloning full cells.
    let futures: Vec<bool> = hm.cells.iter().map(|c| c.future).collect();
    let on_hover_leave = on_hover.clone();
    // Use `last_idx` as the anchor while fading out so the tooltip never clears to an empty
    // box or flies back toward (0, 0) on mouse leave.
    let active_cell = hovered_idx
        .and_then(|idx| hm.cells.get(idx))
        .filter(|c| !c.future);
    let tip_cell = active_cell.or_else(|| {
        last_idx
            .and_then(|idx| hm.cells.get(idx))
            .filter(|c| !c.future)
    });
    let tip_visible = active_cell.is_some();

    let (hover_cx, hover_cy, hover_level, hover_shown) = match tip_cell {
        Some(cell) => (
            (cell.col as f32 * col_step).round(),
            cell.row as f32 * row_step,
            cell.level,
            active_cell.is_some(),
        ),
        None => (0.0, 0.0, 0, false),
    };

    let (tip_text, tip_x, tip_y, tip_shown) = match tip_cell {
        Some(cell) => {
            let txt = logic::format_day_tooltip(cell, now_ms, t, fmt_int);
            let tip_w = (controls::inter_text_width(&txt, 12.0, false) + 34.0)
                .max(80.0)
                .ceil();
            let tip_h = 28.0f32;
            let cx = (cell.col as f32 * col_step).round();
            let cy = cell.row as f32 * row_step;
            let tx_pos = (cx + cell_size * 0.5 - tip_w * 0.5)
                .clamp(0.0, (grid_w - tip_w).max(0.0))
                .round();
            let ty_abs = month_row_h + cy;
            let ty_pos = if ty_abs - tip_h - 10.0 >= 0.0 {
                (ty_abs - tip_h - 10.0).round()
            } else {
                (ty_abs + cell_size + 10.0).round()
            };
            let show_txt = tip_visible && !txt.is_empty();
            (txt, tx_pos, ty_pos, show_txt)
        }
        None => (String::new(), 0.0, 0.0, false),
    };

    let cells_area = el()
        .key("heatmap-cells")
        .size(grid_w, grid_h)
        .on_pointer_move_local(move |st: &mut S, ev: PointerEvent, _tx: &mut Tx| {
            let c = (ev.x / col_step).floor() as isize;
            let r = (ev.y / row_step).floor() as isize;
            if c < 0 || c >= weeks as isize || r < 0 || r >= 7 {
                on_hover(st, None);
                return;
            }
            let idx = (c as usize) * 7 + (r as usize);
            if futures.get(idx).copied().unwrap_or(true) {
                on_hover(st, None);
            } else {
                on_hover(st, Some(idx));
            }
        })
        .on_hover_change(move |st: &mut S, inside: bool, _tx: &mut Tx| {
            if !inside {
                on_hover_leave(st, None);
            }
        })
        .child(
            el().key("hm-bitmap")
                .size(grid_w, grid_h)
                .pixels(&px)
                .a11y_hidden(),
        )
        .child(
            el().key("hm-hover-cell")
                .absolute(hover_cx, hover_cy)
                .size(cell_size, cell_size)
                .radius(cell_r)
                .fill(level_color(hover_level))
                .scale(if hover_shown { 1.28 } else { 1.0 })
                .opacity(if hover_shown { 1.0 } else { 0.0 })
                .scale_motion(theme::spring_cell())
                .a11y_hidden(),
        );

    col()
        .w_full()
        .child(months_row)
        .child(cells_area)
        .child(controls::ui_tip_persistent(
            tip_text, tip_x, tip_y, tip_shown, hair,
        ))
}

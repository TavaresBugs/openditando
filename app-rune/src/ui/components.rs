//! Shared UI primitives mirroring `app/ui/SectionTitle.qml`, `UiCard.qml`, `UiSetting.qml`,
//! `KeyCaps.qml`, `Badge`, and full-width `Heatmap.qml`.

use rune::{Color, El, col, el, text};

use crate::logic::YearHeatmap;
use crate::theme;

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

/// Full-width 53x7 year heatmap mirroring `app/ui/Heatmap.qml` lines 15-27.
/// Scales `col_step` across the full available panel width so `Jan..Dez` aligns edge-to-edge.
pub fn heatmap_view(hm: &YearHeatmap, available_width: f32) -> El {
    let weeks = hm.weeks.max(1);
    let cell_gap = 3.0f32;
    let raw_cell = ((available_width - cell_gap * (weeks - 1) as f32) / weeks as f32).max(5.0);
    let cell_size = raw_cell.floor().max(5.0);
    let col_step = if weeks > 1 {
        (available_width - cell_size) / (weeks - 1) as f32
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

    let mut grid = el().size(grid_w, grid_h);
    for cell in &hm.cells {
        if cell.future {
            continue;
        }
        let color = match cell.level {
            0 => Color::WHITE.alpha(0.05),
            1 => theme::accent().alpha(0.28),
            2 => theme::accent().alpha(0.50),
            3 => theme::accent().alpha(0.75),
            _ => theme::accent(),
        };
        grid = grid.child(
            el().size(cell_size, cell_size)
                .radius(cell_r)
                .fill(color)
                .absolute(
                    (cell.col as f32 * col_step).round(),
                    cell.row as f32 * row_step,
                ),
        );
    }

    col().w_full().child(months_row).child(grid)
}

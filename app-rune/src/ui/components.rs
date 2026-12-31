//! Shared UI primitives mirroring `app/ui/SectionTitle.qml`, `UiCard.qml`, `UiSetting.qml`,
//! `KeyCaps.qml`, `Badge`, and `Heatmap.qml`.

use rune::{Color, El, col, el, row, text};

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
        .radius(12.0)
        .fill(theme::l1())
        .border(hair, theme::line())
        .clip_rounded(12.0);
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            c = c.child(el().w_full().h(hair).fill(theme::line()).a11y_hidden());
        }
        c = c.child(r);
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

pub fn setting_row(key: &str, title: &str, hint: Option<&str>, control: El) -> El {
    let mut left = col()
        .gap(2.0)
        .grow(1.0)
        .min_w(0.0)
        .child(text(title).font(theme::font_body()).color(theme::text()));
    if let Some(h) = hint {
        if !h.is_empty() {
            left = left.child(text(h).font(theme::font_desc()).color(theme::text_muted()));
        }
    }
    row()
        .key(key)
        .w_full()
        .min_h(52.0)
        .px(16.0)
        .py(10.0)
        .center_y()
        .gap(16.0)
        .child(left)
        .child(control)
}

pub fn keycap(label: &str, hair: f32) -> El {
    el().h(24.0)
        .px(8.0)
        .radius(6.0)
        .fill(Color::WHITE.alpha(0.085))
        .border(hair, theme::rim_top())
        .center()
        .child(text(label).font(theme::font_cap()).color(theme::text()))
}

pub fn badge(label: &str, accent_style: bool, hair: f32) -> El {
    let (bg, fg, bd) = if accent_style {
        (
            theme::accent_soft_bg(),
            theme::accent_ink(),
            theme::accent_border(),
        )
    } else {
        (theme::l2(), theme::text_muted(), theme::line())
    };
    el().h(22.0)
        .px(8.0)
        .radius(11.0)
        .fill(bg)
        .border(hair, bd)
        .center()
        .child(text(label).font(theme::font_desc()).color(fg))
}

pub fn empty_state(message: &str, hair: f32) -> El {
    col()
        .w_full()
        .py(36.0)
        .px(20.0)
        .radius(12.0)
        .fill(theme::l1())
        .border(hair, theme::line())
        .center()
        .child(
            text(message)
                .font(theme::font_body())
                .color(theme::text_muted()),
        )
}

/// 53x7 year heatmap mirroring `app/ui/Heatmap.qml` using Rune's instanced GPU quads.
pub fn heatmap_view(hm: &YearHeatmap, _hair: f32) -> El {
    const CELL: f32 = 9.0;
    const GAP: f32 = 2.5;
    const STEP: f32 = CELL + GAP;

    let grid_w = hm.weeks as f32 * STEP - GAP;
    let grid_h = 7.0 * STEP - GAP;

    let mut months_row = el().size(grid_w, 16.0);
    for m in &hm.months {
        months_row = months_row.child(
            text(&m.label)
                .font(rune::TextStyle::new(10.5, 400.0))
                .color(theme::text_faint())
                .absolute(m.col as f32 * STEP, 0.0),
        );
    }

    let mut grid = el().size(grid_w, grid_h);
    for cell in &hm.cells {
        if cell.future {
            continue;
        }
        let color = match cell.level {
            0 => Color::WHITE.alpha(0.055),
            1 => theme::accent().alpha(0.28),
            2 => theme::accent().alpha(0.50),
            3 => theme::accent().alpha(0.75),
            _ => theme::accent(),
        };
        grid = grid.child(
            el().size(CELL, CELL)
                .radius(2.5)
                .fill(color)
                .absolute(cell.col as f32 * STEP, cell.row as f32 * STEP),
        );
    }

    col().w_full().gap(6.0).child(months_row).child(grid)
}

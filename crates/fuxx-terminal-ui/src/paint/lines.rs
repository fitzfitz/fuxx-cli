//! Rows of cells and lines of words painted, one glyph a cell. Must not: know what they belong to.

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_term::grid;
use fuxx_ui::components::cell_metrics::CellMetrics;
use fuxx_ui::theme::{Theme, hsla};
use gpui::{
    App, Bounds, Font, FontStyle, FontWeight, Pixels, SharedString, TextAlign, TextRun,
    UnderlineStyle, Window, fill, point, px, size,
};

/// `text` in `font` at `size`, its first `runs` bytes each in their colour, from `at` on a line
/// `line_h` tall.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_words(
    text: &str,
    runs: &[(usize, Rgb)],
    font: Font,
    size: Pixels,
    at: gpui::Point<Pixels>,
    line_h: Pixels,
    window: &mut Window,
    cx: &mut App,
) {
    if text.is_empty() {
        return;
    }
    let runs: Vec<TextRun> = runs
        .iter()
        .filter(|(len, _)| *len > 0)
        .map(|&(len, color)| TextRun {
            len,
            font: font.clone(),
            color: hsla(color),
            background_color: None,
            underline: None,
            strikethrough: None,
        })
        .collect();
    let shaped =
        window
            .text_system()
            .shape_line(SharedString::from(text.to_string()), size, &runs, None);
    let _ = shaped.paint(at, line_h, TextAlign::Left, None, window, cx);
}

/// M11ab: `lines` (rows of cells, top first) with their first cell at `origin`: the cells'
/// backgrounds, then their text, with nothing under them filled and no cursor (a card's
/// output; `paint_grid` paints the two halves around its cursor).
pub(crate) fn paint_lines(
    lines: &[Vec<grid::CellView>],
    theme: &Theme,
    m: &CellMetrics,
    origin: gpui::Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    paint_line_backgrounds(lines, theme, m, origin, window);
    paint_line_text(lines, m, origin, window, cx);
}

/// The cells' backgrounds that differ from the theme's (`grid::bg_rects`).
pub(crate) fn paint_line_backgrounds(
    lines: &[Vec<grid::CellView>],
    theme: &Theme,
    m: &CellMetrics,
    origin: gpui::Point<Pixels>,
    window: &mut Window,
) {
    for (row, line) in lines.iter().enumerate() {
        for rect in grid::bg_rects(line, theme.background) {
            let at = point(
                origin.x + m.cell_width * rect.col as f32,
                origin.y + m.line_height * row as f32,
            );
            let size = size(m.cell_width * rect.cells as f32, m.line_height);
            window.paint_quad(fill(Bounds::new(at, size), hsla(rect.color)));
        }
    }
}

/// The cells' text, shaped one cell per glyph (`grid::text_spans`).
pub(crate) fn paint_line_text(
    lines: &[Vec<grid::CellView>],
    m: &CellMetrics,
    origin: gpui::Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let cell_origin = |row: usize, col: usize| {
        point(
            origin.x + m.cell_width * col as f32,
            origin.y + m.line_height * row as f32,
        )
    };
    for (row, line) in lines.iter().enumerate() {
        for span in grid::text_spans(line) {
            let color = hsla(span.fg);
            let run = TextRun {
                len: span.text.len(),
                font: Font {
                    weight: if span.bold {
                        FontWeight::BOLD
                    } else {
                        FontWeight::NORMAL
                    },
                    style: if span.italic {
                        FontStyle::Italic
                    } else {
                        FontStyle::Normal
                    },
                    ..m.font.clone()
                },
                color,
                background_color: None,
                underline: span.underline.then(|| UnderlineStyle {
                    color: Some(color),
                    thickness: px(1.0),
                    wavy: false,
                }),
                strikethrough: None,
            };
            // force_width = one cell per glyph keeps the text locked to the grid.
            let shaped = window.text_system().shape_line(
                SharedString::from(span.text),
                m.font_size,
                &[run],
                Some(m.cell_width),
            );
            let _ = shaped.paint(
                cell_origin(row, span.col),
                m.line_height,
                TextAlign::Left,
                None,
                window,
                cx,
            );
        }
    }
}

/// `a` moved toward `b` by `t` (0 to 1).
pub(crate) fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)).round() as u8;
    Rgb {
        r: m(a.r, b.r),
        g: m(a.g, b.g),
        b: m(a.b, b.b),
    }
}

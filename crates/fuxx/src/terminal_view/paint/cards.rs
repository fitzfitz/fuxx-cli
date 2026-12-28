//! The card view's column laid out and painted (M11ab). Must not: decide what the column holds (`cards` does).

use super::grid::paint_grid;
use super::lines::{paint_lines, paint_words};
use alacritty_terminal::grid::Scroll;
use fuxx_term::grid;
use fuxx_term::grid::GridSnapshot;
use fuxx_term::terminal::TerminalCore;
use fuxx_terminal_ui::cards::inset;
use fuxx_ui::components::cell_metrics::CellMetrics;
use fuxx_ui::components::folder_tab::paint_tab_step;
use fuxx_ui::components::text_cursor::{CursorMotion, CursorSettings};
use fuxx_ui::theme::tokens::size as ui_size;
use fuxx_ui::theme::{Theme, UiColors, hsla};
use gpui::{App, Bounds, Corners, Pixels, Window, fill, point, px, size};
use std::cell::RefCell;
use std::time::Instant;

/// The shell box's placeholder.
pub const PLACEHOLDER: &str = "Type a command";

/// What `paint_cards` reads from (M11ab).
pub(crate) struct CardPaint<'a> {
    pub(crate) core: &'a TerminalCore,
    pub(crate) state: &'a RefCell<fuxx_terminal_ui::cards::CardsState>,
    pub(crate) split: bool,
    pub(crate) theme: &'a Theme,
    pub(crate) ui: &'a UiColors,
    pub(crate) chosen: Option<String>,
}

/// Lay a tab's card column out for this frame (prepaint, before the elements over it are
/// placed): the column kept at the terminal's bottom, the frame read under one lock, and the
/// composer's place noted at once, so its pills follow it in the same frame (your report,
/// 2026-11-22: typing onto a second line, the folder tab was "jumpy, not directly follow").
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_cards(
    core: &TerminalCore,
    state: &RefCell<fuxx_terminal_ui::cards::CardsState>,
    marks: u64,
    utc_offset: i64,
    split: bool,
    theme: &Theme,
    m: &CellMetrics,
    bounds: Bounds<Pixels>,
) -> (fuxx_terminal_ui::cards::CardFrame, u64) {
    use fuxx_terminal_ui::cards::{CacheKey, Draw};
    // The column keeps the terminal at its bottom: no scrolled-back screen under the cards.
    if core.display_offset() > 0 {
        core.scroll(Scroll::Bottom);
    }
    let content = inset(bounds, split);
    let line_h = f32::from(m.line_height);
    let dims = core.dims();
    let laid = core.read_term(|term, clears| {
        let shape = term.renderable_content().cursor.shape;
        let shape = (shape != alacritty_terminal::vte::ansi::CursorShape::Hidden)
            .then(|| (shape, term.cursor_style().blinking));
        let key = CacheKey {
            marks,
            clears,
            cols: dims.cols,
            rows: dims.rows,
            alt: false,
        };
        let frame = fuxx_terminal_ui::cards::frame(
            term,
            &mut state.borrow_mut(),
            key,
            theme,
            line_h,
            (f32::from(content.top()), f32::from(content.size.height)),
            utc_offset,
            shape,
        );
        (frame, clears)
    });
    let live = laid.0.draws.iter().find_map(|d| match d {
        Draw::Live { y, .. } => Some(*y),
        _ => None,
    });
    state.borrow_mut().composer =
        live.map(|y| (f32::from(content.left()), y, f32::from(content.size.width)));
    laid
}

/// Paint a tab in card view (note 88): the column of earlier rows, cards and the live box,
/// bottom-anchored in the pane's padding, only the rows in view read (under one lock).
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_cards(
    p: CardPaint,
    laid: (fuxx_terminal_ui::cards::CardFrame, u64),
    m: &CellMetrics,
    bounds: Bounds<Pixels>,
    cursor: &CursorSettings,
    motion: &mut CursorMotion,
    window: &mut Window,
    cx: &mut App,
) {
    use fuxx_terminal_ui::cards::{
        CTX_ROW, CardHit, Draw, HEADER_H, INNER_PAD_X, Region, SURF_PAD_TOP, SURF_PAD_X,
    };
    use fuxx_ui::components::folder_tab::{EDGE, OUTER_INSET, TAB_RISE};
    let corner = px(ui_size::CARD_RADIUS);
    window.paint_quad(
        fill(bounds, hsla(p.theme.background)).corner_radii(Corners {
            bottom_left: corner,
            bottom_right: corner,
            ..Corners::default()
        }),
    );
    let content = inset(bounds, p.split);
    let line_h = f32::from(m.line_height);
    let cell_w = f32::from(m.cell_width);
    let dims = p.core.dims();
    let (frame, clears) = laid;
    let left = content.left();
    let width = content.size.width;
    let w = f32::from(width);
    let ui_font = window.text_style().font();
    let meta = px(fuxx_ui::theme::tokens::text::META);
    // What the pointer can reach this frame: rows to select in, cards' hit areas.
    let mut regions: Vec<Region> = Vec::new();
    let mut hits: Vec<CardHit> = Vec::new();
    let mut composer = None;
    let region = |key: String, rows: &fuxx_terminal_ui::cards::Rows, x: f32, live: bool| Region {
        key,
        x,
        y: rows.y,
        bottom: rows.y + rows.lines.len() as f32 * line_h,
        top: rows.top,
        live,
    };
    // Cards' text sits inside their surface; the rail in the pane's left padding.
    let text_x = f32::from(left) + SURF_PAD_X;
    let rail_x = f32::from(left) - 14.0;
    let dot_dy = SURF_PAD_TOP + HEADER_H / 2.0;
    let blank = grid::CellView::blank(&p.theme.term_colors());
    // The rail lives left of the content: the mask takes the padding in. Down and right it
    // reaches the pane's edges, so the composer's shadow falls into the padding with its round
    // corners (the lead designer's review, 2026-11-22: cut at the content it showed square; it
    // reaches 12 aside and 16 down, clear of the pane's 11 pt corners). The top still cuts the
    // column scrolled under it.
    let mask = Bounds::from_corners(
        point(bounds.left(), content.top()),
        point(bounds.right(), bounds.bottom()),
    );
    let draws = frame.draws;
    window.with_content_mask(Some(gpui::ContentMask { bounds: mask }), |window| {
        for (i, draw) in draws.iter().enumerate() {
            match draw {
                Draw::Plain(rows) => {
                    regions.push(region(format!("rows:{}", rows.top.0), rows, text_x, false));
                    let at = point(px(text_x), px(rows.y));
                    paint_lines(&rows.lines, p.theme, m, at, window, cx);
                }
                Draw::Card {
                    id,
                    y,
                    height,
                    outcome,
                    header,
                    cmd,
                    panel,
                    failed,
                } => {
                    let (y, height) = (*y, *height);
                    let chosen = p.chosen.as_deref() == Some(id.as_str());
                    // The rail down to the next card's dot.
                    if let Some(Draw::Card { y: next, .. }) = draws.get(i + 1) {
                        window.paint_quad(fill(
                            Bounds::from_corners(
                                point(px(rail_x - 0.5), px(y + dot_dy)),
                                point(px(rail_x + 0.5), px(next + dot_dy)),
                            ),
                            hsla(p.ui.card_border),
                        ));
                    }
                    // The panel with a hairline edge (the designer's call); the chosen card's edge
                    // in the accent.
                    window.paint_quad(gpui::quad(
                        Bounds::new(point(left, px(y)), size(width, px(height))),
                        px(8.0),
                        hsla(p.ui.card_surface),
                        px(EDGE),
                        hsla(if chosen { p.ui.accent } else { p.ui.card_edge }),
                        gpui::BorderStyle::Solid,
                    ));
                    // Its dot: green done, red failed, quiet when the exit wasn't reported; a ring
                    // in the accent when chosen.
                    let dot = match outcome {
                        _ if *failed => p.ui.block_failed,
                        fuxx_term::blocks::Outcome::Ok => p.ui.ring_done,
                        _ => p.ui.text_faint,
                    };
                    if chosen {
                        window.paint_quad(gpui::quad(
                            Bounds::new(
                                point(px(rail_x - 7.0), px(y + dot_dy - 7.0)),
                                size(px(14.0), px(14.0)),
                            ),
                            px(7.0),
                            hsla(p.theme.background),
                            px(1.5),
                            hsla(p.ui.accent),
                            gpui::BorderStyle::Solid,
                        ));
                    }
                    window.paint_quad(
                        fill(
                            Bounds::new(
                                point(px(rail_x - 4.0), px(y + dot_dy - 4.0)),
                                size(px(8.0), px(8.0)),
                            ),
                            hsla(dot),
                        )
                        .corner_radii(px(4.0)),
                    );
                    // The header: when · how long · exit N (the exit in the failed colour).
                    let all = header.words();
                    let exit = header
                        .exit
                        .filter(|&x| x != 0)
                        .map_or(0, |x| format!("exit {x}").len());
                    paint_words(
                        &all,
                        &[(all.len() - exit, p.ui.text_dim), (exit, p.ui.block_failed)],
                        ui_font.clone(),
                        meta,
                        point(px(text_x), px(y + SURF_PAD_TOP)),
                        px(HEADER_H),
                        window,
                        cx,
                    );
                    let cmd_y = y + SURF_PAD_TOP + HEADER_H;
                    let cmd_lines = match cmd {
                        Ok(c) => c.lines().count().max(1),
                        Err(rows) => rows.lines.len().max(1),
                    };
                    match cmd {
                        Ok(cmd) => {
                            for (n, line) in cmd.lines().enumerate() {
                                let mark = if n == 0 { "\u{276f} " } else { "  " };
                                let text = format!("{mark}{line}");
                                paint_words(
                                    &text,
                                    &[
                                        (mark.len(), p.ui.text_faint),
                                        (line.len(), p.theme.foreground),
                                    ],
                                    m.font.clone(),
                                    m.font_size,
                                    point(px(text_x), px(cmd_y + line_h * n as f32)),
                                    m.line_height,
                                    window,
                                    cx,
                                );
                            }
                        }
                        Err(rows) => {
                            let at = point(px(text_x), px(rows.y));
                            paint_lines(&rows.lines, p.theme, m, at, window, cx);
                        }
                    }
                    if let Some(panel) = panel {
                        if let Some(fold) = &panel.fold {
                            // Chore 30: its chevron (an icon at the words' size, in their
                            // colour) before the words.
                            let side = f32::from(meta);
                            let chevron = Bounds::new(
                                point(px(text_x), px(panel.y) + (m.line_height - meta) / 2.0),
                                size(meta, meta),
                            );
                            let _ = window.paint_svg(
                                chevron,
                                fold.chevron.path().into(),
                                None,
                                Default::default(),
                                hsla(p.ui.text_dim),
                                cx,
                            );
                            paint_words(
                                &fold.words,
                                &[(fold.words.len(), p.ui.text_dim)],
                                ui_font.clone(),
                                meta,
                                point(px(text_x + side + 4.0), px(panel.y)),
                                m.line_height,
                                window,
                                cx,
                            );
                        }
                        regions.push(region(id.clone(), &panel.rows, text_x, false));
                        let at = point(px(text_x), px(panel.rows.y));
                        paint_lines(&panel.rows.lines, p.theme, m, at, window, cx);
                    }
                    hits.push(CardHit {
                        id: id.clone(),
                        card: (f32::from(left), y, w, height),
                        cmd: (f32::from(left), cmd_y, w, cmd_lines as f32 * line_h),
                        fold: panel.as_ref().and_then(|panel| {
                            panel
                                .fold
                                .as_ref()
                                .map(|_| (text_x, panel.y, w - 2.0 * SURF_PAD_X, line_h))
                        }),
                        command: cmd.as_ref().ok().cloned(),
                        outcome: *outcome,
                    });
                }
                Draw::Live {
                    y,
                    height,
                    rows,
                    cursor: at,
                    crop,
                } => {
                    let (y, height) = (*y, *height);
                    // The composer, a folder tab (the designer's details): the box's top edge
                    // `TAB_RISE` down, the pills (elements over it, `context_row`) in a tab
                    // rising from its left; then, inset, the inner box with its lightest edge
                    // along the top.
                    let (outer_fill, edge_ink) =
                        (hsla(p.ui.composer_outer), hsla(p.ui.composer_edge));
                    let body_top = y + TAB_RISE;
                    let body = Bounds::new(
                        point(left, px(body_top)),
                        size(width, px(height - TAB_RISE)),
                    );
                    let tab = fuxx_terminal_ui::cards::composer_tab(p.state.borrow().pills_w, w);
                    let (r_tab, r_body) = (px(14.0), px(15.0));
                    // Your reference (2026-11-21, "the FEELS"): the box rests on the page with a
                    // soft shadow under it.
                    let dark = fuxx_ui::theme::tokens::relative_luminance(p.ui.card) < 0.5;
                    window.paint_drop_shadows(
                        body,
                        Corners::all(r_body),
                        &[gpui::BoxShadow {
                            color: gpui::Hsla {
                                a: if dark { 0.35 } else { 0.10 },
                                ..gpui::black()
                            },
                            offset: point(px(0.), px(4.)),
                            blur_radius: px(12.),
                            spread_radius: px(0.),
                            inset: false,
                        }],
                    );
                    window.paint_quad(gpui::quad(
                        body,
                        Corners {
                            top_left: if tab.is_some() { px(0.0) } else { r_body },
                            top_right: r_body,
                            bottom_left: r_body,
                            bottom_right: r_body,
                        },
                        outer_fill,
                        px(EDGE),
                        edge_ink,
                        gpui::BorderStyle::Solid,
                    ));
                    if let Some(tw) = tab {
                        let tab_right = left + px(tw);
                        // The tab: rounded at the top, open at the bottom, its sides down past
                        // the body's edge.
                        window.paint_quad(gpui::quad(
                            Bounds::new(point(left, px(y)), size(px(tw), px(TAB_RISE + EDGE))),
                            Corners {
                                top_left: r_tab,
                                top_right: r_tab,
                                ..Corners::default()
                            },
                            outer_fill,
                            gpui::Edges {
                                top: px(EDGE),
                                left: px(EDGE),
                                right: px(EDGE),
                                bottom: px(0.0),
                            },
                            edge_ink,
                            gpui::BorderStyle::Solid,
                        ));
                        // No seam: the body's top edge under the tab filled over.
                        window.paint_quad(fill(
                            Bounds::new(
                                point(left + px(EDGE), px(body_top)),
                                size(px(tw - 2.0 * EDGE), px(EDGE)),
                            ),
                            outer_fill,
                        ));
                        // The concave corner where the tab steps down (`paint_tab_step`).
                        paint_tab_step(
                            window,
                            (f32::from(tab_right) - EDGE, body_top + EDGE),
                            outer_fill,
                            edge_ink,
                            cx,
                        );
                    }
                    composer = Some((f32::from(left), y, w));
                    let side = EDGE + OUTER_INSET;
                    let inner = Bounds::new(
                        point(left + px(side), px(y + EDGE + CTX_ROW)),
                        size(
                            width - px(2.0 * side),
                            px(height - EDGE - CTX_ROW - OUTER_INSET - EDGE),
                        ),
                    );
                    // Its edge lit from above (your reference, 2026-11-21): a 1 pt rim behind it,
                    // brightest along the top, fading down its sides.
                    window.paint_quad(
                        fill(
                            inner.dilate(px(1.0)),
                            gpui::linear_gradient(
                                180.,
                                gpui::linear_color_stop(hsla(p.ui.composer_glow_top), 0.),
                                gpui::linear_color_stop(hsla(p.ui.composer_glow_bottom), 0.6),
                            ),
                        )
                        .corner_radii(px(13.0)),
                    );
                    window
                        .paint_quad(fill(inner, hsla(p.ui.composer_inner)).corner_radii(px(12.0)));
                    let origin_x = f32::from(inner.left()) + INNER_PAD_X;
                    // Only what you type: the first row from where the typing starts to the
                    // right-hand prompt, after a `❯` (rework); the rows under it as they are.
                    let mut lines = rows.lines.clone();
                    let mut cur = *at;
                    let mut hint = false;
                    match (crop, lines.first()) {
                        (Some(c), Some(first)) => {
                            let end = c.cut.unwrap_or(first.len()).min(first.len());
                            let from = c.from.min(end);
                            let typed = &first[from..end];
                            let empty = typed.iter().all(|cell| cell.ch == ' ' || cell.ch == '\0');
                            let mut row = vec![
                                grid::CellView {
                                    ch: '\u{276f}',
                                    fg: p.ui.accent,
                                    ..blank
                                },
                                blank,
                            ];
                            row.extend_from_slice(typed);
                            row.resize(dims.cols.max(row.len()), blank);
                            #[cfg(feature = "ui-shots")]
                            {
                                p.state.borrow_mut().typed_row = row
                                    .iter()
                                    .map(|c| c.ch)
                                    .collect::<String>()
                                    .trim_end()
                                    .to_string();
                            }
                            lines[0] = row;
                            if let Some(cv) = cur.as_mut().filter(|cv| cv.row == 0) {
                                cv.col = cv.col.saturating_sub(from) + 2;
                                hint = empty;
                            }
                            // The rows under it hang under the typing, not under `❯` (your
                            // words: "the second line is supposed to align with the first
                            // line, the icon below should be empty").
                            let indent = fuxx_terminal_ui::cards::INDENT_COLS;
                            for row in lines.iter_mut().skip(1) {
                                row.splice(0..0, std::iter::repeat_n(blank, indent));
                            }
                            if let Some(cv) = cur.as_mut().filter(|cv| cv.row > 0) {
                                cv.col += indent;
                            }
                            regions.push(Region {
                                key: "live0".into(),
                                x: origin_x + 2.0 * cell_w - from as f32 * cell_w,
                                y: rows.y,
                                bottom: rows.y + line_h,
                                top: rows.top,
                                live: true,
                            });
                            if rows.lines.len() > 1 {
                                regions.push(Region {
                                    key: "live".into(),
                                    x: origin_x
                                        + fuxx_terminal_ui::cards::INDENT_COLS as f32 * cell_w,
                                    y: rows.y + line_h,
                                    bottom: rows.y + rows.lines.len() as f32 * line_h,
                                    top: rows.top + 1i32,
                                    live: true,
                                });
                            }
                        }
                        _ => regions.push(region("live".into(), rows, origin_x, true)),
                    }
                    let origin = point(px(origin_x), px(rows.y));
                    let snap = GridSnapshot {
                        // (Its typing rows may run `INDENT_COLS` past the terminal's.)
                        cols: lines.iter().map(Vec::len).max().unwrap_or(0).max(dims.cols),
                        rows: lines.len(),
                        lines,
                        cursor: cur,
                        alt_screen: false,
                        display_offset: 0,
                        clears,
                        blocks: Vec::new(),
                    };
                    let look = cursor.look(&snap, p.theme, motion, Instant::now());
                    // A full block on the cursor's cell: the placeholder's first letter under it
                    // takes its letter colour (as a typed one does).
                    let block = look
                        .as_ref()
                        .filter(|c| c.shape == fuxx_ui::components::cursor_look::PaintShape::Block)
                        .map(|c| (c.text, c.alpha, c.at));
                    // (No fill: the inner box shows through the cells' default background.)
                    let none = Bounds::new(origin, size(px(0.0), px(0.0)));
                    paint_grid(snap, p.theme, m, none, origin, look, |_| {}, window, cx);
                    #[cfg(feature = "ui-shots")]
                    {
                        p.state.borrow_mut().hint = None;
                    }
                    if hint {
                        // The agent box's style (the designer): the terminal's font and size,
                        // dim, from the cursor's own cell after `❯ ` (no gap: your words,
                        // 2026-11-22), "…" when it doesn't fit.
                        let from = origin_x + fuxx_terminal_ui::cards::INDENT_COLS as f32 * cell_w;
                        let room = f32::from(inner.right()) - INNER_PAD_X - from;
                        let cols = (room / cell_w).floor().max(0.0) as usize;
                        let words = fuxx_ui::components::folder_tab::fit_words(PLACEHOLDER, cols);
                        paint_words(
                            &words,
                            &[(words.len(), p.ui.text_dim)],
                            m.font.clone(),
                            m.font_size,
                            point(px(from), px(rows.y)),
                            m.line_height,
                            window,
                            cx,
                        );
                        if let Some((ink, alpha, at)) = block
                            && at == (fuxx_terminal_ui::cards::INDENT_COLS as f32, 0.0)
                            && let Some(first) = words.chars().next()
                        {
                            let letter = fuxx_ui::theme::mix(p.ui.text_dim, ink, alpha);
                            let first = first.to_string();
                            paint_words(
                                &first,
                                &[(first.len(), letter)],
                                m.font.clone(),
                                m.font_size,
                                point(px(from), px(rows.y)),
                                m.line_height,
                                window,
                                cx,
                            );
                        }
                        #[cfg(feature = "ui-shots")]
                        {
                            p.state.borrow_mut().hint = Some((words.clone(), from));
                        }
                    }
                }
            }
        }
    });
    let mut state = p.state.borrow_mut();
    state.regions = regions;
    state.hits = hits;
    state.composer = composer;
    state.origin = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    state.view_rect = (
        f32::from(content.left()),
        f32::from(content.top()),
        f32::from(content.size.width),
        f32::from(content.size.height),
    );
}

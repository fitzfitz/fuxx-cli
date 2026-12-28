//! One card of the column: its rail and dot, its surface, its header, its command, its output. Must not: know the other
//! items (the rail is told where the next card is).

use super::super::lines::paint_words;
use super::{Column, DOT_DY, Reach};
use crate::cards::{CardDraw, CardHit, Fold, HEADER_H, Header, Rows, SURF_PAD_TOP, SURF_PAD_X};
use fuxx_term::blocks::Outcome;
use fuxx_ui::components::folder_tab::EDGE;
use fuxx_ui::theme::hsla;
use gpui::{App, Bounds, Window, fill, point, px, size};

impl Column<'_> {
    /// A card, and its rail down to the next one's dot (`next`: that card's top).
    pub(super) fn card(
        &self,
        card: &CardDraw,
        next: Option<f32>,
        reach: &mut Reach,
        window: &mut Window,
        cx: &mut App,
    ) {
        let y = card.y;
        let chosen = self.p.chosen == Some(card.id.as_str());
        if let Some(next) = next {
            self.rail(y, next, window);
        }
        self.surface(y, card.height, chosen, window);
        self.dot(card, chosen, window);
        self.header(&card.header, y + SURF_PAD_TOP, window, cx);
        let cmd_y = y + SURF_PAD_TOP + HEADER_H;
        let cmd_lines = self.command(&card.cmd, cmd_y, window, cx);
        if let Some(panel) = &card.panel {
            if let Some(fold) = &panel.fold {
                self.fold_row(fold, panel.y, window, cx);
            }
            reach
                .regions
                .push(self.region(card.id.clone(), &panel.rows, self.text_x, false));
            self.rows(&panel.rows, window, cx);
        }
        let fold = card.panel.as_ref().filter(|panel| panel.fold.is_some());
        reach.hits.push(CardHit {
            id: card.id.clone(),
            card: (self.left, y, self.width, card.height),
            cmd: (self.left, cmd_y, self.width, cmd_lines as f32 * self.line_h),
            fold: fold.map(|panel| {
                let width = self.width - 2.0 * SURF_PAD_X;
                (self.text_x, panel.y, width, self.line_h)
            }),
            command: card.cmd.as_ref().ok().cloned(),
            outcome: card.outcome,
        });
    }

    /// The rail from the dot of the card at `y` to the dot of the one at `next`.
    fn rail(&self, y: f32, next: f32, window: &mut Window) {
        window.paint_quad(fill(
            Bounds::from_corners(
                point(px(self.rail_x - 0.5), px(y + DOT_DY)),
                point(px(self.rail_x + 0.5), px(next + DOT_DY)),
            ),
            hsla(self.p.ui.card_border),
        ));
    }

    /// The panel with a hairline edge (the designer's call); the chosen card's edge in the
    /// accent.
    fn surface(&self, y: f32, height: f32, chosen: bool, window: &mut Window) {
        let ui = self.p.ui;
        window.paint_quad(gpui::quad(
            Bounds::new(
                point(px(self.left), px(y)),
                size(px(self.width), px(height)),
            ),
            px(8.0),
            hsla(ui.card_surface),
            px(EDGE),
            hsla(if chosen { ui.accent } else { ui.card_edge }),
            gpui::BorderStyle::Solid,
        ));
    }

    /// Its dot: green done, red failed, quiet when the exit wasn't reported; a ring in the
    /// accent when chosen.
    fn dot(&self, card: &CardDraw, chosen: bool, window: &mut Window) {
        let ui = self.p.ui;
        let middle = card.y + DOT_DY;
        let ink = match card.outcome {
            _ if card.failed => ui.block_failed,
            Outcome::Ok => ui.ring_done,
            _ => ui.text_faint,
        };
        if chosen {
            window.paint_quad(gpui::quad(
                Bounds::new(
                    point(px(self.rail_x - 7.0), px(middle - 7.0)),
                    size(px(14.0), px(14.0)),
                ),
                px(7.0),
                hsla(self.p.theme.background),
                px(1.5),
                hsla(ui.accent),
                gpui::BorderStyle::Solid,
            ));
        }
        window.paint_quad(
            fill(
                Bounds::new(
                    point(px(self.rail_x - 4.0), px(middle - 4.0)),
                    size(px(8.0), px(8.0)),
                ),
                hsla(ink),
            )
            .corner_radii(px(4.0)),
        );
    }

    /// The header: when · how long · exit N (the exit in the failed colour).
    fn header(&self, header: &Header, y: f32, window: &mut Window, cx: &mut App) {
        let ui = self.p.ui;
        let all = header.words();
        let exit = header
            .exit
            .filter(|&x| x != 0)
            .map_or(0, |x| format!("exit {x}").len());
        paint_words(
            &all,
            &[(all.len() - exit, ui.text_dim), (exit, ui.block_failed)],
            self.ui_font.clone(),
            self.meta,
            point(px(self.text_x), px(y)),
            px(HEADER_H),
            window,
            cx,
        );
    }

    /// Its command after a `❯`, or the rows it was typed in when the shell didn't report it;
    /// answers how many lines it takes.
    fn command(
        &self,
        cmd: &Result<String, Rows>,
        y: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> usize {
        let cmd = match cmd {
            Ok(cmd) => cmd,
            Err(rows) => {
                self.rows(rows, window, cx);
                return rows.lines.len().max(1);
            }
        };
        let m = self.p.metrics;
        for (n, line) in cmd.lines().enumerate() {
            let mark = if n == 0 { "\u{276f} " } else { "  " };
            paint_words(
                &format!("{mark}{line}"),
                &[
                    (mark.len(), self.p.ui.text_faint),
                    (line.len(), self.p.theme.foreground),
                ],
                m.font.clone(),
                m.font_size,
                point(px(self.text_x), px(y + self.line_h * n as f32)),
                m.line_height,
                window,
                cx,
            );
        }
        cmd.lines().count().max(1)
    }

    /// The fold row: its chevron (chore 30: an icon at the words' size, in their colour), then
    /// the words.
    fn fold_row(&self, fold: &Fold, y: f32, window: &mut Window, cx: &mut App) {
        let line_height = self.p.metrics.line_height;
        let ink = self.p.ui.text_dim;
        let chevron = Bounds::new(
            point(px(self.text_x), px(y) + (line_height - self.meta) / 2.0),
            size(self.meta, self.meta),
        );
        let _ = window.paint_svg(
            chevron,
            fold.chevron.path().into(),
            None,
            Default::default(),
            hsla(ink),
            cx,
        );
        paint_words(
            &fold.words,
            &[(fold.words.len(), ink)],
            self.ui_font.clone(),
            self.meta,
            point(px(self.text_x + f32::from(self.meta) + 4.0), px(y)),
            line_height,
            window,
            cx,
        );
    }
}

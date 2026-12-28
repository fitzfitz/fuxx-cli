//! The Appearance page's preview: a terminal screen in the theme, font and size in use.

use std::cell::RefCell;

use gpui::{Div, canvas, div, prelude::*, px};

use super::{CARD_RADIUS, PreferencesView};
use fuxx_term::grid::{self, GridSnapshot};
use fuxx_term::term_dims::TermDims;
use fuxx_terminal_ui::paint::paint_fixed_screen;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::{Theme, UiColors};

/// The preview across the top of Appearance.
pub(super) const PREVIEW_HEIGHT: f32 = 190.0;

impl PreferencesView {
    /// The live preview across the page: a terminal screen in the current theme, font, size and
    /// ligatures, with its caption.
    pub(super) fn preview(&self, theme: Theme, ui: UiColors) -> Div {
        let kept = self.preview.clone();
        let screen = div()
            .w_full()
            .h(px(PREVIEW_HEIGHT))
            // Inside the border, clear of its rounded corners: the screen is painted square.
            .p(px(8.0))
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(hsla(ui.card_border))
            .bg(hsla(theme.background))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        let theme = &theme;
                        paint_fixed_screen(theme, bounds, window, cx, |dims| {
                            kept.get(theme, dims, || {
                                grid::fixed_screen(
                                    &preview_text_for(dims.cols, dims.rows),
                                    dims,
                                    &theme.term_colors(),
                                )
                            })
                        })
                    },
                )
                .size_full(),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .mb(px(24.0))
            .child(screen)
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(hsla(ui.text_faint))
                    .child("Preview \u{2014} changes as you pick."),
            )
    }
}

/// The preview's screen, kept between frames: built again only when the theme or the grid
/// (font, size, window) changes, not on every hover redraw.
#[derive(Default)]
pub(super) struct PreviewScreen(RefCell<Option<(Theme, TermDims, GridSnapshot)>>);

impl PreviewScreen {
    /// The screen for `theme` at `dims`, from `build` unless the last one was for the same.
    pub(super) fn get(
        &self,
        theme: &Theme,
        dims: TermDims,
        build: impl FnOnce() -> GridSnapshot,
    ) -> GridSnapshot {
        let mut kept = self.0.borrow_mut();
        match &*kept {
            Some((t, d, screen)) if t == theme && *d == dims => screen.clone(),
            _ => {
                let screen = build();
                *kept = Some((*theme, dims, screen.clone()));
                screen
            }
        }
    }
}

/// What the preview shows, for a screen `cols` wide: a prompt, a coloured `ls`, a diff with code
/// that ligatures join (`==`, `!=`, `&&`, `>=`), and an agent asking a question in a box. Every
/// line fits: the `ls` lists what fits, the box is at most 26 columns inside and its text wraps,
/// and below `BOX_MIN_COLS` there is no box. Palette colours only, so it is drawn in the theme's
/// own. The cursor is hidden.
pub(super) fn preview_text(cols: usize) -> String {
    let prompt = if cols >= 16 {
        "\x1b[34m~/api\x1b[0m $ "
    } else {
        "$ "
    };
    // `ls`: as many entries as fit (at least one), two spaces apart.
    let entries = [
        ("src", "\x1b[1;34m"),
        ("tests", "\x1b[1;34m"),
        ("run.sh", "\x1b[32m"),
        ("Cargo.toml", ""),
    ];
    let mut ls = String::new();
    let mut used = 0;
    for (i, (name, style)) in entries.iter().enumerate() {
        let width = name.len() + if i == 0 { 0 } else { 2 };
        if i > 0 && used + width > cols {
            break;
        }
        let gap = if i == 0 { "" } else { "  " };
        ls.push_str(&format!("{gap}{style}{name}\x1b[0m"));
        used += width;
    }
    let mut lines = vec![
        format!("\x1b[?25l{prompt}ls"),
        ls,
        // 16 lines in all with the box, the rows the preview has at the default size.
        format!("{prompt}git diff"),
        "\x1b[31m- ok = a == b\x1b[0m".to_string(),
        "\x1b[32m+ ok = a != b\x1b[0m".to_string(),
        "\x1b[32m+   && n >= 8\x1b[0m".to_string(),
        format!("{prompt}claude"),
    ];
    if cols >= BOX_MIN_COLS {
        lines.push(String::new());
        lines.extend(agent_box(cols));
    }
    // No newline after the last line: it would take a row, and scroll the first away.
    lines.join("\r\n")
}

/// The preview's text for a `cols` × `rows` screen (M11x): on a short, wide screen (the page's
/// preview) the agent's box goes beside the text, so no line scrolls away; else `preview_text`.
pub(super) fn preview_text_for(cols: usize, rows: usize) -> String {
    const FULL_ROWS: usize = 16;
    let text: Vec<String> = preview_text(BESIDE_TEXT_COLS)
        .split("\r\n")
        .take_while(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    let boxed = agent_box(BOX_COLS);
    if rows >= FULL_ROWS || cols < BESIDE_TEXT_COLS + BESIDE_GAP + BOX_COLS {
        return preview_text(cols);
    }
    (0..text.len().max(boxed.len()))
        .map(|i| {
            let left = text.get(i).map_or("", String::as_str);
            let pad = (BESIDE_TEXT_COLS + BESIDE_GAP).saturating_sub(visible_width(left));
            format!(
                "{left}{}{}",
                " ".repeat(pad),
                boxed.get(i).map_or("", String::as_str)
            )
        })
        .collect::<Vec<_>>()
        .join("\r\n")
}

/// Beside the text (M11x): the text's columns, the gap, and the box's (its widest).
pub(super) const BESIDE_TEXT_COLS: usize = 30;
pub(super) const BESIDE_GAP: usize = 4;
pub(super) const BOX_COLS: usize = 28;

/// How many columns `text` takes on screen: its characters, less its escape sequences.
pub(super) fn visible_width(text: &str) -> usize {
    let mut width = 0;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            width += 1;
        }
    }
    width
}

/// The narrowest screen the agent's box is drawn on: 11 columns of text ("src/auth.rs"), a
/// space either side and the two borders.
pub(super) const BOX_MIN_COLS: usize = 15;

/// The agent's question in a box at most `cols` wide (26 columns inside at most), its text
/// wrapped to fit.
pub(super) fn agent_box(cols: usize) -> Vec<String> {
    let inner = 26.min(cols - 2);
    let width = inner - 2;
    let edge = |l: char, r: char| format!("\x1b[35m{l}{}{r}\x1b[0m", "─".repeat(inner));
    let line = |text: &str, style: &str| {
        let pad = width - text.chars().count();
        format!(
            "\x1b[35m│\x1b[0m {style}{text}\x1b[0m{} \x1b[35m│\x1b[0m",
            " ".repeat(pad)
        )
    };
    let mut lines = vec![edge('╭', '╮')];
    let bold = "\x1b[1m";
    lines.extend(
        wrap("Edit src/auth.rs", width)
            .iter()
            .map(|t| line(t, bold)),
    );
    lines.push(line("", ""));
    let question = "Do you want to make this edit to auth.rs?";
    lines.extend(wrap(question, width).iter().map(|t| line(t, "")));
    lines.extend(
        wrap("\u{276f} 1. Yes", width)
            .iter()
            .map(|t| line(t, "\x1b[36m")),
    );
    lines.extend(wrap("  2. No", width).iter().map(|t| line(t, "")));
    lines.push(edge('╰', '╯'));
    lines
}

/// `text` in lines at most `width` wide, broken between words; a word too long for a line is
/// cut. Leading spaces (the options' indent) are kept on the first line.
pub(super) fn wrap(text: &str, width: usize) -> Vec<String> {
    let words = text.trim_start();
    let mut lines = Vec::new();
    let mut line = text[..text.len() - words.len()].to_string();
    let mut has_word = false;
    for word in words.split(' ') {
        let mut word: Vec<char> = word.chars().collect();
        loop {
            let used = line.chars().count() + usize::from(has_word);
            if used + word.len() <= width {
                if has_word {
                    line.push(' ');
                }
                line.extend(&word);
                has_word = true;
                break;
            }
            if !line.is_empty() {
                // Onto a new line.
                lines.push(std::mem::take(&mut line));
                has_word = false;
                continue;
            }
            let rest = word.split_off(width);
            lines.push(word.into_iter().collect());
            word = rest;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

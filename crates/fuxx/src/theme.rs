//! Terminal colors from fuxx's settings: the `Theme` struct, color parsing, and theme
//! file resolution.
//!
//! Pure: no filesystem access here. `resolve` takes a `read_theme` closure and `user_theme_dir`
//! only builds a path. The rules come from Ghostty 1.3.1: theme files are plain config files (their
//! `theme` and `config-file` keys are ignored), the user's own values override the theme's, an
//! empty value resets a key, and `palette = N=COLOR` takes a decimal or `0x`/`0o`/`0b` index.

use crate::settings::{Entry, parse};
use crate::tab_color::TabColor;
use crate::ui_tokens::{
    MARK_MIN, QUIET_LINE_MIN, SOFT_LINE_MIN, TEXT_MIN, contrast, ensure_contrast,
};
use alacritty_terminal::vte::ansi::Rgb;
use std::cell::Cell;
use std::path::{Path, PathBuf};

const fn hex(v: u32) -> Rgb {
    Rgb {
        r: (v >> 16) as u8,
        g: (v >> 8) as u8,
        b: v as u8,
    }
}

const DEFAULT_BACKGROUND: Rgb = hex(0x282c34);
const DEFAULT_FOREGROUND: Rgb = hex(0xffffff);
const DEFAULT_PALETTE: [Rgb; 16] = [
    hex(0x1d1f21),
    hex(0xcc6666),
    hex(0xb5bd68),
    hex(0xf0c674),
    hex(0x81a2be),
    hex(0xb294bb),
    hex(0x8abeb7),
    hex(0xc5c8c6),
    hex(0x666666),
    hex(0xd54e53),
    hex(0xb9ca4a),
    hex(0xe7c547),
    hex(0x7aa6da),
    hex(0xc397d8),
    hex(0x70c0b1),
    hex(0xeaeaea),
];

/// The colors fuxx draws the terminal with. `None` means "derive it from the other colors".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub background: Rgb,
    pub foreground: Rgb,
    pub cursor: Option<Rgb>,
    pub cursor_text: Option<Rgb>,
    pub selection_background: Option<Rgb>,
    pub selection_foreground: Option<Rgb>,
    pub palette: [Rgb; 16],
    /// The theme's own window-chrome colours (`chrome-*` keys), where it sets them.
    pub chrome: Chrome,
}

/// A theme's own chrome colours (chore 2026-11-20, your call: "give each theme its own chrome
/// colours"): each one set replaces what `ui()` would derive for it from the terminal's colours,
/// still held to the same contrast floors. The built-in themes set all five (`builtin_theme`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Chrome {
    /// The accent (selection, the shown tab, focus); derived from palette 4 (blue).
    pub accent: Option<Rgb>,
    /// The window's canvas, the sidebar's colour; derived by darkening (lightly inking) the
    /// background.
    pub canvas: Option<Rgb>,
    /// The status colours: working (palette 3), needs you (palette 1), done (palette 2).
    pub working: Option<Rgb>,
    pub waiting: Option<Rgb>,
    pub done: Option<Rgb>,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            background: DEFAULT_BACKGROUND,
            foreground: DEFAULT_FOREGROUND,
            cursor: None,
            cursor_text: None,
            selection_background: None,
            selection_foreground: None,
            palette: DEFAULT_PALETTE,
            chrome: Chrome::default(),
        }
    }
}

/// Linear blend per channel: `t = 0` gives `a`, `t = 1` gives `b`.
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Rgb {
        r: ch(a.r, b.r),
        g: ch(a.g, b.g),
        b: ch(a.b, b.b),
    }
}

/// Perceived brightness on 0-1, from the simple `0.2126R + 0.7152G + 0.0722B` weights applied to
/// the gamma-encoded channels (no sRGB linearisation: only used to call a color dark or light).
fn luminance(c: Rgb) -> f32 {
    (0.2126 * c.r as f32 + 0.7152 * c.g as f32 + 0.0722 * c.b as f32) / 255.0
}

/// The window chrome (sidebar and status rings), derived from the terminal theme so the whole
/// window matches it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiColors {
    pub sidebar_background: Rgb,
    pub sidebar_border: Rgb,
    pub row_active: Rgb,
    pub row_hover: Rgb,
    pub text: Rgb,
    pub text_dim: Rgb,
    pub ring_idle: Rgb,
    pub ring_working: Rgb,
    pub ring_waiting: Rgb,
    pub ring_done: Rgb,
    /// The one accent: the selected row's fill, focus, drop lines, a hovered divider.
    pub accent: Rgb,
    /// Text and marks on the accent (the selected sidebar row's until M11i): `on_accent`.
    pub on_accent: Rgb,
    /// Meta text (numbers, times, the waiting question): quieter than `text_dim`, still readable.
    pub text_faint: Rgb,
    /// A plain 1 px line inside panels and settings (it split panes until M11i; since M11al
    /// panes in the one card are split by a `card_border` hairline).
    pub divider: Rgb,
    /// A waiting row's fill; `done_tint` is the same, subtler, for a finished one.
    pub waiting_tint: Rgb,
    pub done_tint: Rgb,
    /// A hovered waiting row's fill, and a hovered row of an overlay (palette, menu).
    pub waiting_hover: Rgb,
    pub panel_hover: Rgb,
    pub focus_ring: Rgb,
    /// Overlays (palette, popups): a surface raised above the window, its edge and its shadow.
    pub panel: Rgb,
    pub panel_border: Rgb,
    pub shadow: Rgb,
    /// Selected text in a box (the rename, filter and address boxes): the accent washed over
    /// the box, as strong as keeps the text readable.
    pub selection: Rgb,
    /// The tab colours (`TabColor::ALL` order), fitted to stand out on every surface as marks do.
    pub tab_colors: [Rgb; 11],
    /// The sidebar's avatars (M11r; back in part 10 of the chores after M11q), one per tab colour
    /// (`TabColor::ALL` order): a gradient of the colour (its top-left and bottom-right) and its
    /// letters' ink, held to `TEXT_MIN` on both ends.
    pub avatars: [(Rgb, Rgb, Rgb); 11],
    /// A raised card (each pane, the right sidebar; M11i): the terminal's own background.
    pub card: Rgb,
    /// What lies under macOS's own light rim at the window's edge (`panes::window_edge`; part 8 of
    /// the chores, your words: "the window edge border … almost the same as the outer background"):
    /// the rim adds light over it, so on a dark theme black, the darkest it can read; on a light
    /// theme the canvas (no line).
    pub window_edge: Rgb,
    /// A card's 1 px edge, quiet on the canvas (the sidebar colour) and on the card (the hairlines
    /// between panes and under bars; the card's own outer edge is the canvas colour since
    /// 2026-11-20).
    pub card_border: Rgb,
    /// M11ab rework (note 88): a finished command's soft surface, and the composer's shades,
    /// stepped from the terminal background toward its ink as your reference steps them: the
    /// outer box a little, the inner box more, each edge a little more again, the inner box's top
    /// edge most.
    pub card_surface: Rgb,
    /// A command card's 1 px edge (the designer's call: cards are the panel, edged).
    pub card_edge: Rgb,
    pub composer_outer: Rgb,
    pub composer_edge: Rgb,
    pub composer_inner: Rgb,
    /// The inner box's edge, lit from above (your reference, 2026-11-21): brightest along its
    /// top, softer down its sides.
    pub composer_glow_top: Rgb,
    pub composer_glow_bottom: Rgb,
    /// The model menu's current row (the lead designer's spec, 2026-11-22): the accent washed
    /// over the menu's fill, as strong as keeps its words (and the dim ones) readable.
    pub menu_current: Rgb,
    /// The model menu's divider and its ✓ (the lead designer's second pass, 2026-11-22): a line
    /// that shows on `composer_inner` (its edge nearly vanishes there on dark themes), and the
    /// accent held to show on the menu and on a hovered row.
    pub menu_rule: Rgb,
    pub menu_check: Rgb,
    /// The right-click menu's danger item (Move to Trash; batch 3, chore 4): the waiting colour
    /// held to read on the menu and on its lit row.
    pub menu_danger: Rgb,
    /// The branch pill in the composer's tab, under the pointer: a step over `composer_inner`.
    pub composer_pill_hover: Rgb,
    /// The Changes progress bar's unfilled track, on the repo card (`card_hover`; M11al Task 9).
    pub progress_track: Rgb,
    /// The card's shadow: `shadow` at this opacity (0-1).
    pub card_shadow_alpha: f32,
    /// M11al: the sidebar search box's fill, halfway from the canvas to the card.
    pub raised: Rgb,
    /// The right panel's surface inside the card (between the canvas and the card), its hovered
    /// tint and its selected tint (the `row_selected` formula on it): the Files, Changes and
    /// Graph rows' fills since M11al.
    pub side: Rgb,
    pub side_hover: Rgb,
    /// The right panel's tabs and header button, hovered and selected, and its filter field:
    /// neutral steps over `side` (the designer's redesign: 4 %, 8 %, 5 %).
    pub side_tab_hover: Rgb,
    pub side_tab_selected: Rgb,
    pub side_field: Rgb,
    pub side_selected: Rgb,
    /// The active tab's fill: a faint wash of the accent over the card.
    pub tab_active: Rgb,
    /// The other tabs (spec B-C): quieter than the shown one, a smaller step over the card;
    /// a little more under the pointer.
    pub tab_idle: Rgb,
    pub tab_idle_hover: Rgb,
    /// An inactive tab's title (your words, 2026-11-22: "inactive tab make the text more
    /// transparent"): a third of the way from faint text to its fill, held to a mark's floor.
    pub tab_idle_text: Rgb,
    /// The selected sidebar row's soft tint of the accent (its text keeps its own colours).
    pub row_selected: Rgb,
    /// A hovered and a selected fill on the card (tab hover, buttons, the repo card; the file
    /// tab's Wrap button and view switch).
    pub card_hover: Rgb,
    pub card_selected: Rgb,
    /// The Files tree's 1 px indent guides, quiet on `side` and its hover and selection.
    pub guide: Rgb,
    /// Command blocks' gutter bars (M11l), held to `MARK_MIN` on the terminal: a finished
    /// command (exit 0 or not reported), a failed one, a running one.
    pub block_ok: Rgb,
    pub block_failed: Rgb,
    pub block_running: Rgb,
    /// The selected sidebar row in a group's card (M11r): a neutral lift of the card.
    pub card_lift: Rgb,
    /// Under a dragged command block (M11aa Task 11): a pane tab that takes it (an agent's),
    /// and an agent tab's page. The accent washed over the bar and the card, as strong as
    /// keeps their text (and the tab's marks) readable.
    pub drop_tab: Rgb,
    pub drop_card: Rgb,
}

impl UiColors {
    /// Tab colour `c` in this theme.
    pub fn tab(&self, c: TabColor) -> Rgb {
        self.tab_colors[c as usize]
    }
}

/// What reads on the accent `accent` (the selected sidebar row's fill): of the theme's own
/// `background` and `foreground`, the one that contrasts more with it, pushed (hue kept) to
/// `TEXT_MIN` if it falls short.
pub fn on_accent(accent: Rgb, background: Rgb, foreground: Rgb) -> Rgb {
    let ink = if contrast(background, accent) >= contrast(foreground, accent) {
        background
    } else {
        foreground
    };
    ensure_contrast(ink, accent, TEXT_MIN)
}

/// How far the selection stands off each surface it is drawn over.
const SELECTION_SHOWS: f32 = 1.25;
/// The selection blue on a dark card and on a light one: macOS's own text selection colours
/// (your call, batch 3 chore 3: "blue apply everywhere … like a default color for text
/// blocking"), whatever the theme's accent.
pub const SELECTION_BLUE_DARK: Rgb = Rgb {
    r: 0x3f,
    g: 0x63,
    b: 0x8b,
};
pub const SELECTION_BLUE_LIGHT: Rgb = Rgb {
    r: 0xb3,
    g: 0xd7,
    b: 0xff,
};

/// The system blue a light theme's selection deepens toward when the pale blue won't show.
const SELECTION_BLUE_DEEP: Rgb = Rgb {
    r: 0x00,
    g: 0x7a,
    b: 0xff,
};

/// The selection over `base` (the card): the selection blue for its brightness. Where that won't
/// do, a light card deepens it toward the system blue in 5 % steps (to show), and either card
/// eases it toward `base` (for `ink` to read) — the first that keeps `ink` at `TEXT_MIN` and
/// shows (`SELECTION_SHOWS`) on every one of `surfaces`; then the first `ink` reads on (text
/// wins); at worst `base` itself, which the text reads on.
pub fn selection_wash(base: Rgb, ink: Rgb, surfaces: &[Rgb]) -> Rgb {
    let dark = luminance(base) < 0.5;
    let blue = if dark {
        SELECTION_BLUE_DARK
    } else {
        SELECTION_BLUE_LIGHT
    };
    let deeper = (1..=10)
        .filter(|_| !dark)
        .map(|k| mix(blue, SELECTION_BLUE_DEEP, 0.05 * k as f32));
    let eased = (1..=20).map(|k| mix(base, blue, 1.0 - 0.05 * k as f32));
    let washes: Vec<Rgb> = std::iter::once(blue).chain(deeper).chain(eased).collect();
    let shows = |w: Rgb| surfaces.iter().all(|&s| contrast(w, s) >= SELECTION_SHOWS);
    let reads = |w: Rgb| contrast(ink, w) >= TEXT_MIN;
    washes
        .iter()
        .copied()
        .find(|&w| reads(w) && shows(w))
        .or_else(|| washes.iter().copied().find(|&w| reads(w)))
        .unwrap_or(base)
}

thread_local! {
    /// The last theme `selected_ink` saw, and its 16 palette colours and foreground as drawn
    /// selected (made once per theme, not per frame).
    static SELECTED_INK: Cell<Option<(Theme, [Rgb; 17])>> = const { Cell::new(None) };
}

/// The colour a selected glyph of colour `fg` is drawn in on `theme`'s selection: its own where
/// it reads there (`TEXT_MIN`), else the chrome's text. The palette and the foreground are
/// looked up from a table made once per theme; any other colour (true colour) is worked out.
pub fn selected_ink(theme: &Theme, fg: Rgb) -> Rgb {
    let Some(bg) = theme.selection_background else {
        return fg;
    };
    let pick = |c: Rgb, text: Rgb| if contrast(c, bg) >= TEXT_MIN { c } else { text };
    let table = SELECTED_INK.with(|cache| match cache.get() {
        Some((t, table)) if t == *theme => table,
        _ => {
            let text = theme.ui().text;
            let mut table = [text; 17];
            for (slot, &c) in table.iter_mut().zip(theme.palette.iter()) {
                *slot = pick(c, text);
            }
            table[16] = pick(theme.foreground, text);
            cache.set(Some((*theme, table)));
            table
        }
    });
    let known = theme.palette.iter().chain([&theme.foreground]);
    match known.zip(table).find(|(c, _)| **c == fg) {
        Some((_, ink)) => ink,
        None => pick(fg, theme.ui().text),
    }
}

/// `fg` moved along its hue (see `ensure_contrast`) until it reaches `min` on every one of `bgs`.
/// The chrome's surfaces all sit on the same side of a foreground, so moving away from one never
/// loses another; the repeat is a guard for odd user themes where they don't.
pub(crate) fn readable(mut fg: Rgb, bgs: &[Rgb], min: f32) -> Rgb {
    for _ in 0..3 {
        let before = fg;
        for &bg in bgs {
            fg = ensure_contrast(fg, bg, min);
        }
        if fg == before {
            break;
        }
    }
    fg
}

thread_local! {
    /// The last theme `ui()` saw and its chrome colours.
    static UI_CACHE: Cell<Option<(Theme, UiColors)>> = const { Cell::new(None) };
    #[cfg(test)]
    static UI_COMPUTATIONS: Cell<usize> = const { Cell::new(0) };
}

/// How many times `ui_uncached` has run on this thread.
#[cfg(test)]
fn ui_computations() -> usize {
    UI_COMPUTATIONS.with(Cell::get)
}

impl Theme {
    /// Whether the background is dark (the chrome, and the browser windows, go dark with it).
    pub fn is_dark(&self) -> bool {
        luminance(self.background) < 0.5
    }

    /// The chrome colours. Surfaces are mixed from the theme; everything drawn on them is then
    /// pushed (hue kept) to the contrast floors in `ui_tokens`, so light themes read as well as
    /// dark ones.
    /// The window's canvas: the theme's own `chrome-canvas`, else derived: a dark one sinks well
    /// below the background; a light one dips toward the theme's own ink (black would turn it
    /// grey).
    fn window_canvas(&self) -> Rgb {
        let (bg, fg) = (self.background, self.foreground);
        // A quiet step (the palette chore, after the reference app's 1.1:1): dark 22 % toward
        // black (17 % until you agreed with the designer's flag: its edge got lost on a dim
        // display), light 5 % toward the ink (M11al sank it 42 % / 8 %).
        self.chrome.canvas.unwrap_or(if self.is_dark() {
            mix(bg, hex(0x000000), 0.22)
        } else {
            mix(bg, fg, 0.05)
        })
    }

    /// The dark-panel chore (B, 2026-11-21): the floating panel (the terminal) is the darker
    /// surface and the window the lighter: the window's canvas becomes the background and the
    /// theme's background the canvas. `resolve` applies it once (twice would switch back).
    pub fn with_dark_panel(mut self) -> Theme {
        let window = self.background;
        self.background = self.window_canvas();
        self.chrome.canvas = Some(window);
        self
    }

    pub fn ui(&self) -> UiColors {
        // The contrast math is about 8 % of a frame and `ui()` runs many times per render, so the
        // last theme's result is kept. The key is the whole `Theme` value, not a name, so a switch,
        // a light/dark change, a reload or a live edit of one colour all recompute.
        UI_CACHE.with(|cache| {
            if let Some((theme, ui)) = cache.get()
                && theme == *self
            {
                return ui;
            }
            let ui = self.ui_uncached();
            cache.set(Some((*self, ui)));
            ui
        })
    }

    fn ui_uncached(&self) -> UiColors {
        #[cfg(test)]
        UI_COMPUTATIONS.with(|n| n.set(n.get() + 1));
        let (bg, fg) = (self.background, self.foreground);
        let black = hex(0x000000);
        let white = hex(0xffffff);
        let dark = self.is_dark();
        // The sidebar colour is the window's canvas (M11al). Since the dark-panel chore a settled
        // theme (`resolve`) carries the window here and the darker panel as its background.
        let chrome = self.chrome;
        let canvas = self.window_canvas();
        // The sidebar colour before M11al. Text and selections keep mixing from it, and the
        // surfaces that were derived from it (rows, tints) are also kept as
        // "legacy" floors for text and marks, so the text hierarchy does not drift while the
        // canvas darkens (pinned by `dim_and_faint_text_keep_todays_values`).
        let base = if dark {
            mix(bg, black, 0.18)
        } else {
            mix(bg, fg, 0.04)
        };
        // M11al's floating card holds the panes; the attached sidebar sits between it and the
        // canvas; the sidebar's search box a half step from the canvas to the card.
        let card = bg;
        let card_lift = mix(card, fg, if dark { 0.10 } else { 0.07 });
        let raised = mix(canvas, card, 0.5);
        let side = mix(card, canvas, 0.33);
        let side_hover = mix(side, fg, 0.06);
        // Overlays are raised: a little lighter than the terminal on dark, near white on light.
        let panel = if dark {
            mix(bg, fg, 0.06)
        } else {
            mix(bg, white, 0.65)
        };
        // Held off the card it also sits on (a title-bar button's pressed fill; the palette
        // chore's lighter Latte panel had met it).
        let panel_hover = readable(mix(panel, fg, 0.08), &[panel, card], SOFT_LINE_MIN);
        // Rows are mixed from the sidebar they sit on, toward the ink: hover a little, active more.
        let rows_on = |on: Rgb| {
            (
                mix(on, fg, 0.06),
                mix(on, fg, if dark { 0.14 } else { 0.10 }),
            )
        };
        // A pressed or lifted row (a dragged row's copy): 14 % on every theme, clear of the
        // neutral 8 % selection (light themes had 10 %, which met it).
        let row_active = mix(canvas, fg, 0.14);
        // The designer's call: a quieter hover, kept apart from the neutral selection below.
        let row_hover = mix(canvas, fg, 0.04);
        // Nothing draws these since M11al Task 8 (no group cards, rows on the canvas); kept as
        // floors because without them Mocha's `text_faint` moves a step (9fa2b3 → 9fa2b2).
        let (legacy_hover, legacy_active) = rows_on(base);
        let plain = [
            base,
            legacy_hover,
            legacy_active,
            panel,
            panel_hover,
            bg,
            canvas,
            row_hover,
            row_active,
        ];
        let waiting = readable(chrome.waiting.unwrap_or(self.palette[1]), &plain, MARK_MIN);
        let done = readable(chrome.done.unwrap_or(self.palette[2]), &plain, MARK_MIN);
        // The card is the terminal; a hovered row on it (and, M11al, a hovered pane tab).
        let card_hover = mix(card, fg, 0.06);
        // What a sidebar colour `on` carries: a soft wash of the status colour (done is subtler:
        // it needs you less).
        let family = |on: Rgb| {
            let waiting_tint = mix(on, waiting, if dark { 0.12 } else { 0.08 });
            let done_tint = mix(on, done, if dark { 0.07 } else { 0.05 });
            let waiting_hover = mix(waiting_tint, fg, 0.06);
            [waiting_tint, done_tint, waiting_hover]
        };
        // Tints stay on the pre-M11al colour (the tinted rows are redrawn on `side`): from the
        // darker canvas they would press the text of a light theme together.
        let [waiting_tint, done_tint, waiting_hover] = family(base);
        // Every surface something is drawn on: rows, tinted rows, overlays, pane tabs. The
        // older ones come first, in their old order: `readable` moves a colour step by step, so
        // the order keeps the text's values where they were.
        let legacy_surfaces = [
            base,
            legacy_hover,
            legacy_active,
            panel,
            panel_hover,
            bg,
            waiting_tint,
            done_tint,
            waiting_hover,
        ];
        // The rows on the canvas, and M11al's: the canvas, the search box, the attached
        // sidebar and its hover, the lift.
        let fresh_surfaces = [
            row_hover, row_active, canvas, raised, side, side_hover, card_lift,
        ];
        let surfaces = [&legacy_surfaces[..], &fresh_surfaces[..]].concat();
        let mark = |c: Rgb| readable(c, &surfaces, MARK_MIN);
        let accent = mark(chrome.accent.unwrap_or(self.palette[4]));
        let ring_working = mark(chrome.working.unwrap_or(self.palette[3]));
        // A selection is a soft wash of the accent over its surface, lowered in 2 % steps while
        // the text (as it reads on the other surfaces) would fall below 4.5:1 on it. At 0 it is
        // the surface itself, which the text reads on.
        let plain_text = readable(
            fg,
            &[&legacy_surfaces[..], &[card_hover]].concat(),
            TEXT_MIN,
        );
        // 18 % on dark themes, 12 % on light ones, in 2 % steps.
        let steps: u8 = if dark { 9 } else { 6 };
        let tint = |on: Rgb| {
            (1..=steps)
                .rev()
                .map(|n| mix(on, accent, 0.02 * n as f32))
                .find(|&s| contrast(plain_text, s) >= TEXT_MIN)
                .unwrap_or(on)
        };
        // The designer's call: the selected sidebar row is neutral (the reference's), its
        // 2 pt accent bar the one accent mark.
        let row_selected = mix(canvas, fg, 0.08);
        let legacy_selected = tint(base);
        let card_selected = tint(card);
        let side_selected = tint(side);
        // The status marks read on the selections too: a theme's own accent (2026-11-20) can
        // make them darker than the blue one did (Latte's peach and green, on its mauve).
        let selections = [row_selected, legacy_selected, card_selected, side_selected];
        let ring_working = readable(ring_working, &selections, MARK_MIN);
        // Text reads on every surface, the new ones too.
        let text_surfaces = [
            &legacy_surfaces[..],
            &[card_hover, legacy_selected, card_selected, card_lift],
            &fresh_surfaces[..6],
            &[row_selected, side_selected],
        ]
        .concat();
        let text = |c: Rgb| readable(c, &text_surfaces, TEXT_MIN);
        // Dim text well apart from the full (the palette chore, after the reference app's grey
        // at about half way): half way, pushed up to its floor where it doesn't read.
        let text_dim = text(mix(base, fg, 0.50));
        let quiet = |c: Rgb, on: &[Rgb]| readable(c, on, QUIET_LINE_MIN);
        // The chrome's full text brighter than the terminal's (the palette chore, after the
        // reference app's near-white): toward white on a dark theme, toward black on a light,
        // so dim text has room below it. The terminal keeps the theme's own foreground.
        // 30 % (half way until you agreed with the designer's flag: brighter, it pulled the
        // eye off the terminal).
        let ink = text(mix(fg, if dark { white } else { black }, 0.30));
        // The designer's call: two greys, not three: faint is dim (rank below it by size and
        // place).
        let text_faint = text_dim;
        // Also text: the browser panel's error on the sidebar, and a waiting row's "Needs
        // input" on its tint (hovered or not) or, selected, on the selection's (M11i).
        let ring_waiting = readable(
            mark(waiting),
            &[
                canvas,
                base,
                waiting_tint,
                waiting_hover,
                row_selected,
                side_selected,
                legacy_selected,
            ],
            TEXT_MIN,
        );
        let ring_done = readable(mark(done), &selections, MARK_MIN);
        // Under a dragged command block (M11aa Task 11): a pane tab, and an agent tab's page
        // (the card). A wash of the accent (20 %; 8 % on the page), lowered in 2 % steps while
        // the text (and, on a tab, its status marks) would fall below its floor. At 0 it is
        // the surface itself, which they read on.
        let wash = |on: Rgb, most: f32, keep: &[(Rgb, f32)]| {
            (0..=10)
                .map(|n| mix(on, accent, (most - 0.02 * n as f32).max(0.0)))
                .find(|&s| keep.iter().all(|&(c, min)| contrast(c, s) >= min))
                .unwrap_or(on)
        };
        let words = [
            (ink, TEXT_MIN),
            (text_dim, TEXT_MIN),
            (text_faint, TEXT_MIN),
        ];
        let tab_marks = [
            (text_dim, MARK_MIN), // ring_idle
            (ring_working, MARK_MIN),
            (ring_waiting, MARK_MIN),
            (ring_done, MARK_MIN),
            (accent, MARK_MIN),
        ];
        // The active tab: the accent over the card at 10 % (8 % on light), lowered in 2 % steps
        // while the words or the tab's marks would fall below their floors. At 0 it is the card.
        // The designer's call: the shown pane tab neutral too, a lift of the card.
        let tab_active = mix(card, fg, 0.06);
        // The pane tab bars have no fill (M11al): a tab under a dragged block is washed over
        // the card.
        let drop_tab = wash(card, 0.20, &[&words[..], &tab_marks[..]].concat());
        let drop_card = wash(card, 0.08, &words);
        // On a dark theme softer (part 9 of the chores after M11q, your words: "make it darker all
        // those borders"): less of the ink, held at `SOFT_LINE_MIN` on everything it's drawn on.
        let card_border = if dark {
            readable(
                mix(bg, fg, 0.06),
                &[canvas, card, side, raised],
                SOFT_LINE_MIN,
            )
        } else {
            quiet(mix(bg, fg, 0.12), &[canvas, card, side])
        };
        let tab_colors = TabColor::ALL.map(|c| readable(mark(c.base()), &selections, MARK_MIN));
        // The avatars (M11r): a gradient of the colour over the card it mostly sits on, lit at
        // its top left; its letters a pale (dark: light) tint of the colour. A bright colour (a
        // yellow) is washed back in steps until its letters read on it.
        let avatars = tab_colors.map(|c| {
            let ink = if dark {
                mix(c, white, 0.78)
            } else {
                mix(c, black, 0.55)
            };
            let (lit, deep) = if dark { (0.62, 0.36) } else { (0.34, 0.20) };
            let ends = |n: f32| {
                let step = 0.04 * n;
                (
                    mix(card, c, (lit - step).max(0.0)),
                    mix(card, c, (deep - step).max(0.0)),
                )
            };
            let (top, bottom) = (0..=15)
                .map(|n| ends(n as f32))
                .find(|&(t, b)| contrast(ink, t) >= TEXT_MIN && contrast(ink, b) >= TEXT_MIN)
                .unwrap_or_else(|| ends(15.0));
            (top, bottom, readable(ink, &[top, bottom], TEXT_MIN))
        });
        // Your reference (2026-11-21, "the FEELS"): the box a whisper above the page (2.5 %),
        // the box you type in a step more (5.5 %), its edge lit from above (14 % along the top,
        // 8 % down the sides). Light: toward white, the light still from above (a white top,
        // a darker bottom).
        // The outer box a step darker since your words (2026-11-22: "make the outter background
        // … slighly darker", every theme): 1.2 % over the page dark (was 2.5), 20 % toward white
        // light (was 40). A light theme's top edge a plain line that shows on the near-white box
        // (your report the same day: it had vanished as white; the designer's call), its
        // bottom a step darker (still lit from above).
        let (composer_outer, composer_inner, composer_glow_top, composer_glow_bottom) = if dark {
            (
                mix(card, fg, 0.012),
                mix(card, fg, 0.055),
                mix(card, fg, 0.14),
                mix(card, fg, 0.08),
            )
        } else {
            let inner = mix(card, white, 0.80);
            let top = readable(mix(card, fg, 0.06), &[inner], SOFT_LINE_MIN);
            (mix(card, white, 0.20), inner, top, mix(top, fg, 0.06))
        };
        // One selection blue on every surface and theme (batch 3, chore 3; the terminal's
        // too, `resolve`): visible on the page, the box fill and the sidebar.
        let selection = selection_wash(card, ink, &[card, composer_inner, canvas]);
        UiColors {
            sidebar_background: canvas,
            sidebar_border: quiet(mix(canvas, fg, 0.12), &[canvas, bg]),
            row_active,
            row_hover,
            text: ink,
            text_dim,
            ring_idle: text_dim,
            ring_working,
            ring_waiting,
            ring_done,
            accent,
            on_accent: on_accent(accent, bg, fg),
            text_faint,
            divider: quiet(mix(bg, fg, 0.16), &[bg]),
            waiting_tint,
            done_tint,
            waiting_hover,
            panel_hover,
            focus_ring: accent,
            panel,
            panel_border: quiet(mix(panel, fg, 0.16), &[panel, bg]),
            // Overlays' shadow, drawn with transparency: black on dark, the ink darkened on light.
            shadow: if dark { black } else { mix(fg, black, 0.5) },
            selection,
            tab_colors,
            avatars,
            card,
            card_border,
            // The designer's call: a card is the panel with a hairline edge.
            card_surface: card,
            card_edge: readable(mix(card, fg, 0.08), &[card], SOFT_LINE_MIN),
            // Raised over the panel, lighter on every theme (the designer's call): dark, steps
            // toward the ink; light, toward white (an input field). The outer edge held to
            // `SOFT_LINE_MIN` on what it divides; the inner box has no edge (the designer: its
            // fill on the outer's sets it apart).
            composer_outer,
            composer_edge: readable(
                mix(card, fg, if dark { 0.07 } else { 0.10 }),
                &[card, composer_outer],
                SOFT_LINE_MIN,
            ),
            composer_inner,
            composer_glow_top,
            composer_glow_bottom,
            menu_current: {
                let start = if dark { 0.12 } else { 0.08 };
                (0..=6)
                    .map(|k| mix(composer_inner, accent, start - 0.02 * k as f32))
                    .find(|&c| {
                        contrast(ink, c) >= TEXT_MIN
                            && contrast(text_dim, c) >= TEXT_MIN
                            && contrast(accent, c) >= MARK_MIN
                    })
                    .unwrap_or(composer_inner)
            },
            composer_pill_hover: mix(composer_inner, fg, 0.05),
            menu_rule: readable(
                mix(composer_inner, fg, 0.08),
                &[composer_inner],
                SOFT_LINE_MIN,
            ),
            menu_check: readable(
                accent,
                &[composer_inner, mix(composer_inner, fg, 0.05)],
                MARK_MIN,
            ),
            menu_danger: readable(ring_waiting, &[panel, panel_hover], TEXT_MIN),
            window_edge: if dark { black } else { canvas },
            progress_track: quiet(mix(card_hover, fg, 0.12), &[card_hover]),
            // No shadow since the dark-panel chore (your words: "sidebar background color and the
            // floating panel background … should be same"): the panel stands out by its colour,
            // and a shadow darkened the 8 pt of window around it.
            card_shadow_alpha: 0.0,
            raised,
            side,
            side_hover,
            side_tab_hover: mix(side, fg, 0.04),
            side_tab_selected: mix(side, fg, 0.08),
            side_field: mix(side, fg, 0.05),
            side_selected,
            tab_active,
            // Closer to the card (your words, 2026-11-22: "more darker/transparent").
            tab_idle: mix(card, fg, 0.012),
            tab_idle_hover: mix(card, fg, 0.035),
            tab_idle_text: {
                let idle = mix(card, fg, 0.012);
                readable(
                    mix(text_faint, idle, 0.33),
                    &[idle, mix(card, fg, 0.035)],
                    MARK_MIN,
                )
            },
            row_selected,
            card_hover,
            card_selected,
            guide: quiet(mix(side, fg, 0.12), &[side, side_hover, side_selected]),
            block_ok: ensure_contrast(self.palette[8], bg, MARK_MIN),
            block_failed: ensure_contrast(self.palette[1], bg, MARK_MIN),
            block_running: ensure_contrast(ring_working, bg, MARK_MIN),
            card_lift,
            drop_tab,
            drop_card,
        }
    }
}

/// A foreground drawn on a background, and the contrast it must reach.
#[cfg(any(test, feature = "ui-shots"))]
#[derive(Clone, Copy, Debug)]
pub struct DrawnPair {
    pub fg_name: &'static str,
    pub fg: Rgb,
    pub bg_name: &'static str,
    pub bg: Rgb,
    pub min: f32,
}

#[cfg(any(test, feature = "ui-shots"))]
impl Theme {
    /// Every chrome colour pair the UI draws, with its floor: what the contrast test checks and
    /// the token swatch board shows. A UI change that draws a token on a new surface adds it here.
    pub fn drawn_pairs(&self) -> Vec<DrawnPair> {
        let ui = self.ui();
        // Rows, tinted rows, overlays and pane tab bars (on the sidebar colour).
        let surfaces = [
            ("sidebar", ui.sidebar_background),
            ("row_hover", ui.row_hover),
            ("row_active", ui.row_active),
            ("waiting_tint", ui.waiting_tint),
            ("done_tint", ui.done_tint),
            ("waiting_hover", ui.waiting_hover),
            ("panel", ui.panel),
            ("panel_hover", ui.panel_hover),
            ("terminal", self.background),
            // M11al: the search box, the attached sidebar and its hover (marks read on these).
            ("raised", ui.raised),
            ("side", ui.side),
            ("side_hover", ui.side_hover),
        ];
        let text = [
            ("text", ui.text),
            ("text_dim", ui.text_dim),
            ("text_faint", ui.text_faint),
        ];
        let marks = [
            ("ring_idle", ui.ring_idle),
            ("ring_working", ui.ring_working),
            ("ring_waiting", ui.ring_waiting),
            ("ring_done", ui.ring_done),
            ("accent", ui.accent),
            ("focus_ring", ui.focus_ring),
        ];
        let pair = |(fg_name, fg): (&'static str, Rgb), (bg_name, bg): (&'static str, Rgb), min| {
            DrawnPair {
                fg_name,
                fg,
                bg_name,
                bg,
                min,
            }
        };
        // Tab colours are drawn as dots wherever a mark is (rows, palette, menu).
        let tabs: Vec<(&'static str, Rgb)> = TabColor::ALL.map(|c| (c.name(), ui.tab(c))).into();
        // M11i's surfaces. The selected sidebar row keeps its marks and tab dot in their own
        // colours, so they are checked there too.
        let row_selected = ("row_selected", ui.row_selected);
        let side_selected = ("side_selected", ui.side_selected);
        // Text-only here: no status mark or tab colour is drawn on these. `card_selected` is the
        // file tab's Wrap button and view switch (the Files tree's selected row moved to
        // `side_selected` in M11al). Tab colours must stay off it: Mocha's purple is 2.94:1 there.
        let text_only = [
            ("card_selected", ui.card_selected),
            // An agent tab's page under a dragged command block (M11aa Task 11).
            ("drop_card", ui.drop_card),
        ];
        // The pane tab bars (M11al: no fill, the card shows through): their titles, glyphs and
        // buttons, and a busy tab's status dot, on the card ("terminal", above), a hovered tab
        // or button (`card_hover`), the icon tile
        // (`card_lift`), the shown tab (`tab_active`), and a tab under a dragged command block
        // (`drop_tab`, M11aa Task 11); no tab colours.
        let tab_bars = [
            ("card_hover", ui.card_hover),
            ("card_lift", ui.card_lift),
            ("drop_tab", ui.drop_tab),
            ("tab_active", ui.tab_active),
            ("tab_idle", ui.tab_idle),
            ("tab_idle_hover", ui.tab_idle_hover),
        ];
        let marked: Vec<_> = surfaces
            .iter()
            .copied()
            .chain([row_selected, side_selected])
            .collect();
        let mark_room: Vec<_> = marked.iter().copied().chain(tab_bars).collect();
        let written: Vec<_> = mark_room.iter().copied().chain(text_only).collect();
        let mut pairs = vec![];
        for (fgs, min, on) in [
            (&text[..], TEXT_MIN, &written),
            (&marks[..], MARK_MIN, &mark_room),
            (&tabs[..], MARK_MIN, &marked),
        ] {
            for &fg in fgs {
                for &bg in on {
                    pairs.push(pair(fg, bg, min));
                }
            }
        }
        // Text and marks on the accent (the selected sidebar row until M11i gave it a tint).
        pairs.push(pair(
            ("on_accent", ui.on_accent),
            ("accent", ui.accent),
            TEXT_MIN,
        ));
        // Selected text in a box.
        pairs.push(pair(
            ("text", ui.text),
            ("selection", ui.selection),
            TEXT_MIN,
        ));
        // The browser panel prints its error in the waiting colour, as text.
        pairs.push(pair(
            ("ring_waiting", ui.ring_waiting),
            surfaces[0],
            TEXT_MIN,
        ));
        // A waiting sidebar row's "Needs input" (M11i), as text on its tint, hovered or not,
        // and on the selection's tint when it's selected.
        for on in [
            ("waiting_tint", ui.waiting_tint),
            ("waiting_hover", ui.waiting_hover),
            row_selected,
            side_selected,
        ] {
            pairs.push(pair(("ring_waiting", ui.ring_waiting), on, TEXT_MIN));
        }
        let terminal = ("terminal", self.background);
        let lines = [
            // Also the line between pane tabs (M11b), drawn on the bar's colour only.
            (("sidebar_border", ui.sidebar_border), surfaces[0]),
            (("sidebar_border", ui.sidebar_border), terminal),
            (("divider", ui.divider), terminal),
            (("panel_border", ui.panel_border), ("panel", ui.panel)),
            (("panel_border", ui.panel_border), terminal),
            // A card's edge on the canvas and on the card; the Files tree's guides on the panel's
            // fills (M11al Task 10).
            (("card_border", ui.card_border), surfaces[0]),
            (("card_border", ui.card_border), ("card", ui.card)),
            (("card_border", ui.card_border), ("side", ui.side)),
            // The sidebar's search box's edge on its own fill (M11al Task 7).
            (("card_border", ui.card_border), ("raised", ui.raised)),
            (("guide", ui.guide), ("side", ui.side)),
            (("guide", ui.guide), ("side_hover", ui.side_hover)),
            (("guide", ui.guide), ("side_selected", ui.side_selected)),
            // The Changes progress bar's unfilled track on the repo card (M11al Task 9).
            (
                ("progress_track", ui.progress_track),
                ("card_hover", ui.card_hover),
            ),
        ];
        // The card's border on a dark theme is softer (part 9 of the chores after M11q).
        let dark = self.is_dark();
        for (line, bg) in lines {
            let min = if dark && line.0 == "card_border" {
                SOFT_LINE_MIN
            } else {
                QUIET_LINE_MIN
            };
            pairs.push(pair(line, bg, min));
        }
        // The sidebar's avatars' letters on both ends of their gradients (M11r).
        for (c, (top, bottom, ink)) in TabColor::ALL.into_iter().zip(ui.avatars) {
            pairs.push(pair(("avatar_ink", ink), (c.name(), top), TEXT_MIN));
            pairs.push(pair(("avatar_ink", ink), (c.name(), bottom), TEXT_MIN));
        }
        // A waiting row's Open button: the sidebar's colour on the waiting colour (M11r).
        pairs.push(pair(
            ("sidebar_background", ui.sidebar_background),
            ("ring_waiting", ui.ring_waiting),
            TEXT_MIN,
        ));
        pairs
    }
}

/// `#rrggbb` or `rrggbb`, any case. Everything else (names, 3-digit hex) is `None`.
pub fn parse_color(s: &str) -> Option<Rgb> {
    let s = s.trim();
    let s = s.strip_prefix('#').unwrap_or(s);
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(s, 16).ok().map(hex)
}

/// A palette index: decimal, or with a `0x`/`0o`/`0b` prefix.
fn parse_index(s: &str) -> Option<usize> {
    let s = s.trim();
    let (digits, radix) = if let Some(r) = s.strip_prefix("0x") {
        (r, 16)
    } else if let Some(r) = s.strip_prefix("0o") {
        (r, 8)
    } else if let Some(r) = s.strip_prefix("0b") {
        (r, 2)
    } else {
        (s, 10)
    };
    usize::from_str_radix(digits, radix).ok()
}

fn skip(key: &str, value: &str) {
    eprintln!("[fuxx] config: ignoring bad value for `{key}`: {value:?}");
}

/// Set a required color: empty resets to `default`, a bad value is skipped.
fn set_color(slot: &mut Rgb, e: &Entry, default: Rgb) {
    if e.value.is_empty() {
        *slot = default;
    } else if let Some(c) = parse_color(&e.value) {
        *slot = c;
    } else {
        skip(&e.key, &e.value);
    }
}

/// Set an optional color: empty or `cell-*` clears it, a bad value is skipped.
fn set_optional(slot: &mut Option<Rgb>, e: &Entry) {
    if e.value.is_empty() || e.value == "cell-foreground" || e.value == "cell-background" {
        *slot = None;
    } else if let Some(c) = parse_color(&e.value) {
        *slot = Some(c);
    } else {
        skip(&e.key, &e.value);
    }
}

/// Apply the color keys of `entries` to `theme`, in order. Other keys are ignored.
pub fn apply(theme: &mut Theme, entries: &[Entry]) {
    for e in entries {
        match e.key.as_str() {
            "background" => set_color(&mut theme.background, e, DEFAULT_BACKGROUND),
            "foreground" => set_color(&mut theme.foreground, e, DEFAULT_FOREGROUND),
            "cursor-color" => set_optional(&mut theme.cursor, e),
            "cursor-text" => set_optional(&mut theme.cursor_text, e),
            "selection-background" => set_optional(&mut theme.selection_background, e),
            "selection-foreground" => set_optional(&mut theme.selection_foreground, e),
            "chrome-accent" => set_optional(&mut theme.chrome.accent, e),
            "chrome-canvas" => set_optional(&mut theme.chrome.canvas, e),
            "chrome-working" => set_optional(&mut theme.chrome.working, e),
            "chrome-waiting" => set_optional(&mut theme.chrome.waiting, e),
            "chrome-done" => set_optional(&mut theme.chrome.done, e),
            "palette" => {
                if e.value.is_empty() {
                    theme.palette = DEFAULT_PALETTE;
                    continue;
                }
                let parsed = e
                    .value
                    .split_once('=')
                    .and_then(|(n, c)| Some((parse_index(n)?, parse_color(c)?)));
                match parsed {
                    Some((n, c)) if n < 16 => theme.palette[n] = c,
                    Some(_) => {} // 16..=255 are not stored
                    None => skip(&e.key, &e.value),
                }
            }
            _ => {}
        }
    }
}

/// Pick the theme name from a `theme` value: plain, or `light:A,dark:B` in either order.
fn pick_theme_name(value: &str, dark: bool) -> Option<String> {
    let want = if dark { "dark" } else { "light" };
    if value.contains("light:") || value.contains("dark:") {
        value.split(',').find_map(|part| {
            let (k, v) = part.split_once(':')?;
            (k.trim() == want).then(|| v.trim().to_string())
        })
    } else {
        Some(value.trim().to_string())
    }
}

/// Defaults, then the named theme (if any), then the user's own entries on top.
pub fn resolve(
    entries: &[Entry],
    dark: bool,
    read_theme: &dyn Fn(&str) -> Option<String>,
) -> Theme {
    let mut theme = Theme::default();
    let name = entries
        .iter()
        .rev()
        .find(|e| e.key == "theme")
        .and_then(|e| pick_theme_name(&e.value, dark))
        .filter(|n| !n.is_empty());
    if let Some(name) = name {
        let path_like = name.contains('/') && !Path::new(&name).is_absolute();
        let text = if path_like || name == "." || name == ".." {
            None
        } else {
            read_theme(&name)
        };
        match text {
            Some(text) => {
                let inner: Vec<Entry> = parse(&text)
                    .into_iter()
                    .filter(|e| e.key != "theme" && e.key != "config-file")
                    .collect();
                apply(&mut theme, &inner);
            }
            None => eprintln!(
                "[fuxx] config: theme {name:?} not found, using defaults (built in: {})",
                BUILTIN_THEMES.join(", ")
            ),
        }
    }
    // Your own `background` without your own `chrome-canvas`: the theme's canvas was picked for
    // its background, not yours, so the panel is derived from yours (dark-panel chore).
    let own = |key: &str| {
        entries
            .iter()
            .any(|e| e.key == key && !e.value.trim().is_empty())
    };
    if own("background") && !own("chrome-canvas") {
        theme.chrome.canvas = None;
    }
    apply(&mut theme, entries);
    let mut theme = theme.with_dark_panel();
    // One selection everywhere (batch 3, chore 3): the terminal's is the chrome's wash, its
    // glyphs kept where they read (`selected_ink`), over whatever a theme file set; only your
    // own `selection-background` wins (with whatever foreground goes with it).
    if !own("selection-background") {
        theme.selection_background = Some(theme.ui().selection);
        if !own("selection-foreground") {
            theme.selection_foreground = None;
        }
    }
    theme
}

/// The folder for the user's own theme files: `{XDG_CONFIG_HOME or ~/.config}/fuxx/themes`.
pub fn user_theme_dir(home: &Path, xdg_config_home: Option<&Path>) -> PathBuf {
    xdg_config_home
        .map(Path::to_path_buf)
        .unwrap_or_else(|| home.join(".config"))
        .join("fuxx/themes")
}

/// The themes built into fuxx (from iTerm2-Color-Schemes, MIT; see `assets/themes/`).
pub const BUILTIN_THEMES: [&str; 6] = [
    "Catppuccin Mocha",
    "Catppuccin Latte",
    "Dracula",
    "Nord",
    "Gruvbox Dark",
    "TokyoNight",
];

/// The text of a built-in theme: the upstream file, then fuxx's own chrome colours for it
/// (`assets/themes/chrome/`, from the theme's official palette; 2026-11-20). The name match is
/// exact and case-sensitive.
pub fn builtin_theme(name: &str) -> Option<&'static str> {
    macro_rules! with_chrome {
        ($file:literal) => {
            concat!(
                include_str!(concat!("../../../assets/themes/", $file)),
                "\n",
                include_str!(concat!("../../../assets/themes/chrome/", $file)),
            )
        };
    }
    Some(match name {
        "Catppuccin Mocha" => with_chrome!("Catppuccin Mocha"),
        "Catppuccin Latte" => with_chrome!("Catppuccin Latte"),
        "Dracula" => with_chrome!("Dracula"),
        "Nord" => with_chrome!("Nord"),
        "Gruvbox Dark" => with_chrome!("Gruvbox Dark"),
        "TokyoNight" => with_chrome!("TokyoNight"),
        _ => return None,
    })
}

/// Every built-in theme, resolved as `theme = <name>` does, and the default theme (for the
/// contrast tests here and in the UI pieces that push colours on their own surfaces).
#[cfg(test)]
pub(crate) fn every_theme() -> Vec<(&'static str, Theme)> {
    let entries = |text: &str| crate::settings::parse(text);
    let mut all: Vec<_> = BUILTIN_THEMES
        .iter()
        .map(|&name| {
            let t = resolve(&entries(&format!("theme = {name}")), true, &|n| {
                builtin_theme(n).map(str::to_string)
            });
            (name, t)
        })
        .collect();
    all.push(("default", resolve(&[], true, &|_| None)));
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Entry;
    use crate::ui_tokens::{contrast, hue};
    use std::path::{Path, PathBuf};

    const MOCHA: &str = "palette = 1=#f38ba8\nbackground = #1e1e2e\nforeground = #cdd6f4\ncursor-color = #f5e0dc\nselection-background = #585b70\ntheme = Nested\nconfig-file = evil";
    fn entries(text: &str) -> Vec<Entry> {
        crate::settings::parse(text)
    }
    fn read(name: &str) -> Option<String> {
        (name == "Catppuccin Mocha").then(|| MOCHA.to_string())
    }

    /// Batch 3, chore 4: the menu's Move to Trash reads on the menu and on its lit row, on every
    /// theme, and is the waiting colour's family (not the text).
    #[test]
    fn the_menus_danger_reads_on_the_menu_and_its_lit_row_on_every_theme() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            for on in [ui.panel, ui.panel_hover] {
                assert!(
                    contrast(ui.menu_danger, on) >= TEXT_MIN,
                    "{name}: {:?} on {on:?}",
                    ui.menu_danger
                );
            }
            assert_ne!(ui.menu_danger, ui.text, "{name}");
        }
    }

    /// Chore 2026-11-20 (your call: "give each theme its own chrome colours"): a theme sets its
    /// chrome's accent, canvas and status colours with `chrome-*` keys; empty clears one.
    #[test]
    fn a_theme_can_set_its_own_chrome_colours() {
        let mut t = Theme::default();
        apply(
            &mut t,
            &entries(
                "chrome-accent = #cba6f7\nchrome-canvas = #11111b\nchrome-working = #fab387\n\
                 chrome-waiting = #f38ba8\nchrome-done = #a6e3a1",
            ),
        );
        assert_eq!(
            t.chrome,
            Chrome {
                accent: Some(hex(0xcba6f7)),
                canvas: Some(hex(0x11111b)),
                working: Some(hex(0xfab387)),
                waiting: Some(hex(0xf38ba8)),
                done: Some(hex(0xa6e3a1)),
            }
        );
        apply(&mut t, &entries("chrome-accent =\nchrome-done = nope"));
        assert_eq!(t.chrome.accent, None, "empty clears it");
        assert_eq!(t.chrome.done, Some(hex(0xa6e3a1)), "a bad value is skipped");
    }

    /// The chrome's own colours replace the derived ones (held to the same floors: these read).
    #[test]
    fn a_themes_chrome_colours_replace_the_derived_ones() {
        let mut t = Theme {
            background: hex(0x1e1e2e),
            foreground: hex(0xcdd6f4),
            ..Theme::default()
        };
        let derived = t.ui();
        t.chrome = Chrome {
            accent: Some(hex(0xcba6f7)),
            canvas: Some(hex(0x11111b)),
            working: Some(hex(0xfab387)),
            waiting: Some(hex(0xf38ba8)),
            done: Some(hex(0xa6e3a1)),
        };
        let ui = t.ui();
        assert_eq!(ui.sidebar_background, hex(0x11111b));
        assert_eq!(ui.accent, hex(0xcba6f7));
        assert_eq!(ui.ring_working, hex(0xfab387));
        assert_eq!(ui.ring_waiting, hex(0xf38ba8));
        assert_eq!(ui.ring_done, hex(0xa6e3a1));
        assert_ne!(ui.accent, derived.accent, "not the theme's blue");
    }

    /// Every built-in theme has its own chrome (2026-11-20), and its accent stands apart from
    /// its status colours (one accent; colour otherwise means status).
    #[test]
    fn every_builtin_theme_has_its_own_chrome() {
        for (name, theme) in every_theme() {
            if name == "default" {
                continue;
            }
            let c = theme.chrome;
            let all = [c.accent, c.canvas, c.working, c.waiting, c.done];
            assert!(all.iter().all(Option::is_some), "{name}: {c:?}");
            let ui = theme.ui();
            for (what, status) in [
                ("working", ui.ring_working),
                ("waiting", ui.ring_waiting),
                ("done", ui.ring_done),
            ] {
                let d = (hue(ui.accent) - hue(status)).abs();
                let d = d.min(360.0 - d);
                assert!(d >= 25.0, "{name}: the accent {d}° from {what}");
            }
        }
    }

    /// M11ab rework: the card surface and the composer step up from the terminal background
    /// (outer box, inner box, their edges, the inner box's top edge lightest), each apart from
    /// the one below; text reads on every one of them, in every theme.
    #[test]
    fn the_composer_and_cards_step_up_and_text_reads() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            let bg = theme.background;
            let steps = [
                ("outer", ui.composer_outer, bg),
                ("inner", ui.composer_inner, ui.composer_outer),
                ("outer edge", ui.composer_edge, ui.composer_outer),
                ("card edge", ui.card_edge, ui.card_surface),
            ];
            for (what, c, below) in steps {
                assert_ne!(c, below, "{name}: {what} stands apart");
            }
            // (A dark theme's lit top: `the_composer_is_raised`; a card is the panel since the
            // designer's call.)
            for (what, on) in [
                ("card surface", ui.card_surface),
                ("outer", ui.composer_outer),
                ("inner", ui.composer_inner),
            ] {
                for (ink, c) in [("text", ui.text), ("text_dim", ui.text_dim)] {
                    let r = contrast(c, on);
                    assert!(r >= TEXT_MIN, "{name}: {ink} on {what} is {r:.2}");
                }
            }
        }
    }

    /// The palette chore (your words: "learn this app's color palette", then "yes adapt it"):
    /// what you work in on the panel is raised, lighter than the panel: the composer's outer box,
    /// then its inner box; its edges lighter than its fill, the inner box's top the lightest.
    #[test]
    fn the_composer_is_raised() {
        // The designer's call (your words: "I'd go with that agent suggestion"): raised is
        // lighter on every theme, a light one's inner box near white like an input field; a
        // dark one's top edge lit, a light one's top edge its plain edge (a lit line vanishes
        // on white); its edges show on what they divide.
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            let l = luminance;
            assert!(
                l(ui.composer_outer) > l(theme.background),
                "{name}: outer over the panel"
            );
            assert!(
                l(ui.composer_inner) > l(ui.composer_outer),
                "{name}: inner over the outer"
            );
            for (what, edge, on) in [
                ("outer edge", ui.composer_edge, theme.background),
                ("outer edge", ui.composer_edge, ui.composer_outer),
            ] {
                let r = contrast(edge, on);
                assert!(r >= SOFT_LINE_MIN, "{name}: {what} {r:.2}");
            }
        }
    }

    /// The designer's right-panel redesign: its tabs, header button and filter field are
    /// neutral steps above the panel's `side` (hover 4 %, selected 8 %, the field 5 %), and text
    /// reads on all of them.
    #[test]
    fn the_right_panel_steps_are_neutral() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            let fg = theme.foreground;
            assert_eq!(ui.side_tab_hover, mix(ui.side, fg, 0.04), "{name}");
            assert_eq!(ui.side_tab_selected, mix(ui.side, fg, 0.08), "{name}");
            assert_eq!(ui.side_field, mix(ui.side, fg, 0.05), "{name}");
            for on in [ui.side_tab_hover, ui.side_tab_selected, ui.side_field] {
                for ink in [ui.text, ui.text_dim] {
                    let r = contrast(ink, on);
                    assert!(r >= TEXT_MIN, "{name}: {r:.2}");
                }
            }
        }
    }

    /// The folder-tab composer: the branch pill under the pointer is a step over the pills'
    /// `composer_inner` (5 % toward the ink), and its text still reads.
    #[test]
    fn the_composer_pill_hover_is_a_step_over_the_pills() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            assert_eq!(
                ui.composer_pill_hover,
                mix(ui.composer_inner, theme.foreground, 0.05)
            );
            let r = contrast(ui.text, ui.composer_pill_hover);
            assert!(r >= TEXT_MIN, "{name}: {r:.2}");
        }
    }

    /// The designer's call: a command card is the panel with a hairline edge (the reference's
    /// edged cards), not a fill lighter than the composer you type in.
    #[test]
    fn cards_are_edged_not_filled() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            assert_eq!(ui.card_surface, theme.background, "{name}");
            let r = contrast(ui.card_edge, ui.card_surface);
            assert!(r >= SOFT_LINE_MIN, "{name}: {r:.2}");
        }
    }

    /// The designer's call: selection is neutral (the reference's), the accent kept for the
    /// 2 pt bar at the selected row's left; faint text is dim text (two greys, rank by size).
    #[test]
    fn selection_is_neutral_and_faint_is_dim() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            let fg = theme.foreground;
            assert_eq!(
                ui.row_selected,
                mix(ui.sidebar_background, fg, 0.08),
                "{name}"
            );
            assert_eq!(ui.row_hover, mix(ui.sidebar_background, fg, 0.04), "{name}");
            assert_eq!(ui.tab_active, mix(ui.card, fg, 0.06), "{name}");
            assert_eq!(ui.text_faint, ui.text_dim, "{name}");
            // A lifted or pressed row (a dragged row's copy) stands clear of the selection.
            let r = contrast(ui.row_active, ui.row_selected);
            assert!(r >= 1.05, "{name}: row_active on the selection {r:.3}");
        }
    }

    /// The palette chore: a pressed or hovered title-bar button's fill (`panel_hover`) shows on
    /// the panel it sits on in every theme (Latte's lighter panel had met it).
    #[test]
    fn panel_hover_shows_on_the_panel() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            let r = contrast(ui.panel_hover, ui.card);
            assert!(r >= SOFT_LINE_MIN, "{name}: {r:.3}");
        }
    }

    /// The palette chore: the panel a quiet step below the window, as the reference app's
    /// (`#23241f` in `#2a2b26`, 1.1:1), not a deep well.
    #[test]
    fn the_panel_is_a_small_step_below_the_window() {
        for (name, theme) in every_theme() {
            let r = contrast(theme.background, theme.ui().sidebar_background);
            assert!((1.05..=1.25).contains(&r), "{name}: {r:.2}");
        }
    }

    /// The palette chore: dim text keeps its distance from the full text (the reference app's
    /// `#878781` under `#f7f7f0`), as far as reading on every surface allows: 1.5:1 or more in
    /// every theme with the chrome text at 30 % (Mocha 1.98, Latte 1.64, Nord 1.56; Latte was
    /// 1.12 before the palette chore).
    #[test]
    fn dim_text_keeps_its_distance() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            let gap = contrast(ui.text, ui.text_dim);
            assert!(gap >= 1.5, "{name}: text to dim {gap:.2}");
        }
    }

    /// The dark-panel chore (your words: "It supposed to be darker in the floating panel and the
    /// window background is ligher. Can we switch it?", then B): the panel (the terminal) is
    /// the darker surface, the window (the sidebar) the lighter, in every theme.
    #[test]
    fn the_panel_is_darker_than_the_window() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            assert!(
                luminance(theme.background) < luminance(ui.sidebar_background),
                "{name}: panel {:?} window {:?}",
                theme.background,
                ui.sidebar_background
            );
        }
    }

    /// The switch moves the two colours as they are: the theme's own canvas becomes the panel,
    /// its background the window.
    #[test]
    fn mocha_and_latte_switch_their_two_colours() {
        let themes = every_theme();
        let named = |name: &str| themes.iter().find(|(n, _)| *n == name).unwrap().1;
        // The palette chore: the panel a quiet step from the window (dark 17 % toward black,
        // light 5 % toward the ink), not the theme's deep canvas.
        let mocha = named("Catppuccin Mocha");
        assert_eq!(mocha.background, mix(hex(0x1e1e2e), hex(0x000000), 0.22));
        assert_eq!(mocha.ui().sidebar_background, hex(0x1e1e2e));
        let latte = named("Catppuccin Latte");
        assert_eq!(latte.background, mix(hex(0xeff1f5), hex(0x4c4f69), 0.05));
        assert_eq!(latte.ui().sidebar_background, hex(0xeff1f5));
    }

    /// A theme with no canvas of its own: the panel is today's derived canvas (dark: 42 % toward
    /// black), the window its background.
    #[test]
    fn a_theme_without_a_canvas_derives_its_panel() {
        let t = resolve(
            &crate::settings::parse("background = #202020"),
            true,
            &|_| None,
        );
        assert_eq!(t.background, mix(hex(0x202020), hex(0x000000), 0.22));
        assert_eq!(t.ui().sidebar_background, hex(0x202020));
    }

    /// M11r's coloured avatars, back in part 10 of the chores after M11q (your words: "it has
    /// colorful avatars, why we dont do that?"): each tile is a gradient of its colour whose
    /// letters read on both ends, and it shows apart from the card.
    #[test]
    fn every_avatar_tile_is_coloured_and_its_letters_read() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            for (c, (top, bottom, ink)) in TabColor::ALL.into_iter().zip(ui.avatars) {
                assert!(contrast(ink, top) >= TEXT_MIN, "{name} {c:?}: on its top");
                assert!(
                    contrast(ink, bottom) >= TEXT_MIN,
                    "{name} {c:?}: on its bottom"
                );
                assert_ne!(top, ui.card, "{name} {c:?}: a coloured tile");
            }
        }
    }

    /// Chore 2026-11-20, part 9 (your words: "make it darker all those borders"): on a dark theme
    /// the card's border (the sidebar's lines and boxes, the hairlines in the card) sits closer to
    /// what it's drawn on, yet still shows (`SOFT_LINE_MIN`).
    #[test]
    fn dark_theme_borders_are_darker_but_still_show() {
        for (name, theme) in every_theme() {
            if !theme.is_dark() {
                continue;
            }
            let ui = theme.ui();
            let on_card = contrast(ui.card_border, ui.card);
            let on_canvas = contrast(ui.card_border, ui.sidebar_background);
            // (Before: 1.48 to 1.76.) Quiet on the lighter surface, a little more apart on the
            // darker one: since the dark-panel chore the card is the darker (the bounds switched
            // with the two colours). 1.45 on the canvas since the panel's 22 % step (your call
            // on the designer's flag): held at 1.2 on the darker card, Nord's line sits at 1.41
            // on the lighter window.
            assert!(on_canvas < 1.45, "{name}: on the canvas {on_canvas:.2}");
            assert!(on_card <= 1.55, "{name}: on the card {on_card:.2}");
            for (what, on) in [
                ("canvas", ui.sidebar_background),
                ("card", ui.card),
                ("side", ui.side),
                ("raised", ui.raised),
            ] {
                let r = contrast(ui.card_border, on);
                assert!(r >= SOFT_LINE_MIN, "{name}: on {what} {r:.2}");
            }
        }
    }

    /// Chore 2026-11-20, part 8 (your words: "I meant this border … the window edge border and the
    /// inside border (vertical)", almost the outer background): macOS's light rim adds light over
    /// what is under it, so on a dark theme the line under it is black, the darkest the rim can
    /// read; a light theme draws no line (the canvas itself).
    #[test]
    fn the_window_edge_is_black_on_dark_themes_and_absent_on_light() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            let expected = if theme.is_dark() {
                Rgb { r: 0, g: 0, b: 0 }
            } else {
                ui.sidebar_background
            };
            assert_eq!(ui.window_edge, expected, "{name}");
        }
    }

    #[test]
    fn ui_is_computed_once_per_theme() {
        let t = Theme::default();
        let t2 = Theme {
            background: hex(0xfdf6e3),
            foreground: hex(0x657b83),
            ..Theme::default()
        };
        // Whatever an earlier test on this thread left in the cache, start from a theme
        // neither `t` nor `t2` is, so the counts below don't depend on test order.
        Theme {
            background: hex(0x010203),
            ..Theme::default()
        }
        .ui();
        let base = ui_computations();
        let a = t.ui();
        assert_eq!(t.ui(), a);
        assert_eq!(ui_computations() - base, 1);
        let b = t2.ui();
        assert_eq!(ui_computations() - base, 2);
        assert_ne!(a, b);
        assert_eq!(t.ui(), a);
        assert_eq!(ui_computations() - base, 3);
        for (name, theme) in every_theme() {
            assert_eq!(theme.ui(), theme.ui_uncached(), "{name}");
            assert_eq!(theme.ui(), theme.ui_uncached(), "{name} (cached)");
        }
    }

    #[test]
    fn ui_follows_a_live_edit_of_one_colour() {
        let mut t = Theme::default();
        let before = t.ui();
        // Same name-less theme, one field changed: the cache must not hand back the old chrome.
        t.background = hex(0x203040);
        assert_ne!(t.ui(), before);
        assert_eq!(t.ui(), t.ui_uncached());
        let mut u = t;
        u.palette[4] = hex(0x123456);
        assert_eq!(u.ui(), u.ui_uncached());
        let mut v = t;
        v.cursor = Some(hex(0xff0000));
        assert_eq!(v.ui(), v.ui_uncached());
    }

    #[test]
    fn defaults_are_ghosttys() {
        let t = Theme::default();
        assert_eq!(
            (t.background, t.foreground),
            (
                parse_color("#282c34").unwrap(),
                parse_color("ffffff").unwrap()
            )
        );
        assert_eq!(t.palette[1], parse_color("cc6666").unwrap());
        assert_eq!(t.palette[15], parse_color("eaeaea").unwrap());
    }

    #[test]
    fn a_named_theme_loads_and_user_values_override_it() {
        let t = resolve(
            &entries("theme = Catppuccin Mocha\nbackground = #000000"),
            true,
            &read,
        );
        assert_eq!(t.background, parse_color("000000").unwrap()); // the user's own value wins
        assert_eq!(t.foreground, parse_color("cdd6f4").unwrap()); // the theme fills in the rest
        assert_eq!(t.palette[1], parse_color("f38ba8").unwrap());
        assert_eq!(t.cursor, parse_color("f5e0dc"));
    }

    #[test]
    fn light_dark_pair_picks_by_appearance() {
        let e = entries("theme = light:Nope,dark:Catppuccin Mocha");
        // Mocha's window is its background; its panel its canvas (the dark-panel chore).
        assert_eq!(
            resolve(&e, true, &read).chrome.canvas,
            parse_color("1e1e2e")
        );
        // "Nope" missing → defaults (settled: the dark panel, the one selection)
        assert_eq!(resolve(&e, false, &read), resolve(&[], false, &read));
    }

    #[test]
    fn bad_values_are_skipped() {
        let t = resolve(
            &entries(
                "background = navy\nforeground = #12345\npalette = 300=#ffffff\npalette = x=#ffffff\npalette = 0x2=#010203\ncursor-color = cell-foreground",
            ),
            true,
            &read,
        );
        assert_eq!(
            (t.background, t.foreground),
            (
                Theme::default().with_dark_panel().background,
                Theme::default().foreground
            )
        );
        assert_eq!(t.palette[2], parse_color("010203").unwrap());
        assert_eq!(t.cursor, None);
    }

    #[test]
    fn empty_value_resets_and_missing_theme_keeps_defaults() {
        let t = resolve(
            &entries("background = #000000\nbackground =\ntheme = Nope"),
            true,
            &read,
        );
        assert_eq!(t, resolve(&[], true, &read));
        let mut defaults = Theme::default().with_dark_panel();
        defaults.selection_background = t.selection_background;
        assert_eq!(t, defaults);
    }

    /// Your own `background` over a theme: the panel derives from it (dark: 42 % toward black),
    /// your colour the window; the theme's canvas, picked for its own background, is dropped.
    #[test]
    fn your_own_background_makes_the_panel() {
        let t = resolve(
            &entries("theme = Catppuccin Mocha\nbackground = #303030"),
            true,
            &|n| builtin_theme(n).map(str::to_string),
        );
        assert_eq!(t.background, mix(hex(0x303030), hex(0x000000), 0.22));
        assert_eq!(t.chrome.canvas, Some(hex(0x303030)));
    }

    #[test]
    fn user_theme_dir_is_fuxx_own() {
        assert_eq!(
            user_theme_dir(Path::new("/h"), None),
            PathBuf::from("/h/.config/fuxx/themes")
        );
        assert_eq!(
            user_theme_dir(Path::new("/h"), Some(Path::new("/x"))),
            PathBuf::from("/x/fuxx/themes")
        );
    }

    #[test]
    fn builtin_themes_load_and_change_colors() {
        for name in BUILTIN_THEMES {
            let text = builtin_theme(name).unwrap_or_else(|| panic!("{name} missing"));
            let t = resolve(&entries(&format!("theme = {name}")), true, &|n| {
                builtin_theme(n).map(str::to_string)
            });
            assert_ne!(t, Theme::default(), "{name} changed nothing");
            assert!(text.contains("palette = 1="), "{name} has a palette");
        }
        assert_eq!(builtin_theme("catppuccin mocha"), None); // exact names only
        assert_eq!(builtin_theme("Nope"), None);
    }

    #[test]
    fn every_builtin_theme_meets_the_floors() {
        let mut failures = vec![];
        for (name, theme) in every_theme() {
            for p in theme.drawn_pairs() {
                let ratio = contrast(p.fg, p.bg);
                if ratio < p.min {
                    failures.push(format!(
                        "{name}: {} on {} is {ratio:.2}, needs {}",
                        p.fg_name, p.bg_name, p.min
                    ));
                }
            }
        }
        assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    }

    #[test]
    fn text_on_the_accent_reads_in_every_theme() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            let ratio = contrast(ui.on_accent, ui.accent);
            assert!(ratio >= TEXT_MIN, "{name}: on_accent is {ratio:.2}");
            // It is the drawn pair the contrast test and the swatch board know.
            assert!(
                theme
                    .drawn_pairs()
                    .iter()
                    .any(|p| p.fg_name == "on_accent" && p.bg_name == "accent")
            );
        }
        // The theme's own ink, whichever reads better: dark ink on a light accent (Mocha's
        // blue), the light background on a dark one.
        let (dark, light) = (hex(0x1e1e2e), hex(0xeff1f5));
        assert_eq!(on_accent(hex(0x89b4fa), dark, hex(0xcdd6f4)), dark);
        assert_eq!(on_accent(hex(0x1e40af), light, hex(0x4c4f69)), light);
        // Short of 4.5:1 (Latte's blue on its own background is 4.35): pushed, hue kept.
        let latte_blue = hex(0x1e66f5);
        let out = on_accent(latte_blue, light, hex(0x4c4f69));
        assert!(contrast(light, latte_blue) < TEXT_MIN);
        assert!(contrast(out, latte_blue) >= TEXT_MIN, "{out:?}");
        // A mid-grey accent: still readable one way or the other.
        let grey = hex(0x777777);
        assert!(contrast(on_accent(grey, grey, grey), grey) >= TEXT_MIN);
    }

    /// Batch 3, chore 3 (your call, 2026-11-23: "should it be blue apply everywhere? because its
    /// like a default color for text blocking"): one selection blue on every theme, whatever its
    /// accent: macOS's own selection blue (dark #3f638b, light #b3d7ff), eased toward the card only
    /// where a theme needs it for the text to read (4.5:1); always visible (1.25:1) on the page,
    /// the box fill and the sidebar it is drawn over.
    #[test]
    fn the_selection_is_one_blue_on_every_theme() {
        let h = |c: Rgb| format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b);
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            let s = ui.selection;
            assert!(
                s.b > s.r && s.b >= s.g,
                "{name}: the selection {} isn't blue",
                h(s)
            );
            let reads = contrast(ui.text, s);
            assert!(
                reads >= TEXT_MIN,
                "{name}: text on the selection {reads:.2}"
            );
            for (what, on) in [
                ("page", ui.card),
                ("box", ui.composer_inner),
                ("sidebar", ui.sidebar_background),
            ] {
                let shows = contrast(s, on);
                assert!(shows >= 1.25, "{name}: only {shows:.2} on the {what}");
            }
        }
        let get = |n: &str| every_theme().into_iter().find(|(k, _)| *k == n).unwrap().1;
        // The default dark theme (was #384451, a grey slate) and Latte (was mauve #c6b0eb).
        assert_eq!(h(get("default").ui().selection), "#3f638b");
        // Latte's page is so light the pale blue steps one 5 % deeper to show.
        assert_eq!(h(get("Catppuccin Latte").ui().selection), "#aad2ff");
        assert_eq!(h(get("Catppuccin Mocha").ui().selection), "#3f638b");
    }

    /// Batch 3, chore 3: the terminal's selection is the chrome's (`ui.selection`), its glyphs
    /// kept (no `selection-foreground`), on every built-in theme; only a `selection-background`
    /// in your own config wins.
    #[test]
    fn terminal_selection_is_the_chrome_selection_unless_you_set_one() {
        let read = |n: &str| builtin_theme(n).map(str::to_string);
        for name in BUILTIN_THEMES {
            let t = resolve(&parse(&format!("theme = {name}")), true, &read);
            assert_eq!(t.selection_background, Some(t.ui().selection), "{name}");
            assert_eq!(t.selection_foreground, None, "{name}");
        }
        let t = resolve(&[], true, &|_| None);
        assert_eq!(t.selection_background, Some(t.ui().selection), "default");
        let mine = resolve(
            &parse("theme = Catppuccin Mocha\nselection-background = #123456"),
            true,
            &read,
        );
        assert_eq!(mine.selection_background, Some(hex(0x123456)));
    }

    /// A plugin theme's own `selection-background` (a theme file, not your config) is replaced
    /// by the one wash too.
    #[test]
    fn a_plugin_themes_selection_background_is_replaced() {
        let plugin = "background = #101010\nforeground = #e0e0e0\nselection-background = #ff00ff\nselection-foreground = #00ff00";
        let t = resolve(&parse("theme = Mine"), true, &|n| {
            (n == "Mine").then(|| plugin.to_string())
        });
        assert_ne!(t.selection_background, Some(hex(0xff00ff)));
        assert_eq!(t.selection_background, Some(t.ui().selection));
        assert_eq!(t.selection_foreground, None);
    }

    /// Batch 3, chore 3: a selected glyph keeps its colour where it reads (4.5:1) on the wash,
    /// else it is drawn in the chrome's text.
    #[test]
    fn a_selected_glyph_keeps_its_colour_only_where_it_reads() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            let bg = theme.selection_background.expect("set by resolve");
            for fg in theme.palette.iter().copied().chain([theme.foreground]) {
                let ink = selected_ink(&theme, fg);
                if contrast(fg, bg) >= TEXT_MIN {
                    assert_eq!(ink, fg, "{name}: {fg:?} kept");
                } else {
                    assert_eq!(ink, ui.text, "{name}: {fg:?} drawn in the text colour");
                }
            }
            // Any other colour (true colour) by the same rule.
            let odd = mix(bg, theme.foreground, 0.1);
            assert_eq!(selected_ink(&theme, odd), ui.text, "{name}");
        }
    }

    #[test]
    fn a_selection_shows_and_its_text_reads() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            // The boxes are drawn on the sidebar colour.
            let shows = contrast(ui.selection, ui.sidebar_background);
            assert!(
                shows >= 1.25,
                "{name}: the selection is only {shows:.2} from its box"
            );
            let reads = contrast(ui.text, ui.selection);
            assert!(
                reads >= TEXT_MIN,
                "{name}: text on the selection is {reads:.2}"
            );
        }
    }

    #[test]
    fn new_surfaces_keep_text_readable_on_every_theme() {
        let mut failures = vec![];
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            let surfaces = [
                ("row_selected", ui.row_selected),
                ("card_selected", ui.card_selected),
                ("card_hover", ui.card_hover),
            ];
            for (token, fg) in [("text", ui.text), ("text_dim", ui.text_dim)] {
                for (surface, bg) in surfaces {
                    let ratio = contrast(fg, bg);
                    if ratio < TEXT_MIN {
                        failures.push(format!("{name}: {token} on {surface} is {ratio:.2}"));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    }

    #[test]
    fn card_edges_and_guides_are_quiet_but_visible() {
        let (_, mocha) = every_theme()
            .into_iter()
            .find(|(name, _)| *name == "Catppuccin Mocha")
            .expect("Mocha is built in");
        let ui = mocha.ui();
        for (what, ratio) in [
            (
                "card_border on the canvas",
                contrast(ui.card_border, ui.sidebar_background),
            ),
            (
                "card_border on the card",
                contrast(ui.card_border, mocha.background),
            ),
            // M11al Task 10: the tree's guides are drawn on the attached sidebar's fills.
            ("guide on side", contrast(ui.guide, ui.side)),
            ("guide on side_hover", contrast(ui.guide, ui.side_hover)),
            (
                "guide on side_selected",
                contrast(ui.guide, ui.side_selected),
            ),
        ] {
            // Mocha is dark: its card border is the softer one (part 9 of the chores).
            let min = if what.starts_with("card_border") {
                SOFT_LINE_MIN
            } else {
                QUIET_LINE_MIN
            };
            assert!(ratio >= min, "{what} is {ratio:.2}: invisible");
            assert!(ratio < MARK_MIN, "{what} is {ratio:.2}: too loud");
        }
        // The card is the terminal's own background.
        assert_eq!(ui.card, mocha.background);
    }

    #[test]
    fn the_selection_shows_and_the_card_casts_no_shadow() {
        // (The selection was a tint of the accent until the designer's call made it neutral:
        // `selection_is_neutral_and_faint_is_dim`.)
        let themes = every_theme();
        let named = |name: &str| themes.iter().find(|(n, _)| *n == name).unwrap().1;
        let ui = named("Catppuccin Mocha").ui();
        assert_ne!(ui.row_selected, ui.sidebar_background);
        assert_ne!(ui.tab_active, ui.card);
        // None since the dark-panel chore: the window around the panel is the sidebar's colour.
        assert_eq!(ui.card_shadow_alpha, 0.0);
        assert_eq!(named("Catppuccin Latte").ui().card_shadow_alpha, 0.0);
    }

    #[test]
    fn the_card_is_darkest_and_side_between() {
        // The dark-panel chore switched M11al's order: the card (the panel) darkest, the canvas
        // (the window) lightest, the attached sidebar between.
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            let l = |c| relative_luminance_for_test(c);
            assert!(
                l(ui.card) < l(ui.side) && l(ui.side) < l(ui.sidebar_background),
                "{name}: canvas {:?}, side {:?}, card {:?}",
                ui.sidebar_background,
                ui.side,
                ui.card
            );
        }
    }

    fn relative_luminance_for_test(c: Rgb) -> f32 {
        // contrast against black is monotonic in luminance
        contrast(c, hex(0x000000))
    }

    #[test]
    fn card_border_is_quiet_on_canvas_card_and_side() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            // Softer on a dark theme (part 9 of the chores after M11q).
            let min = if theme.is_dark() {
                SOFT_LINE_MIN
            } else {
                QUIET_LINE_MIN
            };
            for (what, on) in [
                ("canvas", ui.sidebar_background),
                ("card", ui.card),
                ("side", ui.side),
            ] {
                let r = contrast(ui.card_border, on);
                assert!(r >= min, "{name}: card_border on {what} is {r:.2}");
            }
        }
    }

    #[test]
    fn text_reads_on_the_new_surfaces() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            for (sn, s) in [
                ("raised", ui.raised),
                ("side", ui.side),
                ("side_hover", ui.side_hover),
                ("side_selected", ui.side_selected),
                ("tab_active", ui.tab_active),
            ] {
                for (tn, t) in [
                    ("text", ui.text),
                    ("text_dim", ui.text_dim),
                    ("text_faint", ui.text_faint),
                ] {
                    let r = contrast(t, s);
                    assert!(r >= TEXT_MIN, "{name}: {tn} on {sn} is {r:.2}");
                }
            }
        }
    }

    #[test]
    fn marks_read_on_the_new_surfaces() {
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            for (sn, s) in [
                ("tab_active", ui.tab_active),
                ("side", ui.side),
                ("card_lift", ui.card_lift),
            ] {
                for (mn, m) in [
                    ("ring_working", ui.ring_working),
                    ("ring_waiting", ui.ring_waiting),
                    ("ring_done", ui.ring_done),
                    ("accent", ui.accent),
                ] {
                    let r = contrast(m, s);
                    assert!(r >= MARK_MIN, "{name}: {mn} on {sn} is {r:.2}");
                }
            }
        }
    }

    #[test]
    fn dim_and_faint_text_keep_todays_values() {
        // Read from master before M11al darkened the canvas (the text hierarchy must not drift);
        // moved on purpose 2026-11-20, when each theme got its own chrome: Mocha a step, Latte
        // three darker (its text must read on the mauve selection).
        // Moved again by the dark-panel chore (2026-11-21): the surfaces switched, the floors held;
        // and by the palette chore (dim half way down, the chrome's full text brighter): Latte's
        // dim and faint now meet at its floor.
        let themes = every_theme();
        let named = |name: &str| themes.iter().find(|(n, _)| *n == name).unwrap().1.ui();
        let mocha = named("Catppuccin Mocha");
        assert_eq!(mocha.text_dim, hex(0x9ea2ae));
        assert_eq!(mocha.text_faint, hex(0x9ea2ae));
        let latte = named("Catppuccin Latte");
        assert_eq!(latte.text_dim, hex(0x575761));
        assert_eq!(latte.text_faint, hex(0x575761));
    }

    #[test]
    fn drop_tab_reads_on_the_card() {
        // M11al: the pane tab bars have no fill (the card shows through), so a tab under a
        // dragged block is the accent washed over the card (20 % or less, in 2 % steps), with
        // the words and the tab's marks at their floors on it.
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            let washes: Vec<Rgb> = (0..=10)
                .map(|n| mix(ui.card, ui.accent, (0.20 - 0.02 * n as f32).max(0.0)))
                .collect();
            assert!(
                washes.contains(&ui.drop_tab),
                "{name}: drop_tab {:?} isn't the accent over the card {:?}",
                ui.drop_tab,
                ui.card
            );
            for (what, c, min) in [
                ("text", ui.text, TEXT_MIN),
                ("text_dim", ui.text_dim, TEXT_MIN),
                ("text_faint", ui.text_faint, TEXT_MIN),
                ("ring_working", ui.ring_working, MARK_MIN),
                ("ring_waiting", ui.ring_waiting, MARK_MIN),
                ("ring_done", ui.ring_done, MARK_MIN),
                ("accent", ui.accent, MARK_MIN),
            ] {
                let r = contrast(c, ui.drop_tab);
                assert!(r >= min, "{name}: {what} on drop_tab is {r:.2}");
            }
        }
    }

    #[test]
    fn a_dragged_block_tints_its_drop_targets_in_every_theme() {
        // M11aa Task 11: the tints show (not stepped all the way back to the surface) and keep
        // their text readable (`drawn_pairs` checks the floors).
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            assert_ne!(ui.drop_tab, ui.card, "{name}: drop_tab");
            assert_ne!(ui.drop_card, ui.card, "{name}: drop_card");
            assert!(contrast(ui.text_dim, ui.drop_tab) >= TEXT_MIN, "{name}");
            assert!(contrast(ui.text, ui.drop_card) >= TEXT_MIN, "{name}");
        }
    }

    #[test]
    fn light_themes_get_light_chrome() {
        let mut plain = Theme::default();
        plain.background = hex(0xffffff);
        plain.foreground = hex(0x000000);
        let (_, latte) = every_theme()
            .into_iter()
            .find(|(name, _)| *name == "Catppuccin Latte")
            .expect("Latte is built in");
        for (name, theme) in [("Catppuccin Latte", latte), ("plain light", plain)] {
            let ui = theme.ui();
            let l = luminance;
            assert!(
                l(ui.sidebar_background) > 0.5,
                "{name}: the sidebar is light"
            );
            // Hover and active darken the row (toward the ink), active more than hover.
            assert!(
                l(ui.row_hover) < l(ui.sidebar_background),
                "{name}: hover darkens"
            );
            assert!(
                l(ui.row_active) < l(ui.row_hover),
                "{name}: active is darker than hover"
            );
            // Overlays are raised: lighter than the sidebar, with a darker edge.
            assert!(
                l(ui.panel) > l(ui.sidebar_background),
                "{name}: the panel is raised"
            );
            assert!(
                l(ui.panel_border) < l(ui.panel),
                "{name}: the panel edge shows"
            );
            // Tints stay light; text stays dark.
            for (tint, c) in [("waiting", ui.waiting_tint), ("done", ui.done_tint)] {
                assert!(l(c) > 0.5, "{name}: the {tint} tint is light");
            }
            for (token, c) in [
                ("text", ui.text),
                ("dim", ui.text_dim),
                ("faint", ui.text_faint),
            ] {
                assert!(l(c) < 0.5, "{name}: {token} is dark ink");
            }
        }
    }

    #[test]
    fn dark_and_light_themes_are_told_apart() {
        let themes = every_theme();
        let named = |name: &str| themes.iter().find(|(n, _)| *n == name).unwrap().1;
        assert!(named("Catppuccin Mocha").is_dark());
        assert!(!named("Catppuccin Latte").is_dark());
        assert!(Theme::default().is_dark());
    }

    #[test]
    fn ui_colors_follow_light_and_dark_themes() {
        let dark = Theme::default();
        let ui = dark.ui();
        assert!(luminance(ui.sidebar_background) < luminance(dark.background));
        // Status colours keep their palette slot's hue; they may be lightened or darkened to read.
        for (ring, slot) in [
            (ui.ring_waiting, 1),
            (ui.ring_done, 2),
            (ui.ring_working, 3),
        ] {
            let d = (hue(ring) - hue(dark.palette[slot])).abs();
            assert!(
                d.min(360.0 - d) < 3.0,
                "ring for palette[{slot}] changed hue"
            );
        }

        let mut light = Theme::default();
        light.background = hex(0xffffff);
        light.foreground = hex(0x000000);
        let ui = light.ui();
        assert_ne!(ui.text_dim, light.background);
        let l = luminance(ui.row_active);
        assert!(l > luminance(light.foreground) && l < luminance(light.background));
    }

    /// Your report (2026-11-22: "on light mode, inner box on chat, the top border is not
    /// showing"): the inner box's top edge shows on it in every theme (the lead designer's call:
    /// a lit line vanishes on white, so a light theme's is a plain edge).
    #[test]
    fn the_inner_box_s_top_edge_shows() {
        use crate::ui_tokens::{SOFT_LINE_MIN, contrast};
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            let got = contrast(ui.composer_glow_top, ui.composer_inner);
            assert!(
                got >= SOFT_LINE_MIN - 0.01,
                "{name}: the top edge on the box {got:.2}"
            );
        }
    }

    /// Your reference (2026-11-21, "the FEELS"): the chat box sits in the dark, a whisper above
    /// the page; the box you type in one step more; its edge lit from above (brightest along
    /// the top); on a light theme the light still comes from above.
    #[test]
    fn the_box_steps_up_softly_and_is_lit_from_above() {
        use crate::ui_tokens::{contrast, relative_luminance as l};
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            assert!(
                l(ui.composer_glow_top) > l(ui.composer_glow_bottom),
                "{name}: lit from above"
            );
            if theme.is_dark() {
                assert!(
                    l(ui.card) < l(ui.composer_outer)
                        && l(ui.composer_outer) < l(ui.composer_inner)
                        && l(ui.composer_inner) < l(ui.composer_glow_bottom),
                    "{name}: page < outer < inner < its edge"
                );
                let lift = contrast(ui.composer_outer, ui.card);
                assert!(
                    lift < 1.15,
                    "{name}: the outer box a whisper above the page ({lift:.2})"
                );
            }
        }
    }

    /// The model menu (the lead designer's spec, 2026-11-22): the current row's accent tint keeps
    /// its words readable, and the accent (its bar and ✓) shows on it, in every theme.
    #[test]
    fn the_model_menus_rule_and_check_show() {
        // The lead designer's second pass (2026-11-22): a divider that shows on the menu's
        // fill, and a ✓ that shows on it and on a hovered row.
        use crate::ui_tokens::{MARK_MIN, SOFT_LINE_MIN, contrast};
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            let got = contrast(ui.menu_rule, ui.composer_inner);
            assert!(got >= SOFT_LINE_MIN - 0.01, "{name}: rule {got:.2}");
            for on in [ui.composer_inner, ui.composer_pill_hover] {
                let got = contrast(ui.menu_check, on);
                assert!(got >= MARK_MIN - 0.01, "{name}: check {got:.2}");
            }
        }
    }

    #[test]
    fn the_menus_current_row_stays_readable() {
        use crate::ui_tokens::{MARK_MIN, TEXT_MIN, contrast};
        for (name, theme) in every_theme() {
            let ui = theme.ui();
            for (what, on) in [
                ("current", ui.menu_current),
                ("hover", ui.composer_pill_hover),
            ] {
                for (ink, fg) in [("text", ui.text), ("dim", ui.text_dim)] {
                    let got = contrast(fg, on);
                    assert!(got >= TEXT_MIN - 0.01, "{name}: {ink} on {what} {got:.2}");
                }
            }
            let got = contrast(ui.accent, ui.menu_current);
            assert!(got >= MARK_MIN - 0.01, "{name}: accent on current {got:.2}");
        }
    }
}

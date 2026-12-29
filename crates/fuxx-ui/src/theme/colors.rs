//! The theme's colours (moved from the app in Arch 3a): `Theme`, the chrome colours `UiColors`,
//! and the contrast helpers they are mixed with. Must not: read settings or files.

#[allow(unused_imports)]
use super::*;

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

impl Theme {
    /// The colours the terminal engine draws with (Arch 2b).
    pub fn term_colors(&self) -> TermColors {
        TermColors {
            foreground: self.foreground,
            background: self.background,
            palette: self.palette,
            cursor: self.cursor,
            cursor_text: self.cursor_text,
            selection_background: self.selection_background,
            selection_foreground: self.selection_foreground,
            selection_text: self.ui().text,
        }
    }

    /// The colours file tabs draw code in.
    pub fn code_colors(&self) -> CodeColors {
        CodeColors {
            foreground: self.foreground,
            background: self.background,
            palette: self.palette,
        }
    }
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

/// Perceived brightness on 0-1, from the simple `0.2126R + 0.7152G + 0.0722B` weights applied to
/// the gamma-encoded channels (no sRGB linearisation: only used to call a color dark or light).
pub(super) fn luminance(c: Rgb) -> f32 {
    (0.2126 * c.r as f32 + 0.7152 * c.g as f32 + 0.0722 * c.b as f32) / 255.0
}

/// Whose part of the Mac is whose, in the status bar's popovers (M11bo): on `panel`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpaceColors {
    /// Three workspaces; told apart with every kind of colour blindness, which a fourth isn't.
    pub three: [Rgb; 3],
    pub fuxx: Rgb,
    /// The other workspaces.
    pub grey: Rgb,
    /// Other apps, fainter.
    pub other: Rgb,
    /// An empty cell.
    pub empty: Rgb,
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
    pub spaces: SpaceColors,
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
pub(super) const SELECTION_SHOWS: f32 = 1.25;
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
pub(super) const SELECTION_BLUE_DEEP: Rgb = Rgb {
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

/// `fg` moved along its hue (see `ensure_contrast`) until it reaches `min` on every one of `bgs`.
/// The chrome's surfaces all sit on the same side of a foreground, so moving away from one never
/// loses another; the repeat is a guard for odd user themes where they don't.
pub fn readable(mut fg: Rgb, bgs: &[Rgb], min: f32) -> Rgb {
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
    pub(super) static UI_CACHE: Cell<Option<(Theme, UiColors)>> = const { Cell::new(None) };
    #[cfg(test)]
    pub(super) static UI_COMPUTATIONS: Cell<usize> = const { Cell::new(0) };
}

/// How many times `ui_uncached` has run on this thread.
#[cfg(test)]
pub(super) fn ui_computations() -> usize {
    UI_COMPUTATIONS.with(Cell::get)
}

//! How a theme's chrome colours are mixed (`Theme::ui_uncached`), in stages: the surfaces things
//! are drawn on, the inks (marks and text) pushed to read on them, then what's made from both
//! (tabs, avatars, the composer and its menus). Split from one long pass in Arch 3a; every
//! theme's result is pinned by `every_theme_chrome_colours`. Must not: read settings or files.

use super::*;

/// The surfaces the chrome is drawn on, and the status colours read on them.
struct Surfaces {
    dark: bool,
    bg: Rgb,
    fg: Rgb,
    black: Rgb,
    white: Rgb,
    canvas: Rgb,
    /// The sidebar colour before M11al: text and selections keep mixing from it.
    base: Rgb,
    card: Rgb,
    card_lift: Rgb,
    card_hover: Rgb,
    raised: Rgb,
    side: Rgb,
    side_hover: Rgb,
    panel: Rgb,
    panel_hover: Rgb,
    row_active: Rgb,
    row_hover: Rgb,
    waiting: Rgb,
    done: Rgb,
    waiting_tint: Rgb,
    done_tint: Rgb,
    waiting_hover: Rgb,
    /// The older surfaces, in their old order (`readable` moves a colour step by step, so the
    /// order keeps the text's values where they were).
    legacy: [Rgb; 9],
    /// The rows on the canvas, and M11al's: the canvas, the search box, the attached sidebar and
    /// its hover, the lift.
    fresh: [Rgb; 7],
}

/// The marks and text, pushed to read on the surfaces, and the selections they read on.
struct Inks {
    accent: Rgb,
    ring_working: Rgb,
    ring_waiting: Rgb,
    ring_done: Rgb,
    ink: Rgb,
    text_dim: Rgb,
    text_faint: Rgb,
    row_selected: Rgb,
    card_selected: Rgb,
    side_selected: Rgb,
    selections: [Rgb; 4],
}

/// The tabs (the shown one, idle ones, one under a dragged block), the card's border, the tab
/// colours and avatars.
struct Tabs {
    active: Rgb,
    idle: Rgb,
    idle_hover: Rgb,
    idle_text: Rgb,
    drop_tab: Rgb,
    drop_card: Rgb,
    card_border: Rgb,
    colors: [Rgb; 11],
    avatars: [(Rgb, Rgb, Rgb); 11],
}

/// The composer's boxes, edge and glow, its menus' current row, and the one selection blue.
struct Composer {
    outer: Rgb,
    inner: Rgb,
    edge: Rgb,
    glow_top: Rgb,
    glow_bottom: Rgb,
    menu_current: Rgb,
    selection: Rgb,
}

fn quiet(c: Rgb, on: &[Rgb]) -> Rgb {
    readable(c, on, QUIET_LINE_MIN)
}

impl Theme {
    pub(super) fn ui_uncached(&self) -> UiColors {
        #[cfg(test)]
        UI_COMPUTATIONS.with(|n| n.set(n.get() + 1));
        let s = self.surfaces();
        let i = inks(&s, &self.chrome, &self.palette);
        self.assemble(&s, &i, &tabs(&s, &i), &composer(&s, &i))
    }

    fn surfaces(&self) -> Surfaces {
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
        // A pressed or lifted row (a dragged row's copy): 14 % on every theme, clear of the
        // neutral 8 % selection (light themes had 10 %, which met it).
        let row_active = mix(canvas, fg, 0.14);
        // The designer's call: a quieter hover, kept apart from the neutral selection below.
        let row_hover = mix(canvas, fg, 0.04);
        // Rows are mixed from the sidebar they sit on, toward the ink: hover a little, active
        // more. Nothing draws these since M11al Task 8 (no group cards, rows on the canvas); kept
        // as floors because without them Mocha's `text_faint` moves a step (9fa2b3 → 9fa2b2).
        let legacy_hover = mix(base, fg, 0.06);
        let legacy_active = mix(base, fg, if dark { 0.14 } else { 0.10 });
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
        // Tints stay on the pre-M11al colour (the tinted rows are redrawn on `side`): from the
        // darker canvas they would press the text of a light theme together. A soft wash of the
        // status colour (done is subtler: it needs you less).
        let waiting_tint = mix(base, waiting, if dark { 0.12 } else { 0.08 });
        let done_tint = mix(base, done, if dark { 0.07 } else { 0.05 });
        let waiting_hover = mix(waiting_tint, fg, 0.06);
        Surfaces {
            dark,
            bg,
            fg,
            black,
            white,
            canvas,
            base,
            card,
            card_lift,
            // The card is the terminal; a hovered row on it (and, M11al, a hovered pane tab).
            card_hover: mix(card, fg, 0.06),
            raised,
            side,
            side_hover,
            panel,
            panel_hover,
            row_active,
            row_hover,
            waiting,
            done,
            waiting_tint,
            done_tint,
            waiting_hover,
            legacy: [
                base,
                legacy_hover,
                legacy_active,
                panel,
                panel_hover,
                bg,
                waiting_tint,
                done_tint,
                waiting_hover,
            ],
            fresh: [
                row_hover, row_active, canvas, raised, side, side_hover, card_lift,
            ],
        }
    }

    fn assemble(&self, s: &Surfaces, i: &Inks, t: &Tabs, c: &Composer) -> UiColors {
        let (bg, fg, dark) = (s.bg, s.fg, s.dark);
        UiColors {
            sidebar_background: s.canvas,
            sidebar_border: quiet(mix(s.canvas, fg, 0.12), &[s.canvas, bg]),
            row_active: s.row_active,
            row_hover: s.row_hover,
            text: i.ink,
            text_dim: i.text_dim,
            ring_idle: i.text_dim,
            ring_working: i.ring_working,
            ring_waiting: i.ring_waiting,
            ring_done: i.ring_done,
            accent: i.accent,
            on_accent: on_accent(i.accent, bg, fg),
            text_faint: i.text_faint,
            divider: quiet(mix(bg, fg, 0.16), &[bg]),
            waiting_tint: s.waiting_tint,
            done_tint: s.done_tint,
            waiting_hover: s.waiting_hover,
            panel_hover: s.panel_hover,
            focus_ring: i.accent,
            panel: s.panel,
            panel_border: quiet(mix(s.panel, fg, 0.16), &[s.panel, bg]),
            // Overlays' shadow, drawn with transparency: black on dark, the ink darkened on light.
            shadow: if dark { s.black } else { mix(fg, s.black, 0.5) },
            spaces: space_colors(s),
            selection: c.selection,
            tab_colors: t.colors,
            avatars: t.avatars,
            card: s.card,
            card_border: t.card_border,
            // The designer's call: a card is the panel with a hairline edge.
            card_surface: s.card,
            card_edge: readable(mix(s.card, fg, 0.08), &[s.card], SOFT_LINE_MIN),
            composer_outer: c.outer,
            composer_edge: c.edge,
            composer_inner: c.inner,
            composer_glow_top: c.glow_top,
            composer_glow_bottom: c.glow_bottom,
            menu_current: c.menu_current,
            composer_pill_hover: mix(c.inner, fg, 0.05),
            menu_rule: readable(mix(c.inner, fg, 0.08), &[c.inner], SOFT_LINE_MIN),
            menu_check: readable(i.accent, &[c.inner, mix(c.inner, fg, 0.05)], MARK_MIN),
            menu_danger: readable(i.ring_waiting, &[s.panel, s.panel_hover], TEXT_MIN),
            window_edge: if dark { s.black } else { s.canvas },
            progress_track: quiet(mix(s.card_hover, fg, 0.12), &[s.card_hover]),
            // No shadow since the dark-panel chore (your words: "sidebar background color and the
            // floating panel background … should be same"): the panel stands out by its colour,
            // and a shadow darkened the 8 pt of window around it.
            card_shadow_alpha: 0.0,
            raised: s.raised,
            side: s.side,
            side_hover: s.side_hover,
            side_tab_hover: mix(s.side, fg, 0.04),
            side_tab_selected: mix(s.side, fg, 0.08),
            side_field: mix(s.side, fg, 0.05),
            side_selected: i.side_selected,
            tab_active: t.active,
            tab_idle: t.idle,
            tab_idle_hover: t.idle_hover,
            tab_idle_text: t.idle_text,
            row_selected: i.row_selected,
            card_hover: s.card_hover,
            card_selected: i.card_selected,
            guide: quiet(
                mix(s.side, fg, 0.12),
                &[s.side, s.side_hover, i.side_selected],
            ),
            block_ok: ensure_contrast(self.palette[8], bg, MARK_MIN),
            block_failed: ensure_contrast(self.palette[1], bg, MARK_MIN),
            block_running: ensure_contrast(i.ring_working, bg, MARK_MIN),
            card_lift: s.card_lift,
            drop_tab: t.drop_tab,
            drop_card: t.drop_card,
        }
    }
}

/// The popovers' workspace colours: the fixed ones hold on every built-in theme's panel; a theme of your own may push them.
/// The greys step from the panel toward the text.
fn space_colors(s: &Surfaces) -> SpaceColors {
    let mark = |c: u32| readable(hex(c), &[s.panel], MARK_MIN);
    let (three, fuxx) = if s.dark {
        ([0x5b8def, 0xc9871f, 0x1fa08f], 0xa371f7)
    } else {
        ([0x1a56c9, 0xb8720a, 0x008c78], 0x8839ef)
    };
    let empty = readable(mix(s.panel, s.fg, 0.10), &[s.panel], SOFT_LINE_MIN);
    let other = mix(s.panel, s.fg, if s.dark { 0.30 } else { 0.38 });
    SpaceColors {
        three: three.map(mark),
        fuxx: mark(fuxx),
        grey: readable(mix(s.panel, s.fg, 0.50), &[s.panel], MARK_MIN),
        other: readable(other, &[s.panel, empty], SOFT_LINE_MIN),
        empty,
    }
}

/// The marks and text: each pushed (hue kept) to its floor on every surface it's drawn on.
fn inks(s: &Surfaces, chrome: &Chrome, palette: &[Rgb; 16]) -> Inks {
    let (fg, dark) = (s.fg, s.dark);
    let surfaces = [&s.legacy[..], &s.fresh[..]].concat();
    let mark = |c: Rgb| readable(c, &surfaces, MARK_MIN);
    let accent = mark(chrome.accent.unwrap_or(palette[4]));
    let ring_working = mark(chrome.working.unwrap_or(palette[3]));
    // A selection is a soft wash of the accent over its surface, lowered in 2 % steps while
    // the text (as it reads on the other surfaces) would fall below 4.5:1 on it. At 0 it is
    // the surface itself, which the text reads on.
    let plain_text = readable(fg, &[&s.legacy[..], &[s.card_hover]].concat(), TEXT_MIN);
    // 18 % on dark themes, 12 % on light ones, in 2 % steps.
    let steps: u8 = if dark { 9 } else { 6 };
    let tint = |on: Rgb| {
        (1..=steps)
            .rev()
            .map(|n| mix(on, accent, 0.02 * n as f32))
            .find(|&w| contrast(plain_text, w) >= TEXT_MIN)
            .unwrap_or(on)
    };
    // The designer's call: the selected sidebar row is neutral (the reference's), its
    // 2 pt accent bar the one accent mark.
    let row_selected = mix(s.canvas, fg, 0.08);
    let legacy_selected = tint(s.base);
    let card_selected = tint(s.card);
    let side_selected = tint(s.side);
    // The status marks read on the selections too: a theme's own accent (2026-11-20) can
    // make them darker than the blue one did (Latte's peach and green, on its mauve).
    let selections = [row_selected, legacy_selected, card_selected, side_selected];
    let ring_working = readable(ring_working, &selections, MARK_MIN);
    // Text reads on every surface, the new ones too.
    let text_surfaces = [
        &s.legacy[..],
        &[s.card_hover, legacy_selected, card_selected, s.card_lift],
        &s.fresh[..6],
        &[row_selected, side_selected],
    ]
    .concat();
    let text = |c: Rgb| readable(c, &text_surfaces, TEXT_MIN);
    // Dim text well apart from the full (the palette chore, after the reference app's grey
    // at about half way): half way, pushed up to its floor where it doesn't read.
    let text_dim = text(mix(s.base, fg, 0.50));
    // The chrome's full text brighter than the terminal's (the palette chore, after the
    // reference app's near-white): toward white on a dark theme, toward black on a light,
    // so dim text has room below it. The terminal keeps the theme's own foreground.
    // 30 % (half way until you agreed with the designer's flag: brighter, it pulled the
    // eye off the terminal).
    let ink = text(mix(fg, if dark { s.white } else { s.black }, 0.30));
    // Also text: the browser panel's error on the sidebar, and a waiting row's "Needs
    // input" on its tint (hovered or not) or, selected, on the selection's (M11i).
    let ring_waiting = readable(
        mark(s.waiting),
        &[
            s.canvas,
            s.base,
            s.waiting_tint,
            s.waiting_hover,
            row_selected,
            side_selected,
            legacy_selected,
        ],
        TEXT_MIN,
    );
    let ring_done = readable(mark(s.done), &selections, MARK_MIN);
    Inks {
        accent,
        ring_working,
        ring_waiting,
        ring_done,
        ink,
        text_dim,
        // The designer's call: two greys, not three: faint is dim (rank below it by size and
        // place).
        text_faint: text_dim,
        row_selected,
        card_selected,
        side_selected,
        selections,
    }
}

/// The tabs, the card's border, the tab colours and avatars.
fn tabs(s: &Surfaces, i: &Inks) -> Tabs {
    let (fg, card, dark) = (s.fg, s.card, s.dark);
    // Under a dragged command block (M11aa Task 11): a pane tab, and an agent tab's page
    // (the card). A wash of the accent (20 %; 8 % on the page), lowered in 2 % steps while
    // the text (and, on a tab, its status marks) would fall below its floor. At 0 it is
    // the surface itself, which they read on.
    let wash = |on: Rgb, most: f32, keep: &[(Rgb, f32)]| {
        (0..=10)
            .map(|n| mix(on, i.accent, (most - 0.02 * n as f32).max(0.0)))
            .find(|&w| keep.iter().all(|&(c, min)| contrast(c, w) >= min))
            .unwrap_or(on)
    };
    let words = [
        (i.ink, TEXT_MIN),
        (i.text_dim, TEXT_MIN),
        (i.text_faint, TEXT_MIN),
    ];
    let tab_marks = [
        (i.text_dim, MARK_MIN), // ring_idle
        (i.ring_working, MARK_MIN),
        (i.ring_waiting, MARK_MIN),
        (i.ring_done, MARK_MIN),
        (i.accent, MARK_MIN),
    ];
    // On a dark theme softer (part 9 of the chores after M11q, your words: "make it darker all
    // those borders"): less of the ink, held at `SOFT_LINE_MIN` on everything it's drawn on.
    let card_border = if dark {
        readable(
            mix(s.bg, fg, 0.06),
            &[s.canvas, card, s.side, s.raised],
            SOFT_LINE_MIN,
        )
    } else {
        quiet(mix(s.bg, fg, 0.12), &[s.canvas, card, s.side])
    };
    let surfaces = [&s.legacy[..], &s.fresh[..]].concat();
    let colors = TabColor::ALL.map(|c| {
        let marked = readable(c.base(), &surfaces, MARK_MIN);
        readable(marked, &i.selections, MARK_MIN)
    });
    // Closer to the card (your words, 2026-11-22: "more darker/transparent").
    let idle = mix(card, fg, 0.012);
    let idle_hover = mix(card, fg, 0.035);
    Tabs {
        // The designer's call: the shown pane tab neutral too, a lift of the card.
        active: mix(card, fg, 0.06),
        idle,
        idle_hover,
        idle_text: readable(mix(i.text_faint, idle, 0.33), &[idle, idle_hover], MARK_MIN),
        // The pane tab bars have no fill (M11al): a tab under a dragged block is washed over
        // the card.
        drop_tab: wash(card, 0.20, &[&words[..], &tab_marks[..]].concat()),
        drop_card: wash(card, 0.08, &words),
        card_border,
        colors,
        avatars: colors.map(|c| avatar(s, c)),
    }
}

/// An avatar (M11r): a gradient of the colour over the card it mostly sits on, lit at its top
/// left; its letters a pale (dark: light) tint of the colour. A bright colour (a yellow) is
/// washed back in steps until its letters read on it.
fn avatar(s: &Surfaces, c: Rgb) -> (Rgb, Rgb, Rgb) {
    let (card, dark) = (s.card, s.dark);
    let ink = if dark {
        mix(c, s.white, 0.78)
    } else {
        mix(c, s.black, 0.55)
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
}

/// The composer's boxes, edge, glow and its menus' current row, and the one selection blue.
fn composer(s: &Surfaces, i: &Inks) -> Composer {
    let (fg, card, dark) = (s.fg, s.card, s.dark);
    // Your reference (2026-11-21, "the FEELS"): the box a whisper above the page (2.5 %),
    // the box you type in a step more (5.5 %), its edge lit from above (14 % along the top,
    // 8 % down the sides). Light: toward white, the light still from above (a white top,
    // a darker bottom).
    // The outer box a step darker since your words (2026-11-22: "make the outter background
    // … slighly darker", every theme): 1.2 % over the page dark (was 2.5), 20 % toward white
    // light (was 40). A light theme's top edge a plain line that shows on the near-white box
    // (your report the same day: it had vanished as white; the designer's call), its
    // bottom a step darker (still lit from above).
    let (outer, inner, glow_top, glow_bottom) = if dark {
        (
            mix(card, fg, 0.012),
            mix(card, fg, 0.055),
            mix(card, fg, 0.14),
            mix(card, fg, 0.08),
        )
    } else {
        let inner = mix(card, s.white, 0.80);
        let top = readable(mix(card, fg, 0.06), &[inner], SOFT_LINE_MIN);
        (mix(card, s.white, 0.20), inner, top, mix(top, fg, 0.06))
    };
    let start = if dark { 0.12 } else { 0.08 };
    let menu_current = (0..=6)
        .map(|k| mix(inner, i.accent, start - 0.02 * k as f32))
        .find(|&c| {
            contrast(i.ink, c) >= TEXT_MIN
                && contrast(i.text_dim, c) >= TEXT_MIN
                && contrast(i.accent, c) >= MARK_MIN
        })
        .unwrap_or(inner);
    Composer {
        outer,
        inner,
        // Raised over the panel, lighter on every theme (the designer's call): dark, steps
        // toward the ink; light, toward white (an input field). The outer edge held to
        // `SOFT_LINE_MIN` on what it divides; the inner box has no edge (the designer: its
        // fill on the outer's sets it apart).
        edge: readable(
            mix(card, fg, if dark { 0.07 } else { 0.10 }),
            &[card, outer],
            SOFT_LINE_MIN,
        ),
        glow_top,
        glow_bottom,
        menu_current,
        // One selection blue on every surface and theme (batch 3, chore 3; the terminal's
        // too, `resolve`): visible on the page, the box fill and the sidebar.
        selection: selection_wash(card, i.ink, &[card, inner, s.canvas]),
    }
}

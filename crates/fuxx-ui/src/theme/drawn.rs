//! Every chrome colour pair the UI draws, with its contrast floor (tests and the token board).

use super::*;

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
        let mut pairs = self.on_surfaces(&ui);
        pairs.extend(self.text_in_colour(&ui));
        pairs.extend(self.lines(&ui));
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

    /// The surfaces rows, overlays and pane tab bars are drawn on.
    fn drawn_surfaces(&self, ui: &UiColors) -> [(&'static str, Rgb); 12] {
        // Rows, tinted rows, overlays and pane tab bars (on the sidebar colour).
        [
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
        ]
    }

    /// Text, marks and tab colours on every surface they're drawn on.
    fn on_surfaces(&self, ui: &UiColors) -> Vec<DrawnPair> {
        let surfaces = self.drawn_surfaces(ui);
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
        pairs
    }

    /// Text drawn in a colour or on one: on the accent, the selection, the waiting colour.
    fn text_in_colour(&self, ui: &UiColors) -> Vec<DrawnPair> {
        let sidebar = self.drawn_surfaces(ui)[0];
        let mut pairs = Vec::new();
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
        pairs.push(pair(("ring_waiting", ui.ring_waiting), sidebar, TEXT_MIN));
        // A waiting sidebar row's "Needs input" (M11i), as text on its tint, hovered or not,
        // and on the selection's tint when it's selected.
        for on in [
            ("waiting_tint", ui.waiting_tint),
            ("waiting_hover", ui.waiting_hover),
            ("row_selected", ui.row_selected),
            ("side_selected", ui.side_selected),
        ] {
            pairs.push(pair(("ring_waiting", ui.ring_waiting), on, TEXT_MIN));
        }
        pairs
    }

    /// The lines: borders, dividers, guides, the progress track.
    fn lines(&self, ui: &UiColors) -> Vec<DrawnPair> {
        let sidebar = self.drawn_surfaces(ui)[0];
        let mut pairs = Vec::new();
        let terminal = ("terminal", self.background);
        let lines = [
            // Also the line between pane tabs (M11b), drawn on the bar's colour only.
            (("sidebar_border", ui.sidebar_border), sidebar),
            (("sidebar_border", ui.sidebar_border), terminal),
            (("divider", ui.divider), terminal),
            (("panel_border", ui.panel_border), ("panel", ui.panel)),
            (("panel_border", ui.panel_border), terminal),
            // A card's edge on the canvas and on the card; the Files tree's guides on the panel's
            // fills (M11al Task 10).
            (("card_border", ui.card_border), sidebar),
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
        pairs
    }
}

fn pair(
    (fg_name, fg): (&'static str, Rgb),
    (bg_name, bg): (&'static str, Rgb),
    min: f32,
) -> DrawnPair {
    DrawnPair {
        fg_name,
        fg,
        bg_name,
        bg,
        min,
    }
}

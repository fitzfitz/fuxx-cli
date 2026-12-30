//! The folder picker drawn (chore 2026-12-30): the search, the folders (the only part that scrolls), the three actions, and
//! what the keys do; This Computer's folders beside it. Must not: make its rows (`folder_picker.rs`), or open and close it
//! (`menus.rs`).

use super::*;
use crate::usage_view::{heading, quiet};
use fuxx_ui::components::cursor_look::PLACEHOLDER_IN;
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::ActiveTheme;
use fuxx_ui::theme::tokens::text;
use gpui::FontWeight;

/// Every row's tile, an action's too: one left edge for the icons, one for the words.
const TILE: f32 = 28.0;
const TILE_RADIUS: f32 = 8.0;
const GLYPH: f32 = 14.0;
const ROW_PAD: f32 = 8.0;
const ROW_GAP: f32 = 10.0;
/// A folder's row (its name over its place), an action's, and the air between two rows.
const FOLDER_H: f32 = 44.0;
const ACTION_H: f32 = 32.0;
const AIR: f32 = 2.0;
/// The search's row, and the foot's.
const SEARCH_H: f32 = 38.0;
const FOOT_H: f32 = 24.0;
/// Recent's eight and their heading fit; with less room over the chip the folders scroll, never under three of them.
const FOLDERS_MAX: f32 = 24.0 + 8.0 * (FOLDER_H + AIR);
const FOLDERS_MIN: f32 = 3.0 * (FOLDER_H + AIR);
/// Between two of the picker's parts.
const RULE_AIR: f32 = 4.0;
/// What the picker is besides its folders, from the window's top to its chip.
const REST: f32 = SEARCH_H
    + 3.0 * (1.0 + 2.0 * RULE_AIR)
    + 3.0 * ACTION_H
    + 2.0 * AIR
    + FOOT_H
    + 2.0 * (1.0 + 4.0) // the panel's rim and inside
    + MENU_GAP
    + MENU_EDGE;

/// The most the folders grow over a chip `room` under the window's top.
fn folders_max(room: f32) -> f32 {
    (room - REST).clamp(FOLDERS_MIN, FOLDERS_MAX)
}

/// A row's own look, over what all rows share (`AgentTab::picker_line`).
struct Look {
    glyph: Icon,
    name: SharedString,
    /// Where a folder lives; none for an action.
    place: Option<SharedString>,
    folder: bool,
    current: bool,
    /// ✓, ⌘N or ›.
    right: Option<AnyElement>,
    /// Its scenes' name.
    probe: String,
}

impl Look {
    fn action(glyph: Icon, name: &'static str, right: Option<AnyElement>) -> Self {
        Self {
            glyph,
            name: name.into(),
            place: None,
            folder: false,
            current: false,
            right,
            probe: name.to_string(),
        }
    }
}

impl AgentTab {
    /// The folder menu's panel content, and This Computer's list beside it while open.
    pub(super) fn folder_menu(&self, cx: &mut Context<Self>) -> (AnyElement, Option<AnyElement>) {
        let ui = cx.theme().ui();
        let Some(picker) = &self.picker else {
            return (div().into_any_element(), None);
        };
        let selected = picker.selected;
        let (mut folders, mut actions) = (Vec::new(), Vec::new());
        for (i, row) in picker.rows.iter().enumerate() {
            let el = self.picker_row(("box-folder", i), row, selected == Some(i), &ui, cx);
            match row {
                PickerRow::Heading(_) | PickerRow::Folder { .. } => folders.push(el),
                PickerRow::ThisComputer | PickerRow::NewProject | PickerRow::NoProject => {
                    actions.push(el)
                }
            }
        }
        let chip = self.folder_chip_at.get();
        let most = chip.map_or(FOLDERS_MAX, |chip| folders_max(f32::from(chip.top())));
        let ruled = !folders.is_empty() && !actions.is_empty();
        let none = folders.is_empty() && actions.is_empty();
        let list = div()
            .id("box-folder-rows")
            .flex()
            .flex_col()
            .gap(px(AIR))
            .max_h(px(most))
            .overflow_y_scroll()
            .track_scroll(&picker.scroll)
            .children(folders);
        let menu = div()
            .key_context("FolderPicker")
            .map(|menu| picker_keys(menu, cx))
            .flex()
            .flex_col()
            .child(self.picker_search(&picker.search, &ui, cx))
            .child(rule(&ui))
            .child(list)
            .when(none, |d| d.child(quiet("No match", &ui)))
            .when(ruled, |d| d.child(rule(&ui)))
            .child(div().flex().flex_col().gap(px(AIR)).children(actions))
            .child(rule(&ui))
            .child(foot(&ui))
            .into_any_element();
        let side = picker
            .computer
            .as_ref()
            .map(|(rows, loading)| self.computer_panel(rows, *loading, &ui, cx));
        (menu, side)
    }

    /// The search: a glass and the words, no box of its own. The glass stands over the tiles' glyphs, the words over the
    /// names.
    fn picker_search(
        &self,
        search: &Entity<NameInput>,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let empty = search.read(cx).text().is_empty();
        let placeholder = div()
            .absolute()
            .top_0()
            .left(px(PLACEHOLDER_IN))
            .right_0()
            .truncate()
            .text_color(hsla(ui.text_dim))
            .child(SEARCH);
        div()
            .h(px(SEARCH_H))
            .flex_none()
            .px(px(ROW_PAD))
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .child(
                div()
                    .flex_none()
                    .w(px(TILE))
                    .flex()
                    .justify_center()
                    .child(icon(Icon::Search, px(GLYPH), hsla(ui.text_dim))),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .child(search.clone())
                    .when(empty, |d| d.child(placeholder)),
            )
            .into_any_element()
    }

    /// This Computer's folders, beside the picker.
    fn computer_panel(
        &self,
        rows: &[PickerRow],
        loading: bool,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut items: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .map(|(i, row)| self.picker_row((COMPUTER_ROWS, i), row, false, ui, cx))
            .collect();
        if loading {
            items.push(quiet("Loading\u{2026}", ui));
        } else if items.is_empty() {
            items.push(quiet("No folders", ui));
        }
        let panel = fuxx_ui::components::overlay_panel::shell(ui, MENU_WIDTH)
            .p(px(4.))
            .gap(px(0.))
            .occlude()
            .child(heading(THIS_COMPUTER.into(), ui))
            .child(
                div()
                    .id("box-computer-rows")
                    .flex()
                    .flex_col()
                    .gap(px(AIR))
                    .max_h(px(MENU_LIST_MAX))
                    .overflow_y_scroll()
                    .children(items),
            );
        self.marked("computer", div().child(panel))
            .into_any_element()
    }

    /// ↑/↓ in the picker's search: the row it moves to lights (`folder_picker::moved`), and is in sight.
    fn picker_move(&mut self, down: bool, cx: &mut Context<Self>) {
        let Some(picker) = self.picker.as_mut() else {
            return;
        };
        picker.selected = crate::folder_picker::moved(&picker.rows, picker.selected, down);
        if let Some(at) = picker.selected
            && matches!(picker.rows.get(at), Some(PickerRow::Folder { .. }))
        {
            // The folders come first, so a folder's place in the rows is its place in the list. The first one brings its
            // heading with it.
            picker.scroll.scroll_to_item(if at == 1 { 0 } else { at });
        }
        cx.notify();
    }

    /// ⌘`n` in the picker's search: Recent's row `n` opens.
    fn pick_recent(&mut self, n: u8, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.picker.as_ref().and_then(|p| {
            p.rows
                .iter()
                .find(|r| matches!(r, PickerRow::Folder { shortcut: Some(k), .. } if *k == n))
                .cloned()
        });
        if let Some(row) = row {
            self.pick_row(row, cx);
            self.keyboard_back(window, cx);
        }
    }

    /// One of the picker's rows, drawn; `selected`: the row ↑/↓ moved to.
    fn picker_row(
        &self,
        id: (&'static str, usize),
        row: &PickerRow,
        selected: bool,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let glyph = |glyph, ink| icon(glyph, px(GLYPH), hsla(ink)).into_any_element();
        let look = match row {
            PickerRow::Heading(h) => return heading((*h).into(), ui),
            PickerRow::Folder {
                shown,
                name,
                place,
                current,
                shortcut,
                ..
            } => Look {
                glyph: match name == "Home" && place == "~" {
                    true => Icon::House,
                    false => Icon::Folder,
                },
                name: name.clone().into(),
                place: (!place.is_empty()).then(|| place.clone().into()),
                folder: true,
                current: *current,
                right: match current {
                    true => Some(glyph(Icon::Check, ui.accent)),
                    false => shortcut.map(|n| key_words(format!("\u{2318}{n}"), ui)),
                },
                // Probed by its shown path (the scenes find rows by it).
                probe: shown.clone(),
            },
            PickerRow::ThisComputer => {
                let more = glyph(Icon::ChevronRight, ui.text_dim);
                Look::action(Icon::FolderOpen, THIS_COMPUTER, Some(more))
            }
            PickerRow::NewProject => Look::action(Icon::Plus, NEW_PROJECT, None),
            PickerRow::NoProject => Look::action(Icon::Circle, NO_PROJECT, None),
        };
        self.picker_line(id, row.clone(), look, selected, ui, cx)
    }

    /// What every row shares: a tile, the words, what stands at its right; its click picks `row`.
    fn picker_line(
        &self,
        id: (&'static str, usize),
        row: PickerRow,
        look: Look,
        selected: bool,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hover = ui.composer_pill_hover;
        let ink = if look.current { ui.accent } else { ui.text_dim };
        // On a tinted row the tile is the panel's own colour, or it would be gone.
        let fill = if look.current || selected {
            ui.composer_inner
        } else {
            hover
        };
        let tile = div()
            .flex_none()
            .size(px(TILE))
            .rounded(px(TILE_RADIUS))
            .flex()
            .items_center()
            .justify_center()
            // An action's glyph stands bare in the same place: the tiles are the folders'.
            .when(look.folder, |d| d.bg(hsla(fill)))
            .child(icon(look.glyph, px(GLYPH), hsla(ink)));
        let name = div()
            .truncate()
            .line_height(px(18.))
            .when(look.folder, |d| d.font_weight(FontWeight::MEDIUM))
            .child(look.name);
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(name)
            .children(look.place.map(|place| {
                div()
                    .truncate()
                    .line_height(px(15.))
                    .text_size(px(text::META))
                    .text_color(hsla(ui.text_dim))
                    .child(place)
            }));
        let el = div()
            .id(id)
            .relative()
            .flex_none()
            .h(px(if look.folder { FOLDER_H } else { ACTION_H }))
            .px(px(ROW_PAD))
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .rounded(px(ROW_RADIUS))
            .cursor_pointer()
            .hover(move |s| s.bg(hsla(hover)))
            .when(look.current, |d| d.bg(hsla(ui.menu_current)))
            .when(selected, |d| d.bg(hsla(hover)))
            .child(tile)
            .child(words)
            .children(look.right)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.pick_row(row.clone(), cx);
                this.keyboard_back(window, cx);
            }));
        let probe = match id.0 {
            COMPUTER_ROWS => format!("{THIS_COMPUTER} \u{25b8} {}", look.probe),
            _ => look.probe,
        };
        self.marked_row(probe, el).into_any_element()
    }
}

/// The picker's keys, on its panel.
fn picker_keys(menu: Div, cx: &mut Context<AgentTab>) -> Div {
    use crate::agent_tab::{
        FolderDown, FolderPick1, FolderPick2, FolderPick3, FolderPick4, FolderPick5, FolderPick6,
        FolderPick7, FolderPick8, FolderUp,
    };
    menu.on_action(cx.listener(|this, _: &FolderUp, _, cx| this.picker_move(false, cx)))
        .on_action(cx.listener(|this, _: &FolderDown, _, cx| this.picker_move(true, cx)))
        .on_action(cx.listener(|this, _: &FolderPick1, w, cx| this.pick_recent(1, w, cx)))
        .on_action(cx.listener(|this, _: &FolderPick2, w, cx| this.pick_recent(2, w, cx)))
        .on_action(cx.listener(|this, _: &FolderPick3, w, cx| this.pick_recent(3, w, cx)))
        .on_action(cx.listener(|this, _: &FolderPick4, w, cx| this.pick_recent(4, w, cx)))
        .on_action(cx.listener(|this, _: &FolderPick5, w, cx| this.pick_recent(5, w, cx)))
        .on_action(cx.listener(|this, _: &FolderPick6, w, cx| this.pick_recent(6, w, cx)))
        .on_action(cx.listener(|this, _: &FolderPick7, w, cx| this.pick_recent(7, w, cx)))
        .on_action(cx.listener(|this, _: &FolderPick8, w, cx| this.pick_recent(8, w, cx)))
}

/// A line between two parts, from edge to edge of the panel.
fn rule(ui: &UiColors) -> Div {
    div()
        .flex_none()
        .h(px(1.))
        .mx(px(-4.))
        .my(px(RULE_AIR))
        .bg(hsla(ui.menu_rule))
}

/// Small quiet words: a row's ⌘N, the foot's.
fn key_words(words: String, ui: &UiColors) -> AnyElement {
    div()
        .flex_none()
        .text_size(px(text::META))
        .text_color(hsla(ui.text_dim))
        .child(SharedString::from(words))
        .into_any_element()
}

/// What the keys do.
fn foot(ui: &UiColors) -> Div {
    let hints = ["\u{2191}\u{2193} move", "\u{21b5} open", "esc close"];
    div()
        .flex_none()
        .h(px(FOOT_H))
        .px(px(ROW_PAD))
        .flex()
        .items_center()
        .gap(px(14.))
        .children(hints.map(|hint| key_words(hint.into(), ui)))
}

#[cfg(test)]
#[path = "folder_menu_tests.rs"]
mod tests;

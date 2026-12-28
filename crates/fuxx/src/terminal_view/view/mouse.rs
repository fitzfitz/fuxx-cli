//! The mouse: selecting, links and files under it, fuxx's menu, and reports to a program that asked for them. Must not:
//! open a link itself (its owner does).

use super::{TerminalEvent, TerminalView};
use alacritty_terminal::index::{Point, Side};
use alacritty_terminal::selection::SelectionType;
use alacritty_terminal::term::TermMode;
use fuxx_term::links::Link;
use fuxx_term::mouse;
use fuxx_term::mouse::{Button, Mods, MouseAction};
use fuxx_terminal_ui::settings::TerminalSettings;
use gpui::{
    Context, DispatchPhase, Entity, Modifiers, ModifiersChangedEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Window, point, prelude::*,
};

impl TerminalView {
    /// Grid point, cell side and viewport col/row under a window position, or `None` before the
    /// first paint. Always in range: `grid_point` clamps to the painted dims and the live offset.
    pub(super) fn point_at(&self, pos: gpui::Point<Pixels>) -> Option<(Point, Side, usize, usize)> {
        if self.cards_on.get() {
            return self.card_point_at(pos).map(|(point, side, _)| {
                let row = point.line.0.max(0) as usize;
                (point, side, point.column.0, row)
            });
        }
        let layout = self.layout.get()?;
        let display_offset = self.core.display_offset();
        let (point, side) = layout.grid_point(pos, display_offset);
        let row = (point.line.0 + display_offset as i32) as usize;
        Some((point, side, point.column.0, row))
    }

    /// In card view (M11ab): the grid point under `pos` in the rows painted last frame, the
    /// selection's own region while selecting (so it stays in one card), and whether that
    /// region is the live box.
    pub(super) fn card_point_at(&self, pos: gpui::Point<Pixels>) -> Option<(Point, Side, bool)> {
        let cards = self.cards.borrow();
        let (x, y) = (f32::from(pos.x), f32::from(pos.y));
        // Held while a selection or the program's mouse press lasts: a drag or a release over a
        // gap or the chips still lands in the region it started in (final review #1).
        let held = self.selecting || self.mouse_reported;
        let region = match (&self.card_region, held) {
            (Some(key), true) => cards.regions.iter().find(|r| &r.key == key),
            _ => cards.regions.iter().find(|r| y >= r.y && y < r.bottom),
        }?;
        let cell = self.card_cell.get();
        let cols = self.core.dims().cols;
        let (point, side) = fuxx_terminal_ui::cards::card_point(
            (x, y),
            (region.x, region.y),
            region.top,
            cell,
            cols,
        );
        // Kept to the region's own rows.
        let rows = ((region.bottom - region.y) / cell.1).round().max(1.0) as i32;
        let line = point.line.max(region.top).min(region.top + (rows - 1));
        Some((Point::new(line, point.column), side, region.live))
    }

    pub(super) fn on_mouse_down(
        &mut self,
        e: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus_handle.focus(window, cx);
        // A press on a block's bar picks that block (no scroll), and never reaches the
        // selection or the program.
        if cx.global::<TerminalSettings>().command_blocks {
            let hit = self.gutter.borrow().hit(e.position).map(|b| b.id.clone());
            if let Some(id) = hit {
                self.set_chosen_block(Some(id), cx);
                return;
            }
        }
        // A press in the grid closes the chip and drops the picked block.
        if self.hide_chip() | self.chosen_block.take().is_some() {
            cx.notify();
        }
        // Batch 3, chore 4: a right-click (⇧ while the program takes the mouse) or a ⌃-click
        // opens fuxx's menu; the selection stays.
        let m = &e.modifiers;
        if let Some(b) = button(e.button)
            && mouse::opens_menu(b, m.control, m.shift, self.core.mode())
        {
            let link = self
                .point_at(e.position)
                .and_then(|(p, ..)| self.core.link_at(p));
            self.open_menu(e.position, link, cx);
            return;
        }
        let Some((point, side, col, row)) = self.point_at(e.position) else {
            return;
        };
        // In card view a selection stays in the region it starts in, and only the live box
        // reports the mouse to its program (M11ab).
        let card = self
            .cards_on
            .get()
            .then(|| self.card_point_at(e.position))
            .flatten();
        let card_live = card.is_none_or(|(_, _, live)| live);
        if card.is_some() {
            let (x, y) = (f32::from(e.position.x), f32::from(e.position.y));
            self.card_region = self
                .cards
                .borrow()
                .regions
                .iter()
                .find(|r| y >= r.y && y < r.bottom && x >= r.x - 1.0)
                .map(|r| r.key.clone());
        }
        let m = &e.modifiers;
        if e.button == MouseButton::Left && m.platform {
            self.pressed_link = self.core.link_at(point);
            self.pressed_file = None;
            if self.pressed_link.is_none()
                && let Some((link, file)) = self.file_under(point)
            {
                self.pressed_link = Some(link);
                self.pressed_file = Some(file);
            }
            if self.pressed_link.is_some() {
                return;
            }
        }
        let mode = self.core.mode();
        if mouse::wants_mouse(mode, m.shift) && card_live {
            if let Some(button) = button(e.button)
                && let Some(bytes) =
                    mouse::report(button, MouseAction::Press, mods(m), col, row, mode)
            {
                self.report(&bytes);
                self.mouse_reported = true;
            }
        } else if e.button == MouseButton::Left {
            // With mouse reporting on, shift is the "select locally" bypass, so a shift-press
            // starts a selection there instead of extending one (there's usually none to extend).
            if m.shift && !mode.intersects(TermMode::MOUSE_MODE) {
                self.core.extend_selection(point, side);
            } else {
                let ty = match e.click_count {
                    1 => SelectionType::Simple,
                    2 => SelectionType::Semantic,
                    _ => SelectionType::Lines,
                };
                // A plain click leaves an empty Simple selection, which selects nothing.
                self.core.start_selection(ty, point, side);
            }
            self.selecting = true;
        }
        cx.notify();
    }

    /// Window-wide (registered in paint), so a drag that leaves the pane keeps selecting.
    fn on_mouse_move(&mut self, e: &MouseMoveEvent, over_pane: bool, cx: &mut Context<Self>) {
        let Some((point, side, col, row)) = self.point_at(e.position) else {
            return;
        };
        if self.selecting && e.pressed_button == Some(MouseButton::Left) {
            self.core.extend_selection(point, side);
            cx.notify();
        } else if self.mouse_reported {
            let mode = self.core.mode();
            if mouse::wants_mouse(mode, e.modifiers.shift)
                && let Some(button) = e.pressed_button.and_then(button)
                && let Some(bytes) = mouse::report(
                    button,
                    MouseAction::Drag,
                    mods(&e.modifiers),
                    col,
                    row,
                    mode,
                )
            {
                self.report(&bytes);
            }
        }
        let hovered = if e.modifiers.platform && over_pane {
            self.core
                .link_at(point)
                .or_else(|| self.known_file_under(point, cx))
        } else {
            None
        };
        if hovered != self.hovered {
            self.hovered = hovered;
            cx.notify();
        }
        self.follow_gutter(e.position, over_pane && e.pressed_button.is_none(), cx);
    }

    /// Window-wide (registered in paint), so a release outside the pane still ends a drag.
    fn on_mouse_up(&mut self, e: &MouseUpEvent, over_pane: bool, cx: &mut Context<Self>) {
        let at = self.point_at(e.position);
        let file = self.pressed_file.take();
        if let Some(link) = self.pressed_link.take()
            && over_pane
            && let Some((point, ..)) = at
        {
            match file {
                // A path: the same text under the release, then a file on disk (checked off the
                // UI thread), opens in a file tab.
                Some((path, line)) => {
                    if self
                        .core
                        .path_at(point)
                        .is_some_and(|under| under.url == link.url)
                    {
                        self.open_file_if_there(path, line, cx);
                    }
                }
                // Compare by url: a link's grid lines shift when new output scrolls the screen.
                // `link_at` only returns http/https/mailto; the workspace routes it (chore 6).
                None => {
                    if self
                        .core
                        .link_at(point)
                        .is_some_and(|under| under.url == link.url)
                    {
                        cx.emit(TerminalEvent::OpenLink(link.url));
                    }
                }
            }
        }
        if self.mouse_reported {
            self.mouse_reported = false;
            if let Some((_, _, col, row)) = at
                && let Some(button) = button(e.button)
                && let Some(bytes) = mouse::report(
                    button,
                    MouseAction::Release,
                    mods(&e.modifiers),
                    col,
                    row,
                    self.core.mode(),
                )
            {
                self.report(&bytes);
            }
        }
        self.selecting = false;
        self.card_region = None;
    }

    pub(super) fn on_modifiers_changed(
        &mut self,
        e: &ModifiersChangedEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !e.modifiers.platform && self.hovered.is_some() {
            self.hovered = None;
            cx.notify();
        }
    }

    /// The file path under `point` (its text as a link, and the file with its line), resolved
    /// against this terminal's folder; whether it exists is not checked here.
    fn file_under(&self, point: Point) -> Option<(Link, (std::path::PathBuf, Option<usize>))> {
        let link = self.core.path_at(point)?;
        let r = fuxx_term::links::path_ref(&link.url)?;
        let home = fuxx_base::paths::home();
        let path =
            fuxx_term::links::resolve_path(&r.path, self.folder.as_deref(), home.as_deref())?;
        Some((link, (path, r.line)))
    }

    /// The file path under `point` while ⌘ is held, if it is known to be a file; an unknown one
    /// is looked up off the UI thread (at most 256 kept), and drawn on the next move.
    fn known_file_under(&mut self, point: Point, cx: &mut Context<Self>) -> Option<Link> {
        let (link, (path, _)) = self.file_under(point)?;
        match self.files_seen.get(&path) {
            Some(true) => Some(link),
            Some(false) => None,
            None => {
                if self.files_seen.len() >= 256 {
                    self.files_seen.clear();
                }
                // Asked once: a second move before the answer doesn't ask again.
                self.files_seen.insert(path.clone(), false);
                let check = path.clone();
                let found = cx.background_spawn(async move { check.is_file() });
                cx.spawn(async move |this, cx| {
                    let is_file = found.await;
                    this.update(cx, |this, cx| {
                        this.files_seen.insert(path, is_file);
                        if is_file {
                            cx.notify();
                        }
                    })
                    .ok();
                })
                .detach();
                None
            }
        }
    }

    /// A ⌘-clicked path: once found to be a file (off the UI thread), the workspace opens it.
    fn open_file_if_there(
        &mut self,
        path: std::path::PathBuf,
        line: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        let check = path.clone();
        let found = cx.background_spawn(async move { check.is_file() });
        cx.spawn(async move |this, cx| {
            if found.await {
                this.update(cx, |_, cx| cx.emit(TerminalEvent::OpenFile { path, line }))
                    .ok();
            }
        })
        .detach();
    }

    /// Ask for fuxx's menu at `at`, the link under it kept underlined while it is open.
    fn open_menu(&mut self, at: gpui::Point<Pixels>, link: Option<Link>, cx: &mut Context<Self>) {
        self.menu_link = link.clone();
        cx.emit(TerminalEvent::ContextMenu {
            at,
            selection: self.core.selection_text(),
            link: link.map(|l| l.url),
        });
        cx.notify();
    }

    /// ⇧F10: the menu at the selection's end, else the cursor.
    pub(super) fn show_menu(
        &mut self,
        _: &fuxx_workspace::actions::ShowMenu,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(l) = self.layout.get() else {
            return;
        };
        let (col, row) = self.core.menu_cell();
        let at = point(
            l.origin.x + l.cell_width * (col + 1) as f32,
            l.origin.y + l.line_height * (row + 1) as f32,
        );
        self.open_menu(at, None, cx);
    }

    /// fuxx's menu closed: its link is no longer underlined.
    pub fn menu_closed(&mut self, cx: &mut Context<Self>) {
        if self.menu_link.take().is_some() {
            cx.notify();
        }
    }
}

pub(super) fn mods(m: &Modifiers) -> Mods {
    Mods {
        shift: m.shift,
        alt: m.alt,
        ctrl: m.control,
    }
}

pub(super) fn button(b: MouseButton) -> Option<Button> {
    match b {
        MouseButton::Left => Some(Button::Left),
        MouseButton::Middle => Some(Button::Middle),
        MouseButton::Right => Some(Button::Right),
        _ => None,
    }
}

/// Follow the mouse's moves and releases anywhere in the window this frame (a drag that leaves
/// the pane keeps going; paint-phase registrations last one frame), for both views.
pub(super) fn follow_mouse(
    view: &Entity<TerminalView>,
    hitbox: &gpui::Hitbox,
    window: &mut Window,
) {
    window.on_mouse_event({
        let view = view.clone();
        let hitbox = hitbox.clone();
        move |e: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                let over_pane = hitbox.is_hovered(window);
                view.update(cx, |this, cx| this.on_mouse_move(e, over_pane, cx));
            }
        }
    });
    let view = view.clone();
    let hitbox = hitbox.clone();
    window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble {
            let over_pane = hitbox.is_hovered(window);
            view.update(cx, |this, cx| this.on_mouse_up(e, over_pane, cx));
        }
    });
}

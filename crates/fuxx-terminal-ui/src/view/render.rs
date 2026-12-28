//! One frame of the view: its handlers, its canvas (`screen`), and what lies over it. Must not: paint cells itself
//! (`paint` does).

use super::TerminalView;
use super::chip::{ChipSlots, chip_element};
use super::screen::{Blocks, Cards, Screen};
use crate::settings::TerminalSettings;
use alacritty_terminal::term::TermMode;
use fuxx_ui::components::cursor_look;
use fuxx_ui::components::cursor_prefs::CursorPrefs;
use fuxx_ui::components::text_cursor::CursorSettings;
use fuxx_ui::theme::UiColors;
use gpui::{AnyElement, Context, MouseButton, Window, div, prelude::*};
use std::path::PathBuf;
use std::time::Duration;

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = self.theme.ui();
        // What lies over the canvas goes by what it last drew: only its prepaint knows the
        // width, which decides on card view.
        let in_cards = self.cards_on.get();
        if in_cards {
            self.tick_running_chip(cx);
        }
        let screen = self.screen(&ui, window, cx);
        let chip = self.chip_over(in_cards, &ui, cx);
        let (ctx_row, welcome, overlays) = match in_cards {
            true => (
                self.context_row(&ui, cx),
                self.welcome(&ui, cx),
                self.card_overlays(&ui, cx),
            ),
            false => (None, None, Vec::new()),
        };

        div()
            .size_full()
            .track_focus(&self.focus_handle)
            .key_context("Terminal")
            .on_key_down(cx.listener(Self::on_key_down))
            .on_scroll_wheel(cx.listener(Self::on_scroll_wheel))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::on_mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::on_mouse_down))
            // Batch 3, chore 5: files dropped on it (from Finder or the Files tree) are typed
            // as their shell-escaped paths, as macOS terminals do.
            .on_drop(cx.listener(|this, paths: &gpui::ExternalPaths, _, cx| {
                this.drop_paths(paths.paths(), cx)
            }))
            .on_drop(
                cx.listener(|this, drag: &fuxx_workspace::drag::PathDrag, _, cx| {
                    let paths: Vec<PathBuf> = drag.paths.iter().map(|p| p.path.clone()).collect();
                    this.drop_paths(&paths, cx)
                }),
            )
            .on_modifiers_changed(cx.listener(Self::on_modifiers_changed))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::show_menu))
            .on_action(cx.listener(Self::paste_clipboard))
            .on_action(cx.listener(Self::scroll_page_up))
            .on_action(cx.listener(Self::scroll_page_down))
            .on_action(cx.listener(Self::prev_command))
            .on_action(cx.listener(Self::next_command))
            .on_action(cx.listener(Self::copy_command_output))
            .on_action(cx.listener(Self::copy_command))
            .on_action(cx.listener(Self::copy_command_and_output))
            .on_action(cx.listener(Self::rerun_command))
            .child(screen.element())
            .children(chip)
            .children(welcome)
            .children(overlays)
            .children(ctx_row)
    }
}

impl TerminalView {
    /// The running chip's time moves once a second (only while one runs in card view).
    fn tick_running_chip(&mut self, cx: &mut Context<Self>) {
        if self.run.started().is_none() || self.tick_pending {
            return;
        }
        self.tick_pending = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let _ = this.update(cx, |this, cx| {
                this.tick_pending = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// What this frame's canvas needs.
    fn screen(&self, ui: &UiColors, window: &Window, cx: &mut Context<Self>) -> Screen {
        let settings = cx.global::<TerminalSettings>();
        let blocks_on = settings.command_blocks;
        let cards_wanted = settings.shell_cards && blocks_on;
        let now = fuxx_base::clock::now().duration_since(std::time::UNIX_EPOCH);
        Screen {
            view: cx.entity(),
            core: self.core.clone(),
            theme: self.theme,
            ui: *ui,
            split: self.split.get(),
            cursor: self.cursor_settings(ui, window, cx),
            motion: self.motion.clone(),
            resized_at: self.resized_at.clone(),
            layout: self.layout.clone(),
            link: self.hovered.clone().or_else(|| self.menu_link.clone()),
            blocks: Blocks {
                on: blocks_on,
                chosen: self.chosen_block.clone().filter(|_| blocks_on),
                hovered: self.hovered_block.clone().filter(|_| blocks_on),
                gutter: self.gutter.clone(),
            },
            cards: Cards {
                wanted: cards_wanted,
                integrated: self.integrated(),
                alt_screen: self.core.mode().contains(TermMode::ALT_SCREEN),
                marks_seen: self.marks_seen,
                utc_offset: fuxx_base::clock::utc_offset(now.map_or(0, |d| d.as_millis() as u64)),
                chosen: self.chosen_block.clone(),
                state: self.cards.clone(),
                on: self.cards_on.clone(),
                line_h: self.card_line_h.clone(),
                cell: self.card_cell.clone(),
            },
        }
    }

    fn cursor_settings(
        &self,
        ui: &UiColors,
        window: &Window,
        cx: &Context<Self>,
    ) -> CursorSettings {
        let prefs = CursorPrefs::get(cx);
        CursorSettings {
            setting: prefs.shape,
            focused: self.focus_handle.is_focused(window),
            key_window: self.key_window(window),
            motion: fuxx_ui::platform::reduce_motion::Motion::get(cx).animations
                && !cx.reduce_motion(),
            glide: prefs.glide,
            glow: prefs.glow,
            fun: prefs.fun,
            color: cursor_look::cursor_color(self.status, prefs.follows_status, ui, &self.theme),
        }
    }

    /// The chip over the hovered block (never in card view: a card has its own buttons).
    fn chip_over(
        &self,
        in_cards: bool,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let blocks_on = cx.global::<TerminalSettings>().command_blocks;
        let chip = match blocks_on && !in_cards {
            true => self.chip(ui),
            false => None,
        };
        if chip.is_none() {
            self.chip_bounds.set(None);
        }
        let slots = ChipSlots {
            chip: self.chip_bounds.clone(),
            #[cfg(feature = "ui-shots")]
            buttons: self.chip_button_bounds.clone(),
            #[cfg(feature = "ui-shots")]
            command: self.chip_command_bounds.clone(),
        };
        chip.map(|chip| chip_element(chip, ui, slots, cx))
    }

    /// The cards' buttons and drag handles, cut to the column's view (final review #5): nothing
    /// over the padding or the bar.
    fn card_overlays(&self, ui: &UiColors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (hits, origin, view) = {
            let cards = self.cards.borrow();
            (cards.hits.clone(), cards.origin, cards.view_rect)
        };
        hits.iter()
            .filter_map(|hit| crate::cards::clip_hit(hit, view))
            .map(|hit| self.card_overlay(hit, origin, ui, cx))
            .collect()
    }
}

//! One frame of the view: its handlers, its canvas, and what lies over it. Must not: paint cells itself (`paint` does).

use super::TerminalView;
use super::chip::{ChipSlots, chip_element};
use super::mouse::follow_mouse;
use crate::blocks as block_view;
use crate::cards::inset;
use crate::paint::{
    BlockMarks, CardPaint, GridLayout, layout_cards, paint_cards, paint_grid, pane_dims,
};
use crate::settings::TerminalSettings;
use alacritty_terminal::term::TermMode;
use fuxx_term::grid;
use fuxx_term::term_dims::CellPx;
use fuxx_ui::components::cell_metrics::CellMetrics;
use fuxx_ui::components::cursor_look;
use fuxx_ui::components::cursor_look::Frames;
use fuxx_ui::components::cursor_prefs::CursorPrefs;
use fuxx_ui::components::text_cursor::CursorSettings;
use fuxx_ui::typeface::Typeface;
use gpui::{Context, CursorStyle, HitboxBehavior, MouseButton, Window, canvas, div, prelude::*};
use std::path::PathBuf;
use std::time::{Duration, Instant};

impl Render for TerminalView {
    #[expect(
        clippy::too_many_lines,
        reason = "divided into its steps in the next commits"
    )]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        let key_window = self.key_window(window);
        let theme = self.theme;
        let ui = theme.ui();
        let blocks = cx.global::<TerminalSettings>();
        let blocks_on = blocks.command_blocks;
        // M11ab: what card view needs that's known here; the width is known at prepaint.
        let shell_cards = blocks.shell_cards && blocks_on;
        let integrated = self.integrated();
        let alt_screen = self.core.mode().contains(TermMode::ALT_SCREEN);
        let marks_seen = self.marks_seen;
        let utc_offset = fuxx_base::clock::utc_offset(
            fuxx_base::clock::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64),
        );
        let cards_state = self.cards.clone();
        let cards_on = self.cards_on.clone();
        let card_line_h = self.card_line_h.clone();
        let card_cell = self.card_cell.clone();
        let card_core = self.core.clone();
        let layout_core = self.core.clone();
        let layout_state = self.cards.clone();
        let layout_theme = theme;
        let was_cards = self.cards_on.get();
        let chosen_card = self.chosen_block.clone();
        // The running chip's time moves once a second (only while one runs in card view).
        if was_cards && self.run.started().is_some() && !self.tick_pending {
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
        let prefs = CursorPrefs::get(cx);
        let cursor = CursorSettings {
            setting: prefs.shape,
            focused,
            key_window,
            motion: fuxx_ui::platform::reduce_motion::Motion::get(cx).animations
                && !cx.reduce_motion(),
            glide: prefs.glide,
            glow: prefs.glow,
            fun: prefs.fun,
            color: cursor_look::cursor_color(self.status, prefs.follows_status, &ui, &theme),
        };
        let motion = self.motion.clone();
        let resize_core = self.core.clone();
        let resized_at = self.resized_at.clone();
        let paint_core = self.core.clone();
        let layout = self.layout.clone();
        let hovered = self.hovered.clone().or_else(|| self.menu_link.clone());
        let split = self.split.get();
        let view = cx.entity();
        let gutter = self.gutter.clone();
        let chosen = self.chosen_block.clone().filter(|_| blocks_on);
        let hovered_block = self.hovered_block.clone().filter(|_| blocks_on);
        let chip = if blocks_on && !was_cards {
            self.chip(&ui)
        } else {
            None
        };
        if chip.is_none() {
            self.chip_bounds.set(None);
        }
        let chip = chip.map(|chip| {
            chip_element(
                chip,
                &ui,
                ChipSlots {
                    chip: self.chip_bounds.clone(),
                    #[cfg(feature = "ui-shots")]
                    buttons: self.chip_button_bounds.clone(),
                    #[cfg(feature = "ui-shots")]
                    command: self.chip_command_bounds.clone(),
                },
                cx,
            )
        });

        let ctx_row = if was_cards {
            self.context_row(&ui, cx)
        } else {
            None
        };
        let welcome = if was_cards {
            self.welcome(&ui, cx)
        } else {
            None
        };
        let overlays: Vec<gpui::AnyElement> = if was_cards {
            let (hits, origin, view) = {
                let cards = self.cards.borrow();
                (cards.hits.clone(), cards.origin, cards.view_rect)
            };
            // Cut to the column's view (final review #5): nothing over the padding or the bar.
            hits.iter()
                .filter_map(|hit| crate::cards::clip_hit(hit, view))
                .map(|hit| self.card_overlay(hit, origin, &ui, cx))
                .collect()
        } else {
            Vec::new()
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
            .child(
                canvas(
                    // prepaint: measure cells, fit the terminal inside the padding of the space
                    // we were given, remember the layout for hit-testing. The hitbox is the
                    // whole pane: a click in the padding lands on the nearest cell.
                    move |bounds, window, cx| {
                        let metrics = CellMetrics::measure(Typeface::get(cx), window);
                        let cards = crate::cards::card_mode(
                            shell_cards,
                            integrated,
                            alt_screen,
                            f32::from(bounds.size.width),
                        );
                        cards_on.set(cards);
                        card_line_h.set(f32::from(metrics.line_height));
                        card_cell.set((
                            f32::from(metrics.cell_width),
                            f32::from(metrics.line_height),
                        ));
                        let grid = GridLayout::fit(
                            inset(bounds, split),
                            metrics.cell_width,
                            metrics.line_height,
                        );
                        let dims = pane_dims(
                            cards,
                            bounds,
                            split,
                            metrics.cell_width,
                            metrics.line_height,
                        );
                        let sent = resize_core.resize(
                            dims,
                            CellPx {
                                width: f32::from(metrics.cell_width).round() as u16,
                                height: f32::from(metrics.line_height).round() as u16,
                            },
                        );
                        if sent {
                            resized_at.set(Some(Instant::now()));
                        }
                        let grid = GridLayout {
                            dims: resize_core.dims(),
                            ..grid
                        };
                        // In card view the grid isn't laid out over the pane (the cards and the
                        // live box place their rows).
                        layout.set((!cards).then_some(grid));
                        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                        // The column laid out now (its composer's place before the pills over
                        // it are placed: `FollowComposer`).
                        let laid = cards.then(|| {
                            layout_cards(
                                &layout_core,
                                &layout_state,
                                marks_seen,
                                utc_offset,
                                split,
                                &layout_theme,
                                &metrics,
                                bounds,
                            )
                        });
                        (metrics, grid.origin, hitbox, laid)
                    },
                    // paint: draw the current screen, set the pointer, follow the mouse.
                    move |bounds, (metrics, origin, hitbox, laid), window, cx| {
                        if let Some(laid) = laid {
                            paint_cards(
                                &CardPaint {
                                    core: &card_core,
                                    state: &cards_state,
                                    split,
                                    theme: &theme,
                                    ui: &ui,
                                    chosen: chosen_card.as_deref(),
                                    metrics: &metrics,
                                    bounds,
                                    cursor: &cursor,
                                },
                                laid,
                                &mut motion.borrow_mut(),
                                window,
                                cx,
                            );
                            let frames = motion.borrow().frames;
                            match frames {
                                Frames::EveryFrame => window.request_animation_frame(),
                                Frames::Breath => {
                                    view.update(cx, |this, cx| this.breathe(window, cx))
                                }
                                Frames::None => {}
                            }
                            window.set_cursor_style(CursorStyle::IBeam, &hitbox);
                            // The card view drags, selects and releases as today's view does
                            // (final review #1).
                            follow_mouse(&view, &hitbox, window);
                            return;
                        }
                        // With command blocks on, the blocks in view come with the screen,
                        // under the same lock (the viewport and 8 rows below, plus the chosen
                        // block); nothing is read for them otherwise.
                        let mut snap = match blocks_on {
                            true => paint_core.snapshot_with_blocks(chosen.as_deref()),
                            false => paint_core.snapshot(),
                        };
                        if let Some(link) = &hovered {
                            let offset = paint_core.display_offset();
                            grid::underline_cells(&mut snap, link.start, link.end, offset);
                        }
                        let look =
                            cursor.look(&snap, &theme, &mut motion.borrow_mut(), Instant::now());
                        let blocks = std::mem::take(&mut snap.blocks);
                        // The chip stops before a right prompt: each command row's cells, from
                        // this frame's screen (one row per block in view).
                        let runs = blocks
                            .iter()
                            .map(|b| {
                                let row = usize::try_from(b.cmd_row).ok()?;
                                block_view::right_run(snap.lines.get(row)?, |c| {
                                    (c.ch == ' ' || c.ch == '\0') && !c.spacer
                                })
                            })
                            .collect();
                        let marks = BlockMarks {
                            blocks,
                            runs,
                            dims: (snap.cols, snap.rows),
                            split,
                            hovered: hovered_block.as_deref(),
                        };
                        let mut painted = None;
                        paint_grid(
                            snap,
                            &theme,
                            &metrics,
                            bounds,
                            origin,
                            look,
                            |window| {
                                painted = Some(marks.paint(&ui, &metrics, bounds, origin, window))
                            },
                            window,
                            cx,
                        );
                        let painted = painted.unwrap_or_default();
                        // The chip stays while output leaves its block where it was; once
                        // the block moves (output scrolled it, a clear, a reflow) or isn't
                        // drawn any more, it closes. Compared by where the command row is
                        // drawn: the scrollback cap can rotate lines with no other sign. A right
                        // prompt that came or went on its row only lays the chip out again.
                        let (moved, run_changed) = match hovered_block.as_deref() {
                            Some(id) => {
                                let before = gutter.borrow().drawn(id).map(|(_, t, r)| (t, r));
                                let after = painted.drawn(id).map(|(_, t, r)| (t, r));
                                (before.map(|b| b.0) != after.map(|a| a.0), before != after)
                            }
                            None => (false, false),
                        };
                        *gutter.borrow_mut() = painted;
                        if moved {
                            view.update(cx, |this, cx| {
                                if this.hide_chip() {
                                    cx.notify();
                                }
                            });
                        } else if run_changed {
                            view.update(cx, |_, cx| cx.notify());
                        }
                        // The next redraw the cursor needs (none when still).
                        let frames = motion.borrow().frames;
                        match frames {
                            Frames::EveryFrame => window.request_animation_frame(),
                            Frames::Breath => view.update(cx, |this, cx| this.breathe(window, cx)),
                            Frames::None => {}
                        }

                        let style = if hovered.is_some() && window.modifiers().platform {
                            CursorStyle::PointingHand
                        } else {
                            CursorStyle::IBeam
                        };
                        window.set_cursor_style(style, &hitbox);

                        // Move/up anywhere in the window, so a drag that leaves the pane keeps
                        // going. Paint-phase registrations last for one frame.
                        follow_mouse(&view, &hitbox, window);
                    },
                )
                .size_full(),
            )
            .children(chip)
            .children(welcome)
            .children(overlays)
            .children(ctx_row)
    }
}

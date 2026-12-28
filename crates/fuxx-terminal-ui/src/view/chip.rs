//! The chip over a hovered command block (M11l): when it opens and closes, what it says, its buttons. Must not: hold a
//! rule of its own on how it looks (`blocks` does).

use super::TerminalView;
use crate::blocks as block_view;
use crate::blocks::{CHIP_GAP, CHIP_HIDE_MS, CHIP_PAD, CHIP_RADIUS, Refusal};
use crate::settings::TerminalSettings;
use alacritty_terminal::vte::ansi::Rgb;
use fuxx_term::blocks::BlockDrag;
use fuxx_ui::components::tip::Tip;
use fuxx_ui::theme::ActiveTheme;
use fuxx_ui::theme::{UiColors, hsla};
use gpui::{
    AnyView, Bounds, ClipboardItem, Context, MouseButton, MouseDownEvent, Pixels, SharedString,
    Window, canvas, div, prelude::*, px,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// The chip as `render` lays it out: what it says and where it goes, relative to the pane.
pub(super) struct Chip {
    /// The block it is for.
    pub(super) id: String,
    /// Whether Rerun would type its command now, or why not.
    pub(super) rerun: Result<(), Refusal>,
    pub(super) outcome: Option<(String, Rgb)>,
    pub(super) cmd: Option<String>,
    /// What dragging its command carries (M11aa Task 11): none without a command.
    pub(super) drag: Option<BlockDrag>,
    /// Whether the block has output (Copy output is disabled without).
    pub(super) has_output: bool,
    pub(super) buttons: [&'static str; 3],
    pub(super) left: Pixels,
    pub(super) top: Pixels,
    /// One terminal row.
    pub(super) height: Pixels,
    pub(super) max_width: Pixels,
}

impl TerminalView {
    /// Close the chip now (typing, a press or a scroll in the grid). True if it was open.
    pub(super) fn hide_chip(&mut self) -> bool {
        self.chip_hide = None;
        self.hovered_block.take().is_some()
    }

    /// Follow the pointer over the gutter: over a block's bar, open its chip; over the chip,
    /// keep it; anywhere else, close it `CHIP_HIDE_MS` later. `can_hover`: the pointer is over
    /// this pane with no button down.
    pub(super) fn follow_gutter(
        &mut self,
        pos: gpui::Point<Pixels>,
        can_hover: bool,
        cx: &mut Context<Self>,
    ) {
        let over = match can_hover && cx.global::<TerminalSettings>().command_blocks {
            true => self.gutter.borrow().hit(pos).map(|b| b.id.clone()),
            false => None,
        };
        let on_chip = self.hovered_block.is_some()
            && self.chip_bounds.get().is_some_and(|b| b.contains(&pos));
        if let Some(id) = over {
            self.chip_hide = None;
            if self.hovered_block.as_ref() != Some(&id) {
                self.hovered_block = Some(id);
                cx.notify();
            }
        } else if on_chip {
            self.chip_hide = None;
        } else if self.hovered_block.is_some() && self.chip_hide.is_none() {
            self.chip_hide = Some(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(CHIP_HIDE_MS))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if this.hide_chip() {
                        cx.notify();
                    }
                });
            }));
        }
    }

    /// The hovered block's chip, from the last paint's gutter: none when the block isn't drawn
    /// (scrolled off, the alternate screen, `command-blocks` off).
    pub(super) fn chip(&self, ui: &UiColors) -> Option<Chip> {
        let id = self.hovered_block.as_deref()?;
        let gutter = self.gutter.borrow();
        let (block, cmd_top, run) = gutter.drawn(id)?;
        let (pane, grid, (cell_width, height)) = (gutter.pane, gutter.grid, gutter.cell);
        let left = grid.left() + px(CHIP_GAP);
        let top = block_view::chip_top(
            f32::from(cmd_top),
            f32::from(grid.top()),
            f32::from(grid.bottom()),
            f32::from(height),
        );
        // Up to a cell before a right prompt on the command row (the grid's edge without one),
        // never narrower than its least (over the prompt then), never past the grid.
        let limit = block_view::chip_limit(
            f32::from(grid.left()),
            f32::from(grid.right()),
            f32::from(cell_width),
            run,
        );
        let room = limit - f32::from(left);
        let rerun = block_view::rerun(self.core.rerun_facts(id), block.cmd.as_deref()).map(|_| ());
        Some(Chip {
            id: id.to_string(),
            rerun,
            outcome: block_view::chip_outcome(block.outcome)
                .map(|o| (o, block_view::outcome_ink(block.outcome, ui))),
            cmd: block.cmd.as_deref().map(block_view::chip_command),
            drag: block.cmd.clone().map(|command| BlockDrag {
                id: id.to_string(),
                command: Some(command),
                outcome: block.outcome,
                core: self.core.clone(),
            }),
            has_output: block.output.is_some(),
            buttons: block_view::chip_buttons(f32::from(grid.size.width), room),
            left: left - pane.left(),
            top: px(top) - pane.top(),
            height,
            max_width: px(block_view::chip_max_width(
                room,
                f32::from(grid.right() - left),
            )),
        })
    }

    /// A chip button for block `id`: Copy command, Copy output or Rerun (the chip stays, the
    /// picked block is kept).
    fn chip_button(&mut self, button: usize, id: &str, cx: &mut Context<Self>) {
        if !self.blocks_active(cx) {
            return;
        }
        match button {
            0 => {
                if let Some(cmd) = self.core.block_cmd(id) {
                    cx.write_to_clipboard(ClipboardItem::new_string(cmd));
                }
            }
            1 => self.copy_block(id.to_string(), false, cx),
            _ => self.rerun_block(id, cx),
        }
    }
}

/// Where the chip records its layout: its own bounds (for the hover) and, for the UI
/// screenshots, its buttons'.
pub(super) struct ChipSlots {
    pub(super) chip: Rc<Cell<Option<Bounds<Pixels>>>>,
    #[cfg(feature = "ui-shots")]
    pub(super) buttons: Rc<Cell<[Option<Bounds<Pixels>>; 3]>>,
    /// The command's words (the drag handle).
    #[cfg(feature = "ui-shots")]
    pub(super) command: Rc<Cell<Option<Bounds<Pixels>>>>,
}

/// What the chip that follows a dragged block says: its outcome and its command's first line,
/// as the block's own chip does.
pub(super) fn drag_words(drag: &BlockDrag) -> String {
    block_view::chip_label(drag.outcome, drag.command.as_deref())
}

/// The block that follows the pointer while its command is dragged: a small panel with its
/// outcome and command.
pub(super) struct BlockDragChip {
    pub(super) words: SharedString,
}

impl Render for BlockDragChip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = cx.theme().ui();
        div()
            .px(px(CHIP_PAD))
            .py(px(3.0))
            .rounded(px(CHIP_RADIUS))
            .opacity(0.95)
            .shadow_md()
            .bg(hsla(ui.panel))
            .border_1()
            .border_color(hsla(ui.panel_border))
            .text_color(hsla(ui.text))
            .text_size(px(fuxx_ui::theme::tokens::text::META))
            .whitespace_nowrap()
            .child(self.words.clone())
    }
}

/// The chip (M11l): an absolutely placed panel over the grid, 4 pt right of the gutter, exactly
/// on the command row (one row tall, no shadow, so the rows above and below show whole): the
/// outcome and the command on the left, three buttons on the right (Copy command, Copy
/// output, Rerun; a press runs one for the chip's block). A disabled
/// button is dimmed and does nothing; a disabled Rerun's tooltip says why. It blocks presses
/// from the grid under it (so they never select or reach the program) but not the wheel.
#[expect(
    clippy::too_many_lines,
    reason = "one element, its words then its buttons"
)]
pub(super) fn chip_element(
    chip: Chip,
    ui: &UiColors,
    slots: ChipSlots,
    cx: &mut Context<TerminalView>,
) -> gpui::Div {
    let (has_cmd, has_output) = (chip.cmd.is_some(), chip.has_output);
    let bounds = slots.chip;
    // The words fit the row (smaller under a small terminal font), on the row's inside.
    let words = block_view::chip_text(f32::from(chip.height));
    let mut label = div()
        .flex()
        .flex_row()
        .flex_shrink(1.0)
        .min_w(px(0.0))
        .overflow_hidden()
        .gap(px(4.0));
    let had_outcome = chip.outcome.is_some();
    if let Some((outcome, ink)) = chip.outcome {
        label = label.child(div().flex_none().text_color(hsla(ink)).child(outcome));
    }
    if let Some(cmd) = chip.cmd {
        // The dot goes with the command, so a narrow chip cuts both together.
        let cmd = match had_outcome {
            true => format!("· {cmd}"),
            false => cmd,
        };
        let text = div()
            .id("chip-command")
            .flex_shrink(1.0)
            .min_w(px(0.0))
            .truncate()
            .text_color(hsla(ui.text))
            .child(cmd);
        #[cfg(feature = "ui-shots")]
        let text = {
            let slot = slots.command.clone();
            text.child(
                canvas(move |b, _, _| slot.set(Some(b)), |_, _, _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
        };
        // The command is the block's handle (M11aa Task 11): dragged onto an agent tab (its
        // body, or its tab in a bar), the block is attached to your next message there. A chip
        // of the block follows the pointer.
        let text = match chip.drag {
            Some(drag) => {
                let words: SharedString = drag_words(&drag).into();
                text.on_drag(drag, move |_, _, window, cx| {
                    fuxx_ui::components::drag_cursor::hold_closed_hand(window, cx);
                    let words = words.clone();
                    cx.new(|_| BlockDragChip { words })
                })
                .into_any_element()
            }
            None => text.into_any_element(),
        };
        label = label.child(text);
    }
    let (id, rerun) = (chip.id, chip.rerun);
    let buttons = chip.buttons.into_iter().enumerate().map(|(i, name)| {
        // Copy command needs a recorded command, Copy output some output; Rerun every guard
        // of `block_view::rerun`.
        let enabled = block_view::chip_enabled(has_cmd, has_output, rerun)[i];
        let button = div()
            .id(("chip-button", i))
            .flex()
            .items_center()
            .h(px(words.button))
            .px(px(5.0))
            .rounded(px(4.0))
            .text_color(hsla(if enabled {
                ui.text_dim
            } else {
                block_view::disabled_ink(ui)
            }))
            .child(name);
        #[cfg(feature = "ui-shots")]
        let button = {
            let slots = slots.buttons.clone();
            button.child(
                canvas(
                    move |b, _, _| {
                        let mut all = slots.get();
                        all[i] = Some(b);
                        slots.set(all);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
        };
        match (enabled, rerun) {
            (true, _) => {
                let id = id.clone();
                button
                    .hover(|style| style.bg(hsla(ui.panel_hover)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.chip_button(i, &id, cx);
                        }),
                    )
            }
            (false, Err(why)) if i == 2 => {
                let tip = block_view::refusal_tip(why);
                button.tooltip(move |_, cx| -> AnyView { cx.new(|_| Tip(tip.into())).into() })
            }
            (false, _) => button,
        }
    });
    let panel = div()
        .max_w(chip.max_width)
        .h(chip.height)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .px(px(CHIP_PAD))
        .rounded(px(CHIP_RADIUS))
        .bg(hsla(ui.panel))
        .border_1()
        .border_color(hsla(ui.panel_border))
        // Nothing drawn past the row, whatever the font.
        .overflow_hidden()
        .text_size(px(words.size))
        .line_height(px(words.line))
        .whitespace_nowrap()
        .child(label)
        .child(
            div()
                .flex()
                .flex_row()
                .flex_none()
                .gap(px(2.0))
                .children(buttons),
        );
    // The panel in a bare box of its size, so the box's bounds are the panel's.
    div()
        .absolute()
        .left(chip.left)
        .top(chip.top)
        .block_mouse_except_scroll()
        .child(
            canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {})
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
        )
        .child(panel)
}

//! The command blocks' actions (M11l): picking one, copying and rerunning it. Must not: paint.

use super::TerminalView;
use crate::terminal_view::actions::{
    CopyCommand, CopyCommandAndOutput, CopyCommandOutput, NextCommand, PrevCommand, RerunCommand,
};
use alacritty_terminal::grid::Scroll;
use alacritty_terminal::term::TermMode;
use fuxx_term::blocks;
use fuxx_term::blocks::{Block, Outcome};
use fuxx_terminal_ui::blocks as block_view;
use fuxx_terminal_ui::blocks::Jump;
use fuxx_terminal_ui::settings::TerminalSettings;
use gpui::{App, ClipboardItem, Context, Window, prelude::*};

impl TerminalView {
    /// Pick block `id` (or none): its bar runs its whole height in the accent.
    pub fn set_chosen_block(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        if self.chosen_block != id {
            self.chosen_block = id;
            cx.notify();
        }
    }

    /// The command-block actions do something: `command-blocks` is on and the alternate screen
    /// isn't up (M11l §4).
    pub(super) fn blocks_active(&self, cx: &App) -> bool {
        cx.global::<TerminalSettings>().command_blocks
            && !self.core.mode().contains(TermMode::ALT_SCREEN)
    }

    fn action_block(&mut self, cx: &mut Context<Self>) -> Option<Block> {
        let blocks = self.core.blocks();
        let (chosen, gone) = chosen_index(&blocks, self.chosen_block.as_deref());
        if gone {
            self.set_chosen_block(None, cx);
            return None;
        }
        let newest_done = blocks.iter().rposition(|b| b.outcome != Outcome::Running);
        let i = block_view::target(blocks.len(), chosen, newest_done)?;
        blocks.into_iter().nth(i)
    }

    /// ⇧⌘↑ / ⇧⌘↓: pick the previous / next block, scrolling its first prompt row to the top
    /// unless it is all in view; past the newest, back to the bottom with nothing picked.
    fn jump_to(&mut self, up: bool, cx: &mut Context<Self>) {
        if !self.blocks_active(cx) {
            return;
        }
        if self.cards_on.get() {
            self.jump_card(up, cx);
            return;
        }
        let (blocks, (top, bottom)) = self.core.blocks_and_view();
        let rows: Vec<_> = blocks
            .iter()
            .map(|b| {
                let last = b.output.map_or(b.cmd_row, |(_, last)| last.max(b.cmd_row));
                (b.prompt_top, b.prompt_top >= top && last <= bottom)
            })
            .collect();
        // A chosen block that is gone is dropped, and counts as none.
        let (chosen, gone) = chosen_index(&blocks, self.chosen_block.as_deref());
        if gone {
            self.set_chosen_block(None, cx);
        }
        match block_view::jump(&rows, chosen, up) {
            Jump::To(i) => {
                let (prompt_top, in_view) = rows[i];
                if !in_view {
                    self.core.scroll_to_line(prompt_top);
                }
                self.chosen_block = Some(blocks[i].id.clone());
            }
            Jump::Bottom => {
                self.chosen_block = None;
                self.core.scroll(Scroll::Bottom);
            }
            Jump::Stay => return,
        }
        cx.notify();
    }

    pub(super) fn prev_command(
        &mut self,
        _: &PrevCommand,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.jump_to(true, cx);
    }

    pub(super) fn next_command(
        &mut self,
        _: &NextCommand,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.jump_to(false, cx);
    }

    pub(super) fn copy_command_output(
        &mut self,
        _: &CopyCommandOutput,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.blocks_active(cx)
            && let Some(block) = self.action_block(cx)
        {
            self.copy_block(block.id, false, cx);
        }
    }

    pub(super) fn copy_command(
        &mut self,
        _: &CopyCommand,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.blocks_active(cx)
            && let Some(block) = self.action_block(cx)
            && let Some(cmd) = block.cmd
        {
            cx.write_to_clipboard(ClipboardItem::new_string(cmd));
        }
    }

    pub(super) fn copy_command_and_output(
        &mut self,
        _: &CopyCommandAndOutput,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.blocks_active(cx)
            && let Some(block) = self.action_block(cx)
            && block.cmd.is_some()
        {
            self.copy_block(block.id, true, cx);
        }
    }

    pub(super) fn rerun_command(
        &mut self,
        _: &RerunCommand,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.blocks_active(cx)
            && let Some(block) = self.action_block(cx)
        {
            self.rerun_block(&block.id, cx);
        }
    }

    /// Copy block `id`'s output (`with_command`: `$ <command>`, a newline, then it) to the
    /// clipboard. The text is read off the UI thread (the Term lock held only for the read),
    /// then written; nothing when the block is gone (or, with the command, has none), or when
    /// there is no text (no output): the clipboard keeps what it had.
    pub(super) fn copy_block(&self, id: String, with_command: bool, cx: &mut Context<Self>) {
        let core = self.core.clone();
        let text = cx.background_spawn(async move {
            let output = core.block_output(&id)?;
            match with_command {
                true => Some(blocks::with_command(&core.block_cmd(&id)?, &output)),
                false => Some(output),
            }
        });
        cx.spawn(async move |_, cx| {
            if let Some(text) = block_view::clipboard_text(text.await) {
                cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(text)));
            }
        })
        .detach();
    }

    /// Rerun block `id`: type its command at the prompt, never pressing Return, when every
    /// guard allows it (`block_view::rerun_bytes`); otherwise nothing. Pasted like a script's
    /// paste (bracketed when the shell asked), so the chip and the picked block stay.
    /// Type `cd -- '<folder>'` and Return, if the shell is at an empty prompt (`cd_bytes`);
    /// false when it isn't (nothing is typed).
    pub fn cd_to(&mut self, folder: &std::path::Path, cx: &mut Context<Self>) -> bool {
        let Some(folder) = folder.to_str() else {
            return false;
        };
        match block_view::cd_bytes(folder, self.core.prompt_facts()) {
            Ok(bytes) => {
                self.send_paste(&bytes, cx);
                true
            }
            Err(_) => false,
        }
    }

    pub(super) fn rerun_block(&mut self, id: &str, cx: &mut Context<Self>) {
        let (facts, cmd) = self.core.rerun_facts_and_cmd(id);
        // Bracketed exactly as the facts that allowed it said: a `?2004l` arriving since can't
        // turn a newline into a Return.
        if let Ok(bytes) = block_view::rerun_bytes(facts, cmd.as_deref()) {
            self.send_paste(&bytes, cx);
        }
    }
}

/// Where the block `chosen` is in `blocks`, and whether it was chosen but is gone.
fn chosen_index(blocks: &[Block], chosen: Option<&str>) -> (Option<usize>, bool) {
    match chosen {
        None => (None, false),
        Some(id) => match blocks.iter().position(|b| b.id == id) {
            Some(i) => (Some(i), false),
            None => (None, true),
        },
    }
}

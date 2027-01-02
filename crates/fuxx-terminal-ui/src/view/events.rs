//! What the terminal says (output, titles, marks, its end) and what the view tells its owner of it. Must not: paint.

use super::{TerminalEvent, TerminalView};
use alacritty_terminal::event::Event;
use fuxx_term::command_name::{Change, CommandMark};
use fuxx_term::status::{Status, TAIL_LINES};
use fuxx_term::terminal::TermEvent;
use gpui::Context;
use std::time::Instant;

impl TerminalView {
    /// A mark changed what runs: tell the status tracker and the owner, and redraw (the chrome
    /// shows the name). The order the owner hears them in matters: a start's status change (a
    /// Done seen, as on a keystroke) comes before the command; an end's `Command` comes before
    /// its Done, so the owner settles the status knowing which command ended, and the tracker's
    /// own Done then changes nothing.
    pub(super) fn command_marked(&mut self, mark: CommandMark, cx: &mut Context<Self>) {
        // A background-service session shows it was started with the marks (ruling 3): a real
        // mark, or at its snapshot a tag already in its grid (final review #2).
        let core = self.core.clone();
        self.integration = integration_after(&mark, self.integration, || {
            core.read_term(|term, _| !fuxx_term::blocks::segments(term).is_empty())
        });
        self.marks_seen += 1;
        let now = Instant::now();
        let tracks = self.tracks_status();
        match self.run.on_mark(mark, now) {
            Some(change @ Change::Started(_)) => {
                if tracks && let Some(status) = self.tracker.on_command_start(now) {
                    self.status_changed(status, cx);
                }
                cx.emit(TerminalEvent::Command(change));
            }
            Some(Change::Ended(finished)) => {
                let settled = tracks
                    .then(|| self.tracker.on_command_end(now, finished.ran))
                    .flatten();
                cx.emit(TerminalEvent::Command(Change::Ended(finished)));
                if let Some(status) = settled {
                    self.status_changed(status, cx);
                }
            }
            Some(change @ Change::Cleared) => cx.emit(TerminalEvent::Command(change)),
            None => {}
        }
        cx.notify();
    }

    pub(super) fn on_term_event(&mut self, event: TermEvent, cx: &mut Context<Self>) {
        match event {
            TermEvent::Output { notifications } => {
                // First, before anything renders: tell the parser thread this `Output` has been
                // heard. A batch it finishes before this is in the frame `cx.notify` asks for
                // below (the render takes the Term lock after it); one it finishes after sends
                // a new `Output` (M11n's gate), so the screen is never left an older frame.
                self.core.output_seen();
                // A `cd` (the folder report changed): the sidebar looks it up now.
                let moved = self.core.cwd_changes();
                if moved != self.cwd_seen {
                    self.cwd_seen = moved;
                    cx.emit(TerminalEvent::FolderMoved);
                }
                // The program wrote: the breath holds.
                self.motion.borrow_mut().changed = Instant::now();
                self.hear_of_resize();
                if self.tracks_status()
                    && let Some(status) = self.tracker.on_output(Instant::now(), notifications)
                {
                    self.status_changed(status, cx);
                }
                // Link spans are absolute grid lines that shift as output scrolls; the next
                // mouse move recomputes the hover. (The chip closes in paint, only if the
                // output moved its block.)
                self.hovered = None;
                cx.notify();
            }
            TermEvent::Term(Event::Wakeup) => cx.notify(),
            // A real BEL (not an OSC terminator). Must come before the `TermEvent::Term(_)` catch-all.
            // (A Daemon replica never reports one: the daemon's tracker has it.)
            TermEvent::Term(Event::Bell) => self.tracker.on_bell(Instant::now()),
            // Replies to terminal queries (cursor position, device attributes, ...) MUST go back
            // to the child, or programs that ask (shells, vim, Claude Code) hang waiting. (A
            // Daemon replica never reports one: the daemon answers.)
            TermEvent::Term(
                event @ (Event::PtyWrite(_)
                | Event::ColorRequest(..)
                | Event::TextAreaSizeRequest(_)),
            ) => {
                if let Some(reply) = self.core.query_reply(&event) {
                    self.core.write(reply.as_bytes());
                }
            }
            TermEvent::Term(Event::Title(title)) => {
                cx.emit(TerminalEvent::TitleChanged(Some(title.into())))
            }
            TermEvent::Term(Event::ResetTitle) => cx.emit(TerminalEvent::TitleChanged(None)),
            TermEvent::Exited { code } => cx.emit(TerminalEvent::Exited { code }),
            TermEvent::Status(status) => self.status_changed(status, cx),
            TermEvent::DaemonLost => cx.emit(TerminalEvent::DaemonLost),
            TermEvent::Command(mark) => self.command_marked(mark, cx),
            TermEvent::Term(_) => {}
        }
    }

    pub(super) fn on_tick(&mut self, cx: &mut Context<Self>) {
        if self.core.flush_stale_sync() {
            cx.notify();
        }
        if !self.tracks_status() {
            return;
        }
        self.hear_of_resize();
        let core = &self.core;
        if let Some(status) = self
            .tracker
            .tick(Instant::now(), || core.tail_text(TAIL_LINES))
        {
            self.status_changed(status, cx);
        }
    }

    /// Pass a resize the canvas made on to the tracker (a no-op when there was none).
    pub(super) fn hear_of_resize(&mut self) {
        if let Some(at) = self.resized_at.take() {
            self.tracker.on_resize(at);
        }
    }

    pub(super) fn status_changed(&self, status: Status, cx: &mut Context<Self>) {
        eprintln!("[fuxx] status -> {status:?}"); // debug log, used by the M2 manual check
        cx.emit(TerminalEvent::StatusChanged(status));
        cx.notify();
    }

    /// The status of this terminal's session, for the cursor's colour; redraws on a change.
    /// Its folder's branch (M11ab: a chip above the live box); the workspace pushes it.
    pub fn set_place(
        &mut self,
        folder: Option<std::path::PathBuf>,
        branch: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.branch != branch || self.folder != folder {
            self.branch = branch;
            self.folder = folder;
            cx.notify();
        }
    }

    /// The folder it shows above the live box (`set_place`).
    #[cfg(feature = "ui-shots")]
    pub fn folder(&self) -> Option<&std::path::Path> {
        self.folder.as_deref()
    }

    pub fn set_status(&mut self, status: Status, cx: &mut Context<Self>) {
        if self.status != status {
            self.status = status;
            cx.notify();
        }
    }
}

/// Whether a terminal is card-capable after `mark` (M11ab ruling 3, final review #2): a known
/// answer stands (a shell this window spawned); otherwise a real mark says yes, and a snapshot
/// (`Unknown`) says yes only when the grid already holds a tag (`tagged`).
fn integration_after(
    mark: &CommandMark,
    now: Option<bool>,
    tagged: impl FnOnce() -> bool,
) -> Option<bool> {
    match (now, mark) {
        (Some(known), _) => Some(known),
        (None, CommandMark::Unknown) => tagged().then_some(true),
        (None, _) => Some(true),
    }
}

#[cfg(test)]
#[path = "events_tests.rs"]
mod tests;

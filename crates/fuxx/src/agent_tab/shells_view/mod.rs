//! The shells tab and its popover (chore 16, note 93): `▣ 1/3` beside the plan tab, and over
//! the chat each background shell with its time, command, last output line and ■. The state
//! is `agent_shells`; the last lines are read off the UI thread while the popover is open. A click on a row opens its
//! output in place (M11bl: `detail`); under the shells, what else the last turn left running (`row`).

use fuxx_ui::theme::ActiveTheme;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, AppContext, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use super::popover;
use super::{AgentTab, AgentTabEvent, BLACK, Colors, MARK};
use crate::agent_box::BoxMenu;
use crate::agent_box::menus::MenuPlace;
use fuxx_agent::agent_shells::{
    DETAIL_BYTES, FileEnd, Shell, TAIL_BYTES, Tone, banner_words, last_line, read_end,
};
use fuxx_agent::providers::{Action, ShellEnd};
use fuxx_term::status::Status;
use fuxx_ui::marks::mark_view::MarkView;

mod detail;
mod row;

/// The popover's width (a row carries a command and an output line).
pub(crate) const SHELLS_WIDTH: f32 = 400.0;

/// How often the open popover reads its shells' last lines.
const POLL_EVERY: Duration = Duration::from_secs(1);

/// The most of the window's height the popover takes, and what its header and footer take of that.
const MOST_OF_WINDOW: f32 = 0.6;
const HEAD_AND_FOOT: f32 = 64.0;

/// The popover's own state: which row is open, and what its shell wrote.
#[derive(Default)]
pub(crate) struct ShellsOpen {
    /// The shell whose output shows, one at a time; forgotten when the popover opens again.
    open: Option<String>,
    /// The end of its file, as last read (none: not yet, or it has none).
    end: Option<FileEnd>,
    /// The window's height, as last drawn (the popover hangs where the window isn't at hand).
    pub(crate) window_h: f32,
}

impl ShellsOpen {
    /// A click on shell `id`'s row: it opens (another one closes), or closes.
    fn click(&mut self, id: &str) {
        self.open = (self.open.as_deref() != Some(id)).then(|| id.to_string());
        self.end = None;
    }

    /// How high the rows get before they scroll.
    fn list_max(&self) -> f32 {
        (self.window_h * MOST_OF_WINDOW - HEAD_AND_FOOT).max(3.0 * popover::ROW_H)
    }
}

impl AgentTab {
    /// The shells tab's pill (`▣ 1/3`): peach while one runs, its green icon alone once all are
    /// done (chore 34), red after a failure you haven't looked at; none before a shell started
    /// (a process the last turn left running counts too: M11bl).
    pub(crate) fn shells_tab(&self, c: &Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (words, tone) = self.shells_pill()?;
        let ink = match tone {
            Tone::Running => c.todo_active,
            Tone::Done => c.tool_ok,
            Tone::Failed => c.failed_panel,
        };
        // All done: the count moves into the tip (chore 34).
        let tip = match tone {
            Tone::Done => {
                let all = self.conversation.shells().counts().1;
                crate::corner_tabs::done_tip(all, "shell", "shells")
            }
            _ => "Background shells".to_string(),
        };
        Some(
            self.corner_pill(
                "agent-shells-tab",
                "shells-tab",
                fuxx_ui::icons::Icon::Terminal,
                words,
                ink,
                BoxMenu::Shells,
                tip,
                |this, _, cx| this.toggle_shells(cx),
                c,
                cx,
            )
            .into_any_element(),
        )
    }

    /// Whether a background shell still runs (its time turns each second).
    pub(crate) fn shells_running(&self) -> bool {
        self.conversation
            .shells()
            .rows(Instant::now(), None)
            .iter()
            .any(|s| s.running())
    }

    /// The shell `event` ends, when it is one still running (an end told twice is no news): its own end, or the end
    /// of the call the turn-end rule made a shell of (M11bj: that shell's id is the call's).
    pub(crate) fn shell_ending(&self, event: &fuxx_agent::providers::Event) -> Option<String> {
        use fuxx_agent::providers::Event;
        let id = match event {
            Event::ShellEnded { id, .. } => id,
            Event::ToolFinished { id, .. } => self
                .conversation
                .shells()
                .get(id)
                .filter(|s| s.call == *id)
                .map(|s| &s.id)?,
            _ => return None,
        };
        self.conversation
            .shells()
            .get(id)
            .is_some_and(Shell::running)
            .then(|| id.clone())
    }

    /// Shell `id` just ended: the Workspace hears it (for the banner).
    pub(crate) fn tell_shell_end(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(shell) = self.conversation.shells().get(id) else {
            return;
        };
        let failed = matches!(shell.ended, Some((ShellEnd::Failed, _)));
        cx.emit(AgentTabEvent::ShellEnded {
            words: banner_words(shell),
            failed,
        });
    }

    /// The tab's click: the popover opens (a failure is seen; its last lines are read from now
    /// on), or closes.
    pub(crate) fn toggle_shells(&mut self, cx: &mut Context<Self>) {
        if matches!(self.menu, Some(BoxMenu::Shells)) {
            self.close_menu(cx);
        } else if self.shells_pill().is_some() {
            self.conversation.shells_mut().seen();
            self.shells_open.open = None;
            self.open_menu(BoxMenu::Shells, cx);
            self.poll_shell_lines(cx);
            self.read_leftovers(cx);
        }
    }

    /// While the popover is open, each `POLL_EVERY`: the shown rows' output files' ends read on the background
    /// executor, their last lines kept (a file that can't be read keeps the line it had), and more of the open row's
    /// (M11bl).
    fn poll_shell_lines(&mut self, cx: &mut Context<Self>) {
        self.shell_poll = Some(cx.spawn(async move |this, cx| {
            loop {
                let wanted = this
                    .update(cx, |this, _| {
                        let shells = this.conversation.shells();
                        let open = this
                            .shells_open
                            .open
                            .as_deref()
                            .and_then(|id| shells.get(id));
                        let open = open.and_then(|s| Some((s.id.clone(), s.output.clone()?)));
                        matches!(this.menu, Some(BoxMenu::Shells))
                            .then(|| (shells.row_files(Instant::now()), open))
                    })
                    .ok()
                    .flatten();
                let Some((files, open)) = wanted else {
                    break;
                };
                let last = |path: &std::path::Path| match read_end(path, TAIL_BYTES) {
                    FileEnd::Text(tail) => last_line(&tail),
                    FileEnd::Gone | FileEnd::Empty => None,
                };
                let (lines, end) = cx
                    .background_spawn(async move {
                        let lines: Vec<(String, String)> = files
                            .into_iter()
                            .filter_map(|(id, path)| Some((id, last(&path)?)))
                            .collect();
                        let end = open.map(|(id, path)| (id, read_end(&path, DETAIL_BYTES)));
                        (lines, end)
                    })
                    .await;
                let kept = this.update(cx, |this, cx| this.keep_read(lines, end, cx));
                if kept.is_err() {
                    break;
                }
                cx.background_executor().timer(POLL_EVERY).await;
            }
        }));
    }

    /// What one poll read: each row's last line, and the open row's end (`end`: whose).
    fn keep_read(
        &mut self,
        lines: Vec<(String, String)>,
        end: Option<(String, FileEnd)>,
        cx: &mut Context<Self>,
    ) {
        let shells = self.conversation.shells_mut();
        // A leftover's time turns too (a shell's does by the tab's own ticker).
        let mut changed = !self.leftovers.rows().is_empty();
        for (id, line) in lines {
            if shells.get(&id).and_then(|s| s.last_line.as_deref()) != Some(&line) {
                shells.set_last_line(&id, Some(line));
                changed = true;
            }
        }
        if let Some((id, end)) = end
            && self.shells_open.open == Some(id)
            && self.shells_open.end.as_ref() != Some(&end)
        {
            self.shells_open.end = Some(end);
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    /// A row's click: its output opens under it, or closes; read now, then each `POLL_EVERY`.
    fn click_shell(&mut self, id: &str, cx: &mut Context<Self>) {
        self.shells_open.click(id);
        self.poll_shell_lines(cx);
        cx.notify();
    }

    /// ■ on shell `id`: the agent stops it (its end comes as any other).
    pub(crate) fn stop_shell(&mut self, id: &str, cx: &mut Context<Self>) {
        self.write(&Action::StopShell { id: id.to_string() });
        cx.notify();
    }

    /// Open full log: its output file in a file tab (which follows the file as it grows).
    fn open_shell_output(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(path) = self
            .conversation
            .shells()
            .get(id)
            .and_then(|s| s.output.clone())
        else {
            return;
        };
        self.close_menu(cx);
        cx.emit(AgentTabEvent::OpenFile(path));
    }

    /// A Working arc for each running shell's popover row; none for the others.
    pub(crate) fn sync_shell_marks(&mut self, cx: &mut Context<Self>) {
        let running: Vec<String> = self
            .conversation
            .shells()
            .rows(Instant::now(), None)
            .iter()
            .filter(|s| s.running())
            .map(|s| s.id.clone())
            .collect();
        self.shell_marks.retain(|id, _| running.contains(id));
        for id in running {
            let clock = self.clock.clone();
            self.shell_marks.entry(id).or_insert_with(|| {
                cx.new(|cx| MarkView::new(&clock, Status::Working, px(MARK), BLACK, cx))
            });
        }
    }

    /// The popover (pointing at the tab, as the plan's), in the popovers' one look (chore 36):
    /// "Shells" and "1 of 3 done · 2 running", a row per shell, "Also running" and what else the last turn left
    /// (M11bl), and "Click a row to see its output".
    pub(crate) fn shells_popover(&self, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let ui = cx.theme().ui();
        let now = Instant::now();
        let shells = self.conversation.shells();
        let mut rows: Vec<AnyElement> = shells
            .rows(now, self.shells_open.open.as_deref())
            .into_iter()
            .enumerate()
            .map(|(i, shell)| self.shell_row(i, shell, now, c, cx))
            .collect();
        let clickable = !rows.is_empty();
        rows.extend(self.also_running(now, cx));
        if rows.is_empty() {
            rows.push(popover::quiet("All finished", &ui).into_any_element());
        }
        let count = (!shells.is_empty()).then(|| popover::count(shells.header()));
        let list = div()
            .id("shell-rows")
            .max_h(px(self.shells_open.list_max()))
            .overflow_y_scroll()
            .children(rows);
        let mut content = vec![
            popover::header("Shells", count, &ui).into_any_element(),
            list.into_any_element(),
        ];
        if clickable {
            content.push(popover::quiet("Click a row to see its output", &ui).into_any_element());
        }
        // Hung inside the corner tab's edge (`corner_tabs`): out by that edge to the box's.
        self.popover_frame(
            "shells-popover",
            content,
            SHELLS_WIDTH,
            MenuPlace::Right(fuxx_ui::components::folder_tab::EDGE),
            cx,
        )
    }
}

#[cfg(test)]
#[path = "detail_tests.rs"]
mod tests;

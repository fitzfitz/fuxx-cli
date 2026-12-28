//! The popover's rows (chore 16; M11bl): a shell's, and under "Also running" what else the agent's last turn left
//! running and the agent's own helpers. Must not: read a file or a process.

use std::time::Instant;

use fuxx_ui::theme::ActiveTheme;
use gpui::{
    AnyElement, AppContext, Context, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, StatefulInteractiveElement, Styled, div, px,
};

use super::super::popover::{self, Mark};
use super::super::{AgentTab, Colors};
use fuxx_agent::agent_shells::Shell;
use fuxx_agent::providers::ShellEnd;
use fuxx_ui::theme::hsla;
use fuxx_ui::typeface::Typeface;

/// A command's and an output line's size.
pub(super) const SMALL: f32 = 11.0;

/// How many lines of its command an open row shows.
const COMMAND_LINES: usize = 4;

/// The mark of a row that is no shell.
const DOT: &str = "\u{b7}";

impl AgentTab {
    /// One shell's row: its mark, description and time, ■ while it runs; under them its
    /// command and its last output line, or, open, its whole command and its output (`shell_detail`). Finished, it dims.
    pub(super) fn shell_row(
        &self,
        i: usize,
        shell: &Shell,
        now: Instant,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = cx.theme().ui();
        let mono = Typeface::get(cx).font.family.clone();
        let running = shell.running();
        let (title_ink, dim) = if running {
            (ui.text, ui.text_dim)
        } else {
            (ui.text_dim, ui.text_dim)
        };
        let mark = match (shell.ended, self.shell_marks.get(&shell.id)) {
            (None, Some(arc)) => arc.clone().into_any_element(),
            (None, None) => popover::mark(Mark::Building, c, &ui),
            (Some((ShellEnd::Done, _)), _) => popover::mark(Mark::Done, c, &ui),
            (Some((ShellEnd::Failed, _)), _) => popover::mark(Mark::Failed, c, &ui),
            (Some((ShellEnd::Stopped, _)), _) => popover::mark(Mark::Stopped, c, &ui),
        };
        let small = |text: String| {
            popover::mono(text, dim, mono.clone())
                .pl(px(popover::PAD_X + popover::INDENT))
                .pr(px(popover::PAD_X))
                .text_size(px(SMALL))
        };
        let id = shell.id.clone();
        // ■ only where the agent can stop it (M11bj: a shell only the turn-end rule knows has none).
        let stop = (running && shell.stop).then(|| {
            let id = id.clone();
            let el = div()
                .id(("shell-stop", i))
                .flex_none()
                .size(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .cursor_pointer()
                .hover(move |s| s.bg(hsla(ui.row_hover)))
                .child(div().size(px(8.)).rounded(px(1.5)).bg(hsla(ui.text_dim)))
                .tooltip(|_, cx| {
                    cx.new(|_| fuxx_ui::components::tip::Tip("Stop this shell".into()))
                        .into()
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.stop_shell(&id, cx);
                    }),
                );
            if i == 0 {
                self.marked("shell-stop", el).into_any_element()
            } else {
                el.into_any_element()
            }
        });
        let open = self.shells_open.open.as_ref() == Some(&shell.id);
        // Two lines under the first (its command, its last output line): the row's own height.
        let row = div()
            .id(("shell-row", i))
            .flex()
            .flex_col()
            .gap(px(2.))
            .py(px(5.))
            .rounded(px(6.))
            .cursor_pointer()
            .hover(move |s| s.bg(hsla(ui.row_hover)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.click_shell(&id, cx);
                }),
            )
            .child(
                popover::line()
                    .child(popover::mark_cell(mark))
                    .child(
                        popover::title(shell.description.clone(), title_ink)
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .child(popover::tail(
                        fuxx_agent::agent_lanes::clock(shell.elapsed(now)),
                        dim,
                    ))
                    .children(stop),
            )
            .child(match open {
                // Whole, up to four lines (with its "…": a bare clamp runs the rest off the edge).
                true => div()
                    .pl(px(popover::PAD_X + popover::INDENT))
                    .pr(px(popover::PAD_X))
                    .font_family(mono.clone())
                    .text_size(px(SMALL))
                    .text_color(hsla(dim))
                    .line_clamp(COMMAND_LINES)
                    .text_ellipsis()
                    .child(shell.command.clone()),
                false => small(shell.command.clone()),
            })
            .children(shell.last_line.clone().filter(|_| !open).map(small));
        let row = match i {
            0 => self.marked("shell-row", row).into_any_element(),
            _ => row.into_any_element(),
        };
        if !open {
            return row;
        }
        div()
            .child(row)
            .child(self.shell_detail(shell, c, cx))
            .into_any_element()
    }

    /// "Also running" (nothing when there is none): the processes the last turn left, each with its time, then the
    /// agent's own helpers, dimmed. No ■: fuxx doesn't end what it can't vouch for.
    pub(super) fn also_running(&self, now: Instant, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let ui = cx.theme().ui();
        let mono = Typeface::get(cx).font.family.clone();
        let (left, helpers) = (self.shown_leftovers(), self.leftovers.helpers());
        if left.is_empty() && helpers.is_empty() {
            return Vec::new();
        }
        let dot = || popover::mark_cell(div().text_color(hsla(ui.text_dim)).child(DOT));
        let mut rows = vec![popover::header("Also running", None, &ui).into_any_element()];
        rows.extend(left.iter().map(|l| {
            let ran = now.saturating_duration_since(l.started);
            popover::row()
                .child(dot())
                .child(popover::mono(l.command.clone(), ui.text, mono.clone()))
                .child(popover::tail(
                    fuxx_agent::agent_lanes::clock(ran),
                    ui.text_dim,
                ))
                .into_any_element()
        }));
        rows.extend(helpers.iter().map(|name| {
            let whose = format!("{}'s own, doesn't keep this tab awake", self.who());
            div()
                .py(px(5.))
                .child(
                    popover::line()
                        .child(dot())
                        .child(popover::title(*name, ui.text_dim)),
                )
                .child(
                    popover::title(whose, ui.text_dim)
                        .pl(px(popover::PAD_X + popover::INDENT))
                        .text_size(px(SMALL)),
                )
                .into_any_element()
        }));
        rows
    }
}

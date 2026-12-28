//! An open row's output in the shells popover (M11bl): its last lines in a box, or why there are none, and Open full
//! log under it. Must not: read the file (`AgentTab::poll_shell_lines` does), or keep more than the last read.

use fuxx_ui::theme::ActiveTheme;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div,
    prelude::FluentBuilder, px,
};

use super::super::popover;
use super::super::{AgentTab, Colors};
use super::row::SMALL;
use fuxx_agent::agent_shells::{Detail, FileEnd, Shell, detail, detail_words};
use fuxx_ui::theme::hsla;
use fuxx_ui::typeface::Typeface;

/// The words that open the output in a file tab.
const FULL_LOG: &str = "Open full log";

impl AgentTab {
    /// Shell `shell`'s output under its open row.
    pub(super) fn shell_detail(
        &self,
        shell: &Shell,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = cx.theme().ui();
        let mono = Typeface::get(cx).font.family.clone();
        let end = self.shells_open.end.as_ref();
        let shown = detail(shell, end);
        let words = detail_words(&shown, self.who());
        let lines = match shown {
            Detail::Lines(lines) => lines,
            _ => Vec::new(),
        };
        let quiet = words.is_none() && lines.is_empty();
        let output = div()
            .mt(px(2.))
            .p(px(6.))
            .rounded(px(5.))
            .bg(hsla(c.code_fill))
            .text_size(px(SMALL))
            .children(words.map(|w| div().text_color(hsla(ui.text_dim)).child(w)))
            .children(lines.into_iter().map(|line| {
                // A blank line keeps its height.
                let line = if line.is_empty() { " ".into() } else { line };
                div()
                    .font_family(mono.clone())
                    .text_color(hsla(c.code_text))
                    .truncate()
                    .child(line)
            }));
        let id = shell.id.clone();
        let log = matches!(end, Some(FileEnd::Text(_))).then(|| {
            let link = div()
                .id("shell-full-log")
                .flex_none()
                .py(px(4.))
                .text_size(px(SMALL))
                .text_color(hsla(c.accent))
                .cursor_pointer()
                .hover(|s| s.underline())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.open_shell_output(&id, cx);
                    }),
                )
                .child(FULL_LOG);
            div().flex().child(self.marked("shell-full-log", link))
        });
        let body = div()
            .pl(px(popover::PAD_X + popover::INDENT))
            .pr(px(popover::PAD_X))
            .pb(px(4.))
            .when(!quiet, |d| d.child(output))
            .children(log);
        self.marked("shell-detail", body).into_any_element()
    }
}

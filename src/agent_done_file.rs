//! A Done card's changed-file row (split from `agent_done_card` for size, the fold motion chore).

use super::*;
use crate::changed_files::FileRow;

impl AgentTab {
    /// A changed file's row: its path from the project and its +/−; a click opens its diff tab
    /// (⌥: the file). Probed as `done-file:<path>`.
    pub(super) fn card_file(&self, i: usize, file: FileRow, look: &Look) -> AnyElement {
        let c = &look.c;
        let label = self
            .project_roots()
            .iter()
            .find_map(|r| file.path.strip_prefix(r).ok())
            .unwrap_or(&file.path)
            .to_string_lossy()
            .into_owned();
        let (view, path) = (look.view.clone(), file.path.clone());
        let counts = div()
            .flex_none()
            .flex()
            .gap(px(6.))
            .text_size(px(text::META))
            .when_some(file.plus.filter(|p| *p > 0), |d, p| {
                d.child(div().text_color(hsla(c.tool_ok)).child(format!("+{p}")))
            })
            .when_some(file.minus.filter(|m| *m > 0), |d, m| {
                d.child(
                    div()
                        .text_color(hsla(c.failed))
                        .child(format!("\u{2212}{m}")),
                )
            });
        let name = div()
            .min_w(px(0.))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis_start()
            .font_family(look.mono.clone())
            .text_size(px(text::META))
            .text_color(hsla(c.panel_text))
            .child(label.clone());
        let row = div()
            .id(("agent-done-file", i))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .px(px(FILE_X))
            .h(px(CARD_ROW))
            .rounded(px(4.))
            .cursor_pointer()
            .hover(|d| d.bg(hsla(c.panel_hover)))
            .child(name)
            .child(counts)
            .on_click(move |event, _, cx| {
                let path = path.clone();
                let alt = event.modifiers().alt;
                view.update(cx, |_, cx| {
                    cx.emit(if alt {
                        AgentTabEvent::OpenFile(path)
                    } else {
                        AgentTabEvent::OpenDiff(path)
                    })
                })
                .ok();
            });
        self.marked_row(format!("done-file:{label}"), row)
            .into_any_element()
    }
}

//! A row of the box's `@tab:` list (M11bf): the tab's handle, its agent, its title, its folder and what it is doing.
//! Must not: decide which tabs are listed (`agent_tab::tab_pills` does).

use fuxx_ui::theme::hsla;
use gpui::{AnyElement, Context, IntoElement, SharedString, div, prelude::*, px};

use super::SLASH_NAME_W;
use crate::agent_tab::{AgentTab, Colors};
use crate::tab_calls::open_tabs::OpenTabs;
use fuxx_ui::components::pick_rows::name_cell;

/// The widest an agent's name and a folder show.
const AGENT_W: f32 = 64.0;
const FOLDER_W: f32 = 150.0;

impl AgentTab {
    /// The open tab at `ix`, the list's pick number `pick`; its handle's letters at `positions` matched.
    pub(super) fn tab_row(
        &self,
        ix: usize,
        positions: &[usize],
        pick: usize,
        selected: usize,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let line = OpenTabs::of(cx).get(ix)?.clone();
        let selected = pick == selected;
        let quiet = |text: SharedString| div().text_color(hsla(c.panel_dim)).child(text);
        let title = line.title.unwrap_or_default();
        let handle = div()
            .flex()
            .flex_none()
            .w(px(SLASH_NAME_W))
            .child(name_cell(&line.handle, positions, selected));
        Some(
            div()
                .id(("agent-at", pick))
                .px(px(8.))
                .py(px(3.))
                .gap(px(10.))
                .flex()
                .rounded(px(4.))
                .when(selected, |d| d.bg(hsla(c.panel_hover)))
                .text_color(hsla(c.panel_text))
                .cursor_pointer()
                .on_click(cx.listener(move |t, _, _, cx| t.pick_at(Some(pick), cx)))
                .child(handle)
                .child(quiet(line.agent).flex_none().w(px(AGENT_W)).truncate())
                .child(quiet(title.into()).flex_1().min_w_0().truncate())
                .child(
                    quiet(line.folder.into())
                        .flex_none()
                        .max_w(px(FOLDER_W))
                        .truncate(),
                )
                .child(quiet(line.status.as_str().into()).flex_none())
                .into_any_element(),
        )
    }
}

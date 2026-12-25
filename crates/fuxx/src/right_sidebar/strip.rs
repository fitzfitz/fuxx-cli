//! The right sidebar's top strip: its panels' tabs, one icon each, the shown one lit.

#[cfg(feature = "ui-shots")]
use gpui::canvas;
use gpui::{AnyElement, ClickEvent, Context, SharedString, div, prelude::*, px};

use super::Panel;
use crate::workspace::Workspace;
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;

/// The panel tabs in the card's strip (the designer's redesign; your words: "yes build it"):
/// no track, icon tabs as the pane tabs, `SWITCH_SEGMENT` square with `SWITCH_SEGMENT_RADIUS`
/// corners, `SWITCH_GAP` apart, left-aligned `SWITCH_SIDE` from the strip's side; each an
/// outline icon (`SWITCH_ICON`) with its panel's name in its tooltip (your call of 2026-11-20).
pub(crate) const SWITCH_SIDE: f32 = 8.0;
pub(crate) const SWITCH_GAP: f32 = 2.0;
pub(crate) const SWITCH_SEGMENT: f32 = crate::tab_bar::TAB;
pub(crate) const SWITCH_SEGMENT_RADIUS: f32 = 8.0;
const SWITCH_ICON: f32 = 16.0;

impl Workspace {
    /// `panel`'s tab (the designer's redesign): `SWITCH_SEGMENT` square, its outline icon in the
    /// middle; the shown panel's on `side_tab_selected` in the text colour, the others unfilled
    /// in `text_dim`, `side_tab_hover` and the text colour under the pointer. Its tooltip is the
    /// panel's name. A click shows its panel.
    pub(super) fn render_panel_tab(
        &self,
        panel: Panel,
        agents: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let repo = self.right_sidebar.changes.repo_known();
        let active = self.right_sidebar.panel.shown_as(repo, agents) == panel;
        let i = panel as usize;
        let group: SharedString = format!("right-panel-tab-{i}").into();
        let tab = div()
            .id(("right-panel-tab", i))
            .group(group.clone())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(SWITCH_SEGMENT))
            .rounded(px(SWITCH_SEGMENT_RADIUS))
            .when(active, |t| t.bg(hsla(ui.side_tab_selected)))
            .when(!active, |t| {
                t.cursor_pointer()
                    .hover(move |s| s.bg(hsla(ui.side_tab_hover)))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.show_right_panel(panel, window, cx)
            }))
            .tooltip(move |_, cx| -> gpui::AnyView {
                cx.new(|_| crate::sidebar_toggle::Tip(panel.label().into()))
                    .into()
            })
            .child({
                let (ink, hover) = if active {
                    (ui.text, ui.text)
                } else {
                    (ui.text_dim, ui.text)
                };
                fuxx_ui::icons::icon(panel.icon(), px(SWITCH_ICON), hsla(ink))
                    .group_hover(group.clone(), move |s| s.text_color(hsla(hover)))
            });
        // Where it is (the screenshots click it).
        #[cfg(feature = "ui-shots")]
        let tab = {
            let at = self.right_sidebar.tabs_at.clone();
            tab.child(
                canvas(
                    move |b, _, _| {
                        let mut all = at.get();
                        all[i] = Some(b);
                        at.set(all);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
        };
        tab.into_any_element()
    }
}

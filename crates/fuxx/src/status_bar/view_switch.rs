//! The resources popover's title (M11bd): its two views' names, the one shown in the text colour; a click shows the other.
//! Must not: draw a view.

use fuxx_ui::theme::{UiColors, hsla};
use gpui::{ClickEvent, Context, FontWeight, div, prelude::*, px};

use super::network_state::View;
use crate::workspace::Workspace;

impl Workspace {
    /// The header's two words: the view shown in the text colour; a click shows the other.
    pub(super) fn view_switch(&self, ui: UiColors, cx: &mut Context<Self>) -> gpui::Div {
        let shown = self.resources.network.view;
        let word = |view: View, text: &'static str, ix: usize| {
            let at = self.resources.network.switch_at.clone();
            let chosen = shown == view;
            div()
                .id(("resources-view", ix))
                .relative()
                .cursor_pointer()
                .font_weight(match chosen {
                    true => FontWeight::SEMIBOLD,
                    false => FontWeight::NORMAL,
                })
                .text_color(hsla(if chosen { ui.text } else { ui.text_dim }))
                .hover(move |s| s.text_color(hsla(ui.text)))
                .child(text)
                // Where it is (the screenshots click it).
                .child(
                    gpui::canvas(
                        move |b, _, _| {
                            let mut all = at.get();
                            all[ix] = Some(b);
                            at.set(all);
                        },
                        |_, _, _, _| {},
                    )
                    // Pinned to its corner: in a box that isn't flex, an absolute child with no
                    // insets is laid out after the text, a line lower.
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.resources.network.view = view;
                    cx.notify();
                }))
        };
        let resources = word(View::Resources, "Resources", 0);
        let network = word(View::Network, "Network", 1);
        div()
            .flex()
            .items_center()
            .gap(px(14.))
            .child(resources)
            .child(network)
    }
}

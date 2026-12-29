//! Whose a row of the status bar's popovers is (M11bo): a workspace's colour and name, a tab's picture and name, and going
//! there. Must not: know which popover asks.

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_agent::providers::by_name;
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{UiColors, hsla};
use fuxx_workspace::model::TabId;
use gpui::{AnyElement, App, ClickEvent, Context, SharedString, Window, div, img, prelude::*, px};

use super::popover::{Block, Go, Whose, tile};
use super::resources_rows::reachable;
use crate::agent_tab::tab_item::AgentData;
use crate::workspace::Workspace;
use crate::workspace_agent::provider_look;

impl Workspace {
    /// `blocks`, one under another: with the pointer on them `whose` part stands out in the gauges.
    pub(super) fn pointable(
        &self,
        whose: Whose,
        blocks: [Option<Block>; 2],
        cx: &Context<Self>,
    ) -> Block {
        let height = blocks.iter().flatten().map(|b| b.height).sum();
        let element = div()
            .id(SharedString::from(format!("{whose:?}")))
            .flex_none()
            .flex()
            .flex_col()
            .on_hover(cx.listener(move |this, inside: &bool, _, cx| {
                if this.resources.shades.point(whose, *inside) {
                    this.redraw_resources(cx);
                }
            }));
        let element = element
            .children(blocks.into_iter().flatten().map(|b| b.element))
            .into_any_element();
        Block { height, element }
    }

    pub(super) fn owner_color(&self, whose: Whose, ui: &UiColors) -> Rgb {
        match whose {
            Whose::Fuxx => ui.spaces.fuxx,
            Whose::Space(ws) => match self.resources.shades.of(ws) {
                Some(n) => ui.spaces.three[n],
                None => ui.spaces.grey,
            },
        }
    }

    pub(super) fn owner_name(&self, whose: Whose) -> SharedString {
        match whose {
            Whose::Fuxx => "fuxx".into(),
            Whose::Space(ws) => self.workspace_label(ws),
        }
    }

    /// A tab's picture on its square.
    pub(super) fn bar_tile(&self, tab: Option<TabId>, ui: UiColors, cx: &App) -> AnyElement {
        tile(self.bar_picture(tab, 15.0, ui, cx), ui)
    }

    /// A tab's picture, `size` across: its agent's logo (or letters), a terminal's prompt; none: fuxx's own gauge.
    pub(super) fn bar_picture(
        &self,
        tab: Option<TabId>,
        size: f32,
        ui: UiColors,
        cx: &App,
    ) -> AnyElement {
        let line =
            |kind| icon(kind, px((size - 1.0).max(11.0)), hsla(ui.text_dim)).into_any_element();
        let agent = tab.and_then(|tab| self.model.data_of::<AgentData>(tab));
        match (tab, agent) {
            (None, _) => line(Icon::Gauge),
            (_, None) => line(Icon::Terminal),
            (_, Some(agent)) => {
                let logo = by_name(&agent.provider).and_then(|p| p.info().logo);
                match logo.and_then(|l| crate::logos::image(l, size, cx)) {
                    Some(image) => img(image).size(px(size)).into_any_element(),
                    None => div()
                        .text_size(px(text::META))
                        .child(provider_look(&agent.provider).1)
                        .into_any_element(),
                }
            }
        }
    }

    /// A tab's name as its tab shows it: a terminal's label, an agent tab's title.
    pub(super) fn bar_tab_name(&self, tab: TabId) -> SharedString {
        if let Some(id) = self.terminal_of(tab) {
            return self.terminal_label(id);
        }
        match self.model.tab(tab).map(|t| t.data.as_ref()) {
            Some(data) if crate::agent_tab::tab_item::is_agent(data) => self.agent_title(tab),
            _ => SharedString::default(),
        }
    }

    /// Go to tab: its workspace and tab shown, the popover closed. A tab closed since the last read
    /// goes nowhere (false).
    pub(crate) fn go_to_bar_tab(
        &mut self,
        tab: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !reachable(&self.model, tab) {
            return false;
        }
        self.select_tab(tab, window, cx);
        self.resources.set_open(false);
        self.ports.set_open(false);
        cx.notify();
        true
    }
}

/// A click that goes to `tab`.
pub(super) fn go_to(tab: TabId, cx: &Context<Workspace>) -> Go {
    Box::new(cx.listener(move |this, _: &ClickEvent, window, cx| {
        this.go_to_bar_tab(tab, window, cx);
    }))
}

//! The resources popover (M11bb): above the status bar's gauge, its left edge on the gauge's.
//! "Resources" and the columns (Memory, CPU, Energy); fuxx's own row, then each workspace and
//! its tabs (`resources_rows::pop_rows`), a tab's processes when opened; a tab's name goes to
//! it; Sleep on a finished agent tab's row while the pointer is on it. At most 60% of the
//! window's height, then it scrolls. Closes on a second click on the gauge, Esc, or a press
//! outside.

use fuxx_ui::components::popup::{self, Placement};
use fuxx_ui::theme::ActiveTheme;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, MouseDownEvent, SharedString, Window, div, point,
    prelude::*, px,
};

use super::network_popover::network_columns;
use super::network_state::View;
use super::resources_rows::{FOOT, Line, OpenKey, PopRow, energy_text, pop_rows, reachable};
use super::{TEXT, resources_state::EnergyShown};
use crate::workspace::Workspace;
use fuxx_term::resources::memory_text;
use fuxx_ui::components::figures::tabular;
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_workspace::model::TabId;

/// The popover's width, a row's and the header's height, the columns' widths, and a level's
/// indent.
pub(crate) const WIDTH: f32 = 440.0;
pub(crate) const ROW: f32 = 26.0;
pub(crate) const HEADER: f32 = 28.0;
const MEMORY_W: f32 = 64.0;
const CPU_W: f32 = 52.0;
const ENERGY_W: f32 = 52.0;
pub(super) const INDENT: f32 = 16.0;
pub(super) const CHEVRON: f32 = 12.0;

impl Workspace {
    /// The popover, drawn under the gauge's element (anchored above it). `window_h`: the window's
    /// height, for its 60% cap.
    pub(crate) fn resources_popover(
        &self,
        ui: UiColors,
        window_h: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let hover = fuxx_ui::theme::mix(ui.panel, theme.foreground, 0.04);
        let browsers = self.model.workspaces().iter().any(|w| {
            let tabs = self.model.tabs_of(w.id).into_iter();
            tabs.filter_map(|t| self.model.tab(t))
                .any(|t| crate::browser_tab_item::is_browser(t.data.as_ref()))
        });
        let energy = self.resources.energy();
        let network = self.resources.network.view == View::Network;
        let rows: Vec<AnyElement> = match self.resources.shown() {
            None => vec![note("Reading\u{2026}", ui)],
            Some(b) if network => self.network_rows(b, browsers, ui, hover, cx),
            Some(b) => pop_rows(
                b,
                &self.model,
                |w| self.workspace_label(w),
                |t| self.bar_tab_name(t),
                &self.resources,
                browsers,
            )
            .into_iter()
            .enumerate()
            .map(|(ix, row)| self.resources_row(ix, row, energy, ui, hover, cx))
            .collect(),
        };
        let header = div()
            .h(px(HEADER))
            .px(px(8.))
            .flex()
            .items_center()
            .text_size(px(TEXT))
            .text_color(hsla(ui.text_dim))
            .child(self.view_switch(ui, cx))
            .when(network, |d| d.children(network_columns()))
            .when(!network, |d| {
                d.child(cell("Memory", MEMORY_W))
                    .child(cell("CPU", CPU_W))
                    .child(cell("Energy", ENERGY_W))
            });
        let list = div()
            .id("resources-rows")
            .flex()
            .flex_col()
            .max_h(px((window_h * 0.6 - HEADER).max(ROW)))
            .overflow_y_scroll()
            .children(rows);
        let panel = fuxx_ui::components::overlay_panel::shell(&ui, WIDTH)
            .id("resources-popover")
            .occlude()
            .p(px(4.))
            .gap(px(0.))
            .child(header)
            .child(list)
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                // A press on the gauge is its own (it closes it), not "outside".
                if !popup::outside(event.position, &[this.resources.gauge_at.get()]) {
                    return;
                }
                this.resources.set_open(false);
                cx.notify();
            }));
        above_bar(panel, gpui::Anchor::BottomLeft)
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

    /// One row of the popover.
    fn resources_row(
        &self,
        ix: usize,
        row: PopRow,
        energy: &EnergyShown,
        ui: UiColors,
        hover: alacritty_terminal::vte::ansi::Rgb,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let group: SharedString = format!("resources-row-{ix}").into();
        let base = row_base(("resources-row", ix), hover).group(group.clone());
        let numbers = |d: gpui::Stateful<gpui::Div>, line: &Line, dim: bool| {
            let color = if dim { ui.text_dim } else { ui.text };
            d.child(
                div()
                    .flex()
                    .text_color(hsla(color))
                    .child(cell(memory_text(line.cost.footprint), MEMORY_W))
                    .child(cell(format!("{:.1}%", line.cost.cpu), CPU_W))
                    .child(cell(energy_text(energy, &line.pids), ENERGY_W)),
            )
        };
        let chevron = |open: bool| chevron(open, ui);
        let toggle = |key: OpenKey| toggle_row(key, cx);
        match row {
            PopRow::Fuxx { line, open } => {
                let d = base
                    .cursor_pointer()
                    .gap(px(6.))
                    .child(chevron(open))
                    .child(row_name("fuxx".into(), ui.text).font_weight(FontWeight::MEDIUM))
                    .on_click(toggle(OpenKey::Fuxx));
                numbers(d, &line, false).into_any_element()
            }
            PopRow::Workspace {
                id,
                name: label,
                line,
                open,
            } => {
                let d = base
                    .cursor_pointer()
                    .gap(px(6.))
                    .child(chevron(open))
                    .child(row_name(label, ui.text).font_weight(FontWeight::MEDIUM))
                    .on_click(toggle(OpenKey::Workspace(id)));
                numbers(d, &line, false).into_any_element()
            }
            PopRow::Tab {
                id,
                name: label,
                agent,
                line,
                open,
                sleep,
            } => {
                let go = tab_link(("resources-tab", ix), id, agent, label, ui, cx);
                let sleep_button = sleep.then(|| {
                    div()
                        .id(("resources-sleep", ix))
                        .px(px(6.))
                        .rounded(px(4.))
                        .text_color(hsla(ui.text_dim))
                        .invisible()
                        .group_hover(group.clone(), |s| s.visible())
                        .hover(move |s| s.text_color(hsla(ui.text)))
                        .cursor_pointer()
                        .child("Sleep")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.sleep_resources_tab(id, cx);
                        }))
                });
                let d = base
                    .pl(px(8. + INDENT))
                    .gap(px(6.))
                    .child(tab_opener(("resources-open", ix), id, open, ui, cx))
                    .child(go)
                    .children(sleep_button);
                numbers(d, &line, false).into_any_element()
            }
            PopRow::Process(r) => {
                let line = Line {
                    cost: fuxx_term::resources::Cost {
                        footprint: r.footprint,
                        cpu: r.cpu,
                    },
                    pids: vec![r.pid],
                };
                let d = base
                    .pl(px(8. + 2. * INDENT + CHEVRON + 6.))
                    .child(row_name(r.name.into(), ui.text_dim));
                numbers(d, &line, true).into_any_element()
            }
            PopRow::Foot => note(FOOT, ui),
        }
    }

    /// A tab's row (resources) or name (ports) was clicked: its workspace and tab shown, the
    /// popover closed. A tab closed since the last read goes nowhere (false).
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

    /// Sleep was clicked on agent tab `tab`'s row: it falls asleep if M11ba's rule still lets it
    /// on the processes read afresh (`AgentTab::sleep_now`).
    fn sleep_resources_tab(&mut self, tab: TabId, cx: &mut Context<Self>) {
        if let Some(slot) = self.agents.slot(tab) {
            slot.view.update(cx, |t, cx| t.sleep_now(cx));
        }
        self.resources.sleepy.remove(&tab);
        cx.notify();
    }
}

/// A row of the resources popover (either view): `ROW` tall, its numbers tabular, `hover`'s
/// fill under the pointer.
pub(super) fn row_base(
    id: impl Into<gpui::ElementId>,
    hover: alacritty_terminal::vte::ansi::Rgb,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(ROW))
        .px(px(8.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .text_size(px(TEXT))
        .font_features(tabular())
        .hover(move |s| s.bg(hsla(hover)))
}

/// A row's chevron: down when it's open.
pub(super) fn chevron(open: bool, ui: UiColors) -> gpui::Svg {
    let glyph = if open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    icon(glyph, px(CHEVRON), hsla(ui.text_dim))
}

/// A row's name, cut short with `…` when it doesn't fit.
pub(super) fn row_name(text: SharedString, color: alacritty_terminal::vte::ansi::Rgb) -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .text_color(hsla(color))
        .child(text)
}

/// A click that opens or closes row `key` (both views share what's open).
pub(super) fn toggle_row(
    key: OpenKey,
    cx: &Context<Workspace>,
) -> impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static {
    cx.listener(move |this: &mut Workspace, _: &ClickEvent, _, cx| {
        if !this.resources.toggled.remove(&key) {
            this.resources.toggled.insert(key);
        }
        cx.notify();
    })
}

/// A tab row's chevron, opening or closing it.
pub(super) fn tab_opener(
    id: impl Into<gpui::ElementId>,
    tab: TabId,
    open: bool,
    ui: UiColors,
    cx: &Context<Workspace>,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .cursor_pointer()
        .child(chevron(open, ui))
        .on_click(toggle_row(OpenKey::Tab(tab), cx))
}

/// A tab row's icon and name: a click goes to the tab (`go_to_bar_tab`).
pub(super) fn tab_link(
    id: impl Into<gpui::ElementId>,
    tab: TabId,
    agent: bool,
    label: SharedString,
    ui: UiColors,
    cx: &Context<Workspace>,
) -> gpui::Stateful<gpui::Div> {
    let glyph = match agent {
        true => Icon::Bot,
        false => Icon::Terminal,
    };
    div()
        .id(id)
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(6.))
        .cursor_pointer()
        .child(icon(glyph, px(12.), hsla(ui.text_dim)))
        .child(row_name(label, ui.text))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            this.go_to_bar_tab(tab, window, cx);
        }))
}

/// A popover over the status bar (resources, ports): drawn under its piece's element, `anchor`
/// (its bottom left or right) 6 pt above that element's same corner, kept 8 pt inside the window.
pub(super) fn above_bar(panel: impl IntoElement, anchor: gpui::Anchor) -> AnyElement {
    // A point at the element's top left or top right corner: the anchored panel's own corner
    // goes there.
    let corner = div().absolute().top_0();
    let corner = match anchor {
        gpui::Anchor::BottomRight | gpui::Anchor::TopRight => corner.right_0(),
        _ => corner.left_0(),
    };
    corner
        .child(popup::placed(
            Placement::here()
                .anchor(anchor)
                .offset(point(px(0.), px(-6.)))
                .snap(px(8.))
                .over(),
            panel,
        ))
        .into_any_element()
}

/// A right-aligned column cell `width` wide.
pub(super) fn cell(text: impl Into<SharedString>, width: f32) -> gpui::Div {
    div()
        .w(px(width))
        .flex_none()
        .flex()
        .justify_end()
        .child(text.into())
}

/// A line of dim words across a popover (reading, the foot line, no ports).
pub(super) fn note(text: &'static str, ui: UiColors) -> AnyElement {
    div()
        .px(px(8.))
        .py(px(6.))
        .text_size(px(fuxx_ui::theme::tokens::text::META))
        .text_color(hsla(ui.text_dim))
        .child(text)
        .into_any_element()
}

//! The ports popover (M11bc): above the status bar's ports chip, its right edge on the chip's.
//! "Ports", then a row per port: the port, its process, `Workspace › Tab` (a click goes to the
//! tab), Open, and Stop (`Stopping…`, then Force Stop `FORCE_AFTER` later if it still listens).
//! An agent's own helpers show no Stop and say why on hover. At most 60% of the window's
//! height, then it scrolls. Closes on a second click on the chip, Esc, or a press outside.

use fuxx_ui::theme::ActiveTheme;
use std::time::Instant;

use gpui::{
    AnyElement, AnyView, ClickEvent, Context, FontWeight, MouseDownEvent, SharedString, Window,
    div, prelude::*, px,
};

use super::TEXT;
use super::ports_rows::{PortRow, StopOffer};
use super::ports_state::{FORCE_AFTER, RowAction};
use super::ports_stop;
use super::resources_popover::{above_bar, note};
use crate::layout_model::{TabId, TabKind};
use crate::sidebar::tabular;
use crate::sidebar_toggle::Tip;
use crate::workspace::Workspace;
use fuxx_term::resources::Owner;
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;

/// The popover's width, a row's height, and the port's, the owner's and the action's columns
/// (the action's fits `Force Stop`, and holds its place on a row with none, so the columns line
/// up).
const WIDTH: f32 = 480.0;
const ROW: f32 = 26.0;
const PORT_W: f32 = 52.0;
const OWNER_W: f32 = 170.0;
const ACTION_W: f32 = 76.0;
/// The words with no port listening.
const EMPTY: &str = "No ports are listening.";

impl Workspace {
    /// The popover, drawn under the chip's element (anchored above it). `window_h`: the window's
    /// height, for its 60% cap.
    pub(crate) fn ports_popover(
        &self,
        ui: UiColors,
        window_h: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let hover = fuxx_ui::theme::mix(ui.panel, theme.foreground, 0.04);
        let now = Instant::now();
        let rows: Vec<AnyElement> = match self.ports.rows() {
            [] => vec![note(EMPTY, ui)],
            rows => (rows.iter().enumerate())
                .map(|(ix, row)| self.port_row(ix, row, now, ui, hover, cx))
                .collect(),
        };
        let header = div()
            .h(px(28.))
            .px(px(8.))
            .flex()
            .items_center()
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(hsla(ui.text))
            .child("Ports");
        let list = div()
            .id("ports-rows")
            .flex()
            .flex_col()
            .max_h(px((window_h * 0.6 - 28.0).max(ROW)))
            .overflow_y_scroll()
            .children(rows);
        let panel = fuxx_ui::components::overlay_panel::shell(&ui, WIDTH)
            .id("ports-popover")
            .occlude()
            .p(px(4.))
            .gap(px(0.))
            .child(header)
            .child(list)
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                // A press on the chip is its own (it closes it), not "outside".
                let on_chip = this.ports.chip_at.get();
                if on_chip.is_some_and(|b| b.contains(&event.position)) {
                    return;
                }
                this.ports.set_open(false);
                cx.notify();
            }));
        above_bar(panel, gpui::Anchor::BottomRight)
    }

    /// Where a port is: `Workspace › Tab`, or `fuxx` for fuxx's own.
    fn port_owner(&self, owner: Owner<TabId>) -> SharedString {
        let Owner::Tab(tab) = owner else {
            return "fuxx".into();
        };
        match self.model.locate(tab) {
            Some((ws, _)) => format!(
                "{} \u{203a} {}",
                self.workspace_label(ws),
                self.bar_tab_name(tab)
            )
            .into(),
            None => self.bar_tab_name(tab),
        }
    }

    /// One port's row.
    fn port_row(
        &self,
        ix: usize,
        row: &PortRow,
        now: Instant,
        ui: UiColors,
        hover: alacritty_terminal::vte::ansi::Rgb,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tip = |text: String| {
            move |_: &mut Window, cx: &mut gpui::App| -> AnyView {
                cx.new(|_| Tip(text.clone().into())).into()
            }
        };
        let (port, owner) = (row.port, row.owner);
        let owner_text = self.port_owner(owner);
        let words = |text: SharedString, color| {
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_color(hsla(color))
                .child(text)
        };
        let button = |id: &'static str, text: &'static str| {
            div()
                .id((id, ix))
                .flex_none()
                .px(px(6.))
                .rounded(px(4.))
                .text_color(hsla(ui.text_dim))
                .child(text)
        };
        let link = |d: gpui::Stateful<gpui::Div>| {
            d.cursor_pointer()
                .hover(move |s| s.text_color(hsla(ui.text)))
        };
        let open = link(button("ports-open", "Open")).on_click(cx.listener(
            move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.open_port_for(port, owner, window, cx);
            },
        ));
        // The row clicked (its process, not whatever holds the port by the time it lands).
        let (pid, started) = (row.pid, row.started);
        let stop = |force: bool| {
            cx.listener(move |this: &mut Workspace, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.stop_port(port, pid, started, force, cx);
            })
        };
        let action = match self.ports.action(row, now) {
            RowAction::Stop => Some(link(button("ports-stop", "Stop")).on_click(stop(false))),
            RowAction::ForceStop => {
                Some(link(button("ports-force", "Force Stop")).on_click(stop(true)))
            }
            RowAction::Stopping => Some(button("ports-stopping", "Stopping\u{2026}")),
            RowAction::None => None,
        };
        let owner_el = div()
            .id(("ports-owner", ix))
            .w(px(OWNER_W))
            .flex_none()
            .min_w_0()
            .flex()
            .child(words(owner_text.clone(), ui.text_dim))
            .tooltip(tip(owner_text.to_string()))
            .when_some(tab_of(owner), |d, tab| {
                d.cursor_pointer()
                    .hover(move |s| s.text_color(hsla(ui.text)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.go_to_bar_tab(tab, window, cx);
                    }))
            });
        let label = row.label.clone();
        // An agent's helper: its full label, and why it has no Stop.
        let label_tip = match &row.stop {
            StopOffer::Helper(agent) => {
                format!("{label}\nPart of {agent}: stopping it would break the agent.")
            }
            _ => label.clone(),
        };
        div()
            .id(("ports-row", ix))
            .h(px(ROW))
            .px(px(8.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(TEXT))
            .font_features(tabular())
            .hover(move |s| s.bg(hsla(hover)))
            .child(
                div()
                    .w(px(PORT_W))
                    .flex_none()
                    .text_color(hsla(ui.text))
                    .font_weight(FontWeight::MEDIUM)
                    .child(format!(":{port}")),
            )
            .child(
                div()
                    .id(("ports-label", ix))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .child(words(label.clone().into(), ui.text))
                    .tooltip(tip(label_tip)),
            )
            .child(owner_el)
            .child(open)
            .child(
                div()
                    .w(px(ACTION_W))
                    .flex_none()
                    .flex()
                    .justify_end()
                    .children(action),
            )
            .into_any_element()
    }

    /// Open `http://localhost:<port>` in a browser tab of its tab's workspace, next to that tab's
    /// pane (`browser_in`, as you asked for it); fuxx's own: the focused tab's place.
    pub(crate) fn open_port_for(
        &mut self,
        port: u16,
        owner: Owner<TabId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = tab_of(owner).or_else(|| self.model.focused_tab());
        let place = tab.and_then(|tab| self.model.locate(tab));
        let url = format!("http://localhost:{port}");
        let opened = place.and_then(|(ws, pane)| self.browser_in(ws, pane, &url, true, window, cx));
        match opened {
            Some(_) => self.ports.set_open(false),
            None => eprintln!("[fuxx] ports: no browser tab could be opened for {url}"),
        }
        cx.notify();
    }

    /// Stop (or, `force`, Force Stop) process `pid` (started `started`) on `port`: only while
    /// it's the row shown with that button (`Ports::press`, which shows `Stopping…` at once),
    /// off the UI thread, and only if it's still that process (`ports_stop::send`); then a redraw
    /// `FORCE_AFTER` later so Force Stop shows if it still listens. Nothing sent: the button
    /// shows again and the list is read again at once.
    fn stop_port(
        &mut self,
        port: u16,
        pid: u32,
        started: u64,
        force: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.ports.press(port, pid, started, force, Instant::now()) {
            return;
        }
        let Some(row) = self.ports.rows().iter().find(|r| r.port == port).cloned() else {
            return;
        };
        // A terminal tab's shell: its foreground group gets Ctrl-C.
        let shell = match row.owner {
            Owner::Tab(tab)
                if matches!(
                    self.model.tab(tab).map(|t| &t.kind),
                    Some(TabKind::Terminal(_))
                ) =>
            {
                let roots = self.resource_roots(cx);
                roots
                    .tabs
                    .iter()
                    .find(|(_, t)| *t == tab)
                    .map(|(pid, _)| *pid)
            }
            _ => None,
        };
        self.redraw_resources(cx);
        cx.spawn(async move |this, cx| {
            let sent = cx
                .background_executor()
                .spawn(async move { ports_stop::send(pid, started, port, shell, force) })
                .await;
            this.update(cx, |this, cx| {
                if !sent {
                    this.ports.not_sent(port, force);
                    this.resources.read_now();
                    this.refresh_resources(cx);
                }
                this.redraw_resources(cx);
            })
            .ok();
            if sent && !force {
                cx.background_executor().timer(FORCE_AFTER).await;
                this.update(cx, |this, cx| this.redraw_resources(cx)).ok();
            }
        })
        .detach();
    }
}

/// The tab a port is under (none: fuxx's own).
fn tab_of(owner: Owner<TabId>) -> Option<TabId> {
    match owner {
        Owner::Tab(tab) => Some(tab),
        Owner::Fuxx => None,
    }
}

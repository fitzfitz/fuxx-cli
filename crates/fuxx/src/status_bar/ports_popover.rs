//! The ports popover (M11bc, redrawn in M11bo): over the status bar's ports, its left edge on theirs. The workspaces, each
//! with its ports as small sockets: the program, the tab that started it (a click goes there), Open, and Stop (`Stopping…`,
//! then Force Stop `FORCE_AFTER` later if it still listens). An agent's own helpers say whose they are, and why on hover.
//! Closes on a second click on the item, Esc, or a press outside. Must not: read ports, or decide what may be stopped
//! (`ports_rows`).

use std::time::Instant;

use fuxx_term::resources::Owner;
use fuxx_ui::components::popup;
use fuxx_ui::icons::{Icon, picture};
use fuxx_ui::theme::{UiColors, hsla};
use fuxx_workspace::model::TabId;
use gpui::{
    AnyElement, ClickEvent, Context, MouseDownEvent, SharedString, Window, div, prelude::*, px,
};

use super::popover::{
    Fold, Frame, Title, Whose, above_bar, empty, fold, frame, note, one_line, title,
};
use super::ports_rows::{PortGroup, port_groups};
use super::ports_state::FORCE_AFTER;
use super::ports_stop;
use crate::workspace::Workspace;

/// The most a folded title says of its ports before it is cut short.
const NUMBERS: f32 = 250.0;
impl Workspace {
    /// The popover, drawn under the item's element (anchored above it). `window_h`: the window's
    /// height, for its 60% cap.
    pub(crate) fn ports_popover(
        &self,
        ui: UiColors,
        window_h: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = Instant::now();
        let list = match self.ports.rows() {
            None => vec![note("Reading\u{2026}", ui)],
            Some([]) => vec![no_ports(ui)],
            Some(rows) => (port_groups(rows, &self.model).iter())
                .map(|group| self.port_group(group, now, ui, cx))
                .collect(),
        };
        let f = Frame {
            id: "ports-popover",
            title: "Ports".into_any_element(),
            beside: (self.ports.count())
                .filter(|n| *n > 0)
                .map(|n| format!("{n} listening")),
            gauges: None,
            list,
            foot: None,
        };
        let panel = frame(f, ui, window_h).on_mouse_down_out(cx.listener(
            |this, event: &MouseDownEvent, _, cx| {
                // A press on the item is its own (it closes it), not "outside".
                if !popup::outside(event.position, &[this.ports.chip_at.get()]) {
                    return;
                }
                this.ports.set_open(false);
                cx.notify();
            },
        ));
        above_bar(panel, gpui::Anchor::BottomLeft)
    }

    /// A workspace's title and its ports; folded, the title says their numbers.
    fn port_group(
        &self,
        group: &PortGroup,
        now: Instant,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (whose, key) = match group.workspace {
            Some(ws) => (Whose::Space(ws), Fold::Workspace(ws)),
            None => (Whose::Fuxx, Fold::OwnPorts),
        };
        let color = self.owner_color(whose, &ui);
        let folds = &self.ports.folds;
        let open = folds.is_open(key);
        let numbers = || {
            let all: Vec<String> = group.rows.iter().map(|r| r.port.to_string()).collect();
            one_line(all.join(", ").into())
                .max_w(px(NUMBERS))
                .text_color(hsla(ui.text_dim))
                .into_any_element()
        };
        let head = Title {
            id: SharedString::from(format!("ports-title-{key:?}")).into(),
            color,
            name: self.owner_name(whose),
            open,
            turned: folds.turned(key),
            end: if open { Vec::new() } else { vec![numbers()] },
        };
        let toggle = cx.listener(move |this: &mut Workspace, _: &ClickEvent, _, cx| {
            this.ports.folds.toggle(key);
            cx.notify();
        });
        let inside = fold(key, folds, || {
            let rows = group.rows.iter();
            rows.map(|row| self.port_row(row, color, now, ui, cx))
                .collect()
        });
        div()
            .flex_none()
            .flex()
            .flex_col()
            .child(title(head, ui, toggle).element)
            .children(inside.map(|b| b.element))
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
    pub(super) fn stop_port(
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
        let Some(row) = self
            .ports
            .rows()
            .and_then(|all| all.iter().find(|r| r.port == port).cloned())
        else {
            return;
        };
        // A terminal tab's shell: its foreground group gets Ctrl-C.
        let shell = match row.owner {
            Owner::Tab(tab) if self.terminal_of(tab).is_some() => {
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

fn no_ports(ui: UiColors) -> AnyElement {
    let art = picture(
        Icon::UnpluggedCable,
        (px(176.0), px(60.0)),
        hsla(ui.text_dim),
    );
    empty(
        art.into_any_element(),
        "No ports are listening",
        Some("Start a dev server in any tab and it shows up here, ready to open."),
        ui,
    )
    .into_any_element()
}

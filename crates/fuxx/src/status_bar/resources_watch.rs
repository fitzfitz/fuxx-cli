//! The resources' reads (M11bb), run for the window: every `RESOURCES_REFRESH` while it can be
//! seen, one `resources::sample` of the app, its background service and everything under them,
//! grouped under the tabs' roots (`resource_roots`), off the UI thread, one at a time. A service terminal whose shell
//! pid isn't known is asked about once, alongside a read. With each sample, one `lsof` over its
//! processes: the ports chip's and popover's rows (M11bc, `ports_rows`); and one `nettop`: what each
//! tab sent and received (M11bd, `network_watch`).

use crate::window_settings::WindowSettings;
use fuxx_terminal_ui::layout::TerminalLayout;
use std::time::Instant;

use gpui::{App, Context, Window};

use super::network_rows::net_tree;
use super::resources_rows::busiest;
use super::resources_state::TabKey;
use crate::workspace::Workspace;
use fuxx_term::resources::{self, Roots};
use fuxx_term::{network, procs};
use fuxx_ui::platform::reduce_motion::WindowVisible;

impl Workspace {
    /// The processes the breakdown starts from: the app, its service, each terminal's shell (a
    /// service terminal's as the service said it) and each agent tab's agent.
    pub(crate) fn resource_roots(&self, cx: &App) -> Roots<TabKey> {
        let mut tabs = Vec::new();
        for s in self.sessions.items() {
            let Some(tab) = self.model.terminal_tab(s.id) else {
                continue;
            };
            let view = s.view.read(cx);
            let pid = match view.daemon_id() {
                Some(id) => self.resources.service_pid(id),
                None => view.working_folder().1,
            };
            tabs.extend(pid.map(|pid| (pid, tab)));
        }
        for (tab, slot) in self.agents.slots() {
            tabs.extend(slot.view.read(cx).agent_pid().map(|pid| (pid, tab)));
        }
        Roots {
            app: std::process::id(),
            service: self.service.link().client().map(|c| c.pid()),
            tabs,
        }
    }

    /// The status bar's gauge was clicked: the resources popover opens or closes (the ports one
    /// closes: one at a time).
    pub(crate) fn toggle_resources(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = !self.resources.open();
        self.close_popovers(window, cx);
        if open {
            self.close_overlay();
            self.resources.set_open(true);
            self.popover_opens(window, cx);
        }
    }

    /// A popover opens: the three busiest workspaces get a colour, or do at the first read.
    pub(crate) fn colour_spaces(&mut self) {
        let ranked = (self.resources.shown()).map(|b| busiest(b, &self.model));
        self.resources.shades.open(ranked.as_deref());
    }

    /// A read with a popover open: the rows stay where they stood (`Ranks`), the colours as they were given.
    fn note_rows(&mut self) {
        if !self.resources.open() && !self.ports.open() {
            return;
        }
        if let Some(b) = self.resources.shown() {
            let ranked = busiest(b, &self.model);
            self.resources.shades.read(&ranked);
        }
        if self.resources.open() {
            if let Some(tree) = self.resources_tree() {
                self.resources.ranks = tree.ranks();
            }
            let net = net_tree(&self.resources.network, &self.model);
            self.resources.network.places = net.groups.places();
        }
        self.settle_cursor();
    }

    /// The agent tabs Sleep is offered for, on the last read's processes (M11ba's own rule).
    fn note_sleepy(&mut self, cx: &App) {
        let Some(table) = self.resources.sample().map(|s| &s.procs) else {
            return;
        };
        let sleepy = (self.agents.slots())
            .filter(|(_, slot)| slot.view.read(cx).can_sleep_now(table))
            .map(|(tab, _)| tab)
            .collect();
        self.resources.sleepy = sleepy;
    }

    /// Whether the reads run: the window can be seen, the status bar is on and they aren't
    /// frozen (the screenshots). The bar off closes both popovers (`Resources::wanted`,
    /// `Ports::follow_bar`).
    fn resources_seen(&mut self, cx: &App) -> bool {
        let seen = cx.try_global::<WindowVisible>().is_none_or(|w| w.visible);
        let bar = cx
            .try_global::<WindowSettings>()
            .is_none_or(|a| a.status_bar);
        self.ports.follow_bar(bar);
        self.resources.wanted(seen, bar)
    }

    /// Start the reads unless they run or aren't wanted; they stop once they aren't. `render`
    /// calls it, so the window shown again (or the bar back on) starts them.
    pub(crate) fn tick_resources(&mut self, cx: &mut Context<Self>) {
        let wanted = self.resources_seen(cx);
        if self.resources.ticking || !wanted {
            return;
        }
        self.resources.ticking = true;
        cx.spawn(async move |this, cx| {
            loop {
                let wait = this
                    .update(cx, |this, cx| {
                        // Checked first: the bar off or the window hidden reads nothing more.
                        this.resources.ticking = this.resources_seen(cx);
                        if this.resources.ticking {
                            this.refresh_resources(cx);
                        }
                        let now = Instant::now();
                        this.resources.ticking.then(|| this.resources.sleep(now))
                    })
                    .ok()
                    .flatten();
                let Some(wait) = wait else {
                    break;
                };
                cx.background_executor().timer(wait).await;
            }
        })
        .detach();
    }

    /// A read changed what the status bar or its popover (drawn inside it) shows: its cached
    /// part alone is drawn again, not the sidebar, the tab bars or the title (`chrome_cache`);
    /// with the cache off, the window.
    pub(crate) fn redraw_resources(&mut self, cx: &mut Context<Self>) {
        match &self.chrome.status_bar {
            Some(part) => part.update(cx, |_, cx| cx.notify()),
            None => cx.notify(),
        }
    }

    /// Start the sample if it is due (with the service asked about new sessions). The answer redraws.
    pub(super) fn refresh_resources(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        if self.resources.due(now) {
            self.resources.ask();
            let roots = self.resource_roots(cx);
            let client = self.service.link().client();
            let service_ids: Vec<u64> = self
                .sessions
                .items()
                .iter()
                .filter_map(|s| s.view.read(cx).daemon_id())
                .collect();
            let asked = match client {
                Some(_) => self.resources.relist(&service_ids),
                None => Vec::new(),
            };
            let relist = client.filter(|_| !asked.is_empty());
            let (app, service) = (roots.app, roots.service);
            let known = self.resources.sample().map(|s| s.known());
            let known = known.unwrap_or_default();
            cx.spawn(async move |this, cx| {
                let (sample, listed, found, flows) = cx
                    .background_executor()
                    .spawn(async move {
                        let listed = relist.and_then(|c| c.list().ok());
                        let sample = resources::sample(app, service, &known);
                        let pids: Option<Vec<u32>> =
                            sample.as_ref().map(|s| s.usage.keys().copied().collect());
                        let found = pids.as_deref().and_then(procs::listeners);
                        let flows = sample.as_ref().and_then(|_| network::flows());
                        (sample, listed, found, flows)
                    })
                    .await;
                this.update(cx, |this, cx| {
                    match listed {
                        Some(listed) => {
                            let pids = listed.iter().filter_map(|s| Some((s.id, s.pid?)));
                            this.resources.set_service_pids(pids);
                        }
                        None => this.resources.relist_failed(&asked),
                    }
                    // The roots as they are now (a pid the service just said is used next read).
                    let roots = this.resource_roots(cx);
                    let said = |r: &super::Resources| {
                        super::resources_item::bar_text(
                            r.shown(),
                            super::resources_item::ResourcesShown::Full,
                        )
                    };
                    let before = said(&this.resources);
                    let ports_before = this.ports.count();
                    this.resources.take(sample, &roots, Instant::now());
                    this.note_sleepy(cx);
                    this.note_ports(found, cx);
                    this.note_network(flows, cx);
                    this.note_rows();
                    // Drawn again only when the bar's words change or a popover shows the rows.
                    let words =
                        said(&this.resources) != before || this.ports.count() != ports_before;
                    if this.resources.open() || this.ports.open() || words {
                        this.redraw_resources(cx);
                    }
                })
                .ok();
            })
            .detach();
        }
    }
}

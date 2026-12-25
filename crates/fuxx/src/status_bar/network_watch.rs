//! The network view's part of the read (M11bd): each read's flows noted under the owners of that
//! same sample, and the new hosts' names asked for (`resources_watch` runs `nettop` with the
//! sample).

use std::collections::HashMap;
use std::time::Instant;

use gpui::Context;

use crate::workspace::Workspace;
use fuxx_term::network::{Flow, reverse_name};
use fuxx_term::resources::{Owner, breakdown};

impl Workspace {
    /// `found` (one `nettop` with the sample just taken; none: it failed and nothing changes),
    /// each flow under its pid's owner in that sample; a closed tab's totals go. Then the new
    /// hosts' names are asked for.
    pub(super) fn note_network(&mut self, found: Option<Vec<Flow>>, cx: &mut Context<Self>) {
        let roots = self.resource_roots(cx);
        let Some(sample) = self.resources.sample() else {
            return;
        };
        let b = breakdown(sample, None, &roots);
        let owners: HashMap<u32, Owner<_>> = (b.owners.iter())
            .flat_map(|o| o.rows.iter().map(move |r| (r.pid, o.owner)))
            .collect();
        let model = &self.model;
        let live = |o: &Owner<_>| match o {
            Owner::Fuxx => true,
            Owner::Tab(tab) => model.tab(*tab).is_some(),
        };
        let owner_of = |pid: u32| owners.get(&pid).copied();
        (self.resources.network).take(found, owner_of, live, Instant::now());
        self.ask_names(cx);
    }

    /// The names of hosts not asked about yet, looked up off the UI thread; drawn when answered.
    fn ask_names(&mut self, cx: &mut Context<Self>) {
        let ask = self.resources.network.next_asks();
        if ask.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let answers = cx
                .background_executor()
                .spawn(async move { ask.into_iter().map(|ip| (ip, reverse_name(ip))).collect() })
                .await;
            this.update(cx, |this, cx| {
                this.resources.network.named(answers);
                this.redraw_resources(cx);
            })
            .ok();
        })
        .detach();
    }
}

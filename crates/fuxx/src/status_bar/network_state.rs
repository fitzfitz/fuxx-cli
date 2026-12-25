//! The network view's state (M11bd): which view the resources popover shows, the ledger of what
//! each tab and host sent and received (`fuxx_term::network::Ledger`), and the hosts' names,
//! each asked once (`NAMES_PER_READ` a read at most; a failed lookup asked again). No reads or
//! lookups here (`network_watch` runs them); `switch_at` is where the header drew its words.

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::time::Instant;

use fuxx_term::network::{Flow, Ledger};
use fuxx_term::resources::Owner;

use super::resources_state::TabKey;

/// The most addresses whose names are asked for after one read.
pub const NAMES_PER_READ: usize = 4;

/// What the resources popover shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Resources,
    Network,
}

#[derive(Debug, Default)]
pub struct NetworkState {
    pub view: View,
    /// Where the header's `Resources` and `Network` words were drawn (the screenshots click them).
    pub switch_at: std::rc::Rc<std::cell::Cell<[Option<gpui::Bounds<gpui::Pixels>>; 2]>>,
    pub ledger: Ledger<TabKey>,
    /// Each listed address's reverse name, once answered (none: it has none).
    names: HashMap<IpAddr, Option<String>>,
    asking: HashSet<IpAddr>,
}

impl NetworkState {
    /// A read's flows (none: `nettop` failed, the totals stay) at `now`, under `owner_of`'s
    /// owners; only the `live` owners are kept (a closed tab's go, even when the read failed),
    /// and only the listed hosts' names.
    pub fn take(
        &mut self,
        found: Option<Vec<Flow>>,
        owner_of: impl Fn(u32) -> Option<Owner<TabKey>>,
        live: impl Fn(&Owner<TabKey>) -> bool,
        now: Instant,
    ) {
        if let Some(flows) = found {
            self.ledger.note(&flows, owner_of, now);
        }
        self.ledger.retain(live);
        let listed: HashSet<IpAddr> = self.ledger.addresses().into_iter().collect();
        self.names.retain(|ip, _| listed.contains(ip));
    }

    /// The listed addresses whose names haven't been asked for: `NAMES_PER_READ` at most, now
    /// marked asked.
    pub fn next_asks(&mut self) -> Vec<IpAddr> {
        let ask: Vec<IpAddr> = (self.ledger.addresses().into_iter())
            .filter(|ip| !self.names.contains_key(ip) && !self.asking.contains(ip))
            .take(NAMES_PER_READ)
            .collect();
        self.asking.extend(&ask);
        ask
    }

    /// The names asked for, answered (`reverse_name`'s answers: none, the lookup failed and the
    /// address is asked again).
    pub fn named(&mut self, answers: Vec<(IpAddr, Option<Option<String>>)>) {
        for (ip, answer) in answers {
            self.asking.remove(&ip);
            if let Some(name) = answer {
                self.names.insert(ip, name);
            }
        }
    }

    /// How a host is written: its name, else its address.
    pub fn label(&self, ip: IpAddr) -> String {
        match self.names.get(&ip) {
            Some(Some(name)) => name.clone(),
            _ => ip.to_string(),
        }
    }
}

#[cfg(test)]
#[path = "network_state_tests.rs"]
mod tests;

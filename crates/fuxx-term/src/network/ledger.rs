//! The ledger (M11bd, pure): what each owner (fuxx, or a tab) and each of its hosts has sent and
//! received as fuxx saw it, read to read. `nettop` gives each open connection's counts since it
//! opened and forgets a closed one, so each read adds every connection's growth since the last
//! (all of it for a new one, or for one whose counts went down: another connection on the same
//! ports). The first read only sets where each connection stands (what it carried before fuxx
//! read it isn't counted). Every connection's counts are kept, owned or not, so one whose pid
//! has no owner for a read isn't counted again from zero when it has one. A host is listed while
//! it has a connection, and for `RECENT` after it last moved; its bytes stay in its owner's
//! totals after.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

use super::{Flow, Traffic};
use crate::resources::Owner;

/// How long a host with no connection stays listed after it last moved.
pub const RECENT: Duration = Duration::from_secs(5 * 60);

/// One listed host of an owner.
#[derive(Clone, Debug, PartialEq)]
pub struct Host {
    pub ip: IpAddr,
    pub traffic: Traffic,
    /// Its connections open at the last read.
    pub now: u32,
    /// It sent or received something in the last read.
    pub active: bool,
}

/// A host as kept: its totals, connections now, and when it last moved.
#[derive(Clone, Copy, Debug)]
struct Seen {
    traffic: Traffic,
    now: u32,
    moved: Instant,
    active: bool,
}

/// A connection: both its ends (one socket, whichever process `nettop` lists it under).
type Conn = (SocketAddr, SocketAddr);

/// The totals per owner and per host, and each open connection's last counts.
#[derive(Debug)]
pub struct Ledger<T> {
    /// Past the first read (which only sets each connection's counts).
    primed: bool,
    conns: HashMap<Conn, Traffic>,
    owners: HashMap<Owner<T>, Traffic>,
    hosts: HashMap<(Owner<T>, IpAddr), Seen>,
}

impl<T> Default for Ledger<T> {
    fn default() -> Self {
        Self {
            primed: false,
            conns: HashMap::new(),
            owners: HashMap::new(),
            hosts: HashMap::new(),
        }
    }
}

impl<T: Clone + Eq + Hash> Ledger<T> {
    /// A read's `flows` at `now`, each under its pid's owner (`owner_of`; none: not counted).
    pub fn note(
        &mut self,
        flows: &[Flow],
        owner_of: impl Fn(u32) -> Option<Owner<T>>,
        now: Instant,
    ) {
        for seen in self.hosts.values_mut() {
            seen.now = 0;
            seen.active = false;
        }
        let mut conns = HashMap::new();
        for f in flows {
            let counts = Traffic {
                sent: f.sent,
                received: f.received,
            };
            let key = (f.local, f.remote);
            // A socket two processes share is listed under each: counted once.
            if conns.insert(key, counts).is_some() {
                continue;
            }
            let Some(owner) = owner_of(f.pid) else {
                continue;
            };
            let growth = match self.conns.get(&key) {
                _ if !self.primed => Traffic::default(),
                Some(last) if counts.sent >= last.sent && counts.received >= last.received => {
                    Traffic {
                        sent: counts.sent - last.sent,
                        received: counts.received - last.received,
                    }
                }
                _ => counts,
            };
            add(self.owners.entry(owner.clone()).or_default(), growth);
            let seen = self.hosts.entry((owner, f.remote.ip())).or_insert(Seen {
                traffic: Traffic::default(),
                now: 0,
                moved: now,
                active: false,
            });
            seen.now += 1;
            add(&mut seen.traffic, growth);
            if growth != Traffic::default() {
                seen.moved = now;
                seen.active = true;
            }
        }
        self.conns = conns;
        self.primed = true;
        self.hosts
            .retain(|_, s| s.now > 0 || now.saturating_duration_since(s.moved) < RECENT);
    }

    /// Keep only the owners `keep` says (a closed tab's go, its hosts too).
    pub fn retain(&mut self, keep: impl Fn(&Owner<T>) -> bool) {
        self.owners.retain(|o, _| keep(o));
        self.hosts.retain(|(o, _), _| keep(o));
    }

    /// `owner`'s totals and its connections open now.
    pub fn owner(&self, owner: &Owner<T>) -> (Traffic, u32) {
        let now = (self.hosts.iter())
            .filter(|((o, _), _)| o == owner)
            .map(|(_, s)| s.now)
            .sum();
        (self.owners.get(owner).copied().unwrap_or_default(), now)
    }

    /// `owner`'s listed hosts: largest sent first, then by address.
    pub fn hosts(&self, owner: &Owner<T>) -> Vec<Host> {
        let mut hosts: Vec<Host> = (self.hosts.iter())
            .filter(|((o, _), _)| o == owner)
            .map(|((_, ip), s)| Host {
                ip: *ip,
                traffic: s.traffic,
                now: s.now,
                active: s.active,
            })
            .collect();
        hosts.sort_by_key(|h| (std::cmp::Reverse(h.traffic.sent), h.ip));
        hosts
    }

    /// Every listed host's address, once each, in order.
    pub fn addresses(&self) -> Vec<IpAddr> {
        let set: HashSet<IpAddr> = self.hosts.keys().map(|(_, ip)| *ip).collect();
        let mut all: Vec<IpAddr> = set.into_iter().collect();
        all.sort();
        all
    }
}

/// `to += by`, saturating.
fn add(to: &mut Traffic, by: Traffic) {
    to.sent = to.sent.saturating_add(by.sent);
    to.received = to.received.saturating_add(by.received);
}

#[cfg(test)]
#[path = "ledger_tests.rs"]
mod tests;

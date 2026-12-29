use std::net::SocketAddr;
use std::time::{Duration, Instant};

use fuxx_term::network::Flow;
use fuxx_terminal_ui::layout::TerminalData;

use super::*;
use crate::status_bar::resources_rows::tests::fixture;

const KB: u64 = 1024;
const MB: u64 = 1024 * KB;
const READ: Duration = Duration::from_secs(5);
/// Two of Anthropic's, one with a name of its own and one with none.
const ANTHROPIC: [&str; 2] = ["2607:6bc0::10", "160.79.104.10"];
const NAMED: &str = "198.51.100.3";
pub(in crate::status_bar) const PLAIN: &str = "203.0.113.7";

/// Shared with `network_bars_tests`. A made-up Mac: tab `i` of the model runs pid `100 + i`, fuxx pid 1.
pub(in crate::status_bar) struct Net {
    pub model: Model,
    pub state: NetworkState,
    pub tabs: Vec<TabId>,
    now: Instant,
}

impl Net {
    /// A workspace for each of `spaces`, with that many terminal tabs; the first read done.
    pub fn new(spaces: &[usize]) -> Self {
        let mut model = Model::new();
        let mut tabs = Vec::new();
        for (n, count) in spaces.iter().enumerate() {
            let first = TerminalData::boxed(100 * n as u64);
            let made = model.new_workspace(n, first).expect("a workspace");
            tabs.push(made.tab);
            for i in 1..*count {
                let data = TerminalData::boxed((100 * n + i) as u64);
                tabs.push(model.add_tab(made.pane, data).expect("a tab").tab);
            }
        }
        let mut net = Self {
            model,
            state: NetworkState::default(),
            tabs,
            now: Instant::now(),
        };
        net.read(&[]);
        let name = Some(Some("b.example".into()));
        net.state.named(vec![(ip(NAMED), name)]);
        net
    }

    /// A read 5 s after the last: `(whose, port, to, sent, received)`; `whose`: a tab's place, none: fuxx.
    pub fn read(&mut self, flows: &[(Option<usize>, u16, &str, u64, u64)]) {
        self.now += READ;
        let flows = flows.iter().map(|(whose, port, to, sent, received)| Flow {
            pid: whose.map_or(1, |i| 100 + i as u32),
            local: SocketAddr::new(ip("192.168.0.5"), *port),
            remote: SocketAddr::new(ip(to), 443),
            sent: *sent,
            received: *received,
        });
        let (tabs, model) = (&self.tabs, &self.model);
        let owner_of = |pid: u32| match pid {
            1 => Some(Owner::Fuxx),
            pid => Some(Owner::Tab(tabs[pid as usize - 100])),
        };
        let live = |o: &Owner<TabId>| match o {
            Owner::Fuxx => true,
            Owner::Tab(tab) => model.tab(*tab).is_some(),
        };
        self.state
            .take(Some(flows.collect()), owner_of, live, self.now);
    }

    pub fn tree(&self) -> NetTree {
        net_tree(&self.state, &self.model)
    }

    fn tab(&self, i: usize) -> NetTab {
        let tree = self.tree();
        let mut all = tree.groups.lines();
        all.find(|t| t.id == self.tabs[i]).expect("its row").clone()
    }
}

fn ip(s: &str) -> IpAddr {
    s.parse().expect("an address")
}

fn traffic(sent: u64, received: u64) -> Traffic {
    Traffic { sent, received }
}

fn names(hosts: &[HostRow]) -> Vec<&str> {
    hosts.iter().map(|h| &*h.name).collect()
}

fn ids(tabs: &[NetTab]) -> Vec<TabId> {
    tabs.iter().map(|t| t.id).collect()
}

#[test]
fn addresses_of_one_name_are_one_row() {
    let mut net = Net::new(&[1]);
    net.read(&[
        (Some(0), 1, ANTHROPIC[0], 700, 10),
        (Some(0), 2, ANTHROPIC[1], 300, 5),
        (Some(0), 3, NAMED, 900, 1),
    ]);
    let tab = net.tab(0);
    assert_eq!(names(&tab.hosts), ["Anthropic", "b.example"]);
    let first = &tab.hosts[0];
    assert_eq!((first.line.traffic, first.line.now), (traffic(1000, 15), 2));
    assert_eq!(first.addresses.len(), 2);
    assert!(
        net.state.next_asks().is_empty(),
        "no lookup for Anthropic's"
    );
}

#[test]
fn the_second_line_names_the_hosts_connected_now() {
    let mut net = Net::new(&[1]);
    let first = (Some(0), 1, PLAIN, 100, 9_000);
    net.read(&[
        first,
        (Some(0), 2, NAMED, 900, 1),
        (Some(0), 3, ANTHROPIC[0], 500, 1),
    ]);
    assert_eq!(
        second(&net.tab(0).hosts),
        "b.example, Anthropic, 203.0.113.7"
    );
    net.state.sort = Sort::Second;
    assert_eq!(names(&net.tab(0).hosts)[0], PLAIN, "by what you sort by");
    net.read(&[first]);
    assert_eq!(second(&net.tab(0).hosts), PLAIN, "not the closed ones");
    let open: Vec<_> = (net.tab(0).hosts.iter()).map(HostRow::standing).collect();
    assert_eq!(open, ["1 open", "closed", "closed"]);
    net.read(&[]);
    assert_eq!(second(&net.tab(0).hosts), "No connection now");
}

#[test]
fn largest_first_by_what_you_sort_by() {
    let mut net = Net::new(&[1, 2]);
    net.read(&[
        (Some(0), 1, PLAIN, 5 * MB, 90 * MB),
        (Some(1), 2, PLAIN, 6 * MB, 2 * MB),
        (Some(2), 3, PLAIN, 7 * MB, MB),
    ]);
    let spaces = |net: &Net| -> Vec<u64> {
        let tree = net.tree();
        (tree.groups.spaces.iter().map(|s| s.sum.traffic.sent / MB)).collect()
    };
    assert_eq!(spaces(&net), [13, 5]);
    assert_eq!(
        ids(&net.tree().groups.spaces[0].tabs),
        [net.tabs[2], net.tabs[1]]
    );
    net.state.sort = Sort::Second;
    assert_eq!(spaces(&net), [5, 13]);
}

/// Quiet: no connection now, and under 1 MB in all.
#[test]
fn a_quiet_tab_steps_back() {
    let mut net = Net::new(&[4]);
    let over = (Some(0), 1, PLAIN, 5 * MB, 0);
    let few = (Some(1), 2, PLAIN, 600 * KB, 300 * KB);
    let one = (Some(2), 3, PLAIN, 512 * KB, 512 * KB);
    net.read(&[over, few, one]);
    let quiet = |net: &Net| ids(&net.tree().groups.spaces[0].quiet);
    assert_eq!(quiet(&net), [net.tabs[3]], "connected, however little");
    net.read(&[over]);
    assert_eq!(quiet(&net), [net.tabs[1], net.tabs[3]], "1 MB isn't quiet");
}

/// A workspace: no connection now, and under 5 MB in all; two or more of them are a line.
#[test]
fn quiet_workspaces_step_back() {
    let mut net = Net::new(&[1, 2, 1, 1]);
    let busy = (Some(0), 1, PLAIN, 5 * MB, 0);
    let first = (Some(1), 2, PLAIN, 300 * KB, 0);
    let second = (Some(2), 3, PLAIN, 4 * MB, 0);
    let at_five = (Some(3), 4, PLAIN, 4 * MB, MB);
    net.read(&[busy, first, second, at_five]);
    assert_eq!(
        net.tree().groups.quiet.len(),
        0,
        "one quiet workspace keeps its title"
    );
    net.read(&[]);
    let tree = net.tree();
    let of =
        |all: &[Group<NetTab>]| -> Vec<TabId> { all.iter().flat_map(|s| ids(&s.tabs)).collect() };
    assert_eq!(of(&tree.groups.spaces), [net.tabs[0], net.tabs[3]]);
    let quiet = [net.tabs[2], net.tabs[1], net.tabs[4]];
    assert_eq!(of(&tree.groups.quiet), quiet, "with their tabs plainly");
    assert_eq!(
        tree.groups.quiet_sum().traffic,
        traffic(4 * MB + 300 * KB, 0)
    );
}

/// A little traffic on connections that open and close between reads: once shown, a tab stays for a minute after it moved
/// anything, and its workspace with it.
#[test]
fn a_little_now_and_then_doesnt_hop() {
    let mut net = Net::new(&[2, 1, 1]);
    let busy = (Some(0), 1, PLAIN, 5 * MB, 0);
    let place = |net: &mut Net| {
        let groups = net.tree().groups;
        net.state.places = groups.places();
        let shown: Vec<_> = groups.spaces.iter().flat_map(|s| ids(&s.tabs)).collect();
        [1, 2, 3].map(|i| shown.contains(&net.tabs[i]))
    };
    net.read(&[busy]);
    assert_eq!(place(&mut net), [false; 3]);
    let a_little =
        |port: u16| [1, 2, 3].map(|i: usize| (Some(i), port * 10 + i as u16, PLAIN, 9 * KB, 0));
    for port in 1..4 {
        let [a, b, c] = a_little(port);
        net.read(&[busy, a, b, c]);
        assert_eq!(place(&mut net), [true; 3], "connected");
        net.read(&[busy]);
        assert_eq!(place(&mut net), [true; 3], "just now");
    }
    for _ in 0..12 {
        net.read(&[busy]);
        place(&mut net);
    }
    assert_eq!(place(&mut net), [false; 3], "a minute later");
}

/// Whatever is closed, folded or quiet, the rows are the gauges' totals.
#[test]
fn the_rows_add_up_to_the_gauges() {
    let mut net = Net::new(&[2, 1]);
    net.read(&[
        (Some(0), 1, PLAIN, 5 * MB, 30),
        (Some(1), 2, NAMED, 700, 20),
        (Some(2), 3, NAMED, 40, 9),
        (None, 4, PLAIN, 60, 7),
    ]);
    let rows = |net: &Net| {
        let tree = net.tree();
        let groups = tree.groups.all().map(|s| s.sum.traffic);
        groups
            .chain([tree.closed, tree.fuxx.line.traffic])
            .fold(Traffic::default(), Traffic::plus)
    };
    assert_eq!(net.tree().closed, Traffic::default(), "none closed yet");
    assert_eq!(rows(&net), net.state.ledger.total());
    // Closed, but no read has seen that yet.
    net.model.close_tab(net.tabs[1]).expect("closed");
    assert_eq!(net.tree().closed, traffic(700, 20));
    assert_eq!(rows(&net), net.state.ledger.total());
    net.read(&[]);
    assert_eq!(net.tree().closed, traffic(700, 20));
    assert_eq!(rows(&net), traffic(5 * MB + 800, 66));
}

#[test]
fn nothing_yet_is_no_total_and_no_connection() {
    let mut net = Net::new(&[1]);
    assert!(net.state.nothing_yet());
    net.read(&[(Some(0), 1, PLAIN, 0, 0)]);
    assert!(!net.state.nothing_yet(), "connected");
    net.read(&[(Some(0), 1, PLAIN, 3, 0)]);
    net.read(&[]);
    assert!(!net.state.nothing_yet(), "sent something");
}

#[test]
fn an_agent_tab_and_a_terminal_have_rows_and_a_browser_hasnt() {
    let f = fixture();
    let tree = net_tree(&NetworkState::default(), &f.model);
    let mut ids: Vec<_> = tree.groups.lines().map(|t| t.id).collect();
    ids.sort_by_key(|id| id.0);
    assert_eq!(ids, [f.tabs.0, f.tabs.1, f.tabs.2]);
}

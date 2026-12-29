use fuxx_terminal_ui::layout::TerminalData;
use fuxx_workspace::tab::TabData;
use std::collections::HashMap;

use fuxx_term::resources::{Breakdown, Cost, MacUse, Owner, OwnerCost, Program, Row};

use super::*;
use fuxx_workspace::model::{Model, TabId, WorkspaceId};

const MB: u64 = 1024 * 1024;

fn agent() -> Box<dyn TabData> {
    crate::agent_tab::tab_item::AgentData {
        provider: "claude".into(),
        cwd: "/Users/me/code/app".into(),
        conversation: None,
        mode: None,
        title: None,
        model: None,
        effort: None,
        classic: None,
        account: None,
        handle: None,
        renamed: None,
        worked: None,
    }
    .boxed()
}

fn row(pid: u32, mb: u64) -> Row {
    Row {
        pid,
        name: format!("p{pid}"),
        footprint: mb * MB,
        cpu: 1.0,
        ended: 0.0,
    }
}

fn owner(owner: Owner<TabId>, rows: Vec<Row>) -> OwnerCost<TabId> {
    let cost = Cost {
        footprint: rows.iter().map(|r| r.footprint).sum(),
        cpu: rows.iter().map(|r| r.cpu).sum(),
    };
    OwnerCost { owner, cost, rows }
}

/// Workspace one: terminal tab `a` (nothing counted) and agent tab `b` (500 MB in two
/// processes); workspace two: terminal tab `c` (50 MB); a browser tab in workspace two.
pub(in crate::status_bar) struct Fixture {
    pub model: Model,
    pub ws: (WorkspaceId, WorkspaceId),
    pub tabs: (TabId, TabId, TabId),
    pub breakdown: Breakdown<TabId>,
}

/// Shared with `network_rows_tests` (M11bd): the same tree, its traffic added there.
pub(in crate::status_bar) fn fixture() -> Fixture {
    let mut model = Model::new();
    let one = model
        .new_workspace(0, TerminalData::boxed(1))
        .expect("ws one");
    let b = model.add_tab(one.pane, agent()).expect("agent tab");
    let two = model
        .new_workspace(1, TerminalData::boxed(2))
        .expect("ws two");
    model
        .add_tab(
            two.pane,
            fuxx_browser_ui::tab::BrowserData::new(None).boxed(),
        )
        .expect("browser tab");
    let owners = vec![
        owner(Owner::Tab(b.tab), vec![row(20, 400), row(21, 100)]),
        owner(Owner::Fuxx, vec![row(1, 100)]),
        owner(Owner::Tab(two.tab), vec![row(30, 50)]),
    ];
    let total = Cost {
        footprint: 650 * MB,
        cpu: 4.0,
    };
    Fixture {
        model,
        ws: (one.workspace, two.workspace),
        tabs: (one.tab, b.tab, two.tab),
        breakdown: Breakdown {
            total,
            owners,
            mac: Some(MacUse {
                cores: 10,
                cpu: 100.0,
                memory_used: 2048 * MB,
                memory_total: 24 * 1024 * MB,
            }),
        },
    }
}

/// `programs` as a tab's: name, CPU (% of one core) and MB.
fn programs(all: &[(&str, f32, u64)]) -> Vec<Program> {
    let program = |(name, cpu, mb): &(&str, f32, u64)| Program {
        name: (*name).into(),
        count: 1,
        cost: Cost {
            footprint: mb * MB,
            cpu: *cpu,
        },
        processes: Vec::new(),
        ended: false,
    };
    all.iter().map(program).collect()
}

/// A made-up Mac with 10 cores: the workspaces' terminal tabs, each with what runs in it.
#[derive(Default)]
struct Mac {
    model: Model,
    programs: HashMap<Owner<TabId>, Vec<Program>>,
    standing: HashMap<TabId, Standing>,
    sort: Sort,
    ranks: Ranks,
}

impl Mac {
    /// A workspace with a tab for each of `tabs`.
    fn space(&mut self, tabs: &[&[(&str, f32, u64)]]) -> (WorkspaceId, Vec<TabId>) {
        let n = self.model.workspaces().len();
        let first = TerminalData::boxed(100 * n as u64);
        let made = self.model.new_workspace(n, first).expect("a workspace");
        let mut ids = vec![made.tab];
        for i in 1..tabs.len() {
            let data = TerminalData::boxed((100 * n + i) as u64);
            ids.push(self.model.add_tab(made.pane, data).expect("a tab").tab);
        }
        for (id, tab) in ids.iter().zip(tabs) {
            self.runs(*id, tab);
        }
        (made.workspace, ids)
    }

    fn runs(&mut self, tab: TabId, what: &[(&str, f32, u64)]) {
        self.programs.insert(Owner::Tab(tab), programs(what));
    }

    fn breakdown(&self) -> Breakdown<TabId> {
        let sum = |all: &[Program]| Cost {
            footprint: all.iter().map(|p| p.cost.footprint).sum(),
            cpu: all.iter().map(|p| p.cost.cpu).sum(),
        };
        let owners = (self.programs.iter())
            .map(|(owner, all)| OwnerCost {
                owner: *owner,
                cost: sum(all),
                rows: Vec::new(),
            })
            .collect();
        Breakdown {
            total: sum(&self
                .programs
                .values()
                .flatten()
                .cloned()
                .collect::<Vec<_>>()),
            owners,
            mac: fixture().breakdown.mac,
        }
    }

    fn tree(&self) -> Tree {
        let b = self.breakdown();
        let read = Read {
            b: &b,
            programs: &self.programs,
            model: &self.model,
            sort: self.sort,
            standing: &|tab| self.standing.get(&tab).copied().unwrap_or_default(),
        };
        tree(&read, &self.ranks)
    }

    /// A read with the popover open: what is shown keeps its place in the next.
    fn read(&mut self) -> Tree {
        let tree = self.tree();
        self.ranks = tree.ranks();
        tree
    }
}

fn ids(tabs: &[TabLine]) -> Vec<TabId> {
    tabs.iter().map(|t| t.id).collect()
}

fn spaces(all: &[Group<TabLine>]) -> Vec<WorkspaceId> {
    all.iter().map(|s| s.id).collect()
}

const BUSY: &[(&str, f32, u64)] = &[("rustc", 300.0, 400)];
const STILL: &[(&str, f32, u64)] = &[("zsh", 0.0, 8)];

#[test]
fn largest_first_by_what_you_sort_by() {
    let mut mac = Mac::default();
    let (heavy, tabs) = mac.space(&[&[("next start", 20.0, 900)], &[("tsc", 50.0, 200)]]);
    let (busy, _) = mac.space(&[BUSY]);
    let tree = mac.tree();
    assert_eq!(spaces(&tree.groups.spaces), [busy, heavy]);
    assert_eq!(ids(&tree.groups.spaces[1].tabs), [tabs[1], tabs[0]]);
    assert_eq!(
        tree.groups.spaces[1].sum.footprint,
        1100 * MB,
        "its tabs' sum"
    );
    assert_eq!(tree.groups.spaces[1].sum.cpu, 70.0);
    mac.sort = Sort::Second;
    let tree = mac.tree();
    assert_eq!(spaces(&tree.groups.spaces), [heavy, busy]);
    assert_eq!(ids(&tree.groups.spaces[0].tabs), tabs);
}

#[test]
fn the_same_cpu_goes_by_memory() {
    let mut mac = Mac::default();
    let (small, _) = mac.space(&[&[("claude", 1.0, 200)]]);
    let (large, _) = mac.space(&[&[("claude", 0.5, 900)]]);
    assert_eq!(spaces(&mac.tree().groups.spaces), [large, small]);
    assert_eq!(busiest(&mac.breakdown(), &mac.model), [large, small]);
}

#[test]
fn rows_hold_their_place_until_one_is_clearly_bigger() {
    let mut mac = Mac::default();
    let (one, a) = mac.space(&[&[("vite", 100.0, 200)]]);
    let (two, b) = mac.space(&[&[("tsc", 98.0, 200)]]);
    assert_eq!(spaces(&mac.read().groups.spaces), [one, two]);
    mac.runs(b[0], &[("tsc", 105.0, 200)]);
    assert_eq!(
        spaces(&mac.read().groups.spaces),
        [one, two],
        "not 10% bigger"
    );
    mac.runs(b[0], &[("tsc", 130.0, 200)]);
    assert_eq!(spaces(&mac.read().groups.spaces), [two, one]);
    // Another sorting starts from the largest.
    mac.runs(a[0], &[("vite", 100.0, 205)]);
    mac.sort = Sort::Second;
    mac.ranks = Ranks::default();
    assert_eq!(spaces(&mac.read().groups.spaces), [one, two]);
}

/// Idle agents sit around 0.5% of the Mac: on 10 cores, 4% and 6% of one.
#[test]
fn idle_rows_dont_swap() {
    let mut mac = Mac::default();
    let (one, _) = mac.space(&[&[("claude", 4.0, 420)]]);
    let (two, b) = mac.space(&[&[("claude", 5.0, 400)]]);
    for cpu in [5.0, 6.0, 4.0, 6.0, 3.0, 9.0] {
        mac.runs(b[0], &[("claude", cpu, 400)]);
        assert_eq!(spaces(&mac.read().groups.spaces), [one, two], "at {cpu}");
    }
}

#[test]
fn quiet_tabs_step_back_but_not_one_that_could_sleep() {
    let mut mac = Mac::default();
    let (_, tabs) = mac.space(&[BUSY, STILL, STILL, STILL]);
    mac.standing.insert(tabs[2], Standing::Sleepy);
    mac.standing.insert(tabs[3], Standing::Asleep);
    let space = &mac.tree().groups.spaces[0];
    assert_eq!(ids(&space.tabs), [tabs[0], tabs[2]]);
    assert_eq!(ids(&space.quiet), [tabs[1], tabs[3]]);
}

#[test]
fn a_tab_around_the_limit_doesnt_hop() {
    let mut mac = Mac::default();
    let (_, tabs) = mac.space(&[BUSY, &[("zsh", 0.0, 99)]]);
    assert_eq!(mac.read().groups.spaces[0].quiet.len(), 1);
    mac.runs(tabs[1], &[("zsh", 0.0, 101)]);
    assert_eq!(mac.read().groups.spaces[0].quiet.len(), 0);
    mac.runs(tabs[1], &[("zsh", 0.0, 95)]);
    assert_eq!(
        mac.read().groups.spaces[0].quiet.len(),
        0,
        "10% under it first"
    );
    mac.runs(tabs[1], &[("zsh", 0.0, 80)]);
    assert_eq!(mac.read().groups.spaces[0].quiet.len(), 1);
}

#[test]
fn one_quiet_workspace_keeps_its_title_and_two_are_a_line() {
    let mut mac = Mac::default();
    let (busy, _) = mac.space(&[BUSY]);
    let (still, tabs) = mac.space(&[STILL, STILL]);
    let tree = mac.tree();
    assert_eq!(spaces(&tree.groups.spaces), [busy, still]);
    assert_eq!(ids(&tree.groups.spaces[1].quiet), tabs, "its tabs fold");
    let (other, _) = mac.space(&[&[("zsh", 0.0, 12)]]);
    let tree = mac.tree();
    assert_eq!(spaces(&tree.groups.spaces), [busy]);
    assert_eq!(spaces(&tree.groups.quiet), [still, other]);
    let first = &tree.groups.quiet[0];
    assert_eq!(ids(&first.tabs), tabs, "opened, they show their tabs");
    assert!(first.quiet.is_empty());
    assert_eq!(tree.groups.quiet_sum().footprint, 28 * MB);
}

#[test]
fn a_tab_says_what_it_is_busy_with() {
    let mut mac = Mac::default();
    let (_, tabs) = mac.space(&[
        &[("rustc", 289.0, 900), ("cargo test", 22.0, 500)],
        &[("next dev", 169.0, 900), ("tsc --watch", 112.0, 100)],
        &[("claude", 4.0, 700), ("MCP servers", 0.0, 300)],
    ]);
    let second = |mac: &Mac, tab: usize| {
        let tree = mac.tree();
        let all = tree.groups.spaces[0]
            .tabs
            .iter()
            .chain(&tree.groups.spaces[0].quiet);
        let line = all.into_iter().find(|t| t.id == tabs[tab]);
        line.expect("the tab's row").second.clone()
    };
    assert_eq!(second(&mac, 0), "Mostly rustc", "22 isn't a quarter of 289");
    assert_eq!(second(&mac, 1), "Mostly next dev and tsc --watch");
    assert_eq!(second(&mac, 2), "Quiet");
    mac.standing.insert(tabs[2], Standing::Finished);
    assert_eq!(second(&mac, 2), "Finished", "before Quiet");
    mac.standing.insert(tabs[0], Standing::Asleep);
    assert_eq!(second(&mac, 0), "Asleep", "before Mostly");
    mac.standing.clear();
    mac.sort = Sort::Second;
    assert_eq!(second(&mac, 0), "Mostly rustc and cargo test");
    assert_eq!(second(&mac, 1), "Mostly next dev");
    assert_eq!(second(&mac, 2), "Mostly claude and MCP servers");
    mac.runs(tabs[2], &[]);
    assert_eq!(second(&mac, 2), "Quiet", "nothing runs");
}

#[test]
fn fuxx_has_its_own_two_halves() {
    let mut mac = Mac::default();
    mac.space(&[BUSY]);
    let own = programs(&[("App", 12.0, 391), ("Background service", 1.0, 37)]);
    mac.programs.insert(Owner::Fuxx, own);
    let tree = mac.tree();
    assert_eq!(tree.fuxx.cost.footprint, 428 * MB);
    let names: Vec<_> = tree.fuxx.programs.iter().map(|p| &*p.name).collect();
    assert_eq!(names, ["App", "Background service"]);
}

#[test]
fn an_agent_tab_and_a_terminal_are_listed_and_a_browser_isnt() {
    let f = fixture();
    let read = Read {
        b: &f.breakdown,
        programs: &HashMap::new(),
        model: &f.model,
        sort: Sort::First,
        standing: &|_| Standing::Plain,
    };
    let tree = tree(&read, &Ranks::default());
    let (a, b, c) = f.tabs;
    let one = &tree.groups.spaces[0];
    assert_eq!(
        (one.id, ids(&one.tabs), ids(&one.quiet)),
        (f.ws.0, vec![b], vec![a])
    );
    assert_eq!(ids(&tree.groups.spaces[1].quiet), [c]);
}

#[test]
fn a_closed_tabs_row_goes_nowhere() {
    let f = fixture();
    assert!(reachable(&f.model, f.tabs.1));
    assert!(!reachable(&f.model, TabId(9_999)));
}

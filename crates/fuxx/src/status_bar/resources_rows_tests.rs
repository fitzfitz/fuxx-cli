use crate::terminal_layout::TerminalData;
use fuxx_workspace::tab::TabData;
use std::collections::HashSet;

use fuxx_term::resources::{Breakdown, Cost, Owner, OwnerCost, Row};
use gpui::SharedString;

use super::*;
use crate::status_bar::Resources;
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
    }
    .boxed()
}

fn row(pid: u32, mb: u64) -> Row {
    Row {
        pid,
        name: format!("p{pid}"),
        footprint: mb * MB,
        cpu: 1.0,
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
            crate::browser_tab_item::BrowserData::new(None).boxed(),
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
        breakdown: Breakdown { total, owners },
    }
}

fn rows(
    f: &Fixture,
    toggled: &HashSet<OpenKey>,
    browsers: bool,
    sleepy: &HashSet<TabId>,
) -> Vec<PopRow> {
    let ws_name = |w: WorkspaceId| SharedString::from(format!("ws{}", w.0));
    let tab_name = |t: TabId| SharedString::from(format!("tab{}", t.0));
    let mut state = Resources::default();
    state.toggled = toggled.clone();
    state.sleepy = sleepy.clone();
    pop_rows(&f.breakdown, &f.model, ws_name, tab_name, &state, browsers)
}

/// Each row's kind and id, for comparing.
fn keys(rows: &[PopRow]) -> Vec<String> {
    rows.iter()
        .map(|r| match r {
            PopRow::Fuxx { .. } => "fuxx".into(),
            PopRow::Workspace { id, .. } => format!("w{}", id.0),
            PopRow::Tab { id, .. } => format!("t{}", id.0),
            PopRow::Process(r) => format!("p{}", r.pid),
            PopRow::Foot => "foot".into(),
        })
        .collect()
}

#[test]
fn rows_in_order() {
    let f = fixture();
    let (w1, w2) = (f.ws.0.0, f.ws.1.0);
    let (a, b, c) = (f.tabs.0.0, f.tabs.1.0, f.tabs.2.0);
    let none: HashSet<OpenKey> = HashSet::new();
    let got = keys(&rows(&f, &none, false, &HashSet::new()));
    let want = [
        "fuxx".into(),
        format!("w{w1}"),
        format!("t{b}"),
        format!("t{a}"),
        format!("w{w2}"),
        format!("t{c}"),
    ];
    assert_eq!(
        got, want,
        "workspaces and tabs largest first; a 0 MB tab still listed"
    );
    // A tab opened lists its processes, largest first.
    let opened = HashSet::from([OpenKey::Tab(f.tabs.1)]);
    let got = keys(&rows(&f, &opened, false, &HashSet::new()));
    assert_eq!(&got[2..5], [format!("t{b}"), "p20".into(), "p21".into()]);
    // fuxx's own row opens too.
    let opened = HashSet::from([OpenKey::Fuxx]);
    assert_eq!(
        &keys(&rows(&f, &opened, false, &HashSet::new()))[..2],
        ["fuxx", "p1"]
    );
}

#[test]
fn a_workspace_s_cost_is_its_tabs() {
    let f = fixture();
    let none: HashSet<OpenKey> = HashSet::new();
    let all = rows(&f, &none, false, &HashSet::new());
    let PopRow::Workspace { line, .. } = &all[1] else {
        panic!("{:?}", keys(&all));
    };
    assert_eq!(line.cost.footprint, 500 * MB);
    assert_eq!(line.pids, vec![20, 21]);
}

#[test]
fn workspace_toggled_hides_its_tabs() {
    let f = fixture();
    let closed = HashSet::from([OpenKey::Workspace(f.ws.0)]);
    let got = keys(&rows(&f, &closed, false, &HashSet::new()));
    assert_eq!(got.len(), 4, "{got:?}");
    assert_eq!(got[1], format!("w{}", f.ws.0.0));
    assert_eq!(got[2], format!("w{}", f.ws.1.0));
}

#[test]
fn foot_only_with_a_browser_tab() {
    let f = fixture();
    let none: HashSet<OpenKey> = HashSet::new();
    assert!(!keys(&rows(&f, &none, false, &HashSet::new())).contains(&"foot".to_string()));
    assert_eq!(
        keys(&rows(&f, &none, true, &HashSet::new()))
            .last()
            .map(String::as_str),
        Some("foot")
    );
}

#[test]
fn sleep_only_for_sleepy_tabs() {
    let f = fixture();
    let none: HashSet<OpenKey> = HashSet::new();
    let sleepy = HashSet::from([f.tabs.1]);
    let sleeps: Vec<TabId> = rows(&f, &none, false, &sleepy)
        .iter()
        .filter_map(|r| match r {
            PopRow::Tab {
                id, sleep: true, ..
            } => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(sleeps, vec![f.tabs.1]);
}

#[test]
fn stale_tab_row_click_is_ignored() {
    let f = fixture();
    assert!(reachable(&f.model, f.tabs.1));
    assert!(
        !reachable(&f.model, TabId(9_999)),
        "a closed tab's row goes nowhere"
    );
}

#[test]
fn energy_cell_reads_pending_failed_and_summed() {
    use super::super::resources_state::EnergyShown;
    use std::collections::HashMap;
    assert_eq!(energy_text(&EnergyShown::Pending, &[1]), "\u{2026}");
    assert_eq!(energy_text(&EnergyShown::Failed, &[1]), "\u{2014}");
    let read = EnergyShown::Ready(HashMap::from([(1, 2.25), (2, 1.0)]));
    assert_eq!(energy_text(&read, &[1, 2, 3]), "3.2");
}

#[test]
fn workspaces_hold_their_order_within_ten_percent() {
    let mut f = fixture();
    let (w1, w2) = f.ws;
    // Workspace two grows to 480 MB: close to workspace one's 500.
    let c = f.tabs.2;
    for o in &mut f.breakdown.owners {
        if o.owner == Owner::Tab(c) {
            *o = owner(Owner::Tab(c), vec![row(30, 480)]);
        }
    }
    assert_eq!(workspace_order(&f.breakdown, &f.model, &[]), vec![w1, w2]);
    let held = workspace_order(&f.breakdown, &f.model, &[w2, w1]);
    assert_eq!(held, vec![w2, w1], "500 isn't 10% past 480");
    let ws_name = |w: WorkspaceId| SharedString::from(format!("ws{}", w.0));
    let tab_name = |t: TabId| SharedString::from(format!("tab{}", t.0));
    let mut state = Resources::default();
    state.ws_order = held;
    let got = pop_rows(&f.breakdown, &f.model, ws_name, tab_name, &state, false);
    let ws: Vec<String> = keys(&got)
        .into_iter()
        .filter(|k| k.starts_with('w'))
        .collect();
    assert_eq!(ws, [format!("w{}", w2.0), format!("w{}", w1.0)]);
}

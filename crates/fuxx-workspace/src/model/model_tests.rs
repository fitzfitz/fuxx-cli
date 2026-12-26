//! Tests for reading and checking the model, and every rule under random operations.

use std::collections::BTreeSet;

use super::kit_tests::*;
use super::split_tree::*;
use super::*;

#[test]
fn a_workspace_s_tabs_are_every_tab_in_reading_order() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let page = m.add_tab(a.pane, web("http://localhost:3000")).unwrap();
    let right = m.split(a.pane, Axis::Row, web("https://docs.rs")).unwrap();
    let other = m.new_workspace(1, term(2)).unwrap();
    assert_eq!(
        m.tabs_of(a.workspace),
        [a.tab, page.tab, right.tab],
        "browser tabs too"
    );
    assert_eq!(m.tabs_of(other.workspace), [other.tab]);
    assert!(m.tabs_of(WorkspaceId(999)).is_empty());
    // Only the terminals for `terminals`.
    assert_eq!(terminals(&m, a.workspace), [1]);
}

#[test]
fn check_reports_a_broken_model() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    m.split(a.pane, Axis::Row, term(2)).unwrap();
    ok(&m);
    let mut empty_pane = m.clone();
    empty_pane.workspaces[0].panes[0].tabs.clear();
    assert!(empty_pane.check().is_err());
    let mut lost_pane = m.clone();
    lost_pane.workspaces[0].layout = Node::Leaf(a.pane);
    assert!(lost_pane.check().is_err());
    let mut twice = m.clone();
    twice.workspaces[0].panes[1].tabs[0].data = term(1);
    assert!(twice.check().is_err());
    let mut bad_active = m.clone();
    bad_active.workspaces[0].panes[0].active = TabId(999);
    assert!(bad_active.check().is_err());
    let mut bad_focus = m.clone();
    bad_focus.focused = Some(WorkspaceId(999));
    assert!(bad_focus.check().is_err());
    let mut bad_pane_focus = m.clone();
    bad_pane_focus.workspaces[0].focused = PaneId(999);
    assert!(bad_pane_focus.check().is_err());
    let mut no_workspace = m.clone();
    no_workspace.workspaces.clear();
    assert!(no_workspace.check().is_err()); // focused names a workspace that's gone
    let mut old_id = m.clone();
    old_id.next_id = 0;
    assert!(old_id.check().is_err());
}

/// A tiny deterministic generator (no crates): Knuth's MMIX LCG, high bits.
struct Lcg(u64);

impl Lcg {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n.max(1) as u64) as usize
    }
    fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        (!items.is_empty()).then(|| items[self.below(items.len())])
    }
}

/// A random run: the model, the seats it should show, and what the next step may pick from.
struct Run {
    rng: Lcg,
    m: Model,
    live: BTreeSet<u64>,
    next_seat: u64,
    workspaces: Vec<WorkspaceId>,
    panes: Vec<PaneId>,
    tabs: Vec<TabId>,
}

impl Run {
    fn new(seed: u64) -> Self {
        Self {
            rng: Lcg(seed),
            m: Model::new(),
            live: BTreeSet::new(),
            next_seat: 1,
            workspaces: Vec::new(),
            panes: Vec::new(),
            tabs: Vec::new(),
        }
    }

    /// One random operation of each kind's share.
    fn step(&mut self) {
        self.workspaces = self.m.workspaces().iter().map(|w| w.id).collect();
        self.panes = self.m.panes().map(|p| p.id).collect();
        self.tabs = self.m.tabs().map(|t| t.id).collect();
        match self.rng.below(17) {
            op @ 0..=4 => self.open(op),
            op @ 5..=7 => self.close(op),
            8 => self.drop_tab(),
            9 => self.move_tab(),
            op @ 10..=12 => self.focus(op),
            14 => self.replace(),
            op => self.arrange(op),
        }
    }

    /// A fresh seat mostly, sometimes another kind's tab, sometimes a seat already shown.
    fn data(&mut self) -> Box<dyn TabData> {
        match self.rng.below(7) {
            0 => web("https://r.test"),
            6 => web("/r/a.rs"),
            1 if !self.live.is_empty() => {
                let at = self.rng.below(self.live.len());
                term(*self.live.iter().nth(at).unwrap())
            }
            _ => {
                self.next_seat += 1;
                term(self.next_seat)
            }
        }
    }

    fn open(&mut self, op: usize) {
        let pane = if op <= 1 {
            None
        } else {
            match self.rng.pick(&self.panes) {
                Some(pane) => Some(pane),
                None => return,
            }
        };
        let data = self.data();
        let opened = match (op, pane) {
            (2 | 3, Some(pane)) => {
                let axis = [Axis::Row, Axis::Column][self.rng.below(2)];
                self.m.split(pane, axis, data.clone())
            }
            (_, Some(pane)) => self.m.add_tab(pane, data.clone()),
            (_, None) => {
                let at = self.rng.below(self.workspaces.len() + 2);
                self.m.new_workspace(at, data.clone())
            }
        };
        if let (Some(_), Some(id)) = (opened, terminal_in(data.as_ref())) {
            assert!(self.live.insert(id), "a terminal shown twice");
        }
    }

    fn close(&mut self, op: usize) {
        let gone = if op == 7 {
            let Some(ws) = self.rng.pick(&self.workspaces) else {
                return;
            };
            self.m.tabs_of(ws)
        } else {
            self.rng.pick(&self.tabs).into_iter().collect()
        };
        for tab in gone {
            let closed = self.m.close_tab(tab).unwrap();
            assert_eq!(closed.tabs.len(), 1);
            assert_eq!(closed.tabs[0].id, tab);
            assert!(self.m.tab(tab).is_none());
            if let Some(id) = terminal_of(&closed.tabs[0]) {
                assert!(self.live.remove(&id));
            }
        }
    }

    /// A drag: dropped in a bar's gap or on a row, as `drop_place` says.
    fn drop_tab(&mut self) {
        let (Some(tab), Some(pane), Some(ws)) = (
            self.rng.pick(&self.tabs),
            self.rng.pick(&self.panes),
            self.rng.pick(&self.workspaces),
        ) else {
            return;
        };
        let drop = if self.rng.below(3) == 0 {
            TabDrop::Workspace(ws)
        } else {
            let gap = self.rng.below(5);
            TabDrop::Bar { pane, gap }
        };
        let Some((pane, index)) = self.m.drop_place(tab, drop) else {
            assert!(self.m.tab(tab).is_some());
            return;
        };
        let closed = self.m.move_tab(tab, pane, index).unwrap();
        assert!(closed.tabs.is_empty());
        let tabs = &self.m.pane(pane).unwrap().tabs;
        assert_eq!(tabs.get(index).map(|t| t.id), Some(tab));
        assert_eq!(self.m.focused_tab(), Some(tab));
    }

    fn move_tab(&mut self) {
        let (Some(tab), Some(pane)) = (self.rng.pick(&self.tabs), self.rng.pick(&self.panes))
        else {
            return;
        };
        let closed = self.m.move_tab(tab, pane, self.rng.below(4)).unwrap();
        assert!(closed.tabs.is_empty());
        assert_eq!(self.m.locate(tab).map(|(_, p)| p), Some(pane));
        assert_eq!(self.m.focused_tab(), Some(tab));
    }

    fn focus(&mut self, op: usize) {
        if op == 10 {
            if let Some(tab) = self.rng.pick(&self.tabs) {
                assert!(self.m.select_tab(tab));
                assert_eq!(self.m.focused_tab(), Some(tab));
            }
        } else if op == 11 {
            if let Some(pane) = self.rng.pick(&self.panes) {
                assert!(self.m.focus_pane(pane));
                assert_eq!(self.m.focused_pane(), Some(pane));
            }
        } else {
            if let Some(ws) = self.rng.pick(&self.workspaces) {
                assert!(self.m.focus_workspace(ws));
            }
            self.m.cycle_tab(self.rng.below(2) == 0);
        }
    }

    /// A tab shows something else.
    fn replace(&mut self) {
        let Some(tab) = self.rng.pick(&self.tabs) else {
            return;
        };
        let data = self.data();
        let before = self.m.tab(tab).unwrap().data.clone();
        let Some(old) = self.m.set_data(tab, data.clone()) else {
            return;
        };
        assert_eq!(&old, &before);
        if let Some(id) = terminal_in(old.as_ref()) {
            self.live.remove(&id);
        }
        self.live.extend(terminal_in(data.as_ref()));
    }

    /// Pins, order and sizes.
    fn arrange(&mut self, op: usize) {
        let Some(ws) = self.rng.pick(&self.workspaces) else {
            return;
        };
        if op == 13 {
            self.m.set_pinned(ws, self.rng.below(2) == 0);
            let to = self.rng.below(self.workspaces.len() + 1);
            self.m.move_workspace(ws, to);
        } else if op == 15 {
            let deep = self.rng.below(3);
            let path: Vec<bool> = (0..deep).map(|_| self.rng.below(2) == 1).collect();
            let ratio = [0.0, 0.05, 0.3, 0.5, 0.95, 1.19][self.rng.below(6)];
            self.m.set_ratio(ws, &path, ratio);
        } else {
            assert!(self.m.equalize(ws));
        }
    }
}

#[test]
fn random_op_sequences_keep_every_rule() {
    for seed in 0..300u64 {
        let mut run = Run::new(seed);
        for step in 0..120 {
            run.step();
            run.m
                .check()
                .unwrap_or_else(|e| panic!("seed {seed}, step {step}: {e}"));
            assert_eq!(all_terminals(&run.m), run.live, "seed {seed}, step {step}");
            if step % 10 == 9 {
                assert_saves_and_loads(&run.m);
            }
        }
    }
}

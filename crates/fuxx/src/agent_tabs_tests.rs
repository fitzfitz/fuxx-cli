use super::*;
use fuxx_workspace::model::{TabId, WorkspaceId};

/// A slot is its `aN` here.
struct Fake(u64);

impl Numbered for Fake {
    fn number(&self) -> u64 {
        self.0
    }
}

type Tabs = AgentTabs<Fake>;

const STAYS: TabId = TabId(1);
const GOES: TabId = TabId(2);

fn chip(text: &str) -> Attachment {
    Attachment::Text(text.into())
}

fn seed() -> ForkSeed {
    ForkSeed {
        conversation: Default::default(),
        branch: fuxx_agent::providers::Branch {
            from: "c".into(),
            at: None,
        },
        text: "again".into(),
        attachments: Vec::new(),
        images: Default::default(),
        pasted: 0,
    }
}

/// Ask can open a tab and fill its box before its view is made (on the next frame).
#[test]
fn chips_wait_for_a_tab_without_a_slot() {
    let mut tabs = Tabs::default();
    tabs.chip_waits(GOES, chip("one"));
    tabs.chip_waits(GOES, chip("two"));
    assert!(tabs.slot(GOES).is_none());
    // It is an agent tab in the model already, so they stay.
    tabs.keep(|_| true);
    assert_eq!(tabs.take_chips(GOES).len(), 2);
    assert!(tabs.take_chips(GOES).is_empty(), "handed over once");
}

/// To the waits (`check_waits`) and to the edit ledger, each on its own time.
#[test]
fn a_closed_tab_is_told_once() {
    let mut tabs = Tabs::default();
    let id = tabs.next_number();
    tabs.add(GOES, Fake(id));
    tabs.keep(|_| false);
    tabs.keep(|_| false);
    assert_eq!(tabs.take_closed(), [id]);
    assert_eq!(tabs.take_ended(), [id]);
    assert!(tabs.take_closed().is_empty() && tabs.take_ended().is_empty());
    assert_ne!(tabs.next_number(), id, "a number is never used again");
}

#[test]
fn keep_lets_go_of_every_table() {
    let mut tabs = Tabs::default();
    let now = Instant::now();
    for (tab, ws) in [(STAYS, WorkspaceId(1)), (GOES, WorkspaceId(2))] {
        let id = tabs.next_number();
        tabs.add(tab, Fake(id));
        tabs.used(ws, tab, Some("claude"));
        tabs.chip_waits(tab, chip("a"));
        tabs.forked(tab, TabId(9), "tip".into(), seed(), "source".into());
        tabs.note_classic(tab, 7, now);
        assert!(tabs.start_classic(tab) && tabs.start_resume_check(tab));
    }
    tabs.keep(|&tab| tab == STAYS);
    for (tab, ws, kept) in [(STAYS, WorkspaceId(1), true), (GOES, WorkspaceId(2), false)] {
        assert_eq!(tabs.has(tab), kept);
        assert_eq!(tabs.last_in(ws).is_some(), kept);
        assert_eq!(tabs.fork_source(tab).is_some(), kept);
        assert_eq!(tabs.classic_terminal(tab).is_some(), kept);
        assert_eq!(tabs.classic_starting(tab), kept);
        assert_eq!(tabs.resume_checking(tab), kept);
        assert_eq!(!tabs.take_chips(tab).is_empty(), kept);
        assert_eq!(tabs.take_fork(tab).is_some(), kept);
    }
    // The bar's agent name is about no tab.
    assert_eq!(tabs.last_provider(), Some("claude"));
}

/// Quitting ends the agents itself, and no script waits on them any more.
#[test]
fn ending_everything_tells_no_closed_ids() {
    let mut tabs = Tabs::default();
    let id = tabs.next_number();
    tabs.add(GOES, Fake(id));
    tabs.note_classic(GOES, 7, Instant::now());
    assert!(tabs.start_classic(GOES) && tabs.start_resume_check(GOES));
    tabs.clear();
    assert!(!tabs.has(GOES) && tabs.classic_terminal(GOES).is_none());
    assert!(!tabs.classic_starting(GOES) && !tabs.resume_checking(GOES));
    assert!(tabs.take_closed().is_empty() && tabs.take_ended().is_empty());
}

#[test]
fn a_restored_tab_rests_once() {
    let mut tabs = Tabs::default();
    tabs.rest([STAYS, GOES].into());
    tabs.keep(|tab| *tab == STAYS);
    assert!(tabs.take_rest(STAYS));
    assert!(!tabs.take_rest(STAYS), "its view is made");
    assert!(!tabs.take_rest(GOES), "closed before it was made");
}

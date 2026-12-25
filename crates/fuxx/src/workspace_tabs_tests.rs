use fuxx_workspace::tab::TabItem;

use super::Kinds;
use crate::agent_tab::AgentTab;
use crate::browser_tab::BrowserTab;
use crate::file_tab::FileTab;

/// Only the agent kind closes its own tabs (it may ask first), renames them, and can be at work when one closes; a
/// file or browser tab closes plainly, has no name to change, and never asks.
#[test]
fn only_the_agent_kind_closes_renames_and_asks_itself() {
    let kinds = Kinds::default();
    for name in [FileTab::KIND, BrowserTab::KIND] {
        let kind = kinds.0.kind(name).expect("registered");
        assert!(
            kind.close.is_none() && kind.rename.is_none() && kind.busy.is_none(),
            "{name}"
        );
    }
    let agent = kinds.0.kind(AgentTab::KIND).expect("registered");
    assert!(agent.close.is_some() && agent.rename.is_some() && agent.busy.is_some());
}

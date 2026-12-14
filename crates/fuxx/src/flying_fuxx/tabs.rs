//! The agent tabs' side of Flying fuxx: how the core reads a remote tab (`Look`), running what it asks of one, and
//! clearing every ✈ when remote stops. Until `/flying-fuxx` exists no tab can be remote, so there is nothing to read
//! or run yet.

use fuxx_base::ids::TabId;
use fuxx_remote::{TabView, ToTab};
use gpui::App;

/// The core's view of the agent tabs.
pub(super) struct Look;

impl Look {
    pub(super) fn new(_cx: &App) -> Look {
        Look
    }
}

impl fuxx_remote::Look for Look {
    fn view(&self, _tab: TabId) -> Option<TabView> {
        None
    }
}

/// Runs what the core asks of the tabs.
pub(super) fn run(_to_tab: Vec<ToTab>, _cx: &mut App) {}

/// Remote stopped for every tab: each tab's ✈ goes.
pub(super) fn land_all(_cx: &mut App) {}

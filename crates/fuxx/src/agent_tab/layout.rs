//! What only agent tabs keep in the layout (Arch 3c), as `AgentLayout` on the model: the session their classic view opened
//! in and the account they run on. Pure. Must not: start either.

use fuxx_workspace::tab::data_as_mut;

use super::tab_item::AgentData;
use crate::accounts::AccountId;
use fuxx_workspace::model::{Model, TabId};

pub trait AgentLayout {
    /// The background-service session agent tab `tab`'s classic view opened in, if it has one.
    fn agent_classic(&self, tab: TabId) -> Option<u64>;
    /// Note (or forget, `None`) the background-service session agent tab `tab`'s classic view opened in. False when
    /// `tab` is unknown, not an agent tab, or already so.
    fn set_agent_classic(&mut self, tab: TabId, session: Option<u64>) -> bool;
    /// The account agent tab `tab` runs on (M11aw); None until the tab picks one.
    fn agent_account(&self, tab: TabId) -> Option<AccountId>;
    /// Note the account agent tab `tab` runs on. False when `tab` is unknown, not an agent tab, or already so.
    fn set_agent_account(&mut self, tab: TabId, account: Option<AccountId>) -> bool;
    /// Forget every agent tab's classic view in background-service session `session` (its terminal closed). False when
    /// none was there.
    fn forget_agent_classics_in(&mut self, session: u64) -> bool;
}

impl AgentLayout for Model {
    fn agent_classic(&self, tab: TabId) -> Option<u64> {
        self.data_of::<AgentData>(tab)?.classic
    }

    fn set_agent_classic(&mut self, tab: TabId, session: Option<u64>) -> bool {
        let Some(agent) = self.data_of_mut::<AgentData>(tab) else {
            return false;
        };
        let changed = agent.classic != session;
        agent.classic = session;
        changed
    }

    fn agent_account(&self, tab: TabId) -> Option<AccountId> {
        self.data_of::<AgentData>(tab)?.account.clone()
    }

    fn set_agent_account(&mut self, tab: TabId, account: Option<AccountId>) -> bool {
        let Some(agent) = self.data_of_mut::<AgentData>(tab) else {
            return false;
        };
        let changed = agent.account != account;
        agent.account = account;
        changed
    }

    fn forget_agent_classics_in(&mut self, session: u64) -> bool {
        let mut any = false;
        for agent in self
            .all_data_mut()
            .filter_map(data_as_mut::<AgentData>)
            .filter(|a| a.classic == Some(session))
        {
            agent.classic = None;
            any = true;
        }
        any
    }
}

//! The agent tab on the tab registry (Arch 3b): its data in the layout (the provider, folder and conversation a restore
//! reopens, with its classic view's session and its account), how it saves and loads, how its view is made, and what
//! the chrome shows for it (from its slot, `AgentSlot`). Must not: drive the agent; the view and `workspace_agent` do.

use std::path::PathBuf;
use std::time::Instant;

use fuxx_workspace::tab::{Fields, Kind, TabData, TabHandle, TabItem, TabRegistry, data_as};
use gpui::{AnyView, App, Context, SharedString, Window};
use serde::{Deserialize, Serialize};

use super::AgentTab;
use crate::accounts::AccountId;
use crate::tab_bar::TabIcon;
use crate::tab_facts::TabFacts;
use crate::workspace::Workspace;
use crate::workspace_agent::provider_look;
use fuxx_term::status::Status;
use fuxx_workspace::model::{Model, TabId, WorkspaceId};

/// The agent tab kind's name, as its data and the saved file give it.
pub const KIND: &str = "agent";

/// An agent tab's data (M11aa): its provider, folder and (once it has one) conversation, then what it was left on.
/// Saved in this order, each optional field only when set, so `sessions.json` reads and writes as before.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AgentData {
    pub provider: String,
    pub cwd: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The model and effort chosen for the conversation (M11ak); none: the agent's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// The background service's id of the terminal its classic view opened in (R13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classic: Option<u64>,
    /// M11aw: the account it runs on; none until the tab picks one. System is not written: a tab without one reads
    /// as System.
    #[serde(default, skip_serializing_if = "unwritten_account")]
    pub account: Option<AccountId>,
    /// The handle its first message gave it (M11bf), and the one you gave it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renamed: Option<String>,
    /// The worktrees its agent worked in, turn by turn, the latest first (`worktrees::worked`): where it is until
    /// its chat is in. None: not known (an older fuxx saved it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worked: Option<Vec<Vec<PathBuf>>>,
}

fn unwritten_account(account: &Option<AccountId>) -> bool {
    account.as_ref().is_none_or(AccountId::is_system)
}

fuxx_workspace::serde_tab_data!(AgentData, KIND);

impl AgentData {
    /// A new conversation with `provider` in `cwd` (no model, effort, mode or account picked yet).
    pub fn new(provider: &str, cwd: PathBuf) -> Self {
        Self {
            provider: provider.to_string(),
            cwd,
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
    }

    /// Its conversation is `id` now (none: nothing to go back to); where an agent worked in another one says nothing of
    /// this one.
    pub(crate) fn now_in(&mut self, id: Option<&str>) {
        if self.conversation.is_some() && self.conversation.as_deref() != id {
            self.worked = Some(Vec::new());
        }
        self.conversation = id.map(str::to_string);
    }

    /// The layout's data for an agent tab with this.
    pub fn boxed(self) -> Box<dyn TabData> {
        Box::new(self)
    }
}

/// An agent tab's data from its saved fields; one from before accounts (none written) runs on System.
pub fn load(fields: &Fields) -> Option<Box<dyn TabData>> {
    let mut data: AgentData =
        serde_json::from_value(serde_json::Value::Object(fields.clone())).ok()?;
    data.account.get_or_insert_with(AccountId::system);
    Some(Box::new(data))
}

/// The agent tab data `data` runs, if it's an agent tab's.
pub fn agent_of(data: &dyn TabData) -> Option<&AgentData> {
    data_as::<AgentData>(data)
}

/// Whether `data` is an agent tab's.
pub fn is_agent(data: &dyn TabData) -> bool {
    agent_of(data).is_some()
}

impl TabItem for AgentTab {
    const KIND: &'static str = KIND;

    /// Festive snow under it while it snows (its page colour lets it show through), drawn on its own so its frames
    /// never redraw the tab.
    fn behind(&self, cx: &App) -> Option<AnyView> {
        fuxx_ui::components::festive::showing(cx).then(|| self.snow().into())
    }

    /// Its question waiting: the keys land on its card (batch 3, chore 8).
    fn on_shown(&mut self, cx: &mut Context<Self>) {
        self.land_on_ask(cx);
    }
}

pub(crate) fn register(registry: &mut TabRegistry<Workspace>) {
    registry.register(
        Kind::new(KIND, load, make_view, facts)
            .closes_with(Workspace::close_agent_tab)
            .renames_with(Workspace::start_agent_rename)
            .asks_while(Workspace::agent_busy)
            .takes_paths(Workspace::drop_on_agent_tab),
    );
}

fn make_view(
    workspace: &mut Workspace,
    tab: TabId,
    data: &dyn TabData,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Box<dyn TabHandle> {
    let agent = data_as::<AgentData>(data)
        .cloned()
        .unwrap_or_else(|| AgentData::new("", PathBuf::from("/")));
    Box::new(workspace.make_agent_tab(tab, &agent, window, cx))
}

fn facts(workspace: &Workspace, tab: TabId, data: &dyn TabData) -> TabFacts {
    let Some(agent) = data_as::<AgentData>(data) else {
        return TabFacts::idle(
            SharedString::default(),
            TabIcon::Terminal,
            crate::palette_items::Focused::Agent,
        );
    };
    let look = workspace.agents.slot(tab).map(|slot| slot.look());
    let forked = workspace.agents.fork_tip(tab);
    agent_facts(agent, look.as_ref(), workspace.calls.handle(tab), forked)
}

/// What an agent tab's slot says the chrome shows (`AgentSlot::look`): its provider's label and badge, its status and
/// since when, whether it sleeps.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentLook {
    /// Its slot's `aN`, its mark's id.
    pub id: u64,
    pub label: SharedString,
    pub badge: &'static str,
    pub rgb: u32,
    pub logo: Option<crate::logos::Logo>,
    pub status: Status,
    pub since: Instant,
    /// Asleep (M11ba): its tooltip says Idle; its mark keeps `status`.
    pub asleep: bool,
    /// How many things it still runs now that it is finished (M11bl).
    pub running: usize,
    /// It may be dragged onto an agent's prompt.
    pub attachable: bool,
}

/// What the chrome shows for agent tab `agent`: its title (yours or its first message's, else its provider's label),
/// its provider's badge, its slot's mark (`look`; none before its view: Idle), its `handle` and a fork's line
/// (`forked`).
pub(crate) fn agent_facts(
    agent: &AgentData,
    look: Option<&AgentLook>,
    handle: Option<&str>,
    forked: Option<&str>,
) -> TabFacts {
    let (label, badge, rgb) = provider_look(&agent.provider);
    let logo = || fuxx_agent::providers::by_name(&agent.provider).and_then(|p| p.info().logo);
    let (label, icon) = match look {
        Some(l) => (
            l.label.clone(),
            TabIcon::Agent {
                badge: l.badge,
                rgb: l.rgb,
                logo: l.logo,
            },
        ),
        None => (
            label,
            TabIcon::Agent {
                badge,
                rgb,
                logo: logo(),
            },
        ),
    };
    let status = look.map_or(Status::Idle, |l| l.status);
    TabFacts {
        handle: handle.map(|h| h.to_string().into()),
        title: agent.title.clone().map_or(label, SharedString::from),
        icon,
        status,
        worded: super::idle::shown(status, look.is_some_and(|l| l.asleep)),
        running: look.map_or(0, |l| l.running),
        since: look.map(|l| l.since),
        tip: None,
        note: forked.map(str::to_string),
        scope: crate::palette_items::Focused::Agent,
        follow: crate::right_sidebar::Follow::Folder(agent.cwd.clone()),
        pops_out: false,
        classic: Some(agent.conversation.is_some()),
        mark: look.map(|l| (crate::sidebar::AGENT_MARK, l.id)),
        attachable: look.is_some_and(|l| l.attachable),
        says_busy: true,
        click_renames: false,
    }
}

/// Workspace `workspace`'s agent tabs: panes in reading order, tabs in tab-bar order.
pub fn agent_tabs(model: &Model, workspace: WorkspaceId) -> Vec<TabId> {
    let Some(w) = model.workspace(workspace) else {
        return Vec::new();
    };
    w.layout
        .leaves()
        .into_iter()
        .filter_map(|id| w.pane(id))
        .flat_map(|p| &p.tabs)
        .filter(|t| is_agent(t.data.as_ref()))
        .map(|t| t.id)
        .collect()
}

/// A saved agent tab (the tests' shorthand).
#[cfg(test)]
pub fn saved(data: AgentData) -> fuxx_workspace::tab::SavedTab {
    use fuxx_workspace::tab::SavedTab;
    SavedTab::from_data(&data, &mut fuxx_workspace::tab::SaveSink::default())
        .expect("an agent tab saves")
}

#[cfg(test)]
#[path = "tab_item_tests.rs"]
mod tests;

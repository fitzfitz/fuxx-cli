//! The New Tab page on the tab registry: its data (where you came from, kept so a pick never asks the pane, which shows
//! the page by then) and what the chrome shows for it. Must not: be saved, or open anything.

use std::path::PathBuf;

use fuxx_term::ssh_target::SshTarget;
use fuxx_workspace::model::TabId;
use fuxx_workspace::tab::{
    Fields, Kind, SaveSink, TabData, TabHandle, TabItem, TabRegistry, data_as,
};
use gpui::{Context, Window};

use super::NewTabPage;
use crate::new_tab::model::{NewTabPlan, plan_like};
use crate::palette_items::Focused;
use crate::tab_bar::TabIcon;
use crate::tab_facts::TabFacts;
use crate::workspace::Workspace;

/// Its title in the tab bar.
pub const TITLE: &str = "New Tab";

/// Where a pane is: its terminal's project, folder and host.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Whereabouts {
    pub project: Option<PathBuf>,
    pub folder: Option<PathBuf>,
    pub ssh: Option<SshTarget>,
}

/// Where a new tab starts from, as it was when ⌘T was pressed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    /// The tab you came from: only Escape goes back to it.
    pub tab: Option<TabId>,
    /// What ⌘T makes there.
    pub plan: NewTabPlan,
    pub project: Option<PathBuf>,
    pub folder: Option<PathBuf>,
    pub ssh: Option<SshTarget>,
    /// The workspace is on this Mac: agents, files and what you did last are offered.
    pub local: bool,
}

impl Origin {
    /// From a pane that shows `shown`: a page's own origin (its tab may be gone since), else that tab, `now` and `local`.
    pub fn at(shown: Option<(TabId, &dyn TabData)>, now: Whereabouts, local: bool) -> Self {
        if let Some(page) = shown.and_then(|(_, data)| data_as::<NewTabData>(data)) {
            return page.origin.clone();
        }
        Self {
            tab: shown.map(|(tab, _)| tab),
            plan: plan_like(shown.map(|(_, data)| data), local),
            project: now.project,
            folder: now.folder,
            ssh: now.ssh,
            local,
        }
    }

    /// For a workspace in `folder` on this Mac: an agent starts there too, not where you came from.
    pub fn in_folder(mut self, folder: PathBuf) -> Self {
        if let NewTabPlan::Agent { cwd, .. } = &mut self.plan {
            cwd.clone_from(&folder);
        }
        Self {
            project: Some(folder),
            folder: None,
            ssh: None,
            local: true,
            ..self
        }
    }

    /// For a workspace on host `target`: agents run only on this Mac, so a terminal in place of one.
    pub fn on_host(self, target: SshTarget) -> Self {
        let plan = match self.plan {
            NewTabPlan::Browser => NewTabPlan::Browser,
            NewTabPlan::Terminal | NewTabPlan::Agent { .. } => NewTabPlan::Terminal,
        };
        Self {
            plan,
            project: None,
            folder: None,
            ssh: Some(target),
            local: false,
            ..self
        }
    }

    /// ⇧⌘T: a terminal in the workspace's folder, not where the current one is.
    pub fn fresh(self) -> Self {
        Self {
            plan: NewTabPlan::Terminal,
            folder: None,
            ..self
        }
    }
}

/// A New Tab page's data.
#[derive(Clone, Debug, PartialEq)]
pub struct NewTabData {
    pub origin: Origin,
    /// What was picked is opening (a terminal's background service answers later): other picks wait.
    pub opening: bool,
    /// The workspace was made for it (⌘N): Escape closes that too, while nothing else is in it.
    pub own_workspace: bool,
}

impl NewTabData {
    pub fn new(origin: Origin) -> Self {
        Self {
            origin,
            opening: false,
            own_workspace: false,
        }
    }

    /// The page a new workspace is made with.
    pub fn with_workspace(origin: Origin) -> Self {
        Self {
            own_workspace: true,
            ..Self::new(origin)
        }
    }

    pub fn boxed(self) -> Box<dyn TabData> {
        Box::new(self)
    }
}

impl TabData for NewTabData {
    fn kind(&self) -> &'static str {
        NewTabPage::KIND
    }

    /// A page you never used isn't opened again.
    fn save(&self, _: &mut SaveSink) -> Option<Fields> {
        None
    }

    fn clone_box(&self) -> Box<dyn TabData> {
        self.clone().boxed()
    }

    fn eq_dyn(&self, other: &dyn TabData) -> bool {
        data_as::<Self>(other) == Some(self)
    }
}

impl TabItem for NewTabPage {
    const KIND: &'static str = "new-tab";
}

pub(crate) fn register(registry: &mut TabRegistry<Workspace>) {
    registry.register(Kind::new(
        NewTabPage::KIND,
        |_| None,
        make_view,
        |_, _, _| page_facts(),
    ));
}

fn make_view(
    workspace: &mut Workspace,
    tab: TabId,
    data: &dyn TabData,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Box<dyn TabHandle> {
    let origin = Origin::at(Some((tab, data)), Whereabouts::default(), true);
    Box::new(workspace.make_new_tab_page(tab, &origin, window, cx))
}

/// What the chrome shows for a New Tab page.
pub(crate) fn page_facts() -> TabFacts {
    TabFacts::idle(TITLE.into(), TabIcon::New, Focused::Nothing)
}

#[cfg(test)]
#[path = "tab_item_tests.rs"]
mod tests;

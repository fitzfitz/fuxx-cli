//! What the + menu and the New Tab page ask of the app: which agents are on your PATH (asked off the UI thread), every
//! open tab, the browser's history, what you did last, and an agent's logo. Must not: choose or open anything.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use fuxx_agent::presets::MAX_PRESETS;
use fuxx_browser_ui::history::{self, BrowserHistory};
use fuxx_browser_ui::settings::BrowserSettings;
use fuxx_workspace::model::TabId;
use gpui::{AnyElement, App, Context, Div, div, prelude::*, px};

use super::last::{Known, LastRow, last_things, when};
use super::menu::OpenNewTabMenu;
use super::model::{AgentRow, NewTabPlan};
use super::page::tab_item::Origin;
use super::results::{HISTORY_RESULTS, TabEntry};
use crate::agent_detect::Found;
use crate::agent_sessions;
use crate::agent_settings::PresetSettings;
use crate::tab_bar::TabIcon;
use crate::workspace::Workspace;

/// The agents' PATH answers are asked again on open once they're this old.
pub const RECHECK: Duration = Duration::from_secs(30);

/// The Workspace's copy of the agents' PATH answers (the + menu asks on open; the first ask can
/// take seconds, so it runs off the UI thread): for which commands, the answers, when they came,
/// and whether an ask is running.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentsFound {
    pub commands: Vec<String>,
    pub found: Vec<Found>,
    pub checked: Option<Instant>,
    pub running: bool,
}

/// What a window keeps of the + menu between its openings.
#[derive(Default)]
pub(crate) struct MenuAgents {
    /// The agent presets' PATH answers it shows (asked off the UI thread on open).
    found: Option<AgentsFound>,
    /// It never asks (the UI screenshots set the answers themselves).
    frozen: bool,
    /// The browser history is being read for it (off the UI thread).
    history_loading: bool,
}

impl MenuAgents {
    pub fn frozen(&self) -> bool {
        self.frozen
    }

    #[cfg(feature = "ui-shots")]
    pub fn freeze(&mut self) {
        self.frozen = true;
    }
}

/// Whether the menu opening at `now` should ask again: never asked, other commands (the presets
/// changed), or answers older than `RECHECK`; not while an ask for these commands runs.
pub fn needs_check(cache: Option<&AgentsFound>, commands: &[String], now: Instant) -> bool {
    let Some(c) = cache else {
        return true;
    };
    if c.commands != commands {
        return true;
    }
    if c.running {
        return false;
    }
    c.checked
        .is_none_or(|at| now.saturating_duration_since(at) >= RECHECK)
}

/// The answers the rows show for `commands`: the cached ones for these commands, else
/// "checking" (read as installed).
pub fn found_for(cache: Option<&AgentsFound>, commands: &[String]) -> Vec<Found> {
    match cache {
        Some(c) if c.commands == commands && c.found.len() == commands.len() => c.found.clone(),
        _ => vec![Found::Checking; commands.len()],
    }
}

/// The presets' commands, as many as are ever offered.
pub(super) fn preset_commands(cx: &App) -> Vec<String> {
    let presets = &cx.global::<PresetSettings>().presets;
    let shown = presets.iter().take(MAX_PRESETS);
    shown.map(|p| p.command.clone()).collect()
}

/// A preset row not installed: its logo this opaque.
const DISABLED_LOGO: f32 = 0.4;

/// A preset's logo `size` square: its provider's logo, else its badge (an unknown provider's:
/// "?"); faded while it isn't installed.
pub(super) fn agent_logo(a: &AgentRow, size: f32, cx: &App) -> AnyElement {
    logo_or_badge(a.provider, &a.name, size, cx)
        .when(!a.enabled(), |d| d.opacity(DISABLED_LOGO))
        .into_any_element()
}

/// Provider `name`'s logo `size` square, else its badge.
pub(super) fn provider_logo(name: &str, size: f32, cx: &App) -> AnyElement {
    logo_or_badge(Some(name), name, size, cx).into_any_element()
}

fn logo_or_badge(provider: Option<&str>, name: &str, size: f32, cx: &App) -> Div {
    let logo = provider
        .and_then(fuxx_agent::providers::by_name)
        .and_then(|p| p.info().logo)
        .and_then(|logo| crate::logos::image(logo, size, cx));
    let mark = match logo {
        Some(image) => gpui::img(image).size(px(size)).into_any_element(),
        None => {
            let (_, badge, rgb) = crate::workspace_agent::provider_look(name);
            crate::workspace_agent::agent_badge(badge, rgb, size).into_any_element()
        }
    };
    div().flex_none().size(px(size)).child(mark)
}

/// The history's suggestions for `query` (address, title), only while history is kept and
/// already read (its first read is the Workspace's, off the UI thread).
pub(super) fn history_for(query: &str, cx: &mut App) -> Vec<(String, String)> {
    if !cx.global::<BrowserSettings>().keep_data || !BrowserHistory::is_loaded(cx) {
        return Vec::new();
    }
    let now = fuxx_base::clock::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    history::suggest(BrowserHistory::list(cx), query, now)
        .into_iter()
        .take(HISTORY_RESULTS)
        .map(|v| (v.url.clone(), v.title.clone()))
        .collect()
}

impl Workspace {
    /// The agent presets with what is known of your PATH (`look_for_agents` asks).
    pub(crate) fn agent_rows(&self, cx: &App) -> Vec<AgentRow> {
        let found = found_for(self.new_menu.found.as_ref(), &preset_commands(cx));
        let presets = &cx.global::<PresetSettings>().presets;
        let rows = presets.iter().zip(found).enumerate();
        rows.map(|(preset, (p, found))| AgentRow {
            preset,
            name: p.name.clone(),
            provider: fuxx_agent::presets::provider_for(p).map(|v| v.info().name),
            found,
        })
        .collect()
    }

    /// Asks again which of the presets are on your PATH, where that is due.
    pub(crate) fn look_for_agents(&mut self, cx: &mut Context<Self>) {
        let commands = preset_commands(cx);
        let known = self.new_menu.found.as_ref();
        if !self.new_menu.frozen && needs_check(known, &commands, Instant::now()) {
            self.check_agents(commands, cx);
        }
    }

    /// Every tab of every workspace as the typed results list them (taken once, at open).
    pub(super) fn tab_entries(&self) -> Vec<TabEntry> {
        let now = Instant::now();
        let mut entries = Vec::new();
        for w in self.model.workspaces() {
            let workspace = self.workspace_label(w.id).to_string();
            for p in &w.panes {
                let tabs = self.pane_bar_tabs(p, now).into_iter();
                // Not the New Tab pages: there is nothing in one to go to.
                for t in tabs.filter(|t| t.icon != TabIcon::New) {
                    entries.push(TabEntry {
                        tab: t.tab,
                        title: t.label().to_string(),
                        workspace: workspace.clone(),
                        icon: t.icon,
                    });
                }
            }
        }
        entries
    }

    /// What to go on with from a New Tab page that came from `origin` (nothing in a workspace on another host).
    pub(super) fn last_rows(&self, origin: &Origin, cx: &mut Context<Self>) -> Vec<LastRow> {
        if !origin.local {
            return Vec::new();
        }
        // An agent's own folder, else its pane's project: the chats are recorded by their tab's folder.
        let project = match &origin.plan {
            NewTabPlan::Agent { cwd, .. } => Some(cwd),
            _ => origin.project.as_ref(),
        };
        let sessions = agent_sessions::entries(cx);
        let mut open = agent_sessions::open_ids(cx);
        // This window's are not in it: it is being updated.
        open.extend(self.open_session_ids(cx));
        let deleting = agent_sessions::deleting(cx);
        let pages = self.model.tabs();
        let open_urls: Vec<String> = pages
            .filter_map(|t| {
                fuxx_browser_ui::tab::browser_of(t.data.as_ref())?
                    .url
                    .clone()
            })
            .collect();
        let kept = cx.global::<BrowserSettings>().keep_data && BrowserHistory::is_loaded(cx);
        let known = Known {
            sessions: &sessions,
            open: &open,
            deleting: &deleting,
            visits: if kept { BrowserHistory::list(cx) } else { &[] },
            open_urls: &open_urls,
        };
        let now = agent_sessions::now();
        let offset = fuxx_base::clock::utc_offset(now * 1000);
        let rows = last_things(project.map(PathBuf::as_path), &known).into_iter();
        rows.map(|thing| LastRow {
            when: when(thing.seen(), now, offset),
            thing,
        })
        .collect()
    }

    /// Ask whether the presets' `commands` are on your PATH, off the UI thread (the first ask
    /// can take seconds, as Welcome's): the answers kept meanwhile still show; the new ones go
    /// to the cache and an open menu.
    fn check_agents(&mut self, commands: Vec<String>, cx: &mut Context<Self>) {
        self.new_menu.found = Some(AgentsFound {
            found: found_for(self.new_menu.found.as_ref(), &commands),
            checked: self.new_menu.found.as_ref().and_then(|c| c.checked),
            commands: commands.clone(),
            running: true,
        });
        let asked = commands.clone();
        let check = cx.background_spawn(async move { crate::agent_detect::check(asked) });
        cx.spawn(async move |this, cx| {
            let found = check.await;
            let _ = this.update(cx, |ws, cx| ws.agents_checked(commands, found, cx));
        })
        .detach();
    }

    /// The PATH answers for `commands` came (or the UI screenshots set them).
    pub(crate) fn agents_checked(
        &mut self,
        commands: Vec<String>,
        found: Vec<Found>,
        cx: &mut Context<Self>,
    ) {
        if let Some(open) = self.overlay.get::<OpenNewTabMenu>() {
            open.menu
                .update(cx, |m, cx| m.set_found(&commands, &found, cx));
        }
        for page in self.new_tab_pages() {
            page.update(cx, |p, cx| p.set_found(&commands, &found, cx));
        }
        self.new_menu.found = Some(AgentsFound {
            commands,
            found,
            checked: Some(Instant::now()),
            running: false,
        });
        cx.notify();
    }

    /// Kept browser history not read yet: read it off the UI thread, then the menu lists it.
    pub(super) fn load_history(&mut self, cx: &mut Context<Self>) {
        let keep = cx.global::<BrowserSettings>().keep_data;
        if !keep || self.new_menu.history_loading || BrowserHistory::is_loaded(cx) {
            return;
        }
        self.new_menu.history_loading = true;
        let read = cx.background_spawn(async { history::read_file() });
        cx.spawn(async move |this, cx| {
            let list = read.await;
            let _ = this.update(cx, |ws, cx| {
                ws.new_menu.history_loading = false;
                BrowserHistory::set_loaded(list, cx);
                if let Some(open) = ws.overlay.get::<OpenNewTabMenu>() {
                    open.menu.update(cx, |m, cx| m.relist(cx));
                }
                let tabs: Vec<TabId> = ws.model.tabs().map(|t| t.id).collect();
                for tab in tabs {
                    ws.tell_new_tab_page(tab, cx);
                }
            });
        })
        .detach();
    }

    /// The UI screenshots' PATH answers (the real ask never runs for them: `MenuAgents::frozen`).
    #[cfg(feature = "ui-shots")]
    pub(crate) fn shot_agents_found(&mut self, found: Vec<Found>, cx: &mut Context<Self>) {
        let commands: Vec<String> = cx
            .global::<PresetSettings>()
            .presets
            .iter()
            .take(MAX_PRESETS)
            .map(|p| p.command.clone())
            .collect();
        self.agents_checked(commands, found, cx);
    }
}

#[cfg(test)]
#[path = "agents_tests.rs"]
mod tests;

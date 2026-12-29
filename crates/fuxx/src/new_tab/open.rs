//! Doing what was chosen in the + menu or on the New Tab page: the tab opens through its kind's own door. Must not:
//! draw, or know how a kind opens its tab.

use std::path::PathBuf;

use fuxx_workspace::model::PaneId;
use gpui::{Context, Window};

use super::menu::OpenNewTabMenu;
use super::model::{Choice, NewKind};
use crate::agent_settings::PresetSettings;
use crate::palette_items::Scope;
use crate::restore::{Launch, SavedSession};
use crate::workspace::{At, Workspace};

impl Workspace {
    /// Do `choice` for `pane` (the menu closes): the pane takes the focus first, as the bar's
    /// split buttons do.
    pub(crate) fn run_new_tab_choice(
        &mut self,
        pane: PaneId,
        choice: Choice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.overlay.take::<OpenNewTabMenu>();
        cx.notify();
        if self.model.pane(pane).is_none() {
            self.focus_active(window, cx);
            return;
        }
        if self.model.focus_pane(pane) {
            self.sync();
        }
        self.focus_active(window, cx);
        match choice {
            Choice::Like => self.new_tab_like(pane, window, cx),
            Choice::New(NewKind::Terminal) => self.new_terminal_tab(pane, true, window, cx),
            Choice::New(NewKind::Browser) => self.new_browser_tab(pane, window, cx),
            Choice::New(NewKind::File) => {
                self.open_palette_with(Scope::Files, String::new(), window, cx)
            }
            Choice::Agent(n) => self.new_preset_tab(pane, n, false, None, window, cx),
            Choice::AgentInTerminal(n) => self.new_preset_tab(pane, n, true, None, window, cx),
            Choice::Url(url) => self.new_browser_tab_at(pane, Some(url), window, cx),
            Choice::Tab(tab) => self.select_tab(tab, window, cx),
            Choice::Files(query) => self.open_palette_with(Scope::Files, query, window, cx),
        }
    }

    /// Preset `n` as a new tab at the end of `pane`'s bar: a provider's as its agent tab (unless
    /// `in_terminal`); another's as a terminal that runs it. In `folder`, its project too (none:
    /// where the pane's terminal is).
    pub(crate) fn new_preset_tab(
        &mut self,
        pane: PaneId,
        n: usize,
        in_terminal: bool,
        folder: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(preset) = cx.global::<PresetSettings>().presets.get(n).cloned() else {
            return;
        };
        if let Some(provider) = fuxx_agent::presets::provider_for(&preset).filter(|_| !in_terminal)
        {
            let provider = provider.info().name;
            match folder {
                Some(folder) => self.new_agent_like(pane, provider, folder, None, None, cx),
                None => self.new_agent_tab(pane, provider, window, cx),
            };
            return;
        }
        let session = self.pane_session(pane);
        let project = (folder.clone())
            .or_else(|| session.and_then(|s| s.project.clone()))
            .or_else(|| self.active_project());
        let cwd = folder
            .or_else(|| session.and_then(|s| self.folder_now(s)))
            .or_else(|| self.active_folder_now());
        let launch = Launch {
            saved: SavedSession {
                project,
                cwd,
                preset: Some(preset),
                ..Default::default()
            },
            run_preset: true,
        };
        self.open_session_then(launch, At::Tab(pane), None, window, cx);
    }
}

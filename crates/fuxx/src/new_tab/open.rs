//! Doing what was chosen in the + menu or on the New Tab page: the tab opens through its kind's own door. Must not:
//! draw, or know how a kind opens its tab.

use std::path::PathBuf;

use fuxx_workspace::model::{PaneId, TabId};
use gpui::{Context, Window};

use super::menu::OpenNewTabMenu;
use super::model::{Choice, NewKind, NewTabPlan};
use super::page::own_workspace::PagePick;
use super::page::place;
use super::page::tab_item::{NewTabData, Origin, Whereabouts};
use crate::agent_settings::PresetSettings;
use crate::palette_items::Scope;
use crate::restore::{Launch, SavedSession};
use crate::workspace::{At, Opened, Workspace};

/// A preset to open as a new tab.
pub(crate) struct PresetTab {
    pub preset: usize,
    /// A provider's too: as a terminal that runs it, not its agent tab.
    pub in_terminal: bool,
    /// Its folder and project (none: where the pane's terminal is).
    pub folder: Option<PathBuf>,
    /// The New Tab page it was picked on, whose place it takes.
    pub page: Option<TabId>,
}

impl Workspace {
    /// Where a new tab in `pane` starts from: its shown tab, and that tab's terminal (else the active one's place). A New
    /// Tab page answers with where it came from.
    pub(crate) fn origin_of(&self, pane: PaneId) -> Origin {
        let shown = self.model.pane(pane).and_then(|p| self.model.tab(p.active));
        let now = match self.pane_session(pane) {
            Some(s) => Whereabouts {
                project: s.project.clone(),
                folder: self.folder_now(s),
                ssh: s.ssh.clone(),
            },
            // No terminal shown: on its workspace's host, else where you are.
            None => match self.host_around(pane) {
                Some(host) => Whereabouts {
                    ssh: Some(host),
                    ..Default::default()
                },
                None => Whereabouts {
                    project: self.active_project(),
                    folder: self.active_folder_now(),
                    ssh: None,
                },
            },
        };
        let shown = shown.map(|t| (t.id, t.data.as_ref()));
        Origin::at(shown, now, self.pane_is_local(pane))
    }

    /// Where the New Tab page with the focus came from: ⌘D, ⌘N and the like start there, as from the tab under it.
    pub(crate) fn focused_page_origin(&self) -> Option<&Origin> {
        let data = self.model.data_of::<NewTabData>(self.model.focused_tab()?);
        data.map(|page| &page.origin)
    }

    /// Do `choice` for `pane` (the + menu closes): the pane takes the focus first, as the bar's
    /// split buttons do. `page`: it was made on this New Tab page, whose place what opens takes.
    pub(crate) fn run_new_tab_choice(
        &mut self,
        pane: PaneId,
        choice: Choice,
        page: Option<TabId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.overlay.take::<OpenNewTabMenu>();
        cx.notify();
        if self.model.pane(pane).is_none() {
            self.focus_active(window, cx);
            return;
        }
        // ⌘K opens over the page, which waits for what is picked there (`open_picked_file`).
        let files = matches!(choice, Choice::New(NewKind::File) | Choice::Files(_));
        if !files && page.is_some_and(|page| !place::begin(&mut self.model, page)) {
            return;
        }
        if self.model.focus_pane(pane) {
            self.sync();
        }
        self.focus_active(window, cx);
        let in_terminal = matches!(choice, Choice::AgentInTerminal(_));
        // What opened at once; a terminal says so itself, once it has.
        let opened = match choice {
            Choice::Like => match self.origin_of(pane).plan {
                NewTabPlan::Terminal => return self.new_terminal_for(pane, page, window, cx),
                NewTabPlan::Browser => self.new_browser_tab_at(pane, None, window, cx),
                NewTabPlan::Agent {
                    provider,
                    cwd,
                    model,
                    effort,
                } => self.new_agent_like(pane, provider, cwd, model, effort, cx),
            },
            Choice::New(NewKind::Terminal) => {
                return self.new_terminal_for(pane, page, window, cx);
            }
            Choice::New(NewKind::Browser) => self.new_browser_tab_at(pane, None, window, cx),
            Choice::New(NewKind::File) => {
                return self.open_palette_with(Scope::Files, String::new(), window, cx);
            }
            Choice::Files(query) => {
                return self.open_palette_with(Scope::Files, query, window, cx);
            }
            Choice::Agent(preset) | Choice::AgentInTerminal(preset) => {
                let tab = PresetTab {
                    preset,
                    in_terminal,
                    folder: None,
                    page,
                };
                return self.new_preset_tab(pane, tab, window, cx);
            }
            Choice::Url(url) => self.new_browser_tab_at(pane, Some(url), window, cx),
            Choice::Resume { agent, cwd, id } => self.resume_session(&agent, cwd, id, window, cx),
            Choice::Tab(tab) => {
                self.select_tab(tab, window, cx);
                if let Some(page) = page {
                    self.take_page_place(page, Some(tab), false, cx);
                    // Still there if the tab isn't: it lists what is open now.
                    self.tell_new_tab_page(page, cx);
                }
                return;
            }
        };
        if let Some(page) = page {
            self.take_page_place(page, opened, true, cx);
        }
    }

    /// A terminal like `pane`'s, in New Tab page `page`'s place.
    fn new_terminal_for(
        &mut self,
        pane: PaneId,
        page: Option<TabId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let then = page.map(|page| lands_on(self.page_picked(page)));
        self.new_terminal_tab_then(pane, then, window, cx);
    }

    /// `tab` at the end of `pane`'s bar: a provider's preset as its agent tab (unless `in_terminal`);
    /// another's as a terminal that runs it.
    pub(crate) fn new_preset_tab(
        &mut self,
        pane: PaneId,
        tab: PresetTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let PresetTab {
            preset: n,
            in_terminal,
            folder,
            page,
        } = tab;
        let Some(preset) = cx.global::<PresetSettings>().presets.get(n).cloned() else {
            if let Some(page) = page {
                self.take_page_place(page, None, true, cx);
            }
            return;
        };
        if let Some(provider) = fuxx_agent::presets::provider_for(&preset).filter(|_| !in_terminal)
        {
            let provider = provider.info().name;
            let opened = match folder {
                Some(folder) => self.new_agent_like(pane, provider, folder, None, None, cx),
                None => self.new_agent_tab(pane, provider, window, cx),
            };
            if let Some(page) = page {
                self.take_page_place(page, opened, true, cx);
            }
            return;
        }
        let origin = self.origin_of(pane);
        let project = (folder.clone())
            .or(origin.project)
            .or_else(|| self.active_project());
        let cwd = folder
            .or(origin.folder)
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
        let then = page.map(|page| lands_on(self.page_picked(page)));
        self.open_session_then(launch, At::Tab(pane), then, window, cx);
    }
}

/// Once a terminal picked on a New Tab page has opened, or failed to (`Workspace::land_pick`).
fn lands_on(to: PagePick) -> Opened {
    Box::new(move |ws, session, window, cx| ws.land_pick(to, session, window, cx))
}

//! Renaming in place (Arch 3c, out of `workspace`): the box with a workspace's, a terminal's or an
//! agent tab's name, drawn by its row or its tab where the name was. Enter names it, Escape or
//! losing the keyboard leaves it as it was. Must not: draw itself over the window.

use fuxx_terminal_ui::layout::TerminalLayout;
use fuxx_ui::components::name_input::{NameInput, NameInputEvent};
use fuxx_workspace::model::{TabId, WorkspaceId};
use fuxx_workspace::overlay::Overlay;
use gpui::{AnyElement, Context, Entity, Focusable, Window, prelude::*};

use crate::workspace::Workspace;

/// What the rename box names: a workspace (its sidebar row), a terminal (its pane tab) or an
/// agent tab (its handle, M11bf).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Renaming {
    Workspace(WorkspaceId),
    Terminal(u64),
    Agent(TabId),
}

/// The open rename box.
pub(crate) struct RenameBox {
    pub what: Renaming,
    pub input: Entity<NameInput>,
    /// The name it was opened with: Enter on it unchanged keeps an automatic name automatic.
    opened_with: String,
}

impl RenameBox {
    /// The agent tab it names, if it names one.
    fn agent(&self) -> Option<TabId> {
        match self.what {
            Renaming::Agent(tab) => Some(tab),
            Renaming::Workspace(_) | Renaming::Terminal(_) => None,
        }
    }
}

impl Overlay<Workspace> for RenameBox {
    /// Drawn in place, by its row or its tab.
    fn render(_: &mut Workspace, _: &mut Window, _: &mut Context<Workspace>) -> Option<AnyElement> {
        None
    }

    fn stands(&self, ws: &Workspace) -> bool {
        match self.what {
            Renaming::Workspace(id) => ws.model.workspace(id).is_some(),
            Renaming::Terminal(id) => ws.index_of(id).is_some(),
            Renaming::Agent(tab) => ws.model.tab(tab).is_some(),
        }
    }
}

impl Workspace {
    /// Open the rename box on a workspace's row (opening its group) and focus it.
    pub(crate) fn start_rename(
        &mut self,
        ws: WorkspaceId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.model.workspace(ws).is_none() {
            return;
        }
        let text = self.workspace_label(ws).to_string();
        if let Some(key) = self.workspace_group(ws) {
            self.collapsed.retain(|c| *c != key);
        }
        self.open_rename_box(Renaming::Workspace(ws), text, window, cx);
        self.save(); // opening the group may have changed what's collapsed
    }

    /// The tab `what` renames, in its bar; none: a workspace's name, in its row.
    pub(crate) fn renamed_tab(&self, what: Renaming) -> Option<TabId> {
        match what {
            Renaming::Workspace(_) => None,
            Renaming::Terminal(id) => self.model.terminal_tab(id),
            Renaming::Agent(tab) => Some(tab),
        }
    }

    /// Rename Tab…: the rename box in the place of terminal `id`'s tab title, focused. It names
    /// the terminal (as `session.rename`), not its workspace.
    pub(crate) fn start_tab_rename(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.index_of(id).is_none() {
            return;
        }
        let text = self.terminal_label(id).to_string();
        self.open_rename_box(Renaming::Terminal(id), text, window, cx);
    }

    /// Rename Tab… on an agent tab: the rename box in the place of its title, focused, with its handle (M11bf), which
    /// is yours from then (empty: the automatic one again).
    pub(crate) fn start_agent_rename(
        &mut self,
        tab: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(handle) = self.calls.handle(tab).map(str::to_string) {
            self.open_rename_box(Renaming::Agent(tab), handle, window, cx);
        }
    }

    fn on_name_event(
        &mut self,
        input: &Entity<NameInput>,
        event: &NameInputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A box already closed (or replaced) can still report losing focus: ignore it.
        if !(self.overlay.get::<RenameBox>()).is_some_and(|open| open.input == *input) {
            return;
        }
        // A tab's handle is refused in its box, which stays open to say why.
        if let NameInputEvent::Confirm(text) = event
            && let Some(tab) = (self.overlay.get::<RenameBox>())
                .filter(|open| open.opened_with != *text)
                .and_then(RenameBox::agent)
            && let Err(taken) = self.rename_handle(tab, text, cx)
        {
            input.update(cx, |input, cx| input.refuse(taken.to_string(), cx));
            return;
        }
        // Confirmed as it was opened, an automatic name stays automatic (and keeps following the
        // program's title).
        let Some(RenameBox {
            what, opened_with, ..
        }) = self.overlay.take()
        else {
            return;
        };
        if let NameInputEvent::Confirm(text) = event {
            match what {
                Renaming::Workspace(ws) => {
                    if let Some(named) = self.model.workspace(ws).map(|w| w.name.is_some()) {
                        // Enter on an untouched automatic name keeps it automatic (it still
                        // follows the focused terminal's name).
                        if named || *text != opened_with {
                            let name = (!text.is_empty()).then(|| text.clone());
                            self.model.set_name(ws, name);
                        }
                        self.save();
                    }
                }
                Renaming::Terminal(id) => {
                    // As `session.rename`; an untouched automatic name stays automatic too.
                    if let Some(i) = self.index_of(id) {
                        let session = &self.sessions.items()[i];
                        if session.name.is_some() || *text != opened_with {
                            self.rename_at(i, text, cx);
                        }
                    }
                }
                // Above.
                Renaming::Agent(_) => {}
            }
        }
        self.focus_active(window, cx);
        cx.notify();
    }

    /// The rename box for `what`, holding `text`, focused; any other box closes first.
    fn open_rename_box(
        &mut self,
        what: Renaming,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_overlay();
        let opened_with = text.clone();
        // The old name selected, so typing replaces it.
        let input = cx.new(|cx| {
            let mut input = NameInput::new(text, window, cx);
            input.select_all();
            if let Renaming::Agent(_) = what {
                input.filtered(fuxx_calls::handle::typed);
            }
            input
        });
        cx.subscribe_in(&input, window, Self::on_name_event)
            .detach();
        input.focus_handle(cx).focus(window, cx);
        self.overlay.open(RenameBox {
            what,
            input,
            opened_with,
        });
        cx.notify();
    }
}

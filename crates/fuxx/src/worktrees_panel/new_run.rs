//! The new worktree form at work: opened and closed, what it offers read off the UI thread, git's work begun there, and
//! what opens in the worktree once it is there.
//!
//! Must not: draw, or make a worktree but through `fuxx_git::worktrees::make`.

use std::path::PathBuf;

use fuxx_git::run::find_git;
use fuxx_git::worktrees::{BadName, Home, Made, NotMade, Offer, home_of, make, offer};
use fuxx_ui::components::name_input::{NameInput, NameInputEvent};
use fuxx_workspace::model::PaneId;
use fuxx_workspace::overlay::Refocus;
use gpui::{App, AppContext, AsyncApp, Context, Focusable, Window};

use super::KEY;
use super::making::{Attempt, Making};
use super::new::{Form, Menu, NameBox, Opens, Said, words};
use crate::workspace::Workspace;
use crate::workspace_agent::ask_agent;

/// The new worktree, and what its tabs' group goes by.
type There = (Made, Option<Home>);

impl Workspace {
    /// The +: opens the form, or closes it; nothing while one is made.
    pub(super) fn toggle_new_worktree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.panels.worktrees.being_made().is_some() {
            return;
        }
        if self.panels.worktrees.form_shown().is_some() {
            self.close_new_worktree(window, cx);
        } else if self.open_new_worktree(window, cx) {
            self.look_for_agents(cx);
            self.read_offer(cx);
        }
    }

    /// The form for the project shown, empty, with the keyboard in Name. Whether there is one now.
    pub(super) fn open_new_worktree(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(project) = self.panels.worktrees.makes_in() else {
            return false;
        };
        let mut form = Form::new(project.to_path_buf());
        let input = cx.new(|cx| {
            let mut input = NameInput::new(String::new(), window, cx);
            input.bare();
            input
        });
        let events = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
            // The box says Cancel when it loses the keyboard too: the form stays then.
            let focused = input.focus_handle(cx).is_focused(window);
            match event {
                NameInputEvent::Confirm(_) => this.create_worktree(window, cx),
                NameInputEvent::Cancel if focused => this.escape_new_worktree(window, cx),
                NameInputEvent::Cancel => {}
            }
        });
        let typed = cx.observe(&input, |this, input, cx| {
            let name = input.read(cx).text().trim().to_string();
            if let Some(form) = this
                .panels
                .worktrees
                .form
                .as_mut()
                .filter(|f| f.name != name)
            {
                form.name = name;
                form.said = None;
                cx.notify();
            }
        });
        input.focus_handle(cx).focus(window, cx);
        form.input = Some(NameBox {
            input,
            _events: [events, typed],
        });
        self.panels.worktrees.question = None;
        self.panels.worktrees.form = Some(form);
        cx.notify();
        true
    }

    /// The form goes; the keyboard goes back to the focused tab.
    pub(super) fn close_new_worktree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.panels.worktrees.form = None;
        self.focus_active(window, cx);
        cx.notify();
    }

    fn escape_new_worktree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = self.panels.worktrees.form.as_mut();
        if form.is_some_and(Form::escape) {
            self.close_new_worktree(window, cx);
        }
        cx.notify();
    }

    /// Whether the keyboard is in the form.
    pub(super) fn new_worktree_has_keys(&self, window: &Window, cx: &App) -> bool {
        let form = self.panels.worktrees.form_shown();
        let input = form.and_then(|f| f.input.as_ref());
        input.is_some_and(|n| n.input.focus_handle(cx).is_focused(window))
    }

    /// Unfolds one of the form's lists, or none.
    pub(super) fn unfold_new_worktree(&mut self, menu: Option<Menu>, cx: &mut Context<Self>) {
        if let Some(form) = &mut self.panels.worktrees.form {
            form.menu = menu;
        }
        cx.notify();
    }

    pub(super) fn pick_start(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(form) = &mut self.panels.worktrees.form {
            form.from = at;
        }
        self.unfold_new_worktree(None, cx);
    }

    pub(super) fn pick_opens(&mut self, opens: Opens, cx: &mut Context<Self>) {
        if let Some(form) = &mut self.panels.worktrees.form {
            form.picked = Some(opens);
        }
        self.unfold_new_worktree(None, cx);
    }

    /// Create, or Enter in Name.
    pub(super) fn create_worktree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let agents = self.agent_rows(cx);
        let last = ask_agent(None, self.agents.last_provider());
        let panel = &mut self.panels.worktrees;
        let Some(form) = panel.form_shown().filter(|f| !f.making) else {
            return;
        };
        if form.name.is_empty() {
            let no = words(&NotMade::Name(BadName::Empty), "");
            self.say_of_name(no, window, cx);
            return;
        }
        let opens = form.opens(&agents, last);
        let Some(attempt) = panel.attempt() else {
            return;
        };
        let pane = self.model.focused_pane();
        // Name's box is gone while git is at it.
        self.focus_active(window, cx);
        Making::begin(attempt.at.clone(), cx);
        cx.notify();

        let asked = attempt.clone();
        let made = cx.background_spawn(async move {
            let git = find_git().ok_or_else(|| NotMade::Git("git isn't installed".into()))?;
            let made = make(&git, &asked.project, &asked.name, &asked.from)?;
            let home = home_of(&made.at.path);
            Ok((made, home))
        });
        cx.spawn_in(window, async move |this, cx| {
            let made = made.await;
            // For the other windows too, should this one be gone.
            AsyncApp::update(cx, |cx| Making::end(&attempt.at, cx));
            let over = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.worktree_over(&attempt, made, opens, pane, window, cx)
            };
            this.update_in(cx, over).ok();
        })
        .detach();
    }

    /// git is done with `attempt`.
    pub(super) fn worktree_over(
        &mut self,
        attempt: &Attempt,
        made: Result<There, NotMade>,
        opens: Opens,
        pane: Option<PaneId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match made {
            Err(no) => self.say_of_name(words(&no, &attempt.name), window, cx),
            Ok((made, home)) => {
                let path = made.at.path.clone();
                let show = opens == Opens::Nothing;
                (self.panels.worktrees).made(&attempt.project, &attempt.name, &made, show);
                self.open_made(opens, path, home, pane, window, cx);
            }
        }
        if self.right_panel_works(KEY, cx) {
            self.refresh_worktrees(cx);
        }
        cx.notify();
    }

    /// Says why there is none, in the form; a bad name under Name, which has the keyboard again.
    fn say_of_name(&mut self, no: Said, window: &mut Window, cx: &mut Context<Self>) {
        let line = match no {
            Said::Name(line) if self.panels.worktrees.being_made().is_none() => Some(line),
            no => self.panels.worktrees.not_made(no),
        };
        let form = self.panels.worktrees.form.as_ref();
        let input = form.and_then(|f| Some(f.input.as_ref()?.input.clone()));
        let (Some(line), Some(input)) = (line, input) else {
            return;
        };
        input.update(cx, |input, cx| input.refuse(line, cx));
        let side = &self.right_sidebar;
        let seen =
            !side.hidden && side.panel == KEY && self.panels.worktrees.form_shown().is_some();
        let kept = self.overlay.keeps_keyboard(Refocus::Any, window, cx);
        if seen && kept.is_none() {
            input.focus_handle(cx).focus(window, cx);
        }
    }

    /// Opens what was asked for in the worktree at `path`: in `pane`, else, that one closed, the focused one.
    fn open_made(
        &mut self,
        opens: Opens,
        path: PathBuf,
        home: Option<Home>,
        pane: Option<PaneId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if opens == Opens::Nothing {
            // The section it unfolded.
            self.save_soon(cx);
            return;
        }
        if pane.is_some_and(|pane| self.model.focus_pane(pane)) {
            self.sync();
        }
        let Some(pane) = self.model.focused_pane() else {
            return;
        };
        self.focus_active(window, cx);
        // Right before its tab, which else starts in a group of its own: `sync` forgets those of folders without one.
        self.learn_homes(home.map(|home| (path.clone(), home)).into_iter().collect());
        match opens {
            Opens::Agent(n) => self.new_preset_tab(pane, n, false, Some(path), window, cx),
            Opens::Terminal => self.terminal_in_worktree(path, window, cx),
            Opens::Nothing => {}
        }
    }

    /// Reads the branches and the files to copy for the form.
    fn read_offer(&mut self, cx: &mut Context<Self>) {
        let Some(form) = &self.panels.worktrees.form else {
            return;
        };
        let project = form.project.clone();
        let home = project.clone();
        let read = cx.background_spawn(async move { offer(&find_git()?, &home) });
        cx.spawn(async move |this, cx| {
            let offer = read.await;
            let come = |this: &mut Self, cx: &mut Context<Self>| {
                let form = this.panels.worktrees.form.as_mut();
                if let Some(form) = form.filter(|f| f.project == project) {
                    form.offered(offer);
                    cx.notify();
                }
            };
            this.update(cx, come).ok();
        })
        .detach();
    }
}

impl Form {
    /// What it offers came; none: git gave no answer.
    pub(super) fn offered(&mut self, offer: Option<Offer>) {
        if offer.is_none() {
            self.said = Some(("git gave no answer".into(), None));
        }
        self.offer = offer;
    }
}

//! The new worktree form at work: opened and closed, what it offers read off the UI thread.
//!
//! Must not: draw, or make a worktree but through `fuxx_git::worktrees::make`.

use fuxx_git::run::find_git;
use fuxx_git::worktrees::{Offer, offer};
use fuxx_ui::components::name_input::{NameInput, NameInputEvent};
use gpui::{App, AppContext, Context, Focusable, Window};

use super::new::{Form, Menu, NameBox, Opens};
use crate::workspace::Workspace;

impl Workspace {
    /// The +: opens the form, or closes it.
    pub(super) fn toggle_new_worktree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
            if matches!(event, NameInputEvent::Cancel) && focused {
                this.escape_new_worktree(window, cx);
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

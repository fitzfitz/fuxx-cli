//! The UI screenshots' new worktree form (M11bn): nothing here is read from this Mac.
//!
//! Must not: be reached without the `ui-shots` feature.

use std::path::Path;

use fuxx_git::worktrees::{NotMade, Offer, Start};
use fuxx_ui::components::cursor_prefs::CursorPrefs;
use gpui::{App, Context, Window};

use super::new::{Menu, Said, words};
use crate::workspace::Workspace;
use crate::worktrees::choices;

/// How far the new worktree form is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Named,
    /// Its name is taken.
    Taken,
    /// From's list unfolded.
    From,
    Creating,
    /// git failed, and something is left.
    Failed,
}

impl Workspace {
    pub(super) fn new_for_shots(
        &mut self,
        stage: Stage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A caret that stands still: how long a picture takes says nothing of the form.
        let mut cursor = CursorPrefs::get(cx);
        cursor.glow = false;
        cx.set_global(cursor);
        self.open_new_worktree(window, cx);
        let Some(form) = self.panels.worktrees.form_shown_mut() else {
            return;
        };
        form.name = "fix-login-flash".into();
        form.offered(Some(offer_for_shots(&form.project)));
        if stage == Stage::Failed {
            let left = form.project.join(".fuxx/worktrees/fix-login-flash");
            let no = NotMade::Left {
                path: Some(left),
                why: "fatal: q.txt: smudge filter lfs failed".into(),
            };
            if let Said::Form { line, left } = words(&no, &form.name) {
                form.said = Some((line, left));
            }
        }
        form.making = stage == Stage::Creating;
        form.menu = (stage == Stage::From).then_some(Menu::From);
        let (name, input) = (
            form.name.clone(),
            form.input.as_ref().map(|n| n.input.clone()),
        );
        if let Some(input) = input {
            input.update(cx, |input, cx| {
                input.set_text(name);
                if stage == Stage::Taken {
                    input.refuse("A branch has this name", cx);
                }
            });
        }
    }

    /// Asks for the worktree `name` with `open` (as Open lists it) in it, as Create does.
    pub(crate) fn create_for_shots(
        &mut self,
        name: &str,
        open: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let offered = choices(&self.agent_rows(cx));
        let opens = offered.into_iter().find(|(_, label)| label == open);
        let form = self.panels.worktrees.form_shown_mut().expect("the form");
        form.name = name.into();
        form.picked = Some(opens.expect("offered").0);
        self.create_worktree(window, cx);
    }

    /// git gave the form no answer about its branches.
    pub(crate) fn silent_for_shots(&mut self) {
        let form = self.panels.worktrees.form_shown_mut();
        form.expect("the form").offered(None);
    }

    /// The one being made.
    pub(crate) fn being_made_for_shots(&self) -> Option<&str> {
        self.panels.worktrees.being_made()
    }

    /// What is refused under the form's name, and whether the keyboard is there.
    pub(crate) fn refused_for_shots(&self, window: &Window, cx: &App) -> Option<(String, bool)> {
        let form = self.panels.worktrees.form_shown()?;
        let why = form.input.as_ref()?.input.read(cx).refused()?.to_string();
        Some((why, self.new_worktree_has_keys(window, cx)))
    }

    /// The form as it stands: its name, and the list unfolded; none: no form.
    pub(crate) fn form_for_shots(&self) -> Option<(String, bool)> {
        let form = self.panels.worktrees.form_shown()?;
        Some((form.name.clone(), form.menu.is_some()))
    }
}

fn offer_for_shots(main: &Path) -> Offer {
    let local = ["master", "browser1-point-box-ask", "usage-chart"];
    let start = |name: &str| Start {
        name: name.into(),
        full: format!("refs/heads/{name}"),
    };
    Offer {
        main: main.to_path_buf(),
        starts: local.into_iter().map(start).collect(),
        copies: vec![".env".into(), ".env.local".into()],
    }
}

//! The UI screenshots' new worktree form (M11bn): nothing here is read from this Mac.
//!
//! Must not: be reached without the `ui-shots` feature.

use std::path::Path;

use fuxx_git::worktrees::{NotMade, Offer, Start};
use gpui::{Context, Window};

use super::new::{Menu, Said, words};
use crate::workspace::Workspace;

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
        self.open_new_worktree(window, cx);
        let Some(form) = &mut self.panels.worktrees.form else {
            return;
        };
        form.name = "fix-login-flash".into();
        form.offered(Some(offer_for_shots(&form.project)));
        if stage == Stage::Failed {
            let left = form.project.join(".fuxx/worktrees/fix-login-flash");
            let no = NotMade::Left {
                path: left,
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

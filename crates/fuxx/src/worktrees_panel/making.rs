//! One worktree being made: what Create asks for, and what the panel keeps while git is at it and once it is over
//! (`new_run` runs it).
//!
//! Must not: run git, open a tab, or draw.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use fuxx_git::worktrees::{FOLDER, Listed, Lock, Made, Offer};
use gpui::{App, Global};

use super::delete::{Question, Words};
use super::new::{Form, Said, some_of};
use super::seats::{Held, Placement};
use super::{Whole, WorktreesPanel};

/// Worktrees being made, whichever window makes them: no row, never deleted. git lists one while it still fills it. Twice
/// where two windows were asked for the same one.
#[derive(Clone, Debug, Default)]
pub(super) struct Making(Vec<PathBuf>);

impl Global for Making {}

impl Making {
    /// Those of now.
    pub(super) fn now(cx: &App) -> Making {
        cx.try_global::<Making>().cloned().unwrap_or_default()
    }

    pub(super) fn begin(at: PathBuf, cx: &mut App) {
        cx.default_global::<Making>().0.push(at);
    }

    pub(super) fn end(at: &Path, cx: &mut App) {
        let all = &mut cx.default_global::<Making>().0;
        if let Some(i) = all.iter().position(|p| p == at) {
            all.swap_remove(i);
        }
    }

    /// `listed` without them, `real` being a path as the disk has it. The main folder always stays.
    pub(super) fn leave_out(
        &self,
        mut listed: Vec<Listed>,
        real: &dyn Fn(&Path) -> PathBuf,
    ) -> Vec<Listed> {
        let made: HashSet<PathBuf> = self.0.iter().map(|at| real(at)).collect();
        listed.retain(|l| l.main || made.is_empty() || !made.contains(&real(&l.path)));
        listed
    }
}

/// What Create asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Attempt {
    /// `Known::home`.
    pub project: PathBuf,
    /// The folder git is asked in.
    pub main: PathBuf,
    pub name: String,
    /// The whole ref it starts at.
    pub from: String,
    /// The folder it will be.
    pub at: PathBuf,
}

impl WorktreesPanel {
    /// The one git is at, whichever project it is for; this window makes no other meanwhile.
    pub(super) fn being_made(&self) -> Option<&str> {
        let form = self.forms.iter().find(|f| f.making)?;
        Some(&form.name)
    }

    /// Whether Create can be clicked.
    pub(super) fn can_create(&self) -> bool {
        self.being_made().is_none() && self.form_shown().is_some_and(Form::ready)
    }

    /// Create: the form waits for git from now on. None: not filled in, or git is at it already.
    pub(super) fn attempt(&mut self) -> Option<Attempt> {
        if !self.can_create() {
            return None;
        }
        let form = self.form_shown_mut()?;
        let Offer { main, starts, .. } = form.offer.as_ref()?;
        // Without a branch: git says there is no commit, or takes what a main folder off any branch has.
        let from = starts.get(form.from).map_or("HEAD", |s| &s.full);
        let attempt = Attempt {
            project: form.project.clone(),
            main: form.main.clone(),
            name: form.name.clone(),
            from: from.to_string(),
            at: main.join(FOLDER).join(&form.name),
        };
        form.making = true;
        form.menu = None;
        form.said = None;
        self.read_anew();
        Some(attempt)
    }

    /// It came to nothing: `project`'s form has the word again, wherever you are by now. What goes under its name, if
    /// anything.
    pub(super) fn not_made(&mut self, project: &Path, said: Said) -> Option<String> {
        let form = self.form_of(project)?;
        let tried = std::mem::take(&mut form.making);
        let line = match said {
            Said::Name(line) => Some(line),
            Said::Form { line, left } => {
                form.said = Some((line, left));
                None
            }
        };
        if tried {
            self.read_anew();
        }
        line
    }

    /// `name` is there: its row at once, for a tab in it is still in this project. `show`: open it, its section
    /// unfolded. What git complained of all the same, or what wasn't copied, is said once `project` is shown.
    pub(super) fn made(&mut self, project: &Path, name: &str, made: &Made, show: bool) {
        self.forms.retain(|f| f.project != project);
        self.read_anew();
        let shown = self.project.as_deref() == Some(project);
        if let Some(known) = self.known.as_mut().filter(|_| shown) {
            known.listed.push(made.at.clone());
            known.places.push(Placement {
                held: Held::Free,
                lock: Lock::None,
            });
            if show {
                self.show_row(&made.at.path, Whole::default());
            }
        }
        let git = made.said.iter().map(|line| format!("git said: {line}"));
        let left = (!made.left_out.is_empty()).then(|| some_of(&made.left_out));
        let left = left.map(|files| format!("Not copied: {files}"));
        let body: Vec<String> = git.chain(left).collect();
        if body.is_empty() {
            return;
        }
        let notice = Question::Refused {
            words: Words {
                title: format!("{name} was made"),
                body: body.join("\n"),
                way: None,
            },
            left: None,
        };
        if shown {
            self.question = Some(notice);
        } else {
            self.untold = Some((project.to_path_buf(), notice));
        }
    }
}

#[cfg(test)]
#[path = "making_tests.rs"]
mod tests;

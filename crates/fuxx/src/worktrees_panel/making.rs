//! One worktree being made: what Create asks for, and what the panel keeps while git is at it and once it is over
//! (`new_run` runs it).
//!
//! Must not: run git, open a tab, or draw.

use std::path::{Path, PathBuf};

use fuxx_git::worktrees::{FOLDER, Made, NotMade, Offer};

use super::delete::{Question, Words};
use super::new::{Form, Said, some_of, words};
use super::{Whole, WorktreesPanel};
use crate::worktrees::Placement;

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
    /// The one git is at, whichever project and whoever it is for; this window makes no other meanwhile.
    pub(super) fn being_made(&self) -> Option<&str> {
        let form = self.forms.iter().find(|f| f.making);
        form.map(|f| f.name.as_str()).or(self.job.as_deref())
    }

    /// The branch popup makes one for `branch`. Whether it may: not while another is being made.
    pub(crate) fn begin_job(&mut self, branch: &str) -> bool {
        if self.being_made().is_some() {
            return false;
        }
        self.job = Some(branch.to_string());
        self.read_anew();
        true
    }

    /// The popup's job is over: `made`, or `no`, which is said here unless the popup says it (`told`).
    pub(crate) fn end_job(
        &mut self,
        project: &Path,
        name: &str,
        over: Result<&Made, &NotMade>,
        told: bool,
    ) {
        self.job = None;
        match over {
            Ok(made) => self.arrived(project, name, made, false),
            Err(no) => {
                self.read_anew();
                if !told {
                    let title = format!("{name} has no worktree");
                    self.notice(project, title, words(no, name).line());
                }
            }
        }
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
        self.arrived(project, name, made, show);
    }

    /// `made`, whoever asked for it: `project`'s form stays as it is.
    fn arrived(&mut self, project: &Path, name: &str, made: &Made, show: bool) {
        self.read_anew();
        let shown = self.project.as_deref() == Some(project);
        if let Some(known) = self.known.as_mut().filter(|_| shown) {
            known.listed.push(made.at.clone());
            known.places.push(Placement::free());
            if show {
                self.show_row(&made.at.path, Whole::default());
            }
        }
        let git = made.said.iter().map(|line| format!("git said: {line}"));
        let left = (!made.left_out.is_empty()).then(|| some_of(&made.left_out));
        let left = left.map(|files| format!("Not copied: {files}"));
        let body: Vec<String> = git.chain(left).collect();
        if !body.is_empty() {
            self.notice(project, format!("{name} was made"), body.join("\n"));
        }
    }

    /// Says it under `project`'s list: now, or once that is shown.
    fn notice(&mut self, project: &Path, title: String, body: String) {
        let words = Words {
            title,
            body,
            way: None,
        };
        let notice = Question::Refused { words, left: None };
        if self.project.as_deref() == Some(project) {
            self.question = Some(notice);
        } else {
            self.untold = Some((project.to_path_buf(), notice));
        }
    }
}

#[cfg(test)]
#[path = "making_tests.rs"]
mod tests;

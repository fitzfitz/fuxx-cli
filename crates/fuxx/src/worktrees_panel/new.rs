//! The new worktree form: what it holds between frames, what it offers and its words (`new_view` draws it, `new_run`
//! reads and makes).
//!
//! Must not: ask git or the disk, or draw.

use std::path::{Path, PathBuf};

use fuxx_git::worktrees::{BadName, FOLDER, NotMade, Offer};
use fuxx_ui::components::name_input::NameInput;
use gpui::{Entity, Subscription};

use super::WorktreesPanel;
use crate::new_tab_menu::AgentRow;

/// What opens in the new worktree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Opens {
    /// The agent of this preset.
    Agent(usize),
    Terminal,
    Nothing,
}

/// One of the form's lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Menu {
    From,
    Open,
}

/// Why there is no worktree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Said {
    /// Under the name.
    Name(String),
    /// In the form; `left`: what couldn't be taken back.
    Form { line: String, left: Option<PathBuf> },
}

/// The box the name is typed in, with what listens to it.
pub(super) struct NameBox {
    pub input: Entity<NameInput>,
    pub _events: [Subscription; 2],
}

pub(super) struct Form {
    /// The project it is for (`Known::home`).
    pub project: PathBuf,
    /// Its main folder, where git is asked: its home may be git's own folder, elsewhere.
    pub main: PathBuf,
    /// The name as typed so far.
    pub name: String,
    /// None in the tests.
    pub input: Option<NameBox>,
    /// The branches and the files to copy; none: not read yet.
    pub offer: Option<Offer>,
    /// git gave no answer about them.
    pub unread: bool,
    /// The one of `Offer::starts` it starts from.
    pub from: usize,
    /// What you chose to open; none: as it comes (`first_choice`).
    pub picked: Option<Opens>,
    /// The list that is unfolded.
    pub menu: Option<Menu>,
    /// git is at it.
    pub making: bool,
    /// What went wrong, but for the name (the box says that).
    pub said: Option<(String, Option<PathBuf>)>,
}

impl Form {
    pub(super) fn new(project: PathBuf, main: PathBuf) -> Form {
        Form {
            project,
            main,
            name: String::new(),
            input: None,
            offer: None,
            unread: false,
            from: 0,
            picked: None,
            menu: None,
            making: false,
            said: None,
        }
    }

    /// Whether Create has all it needs, if only to read again.
    pub(super) fn ready(&self) -> bool {
        let read = self.offer.is_some() || self.unread;
        !self.making && !self.name.is_empty() && read
    }

    /// `name` is typed: what was said is about another one. Whether it is new.
    pub(super) fn typed(&mut self, name: String) -> bool {
        if self.name == name {
            return false;
        }
        self.name = name;
        self.said = None;
        true
    }

    /// What it offers came; none: git gave no answer.
    pub(super) fn offered(&mut self, offer: Option<Offer>) {
        self.unread = offer.is_none();
        self.offer = offer;
    }

    /// Create, where git gave no answer: whether to ask it again.
    pub(super) fn reads_again(&mut self) -> bool {
        std::mem::take(&mut self.unread)
    }

    /// What went wrong, in words.
    pub(super) fn says(&self) -> Option<&str> {
        let said = self.said.as_ref().map(|(line, _)| line.as_str());
        said.or(self.unread.then_some("git gave no answer"))
    }

    /// What it opens as it stands; `last`: the agent used last.
    pub(super) fn opens(&self, agents: &[AgentRow], last: &str) -> Opens {
        let there = |o: &Opens| choices(agents).iter().any(|(c, _)| c == o);
        let picked = self.picked.filter(there);
        picked.unwrap_or_else(|| first_choice(agents, last))
    }

    /// Escape: an open list closes, else the form is to close, but not while git is at it.
    pub(super) fn escape(&mut self) -> bool {
        self.menu.take().is_none() && !self.making
    }
}

impl WorktreesPanel {
    /// The main folder a new worktree would go in; none: not listed yet, or there is none (bare).
    pub(super) fn makes_in(&self) -> Option<&Path> {
        let main = self.listed().find(|l| l.main)?;
        Some(&main.path)
    }

    /// The form of the project shown.
    pub(super) fn form_shown(&self) -> Option<&Form> {
        let project = self.project.as_ref()?;
        self.forms.iter().find(|f| f.project == *project)
    }

    pub(super) fn form_shown_mut(&mut self) -> Option<&mut Form> {
        let project = self.project.clone()?;
        self.form_of(&project)
    }

    pub(super) fn form_of(&mut self, project: &Path) -> Option<&mut Form> {
        self.forms.iter_mut().find(|f| f.project == project)
    }

    /// The form of the project shown goes.
    pub(super) fn close_form(&mut self) {
        let shown = self.project.as_ref();
        self.forms.retain(|f| Some(&f.project) != shown);
    }
}

/// What Open offers: the agents you have, in the presets' order, then a terminal, then nothing.
pub(super) fn choices(agents: &[AgentRow]) -> Vec<(Opens, String)> {
    let there = agents.iter().filter(|a| a.enabled());
    let mut all: Vec<_> = there
        .map(|a| (Opens::Agent(a.preset), a.name.clone()))
        .collect();
    all.push((Opens::Terminal, "Terminal".into()));
    all.push((Opens::Nothing, "Nothing".into()));
    all
}

/// The agent `last` (used last), else the first you have, else a terminal.
pub(super) fn first_choice(agents: &[AgentRow], last: &str) -> Opens {
    let mut there = agents.iter().filter(|a| a.enabled());
    let used = there.clone().find(|a| a.provider == Some(last));
    used.or_else(|| there.next())
        .map_or(Opens::Terminal, |a| Opens::Agent(a.preset))
}

/// Where it goes, and what is copied into it.
pub(super) fn hint(name: &str, copies: &[PathBuf]) -> String {
    let name = if name.is_empty() { "\u{2026}" } else { name };
    let goes = format!("Goes in {FOLDER}/{name}, on a new branch of the same name.");
    if copies.is_empty() {
        return goes;
    }
    format!("{goes} Copies {} (.worktreeinclude).", some_of(copies))
}

/// `files` in words, two of them by name; not for none.
pub(super) fn some_of(files: &[PathBuf]) -> String {
    match files {
        [] => String::new(),
        [a] => a.display().to_string(),
        [a, b] => format!("{} and {}", a.display(), b.display()),
        [a, b, more @ ..] => format!("{}, {} and {} more", a.display(), b.display(), more.len()),
    }
}

/// Why `name` wasn't made.
pub(super) fn words(no: &NotMade, name: &str) -> Said {
    let form = |line: String| Said::Form { line, left: None };
    match no {
        NotMade::Name(bad) => Said::Name(match bad {
            BadName::Empty => "Type a name".into(),
            BadName::Refused => "git doesn't take this name".into(),
            BadName::Branch => "A branch has this name".into(),
            BadName::Beside(other) => format!("Branch {other} is in the way"),
            BadName::Folder => format!("{FOLDER}/{name} is there already"),
            BadName::Inside(other) => format!("{other} is a worktree: this would go inside it"),
        }),
        NotMade::NoCommit => {
            form("Commit something first: a worktree starts from a commit.".into())
        }
        NotMade::Git(line) => form(format!("{line}\nNothing was made.")),
        NotMade::Copy { file, why } => form(format!(
            "{} couldn't be copied: {why}. Nothing was made.",
            file.display()
        )),
        NotMade::Left { path, why } => {
            let rest = path.as_ref().map_or_else(
                || format!(": branch {name} is still there."),
                |path| format!(". What is left is in {}.", path.display()),
            );
            Said::Form {
                line: format!("{why}\nNot all of it could be taken back{rest}"),
                left: path.clone(),
            }
        }
    }
}

#[cfg(test)]
#[path = "new_tests.rs"]
mod tests;

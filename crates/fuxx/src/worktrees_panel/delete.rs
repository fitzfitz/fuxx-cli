//! Asking before a worktree goes, in words; which ones Clean up takes; and the deletes under way, one at a time
//! (`delete_run` runs them, `question_view` draws the question).
//!
//! Must not: run git, or let anything go that `judge` blocks.

use std::path::{Path, PathBuf};

use fuxx_base::temp_files::model::size_label;
use fuxx_git::worktrees::{Block, Branch, Listed, Lock, Refused, Verdict};
use fuxx_term::status::Status;

use super::WorktreesPanel;
use super::rows::{Known, Row, Section, count, name};
use crate::worktrees::Held;

/// What a question says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Words {
    pub title: String,
    /// A line each.
    pub body: String,
    pub way: Option<Way>,
}

/// What helps with what stands in the way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// Show the changes.
    Changes,
    /// Go to tab.
    Tab,
    /// Show in Finder.
    Finder,
}

/// What stands under the list, one at a time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Question {
    /// `asked`: the worktree as it was when the question was made. `go`: Delete is offered; else something stands in
    /// the way.
    Delete {
        asked: Listed,
        /// What it says of the branch.
        said: Branch,
        words: Words,
        go: bool,
    },
    CleanUp {
        at: Vec<Listed>,
        kept: usize,
    },
    /// What a delete left, and why.
    Refused {
        words: Words,
        /// The folder that is left of one half deleted.
        left: Option<PathBuf>,
    },
}

/// A worktree on its way out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Job {
    /// The folder git is asked in (`Known::home`).
    pub project: PathBuf,
    pub asked: Listed,
    /// What the question said of its branch. Clean up's says nothing of any: they may all go.
    pub said: Branch,
    /// Clean up's: what it leaves is said once at the end.
    pub many: bool,
}

/// `row`'s question; `asked`: the worktree it is.
pub(super) fn question(
    asked: Listed,
    row: &Row,
    base: Option<&str>,
    size: Option<u64>,
) -> Question {
    let said = match &row.verdict {
        Verdict::Goes { branch, .. } => *branch,
        Verdict::Blocked(_) => Branch::Kept,
    };
    let (words, go) = match &row.verdict {
        Verdict::Blocked(block) => (blocked(&row.name, block), false),
        Verdict::Goes { branch, .. } => {
            let size = size.map_or(String::new(), |n| format!(" ({})", size_label(n)));
            let base = base.unwrap_or_default();
            let folder =
                format!("The folder goes{size}, with files git ignores such as target and .env.");
            let branch = match branch {
                Branch::Goes => format!(" Its branch goes too: {base} has all of it."),
                Branch::Stays(n) => {
                    let commits = count(*n as usize, "commit");
                    format!(" Its branch stays: it has {commits} {base} doesn't.")
                }
                Branch::Kept => " Its branch stays.".into(),
                Branch::None => String::new(),
            };
            let last = row.last.as_ref().map(|last| format!("{last}\n"));
            let words = Words {
                title: format!("Delete {}?", row.name),
                body: last.unwrap_or_default() + &folder + &branch,
                way: None,
            };
            (words, true)
        }
    };
    Question::Delete {
        asked,
        said,
        words,
        go,
    }
}

/// Why `name` stays.
fn blocked(name: &str, block: &Block) -> Words {
    const NOWHERE: &str = "fuxx never deletes work that is nowhere else.";
    let (title, body, way) = match block {
        Block::Files(n) => {
            let them = if *n == 1 { "it" } else { "them" };
            (
                format!("has {} not committed", count(*n, "file")),
                format!("Commit or revert {them} first. {NOWHERE}"),
                Some(Way::Changes),
            )
        }
        Block::Used => (
            "is in use".into(),
            "A tab works there. Close it first.".into(),
            Some(Way::Tab),
        ),
        Block::Locked(reason) => {
            let says = match reason.trim() {
                "" => "It has a lock with no reason given.".to_string(),
                reason => format!("Its lock says \u{201c}{reason}\u{201d}."),
            };
            let body = format!("{says} fuxx only opens a lock whose program is gone.");
            ("is locked".into(), body, None)
        }
        Block::Orphans => (
            "has commits no branch has".into(),
            format!("Make a branch of them first. {NOWHERE}"),
            None,
        ),
        Block::Inside(n) => {
            let (title, body) = match n {
                1 => (
                    "has a worktree inside it".into(),
                    "It would go too, with its work. Delete that one first.",
                ),
                n => (
                    format!("has {n} worktrees inside it"),
                    "They would go too, with their work. Delete those first.",
                ),
            };
            (title, body.into(), None)
        }
        Block::Paused(what) => (
            format!("is in the middle of {what}"),
            format!("Finish or abort it first. {NOWHERE}"),
            None,
        ),
        Block::Hidden(n) => {
            let they = if *n == 1 { "it" } else { "they" };
            (
                format!("has {} git was told to overlook", count(*n, "file")),
                format!("git doesn't say whether {they} changed. {NOWHERE}"),
                None,
            )
        }
        Block::Unread => (
            "can't be read".into(),
            "git hasn't said what it holds, so it stays.".into(),
            None,
        ),
        Block::Main => (
            "is the main folder".into(),
            "The project itself is there.".into(),
            None,
        ),
    };
    Words {
        title: format!("{name} {title}"),
        body,
        way,
    }
}

/// Whether Clean up takes `row`: nothing to lose, no tab there or last at work there, and not on its way out yet.
pub(super) fn cleanable(row: &Row) -> bool {
    !row.deleting && row.seats.is_empty() && row.verdict.nothing_to_lose()
}

/// What Clean up would take of `listed`, as `sections` shows them. None: nothing.
pub(super) fn clean_up(sections: &[Section], listed: &[Listed]) -> Option<Question> {
    let rows = sections.iter().flat_map(|s| &s.rows);
    let linked = rows.filter(|r| !r.main && !r.deleting);
    let (at, kept): (Vec<&Row>, Vec<&Row>) = linked.partition(|r| cleanable(r));
    let asked = |row: &&Row| listed.iter().find(|l| l.path == row.path).cloned();
    let at: Vec<Listed> = at.iter().filter_map(asked).collect();
    (!at.is_empty()).then_some(Question::CleanUp {
        at,
        kept: kept.len(),
    })
}

/// Clean up's question for `n`, and what it says of the `kept`.
pub(super) fn clean_up_words(n: usize, kept: usize) -> (String, Option<String>) {
    let their = if kept == 1 { "its" } else { "their" };
    (
        format!("Clean up {}?", count(n, "worktree")),
        (kept > 0).then(|| format!("Kept: {kept} in use or with work of {their} own.")),
    )
}

/// Whether a tab is in the way in `at`, and what its lock is worth, as `now` was just seen; one it doesn't know is taken
/// for used. `many`: Clean up's, for which one whose agent worked there last is in the way too.
pub(super) fn live(now: &Known, at: &Listed, many: bool) -> (bool, Lock) {
    let place = now.listed.iter().position(|l| l.path == at.path);
    match place.and_then(|i| now.places.get(i)) {
        Some(place) => {
            let status = |n: usize| now.seats.get(n).map_or(Status::Working, |s| s.status);
            let there = matches!(place.held, Held::Fuxx(_));
            let busy = place.busy(|n| Some(status(n)));
            (busy || (many && there), place.lock.clone())
        }
        None => (true, Lock::None),
    }
}

impl WorktreesPanel {
    /// Asks about `row`, as it is now.
    pub(super) fn ask(&mut self, row: &Row) {
        let Some(known) = &self.known else {
            return;
        };
        let Some(asked) = known.listed.iter().find(|l| l.path == row.path) else {
            return;
        };
        let base = known.base.as_ref().map(|b| b.name.as_str());
        let size = self.sizes.get(&row.path).map(|(bytes, _)| *bytes);
        self.question = Some(question(asked.clone(), row, base, size));
        if self.again.as_ref() == Some(&row.path) {
            self.again = None;
        }
    }

    /// The question is answered with its Delete.
    pub(super) fn go(&mut self) {
        match self.question.take() {
            Some(Question::Delete {
                asked,
                said,
                go: true,
                ..
            }) => self.queue([asked], said, false),
            Some(Question::CleanUp { at, .. }) => self.queue(at, Branch::Goes, true),
            other => self.question = other,
        }
    }

    /// Whether `path`, just read, is to be asked about anew; not over another question.
    pub(super) fn asks_again(&self, path: &Path) -> bool {
        self.question.is_none() && self.again.as_deref() == Some(path)
    }

    /// Drops a question about what is no longer listed.
    pub(super) fn settle_question(&mut self) {
        let known = self.known.as_ref();
        let there = |at: &Listed| known.is_some_and(|k| k.listed.iter().any(|l| l.path == at.path));
        let stands = match &mut self.question {
            None | Some(Question::Refused { .. }) => true,
            Some(Question::Delete { asked, .. }) => there(asked),
            Some(Question::CleanUp { at, .. }) => {
                at.retain(there);
                !at.is_empty()
            }
        };
        if !stands {
            self.question = None;
        }
    }

    /// `asked` go one after another; `said`: of their branches. `many`: Clean up's.
    fn queue(&mut self, asked: impl IntoIterator<Item = Listed>, said: Branch, many: bool) {
        let Some(project) = self.project.clone() else {
            return;
        };
        for asked in asked {
            if self.deleting.insert(asked.path.clone()) {
                self.jobs.push_back(Job {
                    project: project.clone(),
                    asked,
                    said,
                    many,
                });
            }
        }
    }

    /// The next one to delete, once the last is over.
    pub(super) fn next_job(&mut self) -> Option<Job> {
        if self.at_work {
            return None;
        }
        let job = self.jobs.pop_front()?;
        self.at_work = true;
        Some(job)
    }

    /// `job` is over: its row goes, or what kept it is said. The list is read again at once.
    pub(super) fn ended(&mut self, job: &Job, result: Result<Branch, Refused>) {
        self.at_work = false;
        let path = &job.asked.path;
        self.deleting.remove(path);
        // git lists one half deleted no more.
        let gone = matches!(result, Ok(_) | Err(Refused::Partly(_)));
        if gone {
            self.sizes.remove(path);
        }
        if self.project.as_ref() != Some(&job.project) {
            self.left.clear();
            return;
        }
        // What runs now began before: its answers would bring the row back, or show it as it was.
        self.read_anew();
        if gone {
            self.forget(path);
        }
        let name = name(&job.asked);
        let left = path.display();
        match result {
            Ok(_) => {}
            Err(refused) if job.many => self.left.push(match refused {
                Refused::Blocked(block) => format!("{}.", blocked(&name, &block).title),
                Refused::Changed => format!("{name} changed meanwhile."),
                Refused::Git(line) => format!("{name}: {line}"),
                Refused::Partly(_) => format!("{name} was only partly deleted: {left}"),
            }),
            Err(Refused::Blocked(block)) => {
                self.question = Some(Question::Delete {
                    asked: job.asked.clone(),
                    said: job.said,
                    words: blocked(&name, &block),
                    go: false,
                });
            }
            Err(Refused::Changed) => self.again = Some(path.clone()),
            Err(Refused::Git(line)) => self.refused(format!("{name} wasn't deleted"), line),
            Err(Refused::Partly(line)) => {
                let branch = job
                    .asked
                    .branch
                    .as_ref()
                    .map_or("", |_| " Its branch stays.");
                self.question = Some(Question::Refused {
                    words: Words {
                        title: format!("{name} was only partly deleted"),
                        body: format!("{line}\nWhat is left is in {left}.{branch}"),
                        way: Some(Way::Finder),
                    },
                    left: Some(path.clone()),
                });
            }
        }
        let more = |j: &Job| j.many && j.project == job.project;
        if !self.left.is_empty() && !self.jobs.iter().any(more) {
            let left = std::mem::take(&mut self.left);
            let title = match left.len() {
                1 => "1 worktree stays".into(),
                n => format!("{n} worktrees stay"),
            };
            self.refused(title, left.join("\n"));
        }
        self.settle_question();
    }

    fn refused(&mut self, title: String, body: String) {
        self.question = Some(Question::Refused {
            words: Words {
                title,
                body,
                way: None,
            },
            left: None,
        });
    }

    /// `path` is gone: so is its row, at once.
    fn forget(&mut self, path: &Path) {
        let Some(known) = &mut self.known else {
            return;
        };
        if let Some(i) = known.listed.iter().position(|l| l.path == *path) {
            known.listed.remove(i);
            known.places.remove(i);
        }
        known.holds.remove(path);
        if self.opened(path) {
            self.open = None;
        }
    }
}

#[cfg(test)]
#[path = "delete_tests.rs"]
mod tests;

//! The UI screenshots' projects for the panel (`mockups/worktrees-tab.html`'s): nothing here is read from this Mac.
//!
//! Must not: be reached without the `ui-shots` feature.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use fuxx_git::status::{Change, ChangeList, Counts, Mark};
use fuxx_git::worktrees::{Base, Holds, Line, Listed, Lock, Refused};
use fuxx_term::status::Status;
use fuxx_workspace::model::TabId;
use gpui::{Context, Window, WindowHandle, WindowId};

use super::WorktreesPanel;
use super::new_shots::Stage;
use super::rows::Known;
use crate::restore::SavedFold;
use crate::workspace::Workspace;
use crate::worktrees::Seat;
use crate::worktrees::{Held, Placement};

/// Which project the panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Demo {
    /// Three in use, two not.
    Busy,
    /// The same, listed and not read yet.
    Reading,
    MainOnly,
    LongNames,
    /// Two worktrees agents work in by their steps alone: one at work, one done.
    Worked,
}

/// What is asked, or under way, over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    Nothing,
    /// Delete… of this branch's worktree.
    Delete(&'static str),
    CleanUp,
    /// This branch's worktree is on its way out.
    Deleting(&'static str),
    /// git stopped half way through this branch's worktree.
    Partly(&'static str),
    /// The form for a new one.
    New(Stage),
}

const GB: u64 = 1_000_000_000;

/// One worktree: its branch, who is there (agent, title, status, for how many minutes), when it changed last (days ago),
/// its files (mark, path, added, removed), how many more, its commits, how many it has in all, and its size.
struct One {
    branch: &'static str,
    who: Option<(&'static str, &'static str, Status, u64)>,
    touched: u64,
    files: &'static [(Mark, &'static str, u32, u32)],
    more_files: usize,
    commits: &'static [(&'static str, &'static str)],
    ahead: u32,
    size: u64,
}

const NOTHING: One = One {
    branch: "",
    who: None,
    touched: 0,
    files: &[],
    more_files: 0,
    commits: &[],
    ahead: 0,
    size: 0,
};

const BUSY: [One; 5] = [
    One {
        branch: "browser1-point-box-ask",
        who: Some((
            "claude",
            "Browser 1: point, box and ask",
            Status::Working,
            2,
        )),
        files: &[
            (Mark::Modified, "crates/fuxx-browser-ui/engine.rs", 96, 18),
            (Mark::Added, "crates/fuxx-browser/pick/redact.rs", 114, 5),
            (Mark::Modified, "crates/fuxx/code_ask.rs", 4, 8),
        ],
        more_files: 4,
        commits: &[
            ("19671b17", "feat: pick mode in the page"),
            ("fe55c0f6", "feat: from a page's answers to the text"),
            ("1dacd040", "refactor: a browser tab's engine"),
        ],
        ahead: 4,
        ..NOTHING
    },
    One {
        branch: "worktrees-tab-design",
        who: Some(("claude", "Design the worktrees tab", Status::Waiting, 1)),
        files: &[
            (Mark::Added, "mockups/worktrees-tab.html", 340, 0),
            (Mark::Added, "docs/specs/worktrees-tab-design.md", 172, 0),
        ],
        size: GB,
        ..NOTHING
    },
    One {
        branch: "fix-login-flash",
        who: Some(("codex", "Fix the login flash", Status::Done, 14)),
        files: &[
            (Mark::Modified, "src/views/login.rs", 40, 8),
            (Mark::Modified, "src/theme.rs", 12, 4),
            (Mark::Added, "src/views/login_tests.rs", 6, 0),
        ],
        commits: &[
            ("a41c09e2", "fix: the login page flashes white"),
            ("77b0d1f3", "test: the first frame is dark"),
        ],
        ahead: 2,
        size: GB,
        ..NOTHING
    },
    One {
        branch: "usage-chart",
        touched: 5,
        files: &[
            (Mark::Modified, "src/usage/chart.rs", 178, 4),
            (Mark::Added, "src/usage/scale.rs", 90, 0),
        ],
        more_files: 4,
        commits: &[
            ("c0de5511", "feat: usage per day"),
            ("8bb1f0aa", "feat: the week view"),
            ("5e0912cd", "refactor: one scale"),
        ],
        ahead: 3,
        size: GB,
        ..NOTHING
    },
    One {
        branch: "sleep-unused-chats",
        size: 8_100_000_000,
        ..NOTHING
    },
];

const LONG: [One; 2] = [
    One {
        branch: "feature/a-very-long-branch-name-that-says-everything-it-does",
        who: Some((
            "claude",
            "A tab whose title is longer than the panel is wide",
            Status::Working,
            59,
        )),
        files: &[(
            Mark::Modified,
            "a/folder/far/below/the/top/a_file_with_a_long_name_of_its_own.rs",
            12_345,
            6_789,
        )],
        more_files: 999,
        commits: &[(
            "19671b17",
            "feat: a subject that goes on and on until the panel has no room left for it",
        )],
        ahead: 120,
        ..NOTHING
    },
    One {
        branch: "fix/another-very-long-branch-name-nobody-is-working-on",
        touched: 40,
        files: &[(Mark::Modified, "src/usage/chart.rs", 98_765, 4_321)],
        ahead: 12,
        size: GB,
        ..NOTHING
    },
];

const WORKED: [One; 3] = [
    One {
        branch: "master",
        ..NOTHING
    },
    One {
        branch: "search-in-docs",
        who: Some(("claude", "Search in the docs", Status::Working, 2)),
        size: GB,
        ..NOTHING
    },
    One {
        branch: "fix-login-flash",
        who: Some(("claude", "Fix the login flash", Status::Done, 14)),
        commits: &[("a41c09e2", "fix: the login page flashes white")],
        ahead: 1,
        size: GB,
        ..NOTHING
    },
];

impl Workspace {
    /// Asks as a click would.
    pub(crate) fn ask_for_shots(
        &mut self,
        asked: Asked,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = |branch: &str| PathBuf::from("/Users/me/wt").join(branch);
        match asked {
            Asked::Nothing => {}
            Asked::Delete(branch) => self.ask_delete(&at(branch), cx),
            Asked::CleanUp => self.ask_clean_up(cx),
            Asked::Deleting(branch) => {
                self.panels.worktrees.deleting.insert(at(branch));
            }
            Asked::New(stage) => self.new_for_shots(stage, window, cx),
            Asked::Partly(branch) => {
                self.ask_delete(&at(branch), cx);
                let panel = &mut self.panels.worktrees;
                panel.go();
                if let Some(job) = panel.next_job() {
                    let words = format!("error: failed to delete '{}'", at(branch).display());
                    panel.ended(&job, Err(Refused::Partly(words)));
                }
            }
        }
    }
}

impl WorktreesPanel {
    /// Shows `demo`'s project, whose main folder is `main`: the row of `open`'s branch open, `folded` (In use, Not in
    /// use) folded.
    pub(crate) fn show_for_shots(
        &mut self,
        main: &Path,
        demo: Demo,
        open: Option<&str>,
        folded: [bool; 2],
    ) {
        let ones = match demo {
            Demo::Busy | Demo::Reading => &BUSY[..],
            Demo::MainOnly => &BUSY[..1],
            Demo::LongNames => &LONG[..],
            Demo::Worked => &WORKED[..],
        };
        let mut known = Known {
            home: main.to_path_buf(),
            base: Some(Base {
                name: "master".into(),
                refs: Vec::new(),
            }),
            ..Known::default()
        };
        let now = Instant::now();
        for (n, one) in ones.iter().enumerate() {
            let path = match n {
                0 => main.to_path_buf(),
                _ => PathBuf::from("/Users/me/wt").join(one.branch),
            };
            known.listed.push(Listed {
                path: path.clone(),
                head: "0123456789abcdef".into(),
                branch: Some(one.branch.into()),
                main: n == 0,
                lock: None,
            });
            known.places.push(Placement {
                held: one
                    .who
                    .map_or(Held::Free, |_| Held::Fuxx(vec![known.seats.len()])),
                stepped: match (demo, one.who) {
                    (Demo::Worked, Some(_)) => vec![known.seats.len()],
                    _ => Vec::new(),
                },
                lock: Lock::None,
            });
            known.seats.extend(one.who.map(|who| seat(who, now)));
            if demo != Demo::Reading {
                known.holds.insert(path.clone(), Some(holds(one)));
                self.sizes.insert(path.clone(), (one.size, now));
            }
            if Some(one.branch) == open {
                self.open = Some(path);
            }
        }
        self.root = Some(main.to_path_buf());
        self.project = self.root.clone();
        self.known = Some(known);
        self.folds = vec![SavedFold {
            project: main.to_path_buf(),
            used: folded[0],
            unused: folded[1],
        }];
    }

    /// Scrolls the list `down` points.
    pub(crate) fn scroll_for_shots(&self, down: f32) {
        self.scroll
            .set_offset(gpui::point(gpui::px(0.0), gpui::px(-down)));
    }

    pub(crate) fn asks_for_shots(&self) -> bool {
        self.question.is_some()
    }

    /// What is folded (In use, Not in use), and the open row's folder.
    pub(crate) fn state_for_shots(&self) -> ([bool; 2], Option<&Path>) {
        (
            [self.folded(true), self.folded(false)],
            self.open.as_deref(),
        )
    }
}

/// A tab of another window, so it is shown as it is here.
fn seat(
    (agent, title, status, minutes): (&'static str, &'static str, Status, u64),
    now: Instant,
) -> Seat {
    Seat {
        window: Some(WindowHandle::new(WindowId::from(1_000))),
        tab: TabId(1),
        agent: Some(agent),
        title: title.into(),
        status,
        since: now.checked_sub(Duration::from_secs(minutes * 60)),
        pid: None,
        folder: None,
        start: None,
        turns: Vec::new(),
    }
}

fn holds(one: &One) -> Holds {
    let files = one
        .files
        .iter()
        .map(|&(mark, path, added, removed)| Change {
            path: path.into(),
            mark,
            counts: Counts::Lines { added, removed },
            folder: false,
            staged: false,
            untracked: mark == Mark::Added,
        });
    let commits = one.commits.iter().map(|&(hash, subject)| Line {
        hash: hash.into(),
        subject: subject.into(),
    });
    Holds {
        changes: ChangeList {
            entries: files.collect(),
            more: one.more_files,
            counts_failed: false,
        },
        ahead: Some(one.ahead),
        commits: commits.collect(),
        orphans: false,
        paused: None,
        touched: fuxx_base::clock::now().checked_sub(Duration::from_secs(one.touched * 86_400)),
    }
}

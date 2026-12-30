//! The right sidebar's Worktrees panel (M11bm): every working folder of the open git project, who works in each and what
//! it holds that the default branch doesn't.
//!
//! Here: its record in the sidebar's list and what it keeps between frames. `refresh` reads (who is where: `crate::worktrees`),
//! `rows` puts it in words, `view`, `row_view`, `detail` and `question_view` draw, `actions` does what a click asks, `delete` asks before one goes and `delete_run` lets it go; `new`
//! is the form for a new one (M11bn), `new_view` draws it, `new_run` runs it and `making` is what is kept meanwhile.
//!
//! Must not: judge what may be deleted, or run git's deletes itself (`fuxx_git::worktrees`).

mod actions;
mod buttons;
mod delete;
mod delete_run;
mod detail;
mod making;
mod new;
mod new_run;
#[cfg(feature = "ui-shots")]
pub(crate) mod new_shots;
mod new_view;
mod question_view;
mod refresh;
mod row_view;
mod rows;
#[cfg(feature = "ui-shots")]
pub(crate) mod shots;
mod view;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use fuxx_git::worktrees::{Holds, Listed};
use fuxx_ui::icons::Icon;
use fuxx_workspace::model::TabId;
use fuxx_workspace::panel::PanelKind;
use gpui::ScrollHandle;

use crate::restore::SavedFold;
use crate::right_sidebar::{REFRESH, back_off, due};
use crate::workspace::Workspace;
pub(crate) use new::{bad_name, not_made};
use rows::Known;

/// How the sessions file names it (`right_sidebar_panel`).
pub(crate) const KEY: &str = "worktrees";

/// The longest wait between two passes.
const SLOWEST: Duration = Duration::from_secs(30);
/// Projects whose folds are remembered.
const FOLDS: usize = 50;
/// A size older than this is measured again when the panel is shown again.
const SIZE_AGE: Duration = Duration::from_secs(10 * 60);

/// The panel, as the right sidebar lists it.
pub(crate) fn panel() -> PanelKind<Workspace> {
    PanelKind::<Workspace>::new(KEY, "Worktrees", Icon::Fork, |w, room, _, cx| {
        w.render_worktrees(room, cx)
    })
    .shown_when(|w| w.panels.changes.in_git())
    .holds_keys(|w, window, cx| w.new_worktree_has_keys(window, cx))
    .goes_stale(|w| w.panels.worktrees.shown_again())
    .refreshes(Workspace::refresh_worktrees)
}

/// What of a tab moves it between worktrees.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Sign {
    tab: TabId,
    pid: Option<u32>,
    folder: Option<PathBuf>,
}

/// Which of the open row's lists show all they have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Whole {
    commits: bool,
    files: bool,
}

/// What the panel keeps, shown or not.
pub(crate) struct WorktreesPanel {
    /// The folder it reads from: any of the project's worktrees.
    root: Option<PathBuf>,
    /// The project, once listed (`Known::home`): its folds are kept by it.
    project: Option<PathBuf>,
    /// The last pass; none: not listed yet.
    known: Option<Known>,
    /// Counts the passes begun and the projects left: an answer for another one is dropped.
    pass: u64,
    reading: bool,
    refreshed: Option<Instant>,
    wait: Duration,
    signs: Vec<Sign>,
    open: Option<PathBuf>,
    whole: Whole,
    folds: Vec<SavedFold>,
    /// How often In use and Not in use were folded or unfolded while shown; 0: not at all, so nothing moves.
    turned: [u64; 2],
    scroll: ScrollHandle,
    /// What each linked worktree takes on disk, and when that was measured.
    sizes: HashMap<PathBuf, (u64, Instant)>,
    measuring: bool,
    /// Shown again since the sizes were last looked over.
    look_over: bool,
    question: Option<delete::Question>,
    /// The new worktree forms that are open, one a project.
    forms: Vec<new::Form>,
    /// The branch whose worktree the branch popup's job is making.
    job: Option<String>,
    /// What to say once its project is shown (again), the oldest first.
    untold: Vec<(PathBuf, delete::Question)>,
    /// It changed between the question and the delete: asked about anew once it is read.
    again: Option<PathBuf>,
    /// On their way out: those of `jobs`, and the one git is at (`at_work`).
    deleting: HashSet<PathBuf>,
    jobs: VecDeque<delete::Job>,
    at_work: bool,
    /// What the Clean up under way left, a line each.
    left: Vec<String>,
    /// The ages the rows show (`sidebar::age_bucket`), as last drawn.
    ages: u64,
}

/// The wait after a pass that took `took`: ten times as long, so a big project isn't read all the time.
fn pace(took: Duration) -> Duration {
    (took * 10).clamp(REFRESH, SLOWEST)
}

impl WorktreesPanel {
    pub(crate) fn new() -> Self {
        Self {
            root: None,
            project: None,
            known: None,
            pass: 0,
            reading: false,
            refreshed: None,
            wait: REFRESH,
            signs: Vec::new(),
            open: None,
            whole: Whole::default(),
            folds: Vec::new(),
            turned: [0; 2],
            scroll: ScrollHandle::new(),
            sizes: HashMap::new(),
            measuring: false,
            look_over: false,
            question: None,
            forms: Vec::new(),
            job: None,
            untold: Vec::new(),
            again: None,
            deleting: HashSet::new(),
            jobs: VecDeque::new(),
            at_work: false,
            left: Vec::new(),
            ages: 0,
        }
    }

    pub(crate) fn load(&mut self, folds: &[SavedFold]) {
        self.folds = folds.to_vec();
    }

    /// The folds to save, the project last folded first.
    pub(crate) fn folds(&self) -> &[SavedFold] {
        &self.folds
    }

    /// Chosen, or shown again: read at once, and nothing that was folded before moves now.
    fn shown_again(&mut self) {
        self.refreshed = None;
        self.look_over = true;
        self.turned = [0; 2];
    }

    /// Reads from `root` from now on. Another worktree of the same project keeps what is shown; another project starts
    /// empty.
    fn follow(&mut self, root: &Path) {
        if self.root.as_deref() == Some(root) {
            return;
        }
        self.root = Some(root.to_path_buf());
        if self.listed().any(|l| l.path == root) {
            return;
        }
        for form in &mut self.forms {
            form.menu = None;
        }
        // Said, but not answered: the tab may not have been shown since.
        let said = self.question.take();
        let said = said.filter(|q| matches!(q, delete::Question::Refused { .. }));
        self.untold.extend(self.project.take().zip(said));
        self.known = None;
        self.pass += 1;
        self.reading = false;
        self.refreshed = None;
        self.wait = REFRESH;
        self.open = None;
        self.again = None;
        self.turned = [0; 2];
        self.scroll = ScrollHandle::new();
    }

    fn listed(&self) -> impl Iterator<Item = &Listed> {
        self.known.iter().flat_map(|k| &k.listed)
    }

    /// What was read is old: a pass under way says nothing any more, and the next one is due at once.
    fn read_anew(&mut self) {
        self.pass += 1;
        self.reading = false;
        self.refreshed = None;
    }

    /// Begins a pass if one is due `now`; its number goes with every answer. `signs`: this window's tabs as they are; one
    /// that moved since the last pass cuts a long wait short.
    fn begin(&mut self, now: Instant, signs: Vec<Sign>) -> Option<u64> {
        if self.reading {
            return None;
        }
        if signs != self.signs {
            self.wait = self.wait.min(REFRESH);
        }
        if !due(self.refreshed, self.wait, now) {
            return None;
        }
        self.signs = signs;
        self.reading = true;
        self.refreshed = Some(now);
        self.pass += 1;
        Some(self.pass)
    }

    /// Pass `pass` found these worktrees and who is in them. What each held stays until it is read again. Whether
    /// anything shown changed.
    fn list(&mut self, pass: u64, mut found: Known) -> bool {
        if pass != self.pass {
            return false;
        }
        let there = |path: &PathBuf| found.listed.iter().any(|l| l.path == *path);
        self.open = self.open.take().filter(there);
        if let Some(known) = &self.known {
            let held = known.holds.iter().filter(|(path, _)| there(path));
            found.holds = held.map(|(p, h)| (p.clone(), h.clone())).collect();
        }
        self.project = Some(found.home.clone());
        let changed = self.known.as_ref() != Some(&found);
        self.known = Some(found);
        self.settle_question();
        let mut untold = self.untold.iter();
        let next = untold.position(|(p, _)| Some(p) == self.project.as_ref());
        if let Some(i) = next.filter(|_| self.question.is_none()) {
            self.question = Some(self.untold.remove(i).1);
        }
        changed
    }

    /// Pass `pass` read what `path` holds (none: git gave no answer). Whether that is new.
    fn hold(&mut self, pass: u64, path: PathBuf, holds: Option<Holds>) -> bool {
        let Some(known) = self.known.as_mut().filter(|_| pass == self.pass) else {
            return false;
        };
        let changed = known.holds.get(&path) != Some(&holds);
        known.holds.insert(path, holds);
        changed
    }

    /// Pass `pass` is over, `took` long; `ok`: git gave its list.
    fn end(&mut self, pass: u64, ok: bool, took: Duration) {
        if pass != self.pass {
            return;
        }
        self.reading = false;
        self.wait = if ok {
            pace(took)
        } else {
            back_off(self.wait, false)
        };
    }

    fn opened(&self, path: &Path) -> bool {
        self.open.as_deref() == Some(path)
    }

    /// Opens or closes `path`'s row; one is open at a time.
    fn toggle_row(&mut self, path: &Path) {
        self.whole = Whole::default();
        self.open = (!self.opened(path)).then(|| path.to_path_buf());
    }

    /// Opens `path`'s row with every file it holds, its section unfolded; the question about it is answered.
    fn show_files(&mut self, path: &Path) {
        self.question = None;
        let whole = Whole {
            commits: false,
            files: true,
        };
        self.show_row(path, whole);
    }

    /// Opens `path`'s row, Not in use unfolded.
    fn show_row(&mut self, path: &Path, whole: Whole) {
        self.open = Some(path.to_path_buf());
        self.whole = whole;
        if self.folded(false) {
            self.toggle_section(false);
        }
    }

    /// Whether In use (`used`) or Not in use is folded for this project.
    fn folded(&self, used: bool) -> bool {
        let project = self.project.as_ref();
        let fold = self.folds.iter().find(|f| Some(&f.project) == project);
        fold.is_some_and(|f| if used { f.used } else { f.unused })
    }

    fn toggle_section(&mut self, used: bool) {
        let Some(project) = self.project.clone() else {
            return;
        };
        let at = self.folds.iter().position(|f| f.project == project);
        let mut fold = match at {
            Some(at) => self.folds.remove(at),
            None => SavedFold {
                project,
                ..SavedFold::default()
            },
        };
        let side = if used {
            &mut fold.used
        } else {
            &mut fold.unused
        };
        *side = !*side;
        if fold.used || fold.unused {
            self.folds.insert(0, fold);
            self.folds.truncate(FOLDS);
        }
        self.turned[usize::from(!used)] += 1;
    }

    fn measured(&mut self, path: PathBuf, bytes: u64, now: Instant) {
        self.sizes.insert(path, (bytes, now));
    }

    /// The next linked worktree to measure: one never measured, or (once each time the panel is shown again) long ago.
    fn unmeasured(&mut self, now: Instant) -> Option<PathBuf> {
        let due = |path: &PathBuf| match self.sizes.get(path) {
            None => true,
            Some((_, at)) => self.look_over && now.saturating_duration_since(*at) >= SIZE_AGE,
        };
        let linked = self.listed().filter(|l| !l.main).map(|l| &l.path);
        let mut waiting = linked.filter(|p| !self.deleting.contains(*p) && due(p));
        let next = waiting.next().cloned();
        drop(waiting);
        if next.is_none() {
            self.look_over = false;
        }
        next
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

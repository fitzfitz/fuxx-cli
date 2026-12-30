//! M11o: the branch switcher (note 66), a panel where the ⌘K palette opens: the repo's local
//! branches (marked current, ahead/behind, local only, upstream gone), then origin's that
//! aren't local, under a box that filters them and offers a typed name to check out from
//! origin. A branch the switch would collide with (uncommitted files it also changes) is
//! disabled with "conflict x file(s)". Choosing a branch asks first, every time (§4): the
//! confirmation step says what runs in the folder and what comes along; only its Switch runs
//! `branch_git::switch`, and only git's yes closes the panel (`Switched`). git's no is shown
//! under the box, on the list, and the list is read again (§6).
//!
//! Everything git does runs on the background executor: one read as it opens, the automatic
//! fetch (and the Fetch button's) with a read after it, the conflict counts (only with a dirty
//! work tree, only for the rows in view, at most `COUNTS_AT_ONCE` at a time), a chosen row's
//! count when it hadn't landed, a typed name's fetch, and the switch. Each task holds only a
//! weak handle: once the switcher is closed or replaced, its answers are dropped and nothing new
//! starts. The box is the palette's (`NameInput`): on the list its Escape, losing focus or a
//! click outside closes the switcher; on the confirmation Escape goes back to the list. While
//! git works on a choice (`busy`) every key and click is ignored, Escape too: a switch can't be
//! called back half way. Nor is the switcher replaced meanwhile: its openers and the palette
//! do nothing (`Workspace::branch_switcher_busy`); and if its box lost the keyboard, it gets
//! it back when git is done (`Refocus`).

mod act;
mod around;
mod fetch;
mod job;
mod list;
mod open;
mod read;
#[cfg(feature = "ui-shots")]
mod shots;
mod switch;
mod tree;
mod view;

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels, ScrollHandle,
    Subscription, Window, actions, prelude::*,
};

use crate::worktrees::Seat;
use act::Facts;
use around::{Around, Tabs};
use fuxx_git::branch_list::{FileState, InWay, Row, Target};
use fuxx_git::branches::{self as branch_git, Snapshot};
use fuxx_ui::components::name_input::{NameInput, NameInputEvent};
use job::Job;
use tree::Offers;

// Bound in main.rs with the "BranchSwitcher" key context; Enter and Escape are the box's own.
actions!(branch_switcher, [SelectPrev, SelectNext]);

/// The repo a switcher opens on: git, the terminal's folder in it, and that folder as the
/// sidebar shows it (home-relative).
pub struct RepoAt {
    pub git: PathBuf,
    pub dir: PathBuf,
    pub label: String,
}

pub(crate) enum BranchSwitcherEvent {
    /// The repo at `root` is on another branch now.
    Switched { root: PathBuf },
    /// Go to this tab.
    GoTo(Box<Seat>),
    /// Open a branch in a worktree; the popup stays until that is done.
    Open(Job),
    /// Escape, a click outside, the box lost focus, or the folder is no repo any more.
    Cancel,
    /// git finished a choice with the panel still open, and its box lost the keyboard
    /// meanwhile: give it back.
    Refocus,
}

/// A line of the list: a branch's row (a place in `rows`), the ORIGIN heading, or the typed
/// name to check out from origin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Row(usize),
    OriginHeading,
    Typed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum FetchState {
    Idle,
    Running,
    /// git's first line.
    Failed(String),
}

/// What the panel shows under its box: the list, or the confirmation of one branch.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    List,
    Confirm(Confirm),
}

/// A choice that waits for the look round.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Wait {
    /// The branch whose row was chosen: who is in its worktree decides.
    Row(Target),
    /// The question before a switch: who works here is part of it.
    Question { target: Target, typed: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Confirm {
    target: Target,
    /// `Switch to <name>?`, then its warnings (`confirm_lines`), or its conflict.
    lines: Vec<String>,
    /// Not for a typed branch that would conflict (only Cancel then).
    can_switch: bool,
    /// Reached from the typed name's row (a conflict then shows here, not on a row).
    typed: bool,
}

/// The ⌘K-like panel that switches a repo's branch.
pub struct BranchSwitcher {
    repo: RepoAt,
    /// Programs said to run here beside those the tabs tell of (the screenshots').
    programs: Vec<String>,
    /// The window's tabs; none in the screenshots that have none.
    tabs: Option<Tabs>,
    /// Who works where, as last looked, and what may be done with each branch (none before the first look).
    around: Around,
    facts: Option<Facts>,
    /// The read (`generation`) that look was for.
    looked_at: u64,
    /// What waits for the look.
    waits: Option<Wait>,
    /// What a worktree can be opened with.
    offers: Offers,
    /// The worktree a job of this popup is on: its folder.
    opening: Option<PathBuf>,
    /// git may run (a seeded switcher, for the screenshots, runs none).
    live: bool,
    /// A seeded switcher's switch: git's message to fail with, or none to succeed.
    fail_switch: Option<String>,
    step: Step,
    /// What git is doing for a choice (counting, fetching a typed name, switching): every key
    /// and click is ignored meanwhile.
    busy: Option<String>,
    /// The box lost the keyboard while busy: it gets it back when git is done (`idle`).
    refocus: bool,
    /// git's refusal, or a typed name not found, under the box (until the next choice or
    /// typing).
    note: Option<String>,
    input: Entity<NameInput>,
    /// The box's text as last listed.
    query: String,
    /// The last read; none until the first lands.
    snapshot: Option<Snapshot>,
    /// The snapshot's dirty files, shared with the counts.
    dirty: Arc<HashMap<PathBuf, FileState>>,
    /// Counted conflicts by branch name (a name missing: not counted, or unknown). A count
    /// of an older read stays shown until this read's lands.
    conflicts: HashMap<String, InWay>,
    /// The names whose count in `conflicts` is of the current read.
    fresh: HashSet<String>,
    /// A typed name waiting for the running fetch to land before its own fetch starts.
    pending_typed: Option<String>,
    rows: Vec<Row>,
    lines: Vec<Line>,
    /// Each line's matched letters (a row's name, for the box's text).
    matches: Vec<Vec<usize>>,
    /// Each line's place in `selectable` (none: it can't be chosen).
    places: Vec<Option<usize>>,
    /// The places in `lines` of the rows that can be chosen.
    selectable: Vec<usize>,
    /// The chosen one, a place in `selectable`.
    selected: usize,
    fetch: FetchState,
    /// Bumped with each read: a count asked of an older one is dropped.
    generation: u64,
    /// The branches whose count this read has asked for (running or answered).
    asked: HashSet<String>,
    /// Counts running (of any read).
    counting: usize,
    scroll: ScrollHandle,
    /// Where the panel and the Fetch button were last drawn (the UI screenshots read them).
    panel_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    fetch_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The confirmation's buttons and the line under the box, where last drawn.
    cancel_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    switch_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    note_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    _input_events: Subscription,
    _input_changes: Subscription,
}

impl EventEmitter<BranchSwitcherEvent> for BranchSwitcher {}

impl Focusable for BranchSwitcher {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl BranchSwitcher {
    /// Open on `repo`: read it on the background executor, then fetch origin (if it has one)
    /// and read again after the fetch.
    pub fn new(
        repo: RepoAt,
        programs: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (git, dir) = (repo.git.clone(), repo.dir.clone());
        Self::reading(
            repo,
            programs,
            move || branch_git::read(&git, &dir),
            window,
            cx,
        )
    }

    /// `new`, with `read` as its first read.
    fn reading(
        repo: RepoAt,
        programs: Vec<String>,
        read: impl FnOnce() -> Option<Snapshot> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::make(repo, programs, true, window, cx);
        this.read_with(read, true, cx);
        this
    }

    fn make(
        repo: RepoAt,
        programs: Vec<String>,
        live: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| NameInput::new(String::new(), window, cx));
        let input_events = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
            match event {
                NameInputEvent::Confirm(_) => this.enter(cx),
                // Escape, or the box lost the keyboard (then the switcher closes, even from
                // the confirmation).
                NameInputEvent::Cancel => {
                    let blurred = !input.focus_handle(cx).is_focused(window);
                    if blurred && this.busy.is_some() {
                        this.refocus = true;
                    }
                    this.escape(blurred, cx)
                }
            }
        });
        let input_changes = cx.observe(&input, |this, _, cx| this.query_changed(cx));
        Self {
            repo,
            programs,
            tabs: None,
            around: Around::default(),
            facts: None,
            looked_at: 0,
            waits: None,
            offers: Offers::default(),
            opening: None,
            live,
            fail_switch: None,
            step: Step::List,
            busy: None,
            refocus: false,
            note: None,
            input,
            query: String::new(),
            snapshot: None,
            dirty: Arc::default(),
            conflicts: HashMap::new(),
            fresh: HashSet::new(),
            pending_typed: None,
            rows: Vec::new(),
            lines: Vec::new(),
            matches: Vec::new(),
            places: Vec::new(),
            selectable: Vec::new(),
            selected: 0,
            fetch: FetchState::Idle,
            generation: 0,
            asked: HashSet::new(),
            counting: 0,
            scroll: ScrollHandle::new(),
            panel_bounds: Rc::default(),
            fetch_bounds: Rc::default(),
            cancel_bounds: Rc::default(),
            switch_bounds: Rc::default(),
            note_bounds: Rc::default(),
            _input_events: input_events,
            _input_changes: input_changes,
        }
    }
}

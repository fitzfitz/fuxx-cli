//! M11bp: the branch popup, where the ⌘K palette opens: a search row, the card of the branch you are on, the repo's
//! local branches and origin's that aren't local, newest first, and a foot. Text that names no branch offers it to
//! check out from origin. Enter asks before a switch: what runs in the folder and what comes along; only then does
//! `branch_git::switch` run, and only git's yes closes the popup. git's no is said in the foot, over a list read again.
//! A branch that is checked out in a worktree is gone to, not switched to; one in the changes' way shows them, and opens in a
//! worktree. A row's menu copies its name, renames it and deletes it.
//!
//! All git runs on the background executor: the first read, a fetch and the read after it, the counts of files in the
//! way (for the rows in view, `COUNTS_AT_ONCE` at a time), a typed name's fetch, the switch. A task holds a weak handle:
//! once the popup is closed or replaced its answer is dropped. While git works on a choice (`busy`) every key and click
//! is ignored, Escape too, and nothing replaces the popup (`Workspace::branch_switcher_busy`); a box that lost the
//! keyboard meanwhile gets it back (`Refocus`).
//!
//! Must not: run git on the UI thread, or force anything.

mod act;
mod around;
mod create;
mod edit;
mod fetch;
mod foot;
mod job;
mod line_view;
mod list;
mod measure;
mod menu;
mod menu_view;
mod motion;
mod open;
mod read;
mod row_view;
#[cfg(feature = "ui-shots")]
mod shots;
mod step_view;
mod subject;
mod switch;
#[cfg(test)]
mod test_kit;
mod tree;
mod tree_view;
mod view;

#[cfg(feature = "ui-shots")]
pub use shots::Who;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::{
    App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels, ScrollHandle,
    Subscription, Window, actions, prelude::*,
};

use crate::worktrees::Seat;
use act::Facts;
use around::{Around, Tabs};
use edit::{Delete, Rename};
use foot::Said;
use fuxx_git::branch_list::{FileState, InWay, Row, Target};
use fuxx_git::branches::{self as branch_git, Snapshot};
use fuxx_ui::components::name_input::{NameInput, NameInputEvent};
use job::Job;
use measure::Heights;
use menu::Menu;
use motion::Glide;
use subject::Subject;
use switch::{Ask, Way};
use tree::{Offers, Tree};

// Bound in main.rs with the "BranchSwitcher" key context; Enter and Escape are the box's own.
actions!(
    branch_switcher,
    [
        SelectPrev,
        SelectNext,
        /// Closes the menu; the one before in "Open with".
        Left,
        /// Opens the lit row's menu; the next in "Open with".
        Right,
        /// The other place a new branch may start.
        Flip,
        /// The lit row's branch in a worktree.
        InWorktree,
    ]
);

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

/// What a heading stands over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Local,
    Origin,
    New,
}

/// A line of the list: a branch's row (a place in `rows`), a heading, or the typed name: to make, or to check out from
/// origin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Row(usize),
    Heading(Group),
    New(String),
    Typed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum FetchState {
    Idle,
    Running,
    /// git's first line.
    Failed(String),
}

/// What the popup shows. The menu and a rename lie over the list.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    List,
    /// The question before a switch.
    Ask(Ask),
    /// The files in a branch's way.
    Way(Way),
    /// A branch in a worktree.
    Tree(Tree),
    /// The question before a branch goes.
    Delete(Delete),
}

/// A choice that waits for the look round.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Wait {
    /// The branch whose row was chosen, or (true) wanted in a worktree: who is in its worktree decides.
    Row(Target, bool),
    /// A new branch of this name, or (true) one in a worktree: the default branch is where it starts.
    New(String, bool),
    /// The question before a switch: who works here is part of it.
    Question(Subject),
    /// Which folder: the project's main one is asked.
    Tree(Subject),
}

/// What is on its way in the popup.
#[derive(Default)]
struct Moves {
    /// The light, by its top in the list; and the box's text it was last drawn for (another one: it doesn't glide).
    light: Glide,
    lit_for: Option<String>,
    height: Rc<RefCell<Glide>>,
    /// The list was drawn once: its height glides from now on.
    open: bool,
    /// How far aside the step still is, and whether the list was drawn last.
    aside: Glide,
    in_step: bool,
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
    /// What just happened or didn't, in the foot (until the next choice or typing).
    note: Option<Said>,
    menu: Option<Menu>,
    rename: Option<Rename>,
    /// A new branch starts where you are, not on the default branch.
    from_here: bool,
    /// The last name git was asked about, and whether it takes it.
    checked: Option<(String, bool)>,
    /// How many commits up to this one the default branch lacks; none: git gave no answer.
    ahead: HashMap<String, Option<u32>>,
    /// The branch to light once the next read lands: it has a new name.
    follow: Option<Target>,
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
    /// The current branch, a place in `rows`, while the box's text finds it.
    card: Option<usize>,
    /// Where `lines` are, and the list's tallest in this window.
    heights: Heights,
    list_most: f32,
    moves: Moves,
    fetch: FetchState,
    /// When it last fetched.
    fetched: Option<Instant>,
    /// Bumped with each read: a count asked of an older one is dropped.
    generation: u64,
    /// The branches whose count this read has asked for (running or answered).
    asked: HashSet<String>,
    /// Counts running (of any read).
    counting: usize,
    scroll: ScrollHandle,
    way_scroll: ScrollHandle,
    /// Where the lit row's ⋮ and the open menu were last drawn.
    dots_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    menu_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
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
        let input = self.rename.as_ref().map_or(&self.input, |r| &r.input);
        input.focus_handle(cx)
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
        let input = cx.new(|cx| {
            let mut input = NameInput::new(String::new(), window, cx);
            input.bare();
            input
        });
        let input_events = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
            match event {
                NameInputEvent::Confirm(_) => this.enter(false, window, cx),
                // Escape, or the box lost the keyboard (then the switcher closes, even from
                // the confirmation).
                NameInputEvent::Cancel => {
                    let blurred = !input.focus_handle(cx).is_focused(window);
                    // To the box in a row.
                    if blurred && this.rename.is_some() {
                        return;
                    }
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
            menu: None,
            rename: None,
            from_here: false,
            checked: None,
            ahead: HashMap::new(),
            follow: None,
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
            card: None,
            heights: Heights::default(),
            list_most: 0.0,
            moves: Moves::default(),
            fetch: FetchState::Idle,
            fetched: None,
            generation: 0,
            asked: HashSet::new(),
            counting: 0,
            scroll: ScrollHandle::new(),
            way_scroll: ScrollHandle::new(),
            dots_bounds: Rc::default(),
            menu_bounds: Rc::default(),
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

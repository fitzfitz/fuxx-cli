//! What the UI screenshots see and set.
//!
//! Must not: be used by the app.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui::{App, Bounds, Context, Pixels, Window, point, px, size};

use fuxx_git::branch_list::InWay;
use fuxx_git::branches::Snapshot;
use fuxx_git::worktrees::Base;
use fuxx_term::status::Status;
use fuxx_ui::components::name_input::NameInputEvent;
use fuxx_workspace::model::TabId;

use super::act::{Facts, There, mark};
use super::foot::Said;
use super::measure::ROW;
use super::row_view::{HERE, uncommitted};
use super::step_view::{CANCEL, ask_word, state_word, way_title};
use super::subject::Subject;
use super::switch::Fact;
use super::{BranchSwitcher, Line, RepoAt, Step};
use crate::worktrees::{Look, Seat};

/// Who is in a made-up worktree.
pub enum Who {
    Agent(&'static str, Status),
    Terminal,
    Outside,
    Missing,
    Nobody,
}

fn seat(agent: Option<&'static str>, status: Status) -> Seat {
    Seat {
        window: None,
        tab: TabId(1),
        agent,
        title: "t".into(),
        status,
        since: None,
        pid: None,
        folder: None,
        start: None,
        turns: Vec::new(),
    }
}

fn new_text(name: &str) -> String {
    format!("Create {name}")
}

fn typed_text(name: &str) -> String {
    format!("Check out {name} from origin")
}

/// The UI screenshots' look inside.
impl BranchSwitcher {
    /// Open on `snapshot` as read, `conflicts` counted, `programs` running; no git runs (no
    /// fetch, no counts, no typed name's fetch). Its Switch fails with `fail_switch`'s message,
    /// or (none) succeeds at once: `Switched`, nothing switched.
    pub fn seeded(
        repo: RepoAt,
        programs: Vec<String>,
        snapshot: Snapshot,
        conflicts: HashMap<String, InWay>,
        fail_switch: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self::make(repo, programs, false, window, cx);
        this.fail_switch = fail_switch;
        this.conflicts = conflicts;
        this.set_snapshot(snapshot);
        this
    }

    /// `new`, with `read` in place of git's first read.
    pub fn with_read(
        repo: RepoAt,
        programs: Vec<String>,
        read: impl FnOnce() -> Option<Snapshot> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::reading(repo, programs, read, window, cx)
    }

    pub fn label(&self) -> &str {
        &self.repo.label
    }

    /// The name of the repository's folder, once it is read.
    pub fn repo_name(&self) -> Option<String> {
        let name = self.snapshot.as_ref()?.root.file_name()?;
        Some(name.to_string_lossy().into_owned())
    }

    /// The card, then each line as it reads: a row's name and its mark (` · ` between), a heading, the typed name's rows.
    pub fn line_texts(&self) -> Vec<String> {
        let card = self.card.map(|i| {
            let left = uncommitted(self.dirty.len());
            let left = left.map_or(String::new(), |left| format!(" {left}"));
            format!("{} \u{b7} {HERE}{left}", self.rows[i].label)
        });
        let lines = self.lines.iter().map(|line| match line {
            Line::Row(i) => {
                let row = &self.rows[*i];
                match mark(row, self.facts.as_ref(), &self.around.seats()) {
                    Some(mark) => format!("{} \u{b7} {}", row.label, mark.words(false)),
                    None => row.label.clone(),
                }
            }
            Line::Heading(group) => group.words().to_string(),
            Line::New(name) => new_text(name),
            Line::Typed(name) => typed_text(name),
        });
        card.into_iter().chain(lines).collect()
    }

    /// What a line that can be chosen is called.
    fn label_of(&self, line: &Line) -> Option<String> {
        match line {
            Line::Row(i) => Some(self.rows[*i].label.clone()),
            Line::New(name) => Some(new_text(name)),
            Line::Typed(name) => Some(typed_text(name)),
            Line::Heading(_) => None,
        }
    }

    /// The chosen row's name (a typed name's row: its whole text).
    pub fn selected_label(&self) -> Option<String> {
        self.label_of(self.lines.get(*self.selectable.get(self.selected)?)?)
    }

    /// Where the row named `label` was last drawn.
    pub fn row_bounds(&self, label: &str) -> Option<Bounds<Pixels>> {
        let named = |line: &Line| self.label_of(line).as_deref() == Some(label);
        let at = self.lines.iter().position(named)?;
        let list = self.scroll.bounds();
        let top = list.top() + self.scroll.offset().y + px(self.heights.tops[at]);
        Some(Bounds::new(
            point(list.left() + px(8.0), top),
            size(list.size.width - px(16.0), px(ROW)),
        ))
    }

    /// How far the files in the way are scrolled.
    pub fn way_scrolled(&self) -> f32 {
        -f32::from(self.way_scroll.offset().y)
    }

    /// Whether it knows who works where for what it shows.
    pub fn looked_for_shots(&self) -> bool {
        self.knows_who()
    }

    /// Enter, with nothing of what it began done yet.
    pub fn press_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.enter(false, window, cx);
    }

    /// It last fetched so long before now.
    pub fn fetched_ago(mut self, ago: Duration) -> Self {
        self.fetched = Instant::now().checked_sub(ago);
        self
    }

    /// The look round done: who is in each worktree a branch is checked out in, and the branches `main` has all of.
    pub fn looked_round(mut self, at: Vec<(PathBuf, Who)>, merged: &[&str]) -> Self {
        let mut facts = Facts {
            merged: merged.iter().map(|name| name.to_string()).collect(),
            held: Some(HashSet::new()),
            base: Some(Base {
                name: "main".into(),
                refs: vec!["refs/heads/main".into()],
            }),
            ..Facts::default()
        };
        let mut seats = Vec::new();
        for (folder, who) in at {
            let there = match who {
                Who::Agent(agent, status) => {
                    seats.push(seat(Some(agent), status));
                    There::Here(seats.len() - 1)
                }
                Who::Terminal => {
                    seats.push(seat(None, Status::Idle));
                    There::Here(seats.len() - 1)
                }
                Who::Outside => There::Outside,
                Who::Missing => There::Missing,
                Who::Nobody => There::Free,
            };
            facts.at.insert(folder, there);
        }
        self.around.look = Some(Look {
            home: self.repo.dir.clone(),
            listed: Vec::new(),
            base: facts.base.clone(),
            seats,
            places: Vec::new(),
        });
        self.facts = Some(facts);
        self
    }

    /// Where the lit row's light is drawn now, from the list's top.
    pub fn light_at(&self) -> f32 {
        self.moves.light.at(Instant::now())
    }

    /// How far the list is scrolled, and how tall it is.
    pub fn list_scrolled(&self) -> (f32, f32) {
        self.scrolled()
    }

    pub fn panel_bounds(&self) -> Option<Bounds<Pixels>> {
        self.panel_bounds.get()
    }

    pub fn fetch_bounds(&self) -> Option<Bounds<Pixels>> {
        self.fetch_bounds.get()
    }

    /// What the foot says of a fetch that runs or failed.
    pub fn fetch_status(&self) -> Option<String> {
        self.status()
    }

    /// The step's lines while one shows; none on the list.
    pub fn confirm_texts(&self) -> Option<Vec<String>> {
        Some(match &self.step {
            Step::List => return None,
            Step::Ask(ask) => {
                let from = &self.rows.first()?.label;
                let title = format!("{from} \u{2192} {}", ask.subject.name());
                let facts = ask.facts.iter().map(Fact::words);
                [title].into_iter().chain(facts).collect()
            }
            Step::Way(way) => {
                let files = way.files.iter();
                let files = files.map(|(at, s)| format!("{} {}", at.display(), state_word(*s)));
                [way_title(way)].into_iter().chain(files).collect()
            }
            Step::Tree(tree) => {
                let from = match &tree.subject {
                    Subject::New { from, .. } => Some(format!("from {}", from.name())),
                    Subject::There(_) => None,
                };
                let who = self.offers.all.iter().map(|(opens, name)| {
                    let on = if *opens == tree.opens { "*" } else { "" };
                    format!("{name}{on}")
                });
                let title = [tree.subject.name().to_string()].into_iter().chain(from);
                title
                    .chain([self.folder_words(&tree.at)])
                    .chain(who)
                    .collect()
            }
            Step::Delete(ask) => vec![format!("Delete {}? All in {}", ask.name, ask.main)],
        })
    }

    /// The step's buttons and whether each can be pressed; none on the list.
    pub fn buttons(&self) -> Vec<(&'static str, bool)> {
        let idle = self.busy.is_none();
        let (no, yes) = match &self.step {
            Step::List => return Vec::new(),
            Step::Ask(ask) => (CANCEL, ask_word(&ask.subject)),
            Step::Way(_) => ("Back", "Open in a worktree"),
            Step::Tree(_) => (CANCEL, "Open"),
            Step::Delete(_) => (CANCEL, "Delete"),
        };
        vec![(no, idle), (yes, idle)]
    }

    /// git's refusal, or why nothing came of a choice.
    pub fn note(&self) -> Option<String> {
        match &self.note {
            Some(Said::Refused(why)) => Some(why.clone()),
            _ => None,
        }
    }

    /// What the foot says.
    pub fn foot(&self) -> Option<String> {
        self.said(Instant::now()).map(|s| s.words().to_string())
    }

    /// The open menu's items, a greyed one with its reason.
    pub fn menu_texts(&self) -> Option<Vec<String>> {
        self.menu.as_ref()?;
        Some(self.menu_items().iter().map(|item| item.said()).collect())
    }

    pub fn menu_bounds(&self) -> Option<Bounds<Pixels>> {
        self.menu_bounds.get()
    }

    pub fn dots_bounds(&self) -> Option<Bounds<Pixels>> {
        self.dots_bounds.get()
    }

    /// The default branch lacks so many commits of these branches (a seeded popup asks nothing).
    pub fn lacking(mut self, counts: &[(&str, u32)]) -> Self {
        let locals = self.snapshot.iter().flat_map(|s| &s.local);
        let commit = |name: &str| {
            locals
                .clone()
                .find(|b| b.name == name)
                .map(|b| b.commit.clone())
        };
        let counts = counts
            .iter()
            .filter_map(|(name, n)| Some((commit(name)?, Some(*n))));
        self.ahead = counts.collect();
        self
    }

    /// Whether git is working on a choice (input ignored).
    pub fn busy(&self) -> bool {
        self.busy.is_some()
    }

    pub fn switch_bounds(&self) -> Option<Bounds<Pixels>> {
        self.switch_bounds.get()
    }

    pub fn cancel_bounds(&self) -> Option<Bounds<Pixels>> {
        self.cancel_bounds.get()
    }

    pub fn note_bounds(&self) -> Option<Bounds<Pixels>> {
        self.note_bounds.get()
    }

    /// Choose the row named `label` as Enter would, without drawing first (so a row out of
    /// view, not counted, is chosen before its count). False if no such row can be chosen.
    pub fn choose_label(&mut self, label: &str, cx: &mut Context<Self>) -> bool {
        let Some(place) = self.selectable.iter().position(
            |&at| matches!(self.lines.get(at), Some(Line::Row(i)) if self.rows[*i].label == label),
        ) else {
            return false;
        };
        self.selected = place;
        self.choose(false, cx);
        true
    }

    /// What git is doing for a choice, as the line under the box says it.
    pub fn busy_text(&self) -> Option<String> {
        self.busy.clone()
    }

    /// Land `snapshot` as a later read does (one from the background, e.g. after a fetch).
    pub fn land_read(&mut self, snapshot: Snapshot, cx: &mut Context<Self>) {
        self.got_snapshot(Some(snapshot), false, cx);
    }

    /// The box reports losing the keyboard, as GPUI's blur does in an active window (the
    /// screenshots' window is never active, so GPUI reports none there).
    pub fn report_blur(&mut self, cx: &mut Context<Self>) {
        self.input
            .update(cx, |_, cx| cx.emit(NameInputEvent::Cancel));
    }

    /// The box's text.
    pub fn query_text(&self, cx: &App) -> String {
        self.input.read(cx).text().to_string()
    }
}

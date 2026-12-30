//! The lines under the box, which one is lit, and what the keys do on them.
//!
//! Must not: run git, or draw.

use std::path::Path;

use gpui::{Context, Window, point, px};

use fuxx_git::branch_list::{self, Mark, Target};
use fuxx_git::branch_name::tidy;
use fuxx_ui::components::list;

use super::act::{Act, act};
use super::foot::Said;
use super::measure::Heights;
use super::subject::Subject;
use super::{BranchSwitcher, BranchSwitcherEvent, Group, Line, Step, Wait};

/// Why Enter does nothing on a branch whose worktree git is still at.
const MAKING: &str = "Its worktree is still being made";

/// Why Enter does nothing on a branch whose worktree's folder is gone.
pub(super) fn missing(at: &Path) -> String {
    let home = fuxx_base::paths::home();
    let at = fuxx_base::paths::home_relative(at, home.as_deref());
    format!("{at} isn't on this disk")
}

impl BranchSwitcher {
    /// Whether keys and clicks are the list's.
    pub(super) fn on_list(&self) -> bool {
        let over = self.menu.is_some() || self.rename.is_some();
        self.step == Step::List && self.busy.is_none() && !over
    }

    /// The foot says what happened.
    pub(super) fn tell(&mut self, news: String) {
        self.note = Some(Said::News(news));
    }

    /// The foot, or the step, says why nothing did.
    pub(super) fn refuse(&mut self, why: String) {
        self.note = Some(Said::Refused(why));
    }

    /// The box changed: list again if its text did, from the first row (what the foot said goes). Typing is undone on a
    /// step, in the menu, and while git works on a choice.
    pub(super) fn query_changed(&mut self, cx: &mut Context<Self>) {
        let query = self.input.read(cx).text().to_string();
        if query == self.query {
            return;
        }
        if !self.on_list() {
            let back = self.query.clone();
            self.input.update(cx, |input, cx| {
                input.set_text(back);
                cx.notify();
            });
            return;
        }
        self.query = query;
        self.note = None;
        self.relist(false, None);
        self.check_name(cx);
        cx.notify();
    }

    /// Enter, or (`tree`) ⌘Enter: the lit row or item, or the step's own answer.
    pub(super) fn enter(&mut self, tree: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() || self.opening.is_some() || self.rename.is_some() {
            return;
        }
        if self.menu.is_some() {
            return self.run_lit(window, cx);
        }
        match &self.step {
            Step::List => self.choose(tree, cx),
            Step::Way(way) => self.start_tree(way.subject.clone(), cx),
            Step::Tree(_) => self.open_tree(cx),
            Step::Ask(_) if !tree => self.start_switch(cx),
            Step::Delete(_) if !tree => self.delete_it(cx),
            Step::Ask(_) | Step::Delete(_) => {}
        }
    }

    /// Escape (or a step's first button): the menu closes, a step goes back to the list (the lit row kept), and the list
    /// closes the popup. So does a step whose worktree is being made: that goes on without it. `blurred`: the box lost the
    /// keyboard, which closes it from anywhere. Nothing while git works on a choice.
    pub(super) fn escape(&mut self, blurred: bool, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        if blurred || self.opening.is_some() {
            return cx.emit(BranchSwitcherEvent::Cancel);
        }
        if self.menu.is_some() {
            return self.close_menu(cx);
        }
        if self.step == Step::List {
            return cx.emit(BranchSwitcherEvent::Cancel);
        }
        self.step = Step::List;
        self.note = None;
        cx.notify();
    }

    /// The lit row is chosen (Enter, a click), or (`tree`) wanted in a worktree.
    pub(super) fn choose(&mut self, tree: bool, cx: &mut Context<Self>) {
        if !self.on_list() {
            return;
        }
        let Some(line) = self
            .selectable
            .get(self.selected)
            .and_then(|&at| self.lines.get(at))
            .cloned()
        else {
            return;
        };
        self.note = None;
        match line {
            Line::Row(i) => self.choose_row(i, tree, cx),
            Line::New(name) => self.choose_new(name, tree, cx),
            Line::Typed(name) if !tree => self.fetch_typed(name, cx),
            Line::Typed(_) | Line::Heading(_) => {}
        }
        cx.notify();
    }

    /// What Enter does on row `i` (`act`); `tree`: a branch that has no worktree gets one.
    fn choose_row(&mut self, i: usize, tree: bool, cx: &mut Context<Self>) {
        let row = &self.rows[i];
        let target = row.target.clone();
        match act(row, self.facts.as_ref()) {
            Act::Ask | Act::Way if tree => self.start_tree(Subject::There(target), cx),
            Act::Ask | Act::Way => self.confirm_fresh(Subject::There(target), cx),
            Act::GoTo(n) => {
                if let Some(seat) = self.around.live.get(n).cloned().flatten() {
                    cx.emit(BranchSwitcherEvent::GoTo(Box::new(seat)));
                }
            }
            Act::OpenWith(at) => self.ask_with_what(target, at),
            Act::Missing(at) => self.refuse(missing(&at)),
            Act::Making => self.refuse(MAKING.into()),
            Act::Wait => {
                self.waits_for_look(Wait::Row(target, tree));
            }
        }
    }

    /// The row of `target` chosen, if it is there.
    pub(super) fn choose_target(&mut self, target: &Target, tree: bool, cx: &mut Context<Self>) {
        if let Some(i) = self.rows.iter().position(|r| &r.target == target) {
            self.choose_row(i, tree, cx);
        }
    }

    /// What a selectable line chooses.
    pub(super) fn line_target(&self, at: usize) -> Option<Target> {
        match self.lines.get(at)? {
            Line::Row(i) => Some(self.rows[*i].target.clone()),
            // No row has the typed name, so neither can be taken for one.
            Line::New(name) => Some(Target::Local(name.clone())),
            Line::Typed(name) => Some(Target::Origin(name.clone())),
            Line::Heading(_) => None,
        }
    }

    /// What the lit line chooses.
    pub(super) fn lit_target(&self) -> Option<Target> {
        self.line_target(*self.selectable.get(self.selected)?)
    }

    /// Rebuild the lines for the box's text: the matching rows under their headings (the current branch has its card
    /// instead), and the typed name when no branch has it: to make, and (with an origin) to check out. `keep`: `before`
    /// is chosen while it can be (else the place stays); not `keep`, the first row is chosen and the list goes back to
    /// its top.
    pub(super) fn relist(&mut self, keep: bool, before: Option<Target>) {
        let query = self.query.trim();
        let mut lines = Vec::new();
        self.card = None;
        for i in branch_list::visible(&self.rows, query) {
            if self.rows[i].mark == Mark::Current {
                self.card = Some(i);
                continue;
            }
            let group = match self.rows[i].origin_section {
                true => Group::Origin,
                false => Group::Local,
            };
            if !lines.contains(&Line::Heading(group)) {
                lines.push(Line::Heading(group));
            }
            lines.push(Line::Row(i));
        }
        if let Some(name) = branch_list::typed_name(&self.rows, &tidy(query)) {
            let has_origin = self.snapshot.as_ref().is_some_and(|s| s.has_origin);
            let new = self.has_commit().then(|| Line::New(name.clone()));
            let typed = has_origin.then_some(Line::Typed(name));
            let more = new.is_some() || typed.is_some();
            if more && !lines.is_empty() {
                lines.push(Line::Heading(Group::New));
            }
            lines.extend(new.into_iter().chain(typed));
        }
        self.selectable = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| !matches!(line, Line::Heading(_)))
            .map(|(at, _)| at)
            .collect();
        self.places = vec![None; lines.len()];
        for (place, &at) in self.selectable.iter().enumerate() {
            self.places[at] = Some(place);
        }
        self.matches = lines
            .iter()
            .map(|line| match line {
                Line::Row(i) => fuxx_text::fuzzy::fuzzy(query, &self.rows[*i].label)
                    .map(|m| m.positions)
                    .unwrap_or_default(),
                Line::Heading(_) | Line::New(_) | Line::Typed(_) => Vec::new(),
            })
            .collect();
        self.heights = Heights::of(&lines);
        self.lines = lines;
        let before = before.map(Some);
        let targets = self.selectable.iter().map(|&at| self.line_target(at));
        let kept = list::keep_by_key(before.as_ref(), targets);
        match kept {
            Some(at) => self.selected = at,
            None if keep => {
                self.selected = self.selected.min(self.selectable.len().saturating_sub(1))
            }
            None => {
                self.selected = 0;
                self.scroll.set_offset(point(px(0.0), px(0.0)));
            }
        }
    }

    /// ↑ / ↓: the previous or next row (round the ends), or item of the open menu; the files in the way scroll.
    pub(super) fn select_by(&mut self, delta: i32, cx: &mut Context<Self>) {
        if self.busy.is_none() && self.menu.is_some() {
            return self.menu_by(delta, cx);
        }
        if matches!(self.step, Step::Way(_)) {
            return self.scroll_way(delta, cx);
        }
        if !self.on_list() {
            return;
        }
        self.selected = list::step(
            Some(self.selected),
            self.selectable.len(),
            delta,
            &list::WRAP,
        )
        .unwrap_or(0);
        self.reveal();
        cx.notify();
    }

    /// How far the list is scrolled, and how much of it is seen.
    pub(super) fn scrolled(&self) -> (f32, f32) {
        let view = self.heights.all.min(self.list_most);
        // Fewer rows than when it was scrolled: no further than they go.
        let by = -f32::from(self.scroll.offset().y);
        (by.clamp(0.0, self.heights.all - view), view)
    }

    /// Scrolls so the lit row is seen.
    fn reveal(&self) {
        if let Some(&at) = self.selectable.get(self.selected) {
            let (by, view) = self.scrolled();
            let to = self.heights.reveal(at, by, view);
            self.scroll.set_offset(point(px(0.0), px(-to)));
        }
    }

    /// Lights the row of `target`, if it is there.
    pub(super) fn light_target(&mut self, target: &Target) {
        let mut all = self.selectable.iter();
        if let Some(place) = all.position(|&at| self.line_target(at).as_ref() == Some(target)) {
            self.selected = place;
            self.reveal();
        }
    }

    /// The pointer moved onto the row at `place` in `selectable`.
    pub(super) fn point_at(&mut self, place: usize, cx: &mut Context<Self>) {
        if self.selected != place && self.on_list() {
            self.selected = place;
            cx.notify();
        }
    }
}

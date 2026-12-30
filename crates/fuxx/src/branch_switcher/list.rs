//! The lines under the box, which one is lit, and what the keys do on them.
//!
//! Must not: run git, or draw.

use std::path::Path;

use gpui::{Context, point, px};

use fuxx_git::branch_list::{self, Mark, Target};
use fuxx_ui::components::list;

use super::act::{Act, act};
use super::measure::Heights;
use super::{BranchSwitcher, BranchSwitcherEvent, Group, Line, Step, Wait};

/// Why Enter does nothing on a branch whose worktree's folder is gone.
pub(super) fn missing(at: &Path) -> String {
    let home = fuxx_base::paths::home();
    let at = fuxx_base::paths::home_relative(at, home.as_deref());
    format!("{at} isn't on this disk")
}

impl BranchSwitcher {
    /// The box changed: list again if its text did, from the first row (a note under the box
    /// goes). On the confirmation, or while git works on a choice, typing is undone.
    pub(super) fn query_changed(&mut self, cx: &mut Context<Self>) {
        let query = self.input.read(cx).text().to_string();
        if query == self.query {
            return;
        }
        if self.step != Step::List || self.busy.is_some() {
            let back = self.query.clone();
            self.input.update(cx, |input, cx| {
                input.set_text(back);
                cx.notify();
            });
            return;
        }
        self.query = query;
        self.note = None;
        self.relist(false);
        cx.notify();
    }

    /// Enter: on the list, choose the chosen row; on the confirmation, Switch.
    pub(super) fn enter(&mut self, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        match self.step {
            Step::List => self.choose(cx),
            Step::Ask(_) => self.start_switch(cx),
        }
    }

    /// Escape (or Cancel): from the confirmation back to the list (the chosen row kept); on
    /// the list, close. `blurred`: the box lost the keyboard, which closes it from either.
    /// Nothing while git works on a choice.
    pub(super) fn escape(&mut self, blurred: bool, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        match self.step {
            Step::Ask(_) if !blurred => {
                self.step = Step::List;
                cx.notify();
            }
            _ => cx.emit(BranchSwitcherEvent::Cancel),
        }
    }

    /// The chosen row (Enter, a click): its confirmation, after what it needs first. A branch
    /// row's conflict count, if it hasn't landed with a dirty tree, is counted first (a
    /// conflict then disables the row, and the list stays); a typed name is fetched first.
    pub(super) fn choose(&mut self, cx: &mut Context<Self>) {
        if self.busy.is_some() || self.step != Step::List {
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
            Line::Row(i) => self.choose_row(i, cx),
            Line::Typed(name) => self.fetch_typed(name, cx),
            Line::Heading(_) => {}
        }
        cx.notify();
    }

    /// What Enter does on row `i` (`act`).
    fn choose_row(&mut self, i: usize, cx: &mut Context<Self>) {
        let row = &self.rows[i];
        let target = row.target.clone();
        match act(row, self.facts.as_ref()) {
            Act::Ask | Act::Way => self.confirm_fresh(target, false, cx),
            Act::GoTo(n) => {
                if let Some(seat) = self.around.live.get(n).cloned().flatten() {
                    cx.emit(BranchSwitcherEvent::GoTo(Box::new(seat)));
                }
            }
            Act::OpenWith(at) => self.open_with(target, at, cx),
            Act::Missing(at) => self.note = Some(missing(&at)),
            Act::Wait => {
                self.waits_for_look(Wait::Row(target));
            }
        }
    }

    /// The row of `target` chosen again, if it is still there.
    pub(super) fn choose_target(&mut self, target: &Target, cx: &mut Context<Self>) {
        if let Some(i) = self.rows.iter().position(|r| &r.target == target) {
            self.choose_row(i, cx);
        }
    }

    /// Whether `target` is a row of the current read that could be switched to (not gone, not
    /// checked out meanwhile).
    pub(super) fn listed(&self, target: &Target) -> bool {
        self.rows
            .iter()
            .any(|r| &r.target == target && r.mark != Mark::Current)
    }

    /// What a selectable line chooses.
    pub(super) fn line_target(&self, at: usize) -> Option<Target> {
        match self.lines.get(at)? {
            Line::Row(i) => Some(self.rows[*i].target.clone()),
            // No row has its name, so it can't be taken for one.
            Line::Typed(name) => Some(Target::Origin(name.clone())),
            Line::Heading(_) => None,
        }
    }

    /// Rebuild the lines for the box's text: the matching rows under their headings (the current branch has its card
    /// instead), and (with an origin) the typed name when no branch has it. `keep`: the
    /// chosen branch stays chosen while it can be (else the place stays); not `keep`, the first
    /// row is chosen and the list goes back to its top.
    pub(super) fn relist(&mut self, keep: bool) {
        let before = self
            .selectable
            .get(self.selected)
            .and_then(|&at| self.line_target(at))
            .filter(|_| keep);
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
        let has_origin = self.snapshot.as_ref().is_some_and(|s| s.has_origin);
        if has_origin && let Some(name) = branch_list::typed_name(&self.rows, query) {
            if !lines.is_empty() {
                lines.push(Line::Heading(Group::New));
            }
            lines.push(Line::Typed(name));
        }
        self.selectable = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| match line {
                Line::Row(i) => branch_list::selectable(&self.rows[*i]),
                Line::Typed(_) => true,
                Line::Heading(_) => false,
            })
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
                Line::Heading(_) | Line::Typed(_) => Vec::new(),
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

    /// ↑ / ↓: the previous or next row that can be chosen (round the ends); only on the list.
    pub(super) fn select_by(&mut self, delta: i32, cx: &mut Context<Self>) {
        if self.step != Step::List || self.busy.is_some() {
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
        let by = -f32::from(self.scroll.offset().y);
        (by, self.heights.all.min(self.list_most))
    }

    /// Scrolls so the lit row is seen.
    fn reveal(&self) {
        if let Some(&at) = self.selectable.get(self.selected) {
            let (by, view) = self.scrolled();
            let to = self.heights.reveal(at, by, view);
            self.scroll.set_offset(point(px(0.0), px(-to)));
        }
    }

    /// The pointer moved onto the row at `place` in `selectable`.
    pub(super) fn point_at(&mut self, place: usize, cx: &mut Context<Self>) {
        if self.selected != place && self.step == Step::List && self.busy.is_none() {
            self.selected = place;
            cx.notify();
        }
    }
}

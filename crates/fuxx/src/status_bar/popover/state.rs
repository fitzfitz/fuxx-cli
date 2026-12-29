//! What the status bar's popovers remember (M11bo), until fuxx quits: what is folded and opened, what each is sorted by,
//! which workspaces have a colour, and whose row the pointer is on. Pure. Must not: draw, or read processes.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use fuxx_workspace::model::{TabId, WorkspaceId};
use fuxx_workspace::status::{Spaces, assign};

/// What a click folds or opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Fold {
    Fuxx,
    Workspace(WorkspaceId),
    Tab(TabId),
    /// The line of a workspace's quiet tabs.
    QuietTabs(WorkspaceId),
    QuietWorkspaces,
    /// fuxx's own ports, under its title.
    OwnPorts,
}

/// The folds a click changed: a title starts open, the rest folded.
#[derive(Debug, Default)]
pub(crate) struct Folds {
    toggled: HashSet<Fold>,
    /// The last one turned, and the turn's own number. Only it moves: what is round it follows.
    turned: Option<(Fold, u64)>,
    turns: u64,
}

impl Folds {
    pub fn is_open(&self, fold: Fold) -> bool {
        let starts_open = matches!(fold, Fold::Workspace(_) | Fold::OwnPorts);
        starts_open != self.toggled.contains(&fold)
    }

    pub fn toggle(&mut self, fold: Fold) {
        if !self.toggled.remove(&fold) {
            self.toggled.insert(fold);
        }
        self.turns += 1;
        self.turned = Some((fold, self.turns));
    }

    /// The number of `fold`'s last turn while it is the one that moves.
    pub fn turned(&self, fold: Fold) -> Option<u64> {
        self.turned.filter(|(f, _)| *f == fold).map(|(_, n)| n)
    }

    /// The popover opens: nothing moves until the next click.
    pub fn rest(&mut self) {
        self.turned = None;
    }
}

/// Which of a popover's two figures its rows go by: CPU or memory, sent or received.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Sort {
    #[default]
    First,
    Second,
}

/// Whose a row or a gauge's part is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Whose {
    Space(WorkspaceId),
    Fuxx,
}

/// The workspaces' colours, the same in the three popovers, and whose row the pointer is on.
#[derive(Debug, Default)]
pub(crate) struct Shades {
    spaces: Spaces<WorkspaceId>,
    /// A popover opened before anything was read: the first read gives the colours.
    due: bool,
    pointed: Option<Whose>,
}

impl Shades {
    /// A popover opens over workspaces `ranked` busiest first (none: nothing read yet).
    pub fn open(&mut self, ranked: Option<&[WorkspaceId]>) {
        self.pointed = None;
        self.due = true;
        if let Some(ranked) = ranked {
            self.read(ranked);
        }
    }

    /// A read with a popover open: no colour changes once they are given.
    pub fn read(&mut self, ranked: &[WorkspaceId]) {
        if std::mem::take(&mut self.due) {
            self.spaces = assign(&self.spaces, ranked);
        }
    }

    /// `ws`'s colour by its number; none: grey.
    pub fn of(&self, ws: WorkspaceId) -> Option<usize> {
        self.spaces.of(ws)
    }

    pub fn pointed(&self) -> Option<Whose> {
        self.pointed
    }

    /// The pointer came to `whose` rows, or left them; whether that changed anything.
    pub fn point(&mut self, whose: Whose, inside: bool) -> bool {
        let was = self.pointed;
        match inside {
            true => self.pointed = Some(whose),
            false => self.pointed = was.filter(|w| *w != whose),
        }
        self.pointed != was
    }
}

/// The cells' rise from the first to the end of the last, and a bar's glide to a new read.
pub(super) const RISE: Duration = Duration::from_millis(1000);
pub(super) const GLIDE: Duration = Duration::from_millis(500);

/// Since when a popover's view is on the screen: what moves, moves once.
#[derive(Debug, Default)]
pub(crate) struct Entrance {
    /// The popover opened (none: another view was shown since).
    opened: Option<Instant>,
    since: Option<Instant>,
}

impl Entrance {
    pub fn open(&mut self, now: Instant) {
        self.opened = Some(now);
        self.since = Some(now);
    }

    /// The popover's other view is shown.
    pub fn switch(&mut self, now: Instant) {
        self.opened = None;
        self.since = Some(now);
    }

    /// Whether the gauges' cells rise.
    pub fn rising(&self, now: Instant) -> bool {
        (self.opened).is_some_and(|at| now.saturating_duration_since(at) < RISE)
    }

    /// The number of the glide to the last `read`, while it lasts; none: the bars stand still.
    pub fn gliding(&self, read: Option<Instant>, now: Instant) -> Option<u64> {
        let (read, since) = (read?, self.since?);
        let new = read > since && now.saturating_duration_since(read) < GLIDE;
        new.then(|| read.duration_since(since).as_millis() as u64)
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;

//! One tab kind as its module registers it: how its data loads from the saved file and its view is made (at the first
//! frame that shows it), or that its host seats both (a terminal: it runs before its tab is there); what the chrome shows
//! for it (title, icon, mark, …); and what it does itself on a close, a rename or a drop. Plain functions over the host.
//! Must not: hold state.

use fuxx_base::ids::TabId;
use gpui::{App, Context, Window};

use super::{Fields, TabData, TabHandle, TabHost};
use crate::drag::PathDrop;

/// A kind's data from a saved tab's fields (none: they don't read).
pub type LoadFn = fn(&Fields) -> Option<Box<dyn TabData>>;

/// Whether a saved tab's fields read as a seated kind's.
pub type ReadsFn = fn(&Fields) -> bool;

/// A kind's view for tab `tab` showing `data`, made in the host's context (the host subscribes to it).
pub type MakeViewFn<H> =
    fn(&mut H, TabId, &dyn TabData, &mut Window, &mut Context<H>) -> Box<dyn TabHandle>;

/// How a kind closes tab `tab` itself, instead of the host's plain close; `ask`: it may ask first (an agent at work).
pub type CloseFn<H> = fn(&mut H, TabId, bool, &mut Window, &mut Context<H>);

/// Something a kind does to tab `tab` in the host's context (start renaming it).
pub type TabFn<H> = fn(&mut H, TabId, &mut Window, &mut Context<H>);

/// Whether closing tab `tab` now would end work its kind is doing.
pub type BusyFn<H> = fn(&H, TabId, &App) -> bool;

/// Paths dropped on tab `tab`'s pill: the kind takes them (an agent's box, as path pills).
pub type TakesPathsFn<H> = fn(&mut H, TabId, PathDrop, &mut Window, &mut Context<H>);

/// A kind's facts for tab `tab`, from the host's state and the tab's data.
pub type FactsFn<H> = fn(&H, TabId, &dyn TabData) -> <H as TabHost>::Facts;

/// Where a kind's data and view come from.
pub(super) enum Source<H: TabHost> {
    /// The registry loads its data and makes its view.
    Made {
        load: LoadFn,
        make_view: MakeViewFn<H>,
    },
    /// The host has both before the tab is there and seats them (`TabViews::seat`); the registry only says whether a
    /// saved tab reads.
    Seated { reads: ReadsFn },
}

/// One kind, as its module registers it: `Kind::new(..)` or `Kind::seated(..)`, plus `closes_with` / `renames_with` /
/// `asks_while` / `takes_paths` when it has them.
pub struct Kind<H: TabHost> {
    pub name: &'static str,
    pub(super) source: Source<H>,
    /// What the chrome shows for tab `tab`, now: from the host's state and the tab's data, never from a view (the
    /// chrome asks while it draws, with no context to read one).
    pub facts: FactsFn<H>,
    /// Closes the kind's own tabs (none: the host's plain close).
    pub close: Option<CloseFn<H>>,
    /// Starts renaming one of its tabs (none: its tabs have no name to change).
    pub rename: Option<TabFn<H>>,
    /// Closing one of its tabs may end work (Close Tab asks first when the person wants it to), and whether it would now
    /// (none: closing never ends work).
    pub busy: Option<BusyFn<H>>,
    /// Takes paths dropped on one of its tabs (none: it takes none).
    pub takes_paths: Option<TakesPathsFn<H>>,
}

impl<H: TabHost> Kind<H> {
    /// A kind the registry makes: `load` reads its data, `make_view` its view.
    pub fn new(
        name: &'static str,
        load: LoadFn,
        make_view: MakeViewFn<H>,
        facts: FactsFn<H>,
    ) -> Self {
        Self::from_source(name, Source::Made { load, make_view }, facts)
    }

    /// A kind its host seats; `reads`: whether a saved tab's fields are its.
    pub fn seated(name: &'static str, reads: ReadsFn, facts: FactsFn<H>) -> Self {
        Self::from_source(name, Source::Seated { reads }, facts)
    }

    fn from_source(name: &'static str, source: Source<H>, facts: FactsFn<H>) -> Self {
        Self {
            name,
            source,
            facts,
            close: None,
            rename: None,
            busy: None,
            takes_paths: None,
        }
    }

    /// How its view is made (none: its host seats it).
    pub fn make_view(&self) -> Option<MakeViewFn<H>> {
        match self.source {
            Source::Made { make_view, .. } => Some(make_view),
            Source::Seated { .. } => None,
        }
    }

    #[must_use]
    pub fn closes_with(mut self, close: CloseFn<H>) -> Self {
        self.close = Some(close);
        self
    }

    #[must_use]
    pub fn renames_with(mut self, rename: TabFn<H>) -> Self {
        self.rename = Some(rename);
        self
    }

    #[must_use]
    pub fn asks_while(mut self, busy: BusyFn<H>) -> Self {
        self.busy = Some(busy);
        self
    }

    #[must_use]
    pub fn takes_paths(mut self, take: TakesPathsFn<H>) -> Self {
        self.takes_paths = Some(take);
        self
    }
}

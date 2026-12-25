//! The tab kinds a host knows: for each, how its data loads from the saved file, how its view is made (at the first
//! frame that shows it), and what the chrome shows for it (title, icon, mark, …), answered from wherever the kind keeps
//! that today. Generic over the host (the app's workspace), so this crate names no app type. Must not: hold a kind's
//! state; each answer is computed when asked, so nothing can go stale.

use std::collections::HashMap;

use fuxx_base::ids::TabId;
use gpui::{App, Context, Window};

use super::{Fields, TabData, TabHandle};

/// The app side of the registry: what the chrome shows for a tab (its own type until the chrome moves here).
pub trait TabHost: 'static {
    type Facts;
}

/// A kind's data from a saved tab's fields (none: they don't read).
pub type LoadFn = fn(&Fields) -> Option<Box<dyn TabData>>;

/// A kind's view for tab `tab` showing `data`, made in the host's context (the host subscribes to it).
pub type MakeViewFn<H> =
    fn(&mut H, TabId, &dyn TabData, &mut Window, &mut Context<H>) -> Box<dyn TabHandle>;

/// How a kind closes tab `tab` itself, instead of the host's plain close; `ask`: it may ask first (an agent at work).
pub type CloseFn<H> = fn(&mut H, TabId, bool, &mut Window, &mut Context<H>);

/// Something a kind does to tab `tab` in the host's context (start renaming it).
pub type TabFn<H> = fn(&mut H, TabId, &mut Window, &mut Context<H>);

/// Whether closing tab `tab` now would end work its kind is doing.
pub type BusyFn<H> = fn(&H, TabId, &App) -> bool;

/// A kind's facts for tab `tab`, from the host's state and the tab's data.
pub type FactsFn<H> = fn(&H, TabId, &dyn TabData) -> <H as TabHost>::Facts;

/// One kind, as its module registers it: `Kind::new(..)`, plus `closes_with` / `renames_with` / `asks_while` when it
/// has them.
pub struct Kind<H: TabHost> {
    pub name: &'static str,
    pub load: LoadFn,
    pub make_view: MakeViewFn<H>,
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
}

impl<H: TabHost> Kind<H> {
    pub fn new(
        name: &'static str,
        load: LoadFn,
        make_view: MakeViewFn<H>,
        facts: FactsFn<H>,
    ) -> Self {
        Self {
            name,
            load,
            make_view,
            facts,
            close: None,
            rename: None,
            busy: None,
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
}

pub struct TabRegistry<H: TabHost> {
    kinds: HashMap<&'static str, Kind<H>>,
}

impl<H: TabHost> Default for TabRegistry<H> {
    fn default() -> Self {
        Self {
            kinds: HashMap::new(),
        }
    }
}

impl<H: TabHost> TabRegistry<H> {
    pub fn register(&mut self, kind: Kind<H>) {
        self.kinds.insert(kind.name, kind);
    }

    pub fn knows(&self, kind: &str) -> bool {
        self.kinds.contains_key(kind)
    }

    pub fn load(&self, kind: &str, data: &Fields) -> Option<Box<dyn TabData>> {
        (self.kinds.get(kind)?.load)(data)
    }

    /// Kind `name` as registered (its functions are plain pointers: copy one out to call it with the host).
    pub fn kind(&self, name: &str) -> Option<&Kind<H>> {
        self.kinds.get(name)
    }

    pub fn facts(&self, host: &H, tab: TabId, data: &dyn TabData) -> Option<H::Facts> {
        Some((self.kinds.get(data.kind())?.facts)(host, tab, data))
    }
}

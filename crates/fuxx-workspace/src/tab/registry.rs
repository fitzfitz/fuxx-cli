//! The tab kinds a host knows: for each, how its data loads from the saved file, how its view is made (at the first
//! frame that shows it), and what the chrome shows for it (title, icon, mark, …), answered from wherever the kind keeps
//! that today. Generic over the host (the app's workspace), so this crate names no app type. Must not: hold a kind's
//! state; each answer is computed when asked, so nothing can go stale.

use std::collections::HashMap;

use fuxx_base::ids::TabId;
use gpui::{App, Context, Window};
use serde_json::{Map, Value};

use super::{TabData, TabHandle};

/// The app side of the registry: what the chrome shows for a tab (its own type until the chrome moves here).
pub trait TabHost: 'static {
    type Facts;
}

/// One kind, as its module registers it.
pub struct Kind<H: TabHost> {
    pub name: &'static str,
    /// Its data from a saved tab's fields (none: they don't read).
    pub load: fn(&Map<String, Value>) -> Option<Box<dyn TabData>>,
    /// Its view for tab `tab` showing `data`, made in the host's context (the host subscribes to it).
    pub make_view:
        fn(&mut H, TabId, &dyn TabData, &mut Window, &mut Context<H>) -> Box<dyn TabHandle>,
    /// What the chrome shows for tab `tab`, now.
    pub facts: fn(&H, TabId, &dyn TabData, &App) -> H::Facts,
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

impl<H: TabHost> gpui::Global for TabRegistry<H> {}

impl<H: TabHost> TabRegistry<H> {
    pub fn register(&mut self, kind: Kind<H>) {
        self.kinds.insert(kind.name, kind);
    }

    pub fn knows(&self, kind: &str) -> bool {
        self.kinds.contains_key(kind)
    }

    pub fn load(&self, kind: &str, data: &Map<String, Value>) -> Option<Box<dyn TabData>> {
        (self.kinds.get(kind)?.load)(data)
    }

    pub fn make_view(
        &self,
        host: &mut H,
        tab: TabId,
        data: &dyn TabData,
        window: &mut Window,
        cx: &mut Context<H>,
    ) -> Option<Box<dyn TabHandle>> {
        let kind = self.kinds.get(data.kind())?;
        Some((kind.make_view)(host, tab, data, window, cx))
    }

    pub fn facts(&self, host: &H, tab: TabId, data: &dyn TabData, cx: &App) -> Option<H::Facts> {
        Some((self.kinds.get(data.kind())?.facts)(host, tab, data, cx))
    }
}

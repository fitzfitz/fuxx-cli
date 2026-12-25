//! The tab kinds a host knows, each as its module registers it (`Kind`): its data from the saved file, whether a saved tab
//! reads, and what the chrome shows for a tab, answered from wherever the kind keeps that today. Generic over the host
//! (the app's workspace), so this crate names no app type. Must not: hold a kind's state; each answer is computed when
//! asked, so nothing can go stale.

use std::collections::HashMap;

use fuxx_base::ids::TabId;

use super::kind::{Kind, Source};
use super::{Fields, TabData};

/// The app side of the registry: what the chrome shows for a tab (its own type until the chrome moves here).
pub trait TabHost: 'static {
    type Facts;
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

    /// A saved tab's data; none for a kind it doesn't know or its host seats, or fields that don't read.
    pub fn load(&self, kind: &str, data: &Fields) -> Option<Box<dyn TabData>> {
        match self.kinds.get(kind)?.source {
            Source::Made { load, .. } => load(data),
            Source::Seated { .. } => None,
        }
    }

    /// Whether a saved tab of `kind` with fields `data` is one this host can show.
    pub fn reads(&self, kind: &str, data: &Fields) -> bool {
        match self.kinds.get(kind).map(|k| &k.source) {
            Some(Source::Made { load, .. }) => load(data).is_some(),
            Some(Source::Seated { reads }) => reads(data),
            None => false,
        }
    }

    /// Kind `name` as registered (its functions are plain pointers: copy one out to call it with the host).
    pub fn kind(&self, name: &str) -> Option<&Kind<H>> {
        self.kinds.get(name)
    }

    pub fn facts(&self, host: &H, tab: TabId, data: &dyn TabData) -> Option<H::Facts> {
        Some((self.kinds.get(data.kind())?.facts)(host, tab, data))
    }
}

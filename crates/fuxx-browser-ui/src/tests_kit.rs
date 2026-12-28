//! What the crate's tests share: a tab of some other kind, since a layout's other tabs are other features'. Tests only.

use fuxx_workspace::tab::TabData;
use serde::{Deserialize, Serialize};

/// A tab that isn't a browser's; its number tells two apart.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Other(pub u64);

fuxx_workspace::serde_tab_data!(Other, "other");

impl Other {
    pub(crate) fn boxed(id: u64) -> Box<dyn TabData> {
        Box::new(Self(id))
    }
}

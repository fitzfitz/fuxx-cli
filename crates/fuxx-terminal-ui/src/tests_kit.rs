//! What the crate's tests share: a terminal's tab, a tab of some other kind (a layout's other tabs are other features'),
//! and a layout's shape. Tests only.

use fuxx_workspace::model::Model;
use fuxx_workspace::tab::{SavedTab, TabData, fields_of};
use serde::{Deserialize, Serialize};

use crate::layout::TerminalData;

/// A tab that isn't a terminal's; its number tells two apart.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Other {
    n: u64,
}

fuxx_workspace::serde_tab_data!(Other, "other");

pub(crate) fn term(id: u64) -> Box<dyn TabData> {
    TerminalData::boxed(id)
}

pub(crate) fn other(n: u64) -> Box<dyn TabData> {
    Box::new(Other { n })
}

/// `other(n)` as the file keeps it.
pub(crate) fn saved_other(n: u64) -> SavedTab {
    SavedTab {
        kind: "other".to_string(),
        data: fields_of(&Other { n }),
    }
}

/// The model holds its own rules.
pub(crate) fn ok(m: &Model) {
    m.check().unwrap_or_else(|e| panic!("{e}"));
}

/// Each workspace's tabs, by pane in reading order.
pub(crate) fn shape(m: &Model) -> Vec<Vec<Vec<Box<dyn TabData>>>> {
    m.workspaces()
        .iter()
        .map(|w| {
            let panes = w.layout.leaves().into_iter();
            panes
                .filter_map(|id| w.pane(id))
                .map(|p| p.tabs.iter().map(|t| t.data.clone_box()).collect())
                .collect()
        })
        .collect()
}

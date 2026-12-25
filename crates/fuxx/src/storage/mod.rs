//! Storage (M11be, note 112): what fuxx and its agents keep on this Mac, for Settings → Storage.
//! This file is the door. Must not: delete anything but fuxx's temp folders and downloaded
//! updates, or follow a link while measuring.

// Used by the page (Task 4); until then, nothing outside calls in.
#[allow(dead_code)]
mod measure;
#[allow(dead_code)]
mod places;
#[allow(dead_code)]
mod rows;
#[allow(dead_code)]
mod state;

#[allow(unused_imports)]
pub(crate) use places::{AgentPlaces, FuxxPlace, Project, agent_places, fuxx_places, projects};
#[allow(unused_imports)]
pub(crate) use rows::{CLAUDE_SESSIONS, Clean, Row, storage_rows};
#[allow(unused_imports)]
pub(crate) use state::{Measured, PlaceKey, Places, StorageState};

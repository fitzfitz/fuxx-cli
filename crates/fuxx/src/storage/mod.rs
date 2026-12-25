//! Storage (M11be, note 112): what fuxx and its agents keep on this Mac, for Settings → Storage.
//! This file is the door. Must not: delete anything but fuxx's temp folders and downloaded
//! updates, or follow a link while measuring.

// Used by the page (Task 4); until then, nothing outside calls in.
#[allow(dead_code)]
mod places;

#[allow(unused_imports)]
pub(crate) use places::{AgentPlaces, FuxxPlace, Project, agent_places, fuxx_places, projects};

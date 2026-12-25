//! Storage (M11be, note 112): what fuxx and its agents keep on this Mac, for Settings → Storage.
//! This file is the door. Must not: delete anything but fuxx's temp folders and downloaded
//! updates, or follow a link while measuring.

mod clean;
mod folders;
mod measure;
mod page;
mod places;
mod rows;
mod state;

pub(crate) use page::{ManageSessions, StoragePage};
#[cfg(any(test, feature = "ui-shots"))]
pub(crate) use places::{AgentPlaces, FuxxPlace, Project};
#[cfg(feature = "ui-shots")]
pub(crate) use state::PlaceKey;
#[cfg(any(test, feature = "ui-shots"))]
pub(crate) use state::{Measured, Places};

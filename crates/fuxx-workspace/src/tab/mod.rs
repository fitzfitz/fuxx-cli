//! The tab registry (Arch 3b): a tab's data in the layout (`TabData`), its view (`TabItem`, held as a `TabHandle`),
//! its saved form (`SavedTab`), the views the shell holds (`TabViews`), and the kinds the host knows (`TabRegistry`).
//! Must not: name a tab kind; a kind's own questions stay with the kind (it downcasts its data or its view).

mod data;
mod handle;
mod item;
mod kind;
mod registry;
mod saved;
mod views;

pub use data::{TabData, data_as, data_as_mut};
pub use handle::{TabHandle, downcast};
pub use item::{Close, RenderPolicy, TabItem, render_policy};
pub use kind::{BusyFn, CloseFn, FactsFn, Kind, LoadFn, MakeViewFn, ReadsFn, TabFn, TakesPathsFn};
pub use registry::{TabHost, TabRegistry};
pub use saved::{Fields, SaveSink, SavedTab, fields_of, load_as};
pub use views::TabViews;

#[cfg(test)]
#[path = "data_tests.rs"]
mod data_tests;
#[cfg(test)]
#[path = "fake_tests.rs"]
pub(crate) mod fake_tests;
#[cfg(test)]
#[path = "registry_tests.rs"]
mod registry_tests;
#[cfg(test)]
#[path = "saved_tests.rs"]
mod saved_tests;
#[cfg(test)]
#[path = "views_tests.rs"]
mod views_tests;

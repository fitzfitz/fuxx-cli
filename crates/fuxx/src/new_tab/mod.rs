//! Making a new tab: the pane bar's + menu, ⌘T's New Tab page and what they open. This file is the door. Must not: hold any of it.

mod agents;
mod choosing;
mod last;
mod menu;
mod model;
mod open;
pub(crate) mod page;
mod results;
mod rows;

pub(crate) use agents::MenuAgents;
pub(crate) use menu::{IconNext, IconPrev, OpenNewTabMenu, SelectNext, SelectPrev};
pub(crate) use model::AgentRow;
pub(crate) use open::PresetTab;

#[cfg(feature = "ui-shots")]
pub(crate) use menu::NewTabMenu;
#[cfg(feature = "ui-shots")]
pub(crate) use model::{Choice, Lit, MenuModel, NOT_INSTALLED, NewKind, NewTabPlan};
#[cfg(feature = "ui-shots")]
pub(crate) use results::{Item, Line};

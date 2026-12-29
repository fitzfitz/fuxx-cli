//! Making a new tab: the pane bar's + menu and what ⌘T makes. This file is the door. Must not: hold any of it.

mod agents;
mod menu;
mod model;
mod open;
mod results;

pub(crate) use agents::MenuAgents;
pub(crate) use menu::{IconNext, IconPrev, OpenNewTabMenu, SelectNext, SelectPrev};
pub(crate) use model::{AgentRow, NewTabPlan, plan_like};

#[cfg(feature = "ui-shots")]
pub(crate) use menu::NewTabMenu;
#[cfg(feature = "ui-shots")]
pub(crate) use model::{Lit, MenuModel, NOT_INSTALLED, NewKind};
#[cfg(feature = "ui-shots")]
pub(crate) use results::{Item, Line};

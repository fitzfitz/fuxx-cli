//! The accounts services: the accounts global, and what an account means when an agent starts (its environment). Must not: draw anything.

mod env;
mod store;

pub(crate) use env::{account_for_tab, can_add, env_for, start_env};
pub(crate) use store::{Store, init, tab_start};

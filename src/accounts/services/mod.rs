//! The accounts services: the accounts global, and what an account means when an agent starts (its environment). Must not: draw anything.

mod env;
mod probe;
mod signin;
mod store;

pub(crate) use env::{account_for_tab, can_add, env_for, start_env};
pub(crate) use probe::{read_status, run_command};
pub(crate) use signin::{prepare_folder, sign_in_line, sign_ins};
pub(crate) use store::{Store, init, refresh, tab_start};

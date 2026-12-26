//! The accounts services: the accounts global, what an account means when an agent starts (its environment), signing
//! in, reading statuses and removing accounts. Must not: draw anything.

mod delete;
mod env;
mod probe;
mod remove;
mod signin;
mod store;
mod tabs;

pub(crate) use delete::delete_folder;
pub(crate) use env::{account_for_tab, can_add, env_for, start_env};
#[cfg(test)]
pub(crate) use probe::run_command;
pub(crate) use probe::{read_status, run_for_why};
pub(crate) use remove::remove;
#[cfg(test)]
pub(crate) use remove::{delete_after, plan_removal};
#[cfg(test)]
pub(crate) use signin::sign_in_line;
pub(crate) use signin::{
    account_note, agent_of_command, login_command, needs_login, prepare_folder, sign_in_launch,
    sign_ins, with_env,
};
pub(crate) use store::{Store, active_env, init, probe, refresh, switch};
pub(crate) use tabs::{account_of, on_active, tab_start};

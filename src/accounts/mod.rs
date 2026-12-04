//! Accounts (M11aw, note 97): several logins per agent, each in its own folder under `~/.config/fuxx/accounts/`, one
//! active per agent. fuxx stores no secrets: each agent keeps its own login in the folder it is pointed at. This file
//! is the door. Must not: read or write an agent's credentials.

mod model;
mod services;

pub(crate) use model::status;
pub(crate) use model::{AccountId, Accounts, AccountsError, How, Shown, Status, Statuses};
pub(crate) use services::{
    Store, account_for_tab, can_add, env_for, init, prepare_folder, read_status, refresh,
    run_command, sign_in_line, sign_ins, start_env, tab_start,
};

#[cfg(test)]
mod tests;

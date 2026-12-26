//! Accounts (M11aw, note 97): several logins per agent, each in its own folder under `~/.config/fuxx/accounts/`, one
//! active per agent. fuxx stores no secrets: each agent keeps its own login in the folder it is pointed at. This file
//! is the door. Must not: read or write an agent's credentials.

mod model;
mod services;
mod views;

pub(crate) use model::status;
pub(crate) use model::{
    ACCOUNTS, AccountId, AccountRow, Accounts, AccountsError, How, LOG_IN, Login, RemoveAsk,
    SYSTEM, Shown, SignInAsk, SignInWaits, Status, Statuses, Wait, can_sign_in, login_line,
    next_label, retry_tab, rows,
};
pub(crate) use services::{
    Store, account_note, account_of, active_env, agent_of_command, can_add, init, login_command,
    needs_login, on_active, prepare_folder, probe, refresh, remove, sign_in_launch, sign_ins,
    switch, tab_start, with_env,
};
pub(crate) use views::{
    AgentsPage, active_status, check_found, login_beside, popover_row, quiet, row_box,
};

// What only the tests reach from outside the feature.
#[cfg(test)]
pub(crate) use model::status_words;
#[cfg(test)]
pub(crate) use services::{
    account_for_tab, delete_after, delete_folder, env_for, plan_removal, read_status, run_command,
    sign_in_line, start_env,
};

#[cfg(test)]
mod tests;

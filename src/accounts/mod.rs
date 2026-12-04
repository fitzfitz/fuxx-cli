//! Accounts (M11aw, note 97): several logins per agent, each in its own folder under `~/.config/fuxx/accounts/`, one
//! active per agent. fuxx stores no secrets: each agent keeps its own login in the folder it is pointed at. This file
//! is the door. Must not: read or write an agent's credentials.

mod model;

pub(crate) use model::status;
pub(crate) use model::{AccountId, Accounts, AccountsError, How, Status};

#[cfg(test)]
mod tests;

//! The accounts model: the accounts file and the login statuses. Pure apart from the file's own load and save. Must
//! not: start processes or touch an agent's folders.

mod file;
mod shown;
pub(crate) mod status;

pub(crate) use file::{AccountId, Accounts, AccountsError};
pub(crate) use shown::{Shown, Statuses};
pub(crate) use status::{How, Status};

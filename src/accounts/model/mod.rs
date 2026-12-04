//! The accounts model: the accounts file and the login statuses. Pure apart from the file's own load and save. Must
//! not: start processes or touch an agent's folders.

mod file;
mod login;
mod rows;
mod shown;
pub(crate) mod status;

pub(crate) use file::{AccountId, Accounts, AccountsError};
pub(crate) use login::{SignInAsk, SignInWaits, Wait, can_sign_in, retry_tab};
#[cfg(test)]
pub(crate) use rows::status_words;
pub(crate) use rows::{
    ACCOUNTS, AccountRow, LOG_IN, Login, RemoveAsk, SYSTEM, login_line, next_label, rows,
};
pub(crate) use shown::{Shown, Statuses};
pub(crate) use status::{How, Status};

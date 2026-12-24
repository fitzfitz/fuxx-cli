//! The bot tokens in the macOS Keychain (service `fuxx.flying-fuxx`, one account per app: `telegram`, `discord`), through the system's
//! `security` tool. Saving hands it the token on stdin (`security -i`, its interactive mode), never as an
//! argument, so no process list shows it; reading prints it on `security`'s stdout, which only fuxx reads.

use crate::{ChatKind, RemoteError, Token};
use fuxx_base::proc::{self, Ran};
use std::process::Command;
use std::time::Duration;

const SECURITY: &str = "/usr/bin/security";
const SERVICE: &str = "fuxx.flying-fuxx";
const CAP: Duration = Duration::from_secs(10);
/// `security`'s exit when the item isn't there.
const NOT_FOUND: i32 = 44;

pub(crate) const SAVE_ARGS: [&str; 1] = ["-i"];

/// The app's Keychain account.
fn account(kind: ChatKind) -> &'static str {
    match kind {
        ChatKind::Telegram => "telegram",
        ChatKind::Discord => "discord",
    }
}

pub(crate) fn find_args(kind: ChatKind) -> [&'static str; 6] {
    [
        "find-generic-password",
        "-s",
        SERVICE,
        "-a",
        account(kind),
        "-w",
    ]
}

pub(crate) fn forget_args(kind: ChatKind) -> [&'static str; 5] {
    [
        "delete-generic-password",
        "-s",
        SERVICE,
        "-a",
        account(kind),
    ]
}

/// Keeps `token` under its app (replacing one kept before); checked by reading it back.
pub fn save(token: &Token) -> Result<(), RemoteError> {
    let ran = run(&SAVE_ARGS, Some(save_script(token).as_bytes()));
    if !matches!(ran, Ran::Exited(Some(0), _)) {
        return Err(RemoteError::Keychain("it didn't take the token".into()));
    }
    match load(token.kind()) {
        Some(kept) if kept == *token => Ok(()),
        _ => Err(RemoteError::Keychain("the token didn't stay".into())),
    }
}

/// `kind`'s kept token, if there is one (and it still reads as one).
pub fn load(kind: ChatKind) -> Option<Token> {
    match run(&find_args(kind), None) {
        Ran::Exited(Some(0), out) => Token::parse(kind, &out).ok(),
        _ => None,
    }
}

/// Removes `kind`'s kept token; fine when there is none.
pub fn forget(kind: ChatKind) -> Result<(), RemoteError> {
    match run(&forget_args(kind), None) {
        Ran::Exited(Some(0 | NOT_FOUND), _) => Ok(()),
        _ => Err(RemoteError::Keychain("it didn't remove the token".into())),
    }
}

/// What `security -i` reads: one command, the token quoted (a checked token has no quote or space).
pub(crate) fn save_script(token: &Token) -> String {
    format!(
        "add-generic-password -U -s {SERVICE} -a {} -w \"{}\"\n",
        account(token.kind()),
        token.secret()
    )
}

fn run(args: &[&str], input: Option<&[u8]>) -> Ran {
    let mut command = Command::new(SECURITY);
    command.args(args);
    proc::run_capped_outcome(command, input, CAP)
}

#[cfg(test)]
#[path = "keychain_tests.rs"]
mod tests;

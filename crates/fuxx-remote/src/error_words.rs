//! Each app's words for an error: Telegram's are `Display`'s; Discord's name Discord's things (a server, a channel,
//! a thread, the Developer Portal) and never Telegram's.

use crate::{ChatKind, RemoteError};

impl RemoteError {
    /// What Settings shows for this error on `kind`.
    pub fn words(&self, kind: ChatKind) -> String {
        match kind {
            ChatKind::Telegram => self.to_string(),
            ChatKind::Discord => discord(self),
        }
    }
}

fn discord(e: &RemoteError) -> String {
    match e {
        RemoteError::ThreadsOff => "Threads can't be made in this channel. Use a text channel, then pair again.".into(),
        RemoteError::NotAdmin => {
            "The bot lacks a permission it needs in this channel. Give it back, then pair again.".into()
        }
        RemoteError::NotAlone => {
            "Anyone in this server could read your agents. Use a server with only you and the bot.".into()
        }
        RemoteError::BadToken => {
            "That isn't a bot token (copy it from the Bot page of your app in the Discord Developer Portal).".into()
        }
        RemoteError::Offline => "Offline, or Discord can't be reached.".into(),
        RemoteError::TokenRevoked => {
            "The bot's token no longer works (reset in the Developer Portal?). Paste a new one.".into()
        }
        RemoteError::Kicked => "The bot was removed from the server.".into(),
        RemoteError::Moved(_) => "The channel moved. Pair again.".into(),
        RemoteError::TooFast { wait } => format!("Discord asked fuxx to slow down for {wait} s."),
        RemoteError::ThreadClosed => "The thread is closed.".into(),
        RemoteError::ThreadGone => "The thread is gone.".into(),
        RemoteError::Api { code, about } => format!("Discord answered {code}: {about}"),
        RemoteError::Conflict
        | RemoteError::Keychain(_)
        | RemoteError::NotTextChannel
        | RemoteError::OtherServers(_)
        | RemoteError::MissingPermission(_)
        | RemoteError::IntentsOff
        | RemoteError::ChannelGone => e.to_string(),
    }
}

#[cfg(test)]
#[path = "error_words_tests.rs"]
mod tests;

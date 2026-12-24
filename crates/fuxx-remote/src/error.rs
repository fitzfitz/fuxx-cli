//! What can go wrong between fuxx and the chat app. `Display` is Telegram's words (and the words of what only Discord
//! has); `words` (in `error_words.rs`) gives each app its own, for Settings.

/// A remote failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RemoteError {
    #[error("This group has Topics off. Turn Topics on in the group's settings, then pair again.")]
    ThreadsOff,
    #[error(
        "The bot isn't an admin with Manage topics in this group. Make it one, then pair again."
    )]
    NotAdmin,
    #[error("Anyone in this group could read your agents. Use a group with only you and the bot.")]
    NotAlone,
    #[error("That isn't a bot token (it looks like 123456:ABC…, from @BotFather).")]
    BadToken,
    #[error("Offline, or Telegram can't be reached.")]
    Offline,
    #[error("The bot's token no longer works (revoked in @BotFather?). Paste a new one.")]
    TokenRevoked,
    #[error("The bot was removed from the group or lost its admin rights.")]
    Kicked,
    #[error("The group was upgraded and has a new id. Pair again.")]
    Moved(crate::ChatId),
    #[error(
        "Another program is reading this bot's messages (fuxx on another Mac?). Stop it, then Pair again."
    )]
    Conflict,
    #[error("Telegram asked fuxx to slow down for {wait} s.")]
    TooFast { wait: u16 },
    #[error("The topic is closed.")]
    ThreadClosed,
    #[error("The topic is gone.")]
    ThreadGone,
    #[error("Telegram answered {code}: {about}")]
    Api { code: u16, about: String },
    #[error("The Keychain said: {0}")]
    Keychain(String),
    #[error("This isn't a text channel. Send the code in a text channel of your server.")]
    NotTextChannel,
    #[error("The bot is also in {}. Remove it from them (or make a new bot for fuxx), then pair again.", .0.join(", "))]
    OtherServers(Vec<String>),
    #[error("The bot lacks the {0} permission in this channel. Give it back, then pair again.")]
    MissingPermission(String),
    #[error(
        "The bot needs the Message Content and Server Members intents. Turn both on in the Developer Portal's Bot page, then pair again."
    )]
    IntentsOff,
    #[error("The channel fuxx posts in was deleted. Pair again in a text channel.")]
    ChannelGone,
}

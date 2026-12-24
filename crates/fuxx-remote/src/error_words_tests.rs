//! Each app's words: Discord's never name a Telegram thing; Telegram's are today's.

use crate::{ChatId, ChatKind, RemoteError};

fn every() -> Vec<RemoteError> {
    vec![
        RemoteError::ThreadsOff,
        RemoteError::NotAdmin,
        RemoteError::NotAlone,
        RemoteError::BadToken,
        RemoteError::Offline,
        RemoteError::TokenRevoked,
        RemoteError::Kicked,
        RemoteError::Moved(ChatId(-1)),
        RemoteError::Conflict,
        RemoteError::TooFast { wait: 3 },
        RemoteError::ThreadClosed,
        RemoteError::ThreadGone,
        RemoteError::Api {
            code: 400,
            about: "no".into(),
        },
        RemoteError::Keychain("locked".into()),
        RemoteError::NotTextChannel,
        RemoteError::OtherServers(vec!["Lab".into(), "Home".into()]),
        RemoteError::MissingPermission("Send Messages".into()),
        RemoteError::IntentsOff,
        RemoteError::ChannelGone,
    ]
}

#[test]
fn discord_words_name_no_telegram_thing() {
    for e in every() {
        let words = e.words(ChatKind::Discord);
        for telegram in ["@BotFather", "Telegram", "Topics", "group"] {
            assert!(!words.contains(telegram), "{e:?}: {words}");
        }
        assert_eq!(e.words(ChatKind::Telegram), e.to_string());
    }
}

#[test]
fn discord_words_name_what_to_fix() {
    assert!(
        RemoteError::OtherServers(vec!["Lab".into(), "Home".into()])
            .words(ChatKind::Discord)
            .contains("Lab, Home")
    );
    assert!(
        RemoteError::MissingPermission("Send Messages".into())
            .words(ChatKind::Discord)
            .contains("Send Messages")
    );
    assert!(
        RemoteError::Offline
            .words(ChatKind::Discord)
            .contains("Discord")
    );
}

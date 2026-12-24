//! Discord's shapes, read from recorded payloads (scrubbed: made-up ids and names).

use super::*;

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/discord/",
            $name,
            ".json"
        ))
    };
}

/// The fixture's payload, and its `d` read as `T`.
fn read<T: serde::de::DeserializeOwned>(text: &str, name: &str) -> (Payload, T) {
    let payload: Payload = serde_json::from_str(text).expect("a payload");
    assert_eq!(payload.op, 0);
    assert_eq!(payload.t.as_deref(), Some(name));
    let d = serde_json::from_value(payload.d.clone()).expect(name);
    (payload, d)
}

#[test]
fn ready_parses() {
    let (payload, ready): (_, Ready) = read(fixture!("ready"), "READY");
    assert_eq!(payload.s, Some(1));
    assert_eq!(ready.user.id, Snowflake(1_100_000_000_000_000_001));
    assert!(ready.user.bot);
    assert_eq!(ready.user.username, "fuxx-bot");
    assert_eq!(
        ready.guilds.iter().map(|g| g.id.0).collect::<Vec<_>>(),
        [1_200_000_000_000_000_001]
    );
    assert_eq!(ready.session_id, "session-1");
    assert_eq!(
        ready.resume_gateway_url,
        "wss://gateway-us-east1-b.discord.gg"
    );
}

#[test]
fn messages_parse() {
    let (_, m): (_, Message) = read(fixture!("message_create"), "MESSAGE_CREATE");
    assert_eq!(m.id, Snowflake(1_400_000_000_000_000_001));
    assert_eq!(m.channel_id, Snowflake(1_300_000_000_000_000_002));
    assert_eq!(m.guild_id, Some(Snowflake(1_200_000_000_000_000_001)));
    assert_eq!(
        m.author.as_ref().map(|a| (a.id.0, a.bot)),
        Some((1_100_000_000_000_000_002, false))
    );
    assert_eq!(m.content, "run the tests");
    assert!(m.attachments.is_empty() && m.sticker_items.is_empty());
    let (_, m): (_, Message) = read(fixture!("message_update"), "MESSAGE_UPDATE");
    assert_eq!(m.content, "run the tests again");
}

#[test]
fn interactions_parse() {
    let (_, tap): (_, Interaction) = read(fixture!("interaction_button"), "INTERACTION_CREATE");
    assert_eq!(tap.kind, 3);
    assert_eq!(tap.id, Snowflake(1_500_000_000_000_000_001));
    assert_eq!(tap.guild_id, Some(Snowflake(1_200_000_000_000_000_001)));
    assert_eq!(tap.channel_id, Some(Snowflake(1_300_000_000_000_000_002)));
    assert!(
        tap.user.is_none(),
        "in a server the person comes as `member`"
    );
    assert_eq!(tap.token, "interaction-token-1");
    assert_eq!(tap.application_id, Snowflake(1_100_000_000_000_000_001));
    assert_eq!(
        tap.member.as_ref().map(|m| m.user.id.0),
        Some(1_100_000_000_000_000_002)
    );
    let data = tap.data.expect("data");
    assert_eq!(data.custom_id.as_deref(), Some("7:1"));
    assert_eq!(
        tap.message.map(|m| (m.id.0, m.channel_id.0)),
        Some((1_400_000_000_000_000_009, 1_300_000_000_000_000_002))
    );
    let (_, command): (_, Interaction) =
        read(fixture!("interaction_command"), "INTERACTION_CREATE");
    assert_eq!(command.kind, 2);
    let data = command.data.expect("data");
    assert_eq!(data.name.as_deref(), Some("model"));
    assert_eq!(data.options[0].name, "name");
    assert_eq!(data.options[0].value, serde_json::json!("opus"));
}

#[test]
fn guilds_and_channels_parse() {
    let (_, g): (_, GuildCreate) = read(fixture!("guild_create"), "GUILD_CREATE");
    assert_eq!(
        (g.id.0, g.name.as_str(), g.member_count),
        (1_200_000_000_000_000_001, "fuxx", Some(2))
    );
    assert_eq!(
        g.channels.iter().map(|c| c.kind).collect::<Vec<_>>(),
        [0, 2]
    );
    assert_eq!(
        g.threads[0].parent_id,
        Some(Snowflake(1_300_000_000_000_000_001))
    );
    let (_, gone): (_, GuildDelete) = read(fixture!("guild_delete"), "GUILD_DELETE");
    assert_eq!(
        (gone.id.0, gone.unavailable),
        (1_200_000_000_000_000_001, None)
    );
    let (_, joined): (_, GuildMemberAdd) = read(fixture!("guild_member_add"), "GUILD_MEMBER_ADD");
    assert_eq!(
        (joined.guild_id.0, joined.user.id.0),
        (1_200_000_000_000_000_001, 1_100_000_000_000_000_003)
    );
    let (_, deleted): (_, Channel) = read(fixture!("channel_delete"), "CHANNEL_DELETE");
    assert_eq!((deleted.id.0, deleted.kind), (1_300_000_000_000_000_001, 0));
    let (_, thread): (_, Channel) = read(fixture!("thread_create"), "THREAD_CREATE");
    assert_eq!(thread.kind, 11);
    assert_eq!(thread.guild_id, Some(Snowflake(1_200_000_000_000_000_001)));
    assert_eq!(thread.name.as_deref(), Some("✈ api · codex"));
}

#[test]
fn snowflakes_tell_when() {
    assert_eq!(snowflake_secs(175_928_847_299_117_063), 1_462_015_105);
    assert_eq!(
        serde_json::from_str::<Snowflake>("\"42\"").ok(),
        Some(Snowflake(42))
    );
    assert_eq!(
        serde_json::from_str::<Snowflake>("42").ok(),
        Some(Snowflake(42))
    );
    assert!(serde_json::from_str::<Snowflake>("\"x\"").is_err());
}

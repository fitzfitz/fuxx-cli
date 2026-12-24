//! The bot's permissions in a channel, by Discord's rule: the server owner has all; else @everyone's and its roles'
//! permissions (Administrator: all), then the channel's overwrites (@everyone's, its roles' together, its own).

use serde_json::Value;

const ADMINISTRATOR: u64 = 1 << 3;

/// What fuxx needs in its channel, in the order a refusal names the first one missing.
pub(crate) const NEEDED: [(&str, u64); 7] = [
    ("View Channel", 1 << 10),
    ("Send Messages", 1 << 11),
    ("Read Message History", 1 << 16),
    ("Create Public Threads", 1 << 35),
    ("Send Messages in Threads", 1 << 38),
    ("Manage Threads", 1 << 34),
    ("Attach Files", 1 << 15),
];

/// A permissions string (Discord sends them as decimal text).
fn bits(v: &Value) -> u64 {
    v.as_str()
        .and_then(|s| s.parse().ok())
        .or_else(|| v.as_u64())
        .unwrap_or(0)
}

/// The bot's (`bot`, with `roles`) permissions in a channel with `overwrites`, in `guild` (its `id`, `owner_id`,
/// `roles`).
pub(crate) fn in_channel(guild: &Value, bot: u64, roles: &[String], overwrites: &[Value]) -> u64 {
    let id = guild["id"].as_str().unwrap_or_default();
    if guild["owner_id"].as_str() == Some(bot.to_string().as_str()) {
        return u64::MAX;
    }
    let role_bits = |role: &str| {
        guild["roles"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|r| r["id"].as_str() == Some(role))
            .map_or(0, |r| bits(&r["permissions"]))
    };
    let mut perms = role_bits(id) | roles.iter().fold(0, |all, r| all | role_bits(r));
    if perms & ADMINISTRATOR != 0 {
        return u64::MAX;
    }
    let overwrite = |target: &str| overwrites.iter().find(|o| o["id"].as_str() == Some(target));
    if let Some(o) = overwrite(id) {
        perms = (perms & !bits(&o["deny"])) | bits(&o["allow"]);
    }
    let (allow, deny) = roles
        .iter()
        .filter_map(|r| overwrite(r))
        .fold((0, 0), |(a, d), o| {
            (a | bits(&o["allow"]), d | bits(&o["deny"]))
        });
    perms = (perms & !deny) | allow;
    if let Some(o) = overwrite(&bot.to_string()) {
        perms = (perms & !bits(&o["deny"])) | bits(&o["allow"]);
    }
    perms
}

/// The first permission fuxx needs that `perms` lacks.
pub(crate) fn first_missing(perms: u64) -> Option<&'static str> {
    NEEDED
        .iter()
        .find(|(_, bit)| perms & bit == 0)
        .map(|(name, _)| *name)
}

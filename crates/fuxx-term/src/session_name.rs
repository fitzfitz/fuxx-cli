//! A session's shown name (Arch 2b: out of `groups`, as the background service names its
//! banners by it too).

/// The name a session shows when nothing better is known.
pub const DEFAULT_NAME: &str = "╭∩╮";

/// First of user name, terminal title, the running command's short form (M11q), preset name that
/// is not blank (trimmed), else the default.
pub fn auto_name(
    user: Option<&str>,
    title: Option<&str>,
    command: Option<&str>,
    preset: Option<&str>,
) -> String {
    [user, title, command, preset]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|s| !s.is_empty())
        .unwrap_or(DEFAULT_NAME)
        .to_string()
}

#[cfg(test)]
#[path = "session_name_tests.rs"]
mod tests;

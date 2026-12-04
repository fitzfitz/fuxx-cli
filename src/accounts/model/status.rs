//! Login statuses, read from what each agent prints (Task 0, note 97), never from its stored secrets. One parser per
//! agent, each over that agent's recorded output. Must not: run anything or read files.

use serde::Deserialize;

/// How an account is logged in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum How {
    /// A subscription login (Claude.ai, ChatGPT, a Google account, an opencode provider's OAuth).
    Subscription,
    /// Claude's Anthropic Console login (API billing).
    Console,
    /// An API key: typed into the agent, or in your environment (where it wins over a login).
    ApiKey,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    /// `who`: the email or provider names the agent gives, when it does.
    LoggedIn {
        who: Option<String>,
        how: How,
    },
    LoggedOut,
    /// The agent didn't say (agy), or said something these parsers don't know.
    Unknown,
}

/// `claude auth status`'s JSON (Claude Code 2.1.335; exit 1 when logged out, same JSON).
pub(crate) fn claude(stdout: &str) -> Status {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Reply {
        logged_in: bool,
        auth_method: Option<String>,
        api_key_source: Option<String>,
        email: Option<String>,
    }
    let Ok(reply) = serde_json::from_str::<Reply>(stdout.trim()) else {
        return Status::Unknown;
    };
    if !reply.logged_in {
        return Status::LoggedOut;
    }
    let how = match (
        reply.auth_method.as_deref(),
        reply.api_key_source.as_deref(),
    ) {
        (Some("claude.ai"), _) => How::Subscription,
        (Some("api_key"), Some("/login managed key")) => How::Console,
        (Some("api_key"), _) => How::ApiKey,
        _ => How::Other,
    };
    Status::LoggedIn {
        who: reply.email.filter(|e| !e.is_empty()),
        how,
    }
}

/// What `How::ApiKey` means for `agent`'s row: Claude reads it only for a key in your environment (its Console login
/// is `Console`), which beats any login.
pub(crate) fn api_key_words(agent: &str) -> &'static str {
    match agent {
        "claude" => "an API key in your environment is used",
        _ => "API key",
    }
}

/// `codex login status`'s words (Codex 0.174.0 prints them on stderr: pass stdout and stderr together).
pub(crate) fn codex(output: &str) -> Status {
    for line in output.lines().map(str::trim) {
        if line.starts_with("Not logged in") {
            return Status::LoggedOut;
        }
        if let Some(rest) = line.strip_prefix("Logged in using ") {
            let how = if rest.starts_with("ChatGPT") {
                How::Subscription
            } else if rest.contains("API key") {
                How::ApiKey
            } else {
                How::Other
            };
            return Status::LoggedIn { who: None, how };
        }
    }
    Status::Unknown
}

/// `opencode auth list`'s text (opencode 1.19.6 has no JSON): a `● <provider> <type>` line per stored login, then
/// `└  <n> credentials`. Only that first section counts (logins it finds in your environment are listed after it).
pub(crate) fn opencode(stdout: &str) -> Status {
    let text = without_escapes(stdout);
    let mut logins: Vec<(String, String)> = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix('●') {
            let mut words: Vec<&str> = rest.split_whitespace().collect();
            if let Some(kind) = words.pop().filter(|_| !words.is_empty()) {
                logins.push((words.join(" "), kind.to_string()));
            }
        } else if let Some(count) = line
            .strip_prefix('└')
            .and_then(|r| r.trim().strip_suffix(" credentials"))
        {
            return match count.trim().parse::<usize>() {
                Ok(0) => Status::LoggedOut,
                Ok(_) if !logins.is_empty() => opencode_logins(&logins),
                _ => Status::Unknown,
            };
        }
    }
    Status::Unknown
}

fn opencode_logins(logins: &[(String, String)]) -> Status {
    let how_of = |kind: &str| match kind {
        "oauth" => How::Subscription,
        "api" => How::ApiKey,
        _ => How::Other,
    };
    let first = how_of(&logins[0].1);
    let how = if logins.iter().all(|(_, k)| how_of(k) == first) {
        first
    } else {
        How::Other
    };
    let names: Vec<&str> = logins.iter().map(|(name, _)| name.as_str()).collect();
    Status::LoggedIn {
        who: Some(names.join(", ")),
        how,
    }
}

/// Gemini CLI has no status command (0.72.0): the sign-in chosen in its `settings.json`
/// (`security.auth.selectedType`), whether its Google login file (`oauth_creds.json`) is there, and the email in its
/// `google_accounts.json`.
pub(crate) fn gemini(
    settings: Option<&str>,
    oauth_file: bool,
    google_accounts: Option<&str>,
) -> Status {
    #[derive(Default, Deserialize)]
    struct Settings {
        #[serde(default)]
        security: Security,
    }
    #[derive(Default, Deserialize)]
    struct Security {
        #[serde(default)]
        auth: Auth,
    }
    #[derive(Default, Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Auth {
        selected_type: Option<String>,
    }
    #[derive(Deserialize)]
    struct GoogleAccounts {
        active: Option<String>,
    }
    let chosen = match settings.map(serde_json::from_str::<Settings>) {
        None => None,
        Some(Ok(s)) => s.security.auth.selected_type,
        Some(Err(_)) => return Status::Unknown,
    };
    match chosen.as_deref() {
        None => Status::LoggedOut,
        Some("oauth-personal") if !oauth_file => Status::LoggedOut,
        Some("oauth-personal") => Status::LoggedIn {
            who: google_accounts
                .and_then(|text| serde_json::from_str::<GoogleAccounts>(text).ok())
                .and_then(|a| a.active)
                .filter(|e| !e.is_empty()),
            how: How::Subscription,
        },
        Some("gemini-api-key") => Status::LoggedIn {
            who: None,
            how: How::ApiKey,
        },
        Some(_) => Status::LoggedIn {
            who: None,
            how: How::Other,
        },
    }
}

/// agy has no status command and keeps its login in one Keychain item for every folder (note 97).
pub(crate) fn agy() -> Status {
    Status::Unknown
}

/// The status `agent`'s status command printed (`AccountWays::status`); Unknown for an agent with no parser.
pub(crate) fn parse(agent: &str, output: &str) -> Status {
    match agent {
        "claude" => claude(output),
        "codex" => codex(output),
        "opencode" => opencode(output),
        "agy" => agy(),
        _ => Status::Unknown,
    }
}

/// `text` without its terminal colour escapes (`ESC [ … letter`).
fn without_escapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        if chars.next() == Some('[') {
            for d in chars.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        }
    }
    out
}

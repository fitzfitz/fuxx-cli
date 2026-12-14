//! The `/` words typed on the phone: the few fuxx answers there, and the rest, which are refused ("do this at the
//! Mac"). A word is letters, digits, `_` and `-`, maybe followed by `@botname` (Telegram adds it in groups), and any other
//! `/word` is refused too; a line
//! like `/Users/me/…` is a path, not a command, and goes to the agent as text. `MENU` is the same words as Telegram's `/`
//! menu (set in the paired group, chore 2026-12-14).

/// A phone command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phone {
    Status,
    Tasks,
    Subagents,
    Land,
    List,
    Model(Option<String>),
    Mode(Option<String>),
    /// The tab's own `/clear`: a fresh conversation.
    Clear,
    /// The tab's own `/compact`.
    Compact,
    /// Any other `/` word.
    Refused,
}

/// Telegram's `/` menu: each command the phone may type (no slash) and its line.
pub const MENU: [(&str, &str); 9] = [
    ("status", "What this tab's agent is doing"),
    ("tasks", "The agent's task list"),
    ("subagents", "The agent's running subagents"),
    ("model", "Show or switch the model"),
    ("mode", "Show or switch the mode"),
    ("clear", "Clear the conversation and start fresh"),
    ("compact", "Compact the conversation"),
    ("land", "Stop sending this tab to the phone"),
    ("list", "The tabs on the phone"),
];

/// The command a line is, or `None` when it is plain text.
pub fn parse(text: &str) -> Option<Phone> {
    let rest = text.trim().strip_prefix('/')?;
    let (head, arg) = match rest.split_once(char::is_whitespace) {
        Some((head, arg)) => (head, arg.trim()),
        None => (rest, ""),
    };
    // A second `/` makes it a path (`/Users/me/…`), which goes to the agent as text.
    if head.contains('/') {
        return None;
    }
    let word = head.split_once('@').map_or(head, |(word, _bot)| word);
    if !word
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        // An agent's own namespaced command or skill (`/superpowers:brainstorming`): refused too.
        return Some(Phone::Refused);
    }
    let arg = (!arg.is_empty()).then(|| arg.to_string());
    Some(match word {
        "status" => Phone::Status,
        "tasks" => Phone::Tasks,
        "subagents" => Phone::Subagents,
        "land" => Phone::Land,
        "list" => Phone::List,
        "model" => Phone::Model(arg),
        "mode" => Phone::Mode(arg),
        "clear" => Phone::Clear,
        "compact" => Phone::Compact,
        _ => Phone::Refused,
    })
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;

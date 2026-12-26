//! A tab's handle, as text: made from a message's first meaningful words, or put right from what you type. Lowercase
//! letters, digits and `-`, at most `MAX` characters, never empty. Must not: know which handles are taken (`names`).

/// The longest handle, in characters (all ASCII, so bytes too).
pub const MAX: usize = 24;
/// How many words of a message name a tab.
const WORDS: usize = 3;

/// Words that say nothing about what a message is for, in English and Indonesian.
const FILLER: &[&str] = &[
    "a", "about", "aja", "aku", "am", "an", "and", "are", "as", "at", "be", "bisa", "buat", "but",
    "by", "can", "could", "coba", "dan", "dari", "dengan", "di", "do", "does", "dong", "for",
    "from", "gue", "gw", "have", "hello", "help", "hey", "hi", "i", "id", "if", "im", "in", "ini",
    "is", "it", "itu", "its", "just", "kamu", "ke", "kita", "let", "lets", "like", "lu", "me",
    "mau", "minta", "my", "need", "now", "of", "ok", "okay", "on", "or", "our", "please", "pls",
    "saya", "should", "so", "some", "that", "the", "then", "there", "this", "to", "tolong",
    "untuk", "us", "want", "was", "we", "will", "with", "would", "ya", "yang", "you", "your",
];

/// The handle a tab gets from its first message; none when it has no usable words (only an image, a `/` command, a
/// script without Latin letters).
pub fn from_message(said: &str) -> Option<String> {
    let said = said.trim_start();
    if said.starts_with('/') {
        return None;
    }
    let mut name = String::new();
    let words = said
        .split_whitespace()
        .filter(|token| !names_a_thing(token))
        .flat_map(|token| {
            token.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '\u{2019}')
        })
        .filter_map(word)
        .filter(|w| !FILLER.contains(&w.as_str()));
    for w in words.take(WORDS) {
        if name.is_empty() {
            name.extend(w.chars().take(MAX));
        } else if name.len() + 1 + w.len() <= MAX {
            name.push('-');
            name.push_str(&w);
        } else {
            break;
        }
    }
    (!name.is_empty()).then_some(name)
}

/// A token that is a path, a link, an `@` pill or an image's marker, not a word.
fn names_a_thing(token: &str) -> bool {
    token.contains('/') || token.starts_with(['@', '#']) || token.starts_with("[Image")
}

/// `piece` as a handle's word: lowercase, its apostrophes gone; none with letters a handle can't have.
fn word(piece: &str) -> Option<String> {
    let w: String = piece
        .chars()
        .filter(|c| !matches!(c, '\'' | '\u{2019}'))
        .map(|c| c.to_ascii_lowercase())
        .collect();
    (!w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric())).then_some(w)
}

/// A finished name of yours as a handle; none when nothing usable is left (the automatic name then).
pub fn clean(name: &str) -> Option<String> {
    let name = typed(name).trim_end_matches('-').to_string();
    (!name.is_empty()).then_some(name)
}

/// What the rename box shows of what you type: as `clean`, but a dash just typed stays.
pub fn typed(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if out.len() == MAX {
            break;
        }
        match c {
            c if c.is_ascii_alphanumeric() => out.push(c.to_ascii_lowercase()),
            c if (c.is_whitespace() || matches!(c, '-' | '_'))
                && !out.is_empty()
                && !out.ends_with('-') =>
            {
                out.push('-');
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
#[path = "handle_tests.rs"]
mod tests;
